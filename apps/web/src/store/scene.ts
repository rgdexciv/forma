// The scene graph: everything needed to rebuild a workspace. It is plain
// JSON, so the same object is what undo snapshots, IndexedDB stores, share
// links carry and classroom rooms broadcast.

import type { ShapeJson } from "@/wasm/forma";

export type Mode = "solid" | "surface" | "field" | "matrix" | "truss";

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
}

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
  };
}

/** Accept a scene from storage or a link, filling anything missing. */
export function normalizeScene(raw: unknown): Scene | null {
  if (!raw || typeof raw !== "object") return null;
  const r = raw as Partial<Scene>;
  if (r.v !== 1) return null;
  const base = newScene();
  const modes: Mode[] = ["solid", "surface", "field", "matrix", "truss"];
  return {
    ...base,
    ...r,
    mode: modes.includes(r.mode as Mode) ? (r.mode as Mode) : "solid",
    t: Number.isFinite(r.t) ? (r.t as number) : 0,
    solid: { ...base.solid, ...(r.solid ?? {}) },
    surface: { ...base.surface, ...(r.surface ?? {}) },
    field: { ...base.field, ...(r.field ?? {}), flux: { ...base.field.flux, ...(r.field?.flux ?? {}) } },
    matrix: { ...base.matrix, ...(r.matrix ?? {}) },
    truss: { ...base.truss, ...(r.truss ?? {}) },
  } as Scene;
}
