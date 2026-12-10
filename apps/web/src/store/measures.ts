// Measures: the quantities a variable can be bound to. Some are free
// dimensions the user (or the inverse solver) can set; the rest follow from
// the geometry.

import type { Metrics, ShapeJson } from "@/wasm/forma";
import type { MeasureId, SolidScene } from "./scene";

export interface MeasureDef {
  name: string;
  /** Power of the length unit: 1 for cm, 2 for cm², 3 for cm³. */
  pow: 0 | 1 | 2 | 3;
  kind: "length" | "area" | "volume" | "angle" | "count" | "time";
}

export const MEASURES: Record<MeasureId, MeasureDef> = {
  width: { name: "width", pow: 1, kind: "length" },
  depth: { name: "depth", pow: 1, kind: "length" },
  height: { name: "height", pow: 1, kind: "length" },
  radius: { name: "radius", pow: 1, kind: "length" },
  sides: { name: "number of sides", pow: 0, kind: "count" },
  sideA: { name: "side a", pow: 1, kind: "length" },
  sideB: { name: "side b", pow: 1, kind: "length" },
  sideC: { name: "side c", pow: 1, kind: "length" },
  angleA: { name: "angle A", pow: 0, kind: "angle" },
  angleB: { name: "angle B", pow: 0, kind: "angle" },
  angleC: { name: "angle C", pow: 0, kind: "angle" },
  baseArea: { name: "base area", pow: 2, kind: "area" },
  basePerimeter: { name: "base perimeter", pow: 1, kind: "length" },
  volume: { name: "volume", pow: 3, kind: "volume" },
  surfaceArea: { name: "surface area", pow: 2, kind: "area" },
  lateralArea: { name: "wall area", pow: 2, kind: "area" },
  vertices: { name: "corners", pow: 0, kind: "count" },
  edges: { name: "edges", pow: 0, kind: "count" },
  faces: { name: "faces", pow: 0, kind: "count" },
  time: { name: "time", pow: 0, kind: "time" },
};

const SUP = ["", "", "²", "³"];

export function measureUnit(id: MeasureId, unit: string): string {
  const def = MEASURES[id];
  if (def.kind === "angle") return "°";
  if (def.kind === "time") return "s";
  if (def.kind === "count") return "";
  return unit + SUP[def.pow];
}

/** Length, force, time exponents for the unit checker. */
export function measureDim(id: MeasureId): [number, number, number] {
  const def = MEASURES[id];
  if (def.kind === "time") return [0, 0, 1];
  return [def.pow, 0, 0];
}

type P = [number, number];
const sub = (a: P, b: P): P => [a[0] - b[0], a[1] - b[1]];
const len = (a: P) => Math.hypot(a[0], a[1]);
const angleAt = (p: P, q: P, r: P) => {
  const u = sub(q, p);
  const v = sub(r, p);
  return Math.acos(Math.max(-1, Math.min(1, (u[0] * v[0] + u[1] * v[1]) / (len(u) * len(v) || 1))));
};

export function trianglePoints(shape: ShapeJson | null): [P, P, P] | null {
  return shape?.kind === "triangle" ? (shape.points as [P, P, P]) : null;
}

export function measureValue(s: SolidScene, m: Metrics, id: MeasureId, t: number): number {
  const sh = s.shape;
  const tri = trianglePoints(sh);
  switch (id) {
    case "width":
      return sh?.kind === "rectangle" ? sh.w : NaN;
    case "depth":
      return sh?.kind === "rectangle" ? sh.d : NaN;
    case "radius":
      return sh?.kind === "circle" || sh?.kind === "regular" ? sh.r : NaN;
    case "sides":
      return sh?.kind === "regular" ? sh.sides : sh ? m.vertices / (m.solid ? 2 : 1) : NaN;
    case "height":
      return s.height;
    case "sideA":
      return tri ? len(sub(tri[1], tri[0])) : NaN;
    case "sideB":
      return tri ? len(sub(tri[2], tri[0])) : NaN;
    case "sideC":
      return tri ? len(sub(tri[2], tri[1])) : NaN;
    case "angleC":
      return tri ? angleAt(tri[0], tri[1], tri[2]) : NaN;
    case "angleB":
      return tri ? angleAt(tri[1], tri[2], tri[0]) : NaN;
    case "angleA":
      return tri ? angleAt(tri[2], tri[0], tri[1]) : NaN;
    case "baseArea":
      return m.base_area;
    case "basePerimeter":
      return m.base_perimeter;
    case "volume":
      return m.volume;
    case "surfaceArea":
      return m.surface_area;
    case "lateralArea":
      return m.lateral_area;
    case "vertices":
      return m.vertices;
    case "edges":
      return m.edges;
    case "faces":
      return m.faces;
    case "time":
      return t;
  }
}

