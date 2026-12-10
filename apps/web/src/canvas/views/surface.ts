// The surface bench: z = f(x, y) as a heat-mapped sheet standing over its own
// map, with axes, a tangent plane, and a point that rolls downhill by gradient
// descent.

import gsap from "gsap";
import { BufferAttribute, BufferGeometry, DoubleSide, Group as Group3, Mesh, MeshBasicMaterial, ShaderMaterial, SRGBColorSpace, Vector3 } from "three";
import { reducedMotion, short } from "@/lib/format";
import { heatFragment, heatVertex } from "@/shaders/heat";
import { bus } from "@/store/bus";
import { actions, type State } from "@/store/store";
import { Chan, Group } from "@/wasm/forma";
import { JsRibbon, SCALAR_MESH, WasmGeometry } from "../buffers";
import { ISO } from "../rig";
import { type Stage, type StagePointer, View } from "../stage";
import { slopeRamp } from "../theme";

const GRID = 96;

/** A round step that splits `span` into about `n` parts. */
function niceStep(span: number, n: number) {
  const raw = Math.max(span, 1e-9) / n;
  const pow = 10 ** Math.floor(Math.log10(raw));
  return ([1, 2, 5, 10].find((m) => m * pow >= raw * 0.999) ?? 10) * pow;
}

export class SurfaceView extends View {
  private root = new Group3();
  /** Everything that lives on the surface is stretched together along z. */
  private sheet = new Group3();
  private geo: WasmGeometry;
  private mesh: Mesh;
  private mat: ShaderMaterial;
  private floorMat: ShaderMaterial;
  private floorMesh: Mesh;
  private frameLines = new JsRibbon();
  private frameMesh: Mesh;
  private tangentGeo = new BufferGeometry();
  private tangentMesh: Mesh;
  private tangentLine = new JsRibbon();
  private tangentLineMesh: Mesh;
  private gradient = new JsRibbon();
  private gradientMesh: Mesh;
  private floorZ = 0;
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
    const heat = (flat: boolean) =>
      new ShaderMaterial({
        vertexShader: heatVertex,
        fragmentShader: heatFragment,
        side: DoubleSide,
        transparent: true,
        depthWrite: !flat,
        uniforms: {
          uRamp: { value: slopeRamp().map((c) => new Vector3(...c)) },
          uInk: { value: new Vector3() },
          uContour: { value: 1 },
          uMesh: { value: 0 },
          uLines: { value: 1 },
          uOpacity: { value: 1 },
          uFlat: { value: flat ? 1 : 0 },
          uFloor: { value: 0 },
          uHalf: { value: 1 },
        },
      });
    this.mat = heat(false);
    this.floorMat = heat(true);
    stage.onTheme((t) => {
      // Contours are ink on the sheet in both themes: the ramp never gets darker than they are.
      this.mat.uniforms.uInk.value.set(0.04, 0.07, 0.14);
      this.floorMat.uniforms.uInk.value.set(...(t.dark ? t.vignette : t.ink));
      this.floorMat.uniforms.uOpacity.value = t.dark ? 0.5 : 0.42;
    });
    this.mesh = new Mesh(this.geo.geometry, this.mat);
    this.mesh.frustumCulled = false;
    this.sheet.add(this.mesh);
    this.floorMesh = new Mesh(this.geo.geometry, this.floorMat);
    this.floorMesh.frustumCulled = false;
    this.floorMesh.renderOrder = -5;
    this.root.add(this.floorMesh);
    this.frameMesh = new Mesh(this.frameLines.geometry, stage.lineMaterial("ink2", 1.1, "plain", { depth: "front", opacity: 0.75 }));
    this.frameMesh.renderOrder = -4;

    this.tangentGeo.setAttribute("position", new BufferAttribute(new Float32Array(12), 3));
    this.tangentGeo.setIndex([0, 1, 2, 0, 2, 3]);
    const plane = new MeshBasicMaterial({ transparent: true, opacity: 0.26, side: DoubleSide, depthWrite: false });
    stage.onTheme((t) => plane.color.setRGB(t.amber[0], t.amber[1], t.amber[2], SRGBColorSpace));
    this.tangentMesh = new Mesh(this.tangentGeo, plane);
    this.tangentLineMesh = new Mesh(this.tangentLine.geometry, stage.lineMaterial("amber", 1.5));
    this.gradientMesh = new Mesh(this.gradient.geometry, stage.lineMaterial("amber", 3.2));
    [this.tangentMesh, this.tangentLineMesh, this.gradientMesh].forEach((m, i) => (m.renderOrder = 6 + i));
    for (const m of [this.frameMesh, this.tangentMesh, this.tangentLineMesh, this.gradientMesh]) {
      m.frustumCulled = false;
      this.root.add(m);
    }
    this.pathMat = stage.lineMaterial("pool", 3.5, "ink");
    stage.onTheme(() => this.pathMat.uniforms.uColor.value.set(1, 1, 1));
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
    this.stage.setGridOpacity(0.6);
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
    const on = s.ui.layers;
    this.mat.uniforms.uLines.value = on.contours ? 1 : 0;
    this.mat.uniforms.uMesh.value = on.mesh ? niceStep(2 * sc.half, 18) : 0;
    this.floorMat.uniforms.uContour.value = this.mat.uniforms.uContour.value;
    this.floorMat.uniforms.uLines.value = on.contours ? 1 : 0;
    this.floorMat.uniforms.uHalf.value = sc.half;
    this.floorZ = this.stats.z_min * sc.zscale - 0.24 * sc.half;
    this.floorMat.uniforms.uFloor.value = this.floorZ;
    this.floorMesh.visible = this.valid && on.floor;
    this.stage.setGridHeight(this.floorZ - 0.002 * sc.half);
    this.syncFrame(s);
    this.syncTangent(s);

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

