"use client";

import { BookOpen, Plus, X } from "lucide-react";
import { useMemo, useRef, useState } from "react";
import { fixed, pretty, short } from "@/lib/format";
import { isClosedShape, MEASURES, setMeasure, shapeCentre } from "@/store/measures";
import type { MeasureId, SolidScene } from "@/store/scene";
import { actions, getCore, useStore } from "@/store/store";
import { IconButton, Readout, Section, Segmented, Slider, TextField, Toggle } from "../ui";
import { EquationCard } from "./EquationCard";

const KIND: Record<string, string> = { rectangle: "Rectangle", circle: "Circle", triangle: "Triangle", regular: "Regular polygon", polygon: "Polygon", spline: "Curved outline", line: "Line" };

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
      className="mt-2"
      onSubmit={(e) => {
        e.preventDefault();
        add();
      }}
    >
      <div className="flex gap-1.5">
        <input
          type="text"
          autoComplete="off"
          autoCapitalize="off"
          spellCheck={false}
          aria-label="New equation"
          aria-invalid={parsed ? !parsed.ok : undefined}
          data-testid="eq-new"
          placeholder="Type an equation: V = w * d * h"
          className="field field-math"
          value={src}
          onChange={(e) => setSrc(e.target.value)}
          onKeyDown={(e) => e.stopPropagation()}
        />
        <button type="submit" className="btn" aria-label="Add equation" data-testid="eq-add" disabled={!parsed?.ok}>
          <Plus size={16} />
        </button>
      </div>
      {parsed && !parsed.ok && (
        <p className="mt-1 px-1 text-[0.93em] text-ink-2" role="status">
          Character {(parsed.pos ?? 0) + 1}: {parsed.error}.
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
  const svg = useRef<SVGSVGElement>(null);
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
  const W = 300;
  const H = 150;
  const px = (v: number) => 8 + ((v - lo) / (hi - lo)) * (W - 16);
  const py = (v: number) => H - 18 - (Math.min(v, top) / top) * (H - 30);
  let path = "";
  for (let i = 0; i < samples.length; i += 2) if (Number.isFinite(samples[i + 1])) path += `${path ? "L" : "M"}${px(samples[i]).toFixed(1)} ${py(samples[i + 1]).toFixed(1)}`;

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
  const drag = (e: React.PointerEvent) => {
    const r = svg.current!.getBoundingClientRect();
    const v = lo + ((((e.clientX - r.left) / r.width) * W - 8) / (W - 16)) * (hi - lo);
    apply(Math.max(lo, Math.min(hi, v)), { label: "Vary base", key: "drag:optimize" });
  };

  return (
    <div>
      <p className="mb-2 text-ink-2">
        Volume is held at <span className="num text-ink">{fixed(V)}</span> {solid.unit}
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
      <svg
        ref={svg}
        viewBox={`0 0 ${W} ${H}`}
        className="w-full touch-none rounded-lg bg-well"
        role="img"
        aria-label={`Surface area against ${sym}. Now ${fixed(now)}, minimum ${fixed(best.y)} at ${sym} = ${fixed(best.x)}.`}
        data-testid="optimize-graph"
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId);
          drag(e);
        }}
        onPointerMove={(e) => e.currentTarget.hasPointerCapture(e.pointerId) && drag(e)}
        onPointerUp={() => actions.seal()}
      >
        <line x1="8" x2={W - 8} y1={H - 18} y2={H - 18} stroke="var(--rule-strong)" />
        <line x1={px(best.x)} x2={px(best.x)} y1={py(best.y)} y2={H - 18} stroke="var(--ink-3)" strokeDasharray="3 3" />
        <path d={path} fill="none" stroke="var(--ink)" strokeWidth="1.75" strokeLinejoin="round" />
        <circle cx={px(best.x)} cy={py(best.y)} r="4" fill="var(--paper)" stroke="var(--ink)" strokeWidth="1.5" />
        <circle cx={px(x)} cy={py(now)} r="5.5" fill="var(--amber)" stroke="var(--paper)" strokeWidth="1.5" />
        <text x={px(best.x)} y={H - 5} textAnchor="middle" fontSize="10" fill="var(--ink-2)">
          {sym} = {short(best.x)}
        </text>
        <text x={W - 10} y="13" textAnchor="end" fontSize="10" fill="var(--ink-2)">
          SA({sym})
        </text>
      </svg>
      <div className="mt-2">
        <Readout label="Surface area now" value={fixed(now)} unit={`${solid.unit}²`} testId="sa-now" />
        <Readout label="Least possible" value={fixed(best.y)} unit={`${solid.unit}²`} testId="sa-min" />
        <Readout label={`at ${sym}`} value={fixed(best.x)} unit={solid.unit} testId="x-min" />
      </div>
      {derivative && (
        <p className="mt-1 text-[0.93em] text-ink-2">
          Slope: <span className="math !not-italic">SA{"′"} = {pretty(derivative.replace(/\bx\b/g, sym))}</span>, zero at the minimum.
        </p>
      )}
      <button
        type="button"
        className="btn btn-primary mt-2.5 w-full"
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
    return core.slice([centre[0], centre[1], solid.slice.z * solid.height], [Math.sin(tilt) * Math.cos(yaw), Math.sin(tilt) * Math.sin(yaw), Math.cos(tilt)]);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [rev, solid.view, solid.slice.z, solid.slice.tilt, solid.slice.yaw, solid.height]);
  const cubes = useMemo(() => (solid.view === "cubes" ? core.fillCubes(solid.cubeUnit) : null), [core, solid.view, solid.cubeUnit, rev]); // eslint-disable-line react-hooks/exhaustive-deps
  const metrics = useStore((s) => s.metrics);
  const set = (patch: Partial<SolidScene>, key: string) => actions.mutateSolid((s) => ({ ...s, ...patch }), { label: "Adjust study", key });

  if (solid.view === "slice" && section) {
    const names = ["", "", "", "triangle", "quadrilateral", "pentagon", "hexagon"];
    return (
      <Section title="Cross-section">
        <label className="block text-ink-2">
          Height of the cut
          <Slider label="Height of the cut" testId="slice-z" value={solid.slice.z} min={0} max={1} step={0.01} onChange={(z) => set({ slice: { ...solid.slice, z } }, "slice-z")} onEnd={actions.seal} />
        </label>
        <label className="block text-ink-2">
          Tilt: {short(solid.slice.tilt, 0)}
          {"°"}
          <Slider label="Tilt of the cut" testId="slice-tilt" value={solid.slice.tilt} min={0} max={85} step={1} onChange={(tilt) => set({ slice: { ...solid.slice, tilt } }, "slice-tilt")} onEnd={actions.seal} />
        </label>
        <label className="block text-ink-2">
          Turn: {short(solid.slice.yaw, 0)}
          {"°"}
          <Slider label="Turn of the cut" value={solid.slice.yaw} min={0} max={360} step={5} onChange={(yaw) => set({ slice: { ...solid.slice, yaw } }, "slice-yaw")} onEnd={actions.seal} />
        </label>
        <Readout label="Area of the cut" value={fixed(section.area)} unit={`${solid.unit}²`} testId="slice-area" hot />
        <Readout label="Perimeter of the cut" value={fixed(section.perimeter)} unit={solid.unit} testId="slice-perimeter" />
        <p className="mt-1 text-[0.93em] text-ink-2" data-answer="">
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
        <label className="block text-ink-2">
          Unfold
          <Slider label="Unfold" testId="unfold-t" value={solid.unfold} min={0} max={1} step={0.01} onChange={(unfold) => set({ unfold }, "unfold")} onEnd={actions.seal} />
        </label>
        <div className="my-1.5">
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
        <Readout label="Area of the net" value={fixed(metrics.surface_area)} unit={`${solid.unit}²`} testId="net-area" hot />
        <Readout label="Volume it encloses" value={fixed(metrics.volume)} unit={`${solid.unit}³`} />
        <p className="mt-1 text-[0.93em] text-ink-2">Folding changes the shape, not the area: the net and the solid have the same surface.</p>
      </Section>
    );
  }
  if (solid.view === "cubes" && cubes) {
    const layers = Math.max(0, Math.min(cubes.layers, Math.round(solid.peel)));
    return (
      <Section title="Unit cubes">
        <label className="block text-ink-2">
          Layers shown: {layers} of {cubes.layers}
          <Slider label="Layers shown" testId="peel" value={layers} min={0} max={Math.max(1, cubes.layers)} step={1} onChange={(peel) => set({ peel }, "peel")} onEnd={actions.seal} />
        </label>
        <p className="my-1.5 text-[1.05em]" data-testid="cube-count" data-answer="">
          <span className="num font-medium">{layers}</span> layers {"×"} <span className="num font-medium">{cubes.per_layer}</span> cubes ={" "}
          <span className="num font-semibold text-amber-ink">{layers * cubes.per_layer}</span> cubes
        </p>
        <p className="text-[0.93em] text-ink-2">
          Each cube is 1 {solid.unit}
          {"³"}. Only whole cubes are counted{Math.abs(cubes.count - metrics.volume) > 1e-6 ? `, so the count falls short of the exact volume, ${fixed(metrics.volume)} ${solid.unit}³` : ""}.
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

export function SolidPanel() {
  const solid = useStore((s) => s.scene.solid);
  const metrics = useStore((s) => s.metrics);
  const sh = solid.shape;
  const closed = isClosedShape(sh);

  if (!sh) {
    return (
      <div className="px-4 py-5">
        <h2 className="mb-1.5 text-[1.15em] font-semibold">Draw a shape to begin</h2>
        <p className="text-ink-2">Sketch a rough rectangle, circle or triangle on the grid. Forma straightens it, snaps it to the grid and labels its sides. Then pull it upward to make a solid.</p>
        <button type="button" className="btn mt-4 w-full" onClick={() => actions.setUI({ atlas: true })}>
          <BookOpen size={16} />
          Or start from a formula in the Atlas
        </button>
      </div>
    );
  }

  const drivers = Object.entries(solid.drivers) as [MeasureId, string][];
  return (
    <>
      <Section
        title={KIND[sh.kind]}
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
            <Readout label="Base area" value={fixed(metrics.base_area)} unit={`${solid.unit}²`} testId="m-base-area" />
            {metrics.solid && (
              <>
                <Readout label="Volume" value={fixed(metrics.volume)} unit={`${solid.unit}³`} testId="m-volume" />
                <Readout label="Surface area" value={fixed(metrics.surface_area)} unit={`${solid.unit}²`} testId="m-surface-area" />
              </>
            )}
            {!metrics.solid && <p className="mt-1 text-[0.93em] text-ink-2">Drag the square handle upward to pull this shape into a solid.</p>}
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
    </>
  );
}
