import { useMemo } from "react";
import { ShieldAlert } from "lucide-react";
import { useExtTheme } from "../shared/useExtTheme";

export function BlockedApp() {
  useExtTheme("dark");

  const { targetUrl, domain } = useMemo(() => {
    const params = new URLSearchParams(location.search);
    const url = params.get("url") || document.referrer || "";
    let host = "";
    try {
      host = url ? new URL(url).hostname : "Unknown Threat Domain";
    } catch {
      host = url || "Unknown Threat Domain";
    }
    return { targetUrl: url, domain: host };
  }, []);

  const proceed = async () => {
    await chrome.runtime.sendMessage({ type: "BYPASS_THREAT", domain, url: targetUrl });
    if (targetUrl && /^https?:\/\//i.test(targetUrl)) {
      location.href = targetUrl;
    } else {
      history.back();
    }
  };

  return (
    <div
      style={{
        minHeight: "100vh",
        display: "grid",
        placeItems: "center",
        padding: 24,
        background: "radial-gradient(circle at top, rgba(229,83,75,0.22), transparent 55%), #141518",
      }}
    >
      <div
        className="card"
        style={{
          maxWidth: 520,
          width: "100%",
          textAlign: "center",
          padding: 36,
          borderColor: "rgba(229, 83, 75, 0.45)",
        }}
      >
        <ShieldAlert size={56} style={{ color: "var(--danger)", marginBottom: 14 }} />
        <h1 style={{ margin: "0 0 10px", fontSize: 22, color: "#ff7b72" }}>
          此网站已被 AdGod 浏览安全拦截
        </h1>
        <p style={{ margin: "0 0 16px", color: "var(--text-secondary)", lineHeight: 1.6 }}>
          目标域名 <strong>{domain}</strong> 位于恶意软件、钓鱼或高危挖矿黑名单中。
        </p>
        {targetUrl && (
          <div
            className="mono"
            style={{
              padding: "9px 12px",
              borderRadius: 8,
              background: "rgba(0,0,0,0.35)",
              fontSize: 12,
              wordBreak: "break-all",
              color: "#fca5a5",
              marginBottom: 22,
            }}
          >
            {targetUrl}
          </div>
        )}
        <div className="row" style={{ justifyContent: "center", gap: 12 }}>
          <button
            type="button"
            className="btn btn-primary"
            onClick={() => (history.length > 1 ? history.back() : window.close())}
          >
            返回安全页面
          </button>
          <button type="button" className="btn btn-danger" onClick={proceed}>
            仍然访问（临时放行 15 分钟）
          </button>
        </div>
      </div>
    </div>
  );
}
