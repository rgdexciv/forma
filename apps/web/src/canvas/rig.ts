// Camera rig: an orbit around a target in a Z-up world. Top-down is the
// drafting view; the signature move is the tilt from there into 3D.
//
// `dist` is always the distance a normal 35 degree lens would need. The real
// lens can be longer: `lens` runs from 0 (normal) to 1 (so long that parallels
// stay parallel), and the camera backs away to match, so the model keeps its
// size while the perspective drains out of it.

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
/** Side views stop just above the table. */
const MAX_POLAR = Math.PI / 2 - 0.02;
/** Free orbit goes all the way round, under the table to look at the bottom. */
const LOW_POLAR = Math.PI - 1e-4;
const FOV = 35;
const LONG_FOV = 1.6;
const HALF_TAN = Math.tan((FOV * Math.PI) / 360);

export const TOP = { az: -Math.PI / 2, polar: MIN_POLAR };
export const ISO = { az: -Math.PI / 2 + 0.62, polar: 1.02 };
export const FRONT = { az: -Math.PI / 2, polar: MAX_POLAR };
export const RIGHT = { az: 0, polar: MAX_POLAR };
export const BACK = { az: Math.PI / 2, polar: MAX_POLAR };
export const LEFT = { az: Math.PI, polar: MAX_POLAR };
export const BOTTOM = { az: -Math.PI / 2, polar: LOW_POLAR };

export class Rig {
  readonly camera = new PerspectiveCamera(FOV, 1, 0.1, 4000);
  az = TOP.az;
  polar = TOP.polar;
  dist = 34;
  lens = 0;
  readonly target = new Vector3();
  private tween: gsap.core.Tween | null = null;
  private lensTween: gsap.core.Tween | null = null;
  private busy = false;
  /** Angular velocity in radians a second, carried on after the hand lets go. */
  private spin = { az: 0, polar: 0, at: 0, free: false };
  /** Zoom still to be spent, as a logarithm, about a fixed world point. */
  private pending = 0;
  private anchor: Vector3 | null = null;
  /** Turning by itself, radians a second about the vertical; 0 is still. */
  private drift = 0;
  /** A pose another screen is showing, eased toward a little every frame. */
  private chase: { az: number; polar: number; dist: number; x: number; y: number; z: number } | null = null;

  constructor(private onChange: () => void) {
    this.camera.up.set(0, 0, 1);
    this.apply();
  }

  apply() {
    const fov = FOV * Math.pow(LONG_FOV / FOV, this.lens);
    const reach = (this.dist * HALF_TAN) / Math.tan((fov * Math.PI) / 360);
    const near = Math.max(0.1, reach * 0.02);
    const far = reach + 4000;
    if (fov !== this.camera.fov || near !== this.camera.near || far !== this.camera.far) {
      this.camera.fov = fov;
      this.camera.near = near;
      this.camera.far = far;
      this.camera.updateProjectionMatrix();
    }
    const sp = Math.sin(this.polar);
    this.camera.position.set(this.target.x + reach * sp * Math.cos(this.az), this.target.y + reach * sp * Math.sin(this.az), this.target.z + reach * Math.cos(this.polar));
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
    return (2 * this.dist * HALF_TAN) / Math.max(1, viewportHeight);
  }

  /** The distance at which one CSS pixel covers `wpp` world units. */
  distFor(wpp: number, viewportHeight: number) {
    return (wpp * Math.max(1, viewportHeight)) / (2 * HALF_TAN);
  }

  /** Turn slowly round the model without a hand on it: a display that shows every side. */
  turn(rate: number) {
    this.drift = reducedMotion() ? 0 : rate;
  }

  /**
   * Follow a camera that arrives a few times a second: ease toward each pose instead of
   * jumping to it, so the turn stays smooth between updates.
   */
  follow(pose: Pose) {
    this.tween?.kill();
    this.tween = null;
    this.busy = false;
    this.spin.free = false;
    this.pending = 0;
    let az = pose.az;
    while (az - this.az > Math.PI) az -= 2 * Math.PI;
    while (az - this.az < -Math.PI) az += 2 * Math.PI;
    this.chase = { az, polar: clamp(pose.polar, MIN_POLAR, LOW_POLAR), dist: clamp(pose.dist, 1.5, 900), x: pose.target.x, y: pose.target.y, z: pose.target.z };
    if (reducedMotion()) this.step(1);
  }

