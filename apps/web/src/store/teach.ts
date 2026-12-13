// Teaching: a lesson is a ladder of steps on one workspace, and the big screen
// can be steered from a phone. Stepping glides the model to the next step when
// it is the same kind of shape, so the class sees what changed.

import gsap from "gsap";
import { listen, newPairing, pairingLink, readCommand, sameKey, type Channel, type Command, type Dim, type StagePairing, type StageState, type Via } from "@/lib/remote";
import { reducedMotion } from "@/lib/format";
import type { ShapeJson } from "@/wasm/forma";
import { canvas, emit } from "./bus";
import { isDrivable, measureUnit, measureValue, MEASURES } from "./measures";
import { stepOf, type LessonStep, type MeasureId, type Scene, type SolidScene, type StepScene } from "./scene";
import { actions, getCore, useStore, type RemoteStatus } from "./store";

const get = useStore.getState;

// ------------------------------------------------------------------- lesson

const lerp = (a: number, b: number, k: number) => a + (b - a) * k;
const lerpPts = (a: [number, number][], b: [number, number][], k: number): [number, number][] => a.map((p, i) => [lerp(p[0], b[i][0], k), lerp(p[1], b[i][1], k)]);

/** The outline part way from `a` to `b`, or null when the two cannot be blended. */
function blendShape(a: ShapeJson | null, b: ShapeJson | null, k: number): ShapeJson | null | undefined {
  if (!a || !b) return a === b ? null : undefined;
  if (a.kind !== b.kind) return undefined;
  switch (a.kind) {
    case "rectangle": {
      const q = b as typeof a;
      return { ...q, cx: lerp(a.cx, q.cx, k), cy: lerp(a.cy, q.cy, k), w: lerp(a.w, q.w, k), d: lerp(a.d, q.d, k), angle: lerp(a.angle, q.angle, k) };
    }
    case "circle": {
      const q = b as typeof a;
      return { ...q, cx: lerp(a.cx, q.cx, k), cy: lerp(a.cy, q.cy, k), r: lerp(a.r, q.r, k) };
    }
    case "regular": {
      const q = b as typeof a;
      return { ...q, cx: lerp(a.cx, q.cx, k), cy: lerp(a.cy, q.cy, k), r: lerp(a.r, q.r, k), rotation: lerp(a.rotation, q.rotation, k), sides: k < 0.5 ? a.sides : q.sides };
    }
    case "triangle":
    case "polygon":
    case "spline": {
      const q = b as typeof a;
      return a.points.length === q.points.length ? ({ ...q, points: lerpPts(a.points, q.points, k) } as ShapeJson) : undefined;
    }
    case "line": {
      const q = b as typeof a;
      return { ...q, a: lerpPts([a.a], [q.a], k)[0], b: lerpPts([a.b], [q.b], k)[0] };
    }
  }
}

/** The scene part way between two steps, or null when it should jump instead. */
export function blend(a: StepScene, b: StepScene, k: number): StepScene | null {
  if (a.mode !== b.mode) return null;
  if (a.mode === "solid") {
    const shape = blendShape(a.solid.shape, b.solid.shape, k);
    if (shape === undefined) return null;
    const solid: SolidScene = { ...b.solid, shape, height: lerp(a.solid.height, b.solid.height, k) };
    return { ...b, solid };
  }
  if (a.mode === "shapes") {
    if (a.shapes.id !== b.shapes.id) return null;
    const spec = getCore().shape(b.shapes.id);
    const value = (s: StepScene, key: string) => s.shapes.params[key] ?? spec?.params.find((p) => p.key === key)?.value ?? 0;
    const params: Record<string, number> = {};
    for (const p of spec?.params ?? []) {
      const [x, y] = [value(a, p.key), value(b, p.key)];
      // Choices and whole numbers switch halfway; the rest slide.
      params[p.key] = p.options.length || p.step >= 1 ? (k < 0.5 ? x : y) : p.log && x > 0 && y > 0 ? Math.exp(lerp(Math.log(x), Math.log(y), k)) : lerp(x, y, k);
    }
    return { ...b, shapes: { id: b.shapes.id, params } };
  }
  return null;
}

let tween: gsap.core.Tween | null = null;

function setLesson(fn: (steps: LessonStep[], at: number) => { steps: LessonStep[]; at: number }, label: string, key = "") {
  actions.mutate((s) => ({ ...s, lesson: fn(s.lesson.steps, s.lesson.at) }), { label, key });
}

