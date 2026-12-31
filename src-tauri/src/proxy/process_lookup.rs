use dashmap::DashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct ProcessInfo {
    pub exe_name: String,
    pub exe_path: String,
}

#[derive(Clone)]
pub struct ProcessLookup {
    cache: Arc<DashMap<u16, (Option<u32>, ProcessInfo, Instant)>>,
}

impl Default for ProcessLookup {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessLookup {
    pub fn new() -> Self {
        Self {
            cache: Arc::new(DashMap::new()),
        }
    }

    pub fn lookup(&self, peer_addr: SocketAddr) -> ProcessInfo {
        self.lookup_with_pid(peer_addr).1
    }

    pub fn lookup_with_pid(&self, peer_addr: SocketAddr) -> (Option<u32>, ProcessInfo) {
        let port = peer_addr.port();
        if let Some(entry) = self.cache.get(&port) {
            if entry.2.elapsed() < Duration::from_secs(2) {
                return (entry.0, entry.1.clone());
            }
        }

        let (pid, info) = match lookup_native(peer_addr) {
            Some((p, i)) => (Some(p), i),
            None => (
                None,
                ProcessInfo {
                    exe_name: "Unknown App".to_string(),
                    exe_path: String::new(),
                },
            ),
        };
        self.cache.insert(port, (pid, info.clone(), Instant::now()));
        if self.cache.len() > 2048 {
            self.cache
                .retain(|_, (_, _, ts)| ts.elapsed() < Duration::from_secs(10));
        }
        (pid, info)
    }
}

#[cfg(target_os = "windows")]
fn lookup_native(peer_addr: SocketAddr) -> Option<(u32, ProcessInfo)> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCP6TABLE_OWNER_PID, MIB_TCPTABLE_OWNER_PID,
        TCP_TABLE_OWNER_PID_ALL,
    };
    use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    let target_port_be = peer_addr.port().to_be() as u32;
    let mut pid: Option<u32> = None;

    unsafe {
        if peer_addr.is_ipv4() {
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
                let mut buf = vec![0u8; size as usize + 512];
                let mut actual = buf.len() as u32;
                let res = GetExtendedTcpTable(
                    Some(buf.as_mut_ptr() as *mut _),
                    &mut actual,
                    false,
                    AF_INET.0 as u32,
                    TCP_TABLE_OWNER_PID_ALL,
                    0,
                );
                if res == 0 {
                    let table = &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
                    let rows = std::slice::from_raw_parts(
                        table.table.as_ptr(),
                        table.dwNumEntries as usize,
                    );
                    for row in rows {
                        if (row.dwLocalPort & 0xFFFF) == target_port_be && row.dwOwningPid > 0 {
                            pid = Some(row.dwOwningPid);
                            break;
                        }
                    }
                }
            }
        } else {
            let mut size: u32 = 0;
            let _ = GetExtendedTcpTable(
                None,
                &mut size,
                false,
                AF_INET6.0 as u32,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            );
            if size > 0 {
                let mut buf = vec![0u8; size as usize + 512];
                let mut actual = buf.len() as u32;
                let res = GetExtendedTcpTable(
                    Some(buf.as_mut_ptr() as *mut _),
                    &mut actual,
                    false,
                    AF_INET6.0 as u32,
                    TCP_TABLE_OWNER_PID_ALL,
                    0,
                );
                if res == 0 {
                    let table = &*(buf.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID);
                    let rows = std::slice::from_raw_parts(
                        table.table.as_ptr(),
                        table.dwNumEntries as usize,
                    );
                    for row in rows {
                        if (row.dwLocalPort & 0xFFFF) == target_port_be && row.dwOwningPid > 0 {
                            pid = Some(row.dwOwningPid);
                            break;
                        }
                    }
                }
            }
        }

        let found_pid = pid?;
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, found_pid).ok()?;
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
            return None;
        }
        let exe_path = String::from_utf16_lossy(&path_buf[..path_len as usize]);
        let exe_name = std::path::Path::new(&exe_path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| exe_path.clone());
        Some((found_pid, ProcessInfo { exe_name, exe_path }))
    }
}

#[cfg(not(target_os = "windows"))]
fn lookup_native(_peer_addr: SocketAddr) -> Option<(u32, ProcessInfo)> {
    None
}
