"use client";

import { ChevronLeft, ChevronRight, Pause, Play, RotateCcw } from "lucide-react";
import { useMemo } from "react";
import { degText, isDefaultNumbers, num, numberPrefs, rad } from "@/lib/format";
import { LENGTH_UNITS } from "@/lib/mass";
import { actions, getCore, useStore } from "@/store/store";
import { Group, shapeTitle, type ShapeFact, type ShapeInfo, type ShapeParam, type ShapeSpec } from "@/wasm/forma";
import { Dial, Headline, IconButton, Readout, Section, Segmented, Toggle } from "../ui";
import { Properties } from "./Properties";

const UNIT: Record<ShapeFact["unit"], string> = { "": "", len: "units", area: "units²", vol: "units³", deg: "°", count: "" };

/** Ten significant figures, trailing zeros trimmed; big and tiny numbers in powers of ten. */
export function factNumber(v: number, unit: ShapeFact["unit"]): string {
  if (!Number.isFinite(v)) return "—";
  if (unit === "count" && Math.abs(v) < 1e15) return Math.round(v).toLocaleString("en-GB");
  if (v === 0) return "0";
  const a = Math.abs(v);
  if (a >= 1e9 || a < 1e-5) {
    const [m, e] = v.toExponential(8).split("e");
    return `${m.replace(/\.?0+$/, "")} × 10${superscript(Number(e))}`;
  }
  const s = v.toPrecision(10);
  return s.includes(".") ? s.replace(/\.?0+$/, "") : s;
}

const SUP: Record<string, string> = { "-": "⁻", "0": "⁰", "1": "¹", "2": "²", "3": "³", "4": "⁴", "5": "⁵", "6": "⁶", "7": "⁷", "8": "⁸", "9": "⁹" };
const superscript = (n: number) => String(n).split("").map((c) => SUP[c] ?? c).join("");

function paramReading(p: ShapeParam, v: number): string {
  if (p.step >= 1) return Math.round(v).toLocaleString("en-GB");
  const a = Math.abs(v);
  if (a !== 0 && (a >= 1e5 || a < 1e-3)) return factNumber(v, "");
  return String(Number(v.toPrecision(4)));
}

/** One control: a slider (straight or logarithmic), a switch, or a choice. */
function ParamControl({ p, value }: { p: ShapeParam; value: number }) {
  const set = (v: number) => actions.setShapeParam(p.key, v, true);
  const end = () => actions.seal();
  if (p.options.length === 2 && p.options[0] === "Off" && p.options[1] === "On")
    return <Toggle checked={value > 0.5} label={p.name} testId={`param-${p.key}`} onChange={(on) => actions.setShapeParam(p.key, on ? 1 : 0)} />;
  if (p.options.length > 0) {
    const short = p.options.length <= 3 && p.options.every((o) => o.length <= 14);
    return (
      <div className="py-1">
        <div className="mb-1 text-ink-2">{p.name}</div>
        {short ? (
          <Segmented size="sm" label={p.name} value={String(Math.round(value))} options={p.options.map((o, i) => ({ value: String(i), label: o }))} onChange={(v) => actions.setShapeParam(p.key, Number(v))} />
        ) : (
          <select aria-label={p.name} data-testid={`param-${p.key}`} className="field" value={Math.round(value)} onChange={(e) => actions.setShapeParam(p.key, Number(e.target.value))}>
            {p.options.map((o, i) => (
              <option key={o} value={i}>
                {o}
              </option>
            ))}
          </select>
        )}
      </div>
    );
  }
  if (p.log) {
    const lo = Math.log10(p.min);
    const hi = Math.log10(p.max);
    return (
      <Dial
        name={p.name}
        reading={`${paramReading(p, value)}`}
        label={p.name}
        testId={`param-${p.key}`}
        value={Math.log10(Math.max(value, p.min))}
        min={lo}
        max={hi}
        step={(hi - lo) / 600}
        onChange={(x) => {
          const v = 10 ** x;
          set(p.step >= 1 ? Math.round(v) : v);
        }}
        onEnd={end}
      />
    );
  }
  return <Dial name={p.name} reading={paramReading(p, value)} label={p.name} testId={`param-${p.key}`} value={value} min={p.min} max={p.max} step={p.step} onChange={set} onEnd={end} />;
}

