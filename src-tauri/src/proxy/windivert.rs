use crate::proxy::process_lookup::ProcessInfo;
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
#[cfg(target_os = "windows")]
use std::ffi::{c_char, c_void, CString};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub const WINDIVERT_RELEASE_ZIP_URL: &str =
    "https://github.com/basil00/WinDivert/releases/download/v2.2.2/WinDivert-2.2.2-A.zip";

pub const WINDIVERT_LAYER_NETWORK: i32 = 0;
pub const WINDIVERT_SHUTDOWN_BOTH: i32 = 3;
pub const WINDIVERT_MTU_MAX: usize = 40 + 0xFFFF;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WinDivertAddress {
    pub timestamp: i64,
    pub bitfields: u32,
    pub reserved2: u32,
    pub data: [u8; 64],
}

impl Default for WinDivertAddress {
    fn default() -> Self {
        Self {
            timestamp: 0,
            bitfields: 0,
            reserved2: 0,
            data: [0u8; 64],
        }
    }
}

impl WinDivertAddress {
    #[inline]
    pub fn is_outbound(&self) -> bool {
        (self.bitfields & (1 << 17)) != 0
    }

    #[inline]
    pub fn set_outbound(&mut self, outbound: bool) {
        if outbound {
            self.bitfields |= 1 << 17;
        } else {
            self.bitfields &= !(1 << 17);
        }
    }

    #[inline]
    pub fn is_loopback(&self) -> bool {
        (self.bitfields & (1 << 18)) != 0
    }

