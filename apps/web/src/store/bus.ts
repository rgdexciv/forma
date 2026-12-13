/** One-shot commands from the panels to the canvas that are not state. */
export const bus = new EventTarget();
export const emit = (name: "descend" | "frame") => bus.dispatchEvent(new Event(name));

export type Viewpoint = "iso" | "top" | "front" | "right" | "back" | "left" | "bottom";

/** A camera as any screen can show it: the direction, the point looked at, and the world width that fits across. */
export interface CameraPose {
  az: number;
  polar: number;
  x: number;
  y: number;
  z: number;
  span: number;
}

/** What the chrome may ask of the canvas. */
export interface CanvasApi {
  lookFrom(v: Viewpoint): void;
  /** Below 1 moves closer. */
  zoom(factor: number): void;
  orbit(dx: number, dy: number): void;
  release(): void;
  snapshot(transparent: boolean): Promise<Blob | null>;
  pose(): CameraPose;
  /** Ease toward a camera another screen is showing. */
  follow(pose: CameraPose): void;
  /** Turn slowly by itself, radians a second; 0 stops. */
  turn(rate: number): void;
  /** Where a point of the world is on the canvas, in CSS pixels. */
  project(x: number, y: number, z: number): { x: number; y: number; behind: boolean };
}

let api: CanvasApi | null = null;
export const canvas = () => api;
export const setCanvas = (next: CanvasApi | null) => {
  api = next;
};
