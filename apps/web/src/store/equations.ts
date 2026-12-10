// Live evaluation of an equation against the model, and the plan for
// solving it backward when the user types a new value for one variable.

import type { Core, Metrics, ParseResult, PythagoreanCheck, UnitResult } from "@/wasm/forma";
import { isDrivable, measureDim, measureUnit, measureValue, MEASURES, trianglePoints } from "./measures";
import type { Equation, MeasureId, SolidScene } from "./scene";

export interface VarState {
  name: string;
  value: number;
  measure?: MeasureId;
  /** output: computed by this equation. dimension: a free length on the model. derived: read off the model. const: a typed number. */
  role: "output" | "dimension" | "derived" | "const";
  locked: boolean;
  unit: string;
  angle: boolean;
}

export interface EqState {
  eq: Equation;
  parse: ParseResult;
  vars: VarState[];
  lhs: number;
  rhs: number;
  /** Both sides agree. */
  holds: boolean;
  /** Variable on the left when the equation has the form `X = ...`. */
  output?: string;
  /** The output is bound to the model and the model disagrees: its measured value. */
  measured?: number;
  units: UnitResult | null;
  check: PythagoreanCheck | null;
}

const close = (a: number, b: number) => Math.abs(a - b) <= 1e-6 * (1 + Math.abs(a) + Math.abs(b));

export function evalEquation(core: Core, s: SolidScene, m: Metrics, eq: Equation, t: number): EqState {
  const parse = core.parse(eq.src);
  if (!parse.ok || !parse.vars) {
    return { eq, parse, vars: [], lhs: NaN, rhs: NaN, holds: false, units: null, check: null };
  }
  const output = parse.equation && parse.lhs ? parse.lhs : undefined;
  const values: Record<string, number> = {};
  const vars: VarState[] = parse.vars.map((name) => {
    const measure = eq.bind[name];
    let value: number;
    let role: VarState["role"];
    if (measure) {
      value = measureValue(s, m, measure, t);
      role = isDrivable(s.shape, measure) ? "dimension" : "derived";
    } else {
      value = eq.consts[name] ?? 1;
      role = "const";
    }
    values[name] = value;
    return {
      name,
      value,
      measure,
      role,
      locked: !!(measure && s.locks[measure]),
      unit: measure ? measureUnit(measure, s.unit) : "",
      angle: !!measure && MEASURES[measure].kind === "angle",
    };
  });

  const rhs = core.evaluate(eq.src, values, 0);
  let lhs = parse.equation ? core.evaluate(eq.src, values, 1) : rhs;
  let measured: number | undefined;
  if (output) {
    const v = vars.find((x) => x.name === output)!;
    // The left variable shows what the formula gives, not what was stored.
    if (v.measure && !isDrivable(s.shape, v.measure)) {
      if (Number.isFinite(v.value) && !close(v.value, rhs)) measured = v.value;
      v.role = "output";
      v.value = rhs;
      lhs = rhs;
    } else if (!v.measure) {
      v.role = "output";
      v.value = rhs;
      lhs = rhs;
    }
  }

  const dims: Record<string, [number, number, number] | null> = {};
  for (const v of vars) dims[v.name] = v.measure ? measureDim(v.measure) : null;
  const units = core.checkUnits(eq.src, dims, s.unit);

  let check: PythagoreanCheck | null = null;
  const tri = trianglePoints(s.shape);
  if (eq.theorem === "pythagorean" && tri) check = core.pythagorean(tri, 0);

  return { eq, parse, vars, lhs, rhs, holds: Number.isFinite(lhs) && Number.isFinite(rhs) && close(lhs, rhs), output, measured, units, check };
}

export type InversePlan =
  | { kind: "direct"; measure: MeasureId }
  | { kind: "const" }
  | { kind: "solve"; target: string; measure: MeasureId }
  | { kind: "choose"; options: { name: string; measure: MeasureId }[] }
  | { kind: "blocked"; reason: string };

/** What should happen when the user types a new value for `name`? */
export function planInverse(state: EqState, name: string): InversePlan {
  const v = state.vars.find((x) => x.name === name);
  if (!v) return { kind: "blocked", reason: "That variable is not in the equation." };
  if (v.role === "dimension" && v.measure) {
    return v.locked ? { kind: "blocked", reason: `${name} is locked. Unlock it to change it.` } : { kind: "direct", measure: v.measure };
  }
  if (v.role === "const") return { kind: "const" };
  const free = state.vars.filter((x) => x.name !== name && x.role === "dimension" && !x.locked && x.measure);
  if (free.length === 1) return { kind: "solve", target: free[0].name, measure: free[0].measure! };
  if (free.length > 1) return { kind: "choose", options: free.map((x) => ({ name: x.name, measure: x.measure! })) };
  const anyDim = state.vars.some((x) => x.name !== name && x.role === "dimension");
  return {
    kind: "blocked",
    reason: anyDim
      ? "Every dimension in this equation is locked. Unlock one so it can change."
      : "Nothing in this equation is a free dimension. Bind a variable to an edge of the model first.",
  };
}

/** Solve `eq` for `target` after `name` is given `value`. Returns the new target value. */
export function solveInverse(core: Core, state: EqState, name: string, value: number, target: string): { ok: true; value: number } | { ok: false; error: string } {
  const vals: Record<string, number> = {};
  for (const v of state.vars) vals[v.name] = v.name === name ? value : v.value;
  const tv = state.vars.find((x) => x.name === target);
  const angle = !!tv?.angle;
  const r = core.solve(state.eq.src, target, vals, angle ? 1e-4 : 1e-6, angle ? Math.PI - 1e-4 : 1e6);
  if (!r.ok || r.value === undefined) return { ok: false, error: r.error ?? "No solution." };
  return { ok: true, value: r.value };
}

const squash = (s: string) => s.replace(/\s+/g, "");

/** Recognise a typed Pythagorean relation so its right-angle assumption gets checked. */
export function detectTheorem(src: string, bind: Record<string, MeasureId>): Equation["theorem"] {
  const sides = new Set(Object.values(bind));
  if (!(sides.has("sideA") && sides.has("sideB") && sides.has("sideC")) || sides.has("angleC")) return undefined;
  const q = squash(src).replace(/²/g, "^2");
  return /\^2[+]\w+\^2=\w+\^2$|^\w+\^2=\w+\^2[+]\w+\^2$|=sqrt\(\w+\^2[+]\w+\^2\)$/.test(q) ? "pythagorean" : undefined;
}

/** Substitution steps for a worked reveal: formula, numbers in, result. */
export function workedSteps(state: EqState, fmt: (v: VarState) => string): string[] {
  if (!state.parse.ok) return [];
  const steps = [state.eq.src];
  let sub = state.eq.src;
  for (const v of [...state.vars].sort((a, b) => b.name.length - a.name.length)) {
    if (v.name === state.output) continue;
    sub = sub.replace(new RegExp(`(?<![A-Za-z_0-9])${v.name}(?![A-Za-z_0-9(])`, "g"), fmt(v));
  }
  if (sub !== state.eq.src) steps.push(sub);
  if (state.output) {
    const out = state.vars.find((v) => v.name === state.output)!;
    steps.push(`${state.output} = ${fmt(out)}${out.unit ? " " + out.unit : ""}`);
  }
  return steps;
}
