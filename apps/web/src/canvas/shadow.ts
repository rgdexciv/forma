// The shadow a solid throws on the drafting table. See shaders/shadow.ts.

import {
  BufferAttribute,
  BufferGeometry,
  Camera,
  CustomBlending,
  DoubleSide,
  Mesh,
  MaxEquation,
  type Matrix4,
  NoBlending,
  OneFactor,
  PlaneGeometry,
  Scene,
  ShaderMaterial,
  Vector2,
  Vector3,
  Vector4,
  WebGLRenderTarget,
  type WebGLRenderer,
} from "three";
import { blurFragment, blurVertex, flattenFragment, flattenVertex, tableFragment, tableVertex } from "@/shaders/shadow";
import type { Theme } from "./theme";

const SIZE = 384;
/** Ground offset per unit of height: the lamp hangs up, behind and to the right. */
const LIGHT: [number, number] = [-0.42, 0.26];

/** One triangle that covers the screen. */
export function screenTriangle(): BufferGeometry {
  const g = new BufferGeometry();
  g.setAttribute("position", new BufferAttribute(new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]), 3));
  return g;
}

export class GroundShadow {
  readonly mesh: Mesh;
  private a = new WebGLRenderTarget(SIZE, SIZE, { depthBuffer: false });
  private b = new WebGLRenderTarget(SIZE, SIZE, { depthBuffer: false });
  private flat: ShaderMaterial;
  private blur: ShaderMaterial;
  private table: ShaderMaterial;
  private casters = new Scene();
  private caster: Mesh;
  private screen = new Scene();
  private camera = new Camera();
  private dirty = false;

  constructor(geometry: BufferGeometry) {
    this.flat = new ShaderMaterial({
      vertexShader: flattenVertex,
      fragmentShader: flattenFragment,
      side: DoubleSide,
      depthTest: false,
      depthWrite: false,
      transparent: true,
      blending: CustomBlending,
      blendEquation: MaxEquation,
      blendSrc: OneFactor,
      blendDst: OneFactor,
      uniforms: { uLight: { value: new Vector2(...LIGHT) }, uArea: { value: new Vector4(0, 0, 1, 1) }, uTop: { value: 1 } },
    });
    this.caster = new Mesh(geometry, this.flat);
    this.caster.frustumCulled = false;
    this.caster.userData.noPick = true;
    this.casters.add(this.caster);
    this.blur = new ShaderMaterial({ vertexShader: blurVertex, fragmentShader: blurFragment, depthTest: false, depthWrite: false, blending: NoBlending, uniforms: { uMap: { value: null }, uStep: { value: new Vector2() } } });
    const tri = new Mesh(screenTriangle(), this.blur);
    tri.frustumCulled = false;
    tri.userData.noPick = true;
    this.screen.add(tri);
    this.table = new ShaderMaterial({
      vertexShader: tableVertex,
      fragmentShader: tableFragment,
      transparent: true,
      depthWrite: false,
      uniforms: { uMap: { value: this.a.texture }, uShade: { value: new Vector3() }, uCore: { value: new Vector3() }, uOpacity: { value: 0.3 }, uDark: { value: 0 } },
    });
    this.mesh = new Mesh(new PlaneGeometry(2, 2), this.table);
    this.mesh.frustumCulled = false;
    this.mesh.userData.noPick = true;
  }

  theme(t: Theme) {
    const u = this.table.uniforms;
    u.uShade.value.set(...t.shade);
    u.uCore.value.set(...t.glass);
    u.uOpacity.value = t.dark ? 0.34 : 0.4;
    u.uDark.value = t.dark ? 1 : 0;
  }

  /** The solid changed: its centre on the ground, the radius of its footprint, its height. */
  place(x: number, y: number, radius: number, height: number) {
    const cx = x + (LIGHT[0] * height) / 2;
    const cy = y + (LIGHT[1] * height) / 2;
    const half = (radius + height * 0.26) * 1.3 + 0.4;
    this.flat.uniforms.uArea.value.set(cx, cy, half, half);
    this.flat.uniforms.uTop.value = height;
    this.mesh.position.set(cx, cy, 0);
    this.mesh.scale.set(half, half, 1);
    this.dirty = true;
  }

  /** Cast from where the solid really stands, for a model that is moved or turned as a whole. */
  follow(world: Matrix4) {
    this.caster.matrixAutoUpdate = false;
    this.caster.matrix.copy(world);
    this.dirty = true;
  }

  /** Redraw the shadow texture if the solid changed. */
  update(renderer: WebGLRenderer) {
    if (!this.dirty || !this.mesh.visible) return;
    this.dirty = false;
    const keep = renderer.getRenderTarget();
    renderer.setRenderTarget(this.a);
    renderer.clear();
    renderer.render(this.casters, this.camera);
    const u = this.blur.uniforms;
    for (const [from, to, x, y] of [
      [this.a, this.b, 1, 0],
      [this.b, this.a, 0, 1],
      [this.a, this.b, 2, 0],
      [this.b, this.a, 0, 2],
    ] as const) {
      u.uMap.value = from.texture;
      u.uStep.value.set((x * 1.15) / SIZE, (y * 1.15) / SIZE);
      renderer.setRenderTarget(to);
      renderer.render(this.screen, this.camera);
    }
    renderer.setRenderTarget(keep);
  }

  dispose() {
    this.a.dispose();
    this.b.dispose();
    this.flat.dispose();
    this.blur.dispose();
    this.table.dispose();
    this.mesh.geometry.dispose();
  }
}
