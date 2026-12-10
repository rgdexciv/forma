// The field bench: a 3D vector field shown as lattice arrows and as
// particles carried by RK4 integration, with a surface that measures flux.

import {
  BufferAttribute,
  BufferGeometry,
  EdgesGeometry,
  BoxGeometry,
  Group as Group3,
  LineBasicMaterial,
  LineSegments,
  Mesh,
  Points,
  ShaderMaterial,
  SRGBColorSpace,
  Vector3,
  PlaneGeometry,
} from "three";
import { fixed, reducedMotion } from "@/lib/format";
import { pointsFragment, pointsVertex } from "@/shaders/points";
import { actions, type State } from "@/store/store";
import { Chan, Group } from "@/wasm/forma";
import { POINTS, WasmGeometry } from "../buffers";
import { ISO } from "../rig";
import { type Stage, View } from "../stage";

const PARTICLES = 1600;
const LATTICE = 6;

export class FieldView extends View {
  private root = new Group3();
  private geo: WasmGeometry;
  private points: Points;
  private pointMat: ShaderMaterial;
  private arrows: LineSegments;
  private arrowMat = new LineBasicMaterial({ transparent: true, opacity: 0.55 });
  private box: LineSegments;
  private boxMat = new LineBasicMaterial({ transparent: true, opacity: 0.28 });
  private fluxSphere: LineSegments;
  private fluxSquare: LineSegments;
  private fluxMat = new LineBasicMaterial({ transparent: true, opacity: 0.9 });
  private key = "";
  private arrowKey = "";
  private valid = false;
  private state: State | null = null;
  private dragging = false;

  constructor(stage: Stage) {
    super(stage);
    this.root.visible = false;
    stage.scene.add(this.root);
    this.geo = new WasmGeometry(stage.core, Group.Particles, POINTS, false);
    this.pointMat = new ShaderMaterial({
      vertexShader: pointsVertex,
      fragmentShader: pointsFragment,
      transparent: true,
      depthWrite: false,
      uniforms: { uSize: { value: 6 }, uMax: { value: 1 }, uSlow: { value: new Vector3() }, uFast: { value: new Vector3() }, uOpacity: { value: 0.9 } },
    });
    this.points = new Points(this.geo.geometry, this.pointMat);
    this.points.frustumCulled = false;
    this.points.renderOrder = 4;
    this.arrows = new LineSegments(new BufferGeometry(), this.arrowMat);
    this.arrows.frustumCulled = false;
    this.box = new LineSegments(new EdgesGeometry(new BoxGeometry(2, 2, 2)), this.boxMat);
    // A sphere drawn the drafting way: three great circles and two parallels.
    const ring: number[] = [];
    const circle = (at: (c: number, s: number) => [number, number, number]) => {
      for (let i = 0; i < 72; i++) {
        const a = (i / 72) * Math.PI * 2;
        const b = ((i + 1) / 72) * Math.PI * 2;
        ring.push(...at(Math.cos(a), Math.sin(a)), ...at(Math.cos(b), Math.sin(b)));
      }
    };
    circle((c, s) => [c, s, 0]);
    circle((c, s) => [c, 0, s]);
    circle((c, s) => [0, c, s]);
    const k = Math.SQRT1_2;
    circle((c, s) => [c * k, s * k, k]);
    circle((c, s) => [c * k, s * k, -k]);
    const sphere = new BufferGeometry();
    sphere.setAttribute("position", new BufferAttribute(new Float32Array(ring), 3));
    this.fluxSphere = new LineSegments(sphere, this.fluxMat);
    this.fluxSquare = new LineSegments(new EdgesGeometry(new PlaneGeometry(2, 2, 4, 4)), this.fluxMat);
    this.root.add(this.points, this.arrows, this.box, this.fluxSphere, this.fluxSquare);
    stage.onTheme((t) => {
      this.pointMat.uniforms.uSlow.value.set(...t.ink2);
      this.pointMat.uniforms.uFast.value.set(...t.amber);
      this.arrowMat.color.setRGB(t.ink2[0], t.ink2[1], t.ink2[2], SRGBColorSpace);
      this.boxMat.color.setRGB(t.ink3[0], t.ink3[1], t.ink3[2], SRGBColorSpace);
      this.fluxMat.color.setRGB(t.amber[0], t.amber[1], t.amber[2], SRGBColorSpace);
    });
  }

