import type { HourlyPoint } from "../types/ipc";

interface TrendChartProps {
  points: HourlyPoint[];
  height?: number;
}

export function TrendChart({ points, height = 160 }: TrendChartProps) {
  const width = 680;
  const padX = 28;
  const padY = 18;
  const chartW = width - padX * 2;
  const chartH = height - padY * 2;

  const series = points.length > 0 ? points : [];
  const totals = series.map((p) => p.adsBlocked + p.trackersBlocked + p.threatsBlocked + p.dnsBlocked);
  const maxVal = Math.max(10, ...totals);

  const toCoords = (vals: number[]) =>
    vals.map((v, i) => {
      const x = vals.length === 1 ? padX + chartW / 2 : padX + (i / (vals.length - 1)) * chartW;
      const y = padY + chartH - (v / maxVal) * chartH;
      return [x, y] as const;
    });

  const coords = toCoords(totals);
  const linePath = coords
    .map(([x, y], i) => `${i === 0 ? "M" : "L"} ${x.toFixed(1)} ${y.toFixed(1)}`)
    .join(" ");
  const areaPath =
    coords.length > 0
      ? `${linePath} L ${coords[coords.length - 1][0].toFixed(1)} ${(padY + chartH).toFixed(1)} L ${coords[0][0].toFixed(1)} ${(padY + chartH).toFixed(1)} Z`
      : "";

  const gridLines = [0, 0.5, 1];

  return (
    <div style={{ width: "100%", overflow: "hidden" }}>
      <svg viewBox={`0 0 ${width} ${height}`} width="100%" height={height} preserveAspectRatio="none">
        <defs>
          <linearGradient id="rgTrendFill" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="var(--accent)" stopOpacity="0.32" />
            <stop offset="100%" stopColor="var(--accent)" stopOpacity="0.02" />
          </linearGradient>
        </defs>

        {gridLines.map((g) => {
          const y = padY + chartH * (1 - g);
          return (
            <line
              key={g}
              x1={padX}
              x2={width - padX}
              y1={y}
              y2={y}
              stroke="var(--border)"
              strokeDasharray={g === 0 ? undefined : "4 4"}
            />
          );
        })}

        {coords.length > 1 && (
          <>
            <path d={areaPath} fill="url(#rgTrendFill)" />
            <path
              d={linePath}
              fill="none"
              stroke="var(--accent)"
              strokeWidth="2.5"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </>
        )}

        {coords.map(([x, y], i) => (
          <circle key={i} cx={x} cy={y} r="3.5" fill="var(--accent)">
            <title>
              {new Date(series[i].bucketHour * 3600 * 1000).toLocaleString()}: {totals[i]}
            </title>
          </circle>
        ))}

        {coords.length === 0 && (
          <text
            x={width / 2}
            y={height / 2}
            textAnchor="middle"
            fill="var(--text-muted)"
            fontSize="13"
          >
            —
          </text>
        )}
      </svg>
    </div>
  );
}

interface DonutSlice {
  label: string;
  value: number;
  color: string;
}

export function DonutChart({ slices, size = 148 }: { slices: DonutSlice[]; size?: number }) {
  const total = slices.reduce((a, b) => a + b.value, 0);
  const r = 52;
  const cx = size / 2;
  const cy = size / 2;
  const circ = 2 * Math.PI * r;
  let offset = 0;

  return (
    <div style={{ display: "flex", alignItems: "center", gap: 20, flexWrap: "wrap" }}>
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`}>
        <circle cx={cx} cy={cy} r={r} fill="none" stroke="var(--bg-nav-active)" strokeWidth="16" />
        {total > 0 &&
          slices.map((s) => {
            if (s.value <= 0) return null;
            const dash = (s.value / total) * circ;
            const el = (
              <circle
                key={s.label}
                cx={cx}
                cy={cy}
                r={r}
                fill="none"
                stroke={s.color}
                strokeWidth="16"
                strokeDasharray={`${dash} ${circ - dash}`}
                strokeDashoffset={-offset}
                transform={`rotate(-90 ${cx} ${cy})`}
              />
            );
            offset += dash;
            return el;
          })}
        <text
          x={cx}
          y={cy - 2}
          textAnchor="middle"
          fontSize="18"
          fontWeight="600"
          fill="var(--text-primary)"
        >
          {total.toLocaleString()}
        </text>
        <text x={cx} y={cy + 14} textAnchor="middle" fontSize="10.5" fill="var(--text-muted)">
          blocked
        </text>
      </svg>

      <div style={{ display: "flex", flexDirection: "column", gap: 8, minWidth: 130 }}>
        {slices.map((s) => (
          <div key={s.label} style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12.5 }}>
            <span
              style={{
                width: 10,
                height: 10,
                borderRadius: 3,
                background: s.color,
                flexShrink: 0,
              }}
            />
            <span style={{ color: "var(--text-secondary)", flex: 1 }}>{s.label}</span>
            <strong className="mono">{s.value.toLocaleString()}</strong>
          </div>
        ))}
      </div>
    </div>
  );
}
