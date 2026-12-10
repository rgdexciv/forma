// The stage owns the renderer, the camera rig, the drafting grid and the
// overlay, and hands pointer input to whichever bench view is active.

import { DoubleSide, Mesh, PlaneGeometry, Plane, Ray, Raycaster, Scene as ThreeScene, ShaderMaterial, Vector2, Vector3, WebGLRenderer, type Material } from "three";
import { gridFragment, gridVertex } from "@/shaders/grid";
import { glassFragment, glassVertex } from "@/shaders/glass";
import { lineFragment, lineVertex } from "@/shaders/line";
import { useStore, type State } from "@/store/store";
import type { Mode } from "@/store/scene";
import type { Core } from "@/wasm/forma";
import { WasmGeometry } from "./buffers";
import { Overlay } from "./overlay";
import { Rig } from "./rig";
import { readTheme, type RGB, type Theme } from "./theme";

export interface StagePointer {
  /** CSS pixels relative to the canvas. */
  x: number;
  y: number;
  ray: Ray;
  /** Where the ray meets the drafting plane z = 0, if it does. */
  ground: Vector3 | null;
  event: PointerEvent;
}

/** A bench: one way of looking at and editing the scene. */
export abstract class View {
  constructor(protected stage: Stage) {}
  abstract enter(s: State): void;
  abstract exit(): void;
  abstract sync(s: State, prev: State | null): void;
  /** Called every frame. Return true to keep rendering. */
  frame?(dt: number, s: State): boolean;
  /** Called just before each render, after the camera has settled. */
  beforeRender?(s: State): void;
  /** Return true to take the gesture; false lets the camera orbit. */
  pointerDown?(p: StagePointer, s: State): boolean;
  pointerMove?(p: StagePointer, s: State): void;
  pointerUp?(p: StagePointer, s: State): void;
  hover?(p: StagePointer, s: State): void;
  cancel?(): void;
  /** Aim the camera at the model. */
  abstract frameModel(s: State, iso: boolean, animate: boolean): void;
  abstract dispose(): void;
}

export type LineMode = "plain" | "ink" | "heat";
export type ThemeKey = Exclude<keyof Theme, "dark">;

const vec3 = (c: RGB) => new Vector3(c[0], c[1], c[2]);

export class Stage {
  readonly renderer: WebGLRenderer;
  readonly scene = new ThreeScene();
  readonly rig: Rig;
  readonly overlay: Overlay;
  readonly raycaster = new Raycaster();
  readonly resolution = { value: new Vector2(1, 1) };
  theme: Theme;
  width = 1;
  height = 1;

  private grid: Mesh;
  private gridMat: ShaderMaterial;
  private views = new Map<Mode, View>();
  private active: View | null = null;
  private activeMode: Mode | null = null;
  private dirty = true;
  private raf = 0;
  private last = 0;
  private lastBuffer: ArrayBuffer | null = null;
  private themed: ((t: Theme) => void)[] = [];
  private pointers = new Map<number, { x: number; y: number }>();
  private gesture: "view" | "orbit" | "pan" | "touch" | null = null;
  private pinch = { dist: 0, x: 0, y: 0 };
  private prev: State | null = null;
  private unsubscribe: () => void;
  private observer: ResizeObserver;
  private ground = new Plane(new Vector3(0, 0, 1), 0);
  /** Pixels of the canvas covered by chrome on each side. */
  private insets = { right: 0, bottom: 0, top: 0 };
  private tmp = new Vector3();

