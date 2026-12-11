// The shapes bench: one shape from the library at a time, drawn the way it
// lives. Flat shapes lie on the table; solids stand on it as glass or clay;
// open and one-sided surfaces are lit on both sides; shapes from four or more
// dimensions are turned in their own space and projected every frame; the
// Mandelbrot and Julia sets and the Mandelbulb are computed per pixel. A shape
// may carry an animation: a gömböc righting itself, a normal carried round a
// Möbius strip.

import { BackSide, BoxGeometry, BufferAttribute, BufferGeometry, DoubleSide, Group as Group3, Matrix4, Mesh, PlaneGeometry, Points, Quaternion, ShaderMaterial, Vector3 } from "three";
import gsap from "gsap";
import { clamp, rad, reducedMotion } from "@/lib/format";
import { boxVertex, bulbFragment, escapeFragment, fillFragment, fillVertex, planeVertex, pointFragment, pointVertex, sheetFragment, sheetVertex } from "@/shaders/shape";
import { actions, type State } from "@/store/store";
import { Chan, Group, type ShapeInfo } from "@/wasm/forma";
import { AxesAid, BoxAid } from "../aids";
import { FLAT, JsRibbon, MESH, RIBBON, WasmGeometry } from "../buffers";
import { ISO, TOP } from "../rig";
import { GroundShadow } from "../shadow";
import { BEHIND, seenThrough, type Stage, View } from "../stage";
import { mixRGB, slopeRamp } from "../theme";

/** Turning speed in each plane of the shape's own space, radians a second. */
const SPIN = [0.29, 0.21, 0.13, 0.17, 0.11, 0.07];
/** Planes the turn happens in: xw, yw, zw, then the fifth and sixth axes. */
const PLANES: [number, number][] = [
  [0, 3],
  [1, 3],
  [2, 3],
  [0, 4],
  [3, 4],
  [1, 5],
];

const rampUniform = () => ({ value: slopeRamp().map((c) => new Vector3(...c)) });

export class ShapesView extends View {
  /** Stands the shape on the table. */
  private root = new Group3();
  /** Moved and turned by a "body" animation. */
  private body = new Group3();
  private mesh: WasmGeometry;
  private lines: WasmGeometry[];
  private glass: ShaderMaterial[];
  private glassBack: Mesh;
  private glassFront: Mesh;
  private depthMesh: Mesh;
  private sheet: Mesh;
  private sheetMat: ShaderMaterial;
  private fill: Mesh;
  private fillMat: ShaderMaterial;
  private inkMat: ShaderMaterial;
  private flatInkMat: ShaderMaterial;
  private inkMesh: Mesh;
  private hiddenMesh: Mesh;
  private faintMesh: Mesh;
  private accentMesh: Mesh;
  private points: Points;
  private pointMat: ShaderMaterial;
  private plane: Mesh;
  private planeMat: ShaderMaterial;
  private box: Mesh;
  private boxMat: ShaderMaterial;
  private shadow: GroundShadow;
  private hyperGeo = new BufferGeometry();
  private hyperMesh: Mesh;
  private hyperMat: ShaderMaterial;
  private hyperEdges = new JsRibbon();
  private hyperEdgeMesh: Mesh;
  private hyperSrc = new Float32Array(0);
  private hyperEdgeIdx = new Uint32Array(0);
  private hyperDim = 0;
  private hyperRadius = 1;
  /** Spin added on top of the angles in the store. */
  private angles = [0, 0, 0, 0, 0, 0];
  private projectedFor = "";
  private marker = new JsRibbon();
  private markerMesh: Mesh;
  private frames: number[][] = [];
  private framesMode: ShapeInfo["frames_mode"] = "";
  private playT = 0;
  private info: ShapeInfo | null = null;
  private rev = -1;
  private lift = 0;
  private size = 1;
  private styleName = "";
  private state: State | null = null;
  /** The cutting plane and the section it makes. */
  private cut: WasmGeometry;
  private cutLine: WasmGeometry;
  private cutFill: Mesh;
  private cutEdge: Mesh;
  private cutPlane: Mesh;
  private cutKey = "";
  private cutDrag: { y: number; z: number; wpp: number } | null = null;
  private axesAid: AxesAid;
  private boxAid: BoxAid;
  private corners: Points;
  private cornerMat: ShaderMaterial;

