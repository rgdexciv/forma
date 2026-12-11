// Ways to take a model out of the workspace: an image, a mesh for a 3D printer,
// a net to cut out and fold, and a link.

import { canvas } from "@/store/bus";
import { buildLink, encodeScene } from "@/store/share";
import { actions, getCore, useStore } from "@/store/store";
import { Chan, Group } from "@/wasm/forma";

const MM: Record<string, number> = { mm: 1, cm: 10, m: 1000, in: 25.4 };

const fileName = (ext: string) => `${useStore.getState().scene.title.replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-+|-+$/g, "").toLowerCase() || "forma"}.${ext}`;

function save(blob: Blob, name: string) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
  actions.notify(`Saved ${name}.`);
}

export async function exportImage(transparent: boolean) {
  const blob = await canvas()?.snapshot(transparent);
  if (blob) save(blob, fileName("png"));
  else actions.notify("The image could not be made. Try again.", "warn");
}

/** Binary STL of the solid, in millimetres. */
export function exportStl() {
  const core = getCore();
  const st = useStore.getState();
  // A library shape has no unit of its own: one unit prints as one centimetre.
  const library = st.scene.mode === "shapes";
  const k = library ? 10 : (MM[st.scene.solid.unit] ?? 1);
  const group = library ? Group.Shape : Group.Solid;
  const pos = core.f32(group, Chan.Positions);
  const index = core.u32(group, Chan.Indices);
  const count = index.length / 3;
  const out = new DataView(new ArrayBuffer(84 + count * 50));
  out.setUint32(80, count, true);
  for (let t = 0; t < count; t++) {
    const p = [0, 1, 2].map((c) => [0, 1, 2].map((a) => pos[index[t * 3 + c] * 3 + a] * k));
    const u = p[1].map((v, a) => v - p[0][a]);
    const w = p[2].map((v, a) => v - p[0][a]);
    const n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
    const len = Math.hypot(n[0], n[1], n[2]) || 1;
    let at = 84 + t * 50;
    for (const v of [...n.map((x) => x / len), ...p.flat()]) {
      out.setFloat32(at, v, true);
      at += 4;
    }
  }
  save(new Blob([out.buffer as ArrayBuffer], { type: "model/stl" }), fileName("stl"));
}

/** The unfolded net as an SVG whose printed size is the solid's real size. */
export function exportNet() {
  const core = getCore();
  const solid = useStore.getState().scene.solid;
  core.engine.unfold(1, solid.star);
  const p = core.f32(Group.UnfoldLine, Chan.Positions).slice();
  core.engine.unfold(solid.unfold, solid.star);
  const k = MM[solid.unit] ?? 1;
  const lines: number[][] = [];
  const seen = new Set<string>();
  // Four vertices per segment: two at its start, two at its end.
  for (let i = 0; i + 11 < p.length; i += 12) {
    const s = [p[i] * k, -p[i + 1] * k, p[i + 6] * k, -p[i + 7] * k].map((v) => Math.round(v * 1000) / 1000);
    const key = [`${s[0]},${s[1]}`, `${s[2]},${s[3]}`].sort().join(" ");
    if (seen.has(key)) continue;
    seen.add(key);
    lines.push(s);
  }
  if (!lines.length) return actions.notify("Pull the shape into a solid first.", "warn");
  const xs = lines.flatMap((s) => [s[0], s[2]]);
  const ys = lines.flatMap((s) => [s[1], s[3]]);
  const pad = 5;
  const [x0, y0] = [Math.min(...xs) - pad, Math.min(...ys) - pad];
  const [w, h] = [Math.max(...xs) - x0 + pad, Math.max(...ys) - y0 + pad];
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${w}mm" height="${h}mm" viewBox="${x0} ${y0} ${w} ${h}" fill="none" stroke="#000" stroke-width="0.3" stroke-linecap="round">${lines
    .map((s) => `<path d="M${s[0]} ${s[1]}L${s[2]} ${s[3]}"/>`)
    .join("")}</svg>`;
  save(new Blob([svg], { type: "image/svg+xml" }), fileName("svg"));
}

export async function copyLink(): Promise<boolean> {
  const link = buildLink({ fork: await encodeScene(useStore.getState().scene) });
  try {
    await navigator.clipboard.writeText(link);
    actions.notify("Link copied. Whoever opens it gets their own copy of this workspace.");
    return true;
  } catch {
    actions.notify("The browser did not allow copying. Use Classroom to get the link as text.", "warn");
    return false;
  }
}
