"use client";

// Mass properties for a closed solid: the engine integrates over the surface
// once per shape (per unit density, in model units); the material and the
// unit only scale what it returned.

import type { ReactNode } from "react";
import { num } from "@/lib/format";
import { densityOf, MATERIALS, metresIn, type MassProps } from "@/lib/mass";
import { actions, useStore } from "@/store/store";
import { NumberField, Readout, Section } from "../ui";

const SUB = ["₁", "₂", "₃"];
const AXES = ["x", "y", "z"];

/** A cylinder's properties in closed form, for the circle the engine draws as a fine polygon. */
export function exactCylinder(r: number, h: number, cx: number, cy: number): MassProps {
  const V = Math.PI * r * r * h;
  const side = (V * (3 * r * r + h * h)) / 12;
  const axial = (V * r * r) / 2;
  const sorted = [
    { I: side, a: [1, 0, 0] as [number, number, number] },
    { I: side, a: [0, 1, 0] as [number, number, number] },
    { I: axial, a: [0, 0, 1] as [number, number, number] },
  ].sort((p, q) => p.I - q.I);
  return {
    ok: true,
    volume: V,
    area: 2 * Math.PI * r * r + 2 * Math.PI * r * h,
    centroid: [cx, cy, h / 2],
    inertia: [side, 0, 0, 0, side, 0, 0, 0, axial],
    principal: sorted.map((x) => x.I) as [number, number, number],
    axes: sorted.map((x) => x.a),
    gyration: sorted.map((x) => Math.sqrt(x.I / V)) as [number, number, number],
    bounds: [cx - r, cy - r, 0, cx + r, cy + r, h],
    triangles: 0,
  };
}

function Triple({ label, values, unit, testId }: { label: ReactNode; values: number[]; unit: string; testId: string }) {
  return (
    <div className="grid grid-cols-[4.6rem_1fr_1fr_1fr] items-baseline gap-x-2 py-[0.28em]">
      <span className="text-ink-2">{label}</span>
      {values.map((v, i) => (
        <span key={i} className="num truncate text-right font-semibold" data-testid={`${testId}-${AXES[i]}`} data-answer="">
          {num(v)}
        </span>
      ))}
      <span className="col-start-2 col-end-5 -mt-0.5 text-right text-[0.86em] text-ink-3">{unit}</span>
    </div>
  );
}

/** A 3 by 3 tensor between brackets, as it is written on paper. */
function Tensor({ m, testId }: { m: number[]; testId: string }) {
  return (
    <div className="relative my-1 px-2.5 py-1" role="table" aria-label="Inertia tensor">
      <span className="pointer-events-none absolute inset-y-0 left-0 w-1.5 rounded-l-[3px] border-y-[1.5px] border-l-[1.5px] border-ink-2" aria-hidden="true" />
      <span className="pointer-events-none absolute inset-y-0 right-0 w-1.5 rounded-r-[3px] border-y-[1.5px] border-r-[1.5px] border-ink-2" aria-hidden="true" />
      {[0, 1, 2].map((r) => (
        <div key={r} role="row" className="grid grid-cols-3 gap-x-2">
          {[0, 1, 2].map((c) => (
            <span key={c} role="cell" className={`num truncate text-right ${r === c ? "font-semibold" : "text-ink-2"}`} data-testid={`${testId}-${AXES[r]}${AXES[c]}`} data-answer="">
              {num(m[r * 3 + c])}
            </span>
          ))}
        </div>
      ))}
    </div>
  );
}