  constructor(stage: Stage) {
    super(stage);
    const core = stage.core;
    this.root.visible = false;
    stage.scene.add(this.root);
    this.root.add(this.body);
    const add = <T extends Mesh | Points>(o: T, order: number, parent: Group3 = this.body) => {
      o.frustumCulled = false;
      o.renderOrder = order;
      parent.add(o);
      return o;
    };

    this.mesh = new WasmGeometry(core, Group.Shape, MESH);
    this.lines = [Group.ShapeInk, Group.ShapeFaint, Group.ShapeAccent].map((g) => new WasmGeometry(core, g, RIBBON));

    // The shadow lies on the table, outside the moving body.
    this.shadow = new GroundShadow(this.mesh.geometry);
    stage.onTheme((t) => this.shadow.theme(t));
    this.shadow.mesh.frustumCulled = false;
    this.shadow.mesh.renderOrder = -8;
    this.shadow.mesh.visible = false;
    seenThrough(this.shadow.mesh);
    stage.scene.add(this.shadow.mesh);

    this.glass = [stage.glassMaterial(true), stage.glassMaterial(false)];
    this.glassBack = add(new Mesh(this.mesh.geometry, this.glass[0]), 2);
    seenThrough(this.glassBack);
    this.glassFront = add(new Mesh(this.mesh.geometry, this.glass[1]), 3);
    this.depthMesh = add(new Mesh(this.mesh.geometry, stage.depthMaterial()), 4.5);

    // Everything here draws in the transparent pass, after the backdrop: the
    // backdrop ignores depth, so anything drawn before it would be painted over.
    this.sheetMat = new ShaderMaterial({
      vertexShader: sheetVertex,
      fragmentShader: sheetFragment,
      side: DoubleSide,
      transparent: true,
      // Pushed back a hair so the lines lying on the sheet (its edges, its self-intersection) are not cut by it.
      polygonOffset: true,
      polygonOffsetFactor: 1,
      polygonOffsetUnits: 2,
      uniforms: { uTint: { value: new Vector3() }, uBack: { value: new Vector3() }, uRim: { value: new Vector3(1, 1, 1) }, uHasVal: { value: 0 }, uOpacity: { value: 1 }, uDark: { value: 0 }, uRamp: rampUniform() },
    });
    this.sheet = add(new Mesh(this.mesh.geometry, this.sheetMat), 2);

    this.fillMat = new ShaderMaterial({
      vertexShader: fillVertex,
      fragmentShader: fillFragment,
      transparent: true,
      depthWrite: false,
      side: DoubleSide,
      uniforms: { uColor: { value: new Vector3() }, uHasVal: { value: 0 }, uOpacity: { value: 0.16 }, uRamp: rampUniform() },
    });
    this.fill = add(new Mesh(this.mesh.geometry, this.fillMat), 0);
    seenThrough(this.fill);

    this.inkMat = stage.lineMaterial("ink", 1.6, "plain", { depth: "front" });
    this.flatInkMat = stage.lineMaterial("ink", 2, "ink");
    this.inkMesh = add(new Mesh(this.lines[0].geometry, this.inkMat), 5);
    this.hiddenMesh = add(new Mesh(this.lines[0].geometry, stage.lineMaterial("ink2", 1.1, "plain", { depth: "hidden", opacity: 0.55, dash: 7 })), 5);
    this.faintMesh = add(new Mesh(this.lines[1].geometry, stage.lineMaterial("ink3", 1.1, "plain", { opacity: 0.9 })), 1);
    this.accentMesh = add(new Mesh(this.lines[2].geometry, stage.lineMaterial("amber", 2.6)), 7);

    this.pointMat = new ShaderMaterial({
      vertexShader: pointVertex,
      fragmentShader: pointFragment,
      transparent: true,
      depthWrite: false,
      uniforms: { uColor: { value: new Vector3() }, uHasVal: { value: 0 }, uOpacity: { value: 0.85 }, uSize: { value: 2 }, uRamp: rampUniform() },
    });
    this.points = add(new Points(new BufferGeometry(), this.pointMat), 6);

    this.planeMat = new ShaderMaterial({
      vertexShader: planeVertex,
      fragmentShader: escapeFragment,
      transparent: true,
      depthWrite: false,
      side: DoubleSide,
      uniforms: {
        uCenter: { value: new Vector3() },
        uPlane: { value: new Vector3() },
        uScale: { value: 1 },
        uJulia: { value: 0 },
        uC: { value: new Vector3() },
        uIter: { value: 200 },
        uInside: { value: new Vector3() },
        uPaper: { value: new Vector3() },
        uOpacity: { value: 1 },
        uRamp: rampUniform(),
      },
    });
    this.plane = add(new Mesh(new PlaneGeometry(1, 1), this.planeMat), 0.5);
    seenThrough(this.plane);

    this.boxMat = new ShaderMaterial({
      vertexShader: boxVertex,
      fragmentShader: bulbFragment,
      side: BackSide,
      transparent: true,
      uniforms: { uToLocal: { value: new Matrix4() }, uPower: { value: 8 }, uIter: { value: 12 }, uHalf: { value: 1.2 }, uTint: { value: new Vector3() }, uRim: { value: new Vector3(1, 1, 1) }, uDark: { value: 0 }, uRamp: rampUniform() },
    });
    this.box = add(new Mesh(new BoxGeometry(2, 2, 2), this.boxMat), 2);

    this.hyperMat = new ShaderMaterial({
      vertexShader: sheetVertex,
      fragmentShader: sheetFragment,
      side: DoubleSide,
      transparent: true,
      polygonOffset: true,
      polygonOffsetFactor: 1,
      polygonOffsetUnits: 2,
      uniforms: { uTint: { value: new Vector3() }, uBack: { value: new Vector3() }, uRim: { value: new Vector3(1, 1, 1) }, uHasVal: { value: 1 }, uOpacity: { value: 1 }, uDark: { value: 0 }, uRamp: rampUniform() },
    });
    this.hyperMesh = add(new Mesh(this.hyperGeo, this.hyperMat), 2);
    this.hyperEdgeMesh = add(new Mesh(this.hyperEdges.geometry, stage.lineMaterial("ink", 1.7, "heat")), 5);
    this.markerMesh = add(new Mesh(this.marker.geometry, stage.lineMaterial("amber", 3.2)), 8);

    // The section: a faint plane, the cut filled in amber, its outline on top of everything.
    this.cut = new WasmGeometry(core, Group.ShapeCut, FLAT);
    this.cutLine = new WasmGeometry(core, Group.ShapeCutLine, RIBBON);
    const flat = (opacity: number) => {
      const m = new ShaderMaterial({
        vertexShader: "void main() { gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }",
        fragmentShader: "uniform vec3 uColor; uniform float uOpacity; void main() { gl_FragColor = vec4(uColor, uOpacity); }",
        transparent: true,
        depthWrite: false,
        side: DoubleSide,
        uniforms: { uColor: { value: new Vector3() }, uOpacity: { value: opacity } },
      });
      stage.onTheme((t) => m.uniforms.uColor.value.set(...t.amber));
      return m;
    };
    this.cutPlane = add(new Mesh(new PlaneGeometry(1, 1), flat(0.05)), 1.5);
    this.cutFill = add(new Mesh(this.cut.geometry, flat(0.42)), 3.5);
    this.cutEdge = add(new Mesh(this.cutLine.geometry, stage.lineMaterial("amber", 2.6)), 7.5);
    this.cutPlane.visible = this.cutFill.visible = this.cutEdge.visible = false;

    this.axesAid = new AxesAid(stage, this.body, "shapes", 6);
    this.boxAid = new BoxAid(stage, this.body, "shapes", 6);
    this.cornerMat = new ShaderMaterial({
      vertexShader: pointVertex,
      fragmentShader: pointFragment,
      transparent: true,
      depthWrite: false,
      uniforms: { uColor: { value: new Vector3() }, uHasVal: { value: 0 }, uOpacity: { value: 1 }, uSize: { value: 6 }, uRamp: rampUniform() },
    });
    stage.onTheme((t) => this.cornerMat.uniforms.uColor.value.set(...t.ink));
    this.corners = add(new Points(new BufferGeometry(), this.cornerMat), 8);
    this.corners.visible = false;

    stage.onTheme((t) => {
      // Two clear colours: where a one-sided surface turns over, the colour flips.
      this.sheetMat.uniforms.uTint.value.set(...mixRGB(t.glass, t.shade, t.dark ? 0.15 : 0.32));
      this.sheetMat.uniforms.uBack.value.set(...mixRGB(t.amber, t.clay, t.dark ? 0.25 : 0.4));
      this.sheetMat.uniforms.uDark.value = t.dark ? 1 : 0;
      this.hyperMat.uniforms.uDark.value = t.dark ? 1 : 0;
      this.fillMat.uniforms.uColor.value.set(...t.glass);
      this.pointMat.uniforms.uColor.value.set(...t.ink2);
      this.planeMat.uniforms.uInside.value.set(...(t.dark ? t.ink : t.ink));
      this.planeMat.uniforms.uPaper.value.set(...t.paper);
      this.boxMat.uniforms.uTint.value.set(...t.clay);
      this.boxMat.uniforms.uDark.value = t.dark ? 1 : 0;
    });
  }

