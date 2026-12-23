import type { ReactNode } from "react";

interface MetricCardProps {
  label: string;
  value: string;
  icon: ReactNode;
  tintBg: string;
  tintColor: string;
  sub?: string;
}

export function MetricCard({
  label,
  value,
  icon,
  tintBg,
  tintColor,
  sub,
}: MetricCardProps) {
  return (
    <div className="metric-card">
      <div className="metric-head">
        <span>{label}</span>
        <span className="metric-icon-box" style={{ background: tintBg, color: tintColor }}>
          {icon}
        </span>
      </div>
      <div className="metric-value">{value}</div>
      {sub && <div style={{ fontSize: 11.5, color: "var(--text-muted)" }}>{sub}</div>}
    </div>
  );
}
