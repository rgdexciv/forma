// The scene graph: everything needed to rebuild a workspace. It is plain
// JSON, so the same object is what undo snapshots, IndexedDB stores and share
// links carry.

import type { ShapeJson } from "@/wasm/forma";

export type Mode = "solid" | "surface" | "field" | "matrix" | "truss" | "shapes";

export type MeasureId =
  | "width"
  | "depth"
  | "height"
  | "radius"
  | "sides"
  | "sideA"
  | "sideB"
  | "sideC"
  | "angleA"
  | "angleB"
  | "angleC"
  | "baseArea"
  | "basePerimeter"
  | "volume"
  | "surfaceArea"
  | "lateralArea"
  | "vertices"
  | "edges"
  | "faces"
  | "time";

export interface Equation {
  id: string;
  src: string;
  /** Variable name to the part of the model it measures. */
  bind: Record<string, MeasureId>;
  /** Values of variables that are not bound to the model. */
  consts: Record<string, number>;
  /** Formula whose preconditions are checked against the model. */
  theorem?: "pythagorean";
}

export type SolidTool = "none" | "slice" | "unfold" | "cubes" | "optimize";

export interface SolidScene {
  shape: ShapeJson | null;
  height: number;
  unit: string;
  equations: Equation[];
  locks: Partial<Record<MeasureId, boolean>>;
  /** Dimensions driven by an expression of global time `t`. */
  drivers: Partial<Record<MeasureId, string>>;
  view: SolidTool;
  /** Cutting plane: height as a fraction of the solid, tilt and turn in degrees. */
  slice: { z: number; tilt: number; yaw: number };
  unfold: number;
  star: boolean;
  peel: number;
  cubeUnit: number;
}

export interface SurfaceScene {
  expr: string;
  half: number;
  zscale: number;
  rate: number;
  point: [number, number] | null;
}

export interface FieldScene {
  fx: string;
  fy: string;
  fz: string;
  half: number;
  speed: number;
  flux: { kind: "none" | "sphere" | "square"; size: number; center: [number, number, number] };
}

export interface MatrixScene {
  m: number[];
  eigen: boolean;
}

export interface TrussScene {
  /** False: a plane truss standing in XZ. True: a space truss. */
  space: boolean;
  nodes: [number, number, number][];
  members: [number, number][];
  supports: { node: number; kind: "pin" | "roller" }[];
  /** Force in kN. `driver` is an optional expression of `t` that scales it. */
  loads: { node: number; force: [number, number, number]; driver?: string }[];
}

export interface ShapesScene {
  /** A shape in the library. */
  id: string;
  /** Values of its parameters that differ from the defaults. */
  params: Record<string, number>;
}

/** What a lesson step sets: the bench and everything on it, but not the workspace's identity. */
export type StepScene = Pick<Scene, "mode" | "solid" | "surface" | "field" | "matrix" | "truss" | "shapes">;

/** One step of a lesson: the question for the class, then the scene that answers it. */
export interface LessonStep {
  prompt: string;
  /** Values stay hidden when the step opens, so the class predicts before it sees. */
  hide: boolean;
  scene: StepScene;
}

export interface Lesson {
  steps: LessonStep[];
  /** The step on show, or -1 before the first. */
  at: number;
}

export interface Scene {
  v: 1;
  id: string;
  title: string;
  mode: Mode;
  t: number;
  solid: SolidScene;
  surface: SurfaceScene;
  field: FieldScene;
  matrix: MatrixScene;
  truss: TrussScene;
  shapes: ShapesScene;
  lesson: Lesson;
}

export const DEFAULT_SHAPE = "truncated-icosahedron";

export const uid = () => Math.random().toString(36).slice(2, 10);

export function emptySolid(): SolidScene {
  return {
    shape: null,
    height: 0,
    unit: "cm",
    equations: [],
    locks: {},
    drivers: {},
    view: "none",
    slice: { z: 0.5, tilt: 0, yaw: 0 },
    unfold: 0,
    star: false,
    peel: 99,
    cubeUnit: 1,
  };
}

