"use client";

import { Check, Link2, Lock, LockOpen, TriangleAlert, X } from "lucide-react";
import { useMemo, useState } from "react";
import { deg, fixed, pretty, rad } from "@/lib/format";
import { evalEquation, workedSteps, type EqState, type VarState } from "@/store/equations";
import { MEASURES } from "@/store/measures";
import type { Equation } from "@/store/scene";
import { actions, getCore, useStore } from "@/store/store";
import { IconButton, NumberField, TextField } from "../ui";

const show = (v: VarState) => fixed(v.angle ? deg(v.value) : v.value, v.angle ? 1 : 2);

function VariableRow({ state, v, index }: { state: EqState; v: VarState; index: number }) {
  const eq = state.eq;
  const armed = useStore((s) => s.ui.armed);
  const hotChip = useStore((s) => s.ui.hotChip);
  const isArmed = armed?.eq === eq.id && armed.name === v.name;
  const isHot = hotChip?.eq === eq.id && hotChip.name === v.name;
  const unbound = v.role === "const";
  const hover = (on: boolean) => actions.setUI(on ? { hotChip: { eq: eq.id, name: v.name }, hot: v.measure ?? null } : { hotChip: null, hot: null });

  return (
    <div className="grid grid-cols-[auto_1fr_auto_auto] items-center gap-x-2 py-[3px]" onPointerEnter={() => hover(true)} onPointerLeave={() => hover(false)}>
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
        onFocus={() => hover(true)}
        onBlur={() => hover(false)}
        onClick={() => actions.arm(eq.id, v.name)}
      >
        <span className="math">{v.name}</span>
      </button>
      <span className="min-w-0 truncate text-[0.93em] text-ink-2">
        {isArmed ? (
          <span className="text-amber-ink">Click an edge or face</span>
        ) : v.measure ? (
          MEASURES[v.measure].name
        ) : v.role === "output" ? (
          "result"
        ) : (
          "not bound: a number you set"
        )}
      </span>
      <span className="flex items-baseline gap-1">
        <NumberField
          value={v.angle ? deg(v.value) : v.value}
          format={(x) => fixed(x, v.angle ? 1 : 2)}
          onCommit={(x) => actions.editVariable(eq.id, v.name, v.angle ? rad(x) : x)}
          label={`Value of ${v.name}`}
          testId={`var-${index}-${v.name}`}
          answer={v.role === "output" || v.role === "derived"}
          disabled={v.role === "dimension" && v.locked}
          className={v.role === "output" ? "font-medium" : ""}
        />
        <span className="w-[2.6em] text-[0.93em] text-ink-3">{v.unit}</span>
      </span>
      <span className="flex min-w-[2rem] justify-end">
        {v.role === "dimension" && v.measure && (
          <IconButton small label={v.locked ? `Unlock ${v.name}` : `Lock ${v.name}`} pressed={v.locked} data-testid={`lock-${index}-${v.name}`} onClick={() => actions.toggleLock(v.measure!)}>
            {v.locked ? <Lock size={15} /> : <LockOpen size={15} />}
          </IconButton>
        )}
        {isArmed && v.measure && (
          <button type="button" className="btn btn-quiet !min-h-[2em] !px-2 text-[0.93em]" onClick={() => { actions.bindVariable(eq.id, v.name, null); actions.setUI({ armed: null }); }}>
            Unbind
          </button>
        )}
        {!v.measure && v.role !== "output" && !isArmed && (
          <IconButton small label={`Bind ${v.name} to the model`} onClick={() => actions.arm(eq.id, v.name)}>
            <Link2 size={15} />
          </IconButton>
        )}
      </span>
    </div>
  );
}