  constructor(
    private host: HTMLElement,
    readonly core: Core,
    tetherPath: SVGPathElement | null,
  ) {
    this.renderer = new WebGLRenderer({ antialias: true, alpha: true, powerPreference: "high-performance" });
    this.renderer.setClearColor(0x000000, 0);
    this.renderer.domElement.style.cssText = "position:absolute;inset:0;width:100%;height:100%;display:block;touch-action:none;outline:none";
    this.renderer.domElement.setAttribute("aria-label", "Drawing canvas");
    this.renderer.domElement.setAttribute("role", "img");
    host.appendChild(this.renderer.domElement);
    this.overlay = new Overlay(host, tetherPath);
    this.theme = readTheme();
    this.rig = new Rig(() => this.invalidate());

    this.gridMat = new ShaderMaterial({
      vertexShader: gridVertex,
      fragmentShader: gridFragment,
      transparent: true,
      depthWrite: false,
      side: DoubleSide,
      uniforms: {
        uColor: { value: new Vector3() },
        uAxisColor: { value: new Vector3() },
        uFocus: { value: new Vector3() },
        uWpp: { value: 0.02 },
        uFade: { value: 80 },
        uMinor: { value: 0.16 },
        uMajor: { value: 0.34 },
        uOpacity: { value: 1 },
      },
    });
    this.onTheme((t) => {
      this.gridMat.uniforms.uColor.value.set(...t.ink3);
      this.gridMat.uniforms.uAxisColor.value.set(...t.ink2);
      this.gridMat.uniforms.uMinor.value = t.dark ? 0.2 : 0.17;
      this.gridMat.uniforms.uMajor.value = t.dark ? 0.4 : 0.36;
    });
    this.grid = new Mesh(new PlaneGeometry(6000, 6000), this.gridMat);
    this.grid.renderOrder = -10;
    this.grid.frustumCulled = false;
    this.scene.add(this.grid);

    const el = this.renderer.domElement;
    el.addEventListener("pointerdown", this.onDown);
    el.addEventListener("pointermove", this.onMove);
    el.addEventListener("pointerup", this.onUp);
    el.addEventListener("pointercancel", this.onUp);
    el.addEventListener("wheel", this.onWheel, { passive: false });
    el.addEventListener("contextmenu", (e) => e.preventDefault());

    this.observer = new ResizeObserver(() => this.resize());
    this.observer.observe(host);
    this.resize();

    this.unsubscribe = useStore.subscribe((s) => this.onState(s));
    this.raf = requestAnimationFrame(this.tick);
  }

  // ------------------------------------------------------------ plumbing --

  register(mode: Mode, view: View) {
    this.views.set(mode, view);
  }

  /** Run `apply` now and again whenever the theme changes. */
  onTheme(apply: (t: Theme) => void) {
    this.themed.push(apply);
    apply(this.theme);
  }

  refreshTheme() {
    this.theme = readTheme();
    for (const f of this.themed) f(this.theme);
    this.invalidate();
  }

  invalidate() {
    this.dirty = true;
  }

  /** A constant-width line material in one of the theme's colours. */
  lineMaterial(color: ThemeKey, width: number, mode: LineMode = "plain", opts: { opacity?: number; depthTest?: boolean; dash?: number } = {}): ShaderMaterial {
    const m = new ShaderMaterial({
      vertexShader: lineVertex,
      fragmentShader: lineFragment,
      transparent: true,
      depthWrite: false,
      depthTest: opts.depthTest ?? false,
      side: DoubleSide,
      uniforms: {
        uResolution: this.resolution,
        uWidth: { value: width },
        uMode: { value: mode === "plain" ? 0 : mode === "ink" ? 1 : 2 },
        uReveal: { value: 1 },
        uDash: { value: opts.dash ?? 0 },
        uOpacity: { value: opts.opacity ?? 1 },
        uColor: { value: new Vector3() },
        uTension: { value: new Vector3() },
        uCompression: { value: new Vector3() },
        uNeutral: { value: new Vector3() },
      },
    });
    this.onTheme((t) => {
      m.uniforms.uColor.value.set(...t[color]);
      m.uniforms.uTension.value.set(...t.tension);
      m.uniforms.uCompression.value.set(...t.compression);
      m.uniforms.uNeutral.value.set(...t.ink3);
    });
    return m;
  }

  /** The translucent solid material. Draw the back pass first, then the front. */
  glassMaterial(back: boolean, opacity = 0.22): ShaderMaterial {
    const m = new ShaderMaterial({
      vertexShader: glassVertex,
      fragmentShader: glassFragment,
      transparent: true,
      depthWrite: false,
      side: back ? 1 : 0, // BackSide : FrontSide
      uniforms: {
        uTint: { value: new Vector3() },
        uRim: { value: new Vector3() },
        uGlow: { value: new Vector3() },
        uOpacity: { value: opacity },
        uSelect: { value: 0 },
        uBack: { value: back ? 1 : 0 },
      },
    });
    this.onTheme((t) => {
      m.uniforms.uTint.value.set(...t.glass);
      m.uniforms.uRim.value.copy(vec3(t.dark ? [0.86, 0.92, 1] : [1, 1, 1]));
      m.uniforms.uGlow.value.set(...t.amber);
    });
    return m;
  }

