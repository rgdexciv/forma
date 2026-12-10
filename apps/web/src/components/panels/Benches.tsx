"use client";

import { Pause, Play, RotateCcw, TriangleAlert } from "lucide-react";
import { useMemo } from "react";
import { fixed, short } from "@/lib/format";
import { emit } from "@/store/bus";
import { TRUSS_PRESETS } from "@/store/scene";
import { actions, getCore, useStore } from "@/store/store";
import { CAPACITY, sagScale, setLoad, trussModel } from "@/store/truss";
import { Chan, Group } from "@/wasm/forma";
import { SLOPE_RAMP } from "@/canvas/theme";
import { Typeset } from "../Typeset";
import { Dial, Headline, NumberField, Readout, Section, Segmented, TextField, Toggle } from "../ui";

/** An expression field that shows its typeset form at rest, under its own name. */
function ExprField({ name, value, label, testId, onCommit }: { name: React.ReactNode; value: string; label: string; testId: string; onCommit: (v: string) => void }) {
  const ok = getCore().parse(value).ok;
  return (
    <label className="card mb-1.5 flex min-h-[3em] items-center gap-2 py-1 pl-3 pr-1">
      <span className="shrink-0 font-math text-[1.2em] text-ink-2">{name} =</span>
      <span className="grid min-w-0 flex-1 [&>*]:col-start-1 [&>*]:row-start-1">
        <TextField value={value} label={label} testId={testId} className={`field-math peer !h-full !bg-transparent !px-1.5 ${ok ? "[&:not(:focus)]:!text-transparent" : ""}`} onCommit={onCommit} />
        {ok && (
          <span className="pointer-events-none flex min-w-0 items-center px-1.5 py-1 text-[1.34em] peer-focus:invisible" aria-hidden="true">
            <Typeset src={value} />
          </span>
        )}
      </span>
    </label>
  );
}

function ParseNote({ src, allowed }: { src: string; allowed: string[] }) {
  const p = getCore().parse(src);
  const unknown = p.ok ? (p.vars ?? []).filter((v) => !allowed.includes(v) && v !== p.lhs) : [];
  if (p.ok && unknown.length === 0) return null;
  return (
    <p className="mb-1.5 flex gap-2 px-1 text-danger" role="alert">
      <TriangleAlert size={15} className="mt-[2px] shrink-0" />
      <span>{p.ok ? `Unknown variable ${unknown.join(", ")}. Use ${allowed.join(", ")}.` : `Character ${(p.pos ?? 0) + 1}: ${p.error}.`}</span>
    </p>
  );
}

// ------------------------------------------------------------------ surface

export function SurfacePanel() {
  const sc = useStore((s) => s.scene.surface);
  const t = useStore((s) => s.scene.t);
  const core = getCore();
  const set = (patch: Partial<typeof sc>, key = "") => actions.mutate((s) => ({ ...s, surface: { ...s.surface, ...patch } }), { label: "Edit surface", key });
  const probe = useMemo(() => {
    if (!sc.point || !JSON.parse(core.engine.surface_set(sc.expr)).ok) return null;
    const [z, gx, gy] = core.engine.surface_probe(sc.point[0], sc.point[1], t);
    const steps = core.engine.surface_descend(sc.point[0], sc.point[1], t, sc.rate, 400, sc.half);
    const end = core.f32(Group.Path, Chan.Positions).slice(-3);
    return { z, gx, gy, steps, end };
  }, [core, sc.expr, sc.point, sc.rate, sc.half, t]);

  return (
    <>
      <Section title="Surface">
        <ExprField name={<i>z</i>} value={sc.expr} label="Surface expression" testId="surface-expr" onCommit={(expr) => expr.trim() && set({ expr: expr.trim() }, "surface-expr")} />
        <ParseNote src={sc.expr} allowed={["x", "y", "t"]} />
        <div className="mt-2">
          <Dial name="Range" reading={`±${short(sc.half, 1)}`} label="Range" value={sc.half} min={1} max={10} step={0.5} onChange={(half) => set({ half, point: null }, "surface-half")} onEnd={actions.seal} />
          <Dial name="Vertical scale" reading={`×${short(sc.zscale, 2)}`} label="Vertical scale" value={Math.log10(sc.zscale)} min={-1.5} max={1.5} step={0.05} onChange={(v) => set({ zscale: 10 ** v }, "surface-zscale")} onEnd={actions.seal} />
        </div>
        <div className="mt-1.5 h-2 rounded-full" style={{ background: `linear-gradient(to right, ${SLOPE_RAMP.join(", ")})` }} />
        <div className="mt-1 flex justify-between text-ink-2">
          <span>Flat</span>
          <span>Steep</span>
        </div>
      </Section>

      <Section title="Gradient descent">
        {probe ? (
          <>
            <Headline label="Ends at" value={probe.end.length === 3 ? `(${short(probe.end[0])}, ${short(probe.end[1])})` : "—"} testId="surface-end" hot />
            <div className="mt-2" />
            <Readout label="Start" value={`(${short(sc.point![0])}, ${short(sc.point![1])})`} />
            <Readout label="Height there" value={fixed(probe.z, 3)} testId="surface-z" />
            <Readout label={<span>Gradient {"∇"}f</span>} value={`(${fixed(probe.gx)}, ${fixed(probe.gy)})`} testId="surface-grad" />
            <Readout label="Steps taken" value={String(Math.max(0, probe.steps - 1))} />
            <Dial name={<span>Step size {"η"}</span>} reading={short(sc.rate, 3)} label="Step size" testId="surface-rate" value={Math.log10(sc.rate)} min={-2.5} max={0.6} step={0.05} onChange={(v) => set({ rate: 10 ** v }, "surface-rate")} onEnd={actions.seal} />
            <button type="button" className="btn btn-primary mt-2 w-full !min-h-[2.8em] !rounded-[12px]" data-testid="descend" onClick={() => emit("descend")}>
              <Play size={14} fill="currentColor" strokeWidth={1.5} />
              Roll downhill
            </button>
            {probe.steps >= 400 && <p className="mt-2 text-ink-2">Still moving after 400 steps. A larger step size gets there sooner; too large and it overshoots.</p>}
          </>
        ) : (
          <p className="text-ink-2">Click the surface to drop a point, then watch it follow the steepest way down.</p>
        )}
      </Section>
    </>
  );
}

