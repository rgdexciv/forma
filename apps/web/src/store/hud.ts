// Values that change with every pointer move or camera frame. They bypass React
// state: subscribers write them straight into the page.

export interface Hud {
  /** Where the pointer meets the working plane, in world units. */
  cursor: [number, number] | null;
  /** Names of the two axes the cursor reads on. */
  axes: [string, string];
  /** World units per CSS pixel at the model. */
  wpp: number;
  /** World-to-view rotation, row by row. */
  view: number[];
}

export const hud: Hud = { cursor: null, axes: ["x", "y"], wpp: 0.02, view: [1, 0, 0, 0, 1, 0, 0, 0, 1] };

const listeners = new Set<(h: Hud) => void>();

export function onHud(f: (h: Hud) => void): () => void {
  listeners.add(f);
  f(hud);
  return () => void listeners.delete(f);
}

export function setHud(patch: Partial<Hud>) {
  Object.assign(hud, patch);
  for (const f of listeners) f(hud);
}
