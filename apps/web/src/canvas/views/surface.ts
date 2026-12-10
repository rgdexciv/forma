// The surface bench: z = f(x, y) as a heat-mapped sheet, with a point that
// rolls downhill by gradient descent.

import gsap from "gsap";
import { DoubleSide, Group as Group3, Mesh, ShaderMaterial, Vector3 } from "three";
import { reducedMotion } from "@/lib/format";
import { heatFragment, heatVertex } from "@/shaders/heat";
import { bus } from "@/store/bus";
import { actions, type State } from "@/store/store";
import { Chan, Group } from "@/wasm/forma";
import { JsRibbon, SCALAR_MESH, WasmGeometry } from "../buffers";
import { ISO } from "../rig";
import { type Stage, type StagePointer, View } from "../stage";
import { mixRGB } from "../theme";

const GRID = 96;

export class SurfaceView extends View {
  private root = new Group3();
  /** Everything that lives on the surface is stretched together along z. */
  private sheet = new Group3();
  private geo: WasmGeometry;
  private mesh: Mesh;
  private mat: ShaderMaterial;
  private path = new JsRibbon();
  private pathMat: ShaderMaterial;
  private pathMesh: Mesh;
  private key = "";
  private pathKey = "";
  private points: Float32Array = new Float32Array(0);
  private ball = { i: 0 };
  private state: State | null = null;
  private valid = false;
  private dragging = false;
  private stats = { z_min: 0, z_max: 1 };

  constructor(stage: Stage) {
    super(stage);
    this.root.visible = false;
    stage.scene.add(this.root);
    this.root.add(this.sheet);
    this.geo = new WasmGeometry(stage.core, Group.Surface, SCALAR_MESH);
    this.mat = new ShaderMaterial({
      vertexShader: heatVertex,
      fragmentShader: heatFragment,
      side: DoubleSide,
      transparent: true,
      uniforms: {
        uCool: { value: new Vector3() },
        uMid: { value: new Vector3() },
        uHot: { value: new Vector3() },
        uInk: { value: new Vector3() },
        uContour: { value: 1 },
        uOpacity: { value: 0.94 },
      },
    });
    stage.onTheme((t) => {
      this.mat.uniforms.uCool.value.set(...mixRGB(t.paper, t.glass, t.dark ? 0.5 : 0.42));
      this.mat.uniforms.uMid.value.set(...t.glass);
      this.mat.uniforms.uHot.value.set(...t.amber);
      this.mat.uniforms.uInk.value.set(...t.ink);
    });
    this.mesh = new Mesh(this.geo.geometry, this.mat);
    this.mesh.frustumCulled = false;
    this.sheet.add(this.mesh);
    this.pathMat = stage.lineMaterial("ink", 3, "ink");
    this.pathMesh = new Mesh(this.path.geometry, this.pathMat);
    this.pathMesh.frustumCulled = false;
    this.pathMesh.renderOrder = 5;
    this.sheet.add(this.pathMesh);
    bus.addEventListener("descend", this.roll);
  }

  enter() {
    this.root.visible = true;
    this.key = "";
    this.pathKey = "";
    this.stage.setGridOpacity(0.55);
  }

  exit() {
    this.root.visible = false;
    gsap.killTweensOf(this.ball);
    this.stage.overlay.clear("surface:");
  }

  sync(s: State) {
    this.state = s;
    const sc = s.scene.surface;
    const core = this.stage.core;
    const usesT = !!core.parse(sc.expr).vars?.includes("t");
    const key = `${sc.expr}|${sc.half}|${usesT ? s.scene.t : 0}`;
    if (key !== this.key) {
      this.key = key;
      this.pathKey = "";
      const set = JSON.parse(core.engine.surface_set(sc.expr)) as { ok: boolean };
      this.valid = set.ok;
      if (set.ok) {
        const stats = JSON.parse(core.engine.surface_mesh(GRID, sc.half, s.scene.t)) as { z_min: number; z_max: number };
        this.geo.sync();
        this.geo.geometry.boundingSphere = null;
        this.stats = stats;
        const span = Math.max(1e-6, stats.z_max - stats.z_min);
        // About a dozen contours, at a round interval.
        const raw = span / 12;
        const pow = 10 ** Math.floor(Math.log10(raw));
        this.mat.uniforms.uContour.value = [1, 2, 5, 10].map((m) => m * pow).find((v) => v >= raw) ?? raw;
      }
    }
    this.mesh.visible = this.valid;
    this.sheet.scale.set(1, 1, sc.zscale);

    const pathKey = `${this.key}|${sc.point?.join(",")}|${sc.rate}`;
    if (pathKey !== this.pathKey) {
      this.pathKey = pathKey;
      gsap.killTweensOf(this.ball);
      if (this.valid && sc.point) {
        core.engine.surface_descend(sc.point[0], sc.point[1], s.scene.t, sc.rate, 400, sc.half);
        this.points = core.f32(Group.Path, Chan.Positions).slice();
        // Lift the trace a hair off the sheet so it never z-fights.
        const lifted = this.points.slice();
        const lift = (0.012 * sc.half) / Math.max(sc.zscale, 1e-6);
        for (let i = 2; i < lifted.length; i += 3) lifted[i] += lift;
        this.path.path(lifted);
      } else {
        this.points = new Float32Array(0);
        this.path.set([]);
      }
      this.ball.i = 0;
      this.pathMat.uniforms.uReveal.value = 1;
    }
    this.pathMesh.visible = this.points.length >= 6;
    this.syncMarkers(s);
    this.stage.renderer.domElement.style.cursor = "";
  }