  enter(s: State) {
    this.root.visible = true;
    this.shadow.mesh.visible = false;
    this.rev = -1;
    this.state = s;
  }

  exit() {
    this.root.visible = false;
    this.shadow.mesh.visible = false;
    this.stage.refracting = false;
    this.stage.overlay.clear("shapes:");
    this.cutKey = "";
  }

  sync(s: State, prev: State | null) {
    this.state = s;
    if (s.shapeRev !== this.rev) {
      this.rev = s.shapeRev;
      this.load(s.shape);
    }
    const info = this.info;
    const ok = !!info?.ok;
    this.body.visible = ok;
    this.shadow.mesh.visible = ok && info!.kind === "space" && this.mesh.count > 0 && s.ui.layers.faces;
    if (!ok || !info) {
      this.stage.refracting = false;
      return;
    }
    const kind = info.kind;
    const hasMesh = this.mesh.count > 0;
    const faces = s.ui.layers.faces;
    const edges = s.ui.layers.edges;
    const style = s.ui.style;
    const solid = kind === "space" && info.solid && hasMesh;

    this.glassBack.visible = this.glassFront.visible = this.depthMesh.visible = solid && faces;
    this.sheet.visible = kind === "space" && !info.solid && hasMesh && faces;
    this.fill.visible = kind === "flat" && hasMesh && faces;
    this.points.visible = (this.points.geometry.getAttribute("position")?.count ?? 0) > 0;
    this.plane.visible = info.shader?.kind === "mandelbrot" || info.shader?.kind === "julia";
    this.box.visible = info.shader?.kind === "mandelbulb";
    this.hyperMesh.visible = kind === "hyper" && (this.hyperGeo.getIndex()?.count ?? 0) > 0 && faces;
    this.hyperEdgeMesh.visible = kind === "hyper" && this.hyperEdgeIdx.length > 0 && edges;
    this.markerMesh.visible = this.framesMode === "marker" && this.frames.length > 1;

    // Lines: the shape's own lines sit on top of a flat fill, and in front of or behind a solid.
    const flat = kind === "flat";
    this.inkMesh.material = flat ? this.flatInkMat : this.inkMat;
    this.inkMat.depthTest = hasMesh && faces;
    this.inkMesh.visible = edges && this.lines[0].count > 0;
    this.hiddenMesh.visible = edges && solid && faces && style !== "clay" && this.lines[0].count > 0;
    this.faintMesh.visible = this.lines[1].count > 0;
    this.accentMesh.visible = this.lines[2].count > 0;

    if (style !== this.styleName) this.setStyle(style, !prev);
    const cutting = solid && s.ui.layers.section;
    // A section looks inside the solid: the glass goes thin and bends nothing.
    const bends = solid && faces && style === "glass" && !cutting;
    for (const m of this.glass) m.uniforms.uOpacity.value = cutting ? 0.1 : 0.22;
    this.stage.refracting = bends;
    for (const m of this.glass) {
      const u = m.uniforms;
      u.uBend.value = bends ? this.size * 0.55 : 0;
      u.uTop.value = Math.max(this.size, 1e-3);
      u.uRound.value.set(0, 0, 0);
      u.uRoom.value = this.size * 2.3;
    }
    if (bends) this.hiddenMesh.layers.set(BEHIND);
    else this.hiddenMesh.layers.set(0);
    // In x-ray an open surface goes thin so what is behind it shows.
    this.sheetMat.depthWrite = style !== "xray";
    this.sheetMat.uniforms.uOpacity.value = style === "xray" ? 0.32 : 1;

    if (kind === "hyper" && prev && prev.ui.hyperSpin && !s.ui.hyperSpin) {
      // Hand the angles reached by spinning to the sliders, so nothing jumps.
      const now = s.ui.hyper.map((a, i) => a + this.angles[i]) as [number, number, number];
      this.angles = [0, 0, 0, this.angles[3], this.angles[4], this.angles[5]];
      queueMicrotask(() => actions.setUI({ hyper: now }));
    }
    if (kind === "hyper") this.project(s);
    if (s.ui.shapePlaying && !prev?.ui.shapePlaying && this.playT >= 1) this.playT = 0;
    this.syncCut(s, cutting);
    this.syncAids(s);
    this.stage.invalidate();
  }

