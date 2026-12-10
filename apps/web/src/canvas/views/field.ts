// The field bench: a 3D vector field shown as a lattice of darts and as comets
// carried by RK4 integration, with a surface that measures flux.

import {
  AdditiveBlending,
  BoxGeometry,
  BufferAttribute,
  BufferGeometry,
  DataTexture,
  DoubleSide,
  EdgesGeometry,
  FloatType,
  Group as Group3,
  InstancedBufferAttribute,
  InstancedBufferGeometry,
  InstancedMesh,
  LatheGeometry,
  LineBasicMaterial,
  LineSegments,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  NormalBlending,
  PlaneGeometry,
  Quaternion,
  RGBAFormat,
  ShaderMaterial,
  SphereGeometry,
  SRGBColorSpace,
  Vector2,
  Vector3,
} from "three";
import { fixed, reducedMotion } from "@/lib/format";
import { dartFragment, dartVertex, trailFragment, trailVertex } from "@/shaders/flow";
import { actions, type State } from "@/store/store";
import { Chan, Group } from "@/wasm/forma";
import { ISO } from "../rig";
import { type Stage, View } from "../stage";

const PARTICLES = 900;
const LATTICE = 6;
/** Moments of history kept per particle: the length of its tail. */
const ROWS = 20;

export class FieldView extends View {
  private root = new Group3();
  private past = new Float32Array(PARTICLES * ROWS * 4);
  private pastTex: DataTexture;
  private head = 0;
  private beat = 0;
  private trails: Mesh;
  private trailMat: ShaderMaterial;
  private darts: InstancedMesh;
  private dartMat: ShaderMaterial;
  private dartMag: InstancedBufferAttribute;
  private shell: Mesh;
  private pane: Mesh;
  private box: LineSegments;
  private boxMat = new LineBasicMaterial({ transparent: true, opacity: 0.28 });
  private fluxSphere: LineSegments;
  private fluxSquare: LineSegments;
  private fluxMat = new LineBasicMaterial({ transparent: true, opacity: 0.6 });
  private key = "";
  private arrowKey = "";
  private valid = false;
  private state: State | null = null;
  private dragging = false;

  constructor(stage: Stage) {
    super(stage);
    this.root.visible = false;
    stage.scene.add(this.root);
    this.pastTex = new DataTexture(this.past, PARTICLES, ROWS, RGBAFormat, FloatType);
    const ribbon = new InstancedBufferGeometry();
    const corner = new Float32Array(ROWS * 6);
    const index: number[] = [];
    for (let r = 0; r < ROWS; r++) {
      corner.set([r, -1, 0, r, 1, 0], r * 6);
      if (r) index.push(r * 2 - 2, r * 2 - 1, r * 2, r * 2, r * 2 - 1, r * 2 + 1);
    }
    ribbon.setAttribute("position", new BufferAttribute(corner, 3));
    ribbon.setIndex(index);
    ribbon.instanceCount = PARTICLES;
    this.trailMat = new ShaderMaterial({
      vertexShader: trailVertex,
      fragmentShader: trailFragment,
      transparent: true,
      depthWrite: false,
      side: DoubleSide,
      uniforms: {
        uTrail: { value: this.pastTex },
        uHead: { value: 0 },
        uRows: { value: ROWS },
        uMax: { value: 1 },
        uWidth: { value: 4.5 },
        uResolution: stage.resolution,
        uSlow: { value: new Vector3() },
        uFast: { value: new Vector3() },
        uOpacity: { value: 0.95 },
      },
    });
    this.trails = new Mesh(ribbon, this.trailMat);
    this.trails.frustumCulled = false;
    this.trails.renderOrder = 4;

    // A dart, turned on a lathe: thin shaft, wider head, one unit long.
    const dart = new LatheGeometry([new Vector2(0, -0.5), new Vector2(0.022, -0.5), new Vector2(0.03, 0.14), new Vector2(0.1, 0.12), new Vector2(0, 0.5)], 14);
    const lattice = LATTICE ** 3;
    this.dartMag = new InstancedBufferAttribute(new Float32Array(lattice), 1);
    dart.setAttribute("aMag", this.dartMag);
    this.dartMat = new ShaderMaterial({
      vertexShader: dartVertex,
      fragmentShader: dartFragment,
      transparent: true,
      uniforms: { uSlow: { value: new Vector3() }, uFast: { value: new Vector3() }, uOpacity: { value: 0.9 } },
    });
    this.darts = new InstancedMesh(dart, this.dartMat, lattice);
    this.darts.frustumCulled = false;
    this.darts.renderOrder = 2;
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
    this.fluxSquare = new LineSegments(new EdgesGeometry(new PlaneGeometry(2, 2)), this.fluxMat);
    this.shell = new Mesh(new SphereGeometry(1, 64, 40), stage.shellMaterial("amber", 0.55));
    const paneMat = new MeshBasicMaterial({ transparent: true, opacity: 0.2, side: DoubleSide, depthWrite: false });
    this.pane = new Mesh(new PlaneGeometry(2, 2), paneMat);
    this.shell.renderOrder = this.pane.renderOrder = 5;
    this.root.add(this.trails, this.darts, this.box, this.shell, this.pane, this.fluxSphere, this.fluxSquare);
    stage.onTheme((t) => {
      this.trailMat.uniforms.uSlow.value.set(...t.tension);
      this.trailMat.uniforms.uFast.value.set(...(t.dark ? ([1, 0.72, 0.26] as const) : ([0.87, 0.46, 0.02] as const)));
      // Light adds up in the dark; ink covers on paper.
      this.trailMat.blending = t.dark ? AdditiveBlending : NormalBlending;
      this.trailMat.uniforms.uOpacity.value = t.dark ? 0.5 : 0.9;
      this.trailMat.uniforms.uWidth.value = t.dark ? 3.6 : 4.2;
      this.dartMat.uniforms.uSlow.value.set(...(t.dark ? t.ink3 : t.ink2));
      this.dartMat.uniforms.uFast.value.set(...t.ink);
      paneMat.color.setRGB(t.amber[0], t.amber[1], t.amber[2], SRGBColorSpace);
      this.boxMat.color.setRGB(t.ink3[0], t.ink3[1], t.ink3[2], SRGBColorSpace);
      this.fluxMat.color.setRGB(t.amber[0], t.amber[1], t.amber[2], SRGBColorSpace);
    });
  }

