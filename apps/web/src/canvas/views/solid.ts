// The solid bench: sketch a 2D shape, pull it up into a solid, and read or
// drive its dimensions. Also hosts the slice, unfold and unit-cube studies.

import gsap from "gsap";
import {
  BoxGeometry,
  BufferAttribute,
  BufferGeometry,
  DoubleSide,
  Group as Group3,
  InstancedMesh,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  Plane,
  PlaneGeometry,
  Quaternion,
  ShaderMaterial,
  Vector3,
} from "three";
import { angleText, deg, num, numberPrefs, rad, reducedMotion, short } from "@/lib/format";
import { cubeFragment, cubeVertex } from "@/shaders/cubes";
import { isClosedShape, isDrivable, measureUnit, measureValue, MEASURES, shapeCentre, shapeExtent, measureAnchor } from "@/store/measures";
import type { MeasureId, SolidScene } from "@/store/scene";
import { actions, DRAWING, type State } from "@/store/store";
import { Chan, Group, type ShapeJson } from "@/wasm/forma";
import { AxesAid } from "../aids";
import { FLAT, JsRibbon, MESH, RIBBON, WasmGeometry } from "../buffers";
import { ISO, TOP } from "../rig";
import { GroundShadow } from "../shadow";
import { BEHIND, seenThrough, type Stage, type StagePointer, View } from "../stage";

type P2 = [number, number];
type P3 = [number, number, number];

const flatVertex = /* glsl */ `void main() { gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`;
const flatFragment = /* glsl */ `uniform vec3 uColor; uniform float uOpacity; void main() { gl_FragColor = vec4(uColor, uOpacity); }`;

interface DimSpec {
  id: MeasureId;
  a: P3;
  b: P3;
  /** Unit direction the dimension line is pushed away from the model. */
  out: P3;
  /** A radius is drawn on the model itself, with no witness lines. */
  direct?: boolean;
}

interface Drag {
  kind: "height" | "width" | "depth" | "radius" | "vertex" | "slice" | "stroke" | "draft";
  index?: number;
  y0: number;
  v0: number;
  wpp: number;
}

/** A place on the model or the table that the measuring tool can hold on to. */
interface Grip {
  at: Vector3;
  kind: "corner" | "middle" | "edge" | "face" | "grid";
}

/** Corner points of a rectangle shape, counter-clockwise from the low corner. */
function rectCorners(sh: Extract<ShapeJson, { kind: "rectangle" }>): P2[] {
  const [c, s] = [Math.cos(sh.angle), Math.sin(sh.angle)];
  const at = (u: number, v: number): P2 => [sh.cx + c * u - s * v, sh.cy + s * u + c * v];
  return [at(-sh.w / 2, -sh.d / 2), at(sh.w / 2, -sh.d / 2), at(sh.w / 2, sh.d / 2), at(-sh.w / 2, sh.d / 2)];
}

function regularCorners(sh: Extract<ShapeJson, { kind: "regular" }>): P2[] {
  return Array.from({ length: sh.sides }, (_, i) => {
    const a = sh.rotation + (2 * Math.PI * i) / sh.sides;
    return [sh.cx + sh.r * Math.cos(a), sh.cy + sh.r * Math.sin(a)] as P2;
  });
}

/** Model edges that stand for a measure: used to highlight it and to pick it. */
export function measureEdges(s: SolidScene): { id: MeasureId; a: P3; b: P3 }[] {
  const sh = s.shape;
  if (!sh) return [];
  const h = s.height;
  const out: { id: MeasureId; a: P3; b: P3 }[] = [];
  const ring = (pts: P2[], ids: (MeasureId | null)[]) => {
    pts.forEach((p, i) => {
      const q = pts[(i + 1) % pts.length];
      const id = ids[i % ids.length];
      if (!id) return;
      out.push({ id, a: [p[0], p[1], 0], b: [q[0], q[1], 0] });
      if (h > 0) out.push({ id, a: [p[0], p[1], h], b: [q[0], q[1], h] });
    });
  };
  const posts = (pts: P2[]) => {
    if (h > 0) for (const p of pts) out.push({ id: "height", a: [p[0], p[1], 0], b: [p[0], p[1], h] });
  };
  switch (sh.kind) {
    case "rectangle": {
      const c = rectCorners(sh);
      ring(c, ["width", "depth", "width", "depth"]);
      posts(c);
      break;
    }
    case "triangle": {
      const pts = sh.points as P2[];
      ring(pts, ["sideA", "sideC", "sideB"]);
      posts(pts);
      break;
    }
    case "regular": {
      const c = regularCorners(sh);
      ring(c, ["basePerimeter"]);
      posts(c);
      out.push({ id: "radius", a: [sh.cx, sh.cy, 0], b: [c[0][0], c[0][1], 0] });
      break;
    }
    case "circle":
      out.push({ id: "radius", a: [sh.cx, sh.cy, 0], b: [sh.cx + sh.r, sh.cy, 0] });
      posts([[sh.cx + sh.r, sh.cy]]);
      break;
    case "polygon":
      ring(sh.points as P2[], ["basePerimeter"]);
      posts(sh.points as P2[]);
      break;
    case "spline":
      if (sh.points.length) posts([sh.points[0] as P2]);
      break;
  }
  return out;
}

function distToSegment(px: number, py: number, ax: number, ay: number, bx: number, by: number) {
  const dx = bx - ax;
  const dy = by - ay;
  const len2 = dx * dx + dy * dy;
  const t = len2 > 0 ? Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / len2)) : 0;
  return Math.hypot(px - (ax + dx * t), py - (ay + dy * t));
}

function insidePolygon(p: P2, poly: P2[]) {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [a, b] = [poly[i], poly[j]];
    if (a[1] > p[1] !== b[1] > p[1] && p[0] < ((b[0] - a[0]) * (p[1] - a[1])) / (b[1] - a[1]) + a[0]) inside = !inside;
  }
  return inside;
}

export class SolidView extends View {
  private root = new Group3();
  private solid: WasmGeometry;
  private footprint: WasmGeometry;
  private edges: WasmGeometry;
  private ink: WasmGeometry;
  private section: WasmGeometry;
  private sectionLine: WasmGeometry;
  private net: WasmGeometry;
  private netLine: WasmGeometry;

  private glassBack: Mesh;
  private glassFront: Mesh;
  private footMesh: Mesh;
  private edgeMesh: Mesh;
  private inkMesh: Mesh;
  private sectionMesh: Mesh;
  private sectionLineMesh: Mesh;
  private slicePlane: Mesh;
  private netMesh: Mesh;
  private netLineMesh: Mesh;
  private cubes: InstancedMesh | null = null;
  private cubeMat: ShaderMaterial;
  private depthMat: MeshBasicMaterial;
  private depthMesh: Mesh;
  private glintMesh: Mesh;
  private hiddenMesh: Mesh;
  /** The two upright lines where a round wall turns out of sight. They move with the camera. */
  private limb = new JsRibbon();
  private limbMesh: Mesh;
  private shadow: GroundShadow;
  private styleName = "glass";
  private cubeInfo = { count: 0, per_layer: 0, layers: 0 };

  private dims = new JsRibbon();
  private dimsHot = new JsRibbon();
  private stroke = new JsRibbon();
  private dimMesh: Mesh;
  private dimHotMesh: Mesh;
  private strokeMesh: Mesh;
  /** The measuring tool's line, and the x, y and z steps that make it up. */
  private rule = new JsRibbon();
  private ruleSteps = new JsRibbon();
  private ruleMesh: Mesh;
  private ruleStepMesh: Mesh;
  private held: { a: Vector3; b: Vector3 | null; done: boolean } | null = null;
  /** The angle tool: an arm, the corner, the other arm. */
  private protractor = new JsRibbon();
  private protractorMesh: Mesh;
  private turn: { pts: Vector3[]; hover: Vector3 | null } | null = null;
  private axesAid: AxesAid;
  private draftFrom: P2 = [0, 0];
  private draft: ShapeJson | null = null;

  private glassMats: ShaderMaterial[];
  private inkMat: ShaderMaterial;
  private footMat: ShaderMaterial;
  private strokeMat: ShaderMaterial;

  private drag: Drag | null = null;
  private strokePts: number[] = [];
  private pressure = 0.5;
  private state: State | null = null;
  private dimSpecs: DimSpec[] = [];
  private lastWpp = 0;
  private keyCubes = "";

