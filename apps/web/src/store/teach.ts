// Teaching: a lesson is a ladder of steps on one workspace. Stepping glides the
// model to the next step when it is the same kind of shape, so the class sees
// what changed. (Presenting from a phone is in store/present.)

import gsap from "gsap";
import { reducedMotion } from "@/lib/format";
import type { ShapeJson } from "@/wasm/forma";
import { stepOf, type LessonStep, type Scene, type SolidScene, type StepScene } from "./scene";
import { actions, getCore, useStore } from "./store";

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

export const BENCH: Record<Scene["mode"], string> = { solid: "Solid", surface: "Surface", field: "Field", matrix: "Matrix", truss: "Truss", shapes: "Shapes" };
