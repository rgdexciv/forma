// Presenting from a phone. The phone runs the workspace; the big screen shows
// what the phone shows.
//
// `screen` is the big screen's side: it puts up a code, and once a phone has
// scanned it, draws that phone's scene, picture settings and camera.
// `presenter` is the phone's side: it sends its workspace whenever it changes,
// little and often while something is dragged.
//
// Updates arrive a few times a second, so the big screen glides between them
// instead of stepping: the camera eases toward each pose, and a shape that only
// changed size is blended across the gap.

import gsap from "gsap";
import { clamp, reducedMotion } from "@/lib/format";
import { pictureOf, readFromPresenter, readFromScreen, type FromPresenter, type FromScreen, type Picture } from "@/lib/present";
import { connect, listen, newPairing, pairingLink, sameKey, type Carrier, type Channel, type Pairing, type StagePairing, type Via } from "@/lib/remote";
import { canvas } from "./bus";
import { newScene, type LessonStep, type Scene, type StepScene } from "./scene";
import { actions, useStore, type PresentStatus, type RemoteStatus } from "./store";
import { BENCH, blend, lesson } from "./teach";

const get = useStore.getState;

const CONTENT = ["solid", "surface", "field", "matrix", "truss", "shapes"] as const;

/** A workspace nobody has touched yet: nothing would be lost by replacing it. */
function pristine(scene: Scene): boolean {
  return JSON.stringify({ ...scene, id: "" }) === JSON.stringify({ ...newScene(), id: "" });
}

const send = (ch: Channel | null, m: FromPresenter | FromScreen, loose = false) => ch?.send(m, loose);

// ---------------------------------------------------------------- the screen

const remoteStatus = (patch: Partial<RemoteStatus>) => actions.setUI({ remote: { ...get().ui.remote, ...patch } });

/** Keep the parts of the scene on show that did not change, so each view rebuilds only what did. */
function share(prev: Scene, next: Scene): Scene {
  const out: Scene = { ...next };
  for (const k of CONTENT) if (JSON.stringify(prev[k]) === JSON.stringify(next[k])) (out as unknown as Record<string, unknown>)[k] = prev[k];
  return out;
}

let glide: gsap.core.Tween | null = null;
let lastSceneAt = 0;

/** Show a scene from the presenter, blending across the gap since the last one when the eye can follow. */
function showScene(next: Scene) {
  const now = performance.now();
  const gap = now - lastSceneAt;
  lastSceneAt = now;
  glide?.kill();
  glide = null;
  const cur = get().scene;
  const target = share(cur, next);
  const from: StepScene = cur;
  // Blend only inside a stream of updates (a drag), and only a change of size: same bench, same kind of shape.
  const moved = target.solid !== cur.solid || target.shapes !== cur.shapes;
  if (reducedMotion() || gap > 400 || !moved || !blend(from, target, 0)) return actions.show(target);
  const o = { k: 0 };
  glide = gsap.to(o, {
    k: 1,
    duration: clamp(gap, 40, 160) / 1000,
    ease: "none",
    onUpdate: () => {
      const mid = blend(from, target, o.k);
      if (mid) actions.show({ ...target, ...mid });
    },
    onComplete: () => {
      glide = null;
      actions.show(target);
    },
  });
}

function showPicture(p: Picture) {
  if (p.hideAnswers !== get().ui.hideAnswers) actions.setHideAnswers(p.hideAnswers);
  actions.setUI(p);
}

interface ScreenSession {
  stop: () => void;
  cancelled: boolean;
  /** The phone presenting now. */
  presenter: Channel | null;
  /** Answer the question on show: may the waiting device present? */
  answer: (yes: boolean) => void;
  /** End the presenting, keeping the code up. */
  takeBack: () => void;
}

let screenSession: ScreenSession | null = null;

