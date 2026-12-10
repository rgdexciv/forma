// The truss bench: joints, members, supports and loads. Every change is
// solved in Rust and the members take the colour of their axial force.

import { Group as Group3, Mesh, Plane, Vector3 } from "three";
import { fixed, short } from "@/lib/format";
import { actions, type State } from "@/store/store";
import { addMember, addNode, cycleSupport, moveNode, removeMember, removeNode, sagScale, toggleLoad, trussModel } from "@/store/truss";
import type { TrussScene } from "@/store/scene";
import { Group, type TrussResult } from "@/wasm/forma";
import { JsRibbon, RIBBON, WasmGeometry } from "../buffers";
import { FRONT, ISO } from "../rig";
import { type Stage, type StagePointer, View } from "../stage";
import { cssRGB, heatColor } from "../theme";

const STEP = 0.5;
const ARROW_PX = 58;

const PIN = `<svg width="30" height="24" viewBox="0 0 30 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"><path d="M15 2 26 17H4Z"/><path d="M1 21h28" stroke-linecap="round"/></svg>`;
const ROLLER = `<svg width="30" height="24" viewBox="0 0 30 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"><path d="M15 2 25 14H5Z"/><circle cx="9" cy="17.5" r="2.5"/><circle cx="21" cy="17.5" r="2.5"/><path d="M1 22.5h28" stroke-linecap="round"/></svg>`;

export class TrussView extends View {
  private root = new Group3();
  private members: WasmGeometry;
  private memberMesh: Mesh;
  private loads = new JsRibbon();
  private loadMesh: Mesh;
  private reactions = new JsRibbon();
  private reactionMesh: Mesh;
  /** The loaded shape, with its movement magnified until it can be seen. */
  private sag = new JsRibbon();
  private sagMesh: Mesh;
  private result: TrussResult | null = null;
  private state: State | null = null;
  private dragNode: number | null = null;
  private moved = false;
  private key = "";

  constructor(stage: Stage) {
    super(stage);
    this.root.visible = false;
    stage.scene.add(this.root);
    this.members = new WasmGeometry(stage.core, Group.Truss, RIBBON);
    this.memberMesh = new Mesh(this.members.geometry, stage.lineMaterial("ink2", 7, "heat"));
    this.sagMesh = new Mesh(this.sag.geometry, stage.lineMaterial("ink", 1.6, "plain", { dash: 9, opacity: 0.8 }));
    this.loadMesh = new Mesh(this.loads.geometry, stage.lineMaterial("amber", 2.5));
    this.reactionMesh = new Mesh(this.reactions.geometry, stage.lineMaterial("ink2", 2));
    [this.memberMesh, this.reactionMesh, this.loadMesh, this.sagMesh].forEach((m, i) => {
      m.frustumCulled = false;
      m.renderOrder = 3 + i;
      this.root.add(m);
    });
  }

  enter() {
    this.root.visible = true;
    this.key = "";
  }

  exit() {
    this.root.visible = false;
    this.stage.overlay.clear("truss:");
  }

  sync(s: State) {
    this.state = s;
    const tr = s.scene.truss;
    this.stage.setGridPlane(tr.space ? "xy" : "xz");
    const model = trussModel(tr, s.scene.t, this.stage.core);
    const key = JSON.stringify(model);
    if (key !== this.key) {
      this.key = key;
      this.result = this.stage.core.trussSolve(model);
      this.members.sync();
    }
    this.memberMesh.visible = tr.members.length > 0;
    this.syncSag(s);
    this.syncNodes(s);
    this.syncLabels(s);
    this.layoutArrows();
    this.stage.renderer.domElement.style.cursor = s.ui.tool === "node" ? "crosshair" : "";
  }

  private syncSag(s: State) {
    const tr = s.scene.truss;
    const d = this.result?.ok ? this.result.displacements : undefined;
    const k = d ? sagScale(tr, d) : 0;
    this.sagMesh.visible = s.ui.layers.deflection && k > 0;
    if (!this.sagMesh.visible || !d) return;
    const at = (i: number) => tr.nodes[i].map((v, a) => v + d[i][a] * k);
    this.sag.set(tr.members.flatMap(([a, b]) => [...at(a), ...at(b)]));
  }

  // ---------------------------------------------------------------- nodes --

