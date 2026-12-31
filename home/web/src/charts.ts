import { esc, fmtBucketLabel } from "./api";
import { isZh } from "./i18n";
import type { HourlyPoint } from "./types";

export function renderSparkline(values: number[], color: string): string {
  if (!values.length) {
    return `<svg class="sparkline" viewBox="0 0 200 36" preserveAspectRatio="none"><line x1="0" y1="32" x2="200" y2="32" stroke="${color}" stroke-opacity="0.3" stroke-width="1.5"/></svg>`;
  }
  const max = Math.max(...values, 1);
  const w = 200;
  const h = 34;
  const pts = values.map((v, i) => {
    const x = values.length === 1 ? w : (i / (values.length - 1)) * w;
    const y = h - (v / max) * (h - 6) - 2;
    return [x, y] as const;
  });
  const line = pts.map(([x, y], i) => `${i === 0 ? "M" : "L"}${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
  const area = `${line} L${w},${h} L0,${h} Z`;
  return `<svg class="sparkline" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none">
    <path d="${area}" fill="${color}" fill-opacity="0.14"/>
    <path d="${line}" fill="none" stroke="${color}" stroke-width="2" vector-effect="non-scaling-stroke"/>
  </svg>`;
}

export function mountTimelineChart(container: HTMLElement, timeline: HourlyPoint[], range: string): void {
  if (!timeline.length) {
    container.innerHTML = `<div class="muted" style="padding:70px 0;text-align:center;">${isZh() ? "暂无时间线数据" : "No timeline data yet"}</div>`;
    return;
  }

  const width = 920;
  const height = 230;
  const padL = 44;
  const padR = 14;
  const padT = 14;
  const padB = 28;
  const plotW = width - padL - padR;
  const plotH = height - padT - padB;

  const totals = timeline.map((p) => p.totalRequests);
  const blocked = timeline.map((p) => p.adsBlocked + p.trackersBlocked + p.dnsBlocked);
  const threats = timeline.map((p) => p.threatsBlocked);
  const maxY = Math.max(...totals, 4);

  const xAt = (i: number) => (timeline.length === 1 ? padL + plotW / 2 : padL + (i / (timeline.length - 1)) * plotW);
  const yAt = (v: number) => padT + plotH - (v / maxY) * plotH;

  const mkPath = (arr: number[]) =>
    arr.map((v, i) => `${i === 0 ? "M" : "L"}${xAt(i).toFixed(1)},${yAt(v).toFixed(1)}`).join(" ");
  const mkArea = (arr: number[]) =>
    `${mkPath(arr)} L${xAt(arr.length - 1).toFixed(1)},${(padT + plotH).toFixed(1)} L${xAt(0).toFixed(1)},${(padT + plotH).toFixed(1)} Z`;

  const gridLines: string[] = [];
  for (let i = 0; i <= 4; i++) {
    const val = Math.round((maxY * i) / 4);
    const y = yAt(val);
    gridLines.push(
      `<line x1="${padL}" y1="${y.toFixed(1)}" x2="${width - padR}" y2="${y.toFixed(1)}" stroke="var(--border)" stroke-dasharray="3 3"/>` +
        `<text x="${padL - 8}" y="${(y + 4).toFixed(1)}" text-anchor="end" fill="var(--text-muted)" font-size="11">${val}</text>`
    );
  }

  const step = Math.max(1, Math.ceil(timeline.length / 8));
  const xLabels: string[] = [];
  for (let i = 0; i < timeline.length; i += step) {
    xLabels.push(
      `<text x="${xAt(i).toFixed(1)}" y="${height - 8}" text-anchor="middle" fill="var(--text-muted)" font-size="11">${esc(fmtBucketLabel(timeline[i].bucketHour, range))}</text>`
    );
  }

  container.innerHTML = `
    <div class="chart-wrap">
      <svg viewBox="0 0 ${width} ${height}" style="width:100%;height:100%;display:block;" preserveAspectRatio="none">
        ${gridLines.join("")}
        <path d="${mkArea(totals)}" fill="#67B279" fill-opacity="0.14"/>
        <path d="${mkPath(totals)}" fill="none" stroke="#67B279" stroke-width="2.2" vector-effect="non-scaling-stroke"/>
        <path d="${mkArea(blocked)}" fill="#E05A47" fill-opacity="0.15"/>
        <path d="${mkPath(blocked)}" fill="none" stroke="#E05A47" stroke-width="2" vector-effect="non-scaling-stroke"/>
        <path d="${mkPath(threats)}" fill="none" stroke="#A78BFA" stroke-width="1.8" vector-effect="non-scaling-stroke"/>
        ${xLabels.join("")}
        <line id="chart-cross" x1="0" y1="${padT}" x2="0" y2="${padT + plotH}" stroke="var(--border-strong)" stroke-width="1" opacity="0"/>
      </svg>
      <div class="chart-tooltip" id="chart-tip"></div>
    </div>
  `;

  const wrap = container.querySelector(".chart-wrap") as HTMLElement;
  const svg = container.querySelector("svg") as SVGSVGElement;
  const tip = container.querySelector("#chart-tip") as HTMLElement;
  const cross = container.querySelector("#chart-cross") as SVGLineElement;

  svg.addEventListener("mousemove", (ev) => {
    const rect = svg.getBoundingClientRect();
    const relX = ((ev.clientX - rect.left) / rect.width) * width;
    const ratio = Math.max(0, Math.min(1, (relX - padL) / plotW));
    const idx = Math.round(ratio * (timeline.length - 1));
    const pt = timeline[idx];
    if (!pt) return;
    const cx = xAt(idx);
    cross.setAttribute("x1", cx.toFixed(1));
    cross.setAttribute("x2", cx.toFixed(1));
    cross.setAttribute("opacity", "1");
    const blk = pt.adsBlocked + pt.trackersBlocked + pt.dnsBlocked;
    tip.innerHTML = `
      <div class="fw-600 mb-1">${esc(fmtBucketLabel(pt.bucketHour, range))}</div>
      <div style="color:#67B279">${isZh() ? "总查询" : "Total"}: <b>${pt.totalRequests}</b></div>
      <div style="color:#E05A47">${isZh() ? "广告/追踪/DNS 拦截" : "Blocked"}: <b>${blk}</b></div>
      <div style="color:#A78BFA">${isZh() ? "威胁/家长" : "Threats"}: <b>${pt.threatsBlocked}</b></div>
    `;
    const leftPx = ev.clientX - rect.left;
    tip.style.left = `${leftPx > rect.width * 0.68 ? leftPx - 165 : leftPx + 12}px`;
    tip.style.top = `12px`;
    tip.style.opacity = "1";
  });

  svg.addEventListener("mouseleave", () => {
    cross.setAttribute("opacity", "0");
    tip.style.opacity = "0";
  });
}