/** A fact in the chosen number style; left at the default it keeps ten significant figures. */
function factReading(v: number, unit: ShapeFact["unit"]): [string, string] {
  if (unit === "count") return [factNumber(v, unit), ""];
  const exact = isDefaultNumbers();
  if (unit === "deg") {
    if (numberPrefs().angle === "rad") return [exact ? factNumber(rad(v), "") : num(rad(v), 6), " rad"];
    return [exact ? factNumber(v, unit) : num(v, 6), "°"];
  }
  return [exact ? factNumber(v, unit) : num(v, 6), UNIT[unit]];
}

function Fact({ f }: { f: ShapeFact }) {
  const [text, unit] = f.value !== undefined ? factReading(f.value, f.unit) : ["", UNIT[f.unit]];
  return (
    <div className="border-t border-rule py-[0.45em] first:border-t-0" data-fact={f.label}>
      <div className="flex items-baseline justify-between gap-3">
        <span className="text-ink-2">{f.label}</span>
        {f.value !== undefined ? (
          <span className="num shrink-0 whitespace-nowrap text-right">
            <span className="font-semibold" data-answer="">
              {text}
            </span>
            {unit && unit !== "°" && <span className="ml-1 text-ink-3">{unit.trim()}</span>}
            {unit === "°" && <span className="text-ink-3">°</span>}
          </span>
        ) : (
          <span className="text-right font-medium [text-wrap:pretty]" data-answer="">
            {f.text}
          </span>
        )}
      </div>
      {f.exact && <div className="math mt-0.5 text-right text-[1.08em] text-ink-2 [overflow-wrap:anywhere]">= {f.exact}</div>}
    </div>
  );
}

const squash = (s: string) => s.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");

/** Other names worth showing: not the name again in other punctuation, and not a bare Johnson number when there are words. */
function otherNames(spec: ShapeSpec): string[] {
  const own = squash(spec.name);
  const seen = new Set([own]);
  const out = spec.aka.filter((a) => {
    const k = squash(a);
    if (seen.has(k)) return false;
    seen.add(k);
    return true;
  });
  const words = out.filter((a) => !/^J\d+$/.test(a));
  return words.length ? words : out;
}

/** Previous and next shape in the same family, for browsing without the library. */
function neighbours(spec: ShapeSpec): [ShapeSpec | undefined, ShapeSpec | undefined] {
  const all = getCore().shapes().shapes.filter((s) => s.family === spec.family);
  const i = all.findIndex((s) => s.id === spec.id);
  return [all[i - 1], all[i + 1]];
}

