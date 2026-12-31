export function esc(val: unknown): string {
  const s = val == null ? "" : String(val);
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

export function toast(message: string, isError = false): void {
  let box = document.getElementById("toast-box");
  if (!box) {
    box = document.createElement("div");
    box.id = "toast-box";
    box.className = "toast-container";
    document.body.appendChild(box);
  }
  const el = document.createElement("div");
  el.className = isError ? "toast error" : "toast";
  el.textContent = message;
  box.appendChild(el);
  setTimeout(() => el.remove(), 3400);
}

export async function apiFetch<T = any>(path: string, opts: RequestInit = {}): Promise<T> {
  const headers: Record<string, string> = {
    ...(opts.headers as Record<string, string> | undefined),
  };
  if (opts.body && !headers["Content-Type"]) {
    headers["Content-Type"] = "application/json";
  }
  const resp = await fetch(path, {
    credentials: "same-origin",
    ...opts,
    headers,
  });
  const text = await resp.text();
  let data: any = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = { raw: text };
  }
  if (!resp.ok) {
    const errMsg = data?.error || data?.message || `HTTP ${resp.status}`;
    const err = new Error(errMsg) as Error & { status?: number };
    err.status = resp.status;
    throw err;
  }
  return data as T;
}

export function fmtNum(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 10_000) return `${(n / 1_000).toFixed(1)}k`;
  return n.toLocaleString();
}

export function fmtPct(part: number, total: number): string {
  if (total <= 0) return "0%";
  const pct = Math.min(100, (part / total) * 100);
  return `${pct.toFixed(pct >= 10 ? 1 : 2)}%`;
}

export function fmtTimeShort(iso: string): string {
  try {
    const d = new Date(iso);
    return d.toLocaleTimeString([], { hour12: false, hour: "2-digit", minute: "2-digit", second: "2-digit" });
  } catch {
    return iso;
  }
}

export function fmtBucketLabel(bucketHour: number, range: string): string {
  const d = new Date(bucketHour * 3600 * 1000);
  if (range === "24h") {
    return `${String(d.getHours()).padStart(2, "0")}:00`;
  }
  return `${d.getMonth() + 1}/${d.getDate()}`;
}

export async function copyText(text: string, okMsg: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
    toast(okMsg);
  } catch {
    const ta = document.createElement("textarea");
    ta.value = text;
    document.body.appendChild(ta);
    ta.select();
    document.execCommand("copy");
    ta.remove();
    toast(okMsg);
  }
}

export function openDialog(title: string, bodyHtml: string, onMount?: (dlg: HTMLDialogElement) => void): HTMLDialogElement {
  const dlg = document.createElement("dialog");
  dlg.innerHTML = `
    <div class="dialog-head">
      <h3>${esc(title)}</h3>
      <button type="button" class="btn btn-ghost btn-sm" data-close-dlg>&times;</button>
    </div>
    <div class="dialog-body">${bodyHtml}</div>
  `;
  document.body.appendChild(dlg);
  const close = () => {
    dlg.close();
    dlg.remove();
  };
  dlg.querySelector("[data-close-dlg]")?.addEventListener("click", close);
  dlg.addEventListener("click", (e) => {
    if (e.target === dlg) close();
  });
  dlg.addEventListener("close", () => dlg.remove());
  dlg.showModal();
  if (onMount) onMount(dlg);
  return dlg;
}