export const TRUSS_PRESETS: Record<string, TrussScene> = {
  triangle: {
    space: false,
    nodes: [
      [-4, 0, 0],
      [4, 0, 0],
      [0, 0, 5],
    ],
    members: [
      [0, 1],
      [0, 2],
      [1, 2],
    ],
    supports: [
      { node: 0, kind: "pin" },
      { node: 1, kind: "roller" },
    ],
    loads: [{ node: 2, force: [0, 0, -300] }],
  },
  warren: (() => {
    const panels = 4;
    const nodes: [number, number, number][] = [];
    for (let i = 0; i <= panels; i++) nodes.push([i * 4 - 8, 0, 0]);
    for (let i = 0; i < panels; i++) nodes.push([i * 4 - 6, 0, 3.5]);
    const top = panels + 1;
    const members: [number, number][] = [];
    for (let i = 0; i < panels; i++) {
      members.push([i, i + 1], [i, top + i], [top + i, i + 1]);
      if (i + 1 < panels) members.push([top + i, top + i + 1]);
    }
    return {
      space: false,
      nodes,
      members,
      supports: [
        { node: 0, kind: "pin" as const },
        { node: panels, kind: "roller" as const },
      ],
      loads: [
        { node: 1, force: [0, 0, -120] as [number, number, number] },
        { node: 2, force: [0, 0, -120] as [number, number, number] },
        { node: 3, force: [0, 0, -120] as [number, number, number] },
      ],
    };
  })(),
  tripod: {
    space: true,
    nodes: [
      [4, 0, 0],
      [-2, 3.464, 0],
      [-2, -3.464, 0],
      [0, 0, 6],
    ],
    members: [
      [0, 3],
      [1, 3],
      [2, 3],
    ],
    supports: [
      { node: 0, kind: "pin" },
      { node: 1, kind: "pin" },
      { node: 2, kind: "pin" },
    ],
    loads: [{ node: 3, force: [0, 0, -450] }],
  },
  hanger: {
    space: false,
    nodes: [
      [0, 0, 6],
      [0, 0, 1],
    ],
    members: [[0, 1]],
    supports: [{ node: 0, kind: "pin" }],
    loads: [{ node: 1, force: [0, 0, -200] }],
  },
};

export function newScene(): Scene {
  return {
    v: 1,
    id: uid(),
    title: "Untitled sketch",
    mode: "solid",
    t: 0,
    solid: emptySolid(),
    surface: { expr: "0.3 * (x^2 + 2 * y^2)", half: 4, zscale: 1, rate: 0.15, point: [-3, 2.5] },
    field: { fx: "-y", fy: "x", fz: "0", half: 3, speed: 1, flux: { kind: "sphere", size: 1.5, center: [0, 0, 0] } },
    matrix: { m: [2, 1, 0, 1, 2, 0, 0, 0, 1], eigen: true },
    truss: structuredClone(TRUSS_PRESETS.triangle),
    shapes: { id: DEFAULT_SHAPE, params: {} },
    lesson: { steps: [], at: -1 },
  };
}

// ---------------------------------------------------------- validation --
// Scenes arrive from links and from storage. Nothing in them is trusted: every field is checked for type and
// range and rebuilt, and anything that fails falls back to a safe default.

const MEASURE_IDS = new Set<string>([
  "width", "depth", "height", "radius", "sides", "sideA", "sideB", "sideC", "angleA", "angleB", "angleC",
  "baseArea", "basePerimeter", "volume", "surfaceArea", "lateralArea", "vertices", "edges", "faces", "time",
]);
const MODES: Mode[] = ["solid", "surface", "field", "matrix", "truss", "shapes"];
const VIEWS: SolidTool[] = ["none", "slice", "unfold", "cubes", "optimize"];
const UNITS = ["mm", "cm", "m", "in"];
const NAME = /^[\p{L}_][\p{L}\p{N}_]{0,31}$/u;
const UNSAFE_KEYS = new Set(["__proto__", "constructor", "prototype"]);
const SPAN = 1e4;
const MAX_POINTS = 400;
const MAX_EQUATIONS = 24;
const MAX_EXPR = 300;
const MAX_NODES = 200;
const MAX_MEMBERS = 800;