    #[inline]
    pub fn is_ipv6(&self) -> bool {
        (self.bitfields & (1 << 20)) != 0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WinDivertStatus {
    pub running: bool,
    pub driver_present: bool,
    pub driver_path: Option<String>,
    pub is_elevated: bool,
    pub quic_dropped: u64,
    pub tcp_redirected: u64,
    pub proxy_port_intercepted: Option<u16>,
    pub proxy_redirected: u64,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReflectAction {
    PassThrough,
    Drop,
    ReflectedToHttp,
    ReflectedToHttps,
    ReflectedFromProxy,
    LoopbackToLocalProxy,
    LoopbackFromLocalProxy,
}

pub fn is_private_or_lan_ipv4(ip: Ipv4Addr) -> bool {
    let oct = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_unspecified()
        || (oct[0] == 100 && (64..=127).contains(&oct[1])) // CGNAT
        || oct[0] >= 240
}

pub fn is_proxy_core_exe(exe_name: &str) -> bool {
    let lower = exe_name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    matches!(
        lower.as_str(),
        "adgod.exe"
            | "mihomo.exe"
            | "v2ray.exe"
            | "xray.exe"
            | "sing-box.exe"
            | "wireguard.exe"
            | "wg.exe"
            | "cloudflared.exe"
            | "ss-local.exe"
            | "shadowsocks.exe"
            | "trojan.exe"
            | "trojan-go.exe"
            | "naive.exe"
    ) || lower.starts_with("clash")
        || lower.starts_with("flclash")
        || lower.starts_with("hysteria")
        || lower.starts_with("mihomo")
        || lower.starts_with("v2rayn")
        || lower.starts_with("nekobox")
        || lower.starts_with("nekoray")
        || lower.starts_with("surge")
        || lower.starts_with("qv2ray")
}

pub fn build_filter_expr(
    block_quic: bool,
    redirect_tcp: bool,
    http_port: u16,
    https_port: u16,
    local_proxy_port: u16,
    upstream_proxy_port: Option<u16>,
) -> String {
    let mut top = Vec::new();
    let mut non_loopback = Vec::new();
    if block_quic {
        non_loopback.push("(outbound and udp and udp.DstPort == 443)".to_string());
    }
    if redirect_tcp {
        non_loopback.push(format!(
            "(outbound and tcp and (tcp.DstPort == 80 or tcp.DstPort == 443 or tcp.SrcPort == {http_port} or tcp.SrcPort == {https_port}))"
        ));
    }
    if !non_loopback.is_empty() {
        top.push(format!("(ip and !loopback and ({}))", non_loopback.join(" or ")));
    }
    if redirect_tcp {
        if let Some(up) = upstream_proxy_port {
            if up != 0 && local_proxy_port != 0 && up != local_proxy_port {
                top.push(format!(
                    "(ip and loopback and tcp and (tcp.DstPort == {up} or tcp.SrcPort == {local_proxy_port}))"
                ));
            }
        }
    }
    if top.is_empty() {
        "false".to_string()
    } else {
        top.join(" or ")
    }
}

/// Pure-Rust stateful NAT for loopback traffic aimed at an external local proxy (e.g. 127.0.0.1:7890).
/// Rewrites client -> upstream_proxy_port into client -> local_proxy_port while leaving
/// AdGod's own connections, proxy cores, and pre-existing sessions untouched.
pub fn inspect_and_nat_ipv4_loopback_tcp<F>(
    packet: &mut [u8],
    addr: &WinDivertAddress,
    local_proxy_port: u16,
    upstream_proxy_port: u16,
    nat_table: &DashMap<u16, (u16, Instant)>,
    is_syn_allowed_to_redirect: F,
) -> ReflectAction
where
    F: FnOnce(Ipv4Addr, u16, u16) -> bool,
{
    if packet.len() < 40 || (packet[0] >> 4) != 4 || packet[9] != 6 {
        return ReflectAction::PassThrough;
    }
    let ihl = ((packet[0] & 0x0F) as usize) * 4;
    if ihl < 20 || packet.len() < ihl + 20 {
        return ReflectAction::PassThrough;
    }
    if !addr.is_loopback() || addr.is_ipv6() {
        return ReflectAction::PassThrough;
    }

    let src_ip = Ipv4Addr::new(packet[12], packet[13], packet[14], packet[15]);
    let dst_ip = Ipv4Addr::new(packet[16], packet[17], packet[18], packet[19]);
    if !src_ip.is_loopback() || !dst_ip.is_loopback() {
        return ReflectAction::PassThrough;
    }

    let src_port = u16::from_be_bytes([packet[ihl], packet[ihl + 1]]);
    let dst_port = u16::from_be_bytes([packet[ihl + 2], packet[ihl + 3]]);
    let tcp_flags = packet[ihl + 13];
    let is_syn_only = (tcp_flags & 0x02) != 0 && (tcp_flags & 0x10) == 0;

    // Leg A: client -> upstream_proxy_port
    if dst_port == upstream_proxy_port {
        if is_syn_only {
            if !is_syn_allowed_to_redirect(src_ip, src_port, dst_port) {
                nat_table.remove(&src_port);
                return ReflectAction::PassThrough;
            }
            if nat_table.len() > 4096 {
                nat_table.retain(|_, (_, ts)| ts.elapsed() < Duration::from_secs(300));
            }
            nat_table.insert(src_port, (upstream_proxy_port, Instant::now()));
            packet[ihl + 2..ihl + 4].copy_from_slice(&local_proxy_port.to_be_bytes());
            return ReflectAction::LoopbackToLocalProxy;
        }

        if let Some(mut entry) = nat_table.get_mut(&src_port) {
            if entry.0 == upstream_proxy_port {
                entry.1 = Instant::now();
                packet[ihl + 2..ihl + 4].copy_from_slice(&local_proxy_port.to_be_bytes());
                return ReflectAction::LoopbackToLocalProxy;
            }
        }
        return ReflectAction::PassThrough;
    }

    // Leg B: local_proxy_port -> client
    if src_port == local_proxy_port {
        if let Some(mut entry) = nat_table.get_mut(&dst_port) {
            let orig_up = entry.0;
            entry.1 = Instant::now();
            packet[ihl..ihl + 2].copy_from_slice(&orig_up.to_be_bytes());
            return ReflectAction::LoopbackFromLocalProxy;
        }
        return ReflectAction::PassThrough;
    }

    ReflectAction::PassThrough
}

/// Pure-Rust IPv4 TCP header parser & streamdump-style packet reflector.
/// Returns (action, src_ip, dst_ip, src_port, dst_port).
pub fn inspect_and_reflect_ipv4_tcp(
    packet: &mut [u8],
    addr: &mut WinDivertAddress,
    redirect_tcp: bool,
    http_port: u16,
    https_port: u16,
) -> (ReflectAction, Option<(Ipv4Addr, Ipv4Addr, u16, u16)>) {
    if packet.len() < 40 || (packet[0] >> 4) != 4 || packet[9] != 6 {
        return (ReflectAction::PassThrough, None);
    }
    let ihl = ((packet[0] & 0x0F) as usize) * 4;
    if ihl < 20 || packet.len() < ihl + 20 {
        return (ReflectAction::PassThrough, None);
    }
    if !addr.is_outbound() {
        return (ReflectAction::PassThrough, None);
    }

    let src_ip = Ipv4Addr::new(packet[12], packet[13], packet[14], packet[15]);
    let dst_ip = Ipv4Addr::new(packet[16], packet[17], packet[18], packet[19]);
    let src_port = u16::from_be_bytes([packet[ihl], packet[ihl + 1]]);
    let dst_port = u16::from_be_bytes([packet[ihl + 2], packet[ihl + 3]]);

    // Reply packets from our own transparent listeners MUST always be reflected back to the client.
    if src_port == http_port {
        swap_ipv4_addrs(packet);
        packet[ihl..ihl + 2].copy_from_slice(&80u16.to_be_bytes());
        addr.set_outbound(false);
        return (
            ReflectAction::ReflectedFromProxy,
            Some((src_ip, dst_ip, src_port, dst_port)),
        );
    }
    if src_port == https_port {
        swap_ipv4_addrs(packet);
        packet[ihl..ihl + 2].copy_from_slice(&443u16.to_be_bytes());
        addr.set_outbound(false);
        return (
            ReflectAction::ReflectedFromProxy,
            Some((src_ip, dst_ip, src_port, dst_port)),
        );
    }

    if !redirect_tcp || is_private_or_lan_ipv4(dst_ip) {
        return (
            ReflectAction::PassThrough,
            Some((src_ip, dst_ip, src_port, dst_port)),
        );
    }

    if dst_port == 80 {
        swap_ipv4_addrs(packet);
        packet[ihl + 2..ihl + 4].copy_from_slice(&http_port.to_be_bytes());
        addr.set_outbound(false);
        return (
            ReflectAction::ReflectedToHttp,
            Some((src_ip, dst_ip, src_port, dst_port)),
        );
    }
    if dst_port == 443 {
        swap_ipv4_addrs(packet);
        packet[ihl + 2..ihl + 4].copy_from_slice(&https_port.to_be_bytes());
        addr.set_outbound(false);
        return (
            ReflectAction::ReflectedToHttps,
            Some((src_ip, dst_ip, src_port, dst_port)),
        );
    }

    (
        ReflectAction::PassThrough,
        Some((src_ip, dst_ip, src_port, dst_port)),
    )
}

pub fn parse_ipv4_udp_ports(packet: &[u8]) -> Option<(Ipv4Addr, Ipv4Addr, u16, u16)> {
    if packet.len() < 28 || (packet[0] >> 4) != 4 || packet[9] != 17 {
        return None;
    }
    let ihl = ((packet[0] & 0x0F) as usize) * 4;
    if ihl < 20 || packet.len() < ihl + 8 {
        return None;
    }
    let src_ip = Ipv4Addr::new(packet[12], packet[13], packet[14], packet[15]);
    let dst_ip = Ipv4Addr::new(packet[16], packet[17], packet[18], packet[19]);
    let src_port = u16::from_be_bytes([packet[ihl], packet[ihl + 1]]);
    let dst_port = u16::from_be_bytes([packet[ihl + 2], packet[ihl + 3]]);
    Some((src_ip, dst_ip, src_port, dst_port))
}

#[inline]
fn swap_ipv4_addrs(packet: &mut [u8]) {
    let s0 = packet[12];
    let s1 = packet[13];
    let s2 = packet[14];
    let s3 = packet[15];
    packet[12] = packet[16];
    packet[13] = packet[17];
    packet[14] = packet[18];
    packet[15] = packet[19];
    packet[16] = s0;
    packet[17] = s1;
    packet[18] = s2;
    packet[19] = s3;
}

pub fn find_windivert_dir(data_dir: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("bin"));
            candidates.push(dir.to_path_buf());
            // Dev layout: target/debug/adgod.exe -> src-tauri/bin
            if let Some(p1) = dir.parent() {
                if let Some(p2) = p1.parent() {
                    candidates.push(p2.join("bin"));
                }
            }
        }
    }
    candidates.push(data_dir.join("bin"));
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("bin"));
        candidates.push(cwd.join("src-tauri").join("bin"));
    }

    candidates
        .into_iter()
        .find(|d| d.join("WinDivert.dll").is_file() && d.join("WinDivert64.sys").is_file())
}