/** Material, mass, centroid, inertia and the principal axes. */
export function Properties({ props, unit, note, unitControl }: { props: MassProps | null; unit: string; note: ReactNode; unitControl?: ReactNode }) {
  const prefs = useStore((s) => s.ui.prefs);
  if (!props?.ok) {
    return (
      <Section title="Properties">
        <p className="text-ink-2">The surface does not enclose a volume, so it has no mass properties.</p>
      </Section>
    );
  }
  const rho = densityOf(prefs.material, prefs.density);
  const f = metresIn(unit);
  // Volume in m³, then inertia in kg times the model unit squared.
  const kg = rho * f ** 3;
  const mass = props.volume * kg;
  const custom = prefs.material === "custom";
  const b = props.bounds;
  return (
    <Section title="Properties" aside={<span className="text-ink-3">ρ in kg/m³</span>}>
      {unitControl}
      <div className="flex items-center gap-2 py-1">
        <label className="w-[4.6rem] shrink-0 text-ink-2" htmlFor="mp-material">
          Material
        </label>
        <select id="mp-material" className="field min-w-0 flex-1" data-testid="mp-material" value={prefs.material} onChange={(e) => actions.setPrefs({ material: e.target.value })}>
          {MATERIALS.map((m) => (
            <option key={m.id} value={m.id}>
              {Number.isFinite(m.density) ? `${m.name}, ${m.density.toLocaleString("en-GB")}` : m.name}
            </option>
          ))}
        </select>
        {custom && <NumberField value={prefs.density} format={(v) => String(v)} width="5.6em" label="Density in kilograms per cubic metre" testId="mp-density" onCommit={(v) => v > 0 && v < 1e6 && actions.setPrefs({ density: v })} />}
      </div>
      <Readout label="Mass" value={num(mass)} unit="kg" testId="mp-mass" hot />
      <Readout label="Volume" value={num(props.volume)} unit={`${unit}³`} testId="mp-volume" />
      <div className="mt-1 border-t border-rule pt-1">
        <div className="grid grid-cols-[4.6rem_1fr_1fr_1fr] gap-x-2 pb-0.5 text-right text-ink-3" aria-hidden="true">
          <span />
          {AXES.map((a) => (
            <span key={a} className="math">
              {a}
            </span>
          ))}
        </div>
        <Triple label="Centroid" values={props.centroid} unit={unit} testId="mp-c" />
        <Triple label="Box" values={[b[3] - b[0], b[4] - b[1], b[5] - b[2]]} unit={`${unit}, from (${num(b[0])}, ${num(b[1])}, ${num(b[2])})`} testId="mp-box" />
      </div>
      <div className="mt-1 border-t border-rule pt-2">
        <div className="text-ink-2">
          Inertia about the centroid, <span className="whitespace-nowrap">kg {unit}²</span>
        </div>
        <Tensor m={props.inertia.map((x) => x * kg)} testId="mp-i" />
      </div>
      <div className="mt-1 border-t border-rule pt-1.5">
        <div className="pb-0.5 text-ink-2">Principal moments and axes</div>
        {props.principal.map((I, i) => (
          <div key={i} className="py-[0.22em]">
            <div className="flex items-baseline justify-between gap-3">
              <span className="math text-[1.08em] text-ink-2">
                I{SUB[i]}
              </span>
              <span className="num whitespace-nowrap">
                <span className="font-semibold" data-testid={`mp-i${i + 1}`} data-answer="">
                  {num(I * kg)}
                </span>
                <span className="ml-1 text-ink-3">kg {unit}²</span>
              </span>
            </div>
            <div className="num flex justify-between gap-2 text-[0.9em] text-ink-3">
              <span>
                about ({props.axes[i].map((x) => num(Math.abs(x) < 5e-10 ? 0 : x, 3)).join(", ")})
              </span>
              <span className="whitespace-nowrap">
                <span className="math">k</span>
                {SUB[i]} = <span data-testid={`mp-k${i + 1}`}>{num(props.gyration[i])}</span> {unit}
              </span>
            </div>
          </div>
        ))}
      </div>
      <p className="mt-2 text-[0.9em] leading-snug text-ink-3 [text-wrap:pretty]" data-testid="mp-note">
        {note}
      </p>
    </Section>
  );
}