export const lesson = {
  /** Add the scene as it is now as a step after the one on show. */
  add() {
    setLesson(
      (steps, at) => {
        const step: LessonStep = { prompt: "", hide: false, scene: stepOf(get().scene) };
        const next = [...steps.slice(0, at + 1), step, ...steps.slice(at + 1)];
        return { steps: next.slice(0, 40), at: Math.min(at + 1, 39) };
      },
      "Add a lesson step",
    );
  },

  /** Put the scene as it is now into step `i`. */
  save(i: number) {
    setLesson((steps, at) => ({ steps: steps.map((s, j) => (j === i ? { ...s, scene: stepOf(get().scene) } : s)), at }), `Save step ${i + 1}`);
  },

  remove(i: number) {
    setLesson((steps, at) => ({ steps: steps.filter((_, j) => j !== i), at: at > i ? at - 1 : at === i ? Math.min(i, steps.length - 2) : at }), `Remove step ${i + 1}`);
  },

  /** Move step `i` one place earlier or later. */
  move(i: number, by: -1 | 1) {
    setLesson(
      (steps, at) => {
        const j = i + by;
        if (j < 0 || j >= steps.length) return { steps, at };
        const next = [...steps];
        [next[i], next[j]] = [next[j], next[i]];
        return { steps: next, at: at === i ? j : at === j ? i : at };
      },
      "Reorder steps",
    );
  },

  prompt(i: number, text: string) {
    setLesson((steps, at) => ({ steps: steps.map((s, j) => (j === i ? { ...s, prompt: text.slice(0, 300) } : s)), at }), "Edit the question", `prompt:${i}`);
  },

  hide(i: number, on: boolean) {
    setLesson((steps, at) => ({ steps: steps.map((s, j) => (j === i ? { ...s, hide: on } : s)), at }), on ? "Hide values at this step" : "Show values at this step");
  },

  /** Show step `i`: glide to it when the shape is the same kind, jump otherwise. */
  go(i: number) {
    const { scene } = get();
    const step = scene.lesson.steps[i];
    if (!step) return;
    tween?.kill();
    tween = null;
    actions.setHideAnswers(step.hide);
    const label = `Go to step ${i + 1}`;
    const land = () => {
      actions.mutate((s) => ({ ...s, ...structuredClone(step.scene), lesson: { ...s.lesson, at: i } }), { label });
      actions.setUI({ shapePlaying: false });
    };
    const from = stepOf(scene);
    if (reducedMotion() || !blend(from, step.scene, 0)) {
      land();
      actions.setUI({ frameRev: get().ui.frameRev + 1, frameIso: step.scene.mode !== "solid" || step.scene.solid.height > 0 });
      return;
    }
    const o = { k: 0 };
    tween = gsap.to(o, {
      k: 1,
      duration: 1.1,
      ease: "power2.inOut",
      onUpdate: () => {
        const mid = blend(from, step.scene, o.k);
        if (mid) actions.mutate((s) => ({ ...s, ...mid, lesson: { ...s.lesson, at: i } }));
      },
      onComplete: () => {
        tween = null;
        land();
      },
    });
  },

  next() {
    const { steps, at } = get().scene.lesson;
    if (at + 1 < steps.length) lesson.go(at + 1);
  },

  prev() {
    const { at } = get().scene.lesson;
    if (at > 0) lesson.go(at - 1);
  },
};

// ------------------------------------------------------------------- remote

const DIMS: MeasureId[] = ["width", "depth", "radius", "sides", "sideA", "sideB", "angleC", "height"];
export const BENCH: Record<Scene["mode"], string> = { solid: "Solid", surface: "Surface", field: "Field", matrix: "Matrix", truss: "Truss", shapes: "Shapes" };

/** What the remote shows, built from the stage's state. */
function snapshot(): StageState {
  const st = get();
  const { scene, metrics, ui } = st;
  const dims: Dim[] = [];
  if (scene.mode === "solid" && scene.solid.shape) {
    for (const id of DIMS) {
      if (!isDrivable(scene.solid.shape, id)) continue;
      const raw = measureValue(scene.solid, metrics, id, scene.t);
      if (!Number.isFinite(raw)) continue;
      const angle = MEASURES[id].kind === "angle";
      const value = angle ? (raw * 180) / Math.PI : raw;
      const [min, max, step] = id === "sides" ? [3, 24, 1] : angle ? [5, 175, 0.5] : [id === "height" ? 0 : 0.1, Math.max(20, Math.ceil(value * 3)), 0.1];
      dims.push({ id, name: MEASURES[id].name, value, unit: measureUnit(id, scene.solid.unit), min, max, step });
    }
  }
  let shape: StageState["shape"] = null;
  if (scene.mode === "shapes") {
    const spec = getCore().shape(scene.shapes.id);
    if (spec) {
      shape = {
        name: spec.name,
        params: spec.params.map((p) => ({ ...p, value: scene.shapes.params[p.key] ?? p.value })),
        play: (st.shape?.frames.length ?? 0) > 1,
        playing: ui.shapePlaying,
      };
    }
  }
  return {
    t: "state",
    title: scene.title,
    bench: BENCH[scene.mode],
    dims,
    shape,
    steps: scene.lesson.steps.map((s) => s.prompt),
    at: scene.lesson.at,
    hidden: ui.hideAnswers,
    stage: ui.stage,
  };
}