  orbit(dx: number, dy: number) {
    this.stop();
    const now = performance.now();
    const dt = Math.max(1 / 240, (now - this.spin.at) / 1000);
    const [da, dp] = [-dx * 0.006, -dy * 0.006];
    const k = dt > 0.08 ? 1 : 0.35;
    this.spin.az += (da / dt - this.spin.az) * k;
    this.spin.polar += (dp / dt - this.spin.polar) * k;
    this.spin.at = now;
    this.az += da;
    this.polar = clamp(this.polar + dp, MIN_POLAR, LOW_POLAR);
    this.apply();
  }

  /** The hand let go: keep turning with the speed it had, and slow down. */
  release() {
    const s = this.spin;
    if (reducedMotion() || performance.now() - s.at > 50 || Math.hypot(s.az, s.polar) < 0.35) return;
    s.az = clamp(s.az, -7, 7);
    s.polar = clamp(s.polar, -4, 4);
    s.free = true;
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

  /** Scale the view about a world point, so whatever is under the pointer stays there. */
  private scale(factor: number, about: Vector3 | null) {
    const next = clamp(this.dist * factor, 1.5, 900);
    const f = next / this.dist;
    this.dist = next;
    if (about) this.target.sub(about).multiplyScalar(f).add(about);
  }

  zoom(factor: number) {
    this.stop();
    this.scale(factor, null);
    this.apply();
  }

  /** Zoom by wheel or button: spent over the next few frames. */
  glideZoom(factor: number, about: Vector3 | null = null) {
    this.tween?.kill();
    this.tween = null;
    this.busy = false;
    this.spin.free = false;
    this.anchor = about;
    if (reducedMotion()) {
      this.scale(factor, about);
      this.apply();
      return;
    }
    this.pending = clamp(this.pending + Math.log(factor), -2.5, 2.5);
  }

  /** Advance momentum and zoom. Called once a frame. */
  step(dt: number) {
    if (!this.spin.free && this.pending === 0 && !this.chase && this.drift === 0) return;
    this.az += this.drift * dt;
    if (this.chase) {
      const c = this.chase;
      const k = 1 - Math.exp(-dt * 16);
      this.az += (c.az - this.az) * k;
      this.polar += (c.polar - this.polar) * k;
      this.dist *= Math.pow(c.dist / this.dist, k);
      this.target.set(this.target.x + (c.x - this.target.x) * k, this.target.y + (c.y - this.target.y) * k, this.target.z + (c.z - this.target.z) * k);
      const near = Math.abs(c.az - this.az) + Math.abs(c.polar - this.polar) < 2e-4 && Math.abs(c.dist / this.dist - 1) < 2e-4 && Math.hypot(c.x - this.target.x, c.y - this.target.y, c.z - this.target.z) < this.dist * 2e-4;
      if (near || dt >= 1) {
        this.az = c.az;
        this.polar = c.polar;
        this.dist = c.dist;
        this.target.set(c.x, c.y, c.z);
        this.chase = null;
      }
    }
    if (this.spin.free) {
      const s = this.spin;
      this.az += s.az * dt;
      this.polar = clamp(this.polar + s.polar * dt, MIN_POLAR, LOW_POLAR);
      const drag = Math.exp(-dt * 5.2);
      s.az *= drag;
      s.polar *= drag;
      if (Math.hypot(s.az, s.polar) < 0.02) s.free = false;
    }
    if (this.pending !== 0) {
      const part = Math.abs(this.pending) < 0.002 ? this.pending : this.pending * (1 - Math.exp(-dt * 20));
      this.pending -= part;
      this.scale(Math.exp(part), this.anchor);
    }
    this.apply();
  }

  stop() {
    this.tween?.kill();
    this.tween = null;
    this.busy = false;
    this.spin.free = false;
    this.pending = 0;
    this.chase = null;
  }

  /** Change between a normal and a parallel lens, keeping the model's size. */
  setLens(to: number) {
    this.lensTween?.kill();
    if (reducedMotion()) {
      this.lens = to;
      this.apply();
      return;
    }
    const o = { v: this.lens };
    this.lensTween = gsap.to(o, {
      v: to,
      duration: 0.6,
      ease: "power2.inOut",
      onUpdate: () => {
        this.lens = o.v;
        this.apply();
      },
    });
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
      polar: clamp(pose.polar ?? this.polar, MIN_POLAR, LOW_POLAR),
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
    // Already there: a glide to nowhere would only keep the frame loop awake.
    const still = (Object.keys(end) as (keyof typeof end)[]).every((k) => Math.abs(end[k] - from[k]) < 1e-9);
    if (reducedMotion() || duration <= 0 || still) {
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
    return this.busy || this.spin.free || this.pending !== 0 || this.chase !== null || this.drift !== 0;
  }
}
