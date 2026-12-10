"use client";

import { Check, Link2, Lock, LockOpen, TriangleAlert, X } from "lucide-react";
import { useMemo, useState } from "react";
import { deg, fixed, rad, short } from "@/lib/format";
import { evalEquation, workedSteps, type EqState, type VarState } from "@/store/equations";
import { MEASURES } from "@/store/measures";
import type { Equation } from "@/store/scene";
import { actions, getCore, useStore } from "@/store/store";
import { Plot } from "../Plot";
import { Typeset } from "../Typeset";
import { IconButton, NumberField, Scrub, TextField } from "../ui";

const show = (v: VarState) => fixed(v.angle ? deg(v.value) : v.value, v.angle ? 1 : 2);

const hoverVar = (eq: Equation, name: string | null) => {
  if (!name) return actions.setUI({ hotChip: null, hot: null });
  actions.setUI({ hotChip: { eq: eq.id, name }, hot: eq.bind[name] ?? null });
};

function VariableRow({ state, v, index }: { state: EqState; v: VarState; index: number }) {
  const eq = state.eq;
  const armed = useStore((s) => s.ui.armed);
  const hotChip = useStore((s) => s.ui.hotChip);
  const isArmed = armed?.eq === eq.id && armed.name === v.name;
  const isHot = hotChip?.eq === eq.id && hotChip.name === v.name;
  const unbound = v.role === "const";
  const name = v.measure ? MEASURES[v.measure].name : v.role === "output" ? "result" : "not bound: a number you set";
  const scrubs = (v.role === "dimension" && !v.locked) || v.role === "const";

  return (
    <div className="grid grid-cols-[auto_1fr_auto_auto] items-center gap-x-2.5 py-[3px]" onPointerEnter={() => hoverVar(eq, v.name)} onPointerLeave={() => hoverVar(eq, null)}>
      <button
        type="button"
        className="chip"
        data-chip={`${eq.id}:${v.name}`}
        data-testid={`chip-${index}-${v.name}`}
        data-state={isArmed ? "armed" : unbound ? "unbound" : "bound"}
        data-hot={isHot || undefined}
        aria-pressed={isArmed}
        aria-label={
          isArmed
            ? `Binding ${v.name}: click part of the model, or press again to cancel`
            : v.measure
              ? `${v.name} follows the ${MEASURES[v.measure].name}. Press to rebind.`
              : unbound
                ? `${v.name} is not bound. Press, then click part of the model.`
                : `${v.name} is the result of this equation. Press, then click part of the model to compare it with a measurement.`
        }
        onFocus={() => hoverVar(eq, v.name)}
        onBlur={() => hoverVar(eq, null)}
        onClick={() => actions.arm(eq.id, v.name)}
      >
        <span className="math leading-none">{v.name}</span>
      </button>
      <span className="min-w-0 truncate text-ink-2">
        {isArmed ? (
          <span className="text-amber-ink">Click an edge or face</span>
        ) : scrubs ? (
          <Scrub
            value={v.angle ? deg(v.value) : v.value}
            step={v.angle ? 5 : 1}
            min={v.role === "dimension" ? (v.angle ? 5 : 0.1) : undefined}
            onEnd={actions.seal}
            onChange={(x) => {
              const value = v.angle ? rad(x) : x;
              if (v.measure) actions.setMeasure(v.measure, value, { label: `Change ${v.name}`, key: `scrub:${v.measure}` });
              else actions.editVariable(eq.id, v.name, value);
            }}
          >
            {name}
          </Scrub>
        ) : (
          name
        )}
      </span>
      <span className="flex items-baseline gap-1.5">
        <NumberField
          value={v.angle ? deg(v.value) : v.value}
          format={(x) => fixed(x, v.angle ? 1 : 2)}
          onCommit={(x) => actions.editVariable(eq.id, v.name, v.angle ? rad(x) : x)}
          label={`Value of ${v.name}`}
          testId={`var-${index}-${v.name}`}
          answer={v.role === "output" || v.role === "derived"}
          disabled={v.role === "dimension" && v.locked}
          className={v.role === "output" ? "font-semibold" : "font-medium"}
        />
        <span className="w-[2.1em] text-ink-3">{v.unit}</span>
      </span>
      <span className="flex min-w-[1.95rem] justify-end">
        {v.role === "dimension" && v.measure && (
          <IconButton
            small
            tip="above"
            label={v.locked ? `Unlock ${v.name}` : `Lock ${v.name}`}
            hint={v.locked ? "Let the solver change it again." : "Hold it still while other values are solved."}
            pressed={v.locked}
            data-testid={`lock-${index}-${v.name}`}
            onClick={() => actions.toggleLock(v.measure!)}
          >
            {v.locked ? <Lock size={14} strokeWidth={2} className="text-amber-ink" /> : <LockOpen size={14} strokeWidth={1.75} />}
          </IconButton>
        )}
        {isArmed && v.measure && (
          <button
            type="button"
            className="btn btn-quiet !min-h-[2em] !px-2"
            onClick={() => {
              actions.bindVariable(eq.id, v.name, null);
              actions.setUI({ armed: null });
            }}
          >
            Unbind
          </button>
        )}
        {!v.measure && v.role !== "output" && !isArmed && (
          <IconButton small tip="above" label={`Bind ${v.name} to the model`} hint="Then click an edge or a face." onClick={() => actions.arm(eq.id, v.name)}>
            <Link2 size={14} strokeWidth={1.75} />
          </IconButton>
        )}
      </span>
    </div>
  );
}

