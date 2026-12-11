// One store for the whole workspace. The scene is the source of truth; the
// Rust engine is told about every change to the solid and answers with exact
// measures. Undo history lives in the engine as scene snapshots.

import gsap from "gsap";
import { create } from "zustand";
import { reducedMotion } from "@/lib/format";
import { shapeTitle, type AtlasEntry, type Core, type Metrics, type ShapeInfo, type ShapeJson } from "@/wasm/forma";
import { detectTheorem, evalEquation, planInverse, solveInverse } from "./equations";
import { defaultBinding, isClosedShape, isDrivable, measureValue, MEASURES, setMeasure, starterEquations, volumeEquation } from "./measures";
import { deleteWorkspace, lastWorkspaceId, listWorkspaces, loadWorkspace, saveWorkspace, type WorkspaceMeta } from "./persist";
import { fetchScene, importHostKey, joinRoom, makeHostKeys, publishScene, secureId, signHost, verifyHost, type HostMessage, type Room, type RoomMessage } from "./room";
import { DEFAULT_SHAPE, emptySolid, newScene, normalizeScene, TRUSS_PRESETS, uid, type Equation, type MeasureId, type Mode, type Scene, type SolidScene } from "./scene";
import { buildLink, clearLink, decodeScene, encodeScene, forkScene, readLink } from "./share";

export type Tool = "select" | "sketch" | "rect" | "circle" | "ngon" | "pull" | "measure" | "orbit" | "node" | "member" | "support" | "load" | "erase";

/** Tools that draw a new outline on the table. */
export const DRAWING: ReadonlySet<Tool> = new Set<Tool>(["sketch", "rect", "circle", "ngon"]);

/** Optional parts of each bench's drawing that can be shown or hidden. */
export type Layer = "contours" | "mesh" | "floor" | "tangent" | "darts" | "flow" | "lattice" | "sphere" | "forces" | "deflection" | "faces" | "edges";

export interface Submission {
  from: string;
  name: string;
  scene: Scene;
  metrics: Metrics;
}

export interface Poll {
  question: string;
  options: string[];
  votes: number[];
  voted: number | null;
}

export interface UI {
  tool: Tool;
  snap: boolean;
  theme: "light" | "dark";
  /** How the solid is drawn. */
  style: "glass" | "clay" | "xray";
  /** Parallel projection instead of perspective. */
  parallel: boolean;
  /** Sides of the next regular polygon. */
  sides: number;
  layers: Record<Layer, boolean>;
  inspector: boolean;
  palette: boolean;
  /** Playback rate of the timeline. */
  rate: number;
  /** A variable chip waiting for a click on the model. */
  armed: { eq: string; name: string } | null;
  /** Measure highlighted on the model. */
  hot: MeasureId | null;
  /** Chip the tether is drawn from. */
  hotChip: { eq: string; name: string } | null;
  /** Inverse solve waiting for the user to pick which dimension gives way. */
  pending: { eq: string; name: string; value: number; options: { name: string; measure: MeasureId }[] } | null;
  notice: { text: string; tone: "info" | "warn"; id: number } | null;
  atlas: boolean;
  classroom: boolean;
  present: boolean;
  hideAnswers: boolean;
  playing: boolean;
  fieldPlaying: boolean;
  trussPick: { kind: "node" | "member"; index: number } | null;
  /** 0 is the identity, 1 the full matrix. */
  matrixK: number;
  /** Bumped to replay the ink-draw reveal. */
  inkRev: number;
  /** Bumped to ask the camera to frame the model again. */
  frameRev: number;
  /** Frames the camera on the model in 3D when true, flat when false. */
  frameIso: boolean;
  compare: Submission[];
  /** The shape library is open. */
  library: boolean;
  /** A shape in four or more dimensions keeps turning. */
  hyperSpin: boolean;
  /** Turn in the xw, yw and zw planes, radians. */
  hyper: [number, number, number];
  /** A shape's animation is playing. */
  shapePlaying: boolean;
}

export interface RoomState {
  id: string | null;
  role: "host" | "student" | null;
  backend: "supabase" | "local" | null;
  link: string | null;
  /** The room's public signing key, carried in the link. */
  hostKey: string | null;
  prompt: string;
  frozen: boolean;
  peers: number;
  submissions: Submission[];
  submitted: boolean;
  poll: Poll | null;
}

export interface State {
  ready: boolean;
  scene: Scene;
  metrics: Metrics;
  /** Bumped whenever the engine's solid buffers were rewritten. */
  rev: number;
  /** The library shape last built, with its exact facts. */
  shape: ShapeInfo | null;
  /** Bumped whenever the engine's shape buffers were rewritten. */
  shapeRev: number;
  ui: UI;
  hist: { canUndo: boolean; canRedo: boolean; undoLabel: string | null; redoLabel: string | null };
  workspaces: WorkspaceMeta[];
  room: RoomState;
}

const EMPTY_METRICS: Metrics = {
  solid: false,
  volume: 0,
  surface_area: 0,
  base_area: 0,
  base_perimeter: 0,
  lateral_area: 0,
  height: 0,
  vertices: 0,
  edges: 0,
  faces: 0,
  euler: 0,
};