#[cfg(target_os = "windows")]
type FnOpen = unsafe extern "system" fn(*const c_char, i32, i16, u64) -> isize;
#[cfg(target_os = "windows")]
type FnRecv = unsafe extern "system" fn(isize, *mut c_void, u32, *mut u32, *mut WinDivertAddress) -> i32;
#[cfg(target_os = "windows")]
type FnSend = unsafe extern "system" fn(isize, *const c_void, u32, *mut u32, *const WinDivertAddress) -> i32;
#[cfg(target_os = "windows")]
type FnShutdown = unsafe extern "system" fn(isize, i32) -> i32;
#[cfg(target_os = "windows")]
type FnClose = unsafe extern "system" fn(isize) -> i32;
#[cfg(target_os = "windows")]
type FnCalcChecksums = unsafe extern "system" fn(*mut c_void, u32, *mut WinDivertAddress, u64) -> i32;

#[cfg(target_os = "windows")]
struct WinDivertLib {
    _module: windows::Win32::Foundation::HMODULE,
    open: FnOpen,
    recv: FnRecv,
    send: FnSend,
    shutdown: FnShutdown,
    close: FnClose,
    calc_checksums: FnCalcChecksums,
}

#[cfg(target_os = "windows")]
unsafe impl Send for WinDivertLib {}
#[cfg(target_os = "windows")]
unsafe impl Sync for WinDivertLib {}

#[cfg(target_os = "windows")]
impl WinDivertLib {
    fn load_from_dir(dir: &Path) -> Result<Self, String> {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::{s, PCWSTR};
        use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

        let dll_path = dir.join("WinDivert.dll");
        let wide: Vec<u16> = dll_path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let module = unsafe { LoadLibraryW(PCWSTR(wide.as_ptr())) }
            .map_err(|e| format!("加载 WinDivert.dll 失败: {e}"))?;

        unsafe fn get_sym<T>(
            module: windows::Win32::Foundation::HMODULE,
            name: windows::core::PCSTR,
        ) -> Result<T, String> {
            let addr = GetProcAddress(module, name)
                .ok_or_else(|| format!("WinDivert.dll 缺少导出符号 {:?}", name))?;
            Ok(std::mem::transmute_copy(&addr))
        }

        unsafe {
            Ok(Self {
                _module: module,
                open: get_sym(module, s!("WinDivertOpen"))?,
                recv: get_sym(module, s!("WinDivertRecv"))?,
                send: get_sym(module, s!("WinDivertSend"))?,
                shutdown: get_sym(module, s!("WinDivertShutdown"))?,
                close: get_sym(module, s!("WinDivertClose"))?,
                calc_checksums: get_sym(module, s!("WinDivertHelperCalcChecksums"))?,
            })
        }
    }
}

#[cfg(target_os = "windows")]
fn lookup_pid_and_exe_ipv4(
    proto: u8,
    local_port: u16,
    local_ip: Option<Ipv4Addr>,
    remote_port: Option<u16>,
    strict_remote: bool,
) -> Option<(u32, ProcessInfo)> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCPTABLE_OWNER_PID, MIB_UDPTABLE_OWNER_PID,
        TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
    };
    use windows::Win32::Networking::WinSock::AF_INET;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    let target_port_be = local_port.to_be() as u32;
    let remote_port_be = remote_port.map(|p| p.to_be() as u32);
    let local_ip_ne = local_ip.map(|ip| u32::from_ne_bytes(ip.octets()));
    let mut found_pid: Option<u32> = None;

    unsafe {
        if proto == 6 {
            let mut size: u32 = 0;
            let _ = GetExtendedTcpTable(
                None,
                &mut size,
                false,
                AF_INET.0 as u32,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            );
            if size > 0 {
                let mut buf = vec![0u8; size as usize + 1024];
                let mut actual = buf.len() as u32;
                if GetExtendedTcpTable(
                    Some(buf.as_mut_ptr() as *mut _),
                    &mut actual,
                    false,
                    AF_INET.0 as u32,
                    TCP_TABLE_OWNER_PID_ALL,
                    0,
                ) == 0
                {
                    let table = &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
                    let rows = std::slice::from_raw_parts(
                        table.table.as_ptr(),
                        table.dwNumEntries as usize,
                    );
                    if let (Some(rp_be), Some(lip_ne)) = (remote_port_be, local_ip_ne) {
                        for row in rows {
                            if (row.dwLocalPort & 0xFFFF) == target_port_be
                                && (row.dwRemotePort & 0xFFFF) == rp_be
                                && row.dwLocalAddr == lip_ne
                                && row.dwOwningPid > 0
                            {
                                found_pid = Some(row.dwOwningPid);
                                break;
                            }
                        }
                    }
                    if found_pid.is_none() {
                        if let Some(rp_be) = remote_port_be {
                            for row in rows {
                                if (row.dwLocalPort & 0xFFFF) == target_port_be
                                    && (row.dwRemotePort & 0xFFFF) == rp_be
                                    && row.dwOwningPid > 0
                                {
                                    found_pid = Some(row.dwOwningPid);
                                    break;
                                }
                            }
                        }
                    }
                    if found_pid.is_none() && !strict_remote {
                        for row in rows {
                            if (row.dwLocalPort & 0xFFFF) == target_port_be && row.dwOwningPid > 0 {
                                found_pid = Some(row.dwOwningPid);
                                break;
                            }
                        }
                    }
                }
            }
        } else if proto == 17 {
            let mut size: u32 = 0;
            let _ = GetExtendedUdpTable(
                None,
                &mut size,
                false,
                AF_INET.0 as u32,
                UDP_TABLE_OWNER_PID,
                0,
            );
            if size > 0 {
                let mut buf = vec![0u8; size as usize + 1024];
                let mut actual = buf.len() as u32;
                if GetExtendedUdpTable(
                    Some(buf.as_mut_ptr() as *mut _),
                    &mut actual,
                    false,
                    AF_INET.0 as u32,
                    UDP_TABLE_OWNER_PID,
                    0,
                ) == 0
                {
                    let table = &*(buf.as_ptr() as *const MIB_UDPTABLE_OWNER_PID);
                    let rows = std::slice::from_raw_parts(
                        table.table.as_ptr(),
                        table.dwNumEntries as usize,
                    );
                    for row in rows {
                        if (row.dwLocalPort & 0xFFFF) == target_port_be && row.dwOwningPid > 0 {
                            found_pid = Some(row.dwOwningPid);
                            break;
                        }
                    }
                }
            }
        }

        let pid = found_pid?;
        if pid == std::process::id() {
            return Some((
                pid,
                ProcessInfo {
                    exe_name: "AdGod.exe".into(),
                    exe_path: String::new(),
                },
            ));
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut path_buf = vec![0u16; 1024];
        let mut path_len = path_buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path_buf.as_mut_ptr()),
            &mut path_len,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok {
            return Some((
                pid,
                ProcessInfo {
                    exe_name: "Unknown App".into(),
                    exe_path: String::new(),
                },
            ));
        }
        let exe_path = String::from_utf16_lossy(&path_buf[..path_len as usize]);
        let exe_name = Path::new(&exe_path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| exe_path.clone());
        Some((pid, ProcessInfo { exe_name, exe_path }))
    }
}