// -------------------------------------------------------------------- field

export function FieldPanel() {
  const f = useStore((s) => s.scene.field);
  const t = useStore((s) => s.scene.t);
  const playing = useStore((s) => s.ui.fieldPlaying);
  const core = getCore();
  const set = (patch: Partial<typeof f>, key = "") => actions.mutate((s) => ({ ...s, field: { ...s.field, ...patch } }), { label: "Edit field", key });
  const probe = useMemo(() => {
    if (!JSON.parse(core.engine.field_set(f.fx, f.fy, f.fz)).ok) return null;
    const c = f.flux.center;
    const at = JSON.parse(core.engine.field_probe(c[0], c[1], c[2], t)) as { f: number[]; div: number; curl: number[] };
    const flux = f.flux.kind === "sphere" ? core.engine.field_flux_sphere(c[0], c[1], c[2], f.flux.size, t) : f.flux.kind === "square" ? core.engine.field_flux_square(c[0], c[1], c[2], 0, 0, 1, f.flux.size, t) : NaN;
    return { ...at, flux };
  }, [core, f, t]);
  const vec = (v: number[]) => `(${v.map((x) => fixed(Math.abs(x) < 5e-7 ? 0 : x)).join(", ")})`;
  const comp = (name: "fx" | "fy" | "fz", label: string) => (
    <ExprField
      name={
        <span>
          <i>F</i>
          <sub className="text-[0.7em]">
            <i>{label}</i>
          </sub>
        </span>
      }
      value={f[name]}
      label={`Field component ${label}`}
      testId={`field-${name}`}
      onCommit={(v) => v.trim() && set({ [name]: v.trim() }, `field-${name}`)}
    />
  );

  return (
    <>
      <Section
        title="Vector field"
        aside={
          <button type="button" className="btn !min-h-[2.2em]" data-testid="field-play" onClick={() => actions.setUI({ fieldPlaying: !playing })}>
            {playing ? <Pause size={13} fill="currentColor" strokeWidth={1} /> : <Play size={13} fill="currentColor" strokeWidth={1.5} />}
            {playing ? "Pause flow" : "Play flow"}
          </button>
        }
      >
        {comp("fx", "x")}
        {comp("fy", "y")}
        {comp("fz", "z")}
        {(["fx", "fy", "fz"] as const).map((k) => (
          <ParseNote key={k} src={f[k]} allowed={["x", "y", "z", "t"]} />
        ))}
        <div className="mt-2">
          <Dial name="Flow speed" reading={`×${short(f.speed, 2)}`} label="Flow speed" value={Math.log10(f.speed)} min={-1.5} max={0.7} step={0.05} onChange={(v) => set({ speed: 10 ** v }, "field-speed")} onEnd={actions.seal} />
        </div>
        <p className="text-ink-2">Each comet is carried by fourth-order Runge-Kutta steps. Blue is slow, amber fast.</p>
      </Section>

      <Section title="Flux surface">
        <Segmented
          label="Flux surface"
          size="sm"
          value={f.flux.kind}
          options={[
            { value: "sphere", label: "Sphere" },
            { value: "square", label: "Level square" },
            { value: "none", label: "None" },
          ]}
          onChange={(kind) => set({ flux: { ...f.flux, kind } })}
        />
        {f.flux.kind !== "none" && probe && (
          <>
            <div className="mt-3" />
            <Headline label={f.flux.kind === "sphere" ? "Flux out of the sphere" : "Flux up through the square"} value={fixed(Math.abs(probe.flux) < 5e-7 ? 0 : probe.flux, 3)} testId="flux" hot />
            <div className="mt-1.5" />
            <Dial name={f.flux.kind === "sphere" ? "Radius" : "Half width"} reading={short(f.flux.size)} label="Size of the flux surface" testId="flux-size" value={f.flux.size} min={0.25} max={f.half} step={0.05} onChange={(size) => set({ flux: { ...f.flux, size } }, "flux-size")} onEnd={actions.seal} />
            <Readout label="Field at its centre" value={vec(probe.f)} />
            <Readout label={<span>Divergence {"∇"} {"·"} F</span>} value={fixed(Math.abs(probe.div) < 5e-7 ? 0 : probe.div, 3)} testId="div" />
            <Readout label={<span>Curl {"∇"} {"×"} F</span>} value={vec(probe.curl)} testId="curl" />
            {f.flux.kind === "sphere" && (
              <p className="mt-1.5 text-ink-2">
                Divergence theorem: with constant divergence the flux is divergence {"×"} volume = {fixed(probe.div * (4 / 3) * Math.PI * f.flux.size ** 3, 3)}.
              </p>
            )}
          </>
        )}
      </Section>
    </>
  );
}

