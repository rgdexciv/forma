// Typed wrapper around the Rust core. Geometry never crosses the boundary by
// copy: `f32` and `u32` return typed-array views straight onto WebAssembly
// linear memory. A view is valid until the engine reallocates that buffer or
// the memory grows, so take a fresh one after every engine call that writes.

import type { CutProps, MassProps } from "@/lib/mass";
import init, { Chan, Engine, Group } from "./pkg/forma_core.js";

export { Chan, Group };

export type ShapeJson =
  | { kind: "rectangle"; cx: number; cy: number; w: number; d: number; angle: number }
  | { kind: "circle"; cx: number; cy: number; r: number }
  | { kind: "triangle"; points: [number, number][]; right_at?: number | null }
  | { kind: "regular"; cx: number; cy: number; r: number; sides: number; rotation: number }
  | { kind: "polygon"; points: [number, number][] }
  | { kind: "spline"; points: [number, number][]; closed: boolean }
  | { kind: "line"; a: [number, number]; b: [number, number] };

export interface Rationalized {
  shape: ShapeJson;
  profile: [number, number][];
  closed: boolean;
}

export interface Metrics {
  solid: boolean;
  volume: number;
  surface_area: number;
  base_area: number;
  base_perimeter: number;
  lateral_area: number;
  height: number;
  vertices: number;
  edges: number;
  faces: number;
  euler: number;
}

export interface ParseResult {
  ok: boolean;
  vars?: string[];
  equation?: boolean;
  lhs?: string | null;
  pos?: number;
  error?: string;
}

export interface SolveResult {
  ok: boolean;
  value?: number;
  iterations?: number;
  residual?: number;
  error?: string;
}

export interface UnitResult {
  ok: boolean;
  lhs?: string | null;
  rhs?: string | null;
  issues?: string[];
  error?: string;
}

export interface FaceInfo {
  face: number;
  kind: "bottom" | "top" | "side" | "other";
  index: number;
  area: number;
  centroid: [number, number, number];
  normal: [number, number, number];
}

export interface SectionInfo {
  area: number;
  perimeter: number;
  loops: number;
  sides?: number;
  centroid: [number, number, number];
}

export interface PythagoreanCheck {
  theorem: string;
  holds: boolean;
  vertex: number;
  angle_deg: number;
  a: number;
  b: number;
  c: number;
  lhs: number;
  rhs: number;
  message: string;
  alternative: string | null;
}

export interface EigenResult {
  values: { re: number; im: number }[];
  real: { value: number; multiplicity: number; vectors: [number, number, number][] }[];
  det: number;
  trace: number;
  singular: [number, number, number];
}

export interface TrussResult {
  ok: boolean;
  error?: string;
  forces?: number[];
  utilization?: number[];
  displacements?: [number, number, number][];
  reactions?: { node: number; force: [number, number, number] }[];
  max_tension?: number;
  max_compression?: number;
}

export interface AtlasEntry {
  id: string;
  title: string;
  level: "school" | "college" | "pro";
  subject: string;
  formula: string;
  summary: string;
  variables: { symbol: string; name: string; unit: string }[];
  assumptions: string[];
  steps: string[];
  keywords: string[];
  model: { mode: "solid" | "surface" | "field" | "matrix" | "truss"; params: Record<string, unknown> };
}

export interface ShapeParam {
  key: string;
  name: string;
  min: number;
  max: number;
  step: number;
  value: number;
  /** Not empty: a choice, and the value is an index. */
  options: string[];
  log: boolean;
}

export type ShapeKind = "flat" | "space" | "hyper";

export interface ShapeSpec {
  id: string;
  name: string;
  family: string;
  also: string[];
  aka: string[];
  about: string;
  kind: ShapeKind;
  tier: "Basic" | "Intermediate" | "Advanced";
  params: ShapeParam[];
}

export interface ShapeCatalog {
  families: { name: string; tier: string }[];
  shapes: ShapeSpec[];
}