  /** Where the cutting plane is, in the shape's own coordinates. */
  private cutPose(s: State): { p: [number, number, number]; n: [number, number, number] } | null {
    const b = this.info?.bounds;
    if (!b) return null;
    const { z, tilt, yaw } = s.ui.cut;
    const h = b[5] - b[2];
    // At the very bottom the plane would only graze the base: lift it a hair.
    const at = b[2] + h * clamp(z, 1e-6, 1);
    const t = rad(tilt);
    const w = rad(yaw);
    return { p: [(b[0] + b[3]) / 2, (b[1] + b[4]) / 2, at], n: [Math.sin(t) * Math.cos(w), Math.sin(t) * Math.sin(w), Math.cos(t)] };
  }

  /** Cut again only when the plane or the shape has changed. */
  private syncCut(s: State, on: boolean) {
    const pose = on ? this.cutPose(s) : null;
    this.cutPlane.visible = this.cutFill.visible = this.cutEdge.visible = !!pose;
    const overlay = this.stage.overlay;
    if (!pose) {
      if (this.cutKey) {
        this.cutKey = "";
        overlay.clear("shapes:cut");
        if (s.ui.cutInfo) queueMicrotask(() => actions.setUI({ cutInfo: null }));
      }
      return;
    }
    const key = `${s.shapeRev}|${pose.p.join(",")}|${pose.n.join(",")}`;
    if (key !== this.cutKey) {
      this.cutKey = key;
      const info = this.stage.core.shapeSection(pose.p, pose.n);
      this.cut.sync();
      this.cutLine.sync();
      queueMicrotask(() => actions.setUI({ cutInfo: info }));
      const n = new Vector3(...pose.n);
      this.cutPlane.position.set(...pose.p);
      this.cutPlane.quaternion.copy(new Quaternion().setFromUnitVectors(new Vector3(0, 0, 1), n));
      this.cutPlane.scale.setScalar(this.size * 1.7);
    }
    // The handle sits beside the shape, level with the plane's centre.
    const b = this.info!.bounds!;
    const el = overlay.ensure("shapes:cut", () => this.cutHandle());
    el.setAttribute("aria-valuenow", String(Math.round(s.ui.cut.z * 100)));
    overlay.place("shapes:cut", b[0] - this.size * 0.22, (b[1] + b[4]) / 2, pose.p[2] + this.lift);
  }

