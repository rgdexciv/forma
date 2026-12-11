"use client";

import { BookOpen, Plus, X } from "lucide-react";
import { useMemo, useState } from "react";
import { degText, num, short } from "@/lib/format";
import { Group } from "@/wasm/forma";
import { exactCylinder, Properties } from "./Properties";
import { isClosedShape, MEASURES, setMeasure, shapeCentre } from "@/store/measures";
import type { MeasureId, SolidScene } from "@/store/scene";
import { actions, getCore, useStore } from "@/store/store";
import type { ShapeJson } from "@/wasm/forma";
import { Starter } from "../icons";
import { Plot } from "../Plot";
import { Typeset } from "../Typeset";
import { Dial, Headline, IconButton, Readout, Section, Segmented, TextField, Toggle } from "../ui";
import { EquationCard } from "./EquationCard";

const FLAT: Record<string, string> = { rectangle: "Rectangle", circle: "Circle", triangle: "Triangle", regular: "Regular polygon", polygon: "Polygon", spline: "Curved outline", line: "Line" };
const RAISED: Record<string, string> = { rectangle: "Box", circle: "Cylinder", triangle: "Triangular prism", regular: "Regular prism", polygon: "Prism", spline: "Curved column" };
const COUNT = ["", "", "", "Triangular", "Square", "Pentagonal", "Hexagonal", "Heptagonal", "Octagonal"];

function solidName(sh: ShapeJson, raised: boolean) {
  if (raised && sh.kind === "regular" && COUNT[sh.sides]) return `${COUNT[sh.sides]} prism`;
  return (raised ? RAISED[sh.kind] : FLAT[sh.kind]) ?? FLAT[sh.kind];
}

const STARTERS: { kind: "box" | "cylinder" | "prism" | "hex"; name: string; shape: ShapeJson; height: number }[] = [
  { kind: "box", name: "Box", shape: { kind: "rectangle", cx: 0, cy: 0, w: 4, d: 3, angle: 0 }, height: 5 },
  { kind: "cylinder", name: "Cylinder", shape: { kind: "circle", cx: 0, cy: 0, r: 2 }, height: 5 },
  { kind: "prism", name: "Wedge", shape: { kind: "triangle", points: [[-2, -1], [2, -1], [-2, 2]], right_at: 0 }, height: 4 },
  { kind: "hex", name: "Hex column", shape: { kind: "regular", cx: 0, cy: 0, r: 2.5, sides: 6, rotation: 0 }, height: 5 },
];

function AddEquation() {
  const [src, setSrc] = useState("");
  const core = getCore();
  const parsed = src.trim() ? core.parse(src.trim()) : null;
  const add = () => {
    if (!parsed?.ok) return;
    actions.addEquation(src.trim());
    setSrc("");
  };
  return (
    <form
      className="mt-2.5"
      onSubmit={(e) => {
        e.preventDefault();
        add();
      }}
    >
      <div className="relative">
        <input
          type="text"
          autoComplete="off"
          autoCapitalize="off"
          spellCheck={false}
          aria-label="New equation"
          aria-invalid={parsed ? !parsed.ok : undefined}
          data-testid="eq-new"
          placeholder="New equation, such as V = w * d * h"
          className="field field-math !min-h-[2.5em] !rounded-[14px] !pl-3.5 !pr-11"
          value={src}
          onChange={(e) => setSrc(e.target.value)}
          onKeyDown={(e) => e.stopPropagation()}
        />
        <button type="submit" className="btn btn-primary absolute right-1.5 top-1/2 !min-h-0 h-8 w-8 -translate-y-1/2 !rounded-[9px] !p-0" aria-label="Add equation" data-testid="eq-add" disabled={!parsed?.ok}>
          <Plus size={16} strokeWidth={2.25} />
        </button>
      </div>
      {parsed && !parsed.ok && (
        <p className="mt-1.5 px-1 text-ink-2" role="status">
          Character {(parsed.pos ?? 0) + 1}: {parsed.error}.
        </p>
      )}
      {parsed?.ok && (
        <p className="mt-2 px-1 text-[1.3em]">
          <Typeset src={src.trim()} />
        </p>
      )}
    </form>
  );
}

