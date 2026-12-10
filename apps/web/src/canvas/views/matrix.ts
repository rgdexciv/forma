// The matrix bench: a 3x3 matrix deforms the lattice and a solid, blended in
// from the identity. Eigenvectors show as amber axes that never turn.

import { Group as Group3, LineBasicMaterial, LineSegments, Mesh, BufferGeometry, BufferAttribute, ShaderMaterial, SRGBColorSpace, Vector3 } from "three";
import { fixed } from "@/lib/format";
import { applySolid, type State } from "@/store/store";
import { Chan, Group } from "@/wasm/forma";
import { FLAT, JsRibbon, MESH, RIBBON, WasmGeometry } from "../buffers";
import { ISO } from "../rig";
import { type Stage, View } from "../stage";

const HALF = 3;
const AXIS = 4.4;

export class MatrixView extends View {
  private root = new Group3();
  private lattice: WasmGeometry;
  private warp: WasmGeometry;
  private warpEdges: WasmGeometry;
  private latticeMesh: LineSegments;
  private reference: LineSegments;
  private latticeMat = new LineBasicMaterial({ transparent: true, opacity: 0.34 });
  private referenceMat = new LineBasicMaterial({ transparent: true, opacity: 0.12 });
  private glass: Mesh[];
  private edgeMesh: Mesh;
  private basis = new JsRibbon();
  private basisMesh: Mesh;
  private eigen = new JsRibbon();
  private eigenMesh: Mesh;
  private glowMesh: Mesh;
  private glowMat: ShaderMaterial;
  private borrowed = false;

  constructor(stage: Stage) {
    super(stage);
    const core = stage.core;
    this.root.visible = false;
    stage.scene.add(this.root);
    this.lattice = new WasmGeometry(core, Group.Lattice, FLAT, false);
    this.warp = new WasmGeometry(core, Group.Warp, MESH);
    this.warpEdges = new WasmGeometry(core, Group.WarpEdges, RIBBON);

    this.reference = new LineSegments(new BufferGeometry(), this.referenceMat);
    this.latticeMesh = new LineSegments(this.lattice.geometry, this.latticeMat);
    const back = new Mesh(this.warp.geometry, stage.glassMaterial(true));
    const front = new Mesh(this.warp.geometry, stage.glassMaterial(false));
    back.renderOrder = 2;
    front.renderOrder = 3;
    this.glass = [back, front];
    this.edgeMesh = new Mesh(this.warpEdges.geometry, stage.lineMaterial("ink", 1.5));
    this.edgeMesh.renderOrder = 5;
    this.basisMesh = new Mesh(this.basis.geometry, stage.lineMaterial("ink", 3));
    this.basisMesh.renderOrder = 6;
    this.glowMat = stage.lineMaterial("amber", 11, "plain", { opacity: 0.22 });
    this.glowMesh = new Mesh(this.eigen.geometry, this.glowMat);
    this.glowMesh.renderOrder = 7;
    this.eigenMesh = new Mesh(this.eigen.geometry, stage.lineMaterial("amber", 2.5));
    this.eigenMesh.renderOrder = 8;
    for (const o of [this.reference, this.latticeMesh, back, front, this.edgeMesh, this.basisMesh, this.glowMesh, this.eigenMesh]) {
      o.frustumCulled = false;
      this.root.add(o);
    }
    stage.onTheme((t) => {
      this.latticeMat.color.setRGB(t.ink2[0], t.ink2[1], t.ink2[2], SRGBColorSpace);
      this.referenceMat.color.setRGB(t.ink3[0], t.ink3[1], t.ink3[2], SRGBColorSpace);
    });
  }

  enter() {
    this.root.visible = true;
    const core = this.stage.core;
    core.engine.lattice_build(HALF);
    this.reference.geometry.dispose();
    this.reference.geometry = new BufferGeometry();
    this.reference.geometry.setAttribute("position", new BufferAttribute(core.f32(Group.Lattice, Chan.Positions).slice(), 3));
    // The lattice replaces the drafting grid here.
    this.stage.setGridOpacity(0);
  }