  /** A square handle that raises and lowers the cutting plane. */
  private cutHandle(): HTMLElement {
    const el = document.createElement("button");
    el.type = "button";
    el.className = "handle";
    el.dataset.shape = "square";
    el.dataset.testid = "handle-cut";
    el.setAttribute("role", "slider");
    el.setAttribute("aria-label", "Height of the cutting plane. Arrow keys move it.");
    el.setAttribute("aria-valuemin", "0");
    el.setAttribute("aria-valuemax", "100");
    const setZ = (z: number) => {
      const cut = this.state!.ui.cut;
      actions.setUI({ cut: { ...cut, z: clamp(z, 0, 1) } });
    };
    el.addEventListener("pointerdown", (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      e.stopPropagation();
      el.setPointerCapture(e.pointerId);
      el.dataset.hot = "true";
      this.cutDrag = { y: e.clientY, z: this.state!.ui.cut.z, wpp: this.stage.wpp };
    });
    el.addEventListener("pointermove", (e) => {
      const d = this.cutDrag;
      const b = this.info?.bounds;
      if (!d || !b || !el.hasPointerCapture(e.pointerId)) return;
      setZ(d.z + ((d.y - e.clientY) * d.wpp) / Math.max(b[5] - b[2], 1e-6));
    });
    const end = (e: PointerEvent) => {
      if (!el.hasPointerCapture(e.pointerId)) return;
      el.releasePointerCapture(e.pointerId);
      el.dataset.hot = "false";
      this.cutDrag = null;
    };
    el.addEventListener("pointerup", end);
    el.addEventListener("pointercancel", end);
    el.addEventListener("keydown", (e) => {
      const by = e.key === "ArrowUp" || e.key === "ArrowRight" ? 1 : e.key === "ArrowDown" || e.key === "ArrowLeft" ? -1 : 0;
      if (!by) return;
      e.preventDefault();
      e.stopPropagation();
      setZ(this.state!.ui.cut.z + by * (e.shiftKey ? 0.01 : 0.05));
    });
    return el;
  }

  /** Axes, bounding box and corners. */
  private syncAids(s: State) {
    const info = this.info;
    const space = !!info?.ok && info.kind !== "hyper";
    const b = info?.bounds ?? null;
    const reach = b ? Math.max(Math.abs(b[0]), Math.abs(b[3]), Math.abs(b[1]), Math.abs(b[4]), Math.abs(b[2]), Math.abs(b[5]), this.size * 0.5) : 1;
    this.axesAid.show(space && s.ui.layers.axes, reach * 1.25, this.lift);
    this.boxAid.show(space && s.ui.layers.box && info?.kind === "space" ? b : null, "", this.lift);
    this.corners.visible = space && s.ui.layers.corners && (info?.corners ?? 0) > 0;
  }

  /** Read a freshly built shape out of the engine. */
  private load(info: ShapeInfo | null) {
    this.info = info;
    const core = this.stage.core;
    this.mesh.sync();
    this.mesh.geometry.boundingSphere = null;
    for (const l of this.lines) l.sync();
    const n = this.mesh.geometry.getAttribute("position")?.count ?? 0;
    const vals = core.f32(Group.Shape, Chan.Scalars);
    const hasVal = n > 0 && vals.length === n;
    this.mesh.geometry.setAttribute("aScalar", new BufferAttribute(hasVal ? vals.slice() : new Float32Array(n), 1));
    this.sheetMat.uniforms.uHasVal.value = hasVal ? 1 : 0;
    this.fillMat.uniforms.uHasVal.value = hasVal ? 1 : 0;
    this.fillMat.uniforms.uOpacity.value = hasVal ? 0.62 : 0.16;

    const pp = core.f32(Group.ShapePoints, Chan.Positions).slice();
    const pv = core.f32(Group.ShapePoints, Chan.Scalars).slice();
    const np = pp.length / 3;
    const pg = new BufferGeometry();
    pg.setAttribute("position", new BufferAttribute(pp, 3));
    pg.setAttribute("aScalar", new BufferAttribute(pv.length === np ? pv : new Float32Array(np), 1));
    this.points.geometry.dispose();
    this.points.geometry = pg;
    this.pointMat.uniforms.uHasVal.value = pv.length === np && np > 0 ? 1 : 0;
    this.pointMat.uniforms.uSize.value = (np > 50_000 ? 1.6 : 2.6) * this.stage.renderer.getPixelRatio();
    this.pointMat.uniforms.uOpacity.value = np > 50_000 ? 0.7 : 0.95;

    // Dense line work (a deep fractal curve) is drawn finer, so its structure does not clog.
    const segs = info?.counts?.segments ?? 0;
    this.flatInkMat.uniforms.uWidth.value = segs > 30_000 ? 1 : segs > 8_000 ? 1.4 : 2;
    this.inkMat.uniforms.uWidth.value = segs > 30_000 ? 1 : 1.6;

    const cp = core.f32(Group.ShapeCorners, Chan.Positions).slice();
    const cg = new BufferGeometry();
    cg.setAttribute("position", new BufferAttribute(cp, 3));
    cg.setAttribute("aScalar", new BufferAttribute(new Float32Array(cp.length / 3), 1));
    this.corners.geometry.dispose();
    this.corners.geometry = cg;
    this.cornerMat.uniforms.uSize.value = 6.5 * this.stage.renderer.getPixelRatio();
    this.cutKey = "";

    this.loadHyper(info);
    this.loadShader(info);

    this.frames = info?.frames ?? [];
    this.framesMode = info?.frames_mode ?? "";
    this.playT = 0;
    this.place();
    if (this.frames.length > 1) {
      this.applyFrame(0);
      if (!reducedMotion()) queueMicrotask(() => actions.setUI({ shapePlaying: true }));
    } else this.marker.set([]);

    // A flat outline draws itself in.
    if (info?.kind === "flat") {
      const u = this.flatInkMat.uniforms.uReveal;
      gsap.killTweensOf(u);
      if (reducedMotion()) u.value = 1;
      else gsap.fromTo(u, { value: 0 }, { value: 1, duration: 0.8, ease: "power2.out", onUpdate: () => this.stage.invalidate() });
    }
  }