/** The result against one of its variables, with the tangent and its exact derivative. */
function EquationGraph({ state }: { state: EqState }) {
  const core = getCore();
  const choices = state.vars.filter((v) => v.name !== state.output && (v.role === "dimension" || v.role === "const") && !v.angle);
  const [pick, setPick] = useState<string | null>(null);
  const v = choices.find((c) => c.name === pick) ?? choices[choices.length - 1];
  const out = state.vars.find((x) => x.name === state.output);
  if (!v || !out) return null;
  const rhs = state.eq.src.slice(state.eq.src.indexOf("=") + 1).trim();
  const vars = Object.fromEntries(state.vars.map((x) => [x.name, x.value]));
  const lo = v.value > 0 ? 0 : v.value * 2;
  const hi = v.value > 0 ? v.value * 2 : Math.max(1, -v.value);
  const samples = core.sample(rhs, v.name, vars, lo === 0 ? hi * 1e-4 : lo, hi, 120);
  const now = core.evaluate(rhs, vars);
  let top = now * 1.2;
  for (let i = 1; i < samples.length; i += 2) if (samples[i] < now * 4.2) top = Math.max(top, samples[i]);
  if (!(top > 0)) return <p className="px-1 pt-2 text-ink-2">The result is not positive here, so there is nothing to plot.</p>;
  const derivative = core.differentiate(rhs, v.name);
  const slope = derivative ? core.evaluate(derivative, vars) : NaN;

  return (
    <div className="enter pt-2.5">
      {choices.length > 1 && (
        <div className="mb-2 flex items-center gap-1.5 px-1 text-ink-2">
          <span>
            <span className="math">{out.name}</span> against
          </span>
          {choices.map((c) => (
            <button key={c.name} type="button" className="chip" aria-pressed={c === v} data-hot={c === v || undefined} onClick={() => setPick(c.name)}>
              <span className="math leading-none">{c.name}</span>
            </button>
          ))}
        </div>
      )}
      <Plot
        samples={samples}
        lo={lo}
        hi={hi}
        top={top}
        x={v.value}
        y={now}
        slope={slope}
        xName={<span className="math">{v.name}</span>}
        yName={<span className="math">{out.name}</span>}
        label={`${out.name} against ${v.name}. Now ${fixed(now)} at ${fixed(v.value)}.`}
        testId="eq-graph"
        onMove={(x) => {
          const value = Math.max(hi * 0.01, Math.round(x * 20) / 20);
          if (v.locked) return;
          if (v.measure) actions.setMeasure(v.measure, value, { label: `Change ${v.name}`, key: `graph:${v.measure}` });
          else actions.editVariable(state.eq.id, v.name, value);
        }}
        onEnd={actions.seal}
      />
      {derivative && Number.isFinite(slope) && (
        <p className="mt-2 flex flex-wrap items-center gap-x-1 px-1 text-ink-2" data-answer="">
          <span>Slope here:</span>
          <Typeset src={`d${out.name} / d${v.name} = ${derivative}`} className="text-[1.12em] text-ink" />
          <span>
            = <span className="num font-semibold text-ink">{short(slope, 2)}</span>
          </span>
        </p>
      )}
    </div>
  );
}