  /**
   * Tell the stage how much of the canvas the panels cover. The camera's
   * optical centre moves to the middle of what is left, so models sit in
   * the open area instead of under the inspector.
   */
  setInsets(right: number, bottom: number, top: number) {
    if (right === this.insets.right && bottom === this.insets.bottom && top === this.insets.top) return;
    this.insets = { right, bottom, top };
    this.applyViewOffset();
  }

  private applyViewOffset() {
    const { right, bottom, top } = this.insets;
    const cam = this.rig.camera;
    if (right || bottom || top) cam.setViewOffset(this.width, this.height, right / 2, (bottom - top) / 2, this.width, this.height);
    else cam.clearViewOffset();
    this.invalidate();
  }

  /** Scale a framing distance so the model fits the open area, not the whole window. */
  fit(dist: number): number {
    const freeW = Math.max(120, this.width - this.insets.right);
    const freeH = Math.max(120, this.height - this.insets.bottom - this.insets.top);
    return dist * Math.max(1, (0.45 * this.height) / (0.6 * freeH), (0.45 * this.height) / (0.7 * freeW));
  }

  /** Lay the drafting grid on the ground (XY) or stand it up (XZ) for elevations. */
  setGridPlane(plane: "xy" | "xz") {
    this.grid.rotation.set(plane === "xz" ? Math.PI / 2 : 0, 0, 0);
    this.invalidate();
  }

  setGridOpacity(v: number) {
    this.gridMat.uniforms.uOpacity.value = v;
    this.invalidate();
  }

  // ------------------------------------------------------------ geometry --

  /** World point to CSS pixels inside the canvas. */
  project = (v: Vector3): { x: number; y: number; behind: boolean } => {
    this.tmp.copy(v).project(this.rig.camera);
    return { x: (this.tmp.x * 0.5 + 0.5) * this.width, y: (-this.tmp.y * 0.5 + 0.5) * this.height, behind: this.tmp.z > 1 };
  };

  ray(x: number, y: number): Ray {
    this.raycaster.setFromCamera(new Vector2((x / this.width) * 2 - 1, -(y / this.height) * 2 + 1), this.rig.camera);
    return this.raycaster.ray.clone();
  }

  onPlane(ray: Ray, plane: Plane): Vector3 | null {
    return ray.intersectPlane(plane, new Vector3());
  }

  /** World units per CSS pixel at the camera target. */
  get wpp() {
    return this.rig.wpp(this.height);
  }

  private pointer(e: PointerEvent): StagePointer {
    const r = this.renderer.domElement.getBoundingClientRect();
    const x = e.clientX - r.left;
    const y = e.clientY - r.top;
    const ray = this.ray(x, y);
    return { x, y, ray, ground: this.onPlane(ray, this.ground), event: e };
  }

  /** Canvas-relative position of a client point (for handles in the overlay). */
  local(clientX: number, clientY: number) {
    const r = this.renderer.domElement.getBoundingClientRect();
    return { x: clientX - r.left, y: clientY - r.top };
  }

  // --------------------------------------------------------------- state --

  private onState(s: State) {
    if (!s.ready) return;
    if (s.scene.mode !== this.activeMode) {
      this.active?.cancel?.();
      this.active?.exit();
      this.activeMode = s.scene.mode;
      this.active = this.views.get(s.scene.mode) ?? null;
      this.setGridPlane("xy");
      this.setGridOpacity(1);
      this.overlay.tether = null;
      this.active?.enter(s);
      this.active?.sync(s, null);
      this.active?.frameModel(s, s.ui.frameIso, false);
    } else {
      if (this.prev && s.ui.theme !== this.prev.ui.theme) this.refreshTheme();
      this.active?.sync(s, this.prev);
      if (this.prev && s.ui.frameRev !== this.prev.ui.frameRev) this.active?.frameModel(s, s.ui.frameIso, true);
    }
    this.prev = s;
    this.invalidate();
  }

  /** Start: sync with the store as it is now. */
  start() {
    this.onState(useStore.getState());
  }

  // --------------------------------------------------------------- input --

