// One store for the whole workspace. The scene is the source of truth; the
// Rust engine is told about every change to the solid and answers with exact
// measures. Undo history lives in the engine as scene snapshots.

import gsap from "gsap";
import { create } from "zustand";
import { DEFAULT_NUMBERS, reducedMotion, setNumberPrefs, type NumberPrefs } from "@/lib/format";
import { LENGTH_UNITS, MATERIALS, type CutProps, type LengthUnit } from "@/lib/mass";
import { shapeTitle, type AtlasEntry, type Core, type Metrics, type ShapeInfo, type ShapeJson } from "@/wasm/forma";
import { detectTheorem, evalEquation, planInverse, solveInverse } from "./equations";
import { defaultBinding, isClosedShape, isDrivable, measureValue, MEASURES, setMeasure, starterEquations, volumeEquation } from "./measures";
import { deleteWorkspace, lastWorkspaceId, listWorkspaces, loadWorkspace, saveWorkspace, type WorkspaceMeta } from "./persist";
import { DEFAULT_SHAPE, emptySolid, newScene, normalizeScene, TRUSS_PRESETS, uid, type Equation, type MeasureId, type Mode, type Scene, type SolidScene } from "./scene";
import { clearLink, decodeScene, forkScene, readLink } from "./share";

// Animations keep to the clock. By default the animation ticker plays in slow motion after a
// slow frame; on a weak computer that draws a few frames a second, a one-second glide then
// takes ten. Here a glide always ends on time, even if it has to skip to get there.
gsap.ticker.lagSmoothing(0);

export type Tool = "select" | "sketch" | "rect" | "circle" | "ngon" | "pull" | "measure" | "angle" | "orbit" | "node" | "member" | "support" | "load" | "erase";

/** Tools that draw a new outline on the table. */
export const DRAWING: ReadonlySet<Tool> = new Set<Tool>(["sketch", "rect", "circle", "ngon"]);

/** Optional parts of each bench's drawing that can be shown or hidden. */
export type Layer =
  | "contours"
  | "mesh"
  | "floor"
  | "tangent"
  | "darts"
  | "flow"
  | "lattice"
  | "sphere"
  | "forces"
  | "deflection"
  | "faces"
  | "edges"
  /** A plane through a closed library shape. */
  | "section"
  /** The shape's bounding box with its three sizes. */
  | "box"
  /** The x, y and z axes at the origin. */
  | "axes"
  /** A point on every corner of a faceted shape. */
  | "corners"
  /** The dimension callouts on the solid. */
  | "dims";

/** Settings kept in this browser: how numbers read, the material, the grid. */
export interface Prefs {
  numbers: NumberPrefs;
  material: string;
  /** kg/m³, used when the material is Custom. */
  density: number;
  /** What one unit of a library shape stands for, for its mass. */
  shapeUnit: LengthUnit;
  /** Grid step for snapping on the Solid bench, in the model's unit. */
  grid: number;
  /** Angle step for turning while drawing, degrees; 0 is off. */
  angleSnap: number;
}

export const GRID_STEPS = [0.1, 0.5, 1, 5, 10];
export const ANGLE_STEPS = [5, 15, 45, 0];
const PREFS_KEY = "forma-prefs";

export const DEFAULT_PREFS: Prefs = { numbers: DEFAULT_NUMBERS, material: "steel", density: 1000, shapeUnit: "m", grid: 1, angleSnap: 15 };

/** Read the stored settings, trusting nothing in them. */
function readPrefs(): Prefs {
  let raw: Record<string, unknown> = {};
  try {
    const text = localStorage.getItem(PREFS_KEY);
    const v = text ? JSON.parse(text) : null;
    if (v && typeof v === "object" && !Array.isArray(v)) raw = v as Record<string, unknown>;
  } catch {}
  const n = (raw.numbers && typeof raw.numbers === "object" ? raw.numbers : {}) as Record<string, unknown>;
  const places = typeof n.places === "number" && Number.isInteger(n.places) && n.places >= 0 && n.places <= 10 ? n.places : null;
  const d = DEFAULT_PREFS;
  return {
    numbers: {
      places,
      count: n.count === "sf" ? "sf" : "dp",
      notation: n.notation === "sci" || n.notation === "eng" ? n.notation : "fixed",
      angle: n.angle === "rad" ? "rad" : "deg",
    },
    material: MATERIALS.some((m) => m.id === raw.material) ? (raw.material as string) : d.material,
    density: typeof raw.density === "number" && raw.density > 0 && raw.density < 1e6 ? raw.density : d.density,
    shapeUnit: LENGTH_UNITS.includes(raw.shapeUnit as LengthUnit) ? (raw.shapeUnit as LengthUnit) : d.shapeUnit,
    grid: GRID_STEPS.includes(raw.grid as number) ? (raw.grid as number) : d.grid,
    angleSnap: ANGLE_STEPS.includes(raw.angleSnap as number) ? (raw.angleSnap as number) : d.angleSnap,
  };
}

/** The phone remote, as the stage sees it. */
export interface RemoteStatus {
  status: "off" | "starting" | "waiting" | "connected" | "error";
  /** The address the QR code holds. */
  link: string | null;
  /** 1 while a phone is presenting on this screen. */
  devices: number;
  error: string | null;
  /** A device that scanned the code and waits to be let in. */
  asking: { name: string } | null;
}