type Rec = Record<string, unknown>;
const rec = (v: unknown): Rec => (v && typeof v === "object" && !Array.isArray(v) ? (v as Rec) : {});
const finite = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);
const num = (v: unknown, lo: number, hi: number, fallback: number) => (finite(v) ? Math.min(hi, Math.max(lo, v)) : fallback);
const text = (v: unknown, max: number, fallback: string) => (typeof v === "string" && v.length <= max ? v : fallback);
const expr = (v: unknown, fallback: string) => (typeof v === "string" && v.trim() !== "" && v.length <= MAX_EXPR ? v : fallback);
const pt2 = (v: unknown): [number, number] | null => (Array.isArray(v) && finite(v[0]) && finite(v[1]) && Math.abs(v[0]) <= SPAN && Math.abs(v[1]) <= SPAN ? [v[0], v[1]] : null);
const pt3 = (v: unknown, span = SPAN): [number, number, number] | null =>
  Array.isArray(v) && finite(v[0]) && finite(v[1]) && finite(v[2]) && Math.max(Math.abs(v[0]), Math.abs(v[1]), Math.abs(v[2])) <= span ? [v[0], v[1], v[2]] : null;

function cleanShape(raw: unknown): ShapeJson | null {
  const r = rec(raw);
  const points = (min: number): [number, number][] | null => {
    if (!Array.isArray(r.points) || r.points.length < min || r.points.length > MAX_POINTS) return null;
    const out = r.points.map(pt2);
    return out.every((p) => p !== null) ? (out as [number, number][]) : null;
  };
  const cx = num(r.cx, -SPAN, SPAN, 0);
  const cy = num(r.cy, -SPAN, SPAN, 0);
  switch (r.kind) {
    case "rectangle": {
      if (!finite(r.w) || !finite(r.d) || r.w <= 0 || r.d <= 0) return null;
      return { kind: "rectangle", cx, cy, w: Math.min(r.w, SPAN), d: Math.min(r.d, SPAN), angle: num(r.angle, -7, 7, 0) };
    }
    case "circle":
      return finite(r.r) && r.r > 0 ? { kind: "circle", cx, cy, r: Math.min(r.r, SPAN) } : null;
    case "regular":
      return finite(r.r) && r.r > 0 && finite(r.sides)
        ? { kind: "regular", cx, cy, r: Math.min(r.r, SPAN), sides: Math.round(num(r.sides, 3, 24, 6)), rotation: num(r.rotation, -7, 7, 0) }
        : null;
    case "triangle": {
      const p = points(3);
      return p && p.length === 3 ? { kind: "triangle", points: p, right_at: r.right_at === 0 || r.right_at === 1 || r.right_at === 2 ? r.right_at : null } : null;
    }
    case "polygon": {
      const p = points(3);
      return p ? { kind: "polygon", points: p } : null;
    }
    case "spline": {
      const p = points(2);
      return p ? { kind: "spline", points: p, closed: r.closed === true } : null;
    }
    case "line": {
      const a = pt2(r.a);
      const b = pt2(r.b);
      return a && b ? { kind: "line", a, b } : null;
    }
    default:
      return null;
  }
}