  enter() {
    this.root.visible = true;
    this.key = "";
    this.arrowKey = "";
    this.pointMat.uniforms.uSize.value = 6 * Math.min(window.devicePixelRatio || 1, 2);
    // Moving particles are the point of this bench, but not for someone who asked for less motion.
    if (reducedMotion()) actions.setUI({ fieldPlaying: false });
  }

  exit() {
    this.root.visible = false;
    this.stage.overlay.clear("field:");
  }

  sync(s: State) {
    this.state = s;
    const f = s.scene.field;
    const core = this.stage.core;
    const key = `${f.fx}|${f.fy}|${f.fz}|${f.half}`;
    if (key !== this.key) {
      this.key = key;
      this.arrowKey = "";
      const r = JSON.parse(core.engine.field_set(f.fx, f.fy, f.fz)) as { ok: boolean };
      this.valid = r.ok;
      if (r.ok) {
        core.engine.field_seed(PARTICLES, f.half, 7);
        // A few steps so the first frame already shows the flow.
        for (let i = 0; i < 8; i++) core.engine.field_step(s.scene.t, 0.02 * f.speed);
        this.geo.sync();
      }
    }
    const usesT = [f.fx, f.fy, f.fz].some((src) => core.parse(src).vars?.includes("t"));
    const arrowKey = `${key}|${usesT ? s.scene.t : 0}`;
    if (this.valid && arrowKey !== this.arrowKey) {
      this.arrowKey = arrowKey;
      this.buildArrows(s);
    }
    this.points.visible = this.arrows.visible = this.valid;
    this.box.scale.setScalar(f.half);

    const c = f.flux.center;
    this.fluxSphere.visible = this.valid && f.flux.kind === "sphere";
    this.fluxSquare.visible = this.valid && f.flux.kind === "square";
    this.fluxSphere.position.set(c[0], c[1], c[2]);
    this.fluxSphere.scale.setScalar(f.flux.size);
    this.fluxSquare.position.set(c[0], c[1], c[2]);
    this.fluxSquare.scale.setScalar(f.flux.size);
    this.syncFluxHandle(s);
  }

  private buildArrows(s: State) {
    const f = s.scene.field;
    const core = this.stage.core;
    const max = core.engine.field_arrows(LATTICE, f.half, s.scene.t);
    this.pointMat.uniforms.uMax.value = max || 1;
    const data = core.f32(Group.Arrows, Chan.Positions);
    const n = data.length / 6;
    const out = new Float32Array(n * 18);
    const cell = (2 * f.half) / (LATTICE - 1);
    const up = new Vector3(0, 0, 1);
    const dir = new Vector3();
    const side = new Vector3();
    for (let i = 0; i < n; i++) {
      const o = i * 6;
      dir.set(data[o + 3], data[o + 4], data[o + 5]);
      const mag = dir.length();
      if (mag < 1e-9 || max <= 0) continue;
      dir.multiplyScalar(1 / mag);
      // Length shows strength, on a square-root scale so weak regions stay readable.
      const len = cell * 0.78 * Math.sqrt(mag / max);
      const tip = new Vector3(data[o], data[o + 1], data[o + 2]).addScaledVector(dir, len / 2);
      const tail = new Vector3(data[o], data[o + 1], data[o + 2]).addScaledVector(dir, -len / 2);
      side.crossVectors(dir, Math.abs(dir.z) > 0.95 ? new Vector3(1, 0, 0) : up).normalize();
      const head = len * 0.28;
      const b1 = tip.clone().addScaledVector(dir, -head).addScaledVector(side, head * 0.5);
      const b2 = tip.clone().addScaledVector(dir, -head).addScaledVector(side, -head * 0.5);
      out.set([tail.x, tail.y, tail.z, tip.x, tip.y, tip.z, tip.x, tip.y, tip.z, b1.x, b1.y, b1.z, tip.x, tip.y, tip.z, b2.x, b2.y, b2.z], i * 18);
    }
    this.arrows.geometry.dispose();
    this.arrows.geometry = new BufferGeometry();
    this.arrows.geometry.setAttribute("position", new BufferAttribute(out, 3));
  }

