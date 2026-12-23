import type { ToastMessage } from "../hooks/useAdGod";
import { CheckCircle2, AlertCircle, Info } from "lucide-react";

export function ToastHost({ toasts }: { toasts: ToastMessage[] }) {
  if (toasts.length === 0) return null;
  return (
    <div className="toast-host" aria-live="polite">
      {toasts.map((t) => (
        <div key={t.id} className={`toast ${t.kind}`}>
          {t.kind === "ok" && <CheckCircle2 size={15} style={{ color: "var(--accent)" }} />}
          {t.kind === "err" && <AlertCircle size={15} style={{ color: "var(--danger)" }} />}
          {t.kind === "info" && <Info size={15} style={{ color: "var(--info)" }} />}
          <span>{t.text}</span>
        </div>
      ))}
    </div>
  );
}