  exit() {
    this.root.visible = false;
    this.stage.overlay.clear("matrix:");
    // Hand the engine's solid slot back to the user's model.
    if (this.borrowed) applySolid(this.state().scene.solid);
    this.borrowed = false;
  }

  private last: State | null = null;
  private state() {
    return this.last!;
  }

  /** With no solid of the user's to deform, use the unit cube: its volume after the map is the determinant. */
  private ensureSolid() {
    const core = this.stage.core;
    if (core.metrics().solid) return;
    core.setShape({ kind: "rectangle", cx: 0.5, cy: 0.5, w: 1, d: 1, angle: 0 });
    core.engine.extrude(1);
    this.borrowed = true;
  }

  sync(s: State) {
    this.last = s;
    const core = this.stage.core;
    const m = s.scene.matrix.m;
    const k = s.ui.matrixK;
    this.ensureSolid();
    core.engine.warp(Float64Array.from(m), k);
    this.lattice.sync();
    this.warp.sync();
    this.warpEdges.sync();

    // Where the three axis arrows land: the columns of the blended matrix.
    const id = [1, 0, 0, 0, 1, 0, 0, 0, 1];
    const b = m.map((v, i) => id[i] + (v - id[i]) * k);
    const cols: [number, number, number][] = [
      [b[0], b[3], b[6]],
      [b[1], b[4], b[7]],
      [b[2], b[5], b[8]],
    ];
    this.basis.set(
      cols.flatMap((c) => [0, 0, 0, c[0], c[1], c[2]]),
      [0, 0, 0, 0, 0, 0],
    );
    const overlay = this.stage.overlay;
    const keep = new Set<string>();
    const names = ["î", "ĵ", "k̂"];
    cols.forEach((c, i) => {
      const idl = `matrix:basis:${i}`;
      const el = overlay.ensure(idl, () => {
        const d = document.createElement("div");
        d.className = "dim";
        d.dataset.quiet = "true";
        d.style.fontFamily = "var(--font-math)";
        d.style.fontSize = "16px";
        return d;
      });
      el.textContent = names[i];
      keep.add(idl);
      overlay.place(idl, c[0], c[1], c[2], 12, -12);
    });

    const segs: number[] = [];
    if (s.scene.matrix.eigen) {
      const e = core.eigen(m);
      let n = 0;
      for (const space of e?.real ?? []) {
        for (const v of space.vectors) {
          segs.push(-v[0] * AXIS, -v[1] * AXIS, -v[2] * AXIS, v[0] * AXIS, v[1] * AXIS, v[2] * AXIS);
          const idl = `matrix:eig:${n++}`;
          const el = overlay.ensure(idl, () => {
            const d = document.createElement("div");
            d.className = "dim";
            d.dataset.hot = "true";
            return d;
          });
          el.textContent = `λ = ${fixed(space.value)}`;
          keep.add(idl);
          overlay.place(idl, v[0] * AXIS, v[1] * AXIS, v[2] * AXIS, 0, -16);
        }
      }
    }
    this.eigen.set(segs, new Array((segs.length / 6) * 2).fill(0));
    this.eigenMesh.visible = this.glowMesh.visible = segs.length > 0;
    overlay.prune("matrix:", keep);
  }

  frameModel(_s: State, _iso: boolean, animate: boolean) {
    this.stage.rig.to({ ...ISO, target: new Vector3(0, 0, 0.8), dist: this.stage.fit(23) }, animate ? 1.1 : 0);
  }

  dispose() {
    this.lattice.dispose();
    this.warp.dispose();
    this.warpEdges.dispose();
    this.basis.dispose();
    this.eigen.dispose();
    this.stage.scene.remove(this.root);
  }
}
