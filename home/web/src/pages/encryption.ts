import { apiFetch, esc, toast } from "../api";
import { isZh, t } from "../i18n";

export async function renderEncryptionPage(container: HTMLElement): Promise<void> {
  let info: any;
  try {
    info = await apiFetch("/control/tls/status");
  } catch (e: any) {
    container.innerHTML = `<div class="notice err">${esc(e.message)}</div>`;
    return;
  }
  const c = info.config;
  const v = info.validation || {};

  container.innerHTML = `
    <div class="card mb-3">
      <div class="card-header">
        <h3 class="card-title">${isZh() ? "TLS 加密与 DoH / DoT / DoQ" : "TLS Encryption (DoH / DoT / DoQ)"}</h3>
        <button class="btn btn-sm" id="tls-selfsign">${isZh() ? "一键生成局域网自签证书" : "Generate Self-Signed LAN Cert"}</button>
      </div>
      ${
        v.validPair
          ? `<div class="notice ok mb-3"><b>${isZh() ? "证书与私钥匹配有效" : "Certificate & key valid"}</b> — ${esc(v.subject || "")} (${esc(v.notAfter || "")})</div>`
          : v.warning
          ? `<div class="notice err mb-3">${esc(v.warning)}</div>`
          : `<div class="notice mb-3">${isZh() ? "未启用加密证书。可粘贴证书/私钥 PEM、指定证书文件路径，或一键生成局域网测试证书。" : "TLS not configured yet. Paste PEM, specify paths, or generate a LAN self-signed certificate."}</div>`
      }
      <div class="row mb-3" style="gap:20px;">
        <label class="switch"><input type="checkbox" id="t-en" ${c.enabled ? "checked" : ""} /><span>${isZh() ? "启用加密 (HTTPS / DoH / DoT)" : "Enable Encryption"}</span></label>
        <label class="switch"><input type="checkbox" id="t-plain" ${c.allow_unencrypted_doh ? "checked" : ""} /><span>${isZh() ? "允许局域网 HTTP DoH (反代场景)" : "Allow plain HTTP DoH"}</span></label>
      </div>
      <div class="grid-4 mb-2">
        <div class="field"><label>${isZh() ? "域名 / Server Name" : "Server Name"}</label><input class="input mono" id="t-sn" value="${esc(c.server_name || "")}" placeholder="adgod-home.local" /></div>
        <div class="field"><label>HTTPS / DoH ${isZh() ? "端口" : "Port"}</label><input class="input mono" id="t-https" type="number" value="${c.port_https}" /></div>
        <div class="field"><label>DoT ${isZh() ? "端口" : "Port"}</label><input class="input mono" id="t-dot" type="number" value="${c.port_dns_over_tls}" /></div>
        <div class="field"><label>DoQ ${isZh() ? "端口" : "Port"} ${info.doqSupported ? "" : "(disabled)"}</label><input class="input mono" id="t-doq" type="number" value="${c.port_dns_over_quic}" ${info.doqSupported ? "" : "disabled"} /></div>
      </div>
      <div class="grid-2">
        <div class="field"><label>${isZh() ? "证书文件路径（可选）" : "Certificate File Path"}</label><input class="input mono" id="t-cpath" value="${esc(c.certificate_path || "")}" placeholder="/opt/adgod-home/conf/fullchain.pem" /></div>
        <div class="field"><label>${isZh() ? "私钥文件路径（可选）" : "Private Key File Path"}</label><input class="input mono" id="t-kpath" value="${esc(c.private_key_path || "")}" placeholder="/opt/adgod-home/conf/privkey.pem" /></div>
      </div>
      <div class="grid-2">
        <div class="field"><label>${isZh() ? "证书链 PEM（可选，留空保留现有）" : "Certificate Chain PEM"}</label><textarea class="textarea" id="t-cpem" placeholder="-----BEGIN CERTIFICATE-----"></textarea></div>
        <div class="field"><label>${isZh() ? "私钥 PEM（可选，留空保留现有）" : "Private Key PEM"}</label><textarea class="textarea" id="t-kpem" placeholder="-----BEGIN PRIVATE KEY-----"></textarea></div>
      </div>
      <div id="tls-val-out" class="mb-2"></div>
      <div class="row" style="justify-content:flex-end;">
        <button class="btn" id="tls-validate">${isZh() ? "校验证书" : "Validate"}</button>
        <button class="btn btn-primary" id="tls-save">${esc(t("save"))}</button>
      </div>
    </div>
  `;

  container.querySelector("#tls-selfsign")?.addEventListener("click", async () => {
    const hostname = (container.querySelector("#t-sn") as HTMLInputElement).value.trim() || "adgod-home.local";
    try {
      await apiFetch("/control/tls/generate_self_signed", {
        method: "POST",
        body: JSON.stringify({ hostname, extra_ips: [] }),
      });
      toast(isZh() ? "已生成并启用自签证书" : "Self-signed certificate generated & enabled");
      renderEncryptionPage(container);
    } catch (e: any) {
      toast(e.message, true);
    }
  });

  container.querySelector("#tls-validate")?.addEventListener("click", async () => {
    const cert = (container.querySelector("#t-cpem") as HTMLTextAreaElement).value;
    const key = (container.querySelector("#t-kpem") as HTMLTextAreaElement).value;
    const out = container.querySelector("#tls-val-out") as HTMLElement;
    const res = await apiFetch("/control/tls/validate", {
      method: "POST",
      body: JSON.stringify({ certificate_chain: cert, private_key: key }),
    });
    out.innerHTML = `<div class="notice ${res.validPair ? "ok" : "err"}">${res.validPair ? "OK — " + esc(res.subject) : esc(res.warning)}</div>`;
  });

  container.querySelector("#tls-save")?.addEventListener("click", async () => {
    const payload = {
      enabled: (container.querySelector("#t-en") as HTMLInputElement).checked,
      server_name: (container.querySelector("#t-sn") as HTMLInputElement).value.trim(),
      force_https: false,
      port_https: parseInt((container.querySelector("#t-https") as HTMLInputElement).value, 10) || 443,
      port_dns_over_tls: parseInt((container.querySelector("#t-dot") as HTMLInputElement).value, 10) || 853,
      port_dns_over_quic: parseInt((container.querySelector("#t-doq") as HTMLInputElement).value, 10) || 853,
      allow_unencrypted_doh: (container.querySelector("#t-plain") as HTMLInputElement).checked,
      certificate_path: (container.querySelector("#t-cpath") as HTMLInputElement).value.trim(),
      private_key_path: (container.querySelector("#t-kpath") as HTMLInputElement).value.trim(),
      certificate_chain: (container.querySelector("#t-cpem") as HTMLTextAreaElement).value,
      private_key: (container.querySelector("#t-kpem") as HTMLTextAreaElement).value,
    };
    try {
      await apiFetch("/control/tls/configure", { method: "POST", body: JSON.stringify(payload) });
      toast(t("saved"));
      renderEncryptionPage(container);
    } catch (e: any) {
      toast(e.message, true);
    }
  });
}