function cleanEquations(raw: unknown): Equation[] {
  if (!Array.isArray(raw)) return [];
  const out: Equation[] = [];
  for (const item of raw.slice(0, MAX_EQUATIONS)) {
    const r = rec(item);
    const src = expr(r.src, "");
    if (!src) continue;
    const bind: Record<string, MeasureId> = {};
    const consts: Record<string, number> = {};
    for (const [k, v] of Object.entries(rec(r.bind)).slice(0, 32)) {
      if (NAME.test(k) && !UNSAFE_KEYS.has(k) && typeof v === "string" && MEASURE_IDS.has(v)) bind[k] = v as MeasureId;
    }
    for (const [k, v] of Object.entries(rec(r.consts)).slice(0, 32)) {
      if (NAME.test(k) && !UNSAFE_KEYS.has(k) && finite(v)) consts[k] = v;
    }
    const id = typeof r.id === "string" && /^[A-Za-z0-9_-]{1,24}$/.test(r.id) ? r.id : uid();
    out.push({ id, src, bind, consts, theorem: r.theorem === "pythagorean" ? "pythagorean" : undefined });
  }
  return out;
}

function cleanSolid(raw: unknown): SolidScene {
  const r = rec(raw);
  const base = emptySolid();
  const locks: SolidScene["locks"] = {};
  for (const [k, v] of Object.entries(rec(r.locks))) if (MEASURE_IDS.has(k) && v === true) locks[k as MeasureId] = true;
  const drivers: SolidScene["drivers"] = {};
  for (const [k, v] of Object.entries(rec(r.drivers))) {
    const e = expr(v, "");
    if (MEASURE_IDS.has(k) && e) drivers[k as MeasureId] = e;
  }
  const slice = rec(r.slice);
  return {
    shape: cleanShape(r.shape),
    height: num(r.height, 0, SPAN, 0),
    unit: UNITS.includes(r.unit as string) ? (r.unit as string) : base.unit,
    equations: cleanEquations(r.equations),
    locks,
    drivers,
    view: VIEWS.includes(r.view as SolidTool) ? (r.view as SolidTool) : "none",
    slice: { z: num(slice.z, 0, 1, 0.5), tilt: num(slice.tilt, 0, 85, 0), yaw: num(slice.yaw, 0, 360, 0) },
    unfold: num(r.unfold, 0, 1, 0),
    star: r.star === true,
    peel: num(r.peel, 0, 1e6, 99),
    // Smaller cubes mean more of them: keep the count sane.
    cubeUnit: num(r.cubeUnit, 0.25, 100, 1),
  };
}

function cleanTruss(raw: unknown, fallback: TrussScene): TrussScene {
  const r = rec(raw);
  if (!Array.isArray(r.nodes) || r.nodes.length > MAX_NODES) return fallback;
  const nodes = r.nodes.map((n) => pt3(n));
  if (!nodes.every((n) => n !== null)) return fallback;
  const count = nodes.length;
  const index = (v: unknown): v is number => Number.isInteger(v) && (v as number) >= 0 && (v as number) < count;
  const members: [number, number][] = [];
  for (const m of Array.isArray(r.members) ? r.members.slice(0, MAX_MEMBERS) : []) {
    if (Array.isArray(m) && index(m[0]) && index(m[1]) && m[0] !== m[1]) members.push([m[0], m[1]]);
  }
  const supports: TrussScene["supports"] = [];
  for (const s of Array.isArray(r.supports) ? r.supports.slice(0, MAX_NODES) : []) {
    const o = rec(s);
    if (index(o.node) && (o.kind === "pin" || o.kind === "roller") && !supports.some((x) => x.node === o.node)) supports.push({ node: o.node, kind: o.kind });
  }
  const loads: TrussScene["loads"] = [];
  for (const l of Array.isArray(r.loads) ? r.loads.slice(0, MAX_NODES) : []) {
    const o = rec(l);
    const force = pt3(o.force, 1e9);
    if (index(o.node) && force && !loads.some((x) => x.node === o.node)) loads.push({ node: o.node, force, driver: expr(o.driver, "") || undefined });
  }
  return { space: r.space === true, nodes: nodes as [number, number, number][], members, supports, loads };
}

