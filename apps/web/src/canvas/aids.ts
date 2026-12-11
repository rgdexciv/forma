// Drawing aids shared by the benches: an x, y, z triad at the origin and a
// bounding box with its three sizes written on it. Lines are rebuilt only when
// their inputs change; labels live in the overlay so they stay crisp.

import { Mesh, type Object3D } from "three";
import { num } from "@/lib/format";
import { JsRibbon } from "./buffers";
import type { Stage } from "./stage";

/** The three axes from the origin, with arrowheads and their names at the tips. */
export class AxesAid {
  private line = new JsRibbon();
  private mesh: Mesh;
  private key = "";

  constructor(
    private stage: Stage,
    parent: Object3D,
    private prefix: string,
    order = 6,
  ) {
    this.mesh = new Mesh(this.line.geometry, stage.lineMaterial("ink2", 1.4));
    this.mesh.frustumCulled = false;
    this.mesh.renderOrder = order;
    this.mesh.visible = false;
    parent.add(this.mesh);
  }

  /** `lift` moves the labels with a parent that is not at the world origin. */
  show(on: boolean, length: number, lift = 0) {
    this.mesh.visible = on;
    const overlay = this.stage.overlay;
    if (!on) {
      overlay.clear(`${this.prefix}:axis`);
      this.key = "";
      return;
    }
    const L = Math.max(length, 1e-3);
    const key = `${L}|${lift}`;
    if (key !== this.key) {
      this.key = key;
      const h = L * 0.07;
      const w = h * 0.45;
      const segs: number[] = [];
      const dirs: [number, number, number][] = [
        [1, 0, 0],
        [0, 1, 0],
        [0, 0, 1],
      ];
      dirs.forEach((d, i) => {
        const tip = d.map((x) => x * L);
        segs.push(0, 0, 0, ...tip);
        // Two barbs in a plane that holds the axis.
        const side = dirs[(i + 1) % 3];
        const back = d.map((x) => x * (L - h));
        segs.push(...tip, ...back.map((x, k) => x + side[k] * w), ...tip, ...back.map((x, k) => x - side[k] * w));
      });
      this.line.set(segs);
    }
    ["x", "y", "z"].forEach((name, i) => {
      const id = `${this.prefix}:axis:${name}`;
      overlay.ensure(id, () => {
        const el = document.createElement("span");
        el.className = "tick";
        el.dataset.name = "true";
        el.dataset.testid = `axis-${name}`;
        el.textContent = name;
        return el;
      });
      const p = [0, 0, 0];
      p[i] = L * 1.09;
      overlay.place(id, p[0], p[1], p[2] + lift);
    });
    this.stage.invalidate();
  }

  dispose() {
    this.line.dispose();
  }
}

/** A box drawn with fine dashed lines and its width, depth and height written on three edges. */
export class BoxAid {
  private line = new JsRibbon();
  private mesh: Mesh;
  private key = "";

  constructor(
    private stage: Stage,
    parent: Object3D,
    private prefix: string,
    order = 6,
  ) {
    this.mesh = new Mesh(this.line.geometry, stage.lineMaterial("ink2", 1.1, "plain", { dash: 6, opacity: 0.85 }));
    this.mesh.frustumCulled = false;
    this.mesh.renderOrder = order;
    this.mesh.visible = false;
    parent.add(this.mesh);
  }

  show(b: readonly number[] | null, unit: string, lift = 0) {
    const overlay = this.stage.overlay;
    const on = !!b && b.length === 6;
    this.mesh.visible = on;
    if (!on || !b) {
      overlay.clear(`${this.prefix}:box`);
      this.key = "";
      return;
    }
    const [x0, y0, z0, x1, y1, z1] = b;
    const key = b.join(",");
    if (key !== this.key) {
      this.key = key;
      const c = (i: number) => [i & 1 ? x1 : x0, i & 2 ? y1 : y0, i & 4 ? z1 : z0];
      const edges = [
        [0, 1], [2, 3], [4, 5], [6, 7],
        [0, 2], [1, 3], [4, 6], [5, 7],
        [0, 4], [1, 5], [2, 6], [3, 7],
      ];
      this.line.set(edges.flatMap(([a, q]) => [...c(a), ...c(q)]));
    }
    const sizes: [string, number, number[]][] = [
      ["x", x1 - x0, [(x0 + x1) / 2, y0, z0]],
      ["y", y1 - y0, [x1, (y0 + y1) / 2, z0]],
      ["z", z1 - z0, [x0, y0, (z0 + z1) / 2]],
    ];
    for (const [name, len, at] of sizes) {
      const id = `${this.prefix}:box:${name}`;
      const el = overlay.ensure(id, () => {
        const d = document.createElement("div");
        d.className = "dim";
        d.style.pointerEvents = "none";
        d.dataset.testid = `box-${name}`;
        const sym = document.createElement("span");
        sym.className = "sym";
        sym.textContent = name;
        const v = document.createElement("b");
        v.style.fontWeight = "600";
        const u = document.createElement("span");
        u.className = "unit";
        d.append(sym, v, u);
        return d;
      });
      (el.children[1] as HTMLElement).textContent = num(len);
      (el.children[2] as HTMLElement).textContent = unit;
      overlay.place(id, at[0], at[1], at[2] + lift);
    }
    this.stage.invalidate();
  }

  dispose() {
    this.line.dispose();
  }
}