/** Can this measure be set directly (by hand or by the inverse solver)? */
export function isDrivable(shape: ShapeJson | null, id: MeasureId): boolean {
  if (!shape) return false;
  switch (id) {
    case "height":
      return true;
    case "width":
    case "depth":
      return shape.kind === "rectangle";
    case "radius":
      return shape.kind === "circle" || shape.kind === "regular";
    case "sides":
      return shape.kind === "regular";
    case "sideA":
    case "sideB":
    case "angleC":
      return shape.kind === "triangle";
    default:
      return false;
  }
}

/** Set a free dimension. Returns the new solid scene, or null if it cannot be set. */
export function setMeasure(s: SolidScene, id: MeasureId, value: number): SolidScene | null {
  const sh = s.shape;
  if (!sh || !Number.isFinite(value) || !isDrivable(sh, id)) return null;
  if (id === "height") return { ...s, height: Math.max(0, value) };
  if (value <= 0) return null;
  if (sh.kind === "rectangle" && (id === "width" || id === "depth")) {
    // Keep the low corner where it is: grow along the shape's own axis.
    const [c, sn] = [Math.cos(sh.angle), Math.sin(sh.angle)];
    if (id === "width") {
      const dw = (value - sh.w) / 2;
      return { ...s, shape: { ...sh, w: value, cx: sh.cx + c * dw, cy: sh.cy + sn * dw } };
    }
    const dd = (value - sh.d) / 2;
    return { ...s, shape: { ...sh, d: value, cx: sh.cx - sn * dd, cy: sh.cy + c * dd } };
  }
  if ((sh.kind === "circle" || sh.kind === "regular") && id === "radius") return { ...s, shape: { ...sh, r: value } };
  if (sh.kind === "regular" && id === "sides") return { ...s, shape: { ...sh, sides: Math.max(3, Math.min(24, Math.round(value))) } };
  if (sh.kind === "triangle") {
    const [p0, p1, p2] = sh.points as [P, P, P];
    if (id === "sideA") {
      const u = sub(p1, p0);
      const k = value / (len(u) || 1);
      return { ...s, shape: { ...sh, points: [p0, [p0[0] + u[0] * k, p0[1] + u[1] * k], p2], right_at: sh.right_at } };
    }
    if (id === "sideB") {
      const u = sub(p2, p0);
      const k = value / (len(u) || 1);
      return { ...s, shape: { ...sh, points: [p0, p1, [p0[0] + u[0] * k, p0[1] + u[1] * k]], right_at: sh.right_at } };
    }
    if (id === "angleC") {
      if (value >= Math.PI) return null;
      const u = sub(p1, p0);
      const v = sub(p2, p0);
      const sign = u[0] * v[1] - u[1] * v[0] >= 0 ? 1 : -1;
      const base = Math.atan2(u[1], u[0]) + sign * value;
      const b = len(v);
      const right = Math.abs(value - Math.PI / 2) < 1e-9 ? 0 : null;
      return { ...s, shape: { ...sh, points: [p0, p1, [p0[0] + Math.cos(base) * b, p0[1] + Math.sin(base) * b]], right_at: right } };
    }
  }
  return null;
}

/** The measure a freshly typed variable name most likely means for this shape. */
export function defaultBinding(shape: ShapeJson | null, name: string): MeasureId | undefined {
  const common: Record<string, MeasureId> = {
    h: "height",
    V: "volume",
    SA: "surfaceArea",
    S: "surfaceArea",
    B: "baseArea",
    P: "basePerimeter",
    t: "time",
    v: "vertices",
    e: "edges",
    f: "faces",
  };
  const by: Record<string, Record<string, MeasureId>> = {
    rectangle: { w: "width", d: "depth", l: "width", A: "baseArea" },
    circle: { r: "radius", A: "baseArea", C: "basePerimeter" },
    regular: { r: "radius", n: "sides", A: "baseArea" },
    triangle: { a: "sideA", b: "sideB", c: "sideC", C: "angleC", A: "angleA", T: "baseArea" },
    polygon: { A: "baseArea" },
    spline: { A: "baseArea" },
  };
  const id = (shape && by[shape.kind]?.[name]) ?? common[name];
  if (!id) return undefined;
  // Do not offer a binding the shape cannot measure.
  if (id === "sideA" || id === "sideB" || id === "sideC" || id === "angleA" || id === "angleB" || id === "angleC") {
    return shape?.kind === "triangle" ? id : undefined;
  }
  return id;
}