  private nodeHandle(i: number): HTMLElement {
    return this.stage.overlay.ensure(`truss:node:${i}`, () => {
      const el = document.createElement("button");
      el.type = "button";
      el.className = "handle";
      el.dataset.testid = `truss-node-${i}`;
      el.addEventListener("pointerdown", (e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        e.stopPropagation();
        el.setPointerCapture(e.pointerId);
        this.dragNode = i;
        this.moved = false;
      });
      el.addEventListener("pointermove", (e) => {
        if (this.dragNode !== i || !el.hasPointerCapture(e.pointerId)) return;
        if (this.state!.ui.tool !== "select") return;
        const to = this.planePoint(e.clientX, e.clientY, i, e.shiftKey);
        if (!to) return;
        const cur = this.state!.scene.truss.nodes[i];
        if (to[0] === cur[0] && to[1] === cur[1] && to[2] === cur[2]) return;
        this.moved = true;
        el.dataset.hot = "true";
        actions.mutate((sc) => ({ ...sc, truss: moveNode(sc.truss, i, to) }), { label: "Move joint", key: `drag:node:${i}` });
      });
      const end = (e: PointerEvent) => {
        if (!el.hasPointerCapture(e.pointerId)) return;
        el.releasePointerCapture(e.pointerId);
        el.dataset.hot = "false";
        const wasDrag = this.moved;
        this.dragNode = null;
        this.moved = false;
        if (wasDrag) actions.seal();
        else this.clickNode(i);
      };
      el.addEventListener("pointerup", end);
      el.addEventListener("pointercancel", end);
      el.addEventListener("keydown", (e) => {
        const tr = this.state!.scene.truss;
        const k: Record<string, [number, number]> = { ArrowUp: [0, STEP], ArrowDown: [0, -STEP], ArrowRight: [STEP, 0], ArrowLeft: [-STEP, 0] };
        const d = k[e.key];
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          return this.clickNode(i);
        }
        if (!d) return;
        e.preventDefault();
        const n = tr.nodes[i];
        // Up and down move along z; in a space truss hold Shift to move along y instead.
        const to: [number, number, number] = tr.space && e.shiftKey ? [n[0] + d[0], n[1] + d[1], n[2]] : [n[0] + d[0], n[1], n[2] + d[1]];
        actions.mutate((sc) => ({ ...sc, truss: moveNode(sc.truss, i, to) }), { label: "Move joint", key: `key:node:${i}` });
      });
      return el;
    });
  }

  /** Where the pointer lands on the working plane of joint `i`, snapped to the grid. */
  private planePoint(clientX: number, clientY: number, i: number, vertical: boolean): [number, number, number] | null {
    const tr = this.state!.scene.truss;
    const n = tr.nodes[i];
    const l = this.stage.local(clientX, clientY);
    const ray = this.stage.ray(l.x, l.y);
    const snap = (v: number) => (this.state!.ui.snap ? Math.round(v / STEP) * STEP + 0 : v);
    if (!tr.space) {
      const hit = ray.intersectPlane(new Plane(new Vector3(0, 1, 0), 0), new Vector3());
      return hit ? [snap(hit.x), 0, snap(hit.z)] : null;
    }
    if (vertical) {
      // Slide along z: use the vertical plane through the joint that faces the camera.
      const toCam = this.stage.rig.camera.position.clone().sub(new Vector3(...n));
      toCam.z = 0;
      const normal = toCam.normalize();
      const hit = ray.intersectPlane(new Plane().setFromNormalAndCoplanarPoint(normal, new Vector3(...n)), new Vector3());
      return hit ? [n[0], n[1], snap(hit.z)] : null;
    }
    const hit = ray.intersectPlane(new Plane(new Vector3(0, 0, 1), -n[2]), new Vector3());
    return hit ? [snap(hit.x), snap(hit.y), n[2]] : null;
  }

  private edit(label: string, fn: (t: TrussScene) => TrussScene) {
    actions.mutate((sc) => ({ ...sc, truss: fn(sc.truss) }), { label });
  }

  private clickNode(i: number) {
    const s = this.state!;
    switch (s.ui.tool) {
      case "member": {
        const pick = s.ui.trussPick;
        if (pick?.kind === "node" && pick.index !== i) {
          this.edit("Add member", (t) => addMember(t, pick.index, i));
          actions.setUI({ trussPick: null });
        } else {
          actions.setUI({ trussPick: { kind: "node", index: i } });
        }
        break;
      }
      case "support":
        this.edit("Change support", (t) => cycleSupport(t, i));
        break;
      case "load":
        this.edit("Change load", (t) => toggleLoad(t, i));
        break;
      case "erase":
        actions.setUI({ trussPick: null });
        this.edit("Remove joint", (t) => removeNode(t, i));
        break;
      default:
        actions.setUI({ trussPick: { kind: "node", index: i } });
    }
  }

  private syncNodes(s: State) {
    const overlay = this.stage.overlay;
    const tr = s.scene.truss;
    const keep = new Set<string>();
    tr.nodes.forEach((n, i) => {
      const el = this.nodeHandle(i);
      const sup = tr.supports.find((x) => x.node === i);
      const load = tr.loads.find((x) => x.node === i);
      el.setAttribute(
        "aria-label",
        `Joint ${i + 1}${sup ? `, ${sup.kind} support` : ""}${load ? ", loaded" : ""}. Arrow keys move it.`,
      );
      const picked = s.ui.trussPick?.kind === "node" && s.ui.trussPick.index === i;
      if (this.dragNode !== i) el.dataset.hot = String(picked);
      keep.add(`truss:node:${i}`);
      overlay.place(`truss:node:${i}`, n[0], n[1], n[2]);
    });
    tr.supports.forEach((sup) => {
      const n = tr.nodes[sup.node];
      if (!n) return;
      const id = `truss:sup:${sup.node}`;
      const el = overlay.ensure(id, () => {
        const d = document.createElement("div");
        d.style.cssText = "color:var(--ink-2);line-height:0";
        d.setAttribute("aria-hidden", "true");
        return d;
      });
      if (el.dataset.kind !== sup.kind) {
        el.dataset.kind = sup.kind;
        // Static markup defined above, never user input.
        el.innerHTML = sup.kind === "pin" ? PIN : ROLLER;
      }
      keep.add(id);
      overlay.place(id, n[0], n[1], n[2], 0, 17);
    });
    overlay.prune("truss:node:", keep);
    overlay.prune("truss:sup:", keep);
  }

  private syncLabels(s: State) {
    const overlay = this.stage.overlay;
    const tr = s.scene.truss;
    const r = this.result;
    const keep = new Set<string>();
    tr.members.forEach(([a, b], i) => {
      const p = tr.nodes[a];
      const q = tr.nodes[b];
      const picked = s.ui.trussPick?.kind === "member" && s.ui.trussPick.index === i;
      if (!p || !q || (!s.ui.layers.forces && !picked && s.ui.tool !== "erase")) return;
      const id = `truss:m:${i}`;
      const el = overlay.ensure(id, () => {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "dim";
        btn.dataset.testid = `truss-member-${i}`;
        btn.dataset.answer = "";
        btn.style.cursor = "pointer";
        btn.addEventListener("click", () => {
          if (this.state!.ui.tool === "erase") this.edit("Remove member", (t) => removeMember(t, i));
          else actions.setUI({ trussPick: { kind: "member", index: i } });
        });
        return btn;
      });
      const force = r?.ok ? r.forces![i] : NaN;
      const util = r?.ok ? r.utilization![i] : 0;
      const flat = Math.abs(force) < 5e-4;
      el.textContent = Number.isFinite(force) ? `${flat ? "0" : fixed(force, Math.abs(force) >= 100 ? 0 : 1)} kN` : "—";
      el.style.color = flat || !Number.isFinite(force) ? "" : cssRGB(heatColor(this.stage.theme, util < 0 ? -1 : 1));
      el.setAttribute("aria-label", `Member ${i + 1}: ${Number.isFinite(force) ? `${fixed(Math.abs(force), 1)} kilonewtons ${flat ? "" : force < 0 ? "compression" : "tension"}` : "not solved"}`);
      el.dataset.hot = String(s.ui.trussPick?.kind === "member" && s.ui.trussPick.index === i);
      el.dataset.util = String(util);
      keep.add(id);
      overlay.place(id, (p[0] + q[0]) / 2, (p[1] + q[1]) / 2, (p[2] + q[2]) / 2);
    });
    tr.loads.forEach((l) => {
      const n = tr.nodes[l.node];
      if (!n) return;
      const id = `truss:load:${l.node}`;
      const el = overlay.ensure(id, () => {
        const d = document.createElement("div");
        d.className = "dim";
        d.dataset.hot = "true";
        return d;
      });
      const model = trussModel(tr, s.scene.t, this.stage.core).loads.find((x) => x.node === l.node)!;
      el.textContent = `${short(Math.hypot(...(model.force as [number, number, number])), 1)} kN`;
      keep.add(id);
      // Sits at the tail of the arrow; placed in layoutArrows.
    });
    if (r?.ok) {
      r.reactions!.forEach((re) => {
        const mag = Math.hypot(...re.force);
        if (mag < 1e-6) return;
        const id = `truss:react:${re.node}`;
        const el = overlay.ensure(id, () => {
          const d = document.createElement("div");
          d.className = "dim";
          d.dataset.quiet = "true";
          d.dataset.answer = "";
          return d;
        });
        el.textContent = `${fixed(mag, mag >= 100 ? 0 : 1)} kN`;
        keep.add(id);
      });
    }
    overlay.prune("truss:m:", keep);
    overlay.prune("truss:load:", keep);
    overlay.prune("truss:react:", keep);
  }

  /** Load and reaction arrows keep a fixed length on screen. */
  private layoutArrows() {
    const s = this.state;
    if (!s) return;
    const tr = s.scene.truss;
    const overlay = this.stage.overlay;
    const wpp = this.stage.wpp;
    const len = ARROW_PX * wpp;
    const view = this.stage.rig.camera.getWorldDirection(new Vector3());
    const arrow = (out: number[], tip: Vector3, dir: Vector3, length: number) => {
      const tail = tip.clone().addScaledVector(dir, -length);
      const side = new Vector3().crossVectors(dir, view).normalize();
      const head = 9 * wpp;
      const b1 = tip.clone().addScaledVector(dir, -head).addScaledVector(side, head * 0.5);
      const b2 = tip.clone().addScaledVector(dir, -head).addScaledVector(side, -head * 0.5);
      out.push(tail.x, tail.y, tail.z, tip.x, tip.y, tip.z, tip.x, tip.y, tip.z, b1.x, b1.y, b1.z, tip.x, tip.y, tip.z, b2.x, b2.y, b2.z);
      return tail;
    };
    const loads: number[] = [];
    const model = trussModel(tr, s.scene.t, this.stage.core);
    // Bounding box of the joints: an arrow drawn inside it would sit on top of members.
    const lo = new Vector3(Infinity, Infinity, Infinity);
    const hi = new Vector3(-Infinity, -Infinity, -Infinity);
    for (const n of tr.nodes) {
      lo.min(new Vector3(...n));
      hi.max(new Vector3(...n));
    }
    const inside = (p: Vector3) => p.x > lo.x - 1e-6 && p.x < hi.x + 1e-6 && p.z > lo.z - 1e-6 && p.z < hi.z + 1e-6 && (!tr.space || (p.y > lo.y - 1e-6 && p.y < hi.y + 1e-6));
    model.loads.forEach((l) => {
      const n = tr.nodes[l.node];
      const f = new Vector3(...(l.force as [number, number, number]));
      if (!n || f.length() < 1e-9) {
        if (n) overlay.place(`truss:load:${l.node}`, n[0], n[1], n[2], 0, -30);
        return;
      }
      const dir = f.clone().normalize();
      const gap = 10 * wpp;
      const joint = new Vector3(...n);
      if (inside(joint.clone().addScaledVector(dir, -(gap + len * 0.5)))) {
        // Pushing onto the joint would cross the truss: hang the arrow off the far side instead.
        const tip = joint.clone().addScaledVector(dir, gap + len);
        arrow(loads, tip, dir, len);
        overlay.place(`truss:load:${l.node}`, tip.x, tip.y, tip.z, 0, dir.z < 0 ? 14 : -14);
      } else {
        // The arrow ends at the joint, so it reads as pushing on it.
        const tail = arrow(loads, joint.clone().addScaledVector(dir, -gap), dir, len);
        overlay.place(`truss:load:${l.node}`, tail.x, tail.y, tail.z, 0, dir.z < 0 ? -14 : 14);
      }
    });
    const reacts: number[] = [];
    if (this.result?.ok) {
      this.result.reactions!.forEach((re) => {
        const n = tr.nodes[re.node];
        const f = new Vector3(...re.force);
        if (!n || f.length() < 1e-6) return;
        const dir = f.clone().normalize();
        // Drawn below the support glyph, pointing at the joint.
        const tip = new Vector3(...n).addScaledVector(dir, -34 * wpp);
        const tail = arrow(reacts, tip, dir, len * 0.8);
        overlay.place(`truss:react:${re.node}`, tail.x, tail.y, tail.z, 0, dir.z > 0 ? 14 : -14);
      });
    }
    const zeros = (n: number) => new Array((n / 6) * 2).fill(0);
    this.loads.set(loads, zeros(loads.length));
    this.reactions.set(reacts, zeros(reacts.length));
    this.loadMesh.visible = loads.length > 0;
    this.reactionMesh.visible = reacts.length > 0;
  }

  beforeRender() {
    this.layoutArrows();
    this.thinLabels();
  }

  /** A force label needs room on its member. Where there is none, it steps aside until you zoom in or pick it. */
  private thinLabels() {
    const s = this.state;
    if (!s) return;
    const { nodes, members } = s.scene.truss;
    members.forEach(([a, b], i) => {
      const el = this.stage.overlay.get(`truss:m:${i}`);
      if (!el || !nodes[a] || !nodes[b]) return;
      const p = this.stage.project(new Vector3(...nodes[a]));
      const q = this.stage.project(new Vector3(...nodes[b]));
      const picked = s.ui.trussPick?.kind === "member" && s.ui.trussPick.index === i;
      const room = picked || Math.hypot(p.x - q.x, p.y - q.y) > 78;
      el.style.opacity = room ? "" : "0";
      el.style.pointerEvents = room ? "" : "none";
    });
  }

  /** The member drawn under a canvas position, if any. */
  private memberAt(x: number, y: number, tr: TrussScene): number | null {
    let best: number | null = null;
    let reach = 10;
    tr.members.forEach(([a, b], i) => {
      const p = this.stage.project(new Vector3(...tr.nodes[a]));
      const q = this.stage.project(new Vector3(...tr.nodes[b]));
      const [dx, dy] = [q.x - p.x, q.y - p.y];
      const t = Math.max(0, Math.min(1, ((x - p.x) * dx + (y - p.y) * dy) / (dx * dx + dy * dy || 1)));
      const d = Math.hypot(x - p.x - dx * t, y - p.y - dy * t);
      if (d < reach) {
        reach = d;
        best = i;
      }
    });
    return best;
  }

  pointerDown(p: StagePointer, s: State): boolean {
    if (p.event.button !== 0) return false;
    const tr = s.scene.truss;
    if (s.ui.tool === "select" || s.ui.tool === "erase") {
      const hit = this.memberAt(p.x, p.y, tr);
      if (hit === null) return false;
      if (s.ui.tool === "erase") this.edit("Remove member", (t) => removeMember(t, hit));
      else actions.setUI({ trussPick: { kind: "member", index: hit } });
      return true;
    }
    if (s.ui.tool !== "node") return false;
    const snap = (v: number) => (s.ui.snap ? Math.round(v / STEP) * STEP + 0 : v);
    const hit = tr.space ? p.ground : p.ray.intersectPlane(new Plane(new Vector3(0, 1, 0), 0), new Vector3());
    if (!hit) return true;
    const at: [number, number, number] = tr.space ? [snap(hit.x), snap(hit.y), 0] : [snap(hit.x), 0, snap(hit.z)];
    this.edit("Add joint", (t) => addNode(t, at));
    return true;
  }

  frameModel(s: State, _iso: boolean, animate: boolean) {
    const tr = s.scene.truss;
    const lo = new Vector3(Infinity, Infinity, Infinity);
    const hi = new Vector3(-Infinity, -Infinity, -Infinity);
    for (const n of tr.nodes) {
      lo.min(new Vector3(...n));
      hi.max(new Vector3(...n));
    }
    if (!tr.nodes.length) {
      lo.set(-4, 0, 0);
      hi.set(4, 0, 4);
    }
    const centre = lo.clone().add(hi).multiplyScalar(0.5);
    const span = Math.max(hi.x - lo.x, hi.z - lo.z, hi.y - lo.y, 4);
    this.stage.rig.to({ ...(tr.space ? ISO : FRONT), target: centre, dist: this.stage.fit(span * 1.85 + 7) }, animate ? 1.1 : 0);
  }

  dispose() {
    this.members.dispose();
    this.loads.dispose();
    this.reactions.dispose();
    this.sag.dispose();
    this.stage.scene.remove(this.root);
  }
}
