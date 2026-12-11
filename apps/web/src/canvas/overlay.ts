// HTML that lives in the drawing: dimension callouts, drag handles, labels.
// Each element is pinned to a world position and re-projected every frame.
// Real DOM means real inputs, focus rings, 44px touch targets and keyboard
// access, none of which a WebGL label can offer.

import { Vector3 } from "three";

interface Item {
  el: HTMLElement;
  pos: Vector3;
  dx: number;
  dy: number;
}

export class Overlay {
  readonly root: HTMLDivElement;
  private items = new Map<string, Item>();
  /** Chip element and world point the binding tether joins. */
  tether: { from: () => Element | null; to: Vector3 } | null = null;

  constructor(
    host: HTMLElement,
    private tetherPath: SVGPathElement | null,
  ) {
    this.root = document.createElement("div");
    this.root.className = "overlay";
    host.appendChild(this.root);
  }

  /** Get the element with this id, creating it on first use. */
  ensure<T extends HTMLElement>(id: string, make: () => T): T {
    let item = this.items.get(id);
    if (!item) {
      const el = make();
      el.dataset.overlay = id;
      // Hidden until the next frame places it, so it never flashes in the corner.
      el.style.visibility = "hidden";
      this.root.appendChild(el);
      item = { el, pos: new Vector3(), dx: 0, dy: 0 };
      this.items.set(id, item);
    }
    return item.el as T;
  }

  place(id: string, x: number, y: number, z: number, dx = 0, dy = 0) {
    const item = this.items.get(id);
    if (!item) return;
    item.pos.set(x, y, z);
    item.dx = dx;
    item.dy = dy;
  }

  has(id: string) {
    return this.items.has(id);
  }

  get(id: string): HTMLElement | undefined {
    return this.items.get(id)?.el;
  }

  /** Drop every element under `prefix` that is not in `keep`. */
  prune(prefix: string, keep: Set<string>) {
    for (const [id, item] of this.items) {
      if (id.startsWith(prefix) && !keep.has(id)) {
        item.el.remove();
        this.items.delete(id);
      }
    }
  }

  clear(prefix: string) {
    this.prune(prefix, new Set());
  }

  layout(project: (v: Vector3) => { x: number; y: number; behind: boolean }) {
    for (const item of this.items.values()) {
      const p = project(item.pos);
      item.el.style.visibility = p.behind ? "hidden" : "";
      item.el.style.transform = `translate3d(${(p.x + item.dx).toFixed(1)}px, ${(p.y + item.dy).toFixed(1)}px, 0) translate(-50%, -50%)`;
    }
    if (!this.tetherPath) return;
    const from = this.tether?.from();
    if (!this.tether || !from) {
      this.tetherPath.setAttribute("d", "");
      return;
    }
    const r = from.getBoundingClientRect();
    const host = this.root.getBoundingClientRect();
    const p = project(this.tether.to);
    const ax = r.left;
    const ay = r.top + r.height / 2;
    const bx = p.x + host.left;
    const by = p.y + host.top;
    const pull = Math.max(60, Math.abs(ax - bx) * 0.45);
    this.tetherPath.setAttribute("d", p.behind ? "" : `M ${ax} ${ay} C ${ax - pull} ${ay}, ${bx + pull} ${by}, ${bx} ${by}`);
  }

  dispose() {
    this.root.remove();
    this.items.clear();
  }
}