#[cfg(target_os = "windows")]
fn ensure_firewall_rule(http_port: u16, https_port: u16) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let ports = format!("{http_port},{https_port}");
    let _ = std::process::Command::new("netsh")
        .args([
            "advfirewall",
            "firewall",
            "delete",
            "rule",
            "name=AdGod Transparent Capture",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let _ = std::process::Command::new("netsh")
        .args([
            "advfirewall",
            "firewall",
            "add",
            "rule",
            "name=AdGod Transparent Capture",
            "dir=in",
            "action=allow",
            "protocol=TCP",
            &format!("localport={ports}"),
            "profile=any",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

struct RunningWinDivert {
    stop_flag: Arc<AtomicBool>,
    #[cfg(target_os = "windows")]
    raw_handle: isize,
    #[cfg(target_os = "windows")]
    lib: Arc<WinDivertLib>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Clone)]
pub struct WinDivertEngine {
    running: Arc<Mutex<Option<RunningWinDivert>>>,
    quic_dropped: Arc<AtomicU64>,
    tcp_redirected: Arc<AtomicU64>,
    proxy_redirected: Arc<AtomicU64>,
    intercepted_proxy_port: Arc<AtomicU16>,
    last_error: Arc<RwLock<Option<String>>>,
    pub flow_procs: Arc<DashMap<(Ipv4Addr, u16), (ProcessInfo, Instant)>>,
}

impl Default for WinDivertEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl WinDivertEngine {
    pub fn new() -> Self {
        Self {
            running: Arc::new(Mutex::new(None)),
            quic_dropped: Arc::new(AtomicU64::new(0)),
            tcp_redirected: Arc::new(AtomicU64::new(0)),
            proxy_redirected: Arc::new(AtomicU64::new(0)),
            intercepted_proxy_port: Arc::new(AtomicU16::new(0)),
            last_error: Arc::new(RwLock::new(None)),
            flow_procs: Arc::new(DashMap::new()),
        }
    }

    pub fn current_intercepted_proxy_port(&self) -> Option<u16> {
        let p = self.intercepted_proxy_port.load(Ordering::Relaxed);
        if p == 0 { None } else { Some(p) }
    }

    pub fn status(&self, data_dir: &Path) -> WinDivertStatus {
        let dir = find_windivert_dir(data_dir);
        let is_running = self.running.lock().map(|g| g.is_some()).unwrap_or(false);
        let last_error = self.last_error.read().ok().and_then(|g| g.clone());
        let proxy_port_intercepted = if is_running {
            self.current_intercepted_proxy_port()
        } else {
            None
        };
        WinDivertStatus {
            running: is_running,
            driver_present: dir.is_some(),
            driver_path: dir.map(|d| d.to_string_lossy().to_string()),
            is_elevated: crate::system::win_dns::is_elevated(),
            quic_dropped: self.quic_dropped.load(Ordering::Relaxed),
            tcp_redirected: self.tcp_redirected.load(Ordering::Relaxed),
            proxy_port_intercepted,
            proxy_redirected: self.proxy_redirected.load(Ordering::Relaxed),
            last_error,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    pub fn start(
        &self,
        data_dir: &Path,
        block_quic: bool,
        redirect_tcp: bool,
        http_port: u16,
        https_port: u16,
        local_proxy_port: u16,
        upstream_proxy_port: Option<u16>,
    ) -> Result<(), String> {
        #[cfg(not(target_os = "windows"))]
        {
            let _ = (
                data_dir,
                block_quic,
                redirect_tcp,
                http_port,
                https_port,
                local_proxy_port,
                upstream_proxy_port,
            );
            return Err("WinDivert 仅支持 Windows 平台".into());
        }

        #[cfg(target_os = "windows")]
        {
            self.stop();
            if !block_quic && !redirect_tcp {
                return Ok(());
            }
            if !crate::system::win_dns::is_elevated() {
                let err = "WinDivert 增强接管需要管理员权限，请点击「以管理员身份重启」".to_string();
                if let Ok(mut e) = self.last_error.write() {
                    *e = Some(err.clone());
                }
                return Err(err);
            }
            let Some(dir) = find_windivert_dir(data_dir) else {
                let err = "未找到 WinDivert.dll / WinDivert64.sys，请先点击「下载官方驱动」".to_string();
                if let Ok(mut e) = self.last_error.write() {
                    *e = Some(err.clone());
                }
                return Err(err);
            };

            let effective_up_port = if redirect_tcp {
                upstream_proxy_port
                    .filter(|&p| p != 0 && local_proxy_port != 0 && p != local_proxy_port)
            } else {
                None
            };

            let lib = Arc::new(WinDivertLib::load_from_dir(&dir)?);
            let expr = build_filter_expr(
                block_quic,
                redirect_tcp,
                http_port,
                https_port,
                local_proxy_port,
                effective_up_port,
            );
            let c_expr = CString::new(expr.clone()).map_err(|e| e.to_string())?;
            let handle = unsafe { (lib.open)(c_expr.as_ptr(), WINDIVERT_LAYER_NETWORK, 0, 0) };
            // INVALID_HANDLE_VALUE is -1isize
            if handle == -1 || handle == 0 {
                let win_err = unsafe { windows::Win32::Foundation::GetLastError().0 };
                let msg = format!("WinDivertOpen 失败 (Win32 error {win_err})，请检查是否被杀软拦截或未以管理员运行");
                if let Ok(mut e) = self.last_error.write() {
                    *e = Some(msg.clone());
                }
                return Err(msg);
            }

            ensure_firewall_rule(http_port, https_port);

            if let Ok(mut e) = self.last_error.write() {
                *e = None;
            }
            self.quic_dropped.store(0, Ordering::Relaxed);
            self.tcp_redirected.store(0, Ordering::Relaxed);
            self.proxy_redirected.store(0, Ordering::Relaxed);
            self.intercepted_proxy_port
                .store(effective_up_port.unwrap_or(0), Ordering::Relaxed);

            let stop_flag = Arc::new(AtomicBool::new(false));
            let stop_loop = stop_flag.clone();
            let lib_loop = lib.clone();
            let quic_cnt = self.quic_dropped.clone();
            let tcp_cnt = self.tcp_redirected.clone();
            let proxy_cnt = self.proxy_redirected.clone();
            let flow_procs = self.flow_procs.clone();
            let self_pid = std::process::id();

            let thread = std::thread::Builder::new()
                .name("adgod-windivert".into())
                .spawn(move || {
                    tracing::info!("WinDivert capture started with filter: {expr}");
                    let mut buf = vec![0u8; WINDIVERT_MTU_MAX];
                    let pid_cache: dashmap::DashMap<(u8, u16, u16), (u32, ProcessInfo, Instant)> =
                        dashmap::DashMap::new();
                    let loopback_nat: DashMap<u16, (u16, Instant)> = DashMap::new();

                    let get_owner = |proto: u8,
                                     local_port: u16,
                                     local_ip: Option<Ipv4Addr>,
                                     remote_port: Option<u16>,
                                     strict_remote: bool,
                                     bypass_cache: bool|
                     -> Option<(u32, ProcessInfo)> {
                        let key = (proto, local_port, remote_port.unwrap_or(0));
                        if !bypass_cache {
                            if let Some(hit) = pid_cache.get(&key) {
                                if hit.2.elapsed() < Duration::from_secs(4) {
                                    return Some((hit.0, hit.1.clone()));
                                }
                            }
                        }
                        let found = lookup_pid_and_exe_ipv4(
                            proto,
                            local_port,
                            local_ip,
                            remote_port,
                            strict_remote,
                        )?;
                        pid_cache.insert(key, (found.0, found.1.clone(), Instant::now()));
                        if pid_cache.len() > 4096 {
                            pid_cache.retain(|_, (_, _, ts)| ts.elapsed() < Duration::from_secs(10));
                        }
                        Some(found)
                    };

                    while !stop_loop.load(Ordering::Relaxed) {
                        let mut recv_len: u32 = 0;
                        let mut addr = WinDivertAddress::default();
                        let ok = unsafe {
                            (lib_loop.recv)(
                                handle,
                                buf.as_mut_ptr() as *mut c_void,
                                buf.len() as u32,
                                &mut recv_len,
                                &mut addr,
                            )
                        };
                        if ok == 0 {
                            if stop_loop.load(Ordering::Relaxed) {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(2));
                            continue;
                        }
                        let pkt_len = recv_len as usize;
                        if pkt_len < 28 || pkt_len > buf.len() || addr.is_ipv6() {
                            unsafe {
                                (lib_loop.send)(
                                    handle,
                                    buf.as_ptr() as *const c_void,
                                    recv_len,
                                    std::ptr::null_mut(),
                                    &addr,
                                );
                            }
                            continue;
                        }

                        let proto = buf[9];

                        // Handle loopback TCP interception for external local proxies (e.g. FlClash 127.0.0.1:7890)
                        if addr.is_loopback() {
                            if proto == 6 && redirect_tcp {
                                if let Some(up_port) = effective_up_port {
                                    let ihl = ((buf[0] & 0x0F) as usize) * 4;
                                    let is_syn_only = ihl >= 20
                                        && pkt_len >= ihl + 20
                                        && (buf[ihl + 13] & 0x02) != 0
                                        && (buf[ihl + 13] & 0x10) == 0;
                                    let action = inspect_and_nat_ipv4_loopback_tcp(
                                        &mut buf[..pkt_len],
                                        &addr,
                                        local_proxy_port,
                                        up_port,
                                        &loopback_nat,
                                        |src_ip, sp, dp| {
                                            match get_owner(6, sp, Some(src_ip), Some(dp), true, true) {
                                                Some((pid, info)) => {
                                                    pid != self_pid && !is_proxy_core_exe(&info.exe_name)
                                                }
                                                None => false, // fail-safe: never redirect unknown loopback caller
                                            }
                                        },
                                    );
                                    if matches!(
                                        action,
                                        ReflectAction::LoopbackToLocalProxy
                                            | ReflectAction::LoopbackFromLocalProxy
                                    ) {
                                        if action == ReflectAction::LoopbackToLocalProxy && is_syn_only {
                                            proxy_cnt.fetch_add(1, Ordering::Relaxed);
                                        }
                                        unsafe {
                                            (lib_loop.calc_checksums)(
                                                buf.as_mut_ptr() as *mut c_void,
                                                recv_len,
                                                &mut addr,
                                                0,
                                            );
                                        }
                                    }
                                }
                            }
                            unsafe {
                                (lib_loop.send)(
                                    handle,
                                    buf.as_ptr() as *const c_void,
                                    recv_len,
                                    std::ptr::null_mut(),
                                    &addr,
                                );
                            }
                            continue;
                        }

                        if proto == 17 && block_quic {
                            if let Some((src_ip, dst_ip, src_port, dst_port)) = parse_ipv4_udp_ports(&buf[..pkt_len]) {
                                if dst_port == 443 && !is_private_or_lan_ipv4(dst_ip) {
                                    let is_exempt = get_owner(17, src_port, Some(src_ip), None, false, false)
                                        .map(|(pid, info)| pid == self_pid || is_proxy_core_exe(&info.exe_name))
                                        .unwrap_or(false);
                                    if !is_exempt {
                                        quic_cnt.fetch_add(1, Ordering::Relaxed);
                                        continue; // Drop QUIC packet -> forces HTTP/2 / HTTP/1.1 TCP fallback
                                    }
                                }
                            }
                            unsafe {
                                (lib_loop.send)(
                                    handle,
                                    buf.as_ptr() as *const c_void,
                                    recv_len,
                                    std::ptr::null_mut(),
                                    &addr,
                                );
                            }
                            continue;
                        }

                        if proto == 6 {
                            let ihl = ((buf[0] & 0x0F) as usize) * 4;
                            if ihl >= 20 && pkt_len >= ihl + 20 {
                                let src_ip = Ipv4Addr::new(buf[12], buf[13], buf[14], buf[15]);
                                let src_port = u16::from_be_bytes([buf[ihl], buf[ihl + 1]]);
                                let dst_port = u16::from_be_bytes([buf[ihl + 2], buf[ihl + 3]]);
                                let is_syn_only = (buf[ihl + 13] & 0x02) != 0 && (buf[ihl + 13] & 0x10) == 0;

                                // Always reflect replies coming from our transparent listeners immediately
                                if src_port == http_port || src_port == https_port {
                                    let (action, _) = inspect_and_reflect_ipv4_tcp(
                                        &mut buf[..pkt_len],
                                        &mut addr,
                                        redirect_tcp,
                                        http_port,
                                        https_port,
                                    );
                                    if action == ReflectAction::ReflectedFromProxy {
                                        unsafe {
                                            (lib_loop.calc_checksums)(
                                                buf.as_mut_ptr() as *mut c_void,
                                                recv_len,
                                                &mut addr,
                                                0,
                                            );
                                        }
                                    }
                                    unsafe {
                                        (lib_loop.send)(
                                            handle,
                                            buf.as_ptr() as *const c_void,
                                            recv_len,
                                            std::ptr::null_mut(),
                                            &addr,
                                        );
                                    }
                                    continue;
                                }

                                // Skip AdGod itself and proxy cores (Clash/FlClash/Mihomo/v2rayN/xray/sing-box)
                                if redirect_tcp && (dst_port == 80 || dst_port == 443) {
                                    let owner = get_owner(
                                        6,
                                        src_port,
                                        Some(src_ip),
                                        Some(dst_port),
                                        false,
                                        is_syn_only,
                                    );
                                    let is_exempt = owner
                                        .as_ref()
                                        .map(|(pid, info)| *pid == self_pid || is_proxy_core_exe(&info.exe_name))
                                        .unwrap_or(false);
                                    if !is_exempt {
                                        let (action, meta) = inspect_and_reflect_ipv4_tcp(
                                            &mut buf[..pkt_len],
                                            &mut addr,
                                            true,
                                            http_port,
                                            https_port,
                                        );
                                        if matches!(
                                            action,
                                            ReflectAction::ReflectedToHttp | ReflectAction::ReflectedToHttps
                                        ) {
                                            if let (Some((_, dst_ip, sp, _)), Some((_, pinfo))) = (meta, owner) {
                                                flow_procs.insert((dst_ip, sp), (pinfo, Instant::now()));
                                                if flow_procs.len() > 8192 {
                                                    flow_procs.retain(|_, (_, ts)| ts.elapsed() < Duration::from_secs(60));
                                                }
                                            }
                                            tcp_cnt.fetch_add(1, Ordering::Relaxed);
                                            unsafe {
                                                (lib_loop.calc_checksums)(
                                                    buf.as_mut_ptr() as *mut c_void,
                                                    recv_len,
                                                    &mut addr,
                                                    0,
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        unsafe {
                            (lib_loop.send)(
                                handle,
                                buf.as_ptr() as *const c_void,
                                recv_len,
                                std::ptr::null_mut(),
                                &addr,
                            );
                        }
                    }
                    tracing::info!("WinDivert capture thread exiting");
                })
                .map_err(|e| format!("启动 WinDivert 线程失败: {e}"))?;

            if let Ok(mut guard) = self.running.lock() {
                *guard = Some(RunningWinDivert {
                    stop_flag,
                    raw_handle: handle,
                    lib,
                    thread: Some(thread),
                });
            }
            Ok(())
        }
    }

    pub fn stop(&self) {
        self.intercepted_proxy_port.store(0, Ordering::Relaxed);
        let taken = self.running.lock().ok().and_then(|mut g| g.take());
        if let Some(mut r) = taken {
            r.stop_flag.store(true, Ordering::Relaxed);
            #[cfg(target_os = "windows")]
            unsafe {
                (r.lib.shutdown)(r.raw_handle, WINDIVERT_SHUTDOWN_BOTH);
                (r.lib.close)(r.raw_handle);
            }
            if let Some(t) = r.thread.take() {
                let _ = t.join();
            }
        }
    }
}

pub fn extract_windivert_zip_to(zip_bytes: &[u8], dest_dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
    let tmp_zip = dest_dir.join("_windivert_tmp.zip");
    std::fs::write(&tmp_zip, zip_bytes).map_err(|e| e.to_string())?;

    let tmp_extract = dest_dir.join("_windivert_extract");
    let _ = std::fs::remove_dir_all(&tmp_extract);
    std::fs::create_dir_all(&tmp_extract).map_err(|e| e.to_string())?;

    #[cfg(target_os = "windows")]
    let status = {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("tar.exe")
            .args([
                "-xf",
                &tmp_zip.to_string_lossy(),
                "-C",
                &tmp_extract.to_string_lossy(),
            ])
            .creation_flags(0x08000000)
            .status()
            .map_err(|e| format!("解压 WinDivert ZIP 失败: {e}"))?
    };
    #[cfg(not(target_os = "windows"))]
    let status = std::process::Command::new("unzip")
        .args([
            "-o",
            &tmp_zip.to_string_lossy(),
            "-d",
            &tmp_extract.to_string_lossy(),
        ])
        .status()
        .map_err(|e| format!("解压 WinDivert ZIP 失败: {e}"))?;

    let _ = std::fs::remove_file(&tmp_zip);
    if !status.success() {
        let _ = std::fs::remove_dir_all(&tmp_extract);
        return Err("解压 WinDivert 安装包失败".into());
    }

    let mut copied = 0usize;
    for entry in walk_find_x64_files(&tmp_extract) {
        if let Some(fname) = entry.file_name() {
            let name = fname.to_string_lossy();
            if name.eq_ignore_ascii_case("WinDivert.dll")
                || name.eq_ignore_ascii_case("WinDivert64.sys")
            {
                std::fs::copy(&entry, dest_dir.join(fname.to_os_string()))
                    .map_err(|e| e.to_string())?;
                copied += 1;
            }
        }
    }
    let _ = std::fs::remove_dir_all(&tmp_extract);

    if copied < 2 {
        return Err("ZIP 包中未找到完整的 x64 WinDivert.dll 与 WinDivert64.sys".into());
    }
    Ok(dest_dir.to_path_buf())
}

fn walk_find_x64_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(root) else {
        return out;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() {
            out.extend(walk_find_x64_files(&p));
        } else {
            let s = p.to_string_lossy().to_ascii_lowercase().replace('\\', "/");
            if s.contains("/x64/") {
                out.push(p);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windivert_address_layout_and_bitfields() {
        assert_eq!(std::mem::size_of::<WinDivertAddress>(), 80);
        let mut addr = WinDivertAddress::default();
        assert!(!addr.is_outbound());
        addr.set_outbound(true);
        assert!(addr.is_outbound());
        assert!(!addr.is_loopback());
        assert!(!addr.is_ipv6());
        addr.set_outbound(false);
        assert!(!addr.is_outbound());
    }

    #[test]
    fn reflects_ipv4_tcp_outbound_and_replies_and_excludes_lan_and_proxy_cores() {
        assert!(is_private_or_lan_ipv4(Ipv4Addr::new(127, 0, 0, 1)));
        assert!(is_private_or_lan_ipv4(Ipv4Addr::new(192, 168, 1, 10)));
        assert!(is_private_or_lan_ipv4(Ipv4Addr::new(10, 0, 0, 5)));
        assert!(!is_private_or_lan_ipv4(Ipv4Addr::new(93, 184, 216, 34)));

        assert!(is_proxy_core_exe("FlClash.exe"));
        assert!(is_proxy_core_exe("mihomo.exe"));
        assert!(is_proxy_core_exe("clash-verge.exe"));
        assert!(is_proxy_core_exe("xray.exe"));
        assert!(is_proxy_core_exe("AdGod.exe"));
        assert!(!is_proxy_core_exe("chrome.exe"));
        assert!(!is_proxy_core_exe("msedge.exe"));

        let expr = build_filter_expr(true, true, 18082, 18083, 18080, Some(7890));
        assert!(expr.contains("udp.DstPort == 443"));
        assert!(expr.contains("tcp.DstPort == 443"));
        assert!(expr.contains("tcp.SrcPort == 18083"));
        assert!(expr.contains("loopback and tcp and (tcp.DstPort == 7890 or tcp.SrcPort == 18080)"));

        // Self-loop guard: upstream == local_proxy_port must NOT add loopback rule
        let self_expr = build_filter_expr(true, true, 18082, 18083, 18080, Some(18080));
        assert!(!self_expr.contains("tcp.DstPort == 18080"));

        // Synthetic 40-byte IPv4/TCP outbound packet: 192.168.1.50:54321 -> 93.184.216.34:443
        let mut pkt = [0u8; 40];
        pkt[0] = 0x45; // IPv4, IHL=5 (20 bytes)
        pkt[9] = 6; // TCP
        pkt[12..16].copy_from_slice(&[192, 168, 1, 50]);
        pkt[16..20].copy_from_slice(&[93, 184, 216, 34]);
        pkt[20..22].copy_from_slice(&54321u16.to_be_bytes());
        pkt[22..24].copy_from_slice(&443u16.to_be_bytes());

        let mut addr = WinDivertAddress::default();
        addr.set_outbound(true);
        let (act, meta) = inspect_and_reflect_ipv4_tcp(&mut pkt, &mut addr, true, 18082, 18083);
        assert_eq!(act, ReflectAction::ReflectedToHttps);
        assert!(!addr.is_outbound());
        assert_eq!(&pkt[12..16], &[93, 184, 216, 34]);
        assert_eq!(&pkt[16..20], &[192, 168, 1, 50]);
        assert_eq!(u16::from_be_bytes([pkt[22], pkt[23]]), 18083);
        assert_eq!(meta.unwrap().1, Ipv4Addr::new(93, 184, 216, 34));

        // Now simulate proxy reply: 192.168.1.50:18083 -> 93.184.216.34:54321
        let mut reply = [0u8; 40];
        reply[0] = 0x45;
        reply[9] = 6;
        reply[12..16].copy_from_slice(&[192, 168, 1, 50]);
        reply[16..20].copy_from_slice(&[93, 184, 216, 34]);
        reply[20..22].copy_from_slice(&18083u16.to_be_bytes());
        reply[22..24].copy_from_slice(&54321u16.to_be_bytes());
        let mut raddr = WinDivertAddress::default();
        raddr.set_outbound(true);
        let (ract, _) = inspect_and_reflect_ipv4_tcp(&mut reply, &mut raddr, true, 18082, 18083);
        assert_eq!(ract, ReflectAction::ReflectedFromProxy);
        assert!(!raddr.is_outbound());
        assert_eq!(&reply[12..16], &[93, 184, 216, 34]);
        assert_eq!(&reply[16..20], &[192, 168, 1, 50]);
        assert_eq!(u16::from_be_bytes([reply[20], reply[21]]), 443);

        // LAN packet is untouched
        let mut lan = [0u8; 40];
        lan[0] = 0x45;
        lan[9] = 6;
        lan[12..16].copy_from_slice(&[192, 168, 1, 50]);
        lan[16..20].copy_from_slice(&[192, 168, 1, 1]);
        lan[20..22].copy_from_slice(&54321u16.to_be_bytes());
        lan[22..24].copy_from_slice(&80u16.to_be_bytes());
        let mut laddr = WinDivertAddress::default();
        laddr.set_outbound(true);
        let (lact, _) = inspect_and_reflect_ipv4_tcp(&mut lan, &mut laddr, true, 18082, 18083);
        assert_eq!(lact, ReflectAction::PassThrough);
        assert!(laddr.is_outbound());
    }

    #[test]
    fn loopback_proxy_nat_redirects_client_and_preserves_exempt_and_existing_flows() {
        let make_pkt = |src_port: u16, dst_port: u16, flags: u8| -> [u8; 40] {
            let mut p = [0u8; 40];
            p[0] = 0x45; // IPv4, IHL=5
            p[9] = 6; // TCP
            p[12..16].copy_from_slice(&[127, 0, 0, 1]);
            p[16..20].copy_from_slice(&[127, 0, 0, 1]);
            p[20..22].copy_from_slice(&src_port.to_be_bytes());
            p[22..24].copy_from_slice(&dst_port.to_be_bytes());
            p[33] = flags;
            p
        };

        let mut addr = WinDivertAddress::default();
        addr.bitfields |= (1 << 17) | (1 << 18); // Outbound + Loopback
        let nat: DashMap<u16, (u16, Instant)> = DashMap::new();

        // 1. Allowed browser SYN 54321 -> 7890 redirected to 18080
        let mut syn = make_pkt(54321, 7890, 0x02);
        let a = inspect_and_nat_ipv4_loopback_tcp(&mut syn, &addr, 18080, 7890, &nat, |_, _, _| true);
        assert_eq!(a, ReflectAction::LoopbackToLocalProxy);
        assert_eq!(u16::from_be_bytes([syn[22], syn[23]]), 18080);
        assert!(addr.is_loopback() && addr.is_outbound());

        // 2. Subsequent PSH/ACK 54321 -> 7890 keeps redirecting to 18080
        let mut psh = make_pkt(54321, 7890, 0x18);
        let a = inspect_and_nat_ipv4_loopback_tcp(&mut psh, &addr, 18080, 7890, &nat, |_, _, _| {
            panic!("callback must not run for non-SYN");
        });
        assert_eq!(a, ReflectAction::LoopbackToLocalProxy);
        assert_eq!(u16::from_be_bytes([psh[22], psh[23]]), 18080);

        // 3. AdGod reply 18080 -> 54321 rewrites src_port back to 7890
        let mut rep = make_pkt(18080, 54321, 0x12);
        let a = inspect_and_nat_ipv4_loopback_tcp(&mut rep, &addr, 18080, 7890, &nat, |_, _, _| false);
        assert_eq!(a, ReflectAction::LoopbackFromLocalProxy);
        assert_eq!(u16::from_be_bytes([rep[20], rep[21]]), 7890);

        // 4. Exempt / AdGod SYN reusing 54321 clears nat entry and passes through untouched
        let mut adgod_syn = make_pkt(54321, 7890, 0x02);
        let a = inspect_and_nat_ipv4_loopback_tcp(&mut adgod_syn, &addr, 18080, 7890, &nat, |_, _, _| false);
        assert_eq!(a, ReflectAction::PassThrough);
        assert_eq!(u16::from_be_bytes([adgod_syn[22], adgod_syn[23]]), 7890);
        assert!(!nat.contains_key(&54321));

        // 5. Pre-existing non-SYN 52089 -> 7890 passes through untouched
        let mut existing = make_pkt(52089, 7890, 0x18);
        let a = inspect_and_nat_ipv4_loopback_tcp(&mut existing, &addr, 18080, 7890, &nat, |_, _, _| true);
        assert_eq!(a, ReflectAction::PassThrough);
        assert_eq!(u16::from_be_bytes([existing[22], existing[23]]), 7890);

        // 6. Direct connection reply 18080 -> 59999 (not in nat) passes through untouched
        let mut direct_rep = make_pkt(18080, 59999, 0x18);
        let a = inspect_and_nat_ipv4_loopback_tcp(&mut direct_rep, &addr, 18080, 7890, &nat, |_, _, _| true);
        assert_eq!(a, ReflectAction::PassThrough);
        assert_eq!(u16::from_be_bytes([direct_rep[20], direct_rep[21]]), 18080);
    }
}