export const screen = {
  /** Put up a code for a phone. Returns when the code can be shown. */
  async start(via: Via = "net") {
    if (screenSession) return;
    // Claimed before the first await, so a stop that comes while starting is not lost.
    const mine: ScreenSession = { stop: () => {}, cancelled: false, presenter: null, answer: () => {}, takeBack: () => {} };
    screenSession = mine;
    remoteStatus({ status: "starting", link: null, devices: 0, error: null, asking: null });
    const fail = () => {
      if (screenSession === mine) screenSession = null;
      if (!mine.cancelled) remoteStatus({ status: "error", error: "Presenting from a phone could not start in this browser." });
    };
    let pairing: StagePairing;
    try {
      pairing = await newPairing(via);
    } catch {
      return fail();
    }
    if (mine.cancelled) return;
    remoteStatus({ link: pairingLink(pairing) });

    /** The lesson steps the presenter last sent: scenes arrive without them. */
    let steps: LessonStep[] = get().scene.lesson.steps;
    /** The step the presenter is on. It can arrive before the steps themselves do. */
    let at = get().scene.lesson.at;
    const lessonNow = () => ({ steps, at: Math.min(at, steps.length - 1) });
    /** Whether the clean stage was already on before a phone took over. */
    let stageBefore = false;
    const enter = () => {
      stageBefore = get().ui.stage;
      actions.setUI({ stage: true, teach: false, atlas: false, library: false, palette: false });
      remoteStatus({ status: "connected", devices: 1, error: null });
    };
    const leave = () => {
      glide?.kill();
      glide = null;
      mine.presenter = null;
      // What the phone left on show is this screen's workspace now.
      actions.rebase();
      actions.setUI({ stage: stageBefore });
      if (!mine.cancelled) remoteStatus({ status: "waiting", devices: 0 });
    };
    const ready = (): FromScreen => {
      const { scene } = get();
      return { t: "ready", id: scene.id, has: !pristine(scene), title: scene.title, bench: BENCH[scene.mode], steps: scene.lesson.steps.length };
    };

    // Scanning the code is not enough: whoever runs this screen says yes to each device, once.
    /** Devices let in during this session; one of them comes straight back after a reconnection. */
    const allowed = new Set<string>();
    /** Devices waiting for an answer, the one being asked about first. */
    let waiting: { ch: Channel; name: string }[] = [];
    const ask = () => remoteStatus({ asking: waiting[0] ? { name: waiting[0].name } : null });
    const accept = (ch: Channel) => {
      allowed.add(ch.id);
      ch.keep();
      // One presenter at a time: the device just let in takes over.
      const before = mine.presenter;
      mine.presenter = ch;
      if (before) before.close();
      else enter();
      ({ steps, at } = get().scene.lesson);
      send(ch, ready());
    };
    mine.answer = (yes) => {
      const first = waiting.shift();
      if (!first) return;
      if (yes) accept(first.ch);
      else {
        send(first.ch, { t: "refused" });
        first.ch.close();
      }
      ask();
    };
    mine.takeBack = () => {
      const ch = mine.presenter;
      if (!ch) return;
      // It must be let in again to come back.
      allowed.delete(ch.id);
      ch.close();
      leave();
    };

    try {
      const stop = await listen(pairing, {
        onReady: () => {
          const s = get().ui.remote.status;
          if (!mine.cancelled && !mine.presenter && (s === "starting" || s === "error")) remoteStatus({ status: "waiting", error: null });
        },
        onOpen: () => {},
        onMessage: (ch, raw) => {
          const m = readFromPresenter(raw, pictureOf(get().ui));
          if (!m) return;
          if (m.t === "hello") {
            // The first word from a phone must be the key from the QR code, or the line is dropped.
            if (!sameKey(m.key, pairing.key)) return ch.close();
            // Said again after a reconnection: the phone answers with everything it has.
            if (ch === mine.presenter) return send(ch, ready());
            if (allowed.has(ch.id)) return accept(ch);
            if (!waiting.some((w) => w.ch.id === ch.id)) {
              if (waiting.length >= 4) return ch.close();
              waiting.push({ ch, name: m.name });
              ask();
            }
            return send(ch, { t: "wait" });
          }
          // Nothing is shown before the key, and only the presenter is shown.
          if (ch !== mine.presenter) return;
          switch (m.t) {
            case "scene":
              at = m.at;
              return showScene({ ...m.scene, lesson: lessonNow() });
            case "lesson":
              steps = m.steps;
              return actions.show({ ...get().scene, lesson: lessonNow() });
            case "picture":
              return showPicture(m.picture);
            case "cam":
              return canvas()?.follow(m.pose);
            case "frame":
              return actions.setUI({ frameRev: get().ui.frameRev + 1, frameIso: m.iso });
            case "pull":
              return send(ch, { t: "scene", scene: get().scene });
          }
        },
        onClose: (ch) => {
          if (ch === mine.presenter) leave();
          if (waiting.some((w) => w.ch === ch)) {
            waiting = waiting.filter((w) => w.ch !== ch);
            ask();
          }
        },
        onError: (error) => !mine.cancelled && remoteStatus({ status: mine.presenter ? "connected" : "error", error }),
      });
      if (mine.cancelled) return stop();
      mine.stop = () => {
        stop();
        if (mine.presenter) leave();
      };
    } catch {
      fail();
    }
  },

  /** A lesson key was pressed on the big screen itself (a clicker): the presenter's phone does the stepping. */
  ask(go: "next" | "prev"): boolean {
    if (!screenSession?.presenter) return false;
    send(screenSession.presenter, { t: "ask", go });
    return true;
  },

  /** True while a phone is presenting on this screen. */
  get busy() {
    return !!screenSession?.presenter;
  },

  /** Answer the question on show: may the device that scanned the code present here? */
  answer(yes: boolean) {
    screenSession?.answer(yes);
  },

  /** End the presenting and give this screen back to its own keyboard and mouse. The code stays up. */
  takeBack() {
    screenSession?.takeBack();
  },

  stop() {
    const s = screenSession;
    screenSession = null;
    if (s) {
      s.cancelled = true;
      s.stop();
    }
    remoteStatus({ status: "off", link: null, devices: 0, error: null, asking: null });
  },
};

