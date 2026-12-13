// Presenting from a phone: what the two devices say to each other once the link
// (lib/remote) is open, and the checks every message passes before anyone acts on
// it. The phone runs the workspace; the big screen shows what the phone shows.
//
// A scene crossing the link is rebuilt field by field by the same validator that
// guards share links and storage, and every other value is checked for type and
// clamped to a sane range here.

import type { CameraPose } from "@/store/bus";
import { MEASURES } from "@/store/measures";
import { normalizeScene, type LessonStep, type MeasureId, type Scene } from "@/store/scene";
import type { Layer, ScreenSettings, UI } from "@/store/store";

/** The settings that change how the model is drawn, as opposed to what it is. */
export type Picture = Pick<UI, "style" | "parallel" | "layers" | "matrixK" | "hyper" | "hyperSpin" | "shapePlaying" | "fieldPlaying" | "cut" | "hideAnswers" | "hot">;

export const pictureOf = (ui: UI): Picture => ({
  style: ui.style,
  parallel: ui.parallel,
  layers: ui.layers,
  matrixK: ui.matrixK,
  hyper: ui.hyper,
  hyperSpin: ui.hyperSpin,
  shapePlaying: ui.shapePlaying,
  fieldPlaying: ui.fieldPlaying,
  cut: ui.cut,
  hideAnswers: ui.hideAnswers,
  hot: ui.hot,
});

/** What the presenting phone tells the big screen. */
export type FromPresenter =
  /** First: the key from the QR code, and a name for this device. */
  | { t: "hello"; key: string; name: string }
  /** The workspace, without its lesson steps; `at` is the step on show. */
  | { t: "scene"; scene: Scene; at: number }
  | { t: "lesson"; steps: LessonStep[] }
  | { t: "picture"; picture: Picture }
  | { t: "cam"; pose: CameraPose }
  /** Frame the model again, in 3D or flat. */
  | { t: "frame"; iso: boolean }
  /** The place on the model the presenter is pointing at; null when the finger lifts. */
  | { t: "point"; at: [number, number, number] | null }
  /** What is asked of the big screen itself: its camera, its look, a blank. */
  | { t: "screen"; set: ScreenSettings }
  /** Send me the workspace the big screen has now. */
  | { t: "pull" };

/** What the big screen tells the presenting phone. */
export type FromScreen =
  /** Whoever runs the big screen is being asked whether this device may present. */
  | { t: "wait" }
  /** The answer was no. */
  | { t: "refused" }
  /** The screen is listening. `has`: it holds a workspace of its own worth choosing. */
  | { t: "ready"; id: string; has: boolean; title: string; bench: string; steps: number }
  /** The answer to a pull: the screen's whole workspace, lesson included. */
  | { t: "scene"; scene: Scene }
  /** A key on the big screen's own keyboard (a presentation clicker): step the lesson. */
  | { t: "ask"; go: "next" | "prev" };

type Rec = Record<string, unknown>;
const rec = (v: unknown): Rec | null => (v && typeof v === "object" && !Array.isArray(v) ? (v as Rec) : null);
const fin = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);
const clamp = (v: unknown, lo: number, hi: number, fallback: number) => (fin(v) ? Math.min(hi, Math.max(lo, v)) : fallback);
const text = (v: unknown, max: number) => (typeof v === "string" ? v.slice(0, max) : "");
const KEY = /^[A-Za-z0-9_-]{22}$/;

function readPose(raw: unknown): CameraPose | null {
  const r = rec(raw);
  if (!r || ![r.az, r.polar, r.x, r.y, r.z, r.span].every(fin)) return null;
  return {
    az: clamp(r.az, -1e3, 1e3, 0),
    polar: clamp(r.polar, 0, Math.PI, 1),
    x: clamp(r.x, -1e5, 1e5, 0),
    y: clamp(r.y, -1e5, 1e5, 0),
    z: clamp(r.z, -1e5, 1e5, 0),
    span: clamp(r.span, 1e-3, 1e5, 20),
  };
}