// ------------------------------------------------------------------- matrix

export function MatrixPanel() {
  const mx = useStore((s) => s.scene.matrix);
  const k = useStore((s) => s.ui.matrixK);
  const core = getCore();
  const e = useMemo(() => core.eigen(mx.m), [core, mx.m]);
  const setCell = (i: number, v: number) => actions.mutate((s) => ({ ...s, matrix: { ...s.matrix, m: s.matrix.m.map((x, j) => (j === i ? v : x)) } }), { label: "Edit matrix", key: `m:${i}` });
  const complex = e?.values.filter((v) => v.im > 0) ?? [];

  return (
    <>
      <Section
        title="Matrix A"
        aside={
          <button
            type="button"
            className="btn !min-h-[2.2em]"
            data-testid="matrix-replay"
            onClick={() => {
              actions.setUI({ matrixK: 0 });
              actions.animateMatrix(1);
            }}
          >
            <RotateCcw size={14} strokeWidth={2} />
            Replay
          </button>
        }
      >
        {/* Square brackets, drawn from borders so they grow with the type. */}
        <div className="relative grid grid-cols-3 gap-1.5 px-3 py-2 before:absolute before:inset-y-0 before:left-0 before:w-2 before:border-2 before:border-r-0 before:border-ink after:absolute after:inset-y-0 after:right-0 after:w-2 after:border-2 after:border-l-0 after:border-ink" role="group" aria-label="Matrix entries">
          {mx.m.map((v, i) => (
            <NumberField
              key={i}
              value={v}
              format={(x) => short(x, 3)}
              onCommit={(x) => setCell(i, x)}
              label={`Row ${Math.floor(i / 3) + 1}, column ${(i % 3) + 1}`}
              testId={`m-${i}`}
              width="100%"
              className="!min-h-[2.4em] !text-center !text-[1.3em] field-math"
            />
          ))}
        </div>
        <div className="mt-3">
          <Dial name="Blend from identity" reading={`${Math.round(k * 100)}%`} label="Blend from the identity to A" testId="matrix-k" value={k} min={0} max={1} step={0.01} onChange={(v) => actions.setUI({ matrixK: v })} />
        </div>
        {e && (
          <>
            <div className="mt-1.5" />
            <Headline label="Determinant" value={fixed(e.det, 3)} testId="det" hot />
            <p className="mb-1.5 text-ink-2" data-answer="">
              {Math.abs(e.det) < 1e-9
                ? "Determinant zero: space is flattened and the map cannot be undone."
                : `Every volume is multiplied by ${fixed(Math.abs(e.det), 3)}${e.det < 0 ? ", and shapes are turned inside out" : ""}.`}
            </p>
            <Readout label="Trace" value={fixed(e.trace, 3)} />
            <Readout label="Stretches" value={e.singular.map((v) => fixed(v)).join(", ")} />
          </>
        )}
      </Section>

      <Section title="Eigenvectors">
        <Toggle checked={mx.eigen} label="Show invariant axes" testId="eigen-toggle" onChange={(eigen) => actions.mutate((s) => ({ ...s, matrix: { ...s.matrix, eigen } }), { label: "Toggle eigenvectors" })} />
        {e && (
          <ul className="mt-1.5 space-y-1.5" data-testid="eigen-list">
            {e.real.map((sp, i) => (
              <li key={i} className="card px-3 py-2" data-answer="">
                <div className="flex items-baseline justify-between">
                  <span>
                    <span className="math">{"λ"}</span> = <span className="reading text-[1.35em] text-amber-ink">{fixed(sp.value, 3)}</span>
                  </span>
                  {sp.multiplicity > 1 && <span className="text-ink-2">repeats {sp.multiplicity} times</span>}
                </div>
                {sp.vectors.map((v, j) => (
                  <div key={j} className="num text-ink-2">
                    along ({v.map((x) => fixed(x)).join(", ")})
                  </div>
                ))}
                {sp.vectors.length < sp.multiplicity && <div className="text-ink-2">Fewer directions than repeats: the matrix shears.</div>}
              </li>
            ))}
            {complex.map((v, i) => (
              <li key={`c${i}`} className="card px-3 py-2" data-answer="">
                <span className="math">{"λ"}</span> = <span className="num font-medium">{fixed(v.re, 3)} {"±"} {fixed(v.im, 3)}i</span>
                <div className="text-ink-2">A complex pair: this plane rotates, so no real direction in it is kept.</div>
              </li>
            ))}
          </ul>
        )}
      </Section>
    </>
  );
}