// ------------------------------------------------------------- the presenter

const presentStatus = (patch: Partial<PresentStatus>) => actions.setUI({ presenting: { ...get().ui.presenting, ...patch } });

/** How often a changing scene and a moving camera are sent, in ms: quicker on a direct link than through the relay. */
const pace = (c: Carrier) => (c === "direct" ? { scene: 33, cam: 33 } : { scene: 100, cam: 80 });

function deviceName(): string {
  const ua = typeof navigator === "undefined" ? "" : navigator.userAgent;
  if (/iPhone/.test(ua)) return "iPhone";
  if (/iPad/.test(ua)) return "iPad";
  if (/Android/.test(ua)) return /Mobile/.test(ua) ? "Android phone" : "Android tablet";
  return "Another computer";
}

interface PresenterSession {
  stop: () => void;
  choose: (which: "mine" | "screen") => void;
}

let presenterSession: PresenterSession | null = null;
/** Counts starts and stops, so a start that is overtaken while connecting gives way. */
let turn = 0;

export const presenter = {
  /** Present this device's workspace on the big screen whose code was scanned. */
  async start(pairing: Pairing) {
    presenter.stop();
    const my = ++turn;
    let dead = false;
    let ch: Channel | null = null;
    /** Sending has begun: this device's workspace is the one on the big screen. */
    let live = false;
    let pulling = false;
    let carrier: Carrier = "none";
    let sent = { scene: "", picture: "", cam: "" };
    let sceneAt = 0;
    let camAt = 0;
    let sceneTimer: ReturnType<typeof setTimeout> | undefined;
    let lessonTimer: ReturnType<typeof setTimeout> | undefined;

    presentStatus({ status: "connecting", carrier: "none", error: null, offer: null });

    const sendLesson = () => send(ch, { t: "lesson", steps: get().scene.lesson.steps });
    const sendScene = () => {
      clearTimeout(sceneTimer);
      sceneTimer = undefined;
      sceneAt = performance.now();
      const { scene } = get();
      // The lesson's steps travel on their own, only when they change.
      const body = { ...scene, lesson: undefined };
      const text = JSON.stringify(body) + scene.lesson.at;
      if (text === sent.scene) return;
      sent.scene = text;
      send(ch, { t: "scene", scene: body as unknown as Scene, at: scene.lesson.at });
    };
    const sendPicture = () => {
      const picture = pictureOf(get().ui);
      const text = JSON.stringify(picture);
      if (text === sent.picture) return;
      sent.picture = text;
      send(ch, { t: "picture", picture });
    };
    const sendCam = (force = false) => {
      const now = performance.now();
      if (!force && now - camAt < pace(carrier).cam) return;
      const pose = canvas()?.pose();
      if (!pose) return;
      const text = [pose.az, pose.polar, pose.x, pose.y, pose.z, pose.span].map((v) => v.toFixed(4)).join();
      if (text === sent.cam) return;
      sent.cam = text;
      camAt = now;
      // Only the newest pose counts, so it may overtake or be dropped.
      send(ch, { t: "cam", pose }, true);
    };
    /** Send the whole workspace: on starting, and again after any reconnection. */
    const syncAll = () => {
      sent = { scene: "", picture: "", cam: "" };
      sendLesson();
      sendScene();
      sendPicture();
      sendCam(true);
    };
    const begin = () => {
      live = true;
      pulling = false;
      presentStatus({ status: "live", error: null, offer: null });
      syncAll();
    };
    const choose = (which: "mine" | "screen") => {
      if (live || pulling) return;
      if (which === "mine") return begin();
      pulling = true;
      presentStatus({ status: "connecting", offer: null });
      send(ch, { t: "pull" });
    };
    const teardown = () => {
      dead = true;
      live = false;
      unsubscribe();
      clearInterval(camTimer);
      clearTimeout(sceneTimer);
      clearTimeout(lessonTimer);
    };

    const unsubscribe = useStore.subscribe((s, prev) => {
      if (!live) return;
      if (s.scene !== prev.scene) {
        if (s.scene.lesson.steps !== prev.scene.lesson.steps) {
          clearTimeout(lessonTimer);
          lessonTimer = setTimeout(sendLesson, 250);
        }
        // At most one scene per beat, and always the last one.
        if (!sceneTimer) sceneTimer = setTimeout(sendScene, Math.max(0, pace(carrier).scene - (performance.now() - sceneAt)));
      }
      if (s.ui !== prev.ui) {
        sendPicture();
        if (s.ui.frameRev !== prev.ui.frameRev) send(ch, { t: "frame", iso: s.ui.frameIso });
      }
    });
    const camTimer = setInterval(() => live && sendCam(), 33);

    const hangUp = await connect(pairing, {
      onOpen: (c) => {
        ch = c;
        // The key from the QR code first: the big screen shows nothing from a device without it.
        c.send({ t: "hello", key: pairing.key, name: deviceName() } satisfies FromPresenter);
        if (live) presentStatus({ status: "live", error: null });
      },
      onMessage: (raw) => {
        const m = readFromScreen(raw);
        if (!m || dead) return;
        if (m.t === "wait") return live ? undefined : presentStatus({ status: "waiting", error: null });
        if (m.t === "refused") {
          teardown();
          return presentStatus({ status: "closed", offer: null, error: "The big screen did not let this device in." });
        }
        if (m.t === "ready") {
          // After a reconnection the big screen may have missed anything: send it all again.
          if (live) return syncAll();
          if (pulling || get().ui.presenting.status === "choose") return;
          presentStatus({ status: "connecting" });
          // Nothing to choose: the big screen is empty, or already shows this very workspace (a reload).
          if (!m.has || m.id === get().scene.id) return begin();
          if (pristine(get().scene)) return choose("screen");
          return presentStatus({ status: "choose", offer: { title: m.title, bench: m.bench, steps: m.steps } });
        }
        if (m.t === "scene") {
          if (!pulling) return;
          actions.open(m.scene);
          return begin();
        }
        if (m.t === "ask" && live) return m.go === "next" ? lesson.next() : lesson.prev();
      },
      onLost: () => live && presentStatus({ status: "lost" }),
      onClose: () => {
        // The big screen ended it: stop sending, and say so (unless it already said why).
        teardown();
        if (get().ui.presenting.status !== "closed") presentStatus({ status: "closed", offer: null, error: null });
      },
      onError: (error) => presentStatus(live && get().ui.presenting.status === "live" ? { error } : { status: "error", error }),
      onCarrier: (c) => {
        carrier = c;
        presentStatus({ carrier: c });
      },
    });

    const mine: PresenterSession = {
      choose,
      stop: () => {
        teardown();
        hangUp();
      },
    };
    // Stopped, or started again, while this one was still connecting.
    if (my !== turn) return mine.stop();
    presenterSession = mine;
  },

  /** Answer the question asked on connecting: whose workspace goes on the big screen. */
  choose(which: "mine" | "screen") {
    presenterSession?.choose(which);
  },

  stop() {
    turn++;
    const s = presenterSession;
    presenterSession = null;
    s?.stop();
    if (get().ui.presenting.status !== "off") presentStatus({ status: "off", carrier: "none", error: null, offer: null });
  },
};