/** The id is checked here for form only; the engine refuses ids it does not know and clamps every value to its range. */
function cleanShapes(raw: unknown): ShapesScene {
  const r = rec(raw);
  const id = typeof r.id === "string" && /^[a-z0-9-]{1,64}$/.test(r.id) ? r.id : DEFAULT_SHAPE;
  const params: Record<string, number> = {};
  for (const [k, v] of Object.entries(rec(r.params)).slice(0, 32)) {
    if (/^[a-z][a-z0-9_]{0,23}$/.test(k) && !UNSAFE_KEYS.has(k) && finite(v) && Math.abs(v) <= 1e9) params[k] = v;
  }
  return { id, params };
}

const MAX_STEPS = 40;

/** The bench and its contents, rebuilt from checked values. */
function cleanContent(r: Rec, base: Scene): StepScene {
  const surface = rec(r.surface);
  const field = rec(r.field);
  const flux = rec(field.flux);
  const matrix = rec(r.matrix);
  const m = Array.isArray(matrix.m) && matrix.m.length === 9 && matrix.m.every((v) => finite(v) && Math.abs(v) <= 1e6) ? (matrix.m as number[]) : base.matrix.m;
  const point = pt2(surface.point);
  const kind = flux.kind === "none" || flux.kind === "sphere" || flux.kind === "square" ? flux.kind : base.field.flux.kind;
  return {
    mode: MODES.includes(r.mode as Mode) ? (r.mode as Mode) : "solid",
    solid: cleanSolid(r.solid),
    surface: {
      expr: expr(surface.expr, base.surface.expr),
      half: num(surface.half, 0.5, 50, base.surface.half),
      zscale: num(surface.zscale, 1e-3, 1e3, 1),
      rate: num(surface.rate, 1e-4, 10, base.surface.rate),
      point,
    },
    field: {
      fx: expr(field.fx, base.field.fx),
      fy: expr(field.fy, base.field.fy),
      fz: expr(field.fz, base.field.fz),
      half: num(field.half, 0.5, 100, base.field.half),
      speed: num(field.speed, 1e-3, 100, 1),
      flux: { kind, size: num(flux.size, 0.05, 100, base.field.flux.size), center: pt3(flux.center, 1e3) ?? [0, 0, 0] },
    },
    matrix: { m, eigen: matrix.eigen === true },
    truss: cleanTruss(r.truss, base.truss),
    shapes: cleanShapes(r.shapes),
  };
}

function cleanLesson(raw: unknown, base: Scene): Lesson {
  const r = rec(raw);
  const steps: LessonStep[] = (Array.isArray(r.steps) ? r.steps.slice(0, MAX_STEPS) : []).map((item) => {
    const st = rec(item);
    return { prompt: text(st.prompt, 300, "").trim(), hide: st.hide === true, scene: cleanContent(rec(st.scene), base) };
  });
  const at = Number.isInteger(r.at) ? Math.max(-1, Math.min(steps.length - 1, r.at as number)) : -1;
  return { steps, at };
}

/** A copy of the scene's contents, for a lesson step. */
export function stepOf(scene: Scene): StepScene {
  const { mode, solid, surface, field, matrix, truss, shapes } = structuredClone(scene);
  return { mode, solid, surface, field, matrix, truss, shapes };
}

/**
 * Accept a scene from storage or a link. Returns a scene rebuilt from checked
 * values, or null when the input is not a scene at all.
 */
export function normalizeScene(raw: unknown): Scene | null {
  const r = rec(raw);
  if (r.v !== 1) return null;
  const base = newScene();
  return {
    v: 1,
    id: typeof r.id === "string" && /^[A-Za-z0-9_-]{1,40}$/.test(r.id) ? r.id : base.id,
    title: text(r.title, 120, base.title).trim() || base.title,
    t: num(r.t, 0, 1e6, 0),
    ...cleanContent(r, base),
    lesson: cleanLesson(r.lesson, base),
  };
}
