/** One-shot commands from the panels to the canvas that are not state. */
export const bus = new EventTarget();
export const emit = (name: "descend" | "frame") => bus.dispatchEvent(new Event(name));

export type Viewpoint = "iso" | "top" | "front" | "right" | "back" | "left" | "bottom";

/** What the chrome may ask of the canvas. */
export interface CanvasApi {
  lookFrom(v: Viewpoint): void;
  /** Below 1 moves closer. */
  zoom(factor: number): void;
  orbit(dx: number, dy: number): void;
  release(): void;
  snapshot(transparent: boolean): Promise<Blob | null>;
}

let api: CanvasApi | null = null;
export const canvas = () => api;
export const setCanvas = (next: CanvasApi | null) => {
  api = next;
};