export interface ShapeFact {
  label: string;
  value?: number;
  text?: string;
  exact?: string;
  unit: "" | "len" | "area" | "vol" | "deg" | "count";
}

export interface ShapeInfo {
  ok: boolean;
  error?: string;
  kind: ShapeKind;
  solid: boolean;
  facts: ShapeFact[];
  notes: string[];
  shader: { kind: "mandelbrot" | "julia" | "mandelbulb"; params: number[] } | null;
  /** Position xyz then rotation quaternion xyzw, per frame. */
  frames: number[][];
  frames_mode: "" | "body" | "marker";
  hyper: { dim: number; verts: number; edges: number; tris: number } | null;
  bounds: [number, number, number, number, number, number] | null;
  counts: { triangles: number; segments: number; points: number };
  /** Every face flat: a polyhedron or a prism, whose measures are exact. */
  faceted?: boolean;
  /** Corners in the ShapeCorners buffer. */
  corners?: number;
}

export class Core {
  readonly engine: Engine;
  private memory: WebAssembly.Memory;
  private parseCache = new Map<string, ParseResult>();
  private catalog: AtlasEntry[] | null = null;
  private shapeCatalog: ShapeCatalog | null = null;
  private shapeIndex: Map<string, ShapeSpec> | null = null;

  constructor(engine: Engine, memory: WebAssembly.Memory) {
    this.engine = engine;
    this.memory = memory;
  }

  /** The ArrayBuffer behind WebAssembly memory. Its identity changes when memory grows. */
  get buffer(): ArrayBuffer {
    return this.memory.buffer as ArrayBuffer;
  }

  /** Zero-copy view of an f32 buffer owned by the engine. */
  f32(group: Group, chan: Chan): Float32Array {
    return new Float32Array(this.buffer, this.engine.ptr(group, chan), this.engine.len(group, chan));
  }

  /** Zero-copy view of a u32 buffer owned by the engine. */
  u32(group: Group, chan: Chan): Uint32Array {
    return new Uint32Array(this.buffer, this.engine.ptr(group, chan), this.engine.len(group, chan));
  }

  rationalize(points: Float32Array, grid: number): Rationalized | null {
    return JSON.parse(this.engine.rationalize(points, grid));
  }

  setShape(shape: ShapeJson): boolean {
    return this.engine.set_shape(JSON.stringify(shape));
  }

  metrics(): Metrics {
    return JSON.parse(this.engine.metrics());
  }

  faceInfo(triangle: number): FaceInfo | null {
    return JSON.parse(this.engine.face_info(triangle));
  }

  slice(p: [number, number, number], n: [number, number, number]): SectionInfo {
    return JSON.parse(this.engine.slice(p[0], p[1], p[2], n[0], n[1], n[2]));
  }

  fillCubes(unit: number): { count: number; per_layer: number; layers: number } {
    return JSON.parse(this.engine.fill_cubes(unit));
  }

  /** Parse, memoised on the source text. The Rust side also caches the tree. */
  parse(src: string): ParseResult {
    let hit = this.parseCache.get(src);
    if (!hit) {
      hit = JSON.parse(this.engine.parse(src)) as ParseResult;
      if (this.parseCache.size > 500) this.parseCache.clear();
      this.parseCache.set(src, hit);
    }
    return hit;
  }

  evaluate(src: string, vars: Record<string, number>, side: 0 | 1 = 0): number {
    const names = Object.keys(vars);
    return this.engine.evaluate(src, names.join(","), Float64Array.from(names.map((n) => vars[n])), side);
  }

  solve(src: string, target: string, vars: Record<string, number>, lo = 1e-6, hi = 1e6): SolveResult {
    const names = Object.keys(vars);
    return JSON.parse(this.engine.solve(src, target, names.join(","), Float64Array.from(names.map((n) => vars[n])), lo, hi));
  }