  constructor(stage: Stage) {
    super(stage);
    const core = stage.core;
    this.root.visible = false;
    stage.scene.add(this.root);

    this.solid = new WasmGeometry(core, Group.Solid, MESH);
    this.footprint = new WasmGeometry(core, Group.Footprint, FLAT);
    this.edges = new WasmGeometry(core, Group.Edges, RIBBON);
    this.ink = new WasmGeometry(core, Group.Ink, RIBBON);
    this.section = new WasmGeometry(core, Group.Section, FLAT);
    this.sectionLine = new WasmGeometry(core, Group.SectionLine, RIBBON);
    this.net = new WasmGeometry(core, Group.Unfold, MESH);
    this.netLine = new WasmGeometry(core, Group.UnfoldLine, RIBBON);

    const flat = (color: "glass" | "amber", opacity: number) => {
      const m = new ShaderMaterial({
        vertexShader: flatVertex,
        fragmentShader: flatFragment,
        transparent: true,
        depthWrite: false,
        side: DoubleSide,
        uniforms: { uColor: { value: new Vector3() }, uOpacity: { value: opacity } },
      });
      stage.onTheme((t) => m.uniforms.uColor.value.set(...t[color]));
      return m;
    };
    const add = (mesh: Mesh, order: number) => {
      mesh.frustumCulled = false;
      mesh.renderOrder = order;
      this.root.add(mesh);
      return mesh;
    };

    this.shadow = new GroundShadow(this.solid.geometry);
    stage.onTheme((t) => this.shadow.theme(t));
    seenThrough(add(this.shadow.mesh, -8));

    this.footMat = flat("glass", 0.13);
    this.footMesh = add(new Mesh(this.footprint.geometry, this.footMat), 0);
    seenThrough(this.footMesh);
    this.inkMat = stage.lineMaterial("ink", 2, "ink");
    this.inkMesh = add(new Mesh(this.ink.geometry, this.inkMat), 6);

    const back = stage.glassMaterial(true);
    const front = stage.glassMaterial(false);
    this.glassMats = [back, front];
    this.glassBack = add(new Mesh(this.solid.geometry, back), 2);
    seenThrough(this.glassBack);
    // Depth goes down after everything inside the block and before its edges, so
    // an edge knows whether it is in front of the block or behind it.
    this.depthMat = stage.depthMaterial();
    this.depthMesh = add(new Mesh(this.solid.geometry, this.depthMat), 4.5);
    seenThrough(this.depthMesh);
    this.glassFront = add(new Mesh(this.solid.geometry, front), 4.8);
    const glint = stage.lineMaterial("pool", 9, "plain", { soft: true, depth: "front", opacity: 0.7 });
    stage.onTheme((t) => {
      glint.uniforms.uColor.value.set(...(t.dark ? t.glass : t.pool));
      glint.uniforms.uOpacity.value = t.dark ? 0.42 : 0.75;
    });
    this.glintMesh = add(new Mesh(this.edges.geometry, glint), 5);
    this.hiddenMesh = add(new Mesh(this.edges.geometry, stage.lineMaterial("ink2", 1.1, "plain", { depth: "hidden", opacity: 0.6, dash: 7 })), 5.1);
    this.edgeMesh = add(new Mesh(this.edges.geometry, stage.lineMaterial("ink", 1.6, "plain", { depth: "front" })), 5.2);

    this.slicePlane = add(new Mesh(new PlaneGeometry(1, 1), flat("amber", 0.1)), 4);
    this.sectionMesh = add(new Mesh(this.section.geometry, flat("amber", 0.4)), 4);
    this.sectionLineMesh = add(new Mesh(this.sectionLine.geometry, stage.lineMaterial("amber", 2.5)), 7);

    this.limbMesh = add(new Mesh(this.limb.geometry, stage.lineMaterial("ink", 1.6)), 5.2);
    this.limbMesh.visible = false;

    const netMat = stage.glassMaterial(false, 0.4);
    netMat.side = DoubleSide;
    this.netMesh = add(new Mesh(this.net.geometry, netMat), 3);
    this.netLineMesh = add(new Mesh(this.netLine.geometry, stage.lineMaterial("ink", 1.5)), 5);

    this.dimMesh = add(new Mesh(this.dims.geometry, stage.lineMaterial("ink2", 1)), 8);
    this.dimHotMesh = add(new Mesh(this.dimsHot.geometry, stage.lineMaterial("amber", 2.5)), 9);
    this.strokeMat = stage.lineMaterial("ink", 2.5);
    this.strokeMesh = add(new Mesh(this.stroke.geometry, this.strokeMat), 10);
    this.ruleStepMesh = add(new Mesh(this.ruleSteps.geometry, stage.lineMaterial("amber", 1.2, "plain", { dash: 6, opacity: 0.85 })), 11);
    this.ruleMesh = add(new Mesh(this.rule.geometry, stage.lineMaterial("amber", 2.4)), 12);
    this.ruleMesh.visible = this.ruleStepMesh.visible = false;
    this.protractorMesh = add(new Mesh(this.protractor.geometry, stage.lineMaterial("amber", 2.2)), 12);
    this.protractorMesh.visible = false;
    this.axesAid = new AxesAid(stage, this.root, "solid", 7);

    this.cubeMat = new ShaderMaterial({
      vertexShader: cubeVertex,
      fragmentShader: cubeFragment,
      transparent: true,
      uniforms: { uTint: { value: new Vector3() }, uRim: { value: new Vector3(1, 1, 1) }, uInk: { value: new Vector3() }, uUnit: { value: 1 }, uDark: { value: 0 } },
    });
    stage.onTheme((t) => {
      const u = this.cubeMat.uniforms;
      u.uTint.value.set(...t.glass);
      u.uInk.value.set(...(t.dark ? t.vignette : t.ink));
      u.uDark.value = t.dark ? 1 : 0;
    });
  }

  enter() {
    this.root.visible = true;
  }

  exit() {
    this.root.visible = false;
    this.stage.overlay.clear("solid:");
    this.stage.overlay.tether = null;
  }

  // ---------------------------------------------------------------- sync --

  sync(s: State, prev: State | null) {
    this.state = s;
    const solid = s.scene.solid;
    const closed = isClosedShape(solid.shape);
    const has = closed && s.metrics.solid;
    const revChanged = !prev || prev.rev !== s.rev;

    if (revChanged) {
      this.footprint.sync();
      this.ink.sync();
      this.solid.sync();
      this.edges.sync();
      this.solid.geometry.boundingSphere = null;
    }

    const view = has ? solid.view : "none";
    const unfolding = view === "unfold" && solid.unfold > 1e-4;
    const body = has && !unfolding;
    this.footMesh.visible = closed;
    this.inkMesh.visible = closed && !body;
    this.glassBack.visible = this.glassFront.visible = this.depthMesh.visible = body;
    this.edgeMesh.visible = this.glintMesh.visible = this.hiddenMesh.visible = body;
    this.shadow.mesh.visible = body;
    this.strokeMesh.visible = !this.stroke.empty;

    // Open strokes (a line, a curve) are drawn as they are.
    if (solid.shape && !closed) this.showOpen(solid.shape);

    // Study views.
    this.slicePlane.visible = this.sectionMesh.visible = this.sectionLineMesh.visible = view === "slice";
    if (view === "slice") this.updateSlice(solid);
    this.netMesh.visible = this.netLineMesh.visible = unfolding;
    if (view === "unfold") {
      this.stage.core.engine.unfold(solid.unfold, solid.star);
      this.net.sync();
      this.netLine.sync();
    }
    this.updateCubes(solid, view === "cubes");

    // Highlights.
    const hot = s.ui.hot;
    const whole = hot === "volume" || hot === "surfaceArea" || hot === "lateralArea";
    // Studies look inside the block, so there the glass is thin and bends nothing.
    const inside = view === "cubes" || view === "slice";
    if (s.ui.style !== this.styleName || !prev) this.setStyle(s.ui.style, !prev);
    const bends = body && !inside && s.ui.style === "glass";
    this.stage.refracting = bends;
    const extent = solid.shape ? shapeExtent(solid.shape) : 1;
    for (const m of this.glassMats) {
      const u = m.uniforms;
      u.uSelect.value = whole ? 1 : 0;
      u.uOpacity.value = view === "cubes" ? 0.05 : view === "slice" ? 0.12 : 0.22;
      u.uBend.value = bends ? Math.min(extent * 1.15, solid.height * 1.1 + 0.3) : 0;
      u.uTop.value = Math.max(solid.height, 1e-3);
      const c = solid.shape ? shapeCentre(solid.shape) : [0, 0];
      u.uRound.value.set(c[0], c[1], solid.shape?.kind === "circle" ? 1 : 0);
      u.uRoom.value = Math.max(extent, solid.height * 0.5) * 2.3;
    }
    // Through glass the far edges are seen bent with everything else behind it.
    if (bends) this.hiddenMesh.layers.set(BEHIND);
    else this.hiddenMesh.layers.set(0);
    if (s.ui.style === "clay" && !inside) this.hiddenMesh.visible = false;
    if (revChanged && body && solid.shape) {
      const c = shapeCentre(solid.shape);
      this.shadow.place(c[0], c[1], extent, solid.height);
    }
    this.footMat.uniforms.uOpacity.value = hot === "baseArea" ? 0.42 : 0.13;
    this.footMat.uniforms.uColor.value.set(...(hot === "baseArea" ? this.stage.theme.amber : this.stage.theme.glass));

    // Ink-draw reveal for a new outline.
    if (prev && prev.ui.inkRev !== s.ui.inkRev && closed) {
      const u = this.inkMat.uniforms.uReveal;
      gsap.killTweensOf(u);
      if (reducedMotion()) u.value = 1;
      else gsap.fromTo(u, { value: 0 }, { value: 1, duration: 0.75, ease: "power2.out", onUpdate: () => this.stage.invalidate() });
    }

    // The signature move: tilt from the drafting view into 3D as the solid rises.
    if (prev && prev.ui.frameRev === s.ui.frameRev && prev.scene.mode === "solid") {
      const had = prev.metrics.solid;
      if (!had && has && this.stage.rig.flat) this.tilt(s, true);
      else if (had && !s.metrics.solid && !this.stage.rig.flat && closed) this.tilt(s, false);
    }


    if (prev && prev.ui.tool !== s.ui.tool) this.dropAids();
    if (revChanged && this.held) this.dropAids();

    this.buildDimSpecs(s);
    this.syncLabels(s);
    this.syncHandles(s);
    this.syncTether(s);
    this.layoutDims(true);
    if (!s.ui.armed) this.stage.overlay.clear("solid:pick");
    this.stage.renderer.domElement.style.cursor = DRAWING.has(s.ui.tool) || s.ui.tool === "measure" || s.ui.tool === "angle" ? "crosshair" : s.ui.armed ? "copy" : "";
    const reach = Math.max(solid.shape ? shapeExtent(solid.shape) + Math.hypot(...shapeCentre(solid.shape)) : 3, solid.height, 3);
    this.axesAid.show(s.ui.layers.axes, reach * 1.15);
    if (this.turn) this.layoutProtractor();
  }

