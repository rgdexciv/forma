// The solid bench: sketch a 2D shape, pull it up into a solid, and read or
// drive its dimensions. Also hosts the slice, unfold and unit-cube studies.

import gsap from "gsap";
import {
  BoxGeometry,
  BufferAttribute,
  BufferGeometry,
  DoubleSide,
  Group as Group3,
  HemisphereLight,
  InstancedMesh,
  Matrix4,
  Mesh,
  MeshLambertMaterial,
  Plane,
  PlaneGeometry,
  Quaternion,
  ShaderMaterial,
  Vector3,
} from "three";
import { deg, rad, reducedMotion, short } from "@/lib/format";
import { isClosedShape, isDrivable, measureUnit, measureValue, MEASURES, shapeCentre, shapeExtent, measureAnchor } from "@/store/measures";
import type { MeasureId, SolidScene } from "@/store/scene";
import { actions, applySolid, type State } from "@/store/store";
import { Chan, Group, type ShapeJson } from "@/wasm/forma";
import { FLAT, JsRibbon, MESH, RIBBON, WasmGeometry } from "../buffers";
import { ISO, TOP } from "../rig";
import { type Stage, type StagePointer, View } from "../stage";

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
  kind: "height" | "width" | "depth" | "radius" | "vertex" | "slice" | "stroke";
  index?: number;
  y0: number;
  v0: number;
  wpp: number;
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
  private cubeMat: MeshLambertMaterial;
  private cubeInfo = { count: 0, per_layer: 0, layers: 0 };
  private ghosts = new Group3();

  private dims = new JsRibbon();
  private dimsHot = new JsRibbon();
  private stroke = new JsRibbon();
  private dimMesh: Mesh;
  private dimHotMesh: Mesh;
  private strokeMesh: Mesh;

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
  private lastCompare: unknown = null;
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

    this.footMat = flat("glass", 0.13);
    this.footMesh = add(new Mesh(this.footprint.geometry, this.footMat), 0);
    this.inkMat = stage.lineMaterial("ink", 2, "ink");
    this.inkMesh = add(new Mesh(this.ink.geometry, this.inkMat), 6);

    const back = stage.glassMaterial(true);
    const front = stage.glassMaterial(false);
    this.glassMats = [back, front];
    this.glassBack = add(new Mesh(this.solid.geometry, back), 2);
    this.glassFront = add(new Mesh(this.solid.geometry, front), 3);
    this.edgeMesh = add(new Mesh(this.edges.geometry, stage.lineMaterial("ink", 1.5)), 5);

    this.slicePlane = add(new Mesh(new PlaneGeometry(1, 1), flat("amber", 0.1)), 4);
    this.sectionMesh = add(new Mesh(this.section.geometry, flat("amber", 0.4)), 4);
    this.sectionLineMesh = add(new Mesh(this.sectionLine.geometry, stage.lineMaterial("amber", 2.5)), 7);

    const netMat = stage.glassMaterial(false, 0.34);
    netMat.side = DoubleSide;
    this.netMesh = add(new Mesh(this.net.geometry, netMat), 3);
    this.netLineMesh = add(new Mesh(this.netLine.geometry, stage.lineMaterial("ink", 1.5)), 5);

    this.dimMesh = add(new Mesh(this.dims.geometry, stage.lineMaterial("ink2", 1)), 8);
    this.dimHotMesh = add(new Mesh(this.dimsHot.geometry, stage.lineMaterial("amber", 2.5)), 9);
    this.strokeMat = stage.lineMaterial("ink", 2.5);
    this.strokeMesh = add(new Mesh(this.stroke.geometry, this.strokeMat), 10);

    this.cubeMat = new MeshLambertMaterial({ transparent: true, opacity: 0.92 });
    stage.onTheme((t) => this.cubeMat.color.setRGB(t.glass[0], t.glass[1], t.glass[2]));
    const light = new HemisphereLight(0xffffff, 0x8899aa, 2.4);
    light.position.set(-0.4, -0.6, 1);
    this.root.add(light);
    this.root.add(this.ghosts);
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
    this.footMesh.visible = closed;
    this.inkMesh.visible = closed;
    this.glassBack.visible = this.glassFront.visible = has && !unfolding;
    this.edgeMesh.visible = has && !unfolding;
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
    for (const m of this.glassMats) {
      m.uniforms.uSelect.value = whole ? 1 : 0;
      m.uniforms.uOpacity.value = view === "cubes" ? 0.07 : view === "slice" ? 0.14 : 0.22;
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

    if (s.ui.compare !== this.lastCompare) this.buildGhosts(s);

    this.buildDimSpecs(s);
    this.syncLabels(s);
    this.syncHandles(s);
    this.syncTether(s);
    this.layoutDims(true);
    if (!s.ui.armed) this.stage.overlay.clear("solid:pick");
    this.stage.renderer.domElement.style.cursor = s.ui.tool === "sketch" ? "crosshair" : s.ui.armed ? "copy" : "";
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
    const spread = s.ui.compare.length ? (s.ui.compare.length + 1) * 1.1 : 1;
    const r = Math.max(sh ? shapeExtent(sh) : 4.5, h * 0.62, 3) * spread;
    let pose = {
      ...(iso ? ISO : TOP),
      target: new Vector3(c[0] + (spread > 1 ? r * 0.55 : 0), c[1], iso ? h * 0.42 : 0),
      dist: this.stage.fit(Math.max(13, r * 6.2)),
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
      const side = solid.cubeUnit * 0.9;
      this.cubes = new InstancedMesh(new BoxGeometry(side, side, side), this.cubeMat, Math.max(1, this.cubeInfo.count));
      this.cubes.frustumCulled = false;
      this.cubes.renderOrder = 1;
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

  /** Copies of the submitted solids, stood in a row beside the instructor's. */
  private buildGhosts(s: State) {
    this.lastCompare = s.ui.compare;
    for (const child of [...this.ghosts.children]) {
      this.ghosts.remove(child);
      (child as Mesh).geometry?.dispose();
    }
    const overlay = this.stage.overlay;
    overlay.clear("solid:ghost");
    if (!s.ui.compare.length) return;
    const core = this.stage.core;
    const own = s.scene.solid.shape;
    let x = (own ? shapeExtent(own) : 2) + 3;
    const least = Math.min(...s.ui.compare.map((c) => c.metrics.surface_area));
    s.ui.compare.forEach((sub, i) => {
      const sh = sub.scene.solid.shape;
      if (!sh || !isClosedShape(sh)) return;
      applySolid(sub.scene.solid);
      const geo = new BufferGeometry();
      geo.setAttribute("position", new BufferAttribute(core.f32(Group.Solid, Chan.Positions).slice(), 3));
      geo.setAttribute("normal", new BufferAttribute(core.f32(Group.Solid, Chan.Normals).slice(), 3));
      geo.setIndex(new BufferAttribute(core.u32(Group.Solid, Chan.Indices).slice(), 1));
      const edge = new BufferGeometry();
      edge.setAttribute("position", new BufferAttribute(core.f32(Group.Edges, Chan.Positions).slice(), 3));
      edge.setAttribute("aOther", new BufferAttribute(core.f32(Group.Edges, Chan.Others).slice(), 3));
      edge.setAttribute("aParam", new BufferAttribute(core.f32(Group.Edges, Chan.Params).slice(), 2));
      edge.setAttribute("aScalar", new BufferAttribute(core.f32(Group.Edges, Chan.Scalars).slice(), 1));
      edge.setIndex(new BufferAttribute(core.u32(Group.Edges, Chan.Indices).slice(), 1));
      const ext = shapeExtent(sh);
      const c = shapeCentre(sh);
      x += ext;
      const g = new Group3();
      g.position.set(x - c[0], (own ? shapeCentre(own)[1] : 0) - c[1], 0);
      for (const [mat, order] of [
        [this.glassMats[0], 2],
        [this.glassMats[1], 3],
      ] as const) {
        const mesh = new Mesh(geo, mat);
        mesh.frustumCulled = false;
        mesh.renderOrder = order;
        g.add(mesh);
      }
      const em = new Mesh(edge, this.edgeMesh.material);
      em.frustumCulled = false;
      em.renderOrder = 5;
      g.add(em);
      this.ghosts.add(g);
      const id = `solid:ghost:${i}`;
      const el = overlay.ensure(id, () => {
        const d = document.createElement("div");
        d.className = "dim";
        return d;
      });
      const best = sub.metrics.surface_area <= least + 1e-9;
      el.dataset.hot = String(best);
      el.textContent = `${sub.name}: SA ${short(sub.metrics.surface_area)} ${s.scene.solid.unit}²`;
      overlay.place(id, x, g.position.y + c[1], sub.scene.solid.height, 0, -22);
      x += ext + 3;
    });
    applySolid(s.scene.solid);
  }

  // ---------------------------------------------------------- dimensions --

  private buildDimSpecs(s: State) {
    const solid = s.scene.solid;
    const sh = solid.shape;
    const specs: DimSpec[] = [];
    this.dimSpecs = specs;
    if (!sh || !isClosedShape(sh) || s.ui.tool === "sketch") return;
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
    actions.setMeasure(id, angle ? rad(value) : value, { label: `Set ${MEASURES[id].name}` });
  }

  private syncLabels(s: State) {
    const solid = s.scene.solid;
    const overlay = this.stage.overlay;
    const keep = new Set<string>();
    const ids = new Set(this.dimSpecs.map((d) => d.id));
    if (solid.shape?.kind === "triangle" && s.ui.tool !== "sketch") ids.add("angleC");
    for (const id of ids) {
      const key = `solid:dim:${id}`;
      keep.add(key);
      const el = this.dimLabel(id);
      const input = el.querySelector("input")!;
      const value = measureValue(solid, s.metrics, id, s.scene.t);
      const shown = short(MEASURES[id].kind === "angle" ? deg(value) : value, MEASURES[id].kind === "angle" ? 1 : 2);
      if (document.activeElement !== input) {
        input.value = shown;
        input.size = Math.max(1, shown.length);
      }
      input.dataset.shown = shown;
      input.readOnly = !isDrivable(solid.shape, id);
      (el.children[0] as HTMLElement).textContent = this.symbolFor(s, id);
      (el.children[2] as HTMLElement).textContent = measureUnit(id, solid.unit);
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
    if (sh?.kind === "triangle" && s.ui.tool !== "sketch") {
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

  beforeRender(s: State) {
    this.buildDimSpecs(s);
    this.layoutDims(true);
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
        const h = Math.max(0, this.snap(d.v0 + (d.y0 - clientY) * d.wpp, 1, free));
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
        const next = Math.max(this.state!.ui.snap ? 1 : 0.1, this.snap(v, 1, free));
        if (next !== (d.kind === "width" ? sh.w : sh.d)) actions.setMeasure(d.kind, next, { label: `Drag ${d.kind}`, key: `drag:${d.kind}` });
        break;
      }
      case "radius": {
        const g = ground();
        if (!g || (sh.kind !== "circle" && sh.kind !== "regular")) break;
        const r = Math.max(0.5, this.snap(Math.hypot(g.x - sh.cx, g.y - sh.cy), 0.5, free));
        if (r !== sh.r) actions.setMeasure("radius", r, { label: "Drag radius", key: "drag:radius" });
        break;
      }
      case "vertex": {
        const g = ground();
        if (g) this.moveVertex(d.index!, [this.snap(g.x, 1, free), this.snap(g.y, 1, free)], `drag:v${d.index}`);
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
    if (this.drag?.kind === "stroke") {
      this.strokePts = [];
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
    if (s.ui.armed) {
      this.pickAt(p, s);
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
    this.dragTo(p.event.clientX, p.event.clientY, p.event.altKey);
  }

  pointerUp(_p: StagePointer, s: State) {
    const d = this.drag;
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
      const result = this.stage.core.rationalize(xy, s.ui.snap ? 1 : 0);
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
    this.cubes?.dispose();
    this.stage.scene.remove(this.root);
  }
}
