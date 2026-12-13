// The stage owns the renderer, the camera rig, the drafting grid and the
// overlay, and hands pointer input to whichever bench view is active.

import gsap from "gsap";
import {
  DoubleSide,
  GreaterDepth,
  LessEqualDepth,
  Mesh,
  MeshBasicMaterial,
  PlaneGeometry,
  Plane,
  Ray,
  Raycaster,
  Scene as ThreeScene,
  ShaderMaterial,
  Vector2,
  Vector3,
  Vector4,
  WebGLRenderer,
  WebGLRenderTarget,
  type Material,
  type Object3D,
} from "three";
import { reducedMotion } from "@/lib/format";
import { backdropFragment, backdropVertex } from "@/shaders/backdrop";
import { gridFragment, gridVertex } from "@/shaders/grid";
import { glassFragment, glassVertex, shellFragment } from "@/shaders/glass";
import { lineFragment, lineVertex } from "@/shaders/line";
import type { CameraPose } from "@/store/bus";
import { setHud } from "@/store/hud";
import { actions, useStore, type State, type Tool } from "@/store/store";
import type { Mode } from "@/store/scene";
import type { Core } from "@/wasm/forma";
import { WasmGeometry } from "./buffers";
import { Overlay } from "./overlay";
import { BACK, BOTTOM, FRONT, ISO, LEFT, RIGHT, Rig, TOP } from "./rig";
import { screenTriangle } from "./shadow";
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
  /** Anything to draw into textures before the frame itself. */
  prepare?(): void;
  /** Aim the camera at the model. */
  abstract frameModel(s: State, iso: boolean, animate: boolean): void;
  abstract dispose(): void;
}

export type LineMode = "plain" | "ink" | "heat";
export type ThemeKey = Exclude<keyof Theme, "dark">;

const vec3 = (c: RGB) => new Vector3(c[0], c[1], c[2]);

/** Objects on this layer are drawn once more to a texture: they are what glass bends. */
export const BEHIND = 1;
export const seenThrough = (o: Object3D) => o.layers.enable(BEHIND);

const DRAW_TOOLS = new Set<Tool>(["sketch", "rect", "circle", "ngon", "node", "measure", "angle"]);
export const VIEWPOINTS = { iso: ISO, top: TOP, front: FRONT, right: RIGHT, back: BACK, left: LEFT, bottom: BOTTOM };
export type Viewpoint = keyof typeof VIEWPOINTS;