export function EquationCard({ eq, index }: { eq: Equation; index: number }) {
  const solid = useStore((s) => s.scene.solid);
  const metrics = useStore((s) => s.metrics);
  const t = useStore((s) => s.scene.t);
  const pending = useStore((s) => s.ui.pending);
  const hotChip = useStore((s) => s.ui.hotChip);
  const [revealed, setRevealed] = useState(0);
  const [graph, setGraph] = useState(false);
  const core = getCore();
  const state = useMemo(() => evalEquation(core, solid, metrics, eq, t), [core, solid, metrics, eq, t]);
  const steps = useMemo(() => workedSteps(state, show), [state]);
  const mine = pending?.eq === eq.id ? pending : null;
  const out = state.vars.find((v) => v.name === state.output);
  const plots = !!out && state.vars.some((v) => v.name !== state.output && (v.role === "dimension" || v.role === "const") && !v.angle);

  return (
    <article className="card p-1.5" data-testid={`eq-${index}`}>
      <div className="flex items-start gap-1">
        {/* The source is always a text field; at rest its typeset form lies over it. */}
        <div className="group relative grid min-h-[3em] min-w-0 flex-1 [&>*]:col-start-1 [&>*]:row-start-1">
          <TextField
            value={eq.src}
            onCommit={(src) => src.trim() && actions.updateEquation(eq.id, src.trim())}
            label={`Equation ${index + 1}`}
            testId={`eq-src-${index}`}
            invalid={!state.parse.ok}
            className={`field-math peer !h-full !bg-transparent ${state.parse.ok ? "[&:not(:focus)]:!text-transparent" : ""}`}
          />
          {state.parse.ok && (
            <span className="pointer-events-none flex min-w-0 items-center px-2.5 py-1.5 text-[1.5em] peer-focus:invisible" aria-hidden="true">
              <Typeset src={eq.src} hot={hotChip?.eq === eq.id ? hotChip.name : null} onHover={(n) => hoverVar(eq, n)} />
            </span>
          )}
        </div>
        <IconButton small tip="below end" className="mt-1.5" label="Remove equation" onClick={() => actions.removeEquation(eq.id)}>
          <X size={14} strokeWidth={2} />
        </IconButton>
      </div>

      {!state.parse.ok ? (
        <p className="flex gap-2 px-2.5 pb-1.5 pt-1 text-danger" role="alert">
          <TriangleAlert size={15} className="mt-[2px] shrink-0" />
          <span>
            Cannot read this at character {(state.parse.pos ?? 0) + 1}: {state.parse.error}.
          </span>
        </p>
      ) : (
        <div className="px-1.5 pb-1">
          <div>
            {state.vars.map((v) => (
              <VariableRow key={v.name} state={state} v={v} index={index} />
            ))}
          </div>

          {mine && (
            <div className="enter mt-2 rounded-[10px] bg-amber-wash p-3" role="group" aria-label="Choose what to solve for">
              <p className="mb-2">
                Several dimensions could change to make <span className="math">{mine.name}</span> = {fixed(mine.value)}. Which one should give way?
              </p>
              <div className="flex flex-wrap gap-1.5">
                {mine.options.map((o) => (
                  <button key={o.name} type="button" className="btn btn-amber" data-testid={`solve-for-${o.name}`} onClick={() => actions.solveFor(eq.id, mine.name, mine.value, o.name)}>
                    <span className="math">{o.name}</span>
                    <span className="font-medium">{MEASURES[o.measure].name}</span>
                  </button>
                ))}
                <button type="button" className="btn btn-quiet" onClick={() => actions.setUI({ pending: null })}>
                  Cancel
                </button>
              </div>
            </div>
          )}

          {state.check && !state.check.holds && (
            <div className="enter mt-2 rounded-[10px] bg-amber-wash p-3" role="status" data-testid="assumption-callout">
              <p className="mb-2.5 flex gap-2">
                <TriangleAlert size={15} className="mt-[2px] shrink-0 text-amber-ink" />
                <span>{state.check.message}</span>
              </p>
              <button type="button" className="btn btn-amber w-full" data-testid="use-cosines" onClick={() => actions.useLawOfCosines(eq.id)}>
                Switch to the Law of Cosines
              </button>
            </div>
          )}

          <div className="mt-1.5 space-y-1">
            {state.units && !state.units.ok && (
              <p className="flex gap-2 px-1 text-danger" role="alert">
                <TriangleAlert size={15} className="mt-[2px] shrink-0" />
                <span>Units do not match: {state.units.issues?.join("; ")}.</span>
              </p>
            )}
            {state.measured !== undefined && out && (
              <p className="flex gap-2 px-1 text-amber-ink" role="status" data-answer="">
                <TriangleAlert size={15} className="mt-[2px] shrink-0" />
                <span>
                  The formula gives {fixed(state.rhs)} {out.unit}, but the model measures {fixed(state.measured)} {out.unit}. Check the formula.
                </span>
              </p>
            )}
            {!state.output && state.parse.equation && (!state.check || state.check.holds) && (
              <p className={`flex gap-2 px-1 ${state.holds ? "text-ink-2" : "text-amber-ink"}`} data-answer="">
                {state.holds ? <Check size={15} className="mt-[2px] shrink-0" /> : <TriangleAlert size={15} className="mt-[2px] shrink-0" />}
                <span>
                  Left side {fixed(state.lhs)}, right side {fixed(state.rhs)}. {state.holds ? "The equation holds." : "The two sides differ."}
                </span>
              </p>
            )}
            <div className="flex min-h-8 items-center gap-1">
              <span className="mr-auto flex min-w-0 items-center gap-1.5 truncate px-1 text-ink-3">
                {state.units?.ok && state.units.rhs && state.units.rhs !== "1" && (
                  <>
                    <Check size={13} strokeWidth={2.25} className="shrink-0" />
                    Units agree: {state.units.rhs}
                  </>
                )}
              </span>
              {plots && (
                <button type="button" className="btn btn-quiet !min-h-[2.1em] !px-2.5" aria-pressed={graph} data-testid={`graph-${index}`} onClick={() => setGraph(!graph)}>
                  {graph ? "Hide graph" : "Graph"}
                </button>
              )}
              {steps.length > 1 && (
                <button type="button" className="btn btn-quiet !min-h-[2.1em] !px-2.5" data-testid={`steps-${index}`} onClick={() => setRevealed((n) => (n >= steps.length ? 0 : n + 1))}>
                  {revealed === 0 ? "Working" : revealed >= steps.length ? "Hide working" : "Next step"}
                </button>
              )}
            </div>
            {revealed > 0 && (
              <ol className="space-y-1" aria-live="polite">
                {steps.slice(0, revealed).map((line, i) => {
                  const unit = i === steps.length - 1 && out?.unit && line.endsWith(out.unit) ? out.unit : "";
                  return (
                    <li key={i} className="enter flex items-center gap-1.5 overflow-x-auto rounded-[8px] bg-raised px-3 py-2">
                      <Typeset src={unit ? line.slice(0, -unit.length).trim() : line} className="text-[1.22em]" />
                      {unit && <span className="text-ink-3">{unit}</span>}
                    </li>
                  );
                })}
              </ol>
            )}
            {graph && plots && <EquationGraph state={state} />}
          </div>
        </div>
      )}
    </article>
  );
}
