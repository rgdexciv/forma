"use client";

// A small function plot: one curve, recessive axes with round numbers, the
// model's own position as an amber dot, and a hairline that reads the curve
// under the pointer. Dragging moves the model along the curve.

import { useId, useRef, useState, type ReactNode } from "react";
import { short } from "@/lib/format";

const W = 320;
const H = 200;
const L = 38;
const R = 12;
const T = 26;
const B = 26;

function ticks(lo: number, hi: number, n: number): number[] {
  const raw = Math.max(hi - lo, 1e-12) / n;
  const pow = 10 ** Math.floor(Math.log10(raw));
  const step = ([1, 2, 5, 10].find((m) => m * pow >= raw * 0.999) ?? 10) * pow;
  const out: number[] = [];
  // The count is capped: a step lost to rounding must not loop for ever.
  for (let v = Math.ceil(lo / step - 1e-9) * step; v <= hi + step * 1e-6 && out.length < 24; v += step) out.push(Math.abs(v) < step * 1e-6 ? 0 : v);
  return out;
}

const tickText = (v: number) => (Math.abs(v) >= 1e4 ? `${short(v / 1000, 1)}K` : short(v, 3));

export function Plot({
  samples,
  lo,
  hi,
  top,
  x,
  y,
  slope,
  best,
  xName,
  yName,
  label,
  testId,
  onMove,
  onEnd,
}: {
  /** x, y pairs. */
  samples: Float32Array;
  lo: number;
  hi: number;
  /** Highest value worth showing. */
  top: number;
  x: number;
  y: number;
  /** Draws the tangent at the model's position. */
  slope?: number;
  /** The lowest point of the curve. */
  best?: { x: number; y: number };
  xName: ReactNode;
  yName: ReactNode;
  label: string;
  testId?: string;
  onMove?: (x: number) => void;
  onEnd?: () => void;
}) {
  const svg = useRef<SVGSVGElement>(null);
  const clip = useId();
  const [over, setOver] = useState<number | null>(null);
  const px = (v: number) => L + ((v - lo) / (hi - lo || 1)) * (W - L - R);
  const py = (v: number) => H - B - (v / (top || 1)) * (H - B - T);
  let path = "";
  let first = NaN;
  let last = NaN;
  for (let i = 0; i < samples.length; i += 2) {
    const v = samples[i + 1];
    if (!Number.isFinite(v)) continue;
    const at = px(samples[i]);
    if (Number.isNaN(first)) first = at;
    last = at;
    path += `${path ? "L" : "M"}${at.toFixed(1)} ${py(Math.min(v, top * 1.5)).toFixed(1)}`;
  }
  const toX = (clientX: number) => {
    const r = svg.current!.getBoundingClientRect();
    return Math.max(lo, Math.min(hi, lo + ((((clientX - r.left) / r.width) * W - L) / (W - L - R)) * (hi - lo)));
  };
  const n = samples.length / 2;
  const read = over === null ? null : samples[Math.round(((over - lo) / (hi - lo || 1)) * (n - 1)) * 2 + 1];
  const reach = (hi - lo) * 0.3;

  return (
    <div className="relative">
      <div className="pointer-events-none absolute left-3 top-0 text-ink-2">{yName}</div>
      <div className="pointer-events-none absolute bottom-[26px] right-4 text-ink-2">{xName}</div>
      <svg
        ref={svg}
        viewBox={`0 0 ${W} ${H}`}
        className="block w-full cursor-ew-resize touch-none"
        role="img"
        aria-label={label}
        data-testid={testId}
        onPointerDown={(e) => {
          if (!onMove) return;
          e.currentTarget.setPointerCapture(e.pointerId);
          onMove(toX(e.clientX));
        }}
        onPointerMove={(e) => {
          const v = toX(e.clientX);
          if (e.currentTarget.hasPointerCapture(e.pointerId)) onMove?.(v);
          setOver(v);
        }}
        onPointerLeave={() => setOver(null)}
        onPointerUp={onEnd}
      >
        <clipPath id={clip}>
          <rect x={L} y={T - 4} width={W - L - R} height={H - B - T + 4} />
        </clipPath>
        {ticks(0, top, 4).map((v) => (
          <g key={v}>
            <line x1={L} x2={W - R} y1={py(v)} y2={py(v)} stroke={v === 0 ? "var(--rule-strong)" : "var(--rule)"} />
            <text x={L - 6} y={py(v) + 3.5} textAnchor="end" fontSize="10" fill="var(--ink-3)">
              {tickText(v)}
            </text>
          </g>
        ))}
        {ticks(lo, hi, 5).map((v) => (
          <text key={v} x={px(v)} y={H - B + 14} textAnchor="middle" fontSize="10" fill="var(--ink-3)">
            {tickText(v)}
          </text>
        ))}
        <g clipPath={`url(#${clip})`}>
          {path && <path d={`${path}L${last.toFixed(1)} ${py(0)}L${first.toFixed(1)} ${py(0)}Z`} fill="var(--ink)" opacity="0.06" />}
          <path d={path} fill="none" stroke="var(--ink)" strokeWidth="2" strokeLinejoin="round" strokeLinecap="round" />
          {slope !== undefined && Number.isFinite(slope) && <line x1={px(x - reach)} y1={py(y - slope * reach)} x2={px(x + reach)} y2={py(y + slope * reach)} stroke="var(--amber)" strokeWidth="1.5" />}
        </g>
        {best && (
          <>
            <line x1={px(best.x)} x2={px(best.x)} y1={py(best.y) + 6} y2={H - B} stroke="var(--ink-3)" />
            <circle cx={px(best.x)} cy={py(best.y)} r="4.5" fill="var(--panel-solid)" stroke="var(--ink)" strokeWidth="2" />
          </>
        )}
        {over !== null && read !== null && Number.isFinite(read) && read <= top && (
          <>
            <line x1={px(over)} x2={px(over)} y1={T} y2={H - B} stroke="var(--rule-strong)" />
            <circle cx={px(over)} cy={py(read)} r="3.500" fill="var(--ink)" stroke="var(--panel-solid)" strokeWidth="2" />
            <text x={Math.max(L + 34, Math.min(W - R - 34, px(over)))} y={T - 8} textAnchor="middle" fontSize="11" fontWeight="600" fill="var(--ink)">
              {short(over, 2)}, {short(read, 2)}
            </text>
          </>
        )}
        <circle cx={px(x)} cy={py(Math.min(y, top))} r="6" fill="var(--amber)" stroke="var(--panel-solid)" strokeWidth="2" />
      </svg>
    </div>
  );
}