/** Carry out one command from a trusted remote. */
function obey(c: Command) {
  const { scene } = get();
  switch (c.t) {
    case "orbit":
      return canvas()?.orbit(c.dx, c.dy);
    case "release":
      return canvas()?.release();
    case "view":
      return canvas()?.lookFrom(c.v);
    case "zoom":
      return canvas()?.zoom(c.f);
    case "frame":
      return emit("frame");
    case "dim": {
      const id = c.id as MeasureId;
      if (scene.mode !== "solid" || !DIMS.includes(id) || !isDrivable(scene.solid.shape, id)) return;
      // The same bounds a scene from a link is held to.
      const [lo, hi] = id === "sides" ? [3, 24] : MEASURES[id].kind === "angle" ? [5, 175] : [id === "height" ? 0 : 1e-3, 1e4];
      const deg = Math.min(hi, Math.max(lo, c.v));
      actions.setMeasure(id, MEASURES[id].kind === "angle" ? (deg * Math.PI) / 180 : deg, { label: `Set ${MEASURES[id].name}`, key: `remote:${id}` });
      return;
    }
    case "param": {
      const spec = scene.mode === "shapes" ? getCore().shape(scene.shapes.id) : undefined;
      const p = spec?.params.find((q) => q.key === c.key);
      if (!p) return;
      const v = Math.min(p.max, Math.max(p.min, c.v));
      actions.setShapeParam(c.key, p.step >= 1 ? Math.round(v) : v, true);
      return;
    }
    case "seal":
      return actions.seal();
    case "step":
      return lesson.go(c.to);
    case "hide":
      return actions.setHideAnswers(c.on);
    case "stage":
      return actions.setUI({ stage: c.on });
    case "play":
      return actions.setUI({ shapePlaying: !get().ui.shapePlaying });
  }
}

interface Session {
  stop: () => void;
  unsubscribe: () => void;
  /** Set when the remote was stopped while it was still starting. */
  cancelled: boolean;
}

let session: Session | null = null;

const status = (patch: Partial<RemoteStatus>) => actions.setUI({ remote: { ...get().ui.remote, ...patch } });

export const remote = {
  /** Start listening for a phone. Returns when the QR code can be shown. */
  async start(via: Via = "net") {
    if (session) return;
    // Claimed before the first await, so a stop that comes while starting is not lost.
    const mine: Session = { stop: () => {}, unsubscribe: () => {}, cancelled: false };
    session = mine;
    status({ status: "starting", link: null, devices: 0, error: null });
    let pairing: StagePairing;
    try {
      pairing = await newPairing(via);
    } catch {
      if (session === mine) session = null;
      if (!mine.cancelled) status({ status: "error", error: "The remote could not start in this browser." });
      return;
    }
    if (mine.cancelled) return;
    status({ link: pairingLink(pairing) });
    const trusted = new Set<Channel>();
    let last = "";
    let timer: ReturnType<typeof setTimeout> | undefined;
    const push = () => {
      const msg = snapshot();
      const text = JSON.stringify(msg);
      if (text === last) return;
      last = text;
      for (const ch of trusted) ch.send(msg);
    };
    // State goes out at most ten times a second.
    const unsubscribe = useStore.subscribe(() => {
      if (!trusted.size || timer) return;
      timer = setTimeout(() => {
        timer = undefined;
        push();
      }, 100);
    });
    const count = () => status({ devices: trusted.size, status: trusted.size ? "connected" : "waiting" });
    try {
      const stop = await listen(pairing, {
        onReady: () => {
          const s = get().ui.remote.status;
          if (!mine.cancelled && !trusted.size && (s === "starting" || s === "error")) status({ status: "waiting", error: null });
        },
        onOpen: () => {},
        onMessage: (ch, raw) => {
          const c = readCommand(raw);
          if (!c) return;
          if (c.t === "hello") {
            // The first word from a remote must be the key from the QR code, or the line is dropped.
            if (!sameKey(c.key, pairing.key)) return ch.close();
            if (!trusted.has(ch)) {
              trusted.add(ch);
              count();
            }
            // A remote says hello again after a reconnection: it gets the whole state.
            ch.send(snapshot());
            return;
          }
          // Nothing is obeyed before the key.
          if (trusted.has(ch)) obey(c);
        },
        onClose: (ch) => {
          trusted.delete(ch);
          if (!mine.cancelled) count();
        },
        onError: (error) => !mine.cancelled && status({ status: trusted.size ? "connected" : "error", error }),
      });
      if (mine.cancelled) {
        stop();
        unsubscribe();
        return;
      }
      mine.stop = stop;
      mine.unsubscribe = unsubscribe;
    } catch {
      unsubscribe();
      if (session === mine) session = null;
      if (!mine.cancelled) status({ status: "error", error: "The remote could not start in this browser." });
    }
  },

  stop() {
    if (session) {
      session.cancelled = true;
      session.unsubscribe();
      session.stop();
    }
    session = null;
    status({ status: "off", link: null, devices: 0, error: null });
  },
};