  prepare() {
    this.shadow.update(this.stage.renderer);
  }

  private setStyle(name: State["ui"]["style"], now: boolean) {
    this.styleName = name;
    const to = { x: name === "glass" ? 1 : 0, y: name === "clay" ? 1 : 0, z: name === "xray" ? 1 : 0 };
    for (const m of this.glassMats) {
      const v = m.uniforms.uStyle.value as Vector3;
      gsap.killTweensOf(v);
      if (now || reducedMotion()) v.set(to.x, to.y, to.z);
      else gsap.to(v, { ...to, duration: 0.35, ease: "power2.out", onUpdate: () => this.stage.invalidate() });
    }
  }

  private tilt(s: State, up: boolean) {
    const sh = s.scene.solid.shape;
    if (!sh) return;
    const c = shapeCentre(sh);
    const r = Math.max(shapeExtent(sh), 3);
    this.stage.rig.to({ ...(up ? ISO : TOP), target: new Vector3(c[0], c[1], up ? 1.5 : 0), dist: Math.max(this.stage.rig.dist, this.stage.fit(r * 6.5)) }, 1.15, "power3.inOut");
  }

  frameModel(s: State, iso: boolean, animate: boolean) {
    const solid = s.scene.solid;
    const sh = solid.shape;
    const c = sh ? shapeCentre(sh) : ([0, 0] as P2);
    const h = solid.height;
    const r = Math.max(sh ? shapeExtent(sh) : 4.5, h * 0.62, 3);
    let pose = {
      ...(iso ? ISO : TOP),
      target: new Vector3(c[0], c[1], iso ? h * 0.42 : 0),
      dist: this.stage.fit(iso ? Math.max(11, r * 5.5) : Math.max(13, r * 6.2)),
    };
    if (solid.view === "unfold" && s.metrics.solid) {
      // Frame the whole net, looking down on it more steeply than on the solid.
      const core = this.stage.core;
      core.engine.unfold(1, solid.star);
      const p = core.f32(Group.Unfold, Chan.Positions);
      let [x0, x1, y0, y1] = [Infinity, -Infinity, Infinity, -Infinity];
      for (let i = 0; i < p.length; i += 3) {
        x0 = Math.min(x0, p[i]);
        x1 = Math.max(x1, p[i]);
        y0 = Math.min(y0, p[i + 1]);
        y1 = Math.max(y1, p[i + 1]);
      }
      core.engine.unfold(solid.unfold, solid.star);
      pose = { az: ISO.az, polar: 0.62, target: new Vector3((x0 + x1) / 2, (y0 + y1) / 2, 0), dist: this.stage.fit(Math.max(16, Math.max(x1 - x0, y1 - y0) * 2.1)) };
    }
    if (animate) this.stage.rig.to(pose, 1.1);
    else this.stage.rig.to(pose, 0);
  }

  private showOpen(shape: ShapeJson) {
    const z = 0;
    if (shape.kind === "line") {
      this.stroke.set([shape.a[0], shape.a[1], z, shape.b[0], shape.b[1], z]);
    } else if (shape.kind === "spline") {
      const pts = this.stage.core.engine.spline(Float64Array.from(shape.points.flat()), false);
      const xyz: number[] = [];
      for (let i = 0; i < pts.length; i += 2) xyz.push(pts[i], pts[i + 1], z);
      this.stroke.path(xyz);
    }
    this.strokeMat.uniforms.uWidth.value = 2;
    this.strokeMesh.visible = true;
  }

  private slicePose(solid: SolidScene): { p: P3; n: P3 } {
    const c = solid.shape ? shapeCentre(solid.shape) : ([0, 0] as P2);
    const tilt = rad(solid.slice.tilt);
    const yaw = rad(solid.slice.yaw);
    return {
      p: [c[0], c[1], solid.slice.z * solid.height],
      n: [Math.sin(tilt) * Math.cos(yaw), Math.sin(tilt) * Math.sin(yaw), Math.cos(tilt)],
    };
  }

  private updateSlice(solid: SolidScene) {
    const { p, n } = this.slicePose(solid);
    this.stage.core.slice(p, n);
    this.section.sync();
    this.sectionLine.sync();
    const size = Math.max(shapeExtent(solid.shape!), solid.height * 0.6) * 2.6;
    this.slicePlane.position.set(p[0], p[1], p[2]);
    this.slicePlane.quaternion.copy(new Quaternion().setFromUnitVectors(new Vector3(0, 0, 1), new Vector3(n[0], n[1], n[2])));
    this.slicePlane.scale.set(size, size, 1);
  }

  private updateCubes(solid: SolidScene, on: boolean) {
    if (!on) {
      if (this.cubes) this.cubes.visible = false;
      this.keyCubes = "";
      return;
    }
    const key = `${this.state!.rev}:${solid.cubeUnit}`;
    if (key !== this.keyCubes) {
      this.keyCubes = key;
      this.cubeInfo = this.stage.core.fillCubes(solid.cubeUnit);
      const centres = this.stage.core.f32(Group.Cubes, Chan.Positions);
      if (this.cubes) {
        this.root.remove(this.cubes);
        this.cubes.dispose();
      }
      const side = solid.cubeUnit * 0.94;
      this.cubes = new InstancedMesh(new BoxGeometry(side, side, side), this.cubeMat, Math.max(1, this.cubeInfo.count));
      this.cubes.frustumCulled = false;
      this.cubes.renderOrder = 1;
      this.cubeMat.uniforms.uUnit.value = solid.cubeUnit;
      const m = new Matrix4();
      for (let i = 0; i < this.cubeInfo.count; i++) {
        m.makeTranslation(centres[i * 3], centres[i * 3 + 1], centres[i * 3 + 2]);
        this.cubes.setMatrixAt(i, m);
      }
      this.cubes.instanceMatrix.needsUpdate = true;
      this.root.add(this.cubes);
    }
    if (this.cubes) {
      const layers = Math.max(0, Math.min(this.cubeInfo.layers, Math.round(solid.peel)));
      this.cubes.count = layers * this.cubeInfo.per_layer;
      this.cubes.visible = this.cubes.count > 0;
    }
  }

  // ---------------------------------------------------------- dimensions --