  /** The box the plot stands in: a square on the floor, a post for height, and their numbers. */
  private syncFrame(s: State) {
    const { half: h, zscale } = s.scene.surface;
    const overlay = this.stage.overlay;
    const keep = new Set<string>();
    this.frameMesh.visible = this.valid;
    if (this.valid) {
      const f = this.floorZ;
      const top = this.stats.z_max * zscale;
      const tick = h * 0.035;
      const lines = [-h, -h, f, h, -h, f, h, -h, f, h, h, f, h, h, f, -h, h, f, -h, h, f, -h, -h, f, -h, -h, f, -h, -h, top];
      const label = (id: string, text: string, x: number, y: number, z: number, dx: number, dy: number, name = false) => {
        const key = `surface:axis:${id}`;
        const el = overlay.ensure(key, () => {
          const d = document.createElement("div");
          d.className = "tick";
          d.setAttribute("aria-hidden", "true");
          return d;
        });
        el.textContent = text;
        el.dataset.name = String(name);
        keep.add(key);
        overlay.place(key, x, y, z, dx, dy);
      };
      const step = niceStep(2 * h, 5);
      for (let v = -Math.floor(h / step + 1e-9) * step, i = 0; v <= h + 1e-9 && i < 24; v += step, i++) {
        lines.push(v, -h, f, v, -h - tick, f, h, v, f, h + tick, v, f);
        label(`x${i}`, short(v), v, -h - tick * 2.6, f, 0, 4);
        label(`y${i}`, short(v), h + tick * 2.6, v, f, 6, 4);
      }
      label("xn", "x", 0, -h - tick * 7, f, 0, 8, true);
      label("yn", "y", h + tick * 7, 0, f, 8, 8, true);
      const zs = niceStep(Math.max(1e-6, this.stats.z_max - this.stats.z_min), 4);
      for (let v = Math.ceil(this.stats.z_min / zs - 1e-9) * zs, i = 0; v <= this.stats.z_max + 1e-9 && i < 12; v += zs, i++) {
        lines.push(-h, -h, v * zscale, -h - tick, -h, v * zscale);
        label(`z${i}`, short(v), -h, -h, v * zscale, -20, 0);
      }
      label("zn", "z", -h, -h, top, 0, -16, true);
      this.frameLines.set(lines);
    }
    overlay.prune("surface:axis:", keep);
  }

  /** The plane that touches the surface at the start point, and the uphill arrow lying in it. */
  private syncTangent(s: State) {
    const sc = s.scene.surface;
    const show = this.valid && !!sc.point && s.ui.layers.tangent;
    this.tangentMesh.visible = this.tangentLineMesh.visible = this.gradientMesh.visible = show;
    if (!show || !sc.point) return;
    const [x, y] = sc.point;
    const [z, gx, gy] = this.stage.core.engine.surface_probe(x, y, s.scene.t);
    // On steep ground a wide plane would tower over the plot: shrink it with the slope.
    const k = (sc.half * 0.42) / (1 + Math.hypot(gx, gy) * sc.zscale * 0.35);
    const at = (dx: number, dy: number): [number, number, number] => [x + dx, y + dy, (z + gx * dx + gy * dy) * sc.zscale];
    const q = [at(-k, -k), at(k, -k), at(k, k), at(-k, k)];
    const pos = this.tangentGeo.getAttribute("position") as BufferAttribute;
    (pos.array as Float32Array).set(q.flat());
    pos.needsUpdate = true;
    this.tangentLine.path(q.flat(), true);
    const g = Math.hypot(gx, gy);
    if (g < 1e-6) {
      this.gradientMesh.visible = false;
      return;
    }
    const [ux, uy] = [gx / g, gy / g];
    const len = k * 0.95;
    const a = at(0, 0);
    const b = at(ux * len, uy * len);
    const wing = (side: number) => at(ux * len * 0.78 - uy * len * 0.1 * side, uy * len * 0.78 + ux * len * 0.1 * side);
    this.gradient.set([...a, ...b, ...b, ...wing(1), ...b, ...wing(-1)]);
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
          d.className = "ball";
          return d;
        });
        keep.add("surface:ball");
        overlay.place("surface:ball", at(i, 0) + (at(j, 0) - at(i, 0)) * f, at(i, 1) + (at(j, 1) - at(i, 1)) * f, (at(i, 2) + (at(j, 2) - at(i, 2)) * f) * sc.zscale);
      }
    }
    for (const id of ["surface:start", "surface:ball"]) if (!keep.has(id)) overlay.clear(id);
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
    const lo = this.floorZ;
    const hi = this.stats.z_max * zscale;
    // Fit the taller of the footprint and the rise.
    const span = Math.max(2.1 * half, hi - lo);
    this.stage.rig.to({ az: ISO.az, polar: 1.08, target: new Vector3(0, 0, lo + (hi - lo) * 0.46), dist: this.stage.fit(span * 2.75 + 4) }, animate ? 1.1 : 0);
  }

  dispose() {
    bus.removeEventListener("descend", this.roll);
    this.geo.dispose();
    this.path.dispose();
    this.frameLines.dispose();
    this.tangentLine.dispose();
    this.gradient.dispose();
    this.tangentGeo.dispose();
    this.stage.scene.remove(this.root);
  }
}