  private onDown = (e: PointerEvent) => {
    const el = this.renderer.domElement;
    el.setPointerCapture(e.pointerId);
    this.pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    const s = useStore.getState();
    if (this.pointers.size === 2) {
      // A second finger turns any gesture into camera control.
      this.active?.cancel?.();
      this.gesture = "touch";
      const [a, b] = [...this.pointers.values()];
      this.pinch = { dist: Math.hypot(a.x - b.x, a.y - b.y), x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
      return;
    }
    if (this.pointers.size > 2) return;
    if (e.button === 1 || (e.button === 2 && e.shiftKey)) {
      this.gesture = "pan";
    } else if (e.button === 2 || s.ui.tool === "orbit") {
      this.gesture = e.shiftKey ? "pan" : "orbit";
    } else {
      this.gesture = this.active?.pointerDown?.(this.pointer(e), s) ? "view" : "orbit";
    }
  };

  private onMove = (e: PointerEvent) => {
    const prev = this.pointers.get(e.pointerId);
    const s = useStore.getState();
    if (!prev) {
      this.active?.hover?.(this.pointer(e), s);
      return;
    }
    const dx = e.clientX - prev.x;
    const dy = e.clientY - prev.y;
    prev.x = e.clientX;
    prev.y = e.clientY;
    switch (this.gesture) {
      case "view":
        this.active?.pointerMove?.(this.pointer(e), s);
        break;
      case "orbit":
        this.rig.orbit(dx, dy);
        break;
      case "pan":
        this.rig.pan(dx, dy, this.height);
        break;
      case "touch": {
        if (this.pointers.size < 2) break;
        const [a, b] = [...this.pointers.values()];
        const dist = Math.hypot(a.x - b.x, a.y - b.y);
        const mx = (a.x + b.x) / 2;
        const my = (a.y + b.y) / 2;
        if (this.pinch.dist > 0 && dist > 0) this.rig.zoom(this.pinch.dist / dist);
        this.rig.orbit(mx - this.pinch.x, my - this.pinch.y);
        this.pinch = { dist, x: mx, y: my };
        break;
      }
    }
  };

  private onUp = (e: PointerEvent) => {
    if (!this.pointers.has(e.pointerId)) return;
    this.pointers.delete(e.pointerId);
    try {
      this.renderer.domElement.releasePointerCapture(e.pointerId);
    } catch {}
    if (this.gesture === "view") this.active?.pointerUp?.(this.pointer(e), useStore.getState());
    if (this.pointers.size === 0) this.gesture = null;
    else if (this.gesture === "touch" && this.pointers.size === 1) this.gesture = "orbit";
  };

  private onWheel = (e: WheelEvent) => {
    e.preventDefault();
    const unit = e.deltaMode === 1 ? 32 : 1;
    this.rig.zoom(Math.exp((e.deltaY * unit * (e.ctrlKey ? 4 : 1)) / 600));
  };

  // -------------------------------------------------------------- render --

  private resize() {
    const r = this.host.getBoundingClientRect();
    this.width = Math.max(1, Math.round(r.width));
    this.height = Math.max(1, Math.round(r.height));
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    this.renderer.setPixelRatio(dpr);
    this.renderer.setSize(this.width, this.height, false);
    this.resolution.value.set(this.width, this.height);
    this.rig.camera.aspect = this.width / this.height;
    this.rig.camera.updateProjectionMatrix();
    this.applyViewOffset();
  }

  private tick = (now: number) => {
    this.raf = requestAnimationFrame(this.tick);
    const dt = Math.min(0.05, (now - (this.last || now)) / 1000);
    this.last = now;
    const s = useStore.getState();
    if (!s.ready) return;
    const animating = this.active?.frame?.(dt, s) ?? false;
    if (!this.dirty && !animating && !this.rig.moving) return;
    this.dirty = false;
    this.active?.beforeRender?.(s);

    // Memory growth detaches every view onto the old buffer: rebind them all.
    if (this.core.buffer !== this.lastBuffer) {
      this.lastBuffer = this.core.buffer;
      for (const g of WasmGeometry.all) g.sync();
    }

    const u = this.gridMat.uniforms;
    u.uFocus.value.copy(this.rig.target);
    u.uWpp.value = this.wpp;
    u.uFade.value = Math.max(30, this.rig.dist * 3.2);
    this.renderer.render(this.scene, this.rig.camera);
    this.overlay.layout(this.project);
  };

  dispose() {
    cancelAnimationFrame(this.raf);
    this.unsubscribe();
    this.observer.disconnect();
    for (const v of this.views.values()) v.dispose();
    this.overlay.dispose();
    this.scene.traverse((o) => {
      const mesh = o as Mesh;
      mesh.geometry?.dispose?.();
      const mat = mesh.material as Material | Material[] | undefined;
      if (Array.isArray(mat)) mat.forEach((m) => m.dispose());
      else mat?.dispose?.();
    });
    this.renderer.dispose();
    this.renderer.domElement.remove();
  }
}