/** Steps of sharpness, as a share of the device's own: lowered when frames come slowly. */
const SHARPNESS = [1, 0.8, 0.65, 0.5];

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

  /** The view through glass: set by a bench that has a refracting solid on show. */
  refracting = false;
  readonly buffer = { value: new Vector2(1, 1) };
  readonly behind: { value: unknown };

  private backdrop: Mesh;
  private backdropMat: ShaderMaterial;
  private behindTarget = new WebGLRenderTarget(4, 4);
  private grid: Mesh;
  private gridPlane: "xy" | "xz" = "xy";
  /** How strongly the bench wants the grid; it fades further when seen from below. */
  private gridOpacity = 1;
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
  // Automatic quality: how sharp the canvas is drawn follows how fast this device draws it.
  /** Index into SHARPNESS: 0 is the device's full sharpness. */
  private level = 0;
  /** Smoothed time between frames drawn back to back, in ms. */
  private frameMs = 16;
  private streak = 0;
  private drewLast = false;
  private tunedAt = 0;
  /** After a step up that turned out too slow, when to try again. */
  private retryAt = 0;
  private gesture: "view" | "orbit" | "pan" | "touch" | "point" | null = null;
  private pointedAt = 0;
  private drawnAt = 0;
  private pinch = { dist: 0, x: 0, y: 0 };
  private prev: State | null = null;
  private unsubscribe: () => void;
  private observer: ResizeObserver;
  private ground = new Plane(new Vector3(0, 0, 1), 0);
  private elevation = new Plane(new Vector3(0, 1, 0), 0);
  private tmpHit = new Vector3();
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
    this.behind = { value: this.behindTarget.texture };
    this.renderer.domElement.style.cssText = "position:absolute;inset:0;width:100%;height:100%;display:block;touch-action:none;outline:none";
    this.renderer.domElement.setAttribute("aria-label", "Drawing canvas");
    this.renderer.domElement.setAttribute("role", "img");
    host.appendChild(this.renderer.domElement);
    this.overlay = new Overlay(host, tetherPath);
    this.theme = readTheme();
    this.rig = new Rig(() => this.invalidate());

    this.backdropMat = new ShaderMaterial({
      vertexShader: backdropVertex,
      fragmentShader: backdropFragment,
      depthTest: false,
      depthWrite: false,
      transparent: true,
      uniforms: { uPaper: { value: new Vector3() }, uPool: { value: new Vector3() }, uEdge: { value: new Vector3() }, uCentre: { value: new Vector2(0.5, 0.5) }, uAspect: { value: 1 } },
    });
    this.backdrop = new Mesh(screenTriangle(), this.backdropMat);
    this.backdrop.frustumCulled = false;
    this.backdrop.userData.noPick = true;
    this.backdrop.renderOrder = -20;
    seenThrough(this.backdrop);
    this.scene.add(this.backdrop);

    this.gridMat = new ShaderMaterial({
      vertexShader: gridVertex,
      fragmentShader: gridFragment,
      transparent: true,
      depthWrite: false,
      side: DoubleSide,
      uniforms: {
        uColor: { value: new Vector3() },
        uAxisColor: { value: new Vector3() },
        uHot: { value: new Vector3() },
        uFocus: { value: new Vector3() },
        uCursor: { value: new Vector4(0, 0, 1, 0) },
        uReveal: { value: 1 },
        uStep: { value: 1 },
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
      this.gridMat.uniforms.uHot.value.set(...t.amber);
      this.gridMat.uniforms.uMinor.value = t.dark ? 0.12 : 0.14;
      this.gridMat.uniforms.uMajor.value = t.dark ? 0.27 : 0.28;
      this.backdropMat.uniforms.uPaper.value.set(...t.paper);
      this.backdropMat.uniforms.uPool.value.set(...t.pool);
      this.backdropMat.uniforms.uEdge.value.set(...t.vignette);
    });
    this.grid = new Mesh(new PlaneGeometry(6000, 6000), this.gridMat);
    this.grid.renderOrder = -10;
    this.grid.frustumCulled = false;
    this.grid.userData.noPick = true;
    seenThrough(this.grid);
    this.scene.add(this.grid);

    const el = this.renderer.domElement;
    el.addEventListener("pointerdown", this.onDown);
    el.addEventListener("pointermove", this.onMove);
    el.addEventListener("pointerup", this.onUp);
    el.addEventListener("pointercancel", this.onUp);
    el.addEventListener("pointerleave", () => this.trackCursor(null));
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
  lineMaterial(
    color: ThemeKey,
    width: number,
    mode: LineMode = "plain",
    opts: { opacity?: number; /** "front" hides what a solid covers; "hidden" draws only that part. */ depth?: "any" | "front" | "hidden"; /** Dash period in pixels. */ dash?: number; soft?: boolean } = {},
  ): ShaderMaterial {
    const depth = opts.depth ?? "any";
    const m = new ShaderMaterial({
      vertexShader: lineVertex,
      fragmentShader: lineFragment,
      transparent: true,
      depthWrite: false,
      depthTest: depth !== "any",
      depthFunc: depth === "hidden" ? GreaterDepth : LessEqualDepth,
      side: DoubleSide,
      uniforms: {
        uResolution: this.resolution,
        uWidth: { value: width },
        uMode: { value: mode === "plain" ? 0 : mode === "ink" ? 1 : 2 },
        uReveal: { value: 1 },
        uDash: { value: opts.dash ?? 0 },
        uSoft: { value: opts.soft ? 1 : 0 },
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

  /** Writes depth only, pushed back a hair, so edges can tell which of them are in front. */
  depthMaterial(): MeshBasicMaterial {
    return new MeshBasicMaterial({ colorWrite: false, transparent: true, side: DoubleSide, polygonOffset: true, polygonOffsetFactor: 2, polygonOffsetUnits: 4 });
  }

  /** A thin shell lit at its rim. */
  shellMaterial(color: ThemeKey, opacity: number): ShaderMaterial {
    const m = new ShaderMaterial({
      vertexShader: glassVertex,
      fragmentShader: shellFragment,
      transparent: true,
      depthWrite: false,
      side: DoubleSide,
      uniforms: { uTint: { value: new Vector3() }, uRim: { value: new Vector3() }, uOpacity: { value: opacity } },
    });
    this.onTheme((t) => {
      m.uniforms.uTint.value.set(...t[color]);
      m.uniforms.uRim.value.set(1, 1, 1);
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
        // The far side is itself part of that texture, so it must not read it.
        uBehind: back ? { value: null } : this.behind,
        uBuffer: this.buffer,
        uPaper: { value: new Vector3() },
        uClay: { value: new Vector3() },
        uBend: { value: 0 },
        uDark: { value: 0 },
        uTop: { value: 1 },
        uStyle: { value: new Vector3(1, 0, 0) },
        uRound: { value: new Vector3() },
        uRoom: { value: 6 },
      },
    });
    this.onTheme((t) => {
      m.uniforms.uTint.value.set(...t.glass);
      m.uniforms.uRim.value.copy(vec3(t.dark ? [0.86, 0.92, 1] : [1, 1, 1]));
      m.uniforms.uGlow.value.set(...t.amber);
      m.uniforms.uPaper.value.set(...t.paper);
      m.uniforms.uClay.value.set(...t.clay);
      m.uniforms.uDark.value = t.dark ? 1 : 0;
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
    this.gridPlane = plane;
    this.grid.rotation.set(plane === "xz" ? Math.PI / 2 : 0, 0, 0);
    this.invalidate();
  }

  /** Lower or raise the table, for benches whose model does not stand on z = 0. */
  setGridHeight(z: number) {
    if (this.grid.position.z === z) return;
    this.grid.position.z = z;
    this.invalidate();
  }

  setGridOpacity(v: number) {
    this.gridOpacity = v;
    this.invalidate();
  }

  /** Turn to a named viewpoint, keeping the model where it is. */
  lookFrom(name: Viewpoint) {
    this.rig.to({ ...VIEWPOINTS[name] }, 0.7);
  }

  /**
   * The place on the model under a point of the screen: the nearest surface, else the
   * table, else the plane through the camera's target that faces the camera.
   */
  pick(clientX: number, clientY: number): Vector3 | null {
    const l = this.local(clientX, clientY);
    const ray = this.ray(l.x, l.y);
    this.raycaster.set(ray.origin, ray.direction);
    let best: Vector3 | null = null;
    let nearest = Infinity;
    this.scene.traverseVisible((o) => {
      const mesh = o as Mesh;
      if (!mesh.isMesh || mesh.userData.noPick || !mesh.geometry?.getAttribute("position")) return;
      // The engine rewrites these buffers in place, so a bound kept from before may be stale.
      mesh.geometry.boundingSphere = null;
      try {
        const hit = this.raycaster.intersectObject(mesh, false)[0];
        if (hit && hit.distance < nearest) {
          nearest = hit.distance;
          best = hit.point;
        }
      } catch {
        // A mesh that cannot be measured is simply not pointed at.
      }
    });
    if (best) return best;
    const table = new Plane(new Vector3(0, 0, 1), -this.grid.position.z);
    const onTable = this.gridPlane === "xy" ? ray.intersectPlane(table, new Vector3()) : null;
    if (onTable && onTable.distanceTo(this.rig.target) < this.rig.dist * 2) return onTable;
    const facing = new Plane().setFromNormalAndCoplanarPoint(this.rig.camera.getWorldDirection(new Vector3()), this.rig.target);
    return ray.intersectPlane(facing, new Vector3());
  }

  /** Point at what is under the finger, at most thirty times a second. */
  private pointAt(e: PointerEvent) {
    const now = performance.now();
    if (now - this.pointedAt < 33) return;
    this.pointedAt = now;
    const p = this.pick(e.clientX, e.clientY);
    if (p) actions.setUI({ point: [p.x, p.y, p.z] });
  }

  /** The shorter side of the area the panels leave open, in CSS pixels. */
  private get open() {
    return Math.max(120, Math.min(this.width - this.insets.right, this.height - this.insets.bottom - this.insets.top));
  }

  /**
   * The camera in a form another screen can reproduce whatever its shape: where it
   * looks from, and how much of the world fits across the open area.
   */
  pose(): CameraPose {
    const { az, polar, target } = this.rig;
    return { az, polar, x: target.x, y: target.y, z: target.z, span: this.wpp * this.open };
  }

  /** Show what another screen's camera shows, fitted to this screen's own open area. */
  follow(p: CameraPose) {
    this.rig.follow({ az: p.az, polar: p.polar, dist: this.rig.distFor(p.span / this.open, this.height), target: this.tmp.set(p.x, p.y, p.z) });
    this.invalidate();
  }

  /** The pointer's place on the working plane, for the readout and the lit cells. */
  private trackCursor(ray: Ray | null) {
    const upright = this.gridPlane === "xz";
    const hit = ray?.intersectPlane(upright ? this.elevation : this.ground, this.tmpHit) ?? null;
    const near = hit && hit.distanceTo(this.rig.target) < this.rig.dist * 4 ? hit : null;
    setHud({ cursor: near ? [near.x, upright ? near.z : near.y] : null, axes: upright ? ["x", "z"] : ["x", "y"] });
    const u = this.gridMat.uniforms.uCursor.value as Vector4;
    const strength = near && DRAW_TOOLS.has(useStore.getState().ui.tool) ? 1 : 0;
    if (strength === 0 && u.w === 0) return;
    if (near) u.set(near.x, upright ? near.z : near.y, this.wpp * 130, strength);
    else u.w = 0;
    this.invalidate();
  }

  /** The frame as an image, at twice the screen's resolution. */
  snapshot(transparent: boolean): Promise<Blob | null> {
    const dpr = this.renderer.getPixelRatio();
    // Glass still needs something to bend, so the backdrop stays in its texture.
    if (transparent) this.backdrop.layers.disable(0);
    this.sizeBuffers(Math.max(2, dpr));
    this.draw();
    this.backdrop.layers.enable(0);
    return new Promise((done) =>
      this.renderer.domElement.toBlob((b) => {
        this.sizeBuffers(dpr);
        this.invalidate();
        done(b);
      }, "image/png"),
    );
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
    this.gridMat.uniforms.uStep.value = s.scene.mode === "solid" ? s.ui.prefs.grid : 1;
    if (s.scene.mode !== this.activeMode) {
      this.active?.cancel?.();
      this.active?.exit();
      this.activeMode = s.scene.mode;
      this.active = this.views.get(s.scene.mode) ?? null;
      this.setGridPlane("xy");
      this.setGridOpacity(1);
      this.setGridHeight(0);
      this.overlay.tether = null;
      this.refracting = false;
      this.active?.enter(s);
      this.active?.sync(s, null);
      this.active?.frameModel(s, s.ui.frameIso, false);
    } else {
      if (this.prev && s.ui.theme !== this.prev.ui.theme) this.refreshTheme();
      if (this.prev && s.ui.parallel !== this.prev.ui.parallel) this.rig.setLens(s.ui.parallel ? 1 : 0);
      this.active?.sync(s, this.prev);
      if (this.prev && s.ui.frameRev !== this.prev.ui.frameRev) this.active?.frameModel(s, s.ui.frameIso, true);
    }
    this.prev = s;
    this.invalidate();
  }

  /** Start: sync with the store as it is now. */
  start() {
    this.onState(useStore.getState());
    // The table spreads out from under the model, once.
    if (reducedMotion()) return;
    const u = this.gridMat.uniforms.uReveal;
    gsap.fromTo(u, { value: 0 }, { value: 1, duration: 1.2, ease: "power2.out", onUpdate: () => this.invalidate() });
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
      if (this.gesture === "point") actions.setUI({ point: null });
      this.gesture = "touch";
      const [a, b] = [...this.pointers.values()];
      this.pinch = { dist: Math.hypot(a.x - b.x, a.y - b.y), x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
      return;
    }
    if (this.pointers.size > 2) return;
    if (s.ui.pointing && e.button === 0) {
      // Presenting with the pointer on: one finger points at the model instead of turning it.
      this.gesture = "point";
      this.pointedAt = 0;
      this.pointAt(e);
    } else if (e.button === 1 || (e.button === 2 && e.shiftKey)) {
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
    const p = this.pointer(e);
    this.trackCursor(p.ray);
    if (!prev) {
      this.active?.hover?.(p, s);
      return;
    }
    const dx = e.clientX - prev.x;
    const dy = e.clientY - prev.y;
    prev.x = e.clientX;
    prev.y = e.clientY;
    switch (this.gesture) {
      case "view":
        this.active?.pointerMove?.(p, s);
        break;
      case "orbit":
        this.rig.orbit(dx, dy);
        break;
      case "point":
        this.pointAt(e);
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
    if (this.gesture === "point") actions.setUI({ point: null });
    if (this.gesture === "orbit" && this.pointers.size === 0) this.rig.release();
    if (this.pointers.size === 0) this.gesture = null;
    else if (this.gesture === "touch" && this.pointers.size === 1) this.gesture = "orbit";
  };

  private onWheel = (e: WheelEvent) => {
    e.preventDefault();
    const unit = e.deltaMode === 1 ? 32 : 1;
    // Zoom about the point under the pointer, on the plane through the model that faces the camera.
    const l = this.local(e.clientX, e.clientY);
    const facing = new Plane().setFromNormalAndCoplanarPoint(this.rig.camera.getWorldDirection(new Vector3()), this.rig.target);
    this.rig.glideZoom(Math.exp((e.deltaY * unit * (e.ctrlKey ? 4 : 1)) / 600), this.ray(l.x, l.y).intersectPlane(facing, new Vector3()));
  };

  // -------------------------------------------------------------- render --

  private resize() {
    const r = this.host.getBoundingClientRect();
    this.width = Math.max(1, Math.round(r.width));
    this.height = Math.max(1, Math.round(r.height));
    this.sizeBuffers(this.sharpness);
    this.resolution.value.set(this.width, this.height);
    this.backdropMat.uniforms.uAspect.value = this.width / this.height;
    this.rig.camera.aspect = this.width / this.height;
    this.rig.camera.updateProjectionMatrix();
    this.applyViewOffset();
  }

  /** Device pixels per CSS pixel the canvas is drawn at now. */
  get sharpness() {
    return Math.max(0.6, Math.min(window.devicePixelRatio || 1, 2) * SHARPNESS[this.level]);
  }

  /**
   * Keep the model moving smoothly on any device. Frames that come slower than about thirty a
   * second lower the sharpness a step; a steady sixty for a few seconds tries a step back up.
   * Only frames drawn back to back are timed: the first after a rest says nothing.
   */
  private tune(now: number, ms: number) {
    if (!this.drewLast) {
      this.drewLast = true;
      this.streak = 0;
      return;
    }
    this.streak++;
    this.frameMs += (Math.min(ms, 250) - this.frameMs) * 0.12;
    // A dozen frames to judge by, or four when they are plainly slow: a struggling device should not wait.
    const enough = this.streak >= 12 || (this.streak >= 4 && this.frameMs > 60);
    if (!enough || now - this.tunedAt < 1200) return;
    const before = this.level;
    if (this.frameMs > 31 && this.level < SHARPNESS.length - 1) {
      // A step up that did not hold is not tried again for a while.
      if (now - this.tunedAt < 4000) this.retryAt = now + 25000;
      this.level++;
    } else if (this.frameMs < 18.5 && this.level > 0 && now - this.tunedAt > 5000 && now > this.retryAt) this.level--;
    if (this.level === before) return;
    this.tunedAt = now;
    this.streak = 0;
    this.sizeBuffers(this.sharpness);
    this.invalidate();
  }

  private sizeBuffers(dpr: number) {
    this.renderer.setPixelRatio(dpr);
    this.renderer.setSize(this.width, this.height, false);
    this.renderer.getDrawingBufferSize(this.buffer.value);
    this.behindTarget.setSize(this.width, this.height);
  }

  private tick = (now: number) => {
    this.raf = requestAnimationFrame(this.tick);
    const dt = Math.min(0.05, (now - (this.last || now)) / 1000);
    this.last = now;
    const s = useStore.getState();
    if (!s.ready) return;
    this.rig.step(dt);
    const animating = this.active?.frame?.(dt, s) ?? false;
    if (!this.dirty && !animating && !this.rig.moving) {
      this.drewLast = false;
      return;
    }
    this.dirty = false;
    this.tune(now, now - this.drawnAt);
    this.drawnAt = now;
    this.active?.beforeRender?.(s);

    // Memory growth detaches every view onto the old buffer: rebind them all.
    if (this.core.buffer !== this.lastBuffer) {
      this.lastBuffer = this.core.buffer;
      for (const g of WasmGeometry.all) g.sync();
    }

    this.draw();
    this.overlay.layout(this.project);
    const e = this.rig.camera.matrixWorld.elements;
    setHud({ wpp: this.wpp, view: [e[0], e[1], e[2], e[4], e[5], e[6], e[8], e[9], e[10]] });
  };

  private draw() {
    const { renderer, scene } = this;
    const camera = this.rig.camera;
    const u = this.gridMat.uniforms;
    u.uFocus.value.copy(this.rig.target);
    // From under the table the grid is a ceiling between you and the model: let it fade.
    const below = this.gridPlane === "xy" && camera.position.z < this.grid.position.z;
    u.uOpacity.value = this.gridOpacity * (below ? 0.3 : 1);
    u.uWpp.value = this.wpp;
    u.uFade.value = Math.max(24, this.rig.dist * 2.7);
    const c = this.project(this.rig.target);
    this.backdropMat.uniforms.uCentre.value.set(c.x / this.width, 1 - c.y / this.height);
    this.active?.prepare?.();
    if (this.refracting) {
      camera.layers.set(BEHIND);
      renderer.setRenderTarget(this.behindTarget);
      renderer.clear();
      renderer.render(scene, camera);
      renderer.setRenderTarget(null);
      camera.layers.set(0);
    }
    renderer.render(scene, camera);
  }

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
    this.behindTarget.dispose();
    this.renderer.dispose();
    this.renderer.domElement.remove();
  }
}