/** SA against the base size at fixed volume, with the model's position and the minimum marked. */
function OptimizeStudy({ solid }: { solid: SolidScene }) {
  const metrics = useStore((s) => s.metrics);
  const core = getCore();
  const sh = solid.shape;
  const [square, setSquare] = useState(true);
  const round = sh?.kind === "circle";
  if (!sh || (sh.kind !== "rectangle" && sh.kind !== "circle") || !metrics.solid) {
    return <p className="text-ink-2">Pull a rectangle or a circle into a solid to study how its surface area changes at a fixed volume.</p>;
  }
  const V = metrics.volume;
  const d = sh.kind === "rectangle" ? sh.d : 0;
  const x = sh.kind === "rectangle" ? sh.w : sh.r;
  const sym = round ? "r" : square ? "x" : "w";
  const expr = round ? "2 * pi * x^2 + 2 * V / x" : square ? "2 * x^2 + 4 * V / x" : "2 * (x * d + V / d + V / x)";
  const vars = { V, d };
  const best = core.minimize(expr, "x", vars, 0.05, Math.max(40, x * 6));
  const lo = Math.max(0.2, Math.min(x, best.x) * 0.3);
  const hi = Math.max(x, best.x) * 2.2;
  const samples = core.sample(expr, "x", vars, lo, hi, 140);
  const now = core.evaluate(expr, { ...vars, x });
  const derivative = core.differentiate(expr, "x");
  let top = 0;
  for (let i = 1; i < samples.length; i += 2) if (samples[i] < best.y * 3.2) top = Math.max(top, samples[i]);
  top = Math.max(top, now * 1.05, best.y * 1.5);

  // Move the base to `nx`, letting the height follow so the volume stays put.
  const apply = (nx: number, commit?: { label: string; key?: string }) => {
    actions.mutateSolid((s) => {
      let next: SolidScene | null = s;
      if (round) next = setMeasure(next, "radius", nx);
      else {
        next = setMeasure(next, "width", nx);
        if (next && square) next = setMeasure(next, "depth", nx);
      }
      if (!next?.shape) return null;
      const base = next.shape.kind === "rectangle" ? next.shape.w * next.shape.d : next.shape.kind === "circle" ? Math.PI * next.shape.r ** 2 : 1;
      return setMeasure(next, "height", V / base);
    }, commit);
  };

  return (
    <div>
      <p className="mb-2 text-ink-2">
        Volume is held at <span className="num text-ink">{num(V)}</span> {solid.unit}
        {"³"}. Drag along the curve: the height follows.
      </p>
      {!round && (
        <div className="mb-2">
          <Toggle
            checked={square}
            label="Keep the base square"
            onChange={(v) => {
              setSquare(v);
              if (v && sh.kind === "rectangle" && sh.w !== sh.d) apply(sh.w, { label: "Square the base" });
            }}
          />
        </div>
      )}
      <div className="card py-2">
        <Plot
          samples={samples}
          lo={lo}
          hi={hi}
          top={top}
          x={x}
          y={now}
          best={best}
          xName={<span className="math">{sym}</span>}
          yName="Surface area"
          label={`Surface area against ${sym}. Now ${num(now)}, minimum ${num(best.y)} at ${sym} = ${num(best.x)}.`}
          testId="optimize-graph"
          onMove={(v) => apply(v, { label: "Vary base", key: "drag:optimize" })}
          onEnd={actions.seal}
        />
      </div>
      <div className="mt-2">
        <Readout label="Surface area now" value={num(now)} unit={`${solid.unit}²`} testId="sa-now" />
        <Readout label="Least possible" value={num(best.y)} unit={`${solid.unit}²`} testId="sa-min" />
        <Readout label={`at ${sym}`} value={num(best.x)} unit={solid.unit} testId="x-min" />
      </div>
      {derivative && (
        <p className="mt-1.5 flex flex-wrap items-center gap-x-1.5 text-ink-2">
          Slope, zero at the minimum:
          <Typeset src={derivative.replace(/\bx\b/g, sym)} className="text-[1.15em] text-ink" />
        </p>
      )}
      <button
        type="button"
        className="btn btn-primary mt-3 w-full"
        data-testid="go-min"
        onClick={() => {
          // Glide there in one undo step.
          const o = { v: x };
          void import("gsap").then(({ default: gsap }) =>
            gsap.to(o, { v: best.x, duration: 0.8, ease: "power2.inOut", onUpdate: () => apply(o.v), onComplete: () => apply(best.x, { label: "Go to least surface area" }) }),
          );
        }}
      >
        Move the model to the minimum
      </button>
    </div>
  );
}