// -------------------------------------------------------------------- truss

export function TrussPanel() {
  const tr = useStore((s) => s.scene.truss);
  const t = useStore((s) => s.scene.t);
  const pick = useStore((s) => s.ui.trussPick);
  const core = getCore();
  const result = useMemo(() => core.trussSolve(trussModel(tr, t, core)), [core, tr, t]);
  const worst = result.ok ? Math.max(...result.utilization!.map(Math.abs), 0) : 0;
  const sag = result.ok ? Math.max(0, ...result.displacements!.map((d) => Math.hypot(...d))) : 0;
  const showSag = useStore((s) => s.ui.layers.deflection);
  const pushes = result.ok && result.utilization!.some((v) => v < 0 && -v >= worst - 1e-9);
  const node = pick?.kind === "node" ? pick.index : null;
  const load = node !== null ? tr.loads.find((l) => l.node === node) : undefined;
  const support = node !== null ? tr.supports.find((s) => s.node === node) : undefined;
  const edit = (label: string, fn: (x: typeof tr) => typeof tr, key = "") => actions.mutate((s) => ({ ...s, truss: fn(s.truss) }), { label, key });

  return (
    <>
      <Section
        title="Truss"
        aside={
          <Segmented
            label="Example"
            size="sm"
            value=""
            options={[
              { value: "triangle", label: "Roof" },
              { value: "warren", label: "Bridge" },
              { value: "tripod", label: "Tripod" },
            ]}
            onChange={(p) => {
              actions.mutate((s) => ({ ...s, truss: structuredClone(TRUSS_PRESETS[p]) }), { label: "Load example truss" });
              actions.setUI({ trussPick: null, frameRev: useStore.getState().ui.frameRev + 1, frameIso: true });
            }}
          />
        }
      >
        {result.ok ? (
          <>
            <Headline label="Hardest-worked member" value={`${Math.round(worst * 100)}%`} unit="of capacity" testId="max-util" />
            <div className="relative mb-2.5 mt-2 h-2 overflow-hidden rounded-full bg-well" aria-hidden="true">
              <span className={`absolute inset-y-0 left-0 rounded-full ${pushes ? "bg-compression" : "bg-tension"}`} style={{ width: `${Math.min(100, worst * 100)}%` }} />
            </div>
            <Readout
              label={
                <span className="flex items-center gap-2">
                  <span className="h-2.5 w-2.5 rounded-full bg-compression" />
                  Greatest compression
                </span>
              }
              value={fixed(result.max_compression!, 1)}
              unit="kN"
              testId="max-compression"
            />
            <Readout
              label={
                <span className="flex items-center gap-2">
                  <span className="h-2.5 w-2.5 rounded-full bg-tension" />
                  Greatest tension
                </span>
              }
              value={fixed(result.max_tension!, 1)}
              unit="kN"
              testId="max-tension"
            />
            <Readout label={showSag ? `Greatest movement, drawn ×${sagScale(tr, result.displacements!)}` : "Greatest movement"} value={fixed(sag * 1000, 1)} unit="mm" testId="max-sag" />
            <p className="mt-1.5 text-ink-2">
              Colour and thickness grow with force, up to each member{"’"}s capacity of {fixed(CAPACITY, 0)} kN (20 cm{"²"} of steel at 250 MPa).
            </p>
          </>
        ) : (
          <p className="flex gap-1.5 text-danger" role="alert" data-testid="truss-error">
            <TriangleAlert size={15} className="mt-[2px] shrink-0" />
            <span>Cannot solve: {result.error}.</span>
          </p>
        )}
      </Section>

      <Section title={node !== null ? `Joint ${node + 1}` : pick?.kind === "member" ? `Member ${pick.index + 1}` : "Selection"}>
        {node !== null && tr.nodes[node] ? (
          <>
            <div className="grid grid-cols-[auto_1fr_auto_1fr] items-center gap-x-2 gap-y-1.5">
              <span className="math text-ink-2">x</span>
              <NumberField value={tr.nodes[node][0]} format={(v) => short(v)} width="100%" label="Joint x" testId="node-x" onCommit={(v) => edit("Move joint", (x) => ({ ...x, nodes: x.nodes.map((n, i) => (i === node ? [v, n[1], n[2]] : n)) }))} />
              <span className="math text-ink-2">z</span>
              <NumberField value={tr.nodes[node][2]} format={(v) => short(v)} width="100%" label="Joint z" testId="node-z" onCommit={(v) => edit("Move joint", (x) => ({ ...x, nodes: x.nodes.map((n, i) => (i === node ? [n[0], n[1], v] : n)) }))} />
            </div>
            <p className="mt-2.5 text-ink-2">Support: {support ? (support.kind === "pin" ? "pinned (held both ways)" : "roller (held vertically)") : "none"}</p>
            {load ? (
              <div className="mt-2">
                <div className="grid grid-cols-[auto_1fr_auto] items-center gap-x-2 gap-y-1.5">
                  <span className="text-ink-2">Across</span>
                  <NumberField value={load.force[0]} format={(v) => short(v, 1)} width="100%" label="Horizontal load" testId="load-x" onCommit={(v) => edit("Set load", (x) => setLoad(x, node, [v, load.force[1], load.force[2]], load.driver))} />
                  <span className="text-ink-3">kN</span>
                  <span className="text-ink-2">Up</span>
                  <NumberField value={load.force[2]} format={(v) => short(v, 1)} width="100%" label="Vertical load, negative is down" testId="load-z" onCommit={(v) => edit("Set load", (x) => setLoad(x, node, [load.force[0], load.force[1], v], load.driver))} />
                  <span className="text-ink-3">kN</span>
                </div>
                <label className="mt-2 block">
                  <span className="mb-1 block text-ink-2">
                    Scale over time (optional), a function of <span className="math">t</span>
                  </span>
                  <TextField value={load.driver ?? ""} placeholder="sin(t)" label="Load scale over time" testId="load-driver" className="field-math" onCommit={(v) => edit("Set load", (x) => setLoad(x, node, load.force, v.trim()))} />
                </label>
              </div>
            ) : (
              <p className="mt-1 text-ink-2">No load here. Pick the load tool and click the joint to add one.</p>
            )}
          </>
        ) : pick?.kind === "member" && result.ok && result.forces![pick.index] !== undefined ? (
          <>
            <Readout
              label="Axial force"
              value={fixed(result.forces![pick.index], 1)}
              unit={Math.abs(result.forces![pick.index]) < 5e-4 ? "kN, idle" : result.forces![pick.index] < 0 ? "kN, compression" : "kN, tension"}
              testId="member-force"
              hot
            />
            <Readout label="Use of capacity" value={`${Math.round(Math.abs(result.utilization![pick.index]) * 100)}%`} />
          </>
        ) : (
          <p className="text-ink-2">Select a joint to move it by numbers or edit its load. Click a member to read its force.</p>
        )}
      </Section>

      {result.ok && (
        <Section title="Reactions">
          {result.reactions!.map((r) => (
            <Readout key={r.node} label={`Joint ${r.node + 1}`} value={`${fixed(r.force[0], 1)} across, ${fixed(r.force[2], 1)} up`} unit="kN" testId={`reaction-${r.node}`} />
          ))}
        </Section>
      )}
    </>
  );
}