  private buildDimSpecs(s: State) {
    const solid = s.scene.solid;
    const sh = solid.shape;
    const specs: DimSpec[] = [];
    this.dimSpecs = specs;
    if (!sh || !isClosedShape(sh) || DRAWING.has(s.ui.tool) || !s.ui.layers.dims) return;
    const h = solid.height;
    const c = shapeCentre(sh);
    const away = (p: P2, q: P2): P3 => {
      // Outward normal of edge pq, pointing away from the centre.
      let nx = q[1] - p[1];
      let ny = -(q[0] - p[0]);
      const len = Math.hypot(nx, ny) || 1;
      nx /= len;
      ny /= len;
      const mid = [(p[0] + q[0]) / 2 - c[0], (p[1] + q[1]) / 2 - c[1]];
      return nx * mid[0] + ny * mid[1] < 0 ? [-nx, -ny, 0] : [nx, ny, 0];
    };
    // The height stands on the silhouette: the corner farthest to screen-right, pushed further right.
    const e = this.stage.rig.camera.matrixWorld.elements;
    const rl = Math.hypot(e[0], e[1]) || 1;
    const right: P2 = [e[0] / rl, e[1] / rl];
    const post = (pts: P2[]) => {
      // An unfolded net has no height to show.
      if (h <= 0 || !pts.length || (solid.view === "unfold" && solid.unfold > 0.01)) return;
      const p = pts.reduce((best, q) => (q[0] * right[0] + q[1] * right[1] > best[0] * right[0] + best[1] * right[1] ? q : best), pts[0]);
      specs.push({ id: "height", a: [p[0], p[1], 0], b: [p[0], p[1], h], out: [right[0], right[1], 0] });
    };
    const edge = (id: MeasureId, p: P2, q: P2) => specs.push({ id, a: [p[0], p[1], 0], b: [q[0], q[1], 0], out: away(p, q) });
    switch (sh.kind) {
      case "rectangle": {
        const k = rectCorners(sh);
        edge("width", k[0], k[1]);
        edge("depth", k[1], k[2]);
        post(k);
        break;
      }
      case "circle":
        specs.push({ id: "radius", a: [sh.cx, sh.cy, 0], b: [sh.cx + sh.r, sh.cy, 0], out: [0, 1, 0], direct: true });
        post([[sh.cx + right[0] * sh.r, sh.cy + right[1] * sh.r]]);
        break;
      case "regular": {
        const k = regularCorners(sh);
        specs.push({ id: "radius", a: [sh.cx, sh.cy, 0], b: [k[0][0], k[0][1], 0], out: [0, 1, 0], direct: true });
        post(k);
        break;
      }
      case "triangle": {
        const p = sh.points as P2[];
        edge("sideA", p[0], p[1]);
        edge("sideB", p[0], p[2]);
        edge("sideC", p[1], p[2]);
        post(p);
        break;
      }
      case "polygon":
      case "spline": {
        post(sh.points as P2[]);
        break;
      }
    }
  }

  private symbolFor(s: State, id: MeasureId): string {
    for (const eq of s.scene.solid.equations) {
      for (const [name, m] of Object.entries(eq.bind)) if (m === id) return name;
    }
    const fallback: Partial<Record<MeasureId, string>> = { width: "w", depth: "d", height: "h", radius: "r", sideA: "a", sideB: "b", sideC: "c", angleC: "C" };
    return fallback[id] ?? "";
  }

  private dimLabel(id: MeasureId): HTMLElement {
    return this.stage.overlay.ensure(`solid:dim:${id}`, () => {
      const el = document.createElement("label");
      el.className = "dim";
      el.dataset.testid = `dim-${id}`;
      const sym = document.createElement("span");
      sym.className = "sym";
      const input = document.createElement("input");
      input.inputMode = "decimal";
      input.autocomplete = "off";
      input.spellcheck = false;
      input.setAttribute("aria-label", MEASURES[id].name);
      const unit = document.createElement("span");
      unit.className = "unit";
      el.append(sym, input, unit);
      const commit = () => {
        const raw = input.value.trim();
        if (raw !== (input.dataset.shown ?? "")) this.commitDim(id, raw);
      };
      input.addEventListener("focus", () => {
        actions.setUI({ hot: id });
        input.select();
      });
      input.addEventListener("blur", () => {
        commit();
        actions.setUI({ hot: null });
      });
      input.addEventListener("keydown", (e) => {
        e.stopPropagation();
        if (e.key === "Enter") input.blur();
        if (e.key === "Escape") {
          input.value = input.dataset.shown ?? "";
          input.blur();
        }
      });
      return el;
    });
  }

  /** A value typed into a dimension callout: a number, an expression, or a function of t. */
  private commitDim(id: MeasureId, raw: string) {
    const s = this.state!;
    const solid = s.scene.solid;
    const angle = MEASURES[id].kind === "angle";
    if (solid.locks[id]) {
      actions.notify(`The ${MEASURES[id].name} is locked. Unlock it in the panel to change it.`, "warn");
      return actions.mutateSolid((x) => ({ ...x }));
    }
    let value = Number(raw.replace(",", "."));
    if (!Number.isFinite(value) || raw === "") {
      const p = this.stage.core.parse(raw);
      const vars = p.ok ? (p.vars ?? []) : ["?"];
      if (p.ok && vars.length === 1 && vars[0] === "t") {
        actions.setDriver(id, raw);
        actions.setTime(s.scene.t);
        return;
      }
      value = p.ok && vars.length === 0 ? this.stage.core.evaluate(raw, {}) : NaN;
    }
    if (!Number.isFinite(value) || value < 0 || (value === 0 && id !== "height")) {
      actions.notify(`"${raw}" is not a length. Type a positive number, or an expression of t such as 4 + 2*sin(t).`, "warn");
      return actions.mutateSolid((x) => ({ ...x }));
    }
    if (solid.drivers[id]) actions.setDriver(id, null);
    actions.setMeasure(id, angle && numberPrefs().angle !== "rad" ? rad(value) : value, { label: `Set ${MEASURES[id].name}` });
  }

  private syncLabels(s: State) {
    const solid = s.scene.solid;
    const overlay = this.stage.overlay;
    const keep = new Set<string>();
    const ids = new Set(this.dimSpecs.map((d) => d.id));
    if (solid.shape?.kind === "triangle" && !DRAWING.has(s.ui.tool) && s.ui.layers.dims) ids.add("angleC");
    for (const id of ids) {
      const key = `solid:dim:${id}`;
      keep.add(key);
      const el = this.dimLabel(id);
      const input = el.querySelector("input")!;
      const value = measureValue(solid, s.metrics, id, s.scene.t);
      const isAngle = MEASURES[id].kind === "angle";
      const radians = isAngle && numberPrefs().angle === "rad";
      const shown = isAngle ? (radians ? short(value, 3) : short(deg(value), 1)) : short(value, 2);
      if (document.activeElement !== input) {
        input.value = shown;
        input.size = Math.max(1, shown.length);
      }
      input.dataset.shown = shown;
      input.readOnly = !isDrivable(solid.shape, id);
      (el.children[0] as HTMLElement).textContent = this.symbolFor(s, id);
      (el.children[2] as HTMLElement).textContent = radians ? "rad" : measureUnit(id, solid.unit);
      el.dataset.hot = String(s.ui.hot === id);
      el.dataset.driven = String(!!solid.drivers[id]);
      el.title = solid.drivers[id] ? `Driven by ${solid.drivers[id]}` : "";
    }
    overlay.prune("solid:dim:", keep);
  }

  /** Dimension lines keep a fixed size on screen, so they are rebuilt as the camera moves. */
  private layoutDims(force: boolean) {
    const s = this.state;
    if (!s) return;
    const wpp = this.stage.wpp;
    if (!force && Math.abs(wpp - this.lastWpp) < 1e-9) return;
    this.lastWpp = wpp;
    const overlay = this.stage.overlay;
    const off = 34 * wpp;
    const tick = 5 * wpp;
    const ink: number[] = [];
    const hot: number[] = [];
    for (const d of this.dimSpecs) {
      const target = s.ui.hot === d.id ? hot : ink;
      const [a, b, o] = [d.a, d.b, d.out];
      if (d.direct) {
        target.push(...a, ...b);
        overlay.place(`solid:dim:${d.id}`, (a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2, 0, -14);
        continue;
      }
      const a1: P3 = [a[0] + o[0] * off, a[1] + o[1] * off, a[2] + o[2] * off];
      const b1: P3 = [b[0] + o[0] * off, b[1] + o[1] * off, b[2] + o[2] * off];
      const ext = (p: P3, k: number): P3 => [p[0] + o[0] * k, p[1] + o[1] * k, p[2] + o[2] * k];
      // Witness lines, with a gap at the model and a short overrun.
      target.push(...ext(a, 5 * wpp), ...ext(a, off + 6 * wpp), ...ext(b, 5 * wpp), ...ext(b, off + 6 * wpp));
      target.push(...a1, ...b1);
      // Architectural ticks: a 45 degree slash where the lines cross.
      const len = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]) || 1;
      const dir = [(b[0] - a[0]) / len, (b[1] - a[1]) / len, (b[2] - a[2]) / len];
      const t: P3 = [(dir[0] + o[0]) * tick, (dir[1] + o[1]) * tick, (dir[2] + o[2]) * tick];
      for (const p of [a1, b1]) target.push(p[0] - t[0], p[1] - t[1], p[2] - t[2], p[0] + t[0], p[1] + t[1], p[2] + t[2]);
      overlay.place(`solid:dim:${d.id}`, (a1[0] + b1[0]) / 2, (a1[1] + b1[1]) / 2, (a1[2] + b1[2]) / 2);
    }