/** The plane through a closed shape and the figure it cuts. */
function CutStudy({ info }: { info: ShapeInfo }) {
  const cut = useStore((s) => s.ui.cut);
  const c = useStore((s) => s.ui.cutInfo);
  const step = useStore((s) => s.ui.prefs.angleSnap) || 1;
  const set = (patch: Partial<typeof cut>) => actions.setUI({ cut: { ...cut, ...patch } });
  const b = info.bounds ?? [0, 0, 0, 0, 0, 1];
  const z = b[2] + (b[5] - b[2]) * cut.z;
  const u = "units";
  return (
    <Section title="Section" aside={<span className="text-ink-3">plane figure</span>}>
      <Headline label="Area of the cut" value={c ? num(c.area) : "—"} unit={`${u}²`} testId="cut-area" hot />
      <div className="mb-1.5 mt-1.5">
        <Readout label="Perimeter" value={c ? num(c.perimeter) : "—"} unit={u} testId="cut-perimeter" />
        {c && c.area > 0 && (
          <>
            <Readout label="Centroid" value={`(${c.centroid.map((x) => num(x)).join(", ")})`} testId="cut-centroid" />
            <div className="mt-1 border-t border-rule pt-1 text-ink-2">Second moments of area, {u}⁴</div>
            <Readout label={<span className="math">I<sub>u</sub></span>} value={num(c.iu)} testId="cut-iu" />
            <Readout label={<span className="math">I<sub>v</sub></span>} value={num(c.iv)} testId="cut-iv" />
            <Readout label={<span className="math">I<sub>uv</sub></span>} value={num(Math.abs(c.iuv) < 1e-12 ? 0 : c.iuv)} testId="cut-iuv" />
            <Readout label={<span>Polar, <span className="math">J</span></span>} value={num(c.iu + c.iv)} testId="cut-j" />
            <Readout label={<span>Principal, <span className="math">I</span>₁ and <span className="math">I</span>₂</span>} value={`${num(c.i1)}, ${num(c.i2)}`} testId="cut-principal" />
          </>
        )}
      </div>
      <Dial name="Height" reading={`${num(z)} ${u}`} label="Height of the cutting plane" testId="cut-z" value={cut.z} min={0} max={1} step={0.005} onChange={(v) => set({ z: v })} />
      <Dial name="Tilt" reading={degText(cut.tilt, 0)} label="Tilt of the cutting plane" testId="cut-tilt" value={cut.tilt} min={0} max={90} step={Math.min(step, 15)} onChange={(v) => set({ tilt: v })} />
      <Dial name="Turn" reading={degText(cut.yaw, 0)} label="Turn of the cutting plane" testId="cut-yaw" value={cut.yaw} min={0} max={360} step={step} onChange={(v) => set({ yaw: v })} />
      <p className="mt-1 text-ink-2" data-answer="" data-testid="cut-summary">
        {!c
          ? "Cutting…"
          : c.loops === 0
            ? "The plane misses the shape."
            : `${c.loops - c.holes === 1 ? "One piece" : `${c.loops - c.holes} pieces`}${c.holes ? `, ${c.holes === 1 ? "one hole" : `${c.holes} holes`}` : ""}. Moments are about the section's centroid, along the plane's own u and v.`}
      </p>
    </Section>
  );
}

/** Mass properties of a closed library shape, read once per build. */
function ShapeProperties({ info }: { info: ShapeInfo }) {
  const rev = useStore((s) => s.shapeRev);
  const unit = useStore((s) => s.ui.prefs.shapeUnit);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const props = useMemo(() => getCore().massProperties(Group.Shape), [rev]);
  const note = info.faceted
    ? "Exact: every face is flat, so the integrals over the surface are exact."
    : `Computed on the drawn mesh of ${props.triangles.toLocaleString("en-GB")} flat triangles, so slightly under the curved shape; the exact volume and area are in Exact measures.`;
  return (
    <Properties
      props={props}
      unit={unit}
      note={note}
      unitControl={
        <div className="flex items-center gap-2 py-1">
          <span className="w-[4.6rem] shrink-0 text-ink-2">One unit is</span>
          <Segmented size="sm" label="One unit is" value={unit} options={LENGTH_UNITS.map((v) => ({ value: v, label: v }))} onChange={(v) => actions.setPrefs({ shapeUnit: v })} />
        </div>
      }
    />
  );
}