/** A picture rebuilt from checked values; anything missing or wrong keeps what `base` has. */
function readPicture(raw: unknown, base: Picture): Picture | null {
  const r = rec(raw);
  if (!r) return null;
  const layersIn = rec(r.layers) ?? {};
  const layers = { ...base.layers };
  for (const k of Object.keys(layers) as Layer[]) if (typeof layersIn[k] === "boolean") layers[k] = layersIn[k] as boolean;
  const cut = rec(r.cut) ?? {};
  const hyper = Array.isArray(r.hyper) && r.hyper.length === 3 && r.hyper.every(fin) ? (r.hyper.map((v) => clamp(v, -1e3, 1e3, 0)) as [number, number, number]) : base.hyper;
  const flag = (v: unknown, fallback: boolean) => (typeof v === "boolean" ? v : fallback);
  return {
    style: r.style === "glass" || r.style === "clay" || r.style === "xray" ? r.style : base.style,
    parallel: flag(r.parallel, base.parallel),
    layers,
    matrixK: clamp(r.matrixK, 0, 1, base.matrixK),
    hyper,
    hyperSpin: flag(r.hyperSpin, base.hyperSpin),
    shapePlaying: flag(r.shapePlaying, base.shapePlaying),
    fieldPlaying: flag(r.fieldPlaying, base.fieldPlaying),
    cut: { z: clamp(cut.z, 0, 1, base.cut.z), tilt: clamp(cut.tilt, -90, 90, base.cut.tilt), yaw: clamp(cut.yaw, -360, 360, base.cut.yaw) },
    hideAnswers: flag(r.hideAnswers, base.hideAnswers),
    hot: typeof r.hot === "string" && Object.hasOwn(MEASURES, r.hot) ? (r.hot as MeasureId) : null,
  };
}

/** The lesson steps in a message, checked by the scene validator. */
function readSteps(raw: unknown): LessonStep[] {
  return normalizeScene({ v: 1, lesson: { steps: raw, at: -1 } })?.lesson.steps ?? [];
}

/** Check a message from the presenting phone; null when it is not one. */
export function readFromPresenter(raw: unknown, base: Picture): FromPresenter | null {
  const m = rec(raw);
  if (!m) return null;
  switch (m.t) {
    case "hello":
      return typeof m.key === "string" && KEY.test(m.key) ? { t: "hello", key: m.key, name: text(m.name, 40).trim() || "A phone" } : null;
    case "scene": {
      // The lesson travels on its own; a scene here never carries steps.
      const scene = normalizeScene({ ...rec(m.scene), lesson: undefined });
      return scene ? { t: "scene", scene, at: Number.isInteger(m.at) ? Math.max(-1, Math.min(39, m.at as number)) : -1 } : null;
    }
    case "lesson":
      return { t: "lesson", steps: readSteps(m.steps) };
    case "picture": {
      const picture = readPicture(m.picture, base);
      return picture ? { t: "picture", picture } : null;
    }
    case "cam": {
      const pose = readPose(m.pose);
      return pose ? { t: "cam", pose } : null;
    }
    case "frame":
      return { t: "frame", iso: m.iso === true };
    case "point":
      return { t: "point", at: Array.isArray(m.at) && m.at.length === 3 && m.at.every(fin) ? (m.at.map((v) => clamp(v, -1e5, 1e5, 0)) as [number, number, number]) : null };
    case "screen": {
      const r = rec(m.set);
      if (!r) return null;
      return {
        t: "screen",
        set: {
          camera: r.camera === "free" || r.camera === "turn" ? r.camera : "follow",
          blank: r.blank === true,
          theme: r.theme === "light" || r.theme === "dark" ? r.theme : "keep",
          large: r.large === true,
          style: r.style === "glass" || r.style === "clay" || r.style === "xray" ? r.style : "same",
        },
      };
    }
    case "pull":
      return { t: "pull" };
    default:
      return null;
  }
}

/** Check a message from the big screen; null when it is not one. */
export function readFromScreen(raw: unknown): FromScreen | null {
  const m = rec(raw);
  if (!m) return null;
  switch (m.t) {
    case "ready":
      return { t: "ready", id: text(m.id, 40), has: m.has === true, title: text(m.title, 120), bench: text(m.bench, 24), steps: clamp(m.steps, 0, 40, 0) };
    case "scene": {
      const scene = normalizeScene(m.scene);
      return scene ? { t: "scene", scene } : null;
    }
    case "ask":
      return m.go === "next" || m.go === "prev" ? { t: "ask", go: m.go } : null;
    case "wait":
    case "refused":
      return { t: m.t };
    default:
      return null;
  }
}