    // Angle C: an arc at the first corner, or the square mark of a right angle.
    const sh = s.scene.solid.shape;
    if (sh?.kind === "triangle" && !DRAWING.has(s.ui.tool) && s.ui.layers.dims) {
      const [p0, p1, p2] = sh.points as P2[];
      const a0 = Math.atan2(p1[1] - p0[1], p1[0] - p0[0]);
      let a1 = Math.atan2(p2[1] - p0[1], p2[0] - p0[0]);
      while (a1 - a0 > Math.PI) a1 -= 2 * Math.PI;
      while (a1 - a0 < -Math.PI) a1 += 2 * Math.PI;
      const r = 16 * wpp;
      const target = s.ui.hot === "angleC" ? hot : ink;
      const at = (ang: number, k = 1): P3 => [p0[0] + Math.cos(ang) * r * k, p0[1] + Math.sin(ang) * r * k, 0];
      if (Math.abs(Math.abs(a1 - a0) - Math.PI / 2) < 1e-6) {
        const corner: P3 = [p0[0] + (Math.cos(a0) + Math.cos(a1)) * r * 0.7, p0[1] + (Math.sin(a0) + Math.sin(a1)) * r * 0.7, 0];
        target.push(...at(a0, 0.7), ...corner, ...corner, ...at(a1, 0.7));
      } else {
        const n = 10;
        for (let i = 0; i < n; i++) target.push(...at(a0 + ((a1 - a0) * i) / n), ...at(a0 + ((a1 - a0) * (i + 1)) / n));
      }
      const mid = (a0 + a1) / 2;
      overlay.place("solid:dim:angleC", p0[0], p0[1], 0, Math.cos(mid) * 44, -Math.sin(mid) * 44);
    }

    // The model edges of the highlighted measure, in amber.
    if (s.ui.hot) for (const e of measureEdges(s.scene.solid)) if (e.id === s.ui.hot) hot.push(...e.a, ...e.b);