  /** Play the descent: the trace draws itself and the ball rides its tip. */
  private roll = () => {
    const n = this.points.length / 3;
    if (n < 2) return;
    gsap.killTweensOf(this.ball);
    if (reducedMotion()) {
      this.ball.i = n - 1;
      this.pathMat.uniforms.uReveal.value = 1;
      if (this.state) this.syncMarkers(this.state);
      this.stage.invalidate();
      return;
    }
    this.ball.i = 0;
    gsap.to(this.ball, {
      i: n - 1,
      duration: Math.min(4, 0.8 + n * 0.012),
      ease: "power1.out",
      onUpdate: () => {
        this.pathMat.uniforms.uReveal.value = this.ball.i / (n - 1);
        if (this.state) this.syncMarkers(this.state);
        this.stage.invalidate();
      },
    });
  };

  private syncMarkers(s: State) {
    const overlay = this.stage.overlay;
    const sc = s.scene.surface;
    const keep = new Set<string>();
    if (this.valid && sc.point) {
      const [h] = this.stage.core.engine.surface_probe(sc.point[0], sc.point[1], s.scene.t);
      const el = overlay.ensure("surface:start", () => {
        const b = document.createElement("button");
        b.type = "button";
        b.className = "handle";
        b.dataset.testid = "surface-start";
        b.setAttribute("aria-label", "Starting point. Drag it across the surface, or use the arrow keys.");
        b.addEventListener("pointerdown", (e) => {
          e.preventDefault();
          e.stopPropagation();
          b.setPointerCapture(e.pointerId);
          this.dragging = true;
        });
        b.addEventListener("pointermove", (e) => {
          if (!this.dragging || !b.hasPointerCapture(e.pointerId)) return;
          const l = this.stage.local(e.clientX, e.clientY);
          this.moveTo(this.hit(l.x, l.y), "drag:surface");
        });
        const end = (e: PointerEvent) => {
          if (b.hasPointerCapture(e.pointerId)) b.releasePointerCapture(e.pointerId);
          this.dragging = false;
          actions.seal();
        };
        b.addEventListener("pointerup", end);
        b.addEventListener("pointercancel", end);
        b.addEventListener("keydown", (e) => {
          const k: Record<string, [number, number]> = { ArrowUp: [0, 1], ArrowDown: [0, -1], ArrowRight: [1, 0], ArrowLeft: [-1, 0] };
          const d = k[e.key];
          const p = this.state?.scene.surface.point;
          if (!d || !p) return;
          e.preventDefault();
          const step = this.state!.scene.surface.half / 20;
          this.moveTo([p[0] + d[0] * step, p[1] + d[1] * step], "key:surface");
        });
        return b;
      });
      el.dataset.hot = String(this.dragging);
      keep.add("surface:start");
      overlay.place("surface:start", sc.point[0], sc.point[1], (Number.isFinite(h) ? h : 0) * sc.zscale);

      const n = this.points.length / 3;
      if (n >= 2 && this.ball.i > 0) {
        const i = Math.min(n - 1, Math.floor(this.ball.i));
        const j = Math.min(n - 1, i + 1);
        const f = this.ball.i - i;
        const at = (k: number, axis: number) => this.points[k * 3 + axis];
        overlay.ensure("surface:ball", () => {
          const d = document.createElement("div");
          d.style.cssText = "width:14px;height:14px;border-radius:50%;background:var(--amber);box-shadow:0 0 0 2px var(--paper),0 2px 6px rgba(0,0,0,.3)";
          return d;
        });
        keep.add("surface:ball");
        overlay.place("surface:ball", at(i, 0) + (at(j, 0) - at(i, 0)) * f, at(i, 1) + (at(j, 1) - at(i, 1)) * f, (at(i, 2) + (at(j, 2) - at(i, 2)) * f) * sc.zscale);
      }
    }
    overlay.prune("surface:", keep);
  }

  /** Surface point under a canvas position, as (x, y). */
  private hit(x: number, y: number): [number, number] | null {
    const ray = this.stage.ray(x, y);
    this.stage.raycaster.set(ray.origin, ray.direction);
    const hit = this.stage.raycaster.intersectObject(this.mesh, false)[0];
    return hit ? [hit.point.x, hit.point.y] : null;
  }

  private moveTo(p: [number, number] | null, key: string) {
    const half = this.state?.scene.surface.half ?? 4;
    if (!p) return;
    const c = (v: number) => Math.max(-half, Math.min(half, v));
    actions.mutate((sc) => ({ ...sc, surface: { ...sc.surface, point: [c(p[0]), c(p[1])] } }), { label: "Move start point", key });
  }

  pointerDown(p: StagePointer, s: State): boolean {
    if (p.event.button !== 0 || s.ui.tool !== "select" || !this.valid) return false;
    const at = this.hit(p.x, p.y);
    if (!at) return false;
    this.moveTo(at, "");
    return true;
  }

  frameModel(s: State, _iso: boolean, animate: boolean) {
    const { half, zscale } = s.scene.surface;
    const lo = this.stats.z_min * zscale;
    const hi = this.stats.z_max * zscale;
    // Fit the taller of the footprint and the rise.
    const span = Math.max(2 * half, hi - lo);
    this.stage.rig.to({ ...ISO, target: new Vector3(0, 0, (lo + hi) / 2), dist: this.stage.fit(span * 3.3 + 4) }, animate ? 1.1 : 0);
  }

  dispose() {
    bus.removeEventListener("descend", this.roll);
    this.geo.dispose();
    this.path.dispose();
    this.stage.scene.remove(this.root);
  }
}