function Study({ solid }: { solid: SolidScene }) {
  const rev = useStore((s) => s.rev);
  const core = getCore();
  const sh = solid.shape!;
  const section = useMemo(() => {
    if (solid.view !== "slice") return null;
    const tilt = (solid.slice.tilt * Math.PI) / 180;
    const yaw = (solid.slice.yaw * Math.PI) / 180;
    const centre = shapeCentre(sh);
    const cut = core.slice([centre[0], centre[1], solid.slice.z * solid.height], [Math.sin(tilt) * Math.cos(yaw), Math.sin(tilt) * Math.sin(yaw), Math.cos(tilt)]);
    if (sh.kind !== "circle") return cut;
    // Undo the small loss from drawing the circle as a polygon.
    const k = (Math.PI * sh.r * sh.r) / (core.metrics().base_area || 1);
    return { ...cut, area: cut.area * k, perimeter: cut.perimeter * Math.sqrt(k) };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [rev, solid.view, solid.slice.z, solid.slice.tilt, solid.slice.yaw, solid.height]);
  const cubes = useMemo(() => (solid.view === "cubes" ? core.fillCubes(solid.cubeUnit) : null), [core, solid.view, solid.cubeUnit, rev]); // eslint-disable-line react-hooks/exhaustive-deps
  const metrics = useStore((s) => s.metrics);
  const set = (patch: Partial<SolidScene>, key: string) => actions.mutateSolid((s) => ({ ...s, ...patch }), { label: "Adjust study", key });

  if (solid.view === "slice" && section) {
    const names = ["", "", "", "triangle", "quadrilateral", "pentagon", "hexagon"];
    return (
      <Section title="Cross-section">
        <Headline label="Area of the cut" value={num(section.area)} unit={`${solid.unit}²`} testId="slice-area" hot />
        <div className="mb-2 mt-1.5">
          <Readout label="Perimeter of the cut" value={num(section.perimeter)} unit={solid.unit} testId="slice-perimeter" />
        </div>
        <Dial name="Height" reading={`${short(solid.slice.z * solid.height)} ${solid.unit}`} label="Height of the cut" testId="slice-z" value={solid.slice.z} min={0} max={1} step={0.01} onChange={(z) => set({ slice: { ...solid.slice, z } }, "slice-z")} onEnd={actions.seal} />
        <Dial name="Tilt" reading={degText(solid.slice.tilt, 0)} label="Tilt of the cut" testId="slice-tilt" value={solid.slice.tilt} min={0} max={85} step={1} onChange={(tilt) => set({ slice: { ...solid.slice, tilt } }, "slice-tilt")} onEnd={actions.seal} />
        <Dial name="Turn" reading={degText(solid.slice.yaw, 0)} label="Turn of the cut" value={solid.slice.yaw} min={0} max={360} step={5} onChange={(yaw) => set({ slice: { ...solid.slice, yaw } }, "slice-yaw")} onEnd={actions.seal} />
        <p className="mt-1 text-ink-2" data-answer="">
          {section.loops === 0
            ? "The plane misses the solid."
            : section.loops > 1
              ? `The cut is ${section.loops} separate pieces.`
              : names[section.sides ?? 0]
                ? `The cut is a ${names[section.sides ?? 0]}.`
                : `The cut has ${section.sides} sides.`}
        </p>
      </Section>
    );
  }
  if (solid.view === "unfold") {
    return (
      <Section title="Net">
        <Headline label="Area of the net" value={num(metrics.surface_area)} unit={`${solid.unit}²`} testId="net-area" hot />
        <div className="mb-2 mt-1.5">
          <Readout label="Volume it encloses" value={num(metrics.volume)} unit={`${solid.unit}³`} />
        </div>
        <Dial name="Unfolded" reading={`${Math.round(solid.unfold * 100)}%`} label="Unfold" testId="unfold-t" value={solid.unfold} min={0} max={1} step={0.01} onChange={(unfold) => set({ unfold }, "unfold")} onEnd={actions.seal} />
        <div className="my-2">
          <Segmented
            label="Net layout"
            size="sm"
            value={solid.star ? "star" : "strip"}
            options={[
              { value: "strip", label: "Walls in a strip" },
              { value: "star", label: "Walls as petals" },
            ]}
            onChange={(v) => set({ star: v === "star" }, "")}
          />
        </div>
        <p className="text-ink-2">Folding changes the shape, not the area: the net and the solid have the same surface. Export the net as an SVG to print it at true size.</p>
      </Section>
    );
  }
  if (solid.view === "cubes" && cubes) {
    const layers = Math.max(0, Math.min(cubes.layers, Math.round(solid.peel)));
    return (
      <Section title="Unit cubes">
        <Dial name="Layers shown" reading={`${layers} of ${cubes.layers}`} label="Layers shown" testId="peel" value={layers} min={0} max={Math.max(1, cubes.layers)} step={1} onChange={(peel) => set({ peel }, "peel")} onEnd={actions.seal} />
        <p className="my-1.5 text-[1.12em]" data-testid="cube-count" data-answer="">
          <span className="num font-medium">{layers}</span> layers {"×"} <span className="num font-medium">{cubes.per_layer}</span> cubes ={" "}
          <span className="num font-semibold text-amber-ink">{layers * cubes.per_layer}</span> cubes
        </p>
        <p className="text-ink-2">
          Each cube is 1 {solid.unit}
          {"³"}. Only whole cubes are counted{Math.abs(cubes.count - metrics.volume) > 1e-6 ? `, so the count falls short of the exact volume, ${num(metrics.volume)} ${solid.unit}³` : ""}.
        </p>
      </Section>
    );
  }
  if (solid.view === "optimize") {
    return (
      <Section title="Least surface area">
        <OptimizeStudy solid={solid} />
      </Section>
    );
  }
  return null;
}

function Small({ label, value, unit, testId }: { label: string; value: string; unit: string; testId: string }) {
  return (
    <div className="border-t border-rule pt-2">
      <div className="text-ink-2">{label}</div>
      <div className="whitespace-nowrap">
        <span data-testid={testId} data-answer="" className="reading text-[1.35em]">
          {value}
        </span>
        <span className="ml-1 text-ink-3">{unit}</span>
      </div>
    </div>
  );
}

/** Mass properties of the solid on the table, read from the engine once per change of shape. */
function SolidProperties({ solid }: { solid: SolidScene }) {
  const rev = useStore((s) => s.rev);
  const sh = solid.shape;
  const props = useMemo(() => {
    // The engine draws a circle as a fine polygon: the cylinder's own values are exact.
    if (sh?.kind === "circle") return exactCylinder(sh.r, solid.height, sh.cx, sh.cy);
    return getCore().massProperties(Group.Solid);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [rev]);
  return <Properties props={props} unit={solid.unit} note={sh?.kind === "circle" ? "Exact, from the cylinder's own formulas." : "Exact: integrated over the flat faces of the solid by the divergence theorem."} />;
}

export function SolidPanel() {
  const solid = useStore((s) => s.scene.solid);
  const metrics = useStore((s) => s.metrics);
  const sh = solid.shape;
  const closed = isClosedShape(sh);

  if (!sh) {
    return (
      <div className="p-4">
        <h2 className="text-[1.5em] font-semibold leading-tight tracking-[-0.015em]">Draw a shape to begin</h2>
        <p className="mt-2 text-ink-2">Sketch a rough rectangle, circle or triangle on the grid. Forma straightens it and labels its sides. Then pull it upward to make a solid.</p>
        <p className="mb-2 mt-5 font-semibold">Or start from a solid</p>
        <div className="grid grid-cols-2 gap-2">
          {STARTERS.map((s) => (
            <button
              key={s.kind}
              type="button"
              data-testid={`start-${s.kind}`}
              className="card flex cursor-pointer flex-col items-center gap-1 px-2 pb-2.5 pt-3 font-medium transition-[background-color,scale] duration-150 [--facet:color-mix(in_oklab,var(--glass)_60%,transparent)] hover:bg-raised hover:[--facet:var(--amber)] active:scale-[0.96]"
              onClick={() => actions.startFrom(s.shape, s.height)}
            >
              <Starter kind={s.kind} />
              {s.name}
            </button>
          ))}
        </div>
        <button type="button" className="btn mt-2 w-full !min-h-[2.9em] !rounded-[14px]" onClick={() => actions.setUI({ atlas: true })}>
          <BookOpen size={16} strokeWidth={1.75} />
          Browse 40 formulas in the Atlas
        </button>
      </div>
    );
  }

  const drivers = Object.entries(solid.drivers) as [MeasureId, string][];
  return (
    <>
      <Section
        fold={false}
        title={solidName(sh, metrics.solid)}
        aside={
          <Segmented
            label="Length unit"
            size="sm"
            value={solid.unit}
            options={["mm", "cm", "m", "in"].map((u) => ({ value: u, label: u }))}
            onChange={(u) => actions.setUnit(u)}
          />
        }
      >
        {closed ? (
          <>
            {metrics.solid ? (
              <>
                <Headline label="Volume" value={num(metrics.volume)} unit={`${solid.unit}³`} testId="m-volume" />
                <div className="mt-2 grid grid-cols-2 gap-x-5">
                  <Small label="Base area" value={num(metrics.base_area)} unit={`${solid.unit}²`} testId="m-base-area" />
                  <Small label="Surface area" value={num(metrics.surface_area)} unit={`${solid.unit}²`} testId="m-surface-area" />
                </div>
                {sh.kind !== "circle" && sh.kind !== "spline" && (
                  <p className="mt-2.5 text-ink-3">
                    {metrics.faces} faces, {metrics.edges} edges, {metrics.vertices} corners
                  </p>
                )}
              </>
            ) : (
              <>
                <Headline label="Area" value={num(metrics.base_area)} unit={`${solid.unit}²`} testId="m-base-area" />
                <p className="mt-2 text-ink-2">Drag the square handle upward to pull this shape into a solid.</p>
              </>
            )}
          </>
        ) : (
          <p className="text-ink-2">An open stroke has no area. Draw a closed loop to get a shape you can measure.</p>
        )}
      </Section>

      {closed && <Study solid={solid} />}

      {closed && (
        <Section title="Equations">
          <div className="space-y-2">
            {solid.equations.map((eq, i) => (
              <EquationCard key={eq.id} eq={eq} index={i} />
            ))}
          </div>
          {solid.equations.length === 0 && <p className="text-ink-2">No equations yet. Type one below; its variables bind to the model by name where they can.</p>}
          <AddEquation />
        </Section>
      )}

      {drivers.length > 0 && (
        <Section title="Driven by time">
          {drivers.map(([id, expr]) => (
            <div key={id} className="flex items-center gap-1.5 py-0.5">
              <span className="w-[5.5em] shrink-0 text-ink-2">{MEASURES[id].name}</span>
              <TextField value={expr} label={`Expression for ${MEASURES[id].name}`} className="field-math" onCommit={(v) => actions.setDriver(id, v.trim() || null)} />
              <IconButton small label={`Stop driving ${MEASURES[id].name}`} onClick={() => actions.setDriver(id, null)}>
                <X size={15} />
              </IconButton>
            </div>
          ))}
        </Section>
      )}

      {/* Reference numbers for engineering: below the equations, which are what this bench is for. */}
      {closed && metrics.solid && <SolidProperties solid={solid} />}
    </>
  );
}