    this.dims.set(ink, new Array((ink.length / 6) * 2).fill(0));
    this.dimsHot.set(hot, new Array((hot.length / 6) * 2).fill(0));
    this.dimMesh.visible = ink.length > 0;
    this.dimHotMesh.visible = hot.length > 0;
  }

  private layoutLimb(s: State) {
    const sh = s.scene.solid.shape;
    const show = sh?.kind === "circle" && this.edgeMesh.visible && this.stage.rig.polar > 0.12;
    this.limbMesh.visible = show;
    if (!show || sh?.kind !== "circle") return;
    const eye = this.stage.rig.camera.position;
    const [dx, dy] = [eye.x - sh.cx, eye.y - sh.cy];
    const far = Math.hypot(dx, dy);
    if (far <= sh.r) {
      this.limbMesh.visible = false;
      return;
    }
    const toward = Math.atan2(dy, dx);
    const spread = Math.acos(sh.r / far);
    const h = s.scene.solid.height;
    this.limb.set(
      [toward + spread, toward - spread].flatMap((a) => {
        const [x, y] = [sh.cx + sh.r * Math.cos(a), sh.cy + sh.r * Math.sin(a)];
        return [x, y, 0, x, y, h];
      }),
      [0, 0, 0, 0],
    );
  }

  beforeRender(s: State) {
    this.layoutLimb(s);
    this.buildDimSpecs(s);
    this.layoutDims(true);
    // The arc keeps its size on screen as the view zooms.
    if (this.turn && Math.abs(this.stage.wpp - this.lastWpp) > 1e-12) this.layoutProtractor();
  }

  // ------------------------------------------------------------- handles --

  private handle(id: string, label: string, shape: "round" | "square", onDown: (e: PointerEvent) => Drag | null, onKey?: (dx: number, dy: number) => void): HTMLElement {
    return this.stage.overlay.ensure(`solid:handle:${id}`, () => {
      const el = document.createElement("button");
      el.type = "button";
      el.className = "handle";
      el.dataset.shape = shape;
      el.dataset.testid = `handle-${id}`;
      el.setAttribute("aria-label", label);
      el.addEventListener("pointerdown", (e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        e.stopPropagation();
        el.setPointerCapture(e.pointerId);
        el.dataset.hot = "true";
        this.drag = onDown(e);
      });
      el.addEventListener("pointermove", (e) => {
        if (this.drag && el.hasPointerCapture(e.pointerId)) this.dragTo(e.clientX, e.clientY, e.altKey);
      });
      const end = (e: PointerEvent) => {
        if (!el.hasPointerCapture(e.pointerId)) return;
        el.releasePointerCapture(e.pointerId);
        el.dataset.hot = "false";
        this.endDrag();
      };
      el.addEventListener("pointerup", end);
      el.addEventListener("pointercancel", end);
      el.addEventListener("keydown", (e) => {
        const step = e.shiftKey ? 0.1 : 1;
        const k: Record<string, [number, number]> = { ArrowUp: [0, step], ArrowDown: [0, -step], ArrowRight: [step, 0], ArrowLeft: [-step, 0] };
        if (k[e.key] && onKey) {
          e.preventDefault();
          e.stopPropagation();
          onKey(k[e.key][0], k[e.key][1]);
        }
      });
      return el;
    });
  }

  private syncHandles(s: State) {
    const overlay = this.stage.overlay;
    const solid = s.scene.solid;
    const sh = solid.shape;
    const keep = new Set<string>();
    const show = sh && isClosedShape(sh) && (s.ui.tool === "select" || s.ui.tool === "pull") && !s.ui.armed && !(solid.view === "unfold" && solid.unfold > 0.01);
    if (show && sh) {
      const c = shapeCentre(sh);
      const h = solid.height;
      const put = (id: string, x: number, y: number, z: number) => {
        keep.add(`solid:handle:${id}`);
        overlay.place(`solid:handle:${id}`, x, y, z);
      };
      const nudge = (id: MeasureId) => (dx: number, dy: number) => {
        const v = measureValue(this.state!.scene.solid, this.state!.metrics, id, 0) + (dx || dy);
        actions.setMeasure(id, Math.max(id === "height" ? 0 : 0.1, v), { label: `Nudge ${MEASURES[id].name}`, key: `key:${id}` });
      };

      this.handle("height", "Pull height. Arrow keys change it by one unit.", "square", (e) => this.begin("height", e), nudge("height"));
      put("height", c[0], c[1], h);

      if (s.ui.tool === "select") {
        if (sh.kind === "rectangle") {
          const [cs, sn] = [Math.cos(sh.angle), Math.sin(sh.angle)];
          this.handle("width", "Width. Arrow keys change it by one unit.", "round", (e) => this.begin("width", e), nudge("width"));
          put("width", sh.cx + (cs * sh.w) / 2, sh.cy + (sn * sh.w) / 2, 0);
          this.handle("depth", "Depth. Arrow keys change it by one unit.", "round", (e) => this.begin("depth", e), nudge("depth"));
          put("depth", sh.cx - (sn * sh.d) / 2, sh.cy + (cs * sh.d) / 2, 0);
        } else if (sh.kind === "circle" || sh.kind === "regular") {
          const a = sh.kind === "regular" ? sh.rotation : 0;
          this.handle("radius", "Radius. Arrow keys change it by one unit.", "round", (e) => this.begin("radius", e), nudge("radius"));
          put("radius", sh.cx + Math.cos(a) * sh.r, sh.cy + Math.sin(a) * sh.r, 0);
        } else if (sh.kind === "triangle" || sh.kind === "polygon") {
          sh.points.forEach((p, i) => {
            this.handle(
              `v${i}`,
              `Corner ${i + 1}. Arrow keys move it.`,
              "round",
              (e) => this.begin("vertex", e, i),
              (dx, dy) => this.moveVertex(i, [p[0] + dx, p[1] + dy], `key:v${i}`),
            );
            put(`v${i}`, p[0], p[1], 0);
          });
        }
        if (solid.view === "slice" && h > 0) {
          this.handle("slice", "Cutting plane height. Arrow keys move it.", "square", (e) => this.begin("slice", e), (_dx, dy) =>
            actions.mutateSolid((x) => ({ ...x, slice: { ...x.slice, z: Math.max(0, Math.min(1, x.slice.z + dy * 0.05)) } }), { label: "Move cut", key: "key:slice" }),
          );
          const ext = shapeExtent(sh);
          put("slice", c[0] - ext - 1, c[1], solid.slice.z * h);
        }
      }
    }
    overlay.prune("solid:handle:", keep);
  }

  private begin(kind: Drag["kind"], e: PointerEvent | { clientX: number; clientY: number }, index?: number): Drag {
    const s = this.state!;
    const solid = s.scene.solid;
    const v0 = kind === "height" ? solid.height : kind === "slice" ? solid.slice.z : 0;
    const hot: Partial<Record<Drag["kind"], MeasureId>> = { height: "height", width: "width", depth: "depth", radius: "radius" };
    if (hot[kind]) actions.setUI({ hot: hot[kind]! });
    return { kind, index, y0: e.clientY, v0, wpp: this.stage.wpp };
  }

  /** The snapping step, in the model's unit. */
  private grid() {
    return this.state?.ui.prefs.grid ?? 1;
  }

  private snap(v: number, step: number, free: boolean) {
    // Adding zero turns a negative zero into a plain one.
    return this.state!.ui.snap && !free ? Math.round(v / step) * step + 0 : v;
  }

  private dragTo(clientX: number, clientY: number, free: boolean) {
    const d = this.drag;
    const s = this.state;
    if (!d || !s) return;
    const solid = s.scene.solid;
    const sh = solid.shape;
    if (!sh) return;
    if (solid.locks[d.kind as MeasureId]) return;
    const local = this.stage.local(clientX, clientY);
    const ground = () => this.stage.ray(local.x, local.y).intersectPlane(this.groundPlane, new Vector3());
    switch (d.kind) {
      case "height": {
        const h = Math.max(0, this.snap(d.v0 + (d.y0 - clientY) * d.wpp, this.grid(), free));
        if (h !== solid.height) actions.setMeasure("height", h, { label: "Pull height", key: "drag:height" });
        break;
      }
      case "slice": {
        const z = Math.max(0, Math.min(1, d.v0 + ((d.y0 - clientY) * d.wpp) / Math.max(solid.height, 1e-6)));
        actions.mutateSolid((x) => ({ ...x, slice: { ...x.slice, z } }), { label: "Move cut", key: "drag:slice" });
        break;
      }
      case "width":
      case "depth": {
        const g = ground();
        if (!g || sh.kind !== "rectangle") break;
        const [c, sn] = [Math.cos(sh.angle), Math.sin(sh.angle)];
        const rx = g.x - sh.cx;
        const ry = g.y - sh.cy;
        // Distance from the fixed far edge along the shape's own axis.
        const v = d.kind === "width" ? rx * c + ry * sn + sh.w / 2 : -rx * sn + ry * c + sh.d / 2;
        const next = Math.max(this.state!.ui.snap ? this.grid() : this.grid() / 10, this.snap(v, this.grid(), free));
        if (next !== (d.kind === "width" ? sh.w : sh.d)) actions.setMeasure(d.kind, next, { label: `Drag ${d.kind}`, key: `drag:${d.kind}` });
        break;
      }
      case "radius": {
        const g = ground();
        if (!g || (sh.kind !== "circle" && sh.kind !== "regular")) break;
        const r = Math.max(this.grid() / 2, this.snap(Math.hypot(g.x - sh.cx, g.y - sh.cy), this.grid() / 2, free));
        if (r !== sh.r) actions.setMeasure("radius", r, { label: "Drag radius", key: "drag:radius" });
        break;
      }
      case "vertex": {
        const g = ground();
        if (g) this.moveVertex(d.index!, [this.snap(g.x, this.grid(), free), this.snap(g.y, this.grid(), free)], `drag:v${d.index}`);
        break;
      }
    }
  }

  private groundPlane = new Plane(new Vector3(0, 0, 1), 0);

  private moveVertex(i: number, to: P2, key: string) {
    const sh = this.state!.scene.solid.shape;
    if (!sh || (sh.kind !== "triangle" && sh.kind !== "polygon")) return;
    const points = sh.points.map((p, k) => (k === i ? to : p)) as P2[];
    // Refuse a move that would flatten the shape.
    let area = 0;
    points.forEach((p, k) => {
      const q = points[(k + 1) % points.length];
      area += p[0] * q[1] - q[0] * p[1];
    });
    if (Math.abs(area) < 0.1) return;
    if (sh.kind === "triangle") {
      const [p0, p1, p2] = points;
      const dot = (p1[0] - p0[0]) * (p2[0] - p0[0]) + (p1[1] - p0[1]) * (p2[1] - p0[1]);
      actions.setShape({ ...sh, points, right_at: Math.abs(dot) < 1e-9 ? 0 : null }, { label: "Move corner", key });
    } else {
      actions.setShape({ ...sh, points }, { label: "Move corner", key });
    }
  }

  private endDrag() {
    if (!this.drag) return;
    this.drag = null;
    actions.seal();
    actions.setUI({ hot: null });
  }

  cancel() {
    if (this.drag?.kind === "stroke" || this.drag?.kind === "draft") {
      this.strokePts = [];
      this.draft = null;
      this.stage.overlay.clear("solid:draft");
      this.stroke.set([]);
      this.strokeMesh.visible = false;
    }
    this.endDrag();
  }

  // ------------------------------------------------------------- pointer --

  private profile(): P2[] {
    const flat = this.stage.core.engine.profile();
    const out: P2[] = [];
    for (let i = 0; i < flat.length; i += 2) out.push([flat[i], flat[i + 1]]);
    return out;
  }

  private hitsModel(p: StagePointer, s: State): boolean {
    if (!isClosedShape(s.scene.solid.shape)) return false;
    if (s.metrics.solid) {
      this.stage.raycaster.set(p.ray.origin, p.ray.direction);
      const mat = this.glassFront.material as ShaderMaterial;
      const side = mat.side;
      mat.side = DoubleSide;
      const hit = this.stage.raycaster.intersectObject(this.glassFront, false).length > 0;
      mat.side = side;
      if (hit) return true;
    }
    return !!p.ground && insidePolygon([p.ground.x, p.ground.y], this.profile());
  }

  pointerDown(p: StagePointer, s: State): boolean {
    if (p.event.button !== 0) return false;
    if (s.ui.tool === "sketch") {
      if (!p.ground) return true;
      this.strokePts = [p.ground.x, p.ground.y, 0];
      this.pressure = p.event.pressure || 0.5;
      this.drag = { kind: "stroke", y0: p.y, v0: 0, wpp: this.stage.wpp };
      return true;
    }
    if (DRAWING.has(s.ui.tool)) {
      if (!p.ground) return true;
      this.draftFrom = this.onGrid(p.ground, p.event.altKey);
      this.draft = null;
      this.drag = { kind: "draft", y0: p.y, v0: 0, wpp: this.stage.wpp };
      return true;
    }
    if (s.ui.armed) {
      this.pickAt(p, s);
      return true;
    }
    if (s.ui.tool === "angle") {
      const grip = this.grip(p, s);
      if (!grip) return false;
      if (!this.turn || this.turn.pts.length >= 3) this.turn = { pts: [], hover: null };
      const last = this.turn.pts[this.turn.pts.length - 1];
      if (!last || last.distanceTo(grip.at) > 1e-9) this.turn.pts.push(grip.at.clone());
      this.turn.hover = null;
      this.layoutProtractor();
      return true;
    }
    if (s.ui.tool === "measure") {
      const grip = this.grip(p, s);
      if (!grip) return false;
      if (this.held && !this.held.done) this.held = { a: this.held.a, b: grip.at, done: true };
      else this.held = { a: grip.at, b: null, done: false };
      this.layoutRule();
      return true;
    }
    if (s.ui.tool === "pull" && this.hitsModel(p, s)) {
      this.drag = this.begin("height", p.event);
      return true;
    }
    return false;
  }

  pointerMove(p: StagePointer) {
    const d = this.drag;
    if (!d) return;
    if (d.kind === "stroke") {
      if (!p.ground) return;
      const n = this.strokePts.length;
      const lx = this.strokePts[n - 3];
      const ly = this.strokePts[n - 2];
      if (Math.hypot(p.ground.x - lx, p.ground.y - ly) < 2 * this.stage.wpp) return;
      this.strokePts.push(p.ground.x, p.ground.y, 0);
      // Stylus pressure thickens the line, and so does laying the pen over, like the side
      // of a pencil lead. A mouse reports a steady 0.5 and no tilt.
      this.pressure = this.pressure * 0.8 + (p.event.pressure || 0.5) * 0.2;
      const tilt = Math.min(1, Math.hypot(p.event.tiltX || 0, p.event.tiltY || 0) / 70);
      this.strokeMat.uniforms.uWidth.value = 1.5 + 3 * this.pressure + 2.5 * tilt;
      this.stroke.path(this.strokePts);
      this.strokeMesh.visible = true;
      this.stage.invalidate();
      return;
    }
    if (d.kind === "draft") return this.drawDraft(p);
    this.dragTo(p.event.clientX, p.event.clientY, p.event.altKey);
  }

  hover(p: StagePointer, s: State) {
    const tool = s.ui.tool;
    if (tool === "measure") {
      const grip = this.grip(p, s);
      this.mark(grip);
      if (this.held && !this.held.done && grip) {
        this.held.b = grip.at;
        this.layoutRule();
      }
    } else if (tool === "angle") {
      const grip = this.grip(p, s);
      this.mark(grip);
      if (this.turn && this.turn.pts.length > 0 && this.turn.pts.length < 3) {
        this.turn.hover = grip?.at ?? null;
        this.layoutProtractor();
      }
    } else if (DRAWING.has(tool) && tool !== "sketch" && p.ground) {
      const [x, y] = this.onGrid(p.ground, p.event.altKey);
      this.mark({ at: new Vector3(x, y, 0), kind: "grid" });
    }
  }

  // ------------------------------------------------- drafting and measuring --

  private onGrid(g: Vector3, free: boolean): P2 {
    return [this.snap(g.x, this.grid(), free), this.snap(g.y, this.grid(), free)];
  }

  /** A ring on the point the next click will take. */
  private mark(grip: Grip | null) {
    const overlay = this.stage.overlay;
    if (!grip) return overlay.clear("solid:mark");
    const el = overlay.ensure("solid:mark", () => {
      const d = document.createElement("div");
      d.className = "snapmark";
      return d;
    });
    el.dataset.kind = grip.kind;
    overlay.place("solid:mark", grip.at.x, grip.at.y, grip.at.z);
    this.stage.invalidate();
  }

  /** The outline from where the drag began to where the pointer is now. */
  private drawDraft(p: StagePointer) {
    const s = this.state!;
    if (!p.ground) return;
    const [ax, ay] = this.draftFrom;
    const free = p.event.altKey;
    const unit = s.scene.solid.unit;
    let label = "";
    let pts: P2[] = [];
    this.draft = null;
    if (s.ui.tool === "rect") {
      const [bx, by] = this.onGrid(p.ground, free);
      let dx = bx - ax;
      let dy = by - ay;
      if (p.event.shiftKey) {
        const side = Math.max(Math.abs(dx), Math.abs(dy));
        dx = (dx < 0 ? -1 : 1) * side;
        dy = (dy < 0 ? -1 : 1) * side;
      }
      const [w, d] = [Math.abs(dx), Math.abs(dy)];
      const shape = { kind: "rectangle" as const, cx: ax + dx / 2, cy: ay + dy / 2, w, d, angle: 0 };
      pts = rectCorners(shape);
      if (w > 1e-6 && d > 1e-6) this.draft = shape;
      label = `${short(w)} × ${short(d)} ${unit}`;
    } else {
      const r = this.snap(Math.hypot(p.ground.x - ax, p.ground.y - ay), this.grid() / 2, free);
      if (s.ui.tool === "circle") {
        pts = Array.from({ length: 72 }, (_, i) => [ax + r * Math.cos((i * Math.PI) / 36), ay + r * Math.sin((i * Math.PI) / 36)] as P2);
        if (r > 1e-6) this.draft = { kind: "circle", cx: ax, cy: ay, r };
      } else {
        const turn = Math.atan2(p.ground.y - ay, p.ground.x - ax);
        const step = rad(s.ui.prefs.angleSnap);
        const rotation = s.ui.snap && !free && step > 0 ? Math.round(turn / step) * step : turn;
        const shape = { kind: "regular" as const, cx: ax, cy: ay, r, sides: s.ui.sides, rotation };
        pts = regularCorners(shape);
        if (r > 1e-6) this.draft = shape;
      }
      label = `r ${short(r)} ${unit}`;
    }
    this.stroke.path(pts.flatMap((q) => [q[0], q[1], 0]), true);
    this.strokeMat.uniforms.uWidth.value = 2;
    this.strokeMesh.visible = true;
    const overlay = this.stage.overlay;
    const el = overlay.ensure("solid:draft", () => {
      const d = document.createElement("div");
      d.className = "dim";
      d.dataset.hot = "true";
      return d;
    });
    el.textContent = label;
    overlay.place("solid:draft", p.ground.x, p.ground.y, 0, 0, 30);
    overlay.clear("solid:mark");
    this.stage.invalidate();
  }

  /** What the measuring tool would take under the pointer, best first: corner, middle of an edge, edge, face, grid. */
  private grip(p: StagePointer, s: State): Grip | null {
    const solid = s.scene.solid;
    const sh = solid.shape;
    const near = (at: Vector3) => {
      const q = this.stage.project(at);
      return q.behind ? Infinity : Math.hypot(q.x - p.x, q.y - p.y);
    };
    if (sh && isClosedShape(sh)) {
      const c = shapeCentre(sh);
      let plan: P2[] = [];
      if (sh.kind === "rectangle") plan = rectCorners(sh);
      else if (sh.kind === "regular") plan = regularCorners(sh);
      else if (sh.kind === "circle") plan = [0, 1, 2, 3].map((i) => [sh.cx + sh.r * Math.cos((i * Math.PI) / 2), sh.cy + sh.r * Math.sin((i * Math.PI) / 2)] as P2);
      else if (sh.kind === "triangle" || sh.kind === "polygon") plan = sh.points as P2[];
      const levels = solid.height > 0 ? [solid.height, 0] : [0];
      const pickNearest = (points: Vector3[], reach: number) => {
        let best: Vector3 | null = null;
        let d = reach;
        for (const v of points) {
          const k = near(v);
          if (k < d) {
            d = k;
            best = v;
          }
        }
        return best;
      };
      const corner = pickNearest(levels.flatMap((z) => [...plan, c].map((q) => new Vector3(q[0], q[1], z))), 16);
      if (corner) return { at: corner, kind: "corner" };
      const edges = measureEdges(solid);
      const middle = pickNearest(edges.map((e) => new Vector3(...e.a).add(new Vector3(...e.b)).multiplyScalar(0.5)), 13);
      if (middle) return { at: middle, kind: "middle" };
      let best: Vector3 | null = null;
      let reach = 10;
      for (const e of edges) {
        const [a, b] = [new Vector3(...e.a), new Vector3(...e.b)];
        const [pa, pb] = [this.stage.project(a), this.stage.project(b)];
        const [dx, dy] = [pb.x - pa.x, pb.y - pa.y];
        const t = Math.max(0, Math.min(1, ((p.x - pa.x) * dx + (p.y - pa.y) * dy) / (dx * dx + dy * dy || 1)));
        const d = Math.hypot(p.x - pa.x - dx * t, p.y - pa.y - dy * t);
        if (d < reach) {
          reach = d;
          best = a.lerp(b, t);
        }
      }
      if (best) return { at: best, kind: "edge" };
      if (s.metrics.solid && this.glassFront.visible) {
        this.stage.raycaster.set(p.ray.origin, p.ray.direction);
        const hit = this.stage.raycaster.intersectObject(this.glassFront, false)[0];
        if (hit) return { at: hit.point.clone(), kind: "face" };
      }
    }
    if (!p.ground) return null;
    const [x, y] = this.onGrid(p.ground, p.event.altKey);
    return { at: new Vector3(x, y, 0), kind: "grid" };
  }

  private layoutRule() {
    const overlay = this.stage.overlay;
    const h = this.held;
    const on = !!h?.b && h.a.distanceTo(h.b) > 1e-6;
    this.ruleMesh.visible = this.ruleStepMesh.visible = on;
    this.stage.invalidate();
    if (!h?.b || !on) return overlay.clear("solid:rule");
    const { a, b } = h;
    this.rule.set([...a.toArray(), ...b.toArray()]);
    const d = b.clone().sub(a);
    const steps: number[] = [];
    if ([d.x, d.y, d.z].filter((v) => Math.abs(v) > 1e-6).length > 1) {
      const corner = a.clone();
      for (const axis of ["x", "y", "z"] as const) {
        if (Math.abs(d[axis]) < 1e-6) continue;
        const next = corner.clone();
        next[axis] = b[axis];
        steps.push(...corner.toArray(), ...next.toArray());
        corner.copy(next);
      }
    }
    this.ruleSteps.set(steps);
    this.ruleStepMesh.visible = steps.length > 0;
    const el = overlay.ensure("solid:rule", () => {
      const div = document.createElement("div");
      div.className = "dim rule";
      div.dataset.hot = "true";
      div.dataset.testid = "rule";
      div.append(document.createElement("b"), document.createElement("span"));
      return div;
    });
    const unit = this.state!.scene.solid.unit;
    (el.children[0] as HTMLElement).textContent = `${num(d.length())} ${unit}`;
    (el.children[1] as HTMLElement).textContent = steps.length ? `Δx ${short(d.x)}  Δy ${short(d.y)}  Δz ${short(d.z)}` : "";
    const mid = a.clone().lerp(b, 0.5);
    overlay.place("solid:rule", mid.x, mid.y, mid.z, 0, -28);
  }

  /** The two arms and the arc between them, with the angle written at the arc. */
  private layoutProtractor() {
    const overlay = this.stage.overlay;
    const t = this.turn;
    const pts = t ? [...t.pts, ...(t.hover && t.pts.length < 3 ? [t.hover] : [])] : [];
    this.protractorMesh.visible = pts.length >= 2;
    this.stage.invalidate();
    if (pts.length < 2) {
      this.protractor.set([]);
      return overlay.clear("solid:angle");
    }
    const segs: number[] = [...pts[0].toArray(), ...pts[1].toArray()];
    if (pts.length < 3) {
      this.protractor.set(segs);
      return overlay.clear("solid:angle");
    }
    const [a, v, b] = pts;
    segs.push(...v.toArray(), ...b.toArray());
    const da = a.clone().sub(v);
    const db = b.clone().sub(v);
    const la = da.length();
    const lb = db.length();
    if (la < 1e-9 || lb < 1e-9) {
      this.protractor.set(segs);
      return overlay.clear("solid:angle");
    }
    const ua = da.clone().divideScalar(la);
    const ub = db.clone().divideScalar(lb);
    const theta = Math.acos(Math.max(-1, Math.min(1, ua.dot(ub))));
    // The arc turns from one arm to the other in the plane they span.
    const r = Math.min(Math.min(la, lb) * 0.4, 46 * this.stage.wpp);
    const across = ub.clone().sub(ua.clone().multiplyScalar(ua.dot(ub)));
    const w = across.length() > 1e-9 ? across.normalize() : new Vector3(0, 0, 1).cross(ua).normalize();
    const at = (k: number) => v.clone().addScaledVector(ua, Math.cos(k * theta) * r).addScaledVector(w, Math.sin(k * theta) * r);
    const n = Math.max(6, Math.ceil(theta / 0.1));
    for (let i = 0; i < n; i++) segs.push(...at(i / n).toArray(), ...at((i + 1) / n).toArray());
    this.protractor.set(segs);
    const el = overlay.ensure("solid:angle", () => {
      const div = document.createElement("div");
      div.className = "dim rule";
      div.dataset.hot = "true";
      div.dataset.testid = "protractor";
      div.append(document.createElement("b"), document.createElement("span"));
      return div;
    });
    const unit = this.state!.scene.solid.unit;
    (el.children[0] as HTMLElement).textContent = angleText(theta);
    (el.children[1] as HTMLElement).textContent = `arms ${num(la)} and ${num(lb)} ${unit}`;
    el.dataset.value = String(deg(theta));
    const mid = v.clone().addScaledVector(ua, Math.cos(theta / 2) * r * 2.2).addScaledVector(w, Math.sin(theta / 2) * r * 2.2);
    overlay.place("solid:angle", mid.x, mid.y, mid.z);
  }

  /** Put away the marker, the measuring line and the protractor. */
  private dropAids() {
    this.held = null;
    this.turn = null;
    this.stage.overlay.clear("solid:mark");
    this.layoutRule();
    this.layoutProtractor();
  }

  pointerUp(_p: StagePointer, s: State) {
    const d = this.drag;
    if (d?.kind === "draft") {
      const shape = this.draft;
      this.drag = null;
      this.draft = null;
      this.stroke.set([]);
      this.strokeMesh.visible = false;
      this.stage.overlay.clear("solid:draft");
      this.stage.invalidate();
      if (shape) actions.drawShape(shape);
      else actions.notify("Press, drag and let go to size the shape.");
      return;
    }
    if (d?.kind === "stroke") {
      this.drag = null;
      const pts = this.strokePts;
      this.strokePts = [];
      this.stroke.set([]);
      this.strokeMesh.visible = false;
      this.stage.invalidate();
      let length = 0;
      for (let i = 3; i < pts.length; i += 3) length += Math.hypot(pts[i] - pts[i - 3], pts[i + 1] - pts[i - 2]);
      if (pts.length < 12 || length < 14 * this.stage.wpp) return;
      const xy = new Float32Array((pts.length / 3) * 2);
      for (let i = 0, k = 0; i < pts.length; i += 3) {
        xy[k++] = pts[i];
        xy[k++] = pts[i + 1];
      }
      const result = this.stage.core.rationalize(xy, s.ui.snap ? this.grid() : 0);
      if (result) actions.drawShape(result.shape);
      return;
    }
    this.endDrag();
  }

  /** A click on the model while a variable chip is armed: bind it to what was hit. */
  private pickAt(p: StagePointer, s: State) {
    const solid = s.scene.solid;
    const overlay = this.stage.overlay;
    overlay.clear("solid:pick");
    let best: { id: MeasureId; d: number } | null = null;
    for (const e of measureEdges(solid)) {
      const a = this.stage.project(new Vector3(...e.a));
      const b = this.stage.project(new Vector3(...e.b));
      const d = distToSegment(p.x, p.y, a.x, a.y, b.x, b.y);
      if (d < 12 && (!best || d < best.d)) best = { id: e.id, d };
    }
    if (best) return actions.pick(best.id);

    let options: MeasureId[] = [];
    let at: Vector3 | null = null;
    if (s.metrics.solid) {
      this.stage.raycaster.set(p.ray.origin, p.ray.direction);
      const hit = this.stage.raycaster.intersectObject(this.glassFront, false)[0];
      if (hit && hit.faceIndex != null) {
        const face = this.stage.core.faceInfo(hit.faceIndex);
        at = hit.point;
        options = face?.kind === "side" ? ["height", "lateralArea", "surfaceArea", "volume"] : ["baseArea", "basePerimeter", "volume", "surfaceArea"];
      }
    } else if (p.ground && insidePolygon([p.ground.x, p.ground.y], this.profile())) {
      at = p.ground;
      options = ["baseArea", "basePerimeter"];
    }
    if (!at) return actions.notify("Click an edge or a face of the model to bind the variable.");
    const el = overlay.ensure("solid:pick", () => {
      const menu = document.createElement("div");
      menu.className = "panel enter";
      menu.style.cssText = "pointer-events:auto;padding:4px;display:grid;gap:2px;min-width:9.5rem";
      menu.setAttribute("role", "menu");
      menu.setAttribute("aria-label", "Bind to");
      return menu;
    });
    el.replaceChildren(
      ...options.map((id) => {
        const b = document.createElement("button");
        b.type = "button";
        b.className = "btn btn-quiet";
        b.style.justifyContent = "flex-start";
        b.setAttribute("role", "menuitem");
        b.textContent = MEASURES[id].name;
        b.addEventListener("click", () => actions.pick(id));
        return b;
      }),
    );
    overlay.place("solid:pick", at.x, at.y, at.z, 0, 70);
    (el.firstElementChild as HTMLElement | null)?.focus();
    this.stage.invalidate();
  }

  private syncTether(s: State) {
    const chip = s.ui.hotChip;
    const eq = chip && s.scene.solid.equations.find((e) => e.id === chip.eq);
    const measure = eq && chip ? eq.bind[chip.name] : undefined;
    const anchor = measure ? measureAnchor(s.scene.solid, measure) : null;
    this.stage.overlay.tether = chip && anchor ? { from: () => document.querySelector(`[data-chip="${chip.eq}:${chip.name}"]`), to: new Vector3(...anchor) } : null;
  }

  dispose() {
    for (const g of [this.solid, this.footprint, this.edges, this.ink, this.section, this.sectionLine, this.net, this.netLine]) g.dispose();
    this.dims.dispose();
    this.dimsHot.dispose();
    this.stroke.dispose();
    this.limb.dispose();
    this.rule.dispose();
    this.ruleSteps.dispose();
    this.protractor.dispose();
    this.axesAid.dispose();
    this.shadow.dispose();
    this.cubes?.dispose();
    this.stage.scene.remove(this.root);
  }
}
