import type { HourlyPoint } from "../types/ipc";

interface TrendChartProps {
  points: HourlyPoint[];
  height?: number;
  range?: "24h" | "7d" | "30d" | "all";
  emptyLabel?: string;
  blockedLabel?: string;
  requestsLabel?: string;
}

function niceCeiling(raw: number): number {
  if (raw <= 0) return 10;
  if (raw <= 10) return Math.max(2, Math.ceil(raw / 2) * 2);
  const mag = Math.pow(10, Math.floor(Math.log10(raw)));
  const norm = raw / mag;
  const mult = norm <= 1 ? 1 : norm <= 2 ? 2 : norm <= 5 ? 5 : 10;
  return mult * mag;
}

function formatTickVal(v: number): string {
  if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(1).replace(/\.0$/, "")}M`;
  if (v >= 1_000) return `${(v / 1_000).toFixed(1).replace(/\.0$/, "")}k`;
  return String(Math.round(v));
}

function formatAxisLabel(bucketHour: number, isDaily: boolean): string {
  const d = new Date(bucketHour * 3600 * 1000);
  if (isDaily) {
    return `${String(d.getMonth() + 1).padStart(2, "0")}/${String(d.getDate()).padStart(2, "0")}`;
  }
  return `${String(d.getHours()).padStart(2, "0")}:00`;
}

function formatTooltipTime(bucketHour: number, isDaily: boolean): string {
  const d = new Date(bucketHour * 3600 * 1000);
  if (isDaily) {
    return d.toLocaleDateString();
  }
  return d.toLocaleString(undefined, {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function TrendChart({
  points,
  height = 190,
  range = "24h",
  emptyLabel = "—",
  blockedLabel = "blocked",
  requestsLabel = "requests",
}: TrendChartProps) {
  const width = 680;
  const padLeft = 44;
  const padRight = 18;
  const padTop = 14;
  const padBottom = 28;
  const chartW = width - padLeft - padRight;
  const chartH = height - padTop - padBottom;

  const series = points.length > 0 ? points : [];
  const totals = series.map(
    (p) => p.adsBlocked + p.trackersBlocked + p.threatsBlocked + p.dnsBlocked
  );
  const rawMax = Math.max(0, ...totals);
  const maxVal = niceCeiling(rawMax);

  const isDaily =
    range === "7d" ||
    range === "30d" ||
    (range === "all" &&
      series.length >= 2 &&
      series[1].bucketHour - series[0].bucketHour >= 24);

  const coords = totals.map((v, i) => {
    const x =
      totals.length === 1 ? padLeft + chartW / 2 : padLeft + (i / (totals.length - 1)) * chartW;
    const y = padTop + chartH - (v / maxVal) * chartH;
    return [x, y] as const;
  });

  const linePath = coords
    .map(([x, y], i) => `${i === 0 ? "M" : "L"} ${x.toFixed(1)} ${y.toFixed(1)}`)
    .join(" ");
  const areaPath =
    coords.length > 0
      ? `${linePath} L ${coords[coords.length - 1][0].toFixed(1)} ${(padTop + chartH).toFixed(1)} L ${coords[0][0].toFixed(1)} ${(padTop + chartH).toFixed(1)} Z`
      : "";

  const gridLines = [0, 0.5, 1];

  const xTickIndices: number[] = [];
  if (series.length > 0) {
    const desired = Math.min(series.length, 6);
    if (desired === 1) {
      xTickIndices.push(0);
    } else {
      for (let t = 0; t < desired; t++) {
        const idx = Math.round((t * (series.length - 1)) / (desired - 1));
        if (!xTickIndices.includes(idx)) xTickIndices.push(idx);
      }
    }
  }

  return (
    <div style={{ width: "100%", overflow: "hidden" }}>
      <svg
        viewBox={`0 0 ${width} ${height}`}
        style={{ width: "100%", height: "auto", display: "block" }}
      >
        <defs>
          <linearGradient id="rgTrendFill" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="var(--accent)" stopOpacity="0.28" />
            <stop offset="100%" stopColor="var(--accent)" stopOpacity="0.02" />
          </linearGradient>
        </defs>

        {gridLines.map((g) => {
          const y = padTop + chartH * (1 - g);
          const val = maxVal * g;
          return (
            <g key={g}>
              <line
                x1={padLeft}
                x2={width - padRight}
                y1={y}
                y2={y}
                stroke="var(--border)"
                strokeDasharray={g === 0 ? undefined : "4 4"}
              />
              <text
                x={padLeft - 8}
                y={y + 3.5}
                textAnchor="end"
                fill="var(--text-muted)"
                fontSize="10.5"
              >
                {formatTickVal(val)}
              </text>
            </g>
          );
        })}

        {coords.length > 1 && (
          <>
            <path d={areaPath} fill="url(#rgTrendFill)" />
            <path
              d={linePath}
              fill="none"
              stroke="var(--accent)"
              strokeWidth="2.2"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </>
        )}

        {coords.map(([x, y], i) => {
          const p = series[i];
          const tip = `${formatTooltipTime(p.bucketHour, isDaily)} — ${blockedLabel}: ${totals[i].toLocaleString()} · ${requestsLabel}: ${p.totalRequests.toLocaleString()}`;
          return (
            <g key={p.bucketHour}>
              {totals[i] > 0 && (
                <circle cx={x} cy={y} r="3.2" fill="var(--accent)" />
              )}
              <circle cx={x} cy={y} r="8" fill="transparent">
                <title>{tip}</title>
              </circle>
            </g>
          );
        })}

        {xTickIndices.map((idx) => {
          const x = coords[idx]?.[0] ?? padLeft;
          const anchor =
            idx === 0 && xTickIndices.length > 1
              ? "start"
              : idx === series.length - 1 && xTickIndices.length > 1
                ? "end"
                : "middle";
          return (
            <text
              key={idx}
              x={x}
              y={height - 8}
              textAnchor={anchor}
              fill="var(--text-muted)"
              fontSize="10.5"
            >
              {formatAxisLabel(series[idx].bucketHour, isDaily)}
            </text>
          );
        })}

        {series.length === 0 && (
          <text
            x={padLeft + chartW / 2}
            y={padTop + chartH / 2 + 4}
            textAnchor="middle"
            fill="var(--text-muted)"
            fontSize="12.5"
          >
            {emptyLabel}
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

export function DonutChart({
  slices,
  size = 148,
  centerLabel = "blocked",
}: {
  slices: DonutSlice[];
  size?: number;
  centerLabel?: string;
}) {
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
            const pct = Math.round((s.value / total) * 100);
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
              >
                <title>
                  {s.label}: {s.value.toLocaleString()} ({pct}%)
                </title>
              </circle>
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
          {centerLabel}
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