export function ShapesPanel() {
  const core = getCore();
  const id = useStore((s) => s.scene.shapes.id);
  const values = useStore((s) => s.scene.shapes.params);
  const info = useStore((s) => s.shape);
  const playing = useStore((s) => s.ui.shapePlaying);
  const spin = useStore((s) => s.ui.hyperSpin);
  const turn = useStore((s) => s.ui.hyper);
  const spec = core.shape(id) ?? core.shapes().shapes[0];
  const [prev, next] = useMemo(() => (spec ? neighbours(spec) : [undefined, undefined]), [spec]);
  if (!spec) return <p className="px-4 py-5 text-ink-2">The shape library is empty.</p>;
  const changed = Object.keys(values).length > 0;
  const frames = info?.frames.length ?? 0;
  const dims = info?.hyper?.dim ?? 4;
  const cutting = useStore((s) => s.ui.layers.section);
  const closed = !!info?.ok && info.solid && info.kind === "space";

  return (
    <>
      <Section title={spec.family} fold={false} aside={<span className="text-ink-3">{spec.tier}</span>}>
        <div className="flex items-start justify-between gap-2">
          <h2 className="text-[1.55em] font-semibold leading-tight tracking-[-0.015em] [text-wrap:balance]" data-testid="shape-name">
            {shapeTitle(spec.name)}
          </h2>
          <div className="-mr-1.5 flex shrink-0">
            <IconButton small tip="below" label={prev ? `Previous: ${shapeTitle(prev.name)}` : "First in its family"} disabled={!prev} data-testid="shape-prev" onClick={() => prev && actions.loadShape(prev.id)}>
              <ChevronLeft size={16} strokeWidth={2} />
            </IconButton>
            <IconButton small tip="below end" label={next ? `Next: ${shapeTitle(next.name)}` : "Last in its family"} disabled={!next} data-testid="shape-next" onClick={() => next && actions.loadShape(next.id)}>
              <ChevronRight size={16} strokeWidth={2} />
            </IconButton>
          </div>
        </div>
        {otherNames(spec).length > 0 && <p className="mt-0.5 text-ink-3">Also called {otherNames(spec).join(", ")}</p>}
        <p className="mt-2 leading-relaxed text-ink-2 [text-wrap:pretty]">{spec.about}</p>
        <button type="button" className="btn btn-quiet -ml-3 mt-1" data-testid="library-from-panel" onClick={() => actions.setUI({ library: true, atlas: false, teach: false })}>
          Browse the library
          <kbd>L</kbd>
        </button>
      </Section>

      {closed && cutting && info && <CutStudy info={info} />}

      {spec.params.length > 0 && (
        <Section
          title="Shape it"
          aside={
            changed ? (
              <button type="button" className="btn btn-quiet !min-h-[2em] !px-2" data-testid="shape-reset" onClick={() => actions.resetShapeParams()}>
                <RotateCcw size={14} strokeWidth={2} />
                Reset
              </button>
            ) : undefined
          }
        >
          <div className="space-y-1.5">
            {spec.params.map((p) => (
              <ParamControl key={p.key} p={p} value={values[p.key] ?? p.value} />
            ))}
          </div>
        </Section>
      )}

      {frames > 1 && (
        <Section title="Motion">
          <button type="button" className="btn btn-primary w-full" data-testid="shape-play" onClick={() => actions.setUI({ shapePlaying: !playing })}>
            {playing ? <Pause size={15} fill="currentColor" strokeWidth={1} /> : <Play size={15} fill="currentColor" strokeWidth={1.5} />}
            {playing ? "Pause" : info?.frames_mode === "body" ? "Drop it and watch it roll" : "Play"}
          </button>
        </Section>
      )}

      {spec.kind === "hyper" && (
        <Section title={dims > 4 ? `Turn in ${dims} dimensions` : "Turn in four dimensions"}>
          <Toggle checked={spin} label="Keep turning" testId="hyper-spin" onChange={(v) => actions.setUI({ hyperSpin: v })} />
          {(["x", "y", "z"] as const).map((a, i) => (
            <Dial
              key={a}
              name={
                <span>
                  Turn in the <span className="math">{a}w</span> plane
                </span>
              }
              reading={degText((((turn[i] % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI)) * (180 / Math.PI), 0)}
              label={`Turn in the ${a}w plane`}
              testId={`hyper-${a}w`}
              value={((turn[i] % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI)}
              min={0}
              max={2 * Math.PI}
              step={0.01}
              onChange={(v) => {
                const next = [...turn] as [number, number, number];
                next[i] = v;
                actions.setUI({ hyper: next, hyperSpin: false });
              }}
            />
          ))}
          <p className="mt-1 text-ink-2">Colour is the fourth coordinate: blue on one side of the hidden axis, red on the other.</p>
        </Section>
      )}

      <Section title="Exact measures">
        {info && !info.ok ? (
          <p className="text-danger" role="alert">
            {info.error}
          </p>
        ) : (
          <div data-testid="shape-facts">
            {(info?.facts ?? []).map((f, i) => (
              <Fact key={`${f.label}-${i}`} f={f} />
            ))}
          </div>
        )}
      </Section>

      {closed && info && <ShapeProperties info={info} />}

      {info?.ok && info.notes.length > 0 && (
        <Section title="Notes">
          <ul className="space-y-1.5 text-ink-2" data-testid="shape-notes">
            {info.notes.map((n) => (
              <li key={n} className="leading-relaxed [text-wrap:pretty]">
                {n}
              </li>
            ))}
          </ul>
        </Section>
      )}
    </>
  );
}