  private loadHyper(info: ShapeInfo | null) {
    const core = this.stage.core;
    this.hyperDim = info?.hyper?.dim ?? 0;
    if (!info?.hyper || this.hyperDim < 3) {
      this.hyperSrc = new Float32Array(0);
      this.hyperEdgeIdx = new Uint32Array(0);
      this.hyperGeo.dispose();
      this.hyperGeo.setIndex(null);
      this.hyperGeo.deleteAttribute("position");
      this.hyperEdges.set([]);
      return;
    }
    const d = this.hyperDim;
    this.hyperSrc = core.f32(Group.Hyper, Chan.Positions).slice();
    const tris = core.u32(Group.Hyper, Chan.Indices).slice();
    this.hyperEdgeIdx = core.u32(Group.HyperEdges, Chan.Indices).slice();
    const nv = this.hyperSrc.length / d;
    let r = 0;
    for (let i = 0; i < nv; i++) {
      let q = 0;
      for (let k = 0; k < d; k++) q += this.hyperSrc[i * d + k] ** 2;
      r = Math.max(r, Math.sqrt(q));
    }
    this.hyperRadius = Math.max(r, 1e-6);
    this.hyperGeo.dispose();
    this.hyperGeo.setAttribute("position", new BufferAttribute(new Float32Array(nv * 3), 3));
    this.hyperGeo.setAttribute("normal", new BufferAttribute(new Float32Array(nv * 3), 3));
    this.hyperGeo.setAttribute("aScalar", new BufferAttribute(new Float32Array(nv), 1));
    this.hyperGeo.setIndex(tris.length ? new BufferAttribute(tris, 1) : null);
    // Faces of a polytope are a few panes to look through; a smooth surface from 4D is a solid sheet with fine lines on it.
    const panes = this.hyperEdgeIdx.length > 0 && tris.length / 3 < 4000;
    this.hyperMat.uniforms.uOpacity.value = panes ? 0.26 : 1;
    this.hyperMat.depthWrite = !panes;
    (this.hyperEdgeMesh.material as ShaderMaterial).uniforms.uWidth.value = panes || tris.length === 0 ? 1.7 : 1.05;
    this.projectedFor = "";
  }

  private loadShader(info: ShapeInfo | null) {
    const sh = info?.shader;
    const b = info?.bounds;
    if (!sh) return;
    if (sh.kind === "mandelbrot" || sh.kind === "julia") {
      const [x0, y0, , x1, y1] = b ?? [-2, -2, 0, 2, 2, 0];
      const w = Math.max(x1 - x0, 1e-6);
      const h = Math.max(y1 - y0, 1e-6);
      this.plane.position.set((x0 + x1) / 2, (y0 + y1) / 2, 0);
      this.plane.scale.set(w, h, 1);
      const u = this.planeMat.uniforms;
      const p = sh.params;
      const julia = sh.kind === "julia";
      const [cx, cy, half, iters] = julia ? [p[2], p[3], p[4], p[5]] : [p[0], p[1], p[2], p[3]];
      u.uJulia.value = julia ? 1 : 0;
      u.uC.value.set(julia ? p[0] : 0, julia ? p[1] : 0, 0);
      u.uCenter.value.set(cx, cy, 0);
      u.uPlane.value.set((x0 + x1) / 2, (y0 + y1) / 2, 0);
      u.uScale.value = half / (w / 2);
      u.uIter.value = clamp(iters, 1, 5000);
    } else if (sh.kind === "mandelbulb") {
      const half = b ? Math.max(Math.abs(b[0]), Math.abs(b[3]), Math.abs(b[2]), Math.abs(b[5])) : 1.2;
      this.box.scale.setScalar(half);
      this.box.position.set(0, 0, 0);
      this.boxMat.uniforms.uHalf.value = 1;
      this.boxMat.uniforms.uPower.value = sh.params[0] ?? 8;
      this.boxMat.uniforms.uIter.value = clamp(sh.params[1] ?? 12, 1, 64);
    }
  }

