"use client";

// Settings that live in this browser: how numbers read (top bar), and the
// grid and angle steps for drawing (beside the dock).

import { RotateCcw } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { angleText, DEFAULT_NUMBERS, isDefaultNumbers, num, type NumberPrefs } from "@/lib/format";
import { actions, ANGLE_STEPS, GRID_STEPS, useStore } from "@/store/store";
import * as I from "./icons";
import { IconButton, Segmented, Toggle, useDismiss } from "./ui";

const PLACES_DP = ["auto", "0", "1", "2", "3", "4", "6"];
const PLACES_SF = ["auto", "2", "3", "4", "5", "6", "8"];

function Row({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="py-1.5">
      <div className="mb-1 text-ink-2">{label}</div>
      {children}
    </div>
  );
}

/** Places, notation and the angle unit for every readout. */
export function NumbersMenu() {
  const prefs = useStore((s) => s.ui.prefs.numbers);
  const [open, setOpen] = useState(false);
  const ref = useDismiss(open, () => setOpen(false));
  const set = (patch: Partial<NumberPrefs>) => actions.setPrefs({ numbers: { ...prefs, ...patch } });
  const places = prefs.count === "sf" ? PLACES_SF : PLACES_DP;
  const samples = [12345.6789, 0.0004321, Math.PI / 6];
  return (
    <div className="relative" ref={ref}>
      <IconButton tip="below end" label="Units and precision" hint="Places, notation and angle unit for every reading." pressed={open} aria-expanded={open} data-testid="numbers-open" onClick={() => setOpen(!open)}>
        <I.Precision />
      </IconButton>
      {open && (
        <div className="panel panel-solid enter absolute right-0 top-[calc(100%+12px)] z-50 w-[21.5rem] origin-top-right px-4 pb-3 pt-3" role="dialog" aria-label="Units and precision" data-testid="numbers-menu">
          <div className="flex items-center justify-between gap-2">
            <h2 className="font-semibold">Units and precision</h2>
            {!(isDefaultNumbers(prefs) && prefs.angle === "deg") && (
              <button type="button" className="btn btn-quiet !min-h-[2em] !px-2" data-testid="numbers-reset" onClick={() => actions.setPrefs({ numbers: DEFAULT_NUMBERS })}>
                <RotateCcw size={14} strokeWidth={2} />
                Reset
              </button>
            )}
          </div>
          <Row label="Round to">
            <Segmented
              size="sm"
              label="Round to"
              value={prefs.count}
              options={[
                { value: "dp", label: "Decimal places" },
                { value: "sf", label: "Significant figures" },
              ]}
              onChange={(count) => set({ count, places: null })}
            />
          </Row>
          <Row label={prefs.count === "sf" ? "Figures" : "Places"}>
            <Segmented
              size="sm"
              label={prefs.count === "sf" ? "Significant figures" : "Decimal places"}
              value={prefs.places === null ? "auto" : String(prefs.places)}
              options={places.map((v) => ({ value: v, label: v === "auto" ? "Auto" : v }))}
              onChange={(v) => set({ places: v === "auto" ? null : Number(v) })}
            />
          </Row>
          <Row label="Notation">
            <Segmented
              size="sm"
              label="Notation"
              value={prefs.notation}
              options={[
                { value: "fixed", label: "Fixed" },
                { value: "sci", label: "Scientific" },
                { value: "eng", label: "Engineering" },
              ]}
              onChange={(notation) => set({ notation })}
            />
          </Row>
          <Row label="Angles">
            <Segmented
              size="sm"
              label="Angle unit"
              value={prefs.angle}
              options={[
                { value: "deg", label: "Degrees" },
                { value: "rad", label: "Radians" },
              ]}
              onChange={(angle) => set({ angle })}
            />
          </Row>
          <div className="mt-2 rounded-[12px] bg-well px-3 py-2" aria-live="polite">
            <div className="mb-0.5 text-[0.86em] text-ink-3">Reads as</div>
            <div className="num flex flex-wrap gap-x-4 gap-y-0.5 font-medium" data-testid="numbers-sample">
              <span>{num(samples[0])}</span>
              <span>{num(samples[1])}</span>
              <span>{angleText(samples[2])}</span>
            </div>
          </div>
          <p className="mt-2 text-ink-3 [text-wrap:pretty]">Auto keeps each reading{"’"}s own places. Typed values are read in the same angle unit.</p>
        </div>
      )}
    </div>
  );
}

/** The grid step and the angle step for drawing, opened from the dock. */
export function GridMenu() {
  const prefs = useStore((s) => s.ui.prefs);
  const snap = useStore((s) => s.ui.snap);
  const unit = useStore((s) => s.scene.solid.unit);
  const panel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const close = () => actions.setUI({ gridMenu: false });
    const key = (e: KeyboardEvent) => e.key === "Escape" && close();
    const down = (e: PointerEvent) => {
      const t = e.target as Element;
      if (panel.current?.contains(t) || t.closest?.('[data-testid="grid-open"]')) return;
      close();
    };
    window.addEventListener("keydown", key);
    window.addEventListener("pointerdown", down, true);
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("pointerdown", down, true);
    };
  }, []);
  return (
    <div ref={panel} className="panel enter pointer-events-auto w-[17.5rem] origin-left px-4 pb-3 pt-2" role="dialog" aria-label="Grid and snap" data-testid="grid-menu">
      <Toggle checked={snap} label="Snap to grid" testId="grid-snap" onChange={(v) => actions.setUI({ snap: v })} />
      <Row label={`Grid step, ${unit}`}>
        <Segmented size="sm" label="Grid step" value={String(prefs.grid)} options={GRID_STEPS.map((g) => ({ value: String(g), label: String(g) }))} onChange={(v) => actions.setPrefs({ grid: Number(v) })} />
      </Row>
      <Row label="Turn in steps of">
        <Segmented size="sm" label="Angle step" value={String(prefs.angleSnap)} options={ANGLE_STEPS.map((a) => ({ value: String(a), label: a ? `${a}°` : "Off" }))} onChange={(v) => actions.setPrefs({ angleSnap: Number(v) })} />
      </Row>
      <p className="mt-1 text-ink-3 [text-wrap:pretty]">Corners, sizes and heights land on the step. Hold Alt to move freely.</p>
    </div>
  );
}
