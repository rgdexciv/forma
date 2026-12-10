// Truss editing helpers and the model handed to the Rust solver.

import type { Core } from "@/wasm/forma";
import type { TrussScene } from "./scene";

/** Steel section used for every member: 20 cm², yield 250 MPa. */
export const MEMBER_AREA = 0.002;
export const YIELD = 250e3;
export const CAPACITY = MEMBER_AREA * YIELD;

export function trussModel(tr: TrussScene, t: number, core: Core) {
  return {
    axes: tr.space ? [0, 1, 2] : [0, 2],
    nodes: tr.nodes,
    members: tr.members.map(([a, b]) => ({ a, b, area: MEMBER_AREA })),
    supports: tr.supports.map((s) => ({ node: s.node, fixed: s.kind === "pin" ? [true, true, true] : [false, false, true] })),
    loads: tr.loads.map((l) => {
      const k = l.driver ? core.evaluate(l.driver, { t }) : 1;
      const scale = Number.isFinite(k) ? k : 0;
      return { node: l.node, force: l.force.map((f) => f * scale) };
    }),
    capacity_stress: YIELD,
  };
}

export function moveNode(tr: TrussScene, i: number, to: [number, number, number]): TrussScene {
  return { ...tr, nodes: tr.nodes.map((n, k) => (k === i ? to : n)) };
}

export function addNode(tr: TrussScene, at: [number, number, number]): TrussScene {
  if (tr.nodes.some((n) => Math.hypot(n[0] - at[0], n[1] - at[1], n[2] - at[2]) < 0.25)) return tr;
  return { ...tr, nodes: [...tr.nodes, at] };
}

export function addMember(tr: TrussScene, a: number, b: number): TrussScene {
  if (a === b || tr.members.some(([p, q]) => (p === a && q === b) || (p === b && q === a))) return tr;
  return { ...tr, members: [...tr.members, [a, b]] };
}

export function removeMember(tr: TrussScene, i: number): TrussScene {
  return { ...tr, members: tr.members.filter((_, k) => k !== i) };
}

export function removeNode(tr: TrussScene, i: number): TrussScene {
  const re = (n: number) => (n > i ? n - 1 : n);
  return {
    ...tr,
    nodes: tr.nodes.filter((_, k) => k !== i),
    members: tr.members.filter(([a, b]) => a !== i && b !== i).map(([a, b]) => [re(a), re(b)] as [number, number]),
    supports: tr.supports.filter((s) => s.node !== i).map((s) => ({ ...s, node: re(s.node) })),
    loads: tr.loads.filter((l) => l.node !== i).map((l) => ({ ...l, node: re(l.node) })),
  };
}

/** none, then pin, then roller, then none again. */
export function cycleSupport(tr: TrussScene, node: number): TrussScene {
  const cur = tr.supports.find((s) => s.node === node);
  const rest = tr.supports.filter((s) => s.node !== node);
  if (!cur) return { ...tr, supports: [...rest, { node, kind: "pin" }] };
  if (cur.kind === "pin") return { ...tr, supports: [...rest, { node, kind: "roller" }] };
  return { ...tr, supports: rest };
}

export function toggleLoad(tr: TrussScene, node: number): TrussScene {
  if (tr.loads.some((l) => l.node === node)) return { ...tr, loads: tr.loads.filter((l) => l.node !== node) };
  return { ...tr, loads: [...tr.loads, { node, force: [0, 0, -100] }] };
}

export function setLoad(tr: TrussScene, node: number, force: [number, number, number], driver?: string): TrussScene {
  return { ...tr, loads: tr.loads.map((l) => (l.node === node ? { ...l, force, driver: driver || undefined } : l)) };
}