  /** Stand the shape on the table, or float a 4D shape above it. */
  private place() {
    const info = this.info;
    this.body.position.set(0, 0, 0);
    this.body.quaternion.identity();
    const b = info?.bounds;
    if (!info?.ok) return;
    if (b) this.size = Math.max(b[3] - b[0], b[4] - b[1], b[5] - b[2], 1e-3);
    if (info.kind === "space") this.lift = this.framesMode === "body" ? 0 : b ? -b[2] : 0;
    else if (info.kind === "hyper") {
      this.size = this.hyperRadius * 2.2;
      this.lift = this.hyperRadius * 1.25;
    } else this.lift = 0.002;
    this.root.position.set(0, 0, this.lift);
    this.root.updateMatrixWorld(true);
    if (info.kind === "space" && b && this.mesh.count > 0) {
      const cx = (b[0] + b[3]) / 2;
      const cy = (b[1] + b[4]) / 2;
      this.shadow.place(cx, cy, Math.max(b[3] - b[0], b[4] - b[1]) / 2, b[5] - b[2]);
      this.shadow.follow(this.body.matrixWorld);
    }
    this.boxMat.uniforms.uToLocal.value.copy(this.box.matrixWorld).invert();
  }

  /** Put the body or the marker where the animation says, between two frames. */
  private applyFrame(at: number) {
    const n = this.frames.length;
    if (n === 0) return;
    const i = Math.min(n - 1, Math.max(0, Math.floor(at)));
    const j = Math.min(n - 1, i + 1);
    const f = at - i;
    const a = this.frames[i];
    const b = this.frames[j];
    const pos = new Vector3(a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f);
    const q = new Quaternion(a[3], a[4], a[5], a[6]).slerp(new Quaternion(b[3], b[4], b[5], b[6]), f);
    if (this.framesMode === "body") {
      this.body.position.copy(pos);
      this.body.quaternion.copy(q);
      this.root.updateMatrixWorld(true);
      this.shadow.follow(this.body.matrixWorld);
    } else if (this.framesMode === "marker") {
      const len = this.size * 0.28;
      const dir = new Vector3(0, 0, 1).applyQuaternion(q);
      const side = new Vector3(1, 0, 0).applyQuaternion(q);
      const tip = pos.clone().addScaledVector(dir, len);
      const back = tip.clone().addScaledVector(dir, -len * 0.26);
      const w1 = back.clone().addScaledVector(side, len * 0.14);
      const w2 = back.clone().addScaledVector(side, -len * 0.14);
      this.marker.set([...pos.toArray(), ...tip.toArray(), ...tip.toArray(), ...w1.toArray(), ...tip.toArray(), ...w2.toArray()]);
    }
  }

  /** Turn the shape in its own space and project it to three dimensions. */
  private project(s: State) {
    const d = this.hyperDim;
    const src = this.hyperSrc;
    if (d < 3 || src.length === 0) return;
    const ang = [s.ui.hyper[0] + this.angles[0], s.ui.hyper[1] + this.angles[1], s.ui.hyper[2] + this.angles[2], this.angles[3], this.angles[4], this.angles[5]];
    const key = ang.map((a) => a.toFixed(5)).join(",");
    if (key === this.projectedFor) return;
    this.projectedFor = key;
    const nv = src.length / d;
    const R = this.hyperRadius;
    const eye = R * 2.6;
    const pos = this.hyperGeo.getAttribute("position") as BufferAttribute;
    const val = this.hyperGeo.getAttribute("aScalar") as BufferAttribute;
    const P = pos.array as Float32Array;
    const V = val.array as Float32Array;
    const v = new Float64Array(d);
    const cs = PLANES.map((_, i) => [Math.cos(ang[i]), Math.sin(ang[i])]);
    for (let i = 0; i < nv; i++) {
      for (let k = 0; k < d; k++) v[k] = src[i * d + k];
      for (let p = 0; p < PLANES.length; p++) {
        const [a, b] = PLANES[p];
        if (b >= d) continue;
        const [c, sn] = cs[p];
        const x = v[a];
        const y = v[b];
        v[a] = c * x - sn * y;
        v[b] = sn * x + c * y;
      }
      // The colour is the first hidden coordinate, before projection.
      V[i] = d > 3 ? 0.5 + 0.5 * clamp(v[3] / R, -1, 1) : 0.5 + 0.5 * clamp(v[2] / R, -1, 1);
      for (let ax = d - 1; ax >= 3; ax--) {
        const f = eye / Math.max(eye - v[ax], 1e-3);
        for (let k = 0; k < ax; k++) v[k] *= f;
      }
      P[i * 3] = v[0];
      P[i * 3 + 1] = v[1];
      P[i * 3 + 2] = v[2];
    }
    pos.needsUpdate = true;
    val.needsUpdate = true;
    if (this.hyperGeo.getIndex()) this.hyperGeo.computeVertexNormals();
    const e = this.hyperEdgeIdx;
    const ne = e.length / 2;
    const segs = new Float32Array(ne * 6);
    const sc = new Float32Array(ne * 2);
    for (let i = 0; i < ne; i++) {
      const a = e[i * 2];
      const b = e[i * 2 + 1];
      segs.set([P[a * 3], P[a * 3 + 1], P[a * 3 + 2], P[b * 3], P[b * 3 + 1], P[b * 3 + 2]], i * 6);
      // The line shader's heat ramp runs -1..1: the far side of the fourth axis is one colour, the near side the other.
      sc[i * 2] = V[a] * 2 - 1;
      sc[i * 2 + 1] = V[b] * 2 - 1;
    }
    this.hyperEdges.set(segs, sc);
  }

