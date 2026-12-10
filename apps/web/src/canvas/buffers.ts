// Three.js geometry backed directly by engine memory. Attributes are typed
// array views onto the WebAssembly heap: an update is one GPU upload with no
// JavaScript-side copy.

import { BufferAttribute, BufferGeometry } from "three";
import { Chan, type Core, type Group } from "@/wasm/forma";

export type Layout = Record<string, [Chan, number]>;

export const MESH: Layout = { position: [Chan.Positions, 3], normal: [Chan.Normals, 3] };
export const FLAT: Layout = { position: [Chan.Positions, 3] };
export const RIBBON: Layout = { position: [Chan.Positions, 3], aOther: [Chan.Others, 3], aParam: [Chan.Params, 2], aScalar: [Chan.Scalars, 1] };
export const SCALAR_MESH: Layout = { position: [Chan.Positions, 3], normal: [Chan.Normals, 3], aScalar: [Chan.Scalars, 1] };
export const POINTS: Layout = { position: [Chan.Positions, 3], aScalar: [Chan.Scalars, 1] };

export class WasmGeometry {
  /** Every live geometry, so the stage can rebind them all if memory grows. */
  static readonly all = new Set<WasmGeometry>();

  readonly geometry = new BufferGeometry();
  /** Indices (or vertices when not indexed) after the last sync. */
  count = 0;

  constructor(
    private core: Core,
    private group: Group,
    private layout: Layout,
    private indexed = true,
  ) {
    WasmGeometry.all.add(this);
  }

  /** Point the attributes at the engine's current buffers and flag them for upload. */
  sync(): number {
    const { core, group, geometry, layout } = this;
    const views: [string, Float32Array, number][] = [];
    let rebuild = false;
    for (const name in layout) {
      const [chan, size] = layout[name];
      const view = core.f32(group, chan);
      views.push([name, view, size]);
      const cur = geometry.getAttribute(name);
      if (!cur || cur.array.length !== view.length) rebuild = true;
    }
    const index = this.indexed ? core.u32(group, Chan.Indices) : null;
    if (index) {
      const cur = geometry.getIndex();
      if (!cur || cur.array.length !== index.length) rebuild = true;
    }
    if (rebuild) {
      // A GPU buffer cannot change size: drop them and let three allocate again.
      geometry.dispose();
      for (const [name, view, size] of views) geometry.setAttribute(name, new BufferAttribute(view, size));
      if (index) geometry.setIndex(new BufferAttribute(index, 1));
    } else {
      for (const [name, view] of views) {
        const attr = geometry.getAttribute(name) as BufferAttribute;
        attr.array = view;
        attr.needsUpdate = true;
      }
      if (index) {
        const attr = geometry.getIndex()!;
        attr.array = index;
        attr.needsUpdate = true;
      }
    }
    this.count = index ? index.length : views[0][1].length / views[0][2];
    return this.count;
  }

  dispose() {
    WasmGeometry.all.delete(this);
    this.geometry.dispose();
  }
}

/** A line ribbon built in JavaScript, for the few lines that are not engine data. */
export class JsRibbon {
  readonly geometry = new BufferGeometry();
  private capacity = -1;

  /** `segments` holds ax, ay, az, bx, by, bz per segment. Scalars run 0..1 along the whole path unless given. */
  set(segments: ArrayLike<number>, scalars?: ArrayLike<number>) {
    const n = Math.floor(segments.length / 6);
    if (n !== this.capacity) {
      this.geometry.dispose();
      this.geometry.setAttribute("position", new BufferAttribute(new Float32Array(n * 12), 3));
      this.geometry.setAttribute("aOther", new BufferAttribute(new Float32Array(n * 12), 3));
      this.geometry.setAttribute("aParam", new BufferAttribute(new Float32Array(n * 8), 2));
      this.geometry.setAttribute("aScalar", new BufferAttribute(new Float32Array(n * 4), 1));
      const index = new Uint32Array(n * 6);
      for (let i = 0; i < n; i++) index.set([i * 4, i * 4 + 1, i * 4 + 2, i * 4 + 2, i * 4 + 1, i * 4 + 3], i * 6);
      this.geometry.setIndex(new BufferAttribute(index, 1));
      this.capacity = n;
    }
    const pos = this.geometry.getAttribute("position") as BufferAttribute;
    const other = this.geometry.getAttribute("aOther") as BufferAttribute;
    const param = this.geometry.getAttribute("aParam") as BufferAttribute;
    const scalar = this.geometry.getAttribute("aScalar") as BufferAttribute;
    let total = 0;
    if (!scalars) for (let i = 0; i < n; i++) total += Math.hypot(segments[i * 6 + 3] - segments[i * 6], segments[i * 6 + 4] - segments[i * 6 + 1], segments[i * 6 + 5] - segments[i * 6 + 2]);
    let acc = 0;
    for (let i = 0; i < n; i++) {
      const o = i * 6;
      const a = [segments[o], segments[o + 1], segments[o + 2]];
      const b = [segments[o + 3], segments[o + 4], segments[o + 5]];
      const len = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
      const sa = scalars ? scalars[i * 2] : total > 0 ? acc / total : 0;
      const sb = scalars ? scalars[i * 2 + 1] : total > 0 ? (acc + len) / total : 1;
      acc += len;
      for (let k = 0; k < 4; k++) {
        const start = k < 2;
        (pos.array as Float32Array).set(start ? a : b, (i * 4 + k) * 3);
        (other.array as Float32Array).set(start ? b : a, (i * 4 + k) * 3);
        (param.array as Float32Array).set([k % 2 === 0 ? -1 : 1, start ? 1 : -1], (i * 4 + k) * 2);
        (scalar.array as Float32Array)[i * 4 + k] = start ? sa : sb;
      }
    }
    pos.needsUpdate = other.needsUpdate = param.needsUpdate = scalar.needsUpdate = true;
  }

  /** A connected path through `points` (x, y, z triples). */
  path(points: ArrayLike<number>, closed = false) {
    const n = Math.floor(points.length / 3);
    const segs: number[] = [];
    const count = closed ? n : n - 1;
    for (let i = 0; i < count; i++) {
      const j = (i + 1) % n;
      segs.push(points[i * 3], points[i * 3 + 1], points[i * 3 + 2], points[j * 3], points[j * 3 + 1], points[j * 3 + 2]);
    }
    this.set(segs);
  }

  get empty() {
    return this.capacity <= 0;
  }

  dispose() {
    this.geometry.dispose();
  }
}