  private syncFluxHandle(s: State) {
    const overlay = this.stage.overlay;
    const f = s.scene.field;
    const keep = new Set<string>();
    if (this.valid && f.flux.kind !== "none") {
      const c = f.flux.center;
      const el = overlay.ensure("field:flux", () => {
        const b = document.createElement("button");
        b.type = "button";
        b.className = "handle";
        b.dataset.testid = "flux-handle";
        b.setAttribute("aria-label", "Flux surface. Drag to move it, or use the arrow keys.");
        const moveTo = (x: number, y: number, key: string) => {
          const cur = this.state!.scene.field;
          const lim = cur.half;
          const cl = (v: number) => Math.max(-lim, Math.min(lim, Math.round(v * 4) / 4));
          actions.mutate((sc) => ({ ...sc, field: { ...sc.field, flux: { ...sc.field.flux, center: [cl(x), cl(y), sc.field.flux.center[2]] } } }), { label: "Move flux surface", key });
        };
        b.addEventListener("pointerdown", (e) => {
          e.preventDefault();
          e.stopPropagation();
          b.setPointerCapture(e.pointerId);
          this.dragging = true;
        });
        b.addEventListener("pointermove", (e) => {
          if (!this.dragging || !b.hasPointerCapture(e.pointerId)) return;
          const l = this.stage.local(e.clientX, e.clientY);
          const z = this.state!.scene.field.flux.center[2];
          const ray = this.stage.ray(l.x, l.y);
          const t = (z - ray.origin.z) / ray.direction.z;
          if (Number.isFinite(t) && t > 0) moveTo(ray.origin.x + ray.direction.x * t, ray.origin.y + ray.direction.y * t, "drag:flux");
        });
        const end = (e: PointerEvent) => {
          if (b.hasPointerCapture(e.pointerId)) b.releasePointerCapture(e.pointerId);
          this.dragging = false;
          actions.seal();
        };
        b.addEventListener("pointerup", end);
        b.addEventListener("pointercancel", end);
        b.addEventListener("keydown", (e) => {
          const k: Record<string, [number, number]> = { ArrowUp: [0, 0.25], ArrowDown: [0, -0.25], ArrowRight: [0.25, 0], ArrowLeft: [-0.25, 0] };
          const d = k[e.key];
          if (!d) return;
          e.preventDefault();
          const cc = this.state!.scene.field.flux.center;
          moveTo(cc[0] + d[0], cc[1] + d[1], "key:flux");
        });
        return b;
      });
      el.dataset.hot = String(this.dragging);
      keep.add("field:flux");
      overlay.place("field:flux", c[0], c[1], c[2]);

      const core = this.stage.core;
      const flux = f.flux.kind === "sphere" ? core.engine.field_flux_sphere(c[0], c[1], c[2], f.flux.size, s.scene.t) : core.engine.field_flux_square(c[0], c[1], c[2], 0, 0, 1, f.flux.size, s.scene.t);
      const label = overlay.ensure("field:fluxlabel", () => {
        const d = document.createElement("div");
        d.className = "dim";
        d.dataset.testid = "flux-label";
        d.dataset.answer = "";
        return d;
      });
      label.textContent = `flux = ${fixed(Math.abs(flux) < 5e-7 ? 0 : flux)}`;
      keep.add("field:fluxlabel");
      overlay.place("field:fluxlabel", c[0], c[1], c[2] + f.flux.size, 0, -18);
    }
    overlay.prune("field:", keep);
  }

  frame(dt: number, s: State): boolean {
    if (!this.valid || !s.ui.fieldPlaying) return false;
    this.stage.core.engine.field_step(s.scene.t, dt * s.scene.field.speed);
    this.geo.sync();
    return true;
  }

  frameModel(s: State, _iso: boolean, animate: boolean) {
    const half = s.scene.field.half;
    this.stage.rig.to({ ...ISO, target: new Vector3(0, 0, 0), dist: this.stage.fit(half * 8.5) }, animate ? 1.1 : 0);
  }

  dispose() {
    this.geo.dispose();
    this.arrows.geometry.dispose();
    this.stage.scene.remove(this.root);
  }
}