const initialUI: UI = {
  tool: "sketch",
  snap: true,
  theme: "light",
  style: "glass",
  parallel: false,
  sides: 6,
  layers: { contours: true, mesh: true, floor: true, tangent: false, darts: true, flow: true, lattice: true, sphere: false, forces: true, deflection: false, faces: true, edges: true },
  inspector: true,
  palette: false,
  rate: 1,
  armed: null,
  hot: null,
  hotChip: null,
  pending: null,
  notice: null,
  atlas: false,
  classroom: false,
  present: false,
  hideAnswers: false,
  playing: false,
  fieldPlaying: true,
  trussPick: null,
  matrixK: 1,
  inkRev: 0,
  frameRev: 0,
  frameIso: false,
  compare: [],
  library: false,
  hyperSpin: true,
  hyper: [0.45, 0.25, 0.15],
  shapePlaying: false,
};

export const useStore = create<State>(() => ({
  ready: false,
  scene: newScene(),
  metrics: EMPTY_METRICS,
  rev: 0,
  shape: null,
  shapeRev: 0,
  ui: initialUI,
  hist: { canUndo: false, canRedo: false, undoLabel: null, redoLabel: null },
  workspaces: [],
  room: { id: null, role: null, backend: null, link: null, hostKey: null, prompt: "", frozen: false, peers: 0, submissions: [], submitted: false, poll: null },
}));

const get = useStore.getState;
const set = useStore.setState;

let core: Core;
let room: Room | null = null;
const me = secureId();
let saveTimer: ReturnType<typeof setTimeout> | undefined;
let noticeTimer: ReturnType<typeof setTimeout> | undefined;
let tween: gsap.core.Tween | null = null;
/** True from the moment an animation is asked for until it ends or is cut short. */
let busy = false;
const idle = () => {
  busy = false;
};
/** Stop whatever is animating. */
function halt() {
  tween?.kill();
  tween = null;
  busy = false;
}

export const getCore = () => core;

/** Push the solid into the engine and read its exact measures back. */
export function applySolid(s: SolidScene): Metrics {
  if (s.shape && isClosedShape(s.shape) && core.setShape(s.shape)) {
    core.engine.extrude(s.height);
    const m = core.metrics();
    if (s.shape.kind !== "circle") return m;
    // The engine draws a circle as a fine polygon, which measures slightly small.
    // A circle's own measures are known exactly: report those.
    const { r } = s.shape;
    const base = Math.PI * r * r;
    const rim = 2 * Math.PI * r;
    const h = m.solid ? s.height : 0;
    return { ...m, base_area: base, base_perimeter: rim, volume: base * h, lateral_area: rim * h, surface_area: m.solid ? 2 * base + rim * h : m.surface_area };
  }
  core.engine.extrude(0);
  return EMPTY_METRICS;
}

/** Identity of the shape in the buffers now, so it is built once per change. */
let shapeKey = "";

/** Build the library shape if the scene shows one that is not built yet. */
function buildShape(scene: Scene): Pick<State, "shape" | "shapeRev"> | null {
  if (scene.mode !== "shapes") return null;
  const known = core.shape(scene.shapes.id) ? scene.shapes : { id: core.shape(DEFAULT_SHAPE) ? DEFAULT_SHAPE : (core.shapes().shapes[0]?.id ?? ""), params: {} };
  const key = `${known.id}|${JSON.stringify(known.params)}`;
  if (key === shapeKey) return null;
  shapeKey = key;
  return { shape: known.id ? core.shapeBuild(known.id, known.params) : null, shapeRev: get().shapeRev + 1 };
}

function ui(patch: Partial<UI>) {
  set((st) => ({ ui: { ...st.ui, ...patch } }));
}

function syncHistory() {
  const h = core.historyStatus();
  set({ hist: { canUndo: h.can_undo, canRedo: h.can_redo, undoLabel: h.undo_label, redoLabel: h.redo_label } });
}

function scheduleSave() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    void saveWorkspace(get().scene);
  }, 500);
}

interface Commit {
  label: string;
  /** Edits sharing a key collapse into one undo step. */
  key?: string;
}

function replaceScene(scene: Scene, commit?: Commit, solidChanged = true) {
  const metrics = solidChanged ? applySolid(scene.solid) : get().metrics;
  const shape = buildShape(scene);
  set((st) => ({ scene, metrics, rev: solidChanged ? st.rev + 1 : st.rev, ...shape }));
  if (commit) {
    core.engine.history_push(commit.label, commit.key ?? "", JSON.stringify(scene));
    syncHistory();
  }
  scheduleSave();
}

function mutate(fn: (s: Scene) => Scene, commit?: Commit) {
  const prev = get().scene;
  const next = fn(prev);
  if (next === prev) return;
  replaceScene(next, commit, next.solid !== prev.solid);
}

function mutateSolid(fn: (s: SolidScene) => SolidScene | null, commit?: Commit): boolean {
  const prev = get().scene;
  const solid = fn(prev.solid);
  if (!solid || solid === prev.solid) return false;
  replaceScene({ ...prev, solid }, commit, true);
  return true;
}

function notify(text: string, tone: "info" | "warn" = "info") {
  clearTimeout(noticeTimer);
  ui({ notice: { text, tone, id: Date.now() } });
  noticeTimer = setTimeout(() => ui({ notice: null }), 6000);
}

