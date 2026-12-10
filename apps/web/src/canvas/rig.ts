// Camera rig: an orbit around a target in a Z-up world. Top-down is the
// drafting view; the signature move is the tilt from there into 3D.

import gsap from "gsap";
import { PerspectiveCamera, Vector3 } from "three";
import { clamp, reducedMotion } from "@/lib/format";

export interface Pose {
  az: number;
  polar: number;
  dist: number;
  target: Vector3;
}

const MIN_POLAR = 1e-4;
const MAX_POLAR = Math.PI / 2 - 0.02;

export const TOP = { az: -Math.PI / 2, polar: MIN_POLAR };
export const ISO = { az: -Math.PI / 2 + 0.62, polar: 1.02 };
export const FRONT = { az: -Math.PI / 2, polar: MAX_POLAR };

export class Rig {
  readonly camera = new PerspectiveCamera(35, 1, 0.1, 4000);
  az = TOP.az;
  polar = TOP.polar;
  dist = 34;
  readonly target = new Vector3();
  private tween: gsap.core.Tween | null = null;
  private busy = false;

  constructor(private onChange: () => void) {
    this.camera.up.set(0, 0, 1);
    this.apply();
  }

  apply() {
    const sp = Math.sin(this.polar);
    this.camera.position.set(
      this.target.x + this.dist * sp * Math.cos(this.az),
      this.target.y + this.dist * sp * Math.sin(this.az),
      this.target.z + this.dist * Math.cos(this.polar),
    );
    this.camera.lookAt(this.target);
    this.camera.updateMatrixWorld();
    this.onChange();
  }

  /** True while looking straight down at the drafting plane. */
  get flat() {
    return this.polar < 0.06;
  }

  /** World units covered by one CSS pixel at the target. */
  wpp(viewportHeight: number) {
    return (2 * this.dist * Math.tan((this.camera.fov * Math.PI) / 360)) / Math.max(1, viewportHeight);
  }

  orbit(dx: number, dy: number) {
    this.stop();
    this.az -= dx * 0.006;
    this.polar = clamp(this.polar - dy * 0.006, MIN_POLAR, MAX_POLAR);
    this.apply();
  }

  pan(dx: number, dy: number, viewportHeight: number) {
    this.stop();
    const k = this.wpp(viewportHeight);
    const e = this.camera.matrixWorld.elements;
    this.target.x += -e[0] * dx * k + e[4] * dy * k;
    this.target.y += -e[1] * dx * k + e[5] * dy * k;
    this.target.z += -e[2] * dx * k + e[6] * dy * k;
    this.apply();
  }

  zoom(factor: number) {
    this.stop();
    this.dist = clamp(this.dist * factor, 1.5, 900);
    this.apply();
  }

  stop() {
    this.tween?.kill();
    this.tween = null;
    this.busy = false;
  }

  /** Glide to a pose. Azimuth takes the short way round. */
  to(pose: Partial<Pose>, duration = 1.1, ease = "power3.inOut") {
    this.stop();
    const from = { az: this.az, polar: this.polar, dist: this.dist, x: this.target.x, y: this.target.y, z: this.target.z };
    let az = pose.az ?? this.az;
    while (az - from.az > Math.PI) az -= 2 * Math.PI;
    while (az - from.az < -Math.PI) az += 2 * Math.PI;
    const end = {
      az,
      polar: clamp(pose.polar ?? this.polar, MIN_POLAR, MAX_POLAR),
      dist: pose.dist ?? this.dist,
      x: pose.target?.x ?? this.target.x,
      y: pose.target?.y ?? this.target.y,
      z: pose.target?.z ?? this.target.z,
    };
    const write = () => {
      this.az = from.az;
      this.polar = from.polar;
      this.dist = from.dist;
      this.target.set(from.x, from.y, from.z);
      this.apply();
    };
    if (reducedMotion() || duration <= 0) {
      Object.assign(from, end);
      write();
      return;
    }
    const done = () => {
      this.busy = false;
    };
    this.busy = true;
    this.tween = gsap.to(from, { ...end, duration, ease, onUpdate: write, onComplete: done, onInterrupt: done });
  }

  /** True from the moment a glide is asked for until it ends or is cut short. */
  get moving() {
    return this.busy;
  }
}