  enter() {
    this.root.visible = true;
    this.key = "";
    this.arrowKey = "";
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
        this.record(true, true);
        // Run ahead so the first frame already shows full tails.
        for (let i = 0; i < ROWS * 2; i++) {
          core.engine.field_step(s.scene.t, 0.016 * f.speed);
          this.record(i % 2 === 0);
        }
      }
    }
    const usesT = [f.fx, f.fy, f.fz].some((src) => core.parse(src).vars?.includes("t"));
    const arrowKey = `${key}|${usesT ? s.scene.t : 0}`;
    if (this.valid && arrowKey !== this.arrowKey) {
      this.arrowKey = arrowKey;
      this.buildArrows(s);
    }
    this.trails.visible = this.valid && s.ui.layers.flow;
    this.darts.visible = this.valid && s.ui.layers.darts;
    this.box.scale.setScalar(f.half);

    const c = f.flux.center;
    this.fluxSphere.visible = this.shell.visible = this.valid && f.flux.kind === "sphere";
    this.fluxSquare.visible = this.pane.visible = this.valid && f.flux.kind === "square";
    for (const o of [this.fluxSphere, this.shell, this.fluxSquare, this.pane]) {
      o.position.set(c[0], c[1], c[2]);
      o.scale.setScalar(f.flux.size);
    }
    this.syncFluxHandle(s);
  }

  /** Copy the particles' positions into the newest row of their history. */
  private record(advance: boolean, reset = false) {
    const core = this.stage.core;
    const p = core.f32(Group.Particles, Chan.Positions);
    const speed = core.f32(Group.Particles, Chan.Scalars);
    const past = this.past;
    const last = this.head;
    if (advance) this.head = (this.head + 1) % ROWS;
    const jump = (this.state!.scene.field.half * 0.4) ** 2;
    const n = Math.min(PARTICLES, p.length / 3);
    for (let i = 0; i < n; i++) {
      const x = p[i * 3];
      const y = p[i * 3 + 1];
      const z = p[i * 3 + 2];
      const o = (last * PARTICLES + i) * 4;
      // A particle that left the box starts again elsewhere: its tail must not follow it across.
      const fresh = reset || (past[o] - x) ** 2 + (past[o + 1] - y) ** 2 + (past[o + 2] - z) ** 2 > jump;
      const to = fresh ? ROWS - 1 : this.head;
      for (let r = fresh ? 0 : this.head; r <= to; r++) {
        const k = (r * PARTICLES + i) * 4;
        past[k] = x;
        past[k + 1] = y;
        past[k + 2] = z;
        past[k + 3] = speed[i];
      }
    }
    this.trailMat.uniforms.uHead.value = this.head;
    this.pastTex.needsUpdate = true;
  }

  private buildArrows(s: State) {
    const f = s.scene.field;
    const core = this.stage.core;
    const max = core.engine.field_arrows(LATTICE, f.half, s.scene.t);
    this.trailMat.uniforms.uMax.value = max || 1;
    const data = core.f32(Group.Arrows, Chan.Positions);
    const n = data.length / 6;
    const cell = (2 * f.half) / (LATTICE - 1);
    const along = new Vector3(0, 1, 0);
    const dir = new Vector3();
    const at = new Vector3();
    const turn = new Quaternion();
    const size = new Vector3();
    const m = new Matrix4();
    let count = 0;
    for (let i = 0; i < n && i < LATTICE ** 3; i++) {
      const o = i * 6;
      dir.set(data[o + 3], data[o + 4], data[o + 5]);
      const mag = dir.length();
      if (mag < 1e-9 || max <= 0) continue;
      // Length shows strength, on a square-root scale so weak regions stay readable.
      const part = Math.sqrt(mag / max);
      turn.setFromUnitVectors(along, dir.multiplyScalar(1 / mag));
      m.compose(at.set(data[o], data[o + 1], data[o + 2]), turn, size.set(cell * 0.5, cell * 0.62 * part, cell * 0.5));
      this.darts.setMatrixAt(count, m);
      (this.dartMag.array as Float32Array)[count] = part;
      count++;
    }
    this.darts.count = count;
    this.darts.instanceMatrix.needsUpdate = true;
    this.dartMag.needsUpdate = true;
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
    if (!s.ui.layers.flow) return false;
    this.stage.core.engine.field_step(s.scene.t, dt * s.scene.field.speed);
    this.record(this.beat++ % 2 === 0);
    return true;
  }

  frameModel(s: State, _iso: boolean, animate: boolean) {
    const half = s.scene.field.half;
    this.stage.rig.to({ ...ISO, target: new Vector3(0, 0, 0), dist: this.stage.fit(half * 7.4) }, animate ? 1.1 : 0);
  }

  dispose() {
    this.pastTex.dispose();
    this.trails.geometry.dispose();
    this.darts.geometry.dispose();
    this.darts.dispose();
    this.stage.scene.remove(this.root);
  }
}