function makeEquation(src: string, bind: Record<string, MeasureId>, theorem?: Equation["theorem"]): Equation {
  return { id: uid(), src, bind, consts: {}, theorem };
}

/** Bind every variable of `src` that has an obvious meaning for this shape. */
function autoBind(src: string, shape: ShapeJson | null, keep: Record<string, MeasureId> = {}): Record<string, MeasureId> {
  const p = core.parse(src);
  const bind: Record<string, MeasureId> = {};
  for (const name of p.vars ?? []) {
    const id = keep[name] ?? defaultBinding(shape, name);
    if (id) bind[name] = id;
  }
  return bind;
}

function resetHistory(scene: Scene) {
  core.engine.history_clear();
  core.engine.history_push("Open", "", JSON.stringify(scene));
  syncHistory();
}

function openScene(scene: Scene, frameIso?: boolean) {
  halt();
  const metrics = applySolid(scene.solid);
  const shape = buildShape(scene);
  set((st) => ({
    scene,
    metrics,
    ...shape,
    rev: st.rev + 1,
    ui: {
      ...st.ui,
      armed: null,
      hot: null,
      hotChip: null,
      pending: null,
      trussPick: null,
      compare: [],
      matrixK: 1,
      tool: scene.mode === "solid" && !scene.solid.shape ? "sketch" : "select",
      frameRev: st.ui.frameRev + 1,
      frameIso: frameIso ?? (scene.mode !== "solid" || scene.solid.height > 0),
      inkRev: st.ui.inkRev + 1,
    },
  }));
  resetHistory(scene);
  scheduleSave();
}

async function refreshWorkspaces() {
  set({ workspaces: await listWorkspaces() });
}

// ------------------------------------------------------------- classroom --

function tally(scene: Scene): Metrics {
  const m = applySolid(scene.solid);
  applySolid(get().scene.solid);
  return m;
}

/** Host only: the private half of the room's signing key. */
let signKey: CryptoKey | null = null;
/** Student only: the instructor's public key, taken from the link. */
let hostKey: CryptoKey | null = null;
/** Highest sequence number acted on. Older or repeated messages are replays. */
let lastSeq = 0;
let sentSeq = 0;
const voters = new Set<string>();
const MAX_SUBMISSIONS = 200;
const MAX_VOTERS = 5000;

const isSender = (v: unknown): v is string => typeof v === "string" && v.length > 0 && v.length <= 64;

type HostBody = { type: "freeze"; scene: Scene; prompt: string } | { type: "poll"; question: string; options: string[] } | { type: "reveal" };

/** Sign and send a message only the instructor may send. Returns its sequence number, or 0 if it could not be signed. */
async function sendHost(body: HostBody): Promise<number> {
  const id = get().room.id;
  if (!room || !id || !signKey) return 0;
  sentSeq = Math.max(sentSeq + 1, Date.now());
  const message = { ...body, from: me, seq: sentSeq, sig: "" } as HostMessage;
  message.sig = await signHost(signKey, id, message);
  room?.send(message);
  return message.seq;
}

/**
 * A message that changes what students see. Anyone in the room can put
 * bytes on the channel, so it is acted on only if it carries the
 * instructor's signature and is newer than the last one accepted.
 */
async function acceptHost(m: HostMessage) {
  const id = get().room.id;
  if (get().room.role !== "student" || !id || !hostKey) return;
  if (typeof m.sig !== "string" || m.sig.length > 200 || !Number.isSafeInteger(m.seq) || m.seq <= lastSeq) return;
  if (!(await verifyHost(hostKey, id, m))) return;
  if (m.seq <= lastSeq || get().room.id !== id) return;
  lastSeq = m.seq;
  switch (m.type) {
    case "freeze": {
      const scene = normalizeScene(m.scene);
      if (!scene) return;
      const prompt = typeof m.prompt === "string" ? m.prompt.slice(0, 300) : "";
      set((s) => ({ room: { ...s.room, prompt, frozen: true, submitted: false } }));
      openScene(forkScene(scene, `${scene.title} (my copy)`));
      notify("Your instructor shared a new scene. This copy is yours to change.");
      break;
    }
    case "poll": {
      if (typeof m.question !== "string" || !Array.isArray(m.options)) return;
      const options = m.options.filter((o): o is string => typeof o === "string" && o.trim() !== "").slice(0, 8).map((o) => o.slice(0, 120));
      if (options.length < 2) return;
      set((s) => ({ room: { ...s.room, poll: { question: m.question.slice(0, 300), options, votes: options.map(() => 0), voted: null } } }));
      ui({ classroom: true });
      actions.setHideAnswers(true);
      break;
    }
    case "reveal":
      actions.setHideAnswers(false);
      break;
  }
}