  frame(dt: number, s: State): boolean {
    const info = this.info;
    if (!info?.ok) return false;
    let live = false;
    if (info.kind === "hyper" && this.hyperDim >= 4 && s.ui.hyperSpin && !reducedMotion()) {
      for (let i = 0; i < this.angles.length; i++) this.angles[i] += dt * SPIN[i];
      this.project(s);
      live = true;
    }
    if (s.ui.shapePlaying && this.frames.length > 1) {
      const duration = clamp(this.frames.length / 60, 2, 8);
      this.playT = Math.min(1, this.playT + dt / duration);
      this.applyFrame(this.playT * (this.frames.length - 1));
      if (this.playT >= 1) queueMicrotask(() => actions.setUI({ shapePlaying: false }));
      live = true;
    }
    return live;
  }

  beforeRender() {
    if (this.box.visible) this.boxMat.uniforms.uToLocal.value.copy(this.box.matrixWorld).invert();
  }

  prepare() {
    if (this.shadow.mesh.visible) this.shadow.update(this.stage.renderer);
  }

  private setStyle(name: State["ui"]["style"], now: boolean) {
    this.styleName = name;
    const to = { x: name === "glass" ? 1 : 0, y: name === "clay" ? 1 : 0, z: name === "xray" ? 1 : 0 };
    for (const m of this.glass) {
      const v = m.uniforms.uStyle.value as Vector3;
      gsap.killTweensOf(v);
      if (now || reducedMotion()) v.set(to.x, to.y, to.z);
      else gsap.to(v, { ...to, duration: 0.35, ease: "power2.out", onUpdate: () => this.stage.invalidate() });
    }
  }

  frameModel(s: State, _iso: boolean, animate: boolean) {
    const info = this.info ?? s.shape;
    const kind = info?.kind ?? "space";
    const b = info?.bounds ?? [-1.5, -1.5, 0, 1.5, 1.5, 0];
    let lo = new Vector3(b[0], b[1], b[2] + this.lift);
    let hi = new Vector3(b[3], b[4], b[5] + this.lift);
    if (kind === "hyper") {
      // Frame what the projection actually draws.
      const P = (this.hyperGeo.getAttribute("position")?.array as Float32Array | undefined) ?? new Float32Array(0);
      const r = this.hyperRadius;
      lo = new Vector3(-r, -r, this.lift - r);
      hi = new Vector3(r, r, this.lift + r);
      if (P.length >= 3) {
        lo.set(Infinity, Infinity, Infinity);
        hi.set(-Infinity, -Infinity, -Infinity);
        for (let i = 0; i < P.length; i += 3) {
          lo.min(new Vector3(P[i], P[i + 1], P[i + 2] + this.lift));
          hi.max(new Vector3(P[i], P[i + 1], P[i + 2] + this.lift));
        }
        // It keeps turning: leave room for the other ways round.
        const grow = hi.clone().sub(lo).multiplyScalar(0.12);
        lo.sub(grow);
        hi.add(grow);
      }
    }
    if (kind === "space" && this.framesMode === "body") {
      // A rolling body moves about: frame where it ends up, with room around it.
      const last = this.frames[this.frames.length - 1];
      const half = this.size * 0.55;
      if (last) {
        lo = new Vector3(last[0] - half, last[1] - half, 0);
        hi = new Vector3(last[0] + half, last[1] + half, this.size);
      }
    }
    const c = lo.clone().add(hi).multiplyScalar(0.5);
    const span = hi.clone().sub(lo);
    const pose =
      kind === "flat"
        ? { ...TOP, target: new Vector3(c.x, c.y, 0), dist: this.stage.fit(Math.max(1.5, Math.max(span.x, span.y) * 2.25)) }
        : { ...ISO, target: c, dist: this.stage.fit(Math.max(2, span.length() * 1.9)) };
    this.stage.rig.to(pose, animate ? 1.1 : 0);
  }

  dispose() {
    this.cut.dispose();
    this.cutLine.dispose();
    this.axesAid.dispose();
    this.boxAid.dispose();
    this.corners.geometry.dispose();
    this.mesh.dispose();
    for (const l of this.lines) l.dispose();
    this.shadow.dispose();
    this.hyperGeo.dispose();
    this.hyperEdges.dispose();
    this.marker.dispose();
    this.points.geometry.dispose();
    this.stage.scene.remove(this.root);
    this.stage.scene.remove(this.shadow.mesh);
  }
}
