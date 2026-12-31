import { apiFetch, esc, toast } from "../api";
import { isZh, t } from "../i18n";
import { ICON_LOGO } from "../icons";

interface IfaceData {
  web_port: number;
  dns_port: number;
  interfaces: Record<string, { name: string; ip_addresses: string[] }>;
}

export async function renderSetupPage(container: HTMLElement, onDone: () => void): Promise<void> {
  let step = 0;
  let webIp = "0.0.0.0";
  let webPort = 3000;
  let dnsIp = "0.0.0.0";
  let dnsPort = 53;
  let username = "admin";
  let password = "";
  let password2 = "";
  let checkMsg = "";
  let checkOk = true;
  let ifaces: IfaceData = { web_port: 3000, dns_port: 53, interfaces: {} };

  try {
    ifaces = await apiFetch<IfaceData>("/control/install/get_addresses");
    webPort = ifaces.web_port || 3000;
    dnsPort = ifaces.dns_port || 53;
  } catch {
    // ignore
  }

  const ipOptions = (): string[] => {
    const opts = new Set<string>(["0.0.0.0"]);
    Object.values(ifaces.interfaces).forEach((i) => i.ip_addresses.forEach((ip) => opts.add(ip)));
    return Array.from(opts);
  };

  const draw = () => {
    const ips = ipOptions();
    const bars = [0, 1, 2, 3, 4]
      .map((i) => `<div class="step-bar ${i <= step ? "done" : ""}"></div>`)
      .join("");

    let body = "";
    if (step === 0) {
      body = `
        <div style="text-align:center;padding:10px 0 18px;">
          <div style="display:inline-flex;width:54px;height:54px;margin-bottom:12px;">${ICON_LOGO.replace('class="brand-logo"', 'style="width:54px;height:54px"')}</div>
          <h2 style="margin:0 0 8px;">${esc(t("setupWelcome"))}</h2>
          <p class="muted" style="margin:0 auto;max-width:440px;">${esc(t("setupSubtitle"))}</p>
        </div>
        <div class="grid-3 mt-2">
          <div class="notice"><b>DoH / DoT / DoQ</b><div class="muted small mt-1">${isZh() ? "多协议加密 DNS 解析与缓存加速" : "Encrypted DNS & optimistic caching"}</div></div>
          <div class="notice"><b>${isZh() ? "OpenWrt 共存" : "OpenWrt Ready"}</b><div class="muted small mt-1">${isZh() ? "支持 5353 串联与域名分流" : "5353 chaining & split routing"}</div></div>
          <div class="notice"><b>${isZh() ? "低内存 Rust 内核" : "Low-RAM Rust"}</b><div class="muted small mt-1">${isZh() ? "无 GC 峰值，适配 128MB 路由" : "No GC spikes for 128MB routers"}</div></div>
        </div>
        <div class="row mt-3" style="justify-content:flex-end;">
          <button class="btn btn-primary" id="btn-next">${esc(t("setupNext"))}</button>
        </div>
      `;
    } else if (step === 1) {
      body = `
        <h3 style="margin:0 0 6px;">${isZh() ? "监听网卡与端口" : "Network Interfaces & Ports"}</h3>
        <p class="muted small" style="margin:0 0 14px;">${isZh() ? "OpenWrt / 与 dnsmasq 共存时可将 DNS 端口设为 5353。" : "Use port 5353 when chaining behind dnsmasq on OpenWrt."}</p>
        <div class="grid-2">
          <div class="field">
            <label>${isZh() ? "管理界面监听 IP" : "Web Admin Listen IP"}</label>
            <select class="select" id="w-ip">${ips.map((ip) => `<option value="${esc(ip)}" ${ip === webIp ? "selected" : ""}>${esc(ip)}${ip === "0.0.0.0" ? (isZh() ? " (全部接口)" : " (All)") : ""}</option>`).join("")}</select>
          </div>
          <div class="field">
            <label>${isZh() ? "管理界面端口" : "Web Admin Port"}</label>
            <input class="input" id="w-port" type="number" min="1" max="65535" value="${webPort}" />
          </div>
          <div class="field">
            <label>${isZh() ? "DNS 服务监听 IP" : "DNS Server Listen IP"}</label>
            <select class="select" id="d-ip">${ips.map((ip) => `<option value="${esc(ip)}" ${ip === dnsIp ? "selected" : ""}>${esc(ip)}${ip === "0.0.0.0" ? (isZh() ? " (全部接口)" : " (All)") : ""}</option>`).join("")}</select>
          </div>
          <div class="field">
            <label>${isZh() ? "DNS 服务端口" : "DNS Server Port"}</label>
            <input class="input" id="d-port" type="number" min="1" max="65535" value="${dnsPort}" />
          </div>
        </div>
        <div class="row mt-1">
          <button class="btn" id="btn-check">${esc(t("setupCheckPorts"))}</button>
          ${checkMsg ? `<span class="small ${checkOk ? "text-accent" : "text-danger"}">${esc(checkMsg)}</span>` : ""}
        </div>
        <div class="space-between mt-3">
          <button class="btn" id="btn-back">${esc(t("setupBack"))}</button>
          <button class="btn btn-primary" id="btn-next">${esc(t("setupNext"))}</button>
        </div>
      `;
    } else if (step === 2) {
      body = `
        <h3 style="margin:0 0 6px;">${isZh() ? "创建管理员账号" : "Create Admin Account"}</h3>
        <p class="muted small" style="margin:0 0 14px;">${isZh() ? "密码使用 Argon2id 加密保存，至少 6 位。" : "Password is stored using Argon2id (minimum 6 characters)."}</p>
        <div class="field">
          <label>${esc(t("username"))}</label>
          <input class="input" id="s-user" value="${esc(username)}" autocomplete="username" />
        </div>
        <div class="grid-2">
          <div class="field">
            <label>${esc(t("password"))}</label>
            <input class="input" id="s-pass" type="password" value="${esc(password)}" autocomplete="new-password" />
          </div>
          <div class="field">
            <label>${isZh() ? "确认密码" : "Confirm Password"}</label>
            <input class="input" id="s-pass2" type="password" value="${esc(password2)}" autocomplete="new-password" />
          </div>
        </div>
        <div class="space-between mt-3">
          <button class="btn" id="btn-back">${esc(t("setupBack"))}</button>
          <button class="btn btn-primary" id="btn-next">${esc(t("setupNext"))}</button>
        </div>
      `;
    } else if (step === 3) {
      const sampleIp = ips.find((x) => x !== "0.0.0.0" && !x.startsWith("127.") && !x.includes(":")) || "192.168.1.10";
      body = `
        <h3 style="margin:0 0 6px;">${isZh() ? "设备接入预览" : "Configure Your Devices"}</h3>
        <p class="muted small" style="margin:0 0 14px;">${isZh() ? "初始化后，将路由器 DHCP 下发的 DNS 或终端设备 DNS 指向此服务器：" : "After setup, point your router DHCP or devices to this server:"}</p>
        <pre class="code-box">DNS Server : ${esc(sampleIp)}:${dnsPort}
Web Console: http://${esc(sampleIp)}:${webPort}
DoH URL    : http://${esc(sampleIp)}:${webPort}/dns-query (TLS 可在控制台启用 HTTPS/DoT/DoQ)</pre>
        <div class="notice mt-2">${isZh() ? "提示：在 <b>AdGod Desktop</b> 或 <b>AdGod for Android</b> 中可直接填写上述地址或通过局域网 <code>/api/v1/info</code> 自动识别。" : "Tip: AdGod Desktop and Android can consume <code>/api/v1/info</code> on your LAN."}</div>
        <div class="space-between mt-3">
          <button class="btn" id="btn-back">${esc(t("setupBack"))}</button>
          <button class="btn btn-primary" id="btn-next">${esc(t("setupNext"))}</button>
        </div>
      `;
    } else {
      body = `
        <h3 style="margin:0 0 8px;">${isZh() ? "确认并启动 AdGod Home" : "Ready to Launch AdGod Home"}</h3>
        <div class="notice ok">
          <div><b>${isZh() ? "管理界面" : "Web Admin"}:</b> <span class="mono">${esc(webIp)}:${webPort}</span></div>
          <div class="mt-1"><b>DNS:</b> <span class="mono">${esc(dnsIp)}:${dnsPort}</span> (UDP / TCP)</div>
          <div class="mt-1"><b>${esc(t("username"))}:</b> <span class="mono">${esc(username)}</span></div>
        </div>
        <div class="space-between mt-3">
          <button class="btn" id="btn-back">${esc(t("setupBack"))}</button>
          <button class="btn btn-primary" id="btn-finish">${esc(t("setupFinish"))}</button>
        </div>
      `;
    }

    container.innerHTML = `
      <div class="center-page">
        <div class="setup-card">
          <div class="stepper">${bars}</div>
          ${body}
        </div>
      </div>
    `;

    const captureStepInputs = () => {
      const wip = container.querySelector("#w-ip") as HTMLSelectElement | null;
      if (wip) webIp = wip.value;
      const wp = container.querySelector("#w-port") as HTMLInputElement | null;
      if (wp) webPort = parseInt(wp.value, 10) || 3000;
      const dip = container.querySelector("#d-ip") as HTMLSelectElement | null;
      if (dip) dnsIp = dip.value;
      const dp = container.querySelector("#d-port") as HTMLInputElement | null;
      if (dp) dnsPort = parseInt(dp.value, 10) || 53;
      const u = container.querySelector("#s-user") as HTMLInputElement | null;
      if (u) username = u.value.trim();
      const p1 = container.querySelector("#s-pass") as HTMLInputElement | null;
      if (p1) password = p1.value;
      const p2 = container.querySelector("#s-pass2") as HTMLInputElement | null;
      if (p2) password2 = p2.value;
    };

    container.querySelector("#btn-back")?.addEventListener("click", () => {
      captureStepInputs();
      step = Math.max(0, step - 1);
      draw();
    });

    container.querySelector("#btn-check")?.addEventListener("click", async () => {
      captureStepInputs();
      try {
        const res = await apiFetch("/control/install/check_config", {
          method: "POST",
          body: JSON.stringify({
            web: { ip: webIp, port: webPort },
            dns: { ip: dnsIp, port: dnsPort },
          }),
        });
        const wOk = res.web.status === "OK";
        const dOk = res.dns.status === "OK";
        checkOk = wOk && dOk;
        checkMsg = checkOk
          ? isZh() ? "端口检测通过！" : "All ports are available!"
          : `Web: ${res.web.status} | DNS: ${res.dns.status}`;
      } catch (e: any) {
        checkOk = false;
        checkMsg = e.message;
      }
      draw();
    });

    container.querySelector("#btn-next")?.addEventListener("click", () => {
      captureStepInputs();
      if (step === 2) {
        if (!username) return toast(isZh() ? "用户名不能为空" : "Username is required", true);
        if (password.length < 6) return toast(isZh() ? "密码至少需要 6 位" : "Password must be at least 6 chars", true);
        if (password !== password2) return toast(isZh() ? "两次输入的密码不一致" : "Passwords do not match", true);
      }
      step = Math.min(4, step + 1);
      draw();
    });

    container.querySelector("#btn-finish")?.addEventListener("click", async (ev) => {
      const btn = ev.currentTarget as HTMLButtonElement;
      btn.disabled = true;
      try {
        const res = await apiFetch("/control/install/configure", {
          method: "POST",
          body: JSON.stringify({
            web: { ip: webIp, port: webPort },
            dns: { ip: dnsIp, port: dnsPort },
            username,
            password,
          }),
        });
        toast(isZh() ? "初始化完成！" : "Setup complete!");
        const curPort = parseInt(location.port || (location.protocol === "https:" ? "443" : "80"), 10);
        if (webPort !== curPort) {
          setTimeout(() => {
            location.href = `${location.protocol}//${location.hostname}:${webPort}/`;
          }, 900);
        } else if (res.ok) {
          onDone();
        }
      } catch (e: any) {
        toast(e.message, true);
        btn.disabled = false;
      }
    });
  };

  draw();
}