/** What the presenting device asks of the big screen itself, beyond showing its workspace. */
export interface ScreenSettings {
  /** The big screen's camera follows the presenter's, keeps its own view, or turns slowly by itself. */
  camera: "follow" | "free" | "turn";
  /** Nothing on the big screen: every eye on the presenter. */
  blank: boolean;
  theme: "keep" | "light" | "dark";
  /** Larger type and stronger contrast, for the back row. */
  large: boolean;
  /** How the big screen draws the model, when it should differ from the presenter's device. */
  style: "same" | "glass" | "clay" | "xray";
}

export const DEFAULT_SCREEN: ScreenSettings = { camera: "follow", blank: false, theme: "keep", large: false, style: "same" };

/** Presenting from this device: its workspace is what a big screen shows. */
export interface PresentStatus {
  /** "choose": both devices hold a workspace and this one is asked which to show. */
  status: "off" | "connecting" | "waiting" | "choose" | "live" | "lost" | "closed" | "error";
  carrier: "direct" | "relay" | "none";
  error: string | null;
  /** What the big screen holds, while this device is asked which workspace to show. */
  offer: { title: string; bench: string; steps: number } | null;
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
  /** The Teach drawer is open: presenting, lesson steps and the phone remote. */
  teach: boolean;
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
  /** The shape library is open. */
  library: boolean;
  /** A shape in four or more dimensions keeps turning. */
  hyperSpin: boolean;
  /** Turn in the xw, yw and zw planes, radians. */
  hyper: [number, number, number];
  /** A shape's animation is playing. */
  shapePlaying: boolean;
  /** Clean stage: only the model and its caption, for the big screen. */
  stage: boolean;
  /** On a phone: what the sheet above the tab bar holds, and whether it is unfolded. */
  phoneTab: "model" | "lesson" | "screen";
  sheet: boolean;
  remote: RemoteStatus;
  presenting: PresentStatus;
  /** On the presenting device: what it asks of the big screen. */
  screenSet: ScreenSettings;
  /** On the presenting device: the big screen keeps what it has while the next thing is set up. */
  hold: boolean;
  /** On the big screen: blanked by the presenter. */
  blank: boolean;
  /** On the presenting device: a finger on the model points instead of turning it. */
  pointing: boolean;
  /** The place on the model being pointed at, on both devices. */
  point: [number, number, number] | null;
  prefs: Prefs;
  /** The cutting plane on the Shapes bench: height as a fraction of the shape, tilt and turn in degrees. */
  cut: { z: number; tilt: number; yaw: number };
  /** The grid and snap settings are open beside the dock. */
  gridMenu: boolean;
  /** The section the cutting plane makes, as the Shapes bench last drew it. */
  cutInfo: CutProps | null;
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
  layers: { contours: true, mesh: true, floor: true, tangent: false, darts: true, flow: true, lattice: true, sphere: false, forces: true, deflection: false, faces: true, edges: true, section: false, box: false, axes: false, corners: false, dims: true },
  inspector: true,
  palette: false,
  rate: 1,
  armed: null,
  hot: null,
  hotChip: null,
  pending: null,
  notice: null,
  atlas: false,
  teach: false,
  present: false,
  hideAnswers: false,
  playing: false,
  fieldPlaying: true,
  trussPick: null,
  matrixK: 1,
  inkRev: 0,
  frameRev: 0,
  frameIso: false,
  library: false,
  hyperSpin: true,
  hyper: [0.45, 0.25, 0.15],
  shapePlaying: false,
  stage: false,
  phoneTab: "model",
  sheet: true,
  remote: { status: "off", link: null, devices: 0, error: null, asking: null },
  presenting: { status: "off", carrier: "none", error: null, offer: null },
  screenSet: DEFAULT_SCREEN,
  hold: false,
  blank: false,
  pointing: false,
  point: null,
  prefs: DEFAULT_PREFS,
  cut: { z: 0.5, tilt: 0, yaw: 0 },
  gridMenu: false,
  cutInfo: null,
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
}));

const get = useStore.getState;
const set = useStore.setState;

let core: Core;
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

// --------------------------------------------------------------- actions --

export const actions = {
  async boot(c: Core) {
    core = c;
    let theme: "light" | "dark" = "light";
    try {
      theme = document.documentElement.dataset.theme === "dark" ? "dark" : "light";
    } catch {}
    const prefs = readPrefs();
    setNumberPrefs(prefs.numbers);
    ui({ theme, prefs });

    // A shared link carries a whole scene; opening it makes an independent copy.
    const link = readLink();
    let scene: Scene | null = null;
    if (link.fork) {
      const shared = await decodeScene(link.fork);
      if (shared) scene = forkScene(shared, `${shared.title} (my copy)`);
    }
    if (!scene) {
      const last = lastWorkspaceId();
      if (last) scene = await loadWorkspace(last);
    }
    openScene(scene ?? newScene());
    if (link.fork) clearLink();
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

  /** Change a setting kept in this browser. */
  setPrefs(patch: Partial<Prefs>) {
    const prefs = { ...get().ui.prefs, ...patch };
    setNumberPrefs(prefs.numbers);
    try {
      localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
    } catch {}
    ui({ prefs });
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

  /** Show a scene another device is presenting: it is not an undo step here. */
  show(scene: Scene) {
    replaceScene(scene, undefined, scene.solid !== get().scene.solid);
  },

  /** Open a whole workspace that arrived from another device. */
  open(scene: Scene) {
    openScene(scene);
    void refreshWorkspaces();
  },

  /** Start the undo history again from the scene as it is now. */
  rebase() {
    resetHistory(get().scene);
  },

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