/** Everything on the channel is untrusted input: check its shape before using any of it. */
function onRoomMessage(raw: unknown) {
  if (!raw || typeof raw !== "object") return;
  const m = raw as RoomMessage;
  if (!isSender(m.from) || m.from === me) return;
  const st = get();
  switch (m.type) {
    case "hello":
      if (st.room.role === "host") {
        set((s) => ({ room: { ...s.room, peers: Math.min(999, s.room.peers + 1) } }));
        // Late joiners get the current poll.
        if (st.room.poll) void sendHost({ type: "poll", question: st.room.poll.question, options: st.room.poll.options });
      }
      break;
    case "freeze":
    case "poll":
    case "reveal":
      void acceptHost(m);
      break;
    case "submit": {
      if (st.room.role !== "host") break;
      const scene = normalizeScene(m.scene);
      if (!scene) break;
      const known = st.room.submissions.some((x) => x.from === m.from);
      if (!known && st.room.submissions.length >= MAX_SUBMISSIONS) break;
      const name = (typeof m.name === "string" ? m.name : "").trim().slice(0, 40) || "Anonymous";
      const sub: Submission = { from: m.from, name, scene, metrics: tally(scene) };
      set((s) => ({ room: { ...s.room, submissions: [...s.room.submissions.filter((x) => x.from !== m.from), sub] } }));
      break;
    }
    case "vote": {
      // One vote per sender.
      if (st.room.role !== "host" || !st.room.poll || !Number.isInteger(m.option) || voters.has(m.from) || voters.size >= MAX_VOTERS) break;
      if (m.option < 0 || m.option >= st.room.poll.votes.length) break;
      voters.add(m.from);
      const votes = [...st.room.poll.votes];
      votes[m.option] += 1;
      set((s) => ({ room: { ...s.room, poll: s.room.poll ? { ...s.room.poll, votes } : null } }));
      break;
    }
  }
}

function enterRoom(id: string, role: "host" | "student") {
  room?.close();
  room = joinRoom(id, onRoomMessage);
  voters.clear();
  set((s) => ({ room: { ...s.room, id, role, backend: room!.backend, peers: 0, submissions: [], submitted: false, poll: null } }));
  if (role === "student") room.send({ type: "hello", from: me });
}

// --------------------------------------------------------------- actions --