  checkUnits(src: string, dims: Record<string, [number, number, number] | null>, lengthUnit: string, forceUnit = "kN"): UnitResult {
    const names = Object.keys(dims);
    const flat = new Float32Array(names.length * 3);
    names.forEach((n, i) => {
      const d = dims[n];
      flat.set(d ?? [NaN, 0, 0], i * 3);
    });
    return JSON.parse(this.engine.check_units(src, names.join(","), flat, lengthUnit, forceUnit));
  }

  differentiate(src: string, variable: string): string | null {
    const r = JSON.parse(this.engine.differentiate(src, variable));
    return r.ok ? r.text : null;
  }

  /** Sample `src` over `variable`; returns a copy of the xy pairs. */
  sample(src: string, variable: string, vars: Record<string, number>, a: number, b: number, n: number): Float32Array {
    const names = Object.keys(vars);
    this.engine.sample(src, variable, names.join(","), Float64Array.from(names.map((k) => vars[k])), a, b, n);
    return this.f32(Group.Samples, Chan.Positions).slice();
  }

  minimize(src: string, variable: string, vars: Record<string, number>, a: number, b: number): { ok: boolean; x: number; y: number } {
    const names = Object.keys(vars);
    return JSON.parse(this.engine.minimize(src, variable, names.join(","), Float64Array.from(names.map((k) => vars[k])), a, b));
  }

  pythagorean(points: [number, number][], vertex = -1): PythagoreanCheck | null {
    return JSON.parse(this.engine.pythagorean(Float64Array.from(points.flat()), vertex));
  }

  eigen(m: number[]): EigenResult | null {
    return JSON.parse(this.engine.eigen(Float64Array.from(m)));
  }

  trussSolve(model: unknown): TrussResult {
    return JSON.parse(this.engine.truss_solve(JSON.stringify(model)));
  }

  atlas(): AtlasEntry[] {
    if (!this.catalog) this.catalog = JSON.parse(Engine.atlas_catalog()) as AtlasEntry[];
    return this.catalog;
  }

  atlasSearch(query: string, level: string, subject: string): string[] {
    return JSON.parse(Engine.atlas_search(query, level, subject));
  }

  /** The shape library, parsed once. */
  shapes(): ShapeCatalog {
    if (!this.shapeCatalog) this.shapeCatalog = JSON.parse(Engine.shapes_catalog()) as ShapeCatalog;
    return this.shapeCatalog;
  }

  shape(id: string): ShapeSpec | undefined {
    if (!this.shapeIndex) this.shapeIndex = new Map(this.shapes().shapes.map((s) => [s.id, s]));
    return this.shapeIndex.get(id);
  }

  shapeSearch(query: string, family = ""): string[] {
    return JSON.parse(Engine.shapes_search(query, family));
  }

  /** Build a shape into the engine's Shape and Hyper buffers. */
  shapeBuild(id: string, params: Record<string, number>): ShapeInfo {
    return JSON.parse(this.engine.shape_build(id, JSON.stringify(params)));
  }

  /** Volume, centroid and inertia per unit density, of the drawn solid or the closed library shape. */
  massProperties(group: Group): MassProps {
    return JSON.parse(this.engine.mass_properties(group));
  }

  /** Cut the closed library shape; fills the ShapeCut buffers. */
  shapeSection(p: [number, number, number], n: [number, number, number]): CutProps {
    return JSON.parse(this.engine.shape_section(p[0], p[1], p[2], n[0], n[1], n[2]));
  }

  historyStatus(): { can_undo: boolean; can_redo: boolean; undo_label: string | null; redo_label: string | null } {
    return JSON.parse(this.engine.history_status());
  }
}

let pending: Promise<Core> | null = null;

/** A shape's name as a heading: the library keeps names as they are written in a sentence. */
export const shapeTitle = (name: string) => name.charAt(0).toUpperCase() + name.slice(1);

/** Load and instantiate the WebAssembly core once. */
export function loadCore(): Promise<Core> {
  if (!pending) {
    pending = init({ module_or_path: "/wasm/forma_core_bg.wasm" }).then((wasm) => new Core(new Engine(), wasm.memory));
  }
  return pending;
}