/** Equations offered when a shape is first drawn. */
export function starterEquations(shape: ShapeJson): { src: string; bind: Record<string, MeasureId>; theorem?: "pythagorean" }[] {
  switch (shape.kind) {
    case "rectangle":
      return [{ src: "A = w * d", bind: { A: "baseArea", w: "width", d: "depth" } }];
    case "circle":
      return [{ src: "A = pi * r^2", bind: { A: "baseArea", r: "radius" } }];
    case "regular":
      return [{ src: "A = 0.5 * n * r^2 * sin(2 * pi / n)", bind: { A: "baseArea", n: "sides", r: "radius" } }];
    case "triangle":
      return shape.right_at != null
        ? [{ src: "a^2 + b^2 = c^2", bind: { a: "sideA", b: "sideB", c: "sideC" }, theorem: "pythagorean" }]
        : [{ src: "c^2 = a^2 + b^2 - 2*a*b*cos(C)", bind: { a: "sideA", b: "sideB", c: "sideC", C: "angleC" } }];
    default:
      return [];
  }
}

/** The volume equation added the first time a shape is pulled into a solid. */
export function volumeEquation(shape: ShapeJson): { src: string; bind: Record<string, MeasureId> } {
  switch (shape.kind) {
    case "rectangle":
      return { src: "V = w * d * h", bind: { V: "volume", w: "width", d: "depth", h: "height" } };
    case "circle":
      return { src: "V = pi * r^2 * h", bind: { V: "volume", r: "radius", h: "height" } };
    default:
      return { src: "V = B * h", bind: { V: "volume", B: "baseArea", h: "height" } };
  }
}

/** Where a measure lives on the model: the anchor for its tether and highlight. */
export function measureAnchor(s: SolidScene, id: MeasureId): [number, number, number] | null {
  const sh = s.shape;
  if (!sh) return null;
  const h = s.height;
  const centre = shapeCentre(sh);
  if (sh.kind === "rectangle") {
    const [c, sn] = [Math.cos(sh.angle), Math.sin(sh.angle)];
    const at = (u: number, v: number, z: number): [number, number, number] => [sh.cx + c * u - sn * v, sh.cy + sn * u + c * v, z];
    if (id === "width") return at(0, -sh.d / 2, 0);
    if (id === "depth") return at(sh.w / 2, 0, 0);
    if (id === "height") return at(sh.w / 2, -sh.d / 2, h / 2);
  }
  if (sh.kind === "circle" || sh.kind === "regular") {
    if (id === "radius") return [sh.cx + sh.r / 2, sh.cy, 0];
    if (id === "height") return [sh.cx + sh.r, sh.cy, h / 2];
    if (id === "basePerimeter") return [sh.cx, sh.cy - sh.r, 0];
  }
  const tri = trianglePoints(sh);
  if (tri) {
    const mid = (a: P, b: P): [number, number, number] => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, 0];
    if (id === "sideA") return mid(tri[0], tri[1]);
    if (id === "sideB") return mid(tri[0], tri[2]);
    if (id === "sideC") return mid(tri[1], tri[2]);
    if (id === "angleC") return [tri[0][0], tri[0][1], 0];
    if (id === "angleB") return [tri[1][0], tri[1][1], 0];
    if (id === "angleA") return [tri[2][0], tri[2][1], 0];
    if (id === "height") return [tri[0][0], tri[0][1], h / 2];
  }
  if (id === "height") return [centre[0], centre[1], h / 2];
  if (id === "baseArea" || id === "basePerimeter" || id === "sides") return [centre[0], centre[1], 0];
  if (id === "volume") return [centre[0], centre[1], h / 2];
  if (id === "surfaceArea" || id === "lateralArea" || id === "faces" || id === "edges" || id === "vertices") return [centre[0], centre[1], h];
  return null;
}

export function shapeCentre(sh: ShapeJson): P {
  switch (sh.kind) {
    case "rectangle":
    case "circle":
    case "regular":
      return [sh.cx, sh.cy];
    case "triangle":
    case "polygon":
    case "spline": {
      const n = sh.points.length || 1;
      return [sh.points.reduce((a, p) => a + p[0], 0) / n, sh.points.reduce((a, p) => a + p[1], 0) / n];
    }
    case "line":
      return [(sh.a[0] + sh.b[0]) / 2, (sh.a[1] + sh.b[1]) / 2];
  }
}

export function isClosedShape(sh: ShapeJson | null): boolean {
  if (!sh) return false;
  if (sh.kind === "line") return false;
  if (sh.kind === "spline") return sh.closed;
  return true;
}

/** Rough radius of the shape, for framing the camera. */
export function shapeExtent(sh: ShapeJson): number {
  switch (sh.kind) {
    case "rectangle":
      return Math.hypot(sh.w, sh.d) / 2;
    case "circle":
    case "regular":
      return sh.r;
    case "line":
      return len(sub(sh.b, sh.a)) / 2;
    default: {
      const c = shapeCentre(sh);
      return Math.max(1, ...sh.points.map((p) => len(sub(p as P, c))));
    }
  }
}