export const actions = {
  async boot(c: Core) {
    core = c;
    let theme: "light" | "dark" = "light";
    try {
      theme = document.documentElement.dataset.theme === "dark" ? "dark" : "light";
    } catch {}
    ui({ theme });

    const link = readLink();
    let scene: Scene | null = null;
    let forked = false;
    if (link.fork) {
      const shared = await decodeScene(link.fork);
      if (shared) {
        scene = forkScene(shared, `${shared.title} (my copy)`);
        forked = true;
      }
    } else if (link.scene) {
      const shared = normalizeScene(await fetchScene(link.scene));
      if (shared) {
        scene = forkScene(shared, `${shared.title} (my copy)`);
        forked = true;
      }
    }
    if (!scene) {
      const last = lastWorkspaceId();
      if (last) scene = await loadWorkspace(last);
    }
    openScene(scene ?? newScene());
    if (link.room) {
      // The link names the instructor's key and the moment it was made:
      // only messages signed with that key, and newer than the link, are obeyed.
      hostKey = link.hk ? await importHostKey(link.hk) : null;
      lastSeq = link.since ?? 0;
      enterRoom(link.room, "student");
      set((s) => ({ room: { ...s.room, frozen: forked, prompt: link.prompt ?? "" } }));
      ui({ classroom: true });
    }
    if (link.fork || link.scene) clearLink();
    set({ ready: true });
    void refreshWorkspaces();
  },

  // ---- workspace

  newWorkspace() {
    void saveWorkspace(get().scene).then(refreshWorkspaces);
    openScene(newScene());
  },

  async openWorkspace(id: string) {
    await saveWorkspace(get().scene);
    const scene = await loadWorkspace(id);
    if (scene) openScene(scene);
    void refreshWorkspaces();
  },

  async removeWorkspace(id: string) {
    await deleteWorkspace(id);
    if (id === get().scene.id) openScene(newScene());
    void refreshWorkspaces();
  },

  rename(title: string) {
    mutate((s) => ({ ...s, title: title.trim() || "Untitled sketch" }), { label: "Rename", key: "rename" });
    void refreshWorkspaces();
  },

  refreshWorkspaces,

  setMode(mode: Mode) {
    if (get().scene.mode === mode) return;
    halt();
    mutate((s) => ({ ...s, mode }), { label: `Open ${mode} bench` });
    const s = get().scene;
    ui({
      tool: mode === "solid" && !s.solid.shape ? "sketch" : "select",
      armed: null,
      hot: null,
      hotChip: null,
      pending: null,
      trussPick: null,
      matrixK: 1,
      frameRev: get().ui.frameRev + 1,
      frameIso: mode !== "solid" || s.solid.height > 0,
    });
  },

  setTool(tool: Tool) {
    ui({ tool, armed: null });
  },

  setUI: ui,
  notify,

  toggleLayer(id: Layer) {
    const on = get().ui.layers;
    ui({ layers: { ...on, [id]: !on[id] } });
  },

  /** A ready-made outline, already pulled up, for a first model without drawing. */
  startFrom(shape: ShapeJson, height: number) {
    actions.drawShape(shape);
    actions.setMeasure("height", height, { label: "Pull height" });
    actions.seal();
    ui({ tool: "select", frameRev: get().ui.frameRev + 1, frameIso: true });
  },

  setTheme(theme: "light" | "dark") {
    const root = document.documentElement;
    root.classList.add("theme-switching");
    root.dataset.theme = theme;
    try {
      localStorage.setItem("forma-theme", theme);
    } catch {}
    void root.offsetHeight;
    requestAnimationFrame(() => root.classList.remove("theme-switching"));
    ui({ theme });
  },

  setPresent(on: boolean) {
    document.documentElement.dataset.present = String(on);
    ui({ present: on });
  },

  setHideAnswers(on: boolean) {
    document.documentElement.dataset.hideAnswers = String(on);
    ui({ hideAnswers: on });
  },

  // ---- history

  undo() {
    halt();
    const raw = core.engine.history_undo();
    const scene = raw ? normalizeScene(JSON.parse(raw)) : null;
    if (scene) {
      const metrics = applySolid(scene.solid);
      const shape = buildShape(scene);
      set((st) => ({ scene, metrics, ...shape, rev: st.rev + 1, ui: { ...st.ui, pending: null, armed: null, trussPick: null } }));
      scheduleSave();
    }
    syncHistory();
  },

  redo() {
    halt();
    const raw = core.engine.history_redo();
    const scene = raw ? normalizeScene(JSON.parse(raw)) : null;
    if (scene) {
      const metrics = applySolid(scene.solid);
      const shape = buildShape(scene);
      set((st) => ({ scene, metrics, ...shape, rev: st.rev + 1, ui: { ...st.ui, pending: null, armed: null, trussPick: null } }));
      scheduleSave();
    }
    syncHistory();
  },

  /** End a drag: the next edit starts a new undo step. */
  seal() {
    core.engine.history_seal();
  },

  mutate,
  mutateSolid,

  // ---- solid

  drawShape(shape: ShapeJson) {
    if (!isClosedShape(shape)) {
      mutateSolid((s) => ({ ...emptySolid(), unit: s.unit, shape }), { label: "Draw line" });
      ui({ inkRev: get().ui.inkRev + 1 });
      notify("Open strokes stay flat. Close the loop to get a shape you can pull up.");
      return;
    }
    // Put the right-angle corner first so a, b and C always mean the same thing.
    if (shape.kind === "triangle" && shape.right_at != null && shape.right_at !== 0) {
      const k = shape.right_at;
      shape = { ...shape, points: [shape.points[k], shape.points[(k + 1) % 3], shape.points[(k + 2) % 3]], right_at: 0 };
    }
    const equations = starterEquations(shape).map((e) => makeEquation(e.src, e.bind, e.theorem));
    mutateSolid((s) => ({ ...emptySolid(), unit: s.unit, shape, equations }), { label: `Draw ${shape.kind === "regular" ? "polygon" : shape.kind}` });
    ui({ tool: "pull", inkRev: get().ui.inkRev + 1, armed: null, pending: null });
  },

  clearSolid() {
    mutateSolid((s) => ({ ...emptySolid(), unit: s.unit }), { label: "Clear" });
    ui({ tool: "sketch", armed: null, pending: null, frameRev: get().ui.frameRev + 1, frameIso: false });
  },

  /** Set a free dimension. Adds the volume equation the first time a shape gains height. */
  setMeasure(id: MeasureId, value: number, commit?: Commit): boolean {
    return mutateSolid((s) => {
      const next = setMeasure(s, id, value);
      if (!next) return null;
      if (id === "height" && s.height <= 0 && next.height > 0 && s.shape) {
        const usesHeight = next.equations.some((e) => Object.values(e.bind).includes("height"));
        if (!usesHeight) {
          const v = volumeEquation(s.shape);
          return { ...next, equations: [...next.equations, makeEquation(v.src, v.bind)] };
        }
      }
      return next;
    }, commit);
  },

  setShape(shape: ShapeJson, commit?: Commit) {
    mutateSolid((s) => ({ ...s, shape }), commit);
  },

  setSolidView(view: SolidScene["view"]) {
    const before = get().scene.solid.view;
    mutateSolid((s) => ({ ...s, view: s.view === view ? "none" : view, unfold: view === "unfold" && s.view !== "unfold" ? 0 : s.unfold }), { label: "Change view" });
    const now = get().scene.solid.view;
    if (now === "unfold") actions.animateUnfold(1);
    // The net needs far more room than the solid: reframe on the way in and out.
    if (now === "unfold" || before === "unfold") ui({ frameRev: get().ui.frameRev + 1, frameIso: true });
  },

  animateUnfold(to: number) {
    const o = { v: get().scene.solid.unfold };
    halt();
    busy = true;
    tween = gsap.to(o, {
      v: to,
      duration: reducedMotion() ? 0 : 1.4,
      ease: "power2.inOut",
      onComplete: idle,
      onInterrupt: idle,
      onUpdate: () => void mutateSolid((s) => ({ ...s, unfold: o.v })),
    });
  },

  toggleLock(id: MeasureId) {
    mutateSolid((s) => ({ ...s, locks: { ...s.locks, [id]: !s.locks[id] } }), { label: s_lockLabel(id) });
  },

  setUnit(unit: string) {
    mutateSolid((s) => ({ ...s, unit }), { label: "Change unit" });
  },

  // ---- equations

  addEquation(src: string) {
    const shape = get().scene.solid.shape;
    const bind = autoBind(src, shape);
    mutateSolid((s) => ({ ...s, equations: [...s.equations, makeEquation(src, bind, detectTheorem(src, bind))] }), { label: "Add equation" });
  },

  updateEquation(id: string, src: string) {
    mutateSolid(
      (s) => ({
        ...s,
        equations: s.equations.map((e) => {
          if (e.id !== id) return e;
          const bind = autoBind(src, s.shape, e.bind);
          return { ...e, src, bind, theorem: detectTheorem(src, bind) };
        }),
      }),
      { label: "Edit equation", key: `eq:${id}` },
    );
  },

  removeEquation(id: string) {
    mutateSolid((s) => ({ ...s, equations: s.equations.filter((e) => e.id !== id) }), { label: "Remove equation" });
    ui({ armed: null, pending: null, hotChip: null });
  },

  bindVariable(eq: string, name: string, measure: MeasureId | null) {
    mutateSolid(
      (s) => ({
        ...s,
        equations: s.equations.map((e) => {
          if (e.id !== eq) return e;
          const bind = { ...e.bind };
          if (measure) bind[name] = measure;
          else delete bind[name];
          return { ...e, bind, theorem: detectTheorem(e.src, bind) ?? (measure ? e.theorem : undefined) };
        }),
      }),
      { label: measure ? `Bind ${name}` : `Unbind ${name}` },
    );
  },

  /** Arm a chip: the next click on the model binds it. */
  arm(eq: string, name: string) {
    const a = get().ui.armed;
    ui({ armed: a && a.eq === eq && a.name === name ? null : { eq, name }, tool: "select" });
  },

  /** The user clicked a part of the model while a chip was armed. */
  pick(measure: MeasureId) {
    const a = get().ui.armed;
    if (!a) return;
    actions.bindVariable(a.eq, a.name, measure);
    ui({ armed: null, hot: measure, hotChip: a });
    notify(`${a.name} now follows the ${MEASURES[measure].name}.`);
  },

  useLawOfCosines(eq: string) {
    mutateSolid(
      (s) => ({
        ...s,
        equations: s.equations.map((e) =>
          e.id === eq ? { ...e, src: "c^2 = a^2 + b^2 - 2*a*b*cos(C)", bind: { a: "sideA", b: "sideB", c: "sideC", C: "angleC" }, theorem: undefined } : e,
        ),
      }),
      { label: "Switch to the Law of Cosines" },
    );
  },

  /** The user typed a new value for one variable of an equation. */
  editVariable(eqId: string, name: string, value: number) {
    const st = get();
    const eq = st.scene.solid.equations.find((e) => e.id === eqId);
    if (!eq || !Number.isFinite(value)) return;
    const state = evalEquation(core, st.scene.solid, st.metrics, eq, st.scene.t);
    const plan = planInverse(state, name);
    switch (plan.kind) {
      case "direct":
        if (!actions.setMeasure(plan.measure, value, { label: `Set ${name}` })) notify(`${name} cannot take that value.`, "warn");
        break;
      case "const":
        mutateSolid((s) => ({ ...s, equations: s.equations.map((e) => (e.id === eqId ? { ...e, consts: { ...e.consts, [name]: value } } : e)) }), {
          label: `Set ${name}`,
          key: `const:${eqId}:${name}`,
        });
        break;
      case "solve":
        actions.solveFor(eqId, name, value, plan.target);
        break;
      case "choose":
        ui({ pending: { eq: eqId, name, value, options: plan.options } });
        break;
      case "blocked":
        notify(plan.reason, "warn");
        break;
    }
  },

  /** Solve backward and glide the model to the answer. */
  solveFor(eqId: string, name: string, value: number, target: string) {
    const st = get();
    const eq = st.scene.solid.equations.find((e) => e.id === eqId);
    if (!eq) return;
    const state = evalEquation(core, st.scene.solid, st.metrics, eq, st.scene.t);
    const tv = state.vars.find((v) => v.name === target);
    if (!tv?.measure) return;
    const r = solveInverse(core, state, name, value, target);
    ui({ pending: null });
    if (!r.ok) {
      notify(`No ${target} makes ${name} equal ${value}: ${r.error}`, "warn");
      return;
    }
    actions.glide(tv.measure, r.value, `Solve ${target} from ${name}`);
  },

  /** Animate a dimension to a value, then record one undo step. */
  glide(measure: MeasureId, to: number, label: string) {
    const st = get();
    const from = measureValue(st.scene.solid, st.metrics, measure, st.scene.t);
    halt();
    const o = { v: from };
    ui({ hot: measure });
    const finish = () => {
      actions.setMeasure(measure, to, { label });
      ui({ hot: null });
    };
    if (reducedMotion() || !Number.isFinite(from)) return finish();
    busy = true;
    tween = gsap.to(o, {
      v: to,
      duration: 0.75,
      ease: "power2.inOut",
      onUpdate: () => void actions.setMeasure(measure, o.v),
      onInterrupt: idle,
      onComplete: () => {
        idle();
        finish();
      },
    });
  },

  /** True while a solve or unfold animation is running. */
  animating: () => busy,

  // ---- time

  setDriver(measure: MeasureId, expr: string | null) {
    mutateSolid(
      (s) => {
        const drivers = { ...s.drivers };
        if (expr) drivers[measure] = expr;
        else delete drivers[measure];
        return { ...s, drivers };
      },
      { label: expr ? "Drive with time" : "Stop driving" },
    );
  },

  setTime(t: number) {
    const st = get();
    let solid = st.scene.solid;
    for (const [id, expr] of Object.entries(solid.drivers) as [MeasureId, string][]) {
      const v = core.evaluate(expr, { t });
      const next = Number.isFinite(v) ? setMeasure(solid, id, Math.max(id === "height" ? 0 : 1e-3, v)) : null;
      if (next) solid = next;
    }
    replaceScene({ ...st.scene, t, solid }, undefined, solid !== st.scene.solid);
  },

  // ---- atlas

  loadAtlas(entry: AtlasEntry) {
    const p = entry.model.params as Record<string, unknown>;
    const base = { ...get().scene, title: entry.title, mode: entry.model.mode, t: 0 };
    let scene: Scene = base;
    if (entry.model.mode === "solid") {
      const sp = p.shape as Record<string, unknown>;
      let shape: ShapeJson;
      if (sp.kind === "rectangle") shape = { kind: "rectangle", cx: 0, cy: 0, w: sp.w as number, d: sp.d as number, angle: 0 };
      else if (sp.kind === "circle") shape = { kind: "circle", cx: 0, cy: 0, r: sp.r as number };
      else if (sp.kind === "regular") shape = { kind: "regular", cx: 0, cy: 0, r: sp.r as number, sides: sp.sides as number, rotation: Math.PI / 2 };
      else {
        const pts = sp.points as [number, number][];
        const cx = (pts[0][0] + pts[1][0] + pts[2][0]) / 3;
        const cy = (pts[0][1] + pts[1][1] + pts[2][1]) / 3;
        const moved = pts.map(([x, y]) => [x - cx, y - cy] as [number, number]);
        const right = Math.abs((moved[1][0] - moved[0][0]) * (moved[2][0] - moved[0][0]) + (moved[1][1] - moved[0][1]) * (moved[2][1] - moved[0][1])) < 1e-9;
        shape = { kind: "triangle", points: moved, right_at: right ? 0 : null };
      }
      const equations = ((p.equations as { src: string; bind: Record<string, MeasureId>; theorem?: "pythagorean" }[]) ?? []).map((e) => makeEquation(e.src, e.bind, e.theorem));
      scene = {
        ...base,
        solid: {
          ...emptySolid(),
          shape,
          height: (p.height as number) ?? 0,
          equations,
          drivers: (p.drivers as SolidScene["drivers"]) ?? {},
          view: (p.view as SolidScene["view"]) ?? "none",
          unfold: 0,
        },
      };
    } else if (entry.model.mode === "surface") {
      scene = {
        ...base,
        surface: {
          expr: p.expr as string,
          half: (p.half as number) ?? 4,
          zscale: (p.zscale as number) ?? 1,
          rate: (p.rate as number) ?? 0.15,
          point: (p.start as [number, number]) ?? null,
        },
      };
    } else if (entry.model.mode === "field") {
      const flux = p.flux as { kind: "sphere" | "square"; size: number } | undefined;
      scene = {
        ...base,
        field: {
          fx: p.fx as string,
          fy: p.fy as string,
          fz: p.fz as string,
          half: (p.half as number) ?? 3,
          speed: (p.speed as number) ?? 1,
          flux: flux ? { kind: flux.kind, size: flux.size, center: [0, 0, 0] } : { kind: "none", size: 1.5, center: [0, 0, 0] },
        },
      };
    } else if (entry.model.mode === "matrix") {
      scene = { ...base, matrix: { m: p.m as number[], eigen: !!p.eigen } };
    } else if (entry.model.mode === "truss") {
      scene = { ...base, truss: structuredClone(TRUSS_PRESETS[p.preset as string] ?? TRUSS_PRESETS.triangle) };
    }
    halt();
    replaceScene(scene, { label: `Load ${entry.title}` }, true);
    const s = get();
    ui({
      atlas: false,
      tool: "select",
      armed: null,
      pending: null,
      hot: null,
      hotChip: null,
      trussPick: null,
      playing: Object.keys(scene.solid.drivers).length > 0 && scene.mode === "solid" && !reducedMotion(),
      fieldPlaying: true,
      matrixK: scene.mode === "matrix" ? 0 : 1,
      inkRev: s.ui.inkRev + 1,
      frameRev: s.ui.frameRev + 1,
      frameIso: true,
    });
    if (scene.mode === "solid" && scene.solid.view === "unfold") actions.animateUnfold(1);
    if (scene.mode === "matrix") actions.animateMatrix(1);
    void refreshWorkspaces();
  },

  // ---- shapes

  /** Open a shape from the library on the Shapes bench. */
  loadShape(id: string) {
    const spec = core.shape(id);
    if (!spec) return;
    halt();
    mutate((s) => ({ ...s, mode: "shapes", title: shapeTitle(spec.name), shapes: { id, params: {} } }), { label: `Open ${spec.name}` });
    const st = get();
    ui({ library: false, tool: "select", armed: null, pending: null, trussPick: null, shapePlaying: false, frameRev: st.ui.frameRev + 1, frameIso: spec.kind !== "flat" });
    void refreshWorkspaces();
  },

  /** Change one parameter. Slider drags share a key so they undo as one step. */
  setShapeParam(key: string, value: number, drag = false) {
    if (!Number.isFinite(value)) return;
    const spec = core.shape(get().scene.shapes.id);
    const name = spec?.params.find((p) => p.key === key)?.name ?? key;
    mutate((s) => ({ ...s, shapes: { ...s.shapes, params: { ...s.shapes.params, [key]: value } } }), { label: `Change ${name.toLowerCase()}`, key: drag ? `shape:${key}` : "" });
  },

  resetShapeParams() {
    mutate((s) => ({ ...s, shapes: { ...s.shapes, params: {} } }), { label: "Reset the shape" });
  },

  animateMatrix(to: number) {
    const o = { v: get().ui.matrixK };
    halt();
    if (reducedMotion()) return ui({ matrixK: to });
    busy = true;
    tween = gsap.to(o, { v: to, duration: 1.3, ease: "power2.inOut", onUpdate: () => ui({ matrixK: o.v }), onComplete: idle, onInterrupt: idle });
  },

  // ---- classroom

  async hostRoom() {
    if (get().room.role === "host") return;
    const keys = await makeHostKeys();
    if (get().room.role === "host") return;
    signKey = keys?.sign ?? null;
    sentSeq = 0;
    enterRoom(secureId(), "host");
    set((s) => ({ room: { ...s.room, hostKey: keys?.pub ?? null } }));
    if (!keys) notify("This page is not served securely, so live polls and re-sent scenes are off. Shared links still work.", "warn");
  },

  leaveRoom() {
    room?.close();
    room = null;
    signKey = null;
    hostKey = null;
    lastSeq = 0;
    voters.clear();
    set((s) => ({ room: { ...s.room, id: null, role: null, backend: null, link: null, hostKey: null, frozen: false, submissions: [], poll: null, peers: 0 } }));
    ui({ compare: [] });
  },

  /** Freeze the scene and produce the link students open. */
  async freeze(prompt: string): Promise<string> {
    await actions.hostRoom();
    const st = get();
    const id = st.room.id!;
    const task = prompt.slice(0, 300);
    // Students already in the room get the scene now; the link is for everyone after.
    const seq = (await sendHost({ type: "freeze", scene: st.scene, prompt: task })) || Date.now();
    const stored = await publishScene(st.scene, id);
    const base = { room: id, prompt: task, hk: st.room.hostKey ?? undefined, since: seq };
    const link = stored ? buildLink({ ...base, scene: stored }) : buildLink({ ...base, fork: await encodeScene(st.scene) });
    set((s) => ({ room: { ...s.room, link, prompt: task, frozen: true, submissions: [] } }));
    return link;
  },

  submit(name: string) {
    if (!room) return;
    room.send({ type: "submit", from: me, name: name.trim().slice(0, 40) || "Anonymous", scene: get().scene });
    set((s) => ({ room: { ...s.room, submitted: true } }));
    notify("Sent to your instructor. You can keep working and send again.");
  },

  /** Lay the submitted solids beside the instructor's for comparison. */
  compare(on: boolean) {
    ui({ compare: on ? get().room.submissions : [], frameRev: get().ui.frameRev + 1, frameIso: true });
  },

  async startPoll(question: string, options: string[]) {
    await actions.hostRoom();
    voters.clear();
    const q = question.slice(0, 300);
    const opts = options.slice(0, 8).map((o) => o.slice(0, 120));
    set((s) => ({ room: { ...s.room, poll: { question: q, options: opts, votes: opts.map(() => 0), voted: null } } }));
    actions.setHideAnswers(true);
    await sendHost({ type: "poll", question: q, options: opts });
  },

  vote(option: number) {
    const p = get().room.poll;
    if (!p || p.voted !== null || !Number.isInteger(option) || option < 0 || option >= p.options.length) return;
    const votes = [...p.votes];
    votes[option] += 1;
    set((s) => ({ room: { ...s.room, poll: { ...p, votes: s.room.role === "host" ? votes : p.votes, voted: option } } }));
    room?.send({ type: "vote", from: me, option });
  },

  reveal() {
    actions.setHideAnswers(false);
    void sendHost({ type: "reveal" });
  },

  endPoll() {
    voters.clear();
    set((s) => ({ room: { ...s.room, poll: null } }));
  },
};

function s_lockLabel(id: MeasureId) {
  return get().scene.solid.locks[id] ? `Unlock ${MEASURES[id].name}` : `Lock ${MEASURES[id].name}`;
}

/** Is the timeline relevant to what is on screen? */
export function usesTime(scene: Scene): boolean {
  const has = (src: string) => !!core?.parse(src).vars?.includes("t");
  switch (scene.mode) {
    case "solid":
      return Object.keys(scene.solid.drivers).length > 0 || scene.solid.equations.some((e) => Object.values(e.bind).includes("time"));
    case "surface":
      return has(scene.surface.expr);
    case "field":
      return has(scene.field.fx) || has(scene.field.fy) || has(scene.field.fz);
    case "truss":
      return scene.truss.loads.some((l) => !!l.driver);
    default:
      return false;
  }
}

export { isDrivable };