export function EquationCard({ eq, index }: { eq: Equation; index: number }) {
  const solid = useStore((s) => s.scene.solid);
  const metrics = useStore((s) => s.metrics);
  const t = useStore((s) => s.scene.t);
  const pending = useStore((s) => s.ui.pending);
  const hide = useStore((s) => s.ui.hideAnswers);
  const [revealed, setRevealed] = useState(0);
  const core = getCore();
  const state = useMemo(() => evalEquation(core, solid, metrics, eq, t), [core, solid, metrics, eq, t]);
  const micros = useMemo(() => core.parseMicros(eq.src), [core, eq.src]);
  const steps = useMemo(() => workedSteps(state, show), [state]);
  const mine = pending?.eq === eq.id ? pending : null;
  const out = state.vars.find((v) => v.name === state.output);

  return (
    <article className="rounded-xl bg-well/60 p-2.5 shadow-[inset_0_0_0_1px_var(--rule)]" data-testid={`eq-${index}`}>
      <div className="flex items-center gap-1">
        <TextField
          value={eq.src}
          onCommit={(src) => src.trim() && actions.updateEquation(eq.id, src.trim())}
          label={`Equation ${index + 1}`}
          testId={`eq-src-${index}`}
          invalid={!state.parse.ok}
          className="field-math !bg-transparent"
        />
        <IconButton small label="Remove equation" onClick={() => actions.removeEquation(eq.id)}>
          <X size={15} />
        </IconButton>
      </div>

      {!state.parse.ok ? (
        <p className="mt-1.5 flex gap-1.5 px-1 text-[0.93em] text-compression" role="alert">
          <TriangleAlert size={15} className="mt-[2px] shrink-0" />
          <span>
            Cannot read this at character {(state.parse.pos ?? 0) + 1}: {state.parse.error}.
          </span>
        </p>
      ) : (
        <>
          <div className="mt-1.5 px-1">
            {state.vars.map((v) => (
              <VariableRow key={v.name} state={state} v={v} index={index} />
            ))}
          </div>

          {mine && (
            <div className="enter mt-2 rounded-lg bg-amber-wash p-2.5" role="group" aria-label="Choose what to solve for">
              <p className="mb-2 text-[0.93em]">
                Several dimensions could change to make <span className="math">{mine.name}</span> = {fixed(mine.value)}. Which one should give way?
              </p>
              <div className="flex flex-wrap gap-1.5">
                {mine.options.map((o) => (
                  <button key={o.name} type="button" className="btn btn-amber" data-testid={`solve-for-${o.name}`} onClick={() => actions.solveFor(eq.id, mine.name, mine.value, o.name)}>
                    <span className="math">{o.name}</span>
                    <span className="font-normal opacity-80">{MEASURES[o.measure].name}</span>
                  </button>
                ))}
                <button type="button" className="btn btn-quiet" onClick={() => actions.setUI({ pending: null })}>
                  Cancel
                </button>
              </div>
            </div>
          )}

          {state.check && !state.check.holds && (
            <div className="enter mt-2 rounded-lg bg-amber-wash p-2.5" role="status" data-testid="assumption-callout">
              <p className="mb-2 flex gap-1.5 text-[0.93em]">
                <TriangleAlert size={15} className="mt-[2px] shrink-0 text-amber-ink" />
                <span>{state.check.message}</span>
              </p>
              <button type="button" className="btn btn-amber" data-testid="use-cosines" onClick={() => actions.useLawOfCosines(eq.id)}>
                Switch to the Law of Cosines
              </button>
            </div>
          )}

          <div className="mt-2 space-y-1 px-1 text-[0.93em]">
            {state.units && !state.units.ok && (
              <p className="flex gap-1.5 text-compression" role="alert">
                <TriangleAlert size={15} className="mt-[2px] shrink-0" />
                <span>Units do not match: {state.units.issues?.join("; ")}.</span>
              </p>
            )}
            {state.measured !== undefined && out && (
              <p className="flex gap-1.5 text-amber-ink" role="status" data-answer="">
                <TriangleAlert size={15} className="mt-[2px] shrink-0" />
                <span>
                  The formula gives {fixed(state.rhs)} {out.unit}, but the model measures {fixed(state.measured)} {out.unit}. Check the formula.
                </span>
              </p>
            )}
            {!state.output && state.parse.equation && (!state.check || state.check.holds) && (
              <p className={`flex gap-1.5 ${state.holds ? "text-ink-2" : "text-amber-ink"}`} data-answer="">
                {state.holds ? <Check size={15} className="mt-[2px] shrink-0" /> : <TriangleAlert size={15} className="mt-[2px] shrink-0" />}
                <span>
                  Left side {fixed(state.lhs)}, right side {fixed(state.rhs)}. {state.holds ? "The equation holds." : "The two sides differ."}
                </span>
              </p>
            )}
            <div className="flex items-center justify-between gap-2 text-ink-3">
              <span>
                {state.units?.ok && state.units.rhs && state.units.rhs !== "1" ? `Units check: ${state.units.rhs}. ` : ""}Parsed in {micros < 1000 ? `${Math.max(1, Math.round(micros))} µs` : `${(micros / 1000).toFixed(1)} ms`}
              </span>
              {steps.length > 1 && (
                <button type="button" className="btn btn-quiet !min-h-[1.9em] !px-2" data-testid={`steps-${index}`} onClick={() => setRevealed((n) => (n >= steps.length ? 0 : n + 1))}>
                  {revealed === 0 ? "Show working" : revealed >= steps.length ? "Hide working" : "Next step"}
                </button>
              )}
            </div>
            {revealed > 0 && (
              <ol className="space-y-1 pt-1" aria-live="polite">
                {steps.slice(0, revealed).map((line, i) => (
                  <li key={i} className={`enter math !not-italic rounded-md bg-raised px-2.5 py-1.5 text-ink ${hide && i === steps.length - 1 ? "" : ""}`}>
                    {pretty(line)}
                  </li>
                ))}
              </ol>
            )}
          </div>
        </>
      )}
    </article>
  );
}
