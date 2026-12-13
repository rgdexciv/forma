// The phone remote. The big screen (the stage) and a phone or tablet (the
// remote) talk over an end-to-end encrypted link (lib/link) that works from any
// network: through two public relays, and straight from device to device when
// the networks allow it. The QR code on the stage carries the stage's address
// and a one-time key; the key never leaves the two devices, and the stage obeys
// only a device that sends it first.
//
// The same messages can also travel between two tabs of one browser ("tab"),
// which is how the end-to-end tests drive it without a network.
//
// Everything that arrives is checked here before anyone acts on it.

import type { Viewpoint } from "@/store/bus";
import { Link } from "./link/link";
import { importVerifier, newSigner, PUB } from "./link/seal";

export type Via = "net" | "tab";

/** How the remote reaches the stage right now. */
export type Carrier = "direct" | "relay" | "none";

export interface Pairing {
  /** The stage's address. */
  id: string;
  /** The one-time key a remote must present. */
  key: string;
  via: Via;
  /** The stage's public key (P-256, base64url): phones accept only what it signed. Empty between tabs. */
  pub: string;
}

/** The stage's half of a pairing: with the private key that signs everything it says. */
export interface StagePairing extends Pairing {
  sign: CryptoKey | null;
}

/** One open line to the other side. */
export interface Channel {
  /** `loose`: a message where only the newest counts (a camera pose), so it may overtake or be dropped. */
  send(msg: unknown, loose?: boolean): void;
  close(): void;
}

const ID = /^forma-[a-z0-9]{20}$/;
const KEY = /^[A-Za-z0-9_-]{22}$/;

function randomText(n: number, alphabet: string): string {
  const bytes = crypto.getRandomValues(new Uint8Array(n));
  return Array.from(bytes, (b) => alphabet[b % alphabet.length]).join("");
}

/** A fresh address, key and signing key pair, made every time the remote starts. */
export async function newPairing(via: Via): Promise<StagePairing> {
  const id = `forma-${randomText(20, "abcdefghijklmnopqrstuvwxyz0123456789")}`;
  const key = randomText(22, "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_");
  if (via === "tab") return { id, key, via, pub: "", sign: null };
  const signer = await newSigner();
  return { id, key, via, pub: signer.pub, sign: signer.sign };
}

/** The address the QR code holds. */
export function pairingLink(p: Pairing): string {
  const q = new URLSearchParams({ remote: p.id, key: p.key });
  if (p.via === "tab") q.set("via", "tab");
  else q.set("pub", p.pub);
  return `${location.origin}${location.pathname}#${q.toString()}`;
}

/** The pairing in an address (this page's, unless one is given), if it is a remote's. */
export function readPairing(address = location.href): Pairing | null {
  const q = new URLSearchParams(address.slice(address.indexOf("#") + 1));
  const id = q.get("remote");
  const key = q.get("key");
  if (!id || !key || !ID.test(id) || !KEY.test(key)) return null;
  if (q.get("via") === "tab") return { id, key, via: "tab", pub: "" };
  const pub = q.get("pub");
  return pub && PUB.test(pub) ? { id, key, via: "net", pub } : null;
}

/** Same length, same characters, in time that does not depend on where they differ. */
export function sameKey(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let d = 0;
  for (let i = 0; i < a.length; i++) d |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return d === 0;
}

// ------------------------------------------------------------- transports

export interface StageHandlers {
  /** The stage can now be reached. */
  onReady(): void;
  onOpen(ch: Channel): void;
  onMessage(ch: Channel, msg: unknown): void;
  onClose(ch: Channel): void;
  onError(text: string): void;
}

export interface RemoteHandlers {
  /** Answered by the stage: on the first contact, and again after any reconnection. */
  onOpen(ch: Channel): void;
  onMessage(msg: unknown): void;
  /** The stage stopped answering; the remote keeps trying. */
  onLost(): void;
  /** The stage hung up. */
  onClose(): void;
  onError(text: string): void;
  onCarrier(c: Carrier): void;
}

/** Listen on the stage. Returns a function that stops listening and drops every remote. */
export async function listen(p: StagePairing, h: StageHandlers): Promise<() => void> {
  return p.via === "tab" ? listenTab(p, h) : listenNet(p, h);
}

/** Connect from the remote. Returns a function that hangs up. */
export async function connect(p: Pairing, h: RemoteHandlers): Promise<() => void> {
  return p.via === "tab" ? connectTab(p, h) : connectNet(p, h);
}

// Over the network. A phone says hello to whoever holds the key until the stage
// welcomes it with a token and sends the first state; the stage counts a phone as
// there only once it has answered with that token. Then the phone pings, and says hello again if
// the stage goes quiet (a phone that slept, a relay that blinked). The stage drops
// a phone it has not heard from for a while. Once a phone is in and has its state,
// the stage offers it a direct channel, a few times; the relay carries everything
// until one opens, so setting up WebRTC never delays the first contact.

/** The secret both ends derive their keys from. It travels only in the QR code's #fragment. */
const secretOf = (p: Pairing) => new TextEncoder().encode(`${p.id}:${p.key}`);

const MAX_REMOTES = 8;
/** The stage drops a phone that has been silent this long (ms). */
const SILENT = 15000;
/** A phone pings this often, and says hello this often until it is in (ms). */
const BEAT = 1500;
/** A phone with no pong for this long has lost the stage (ms). */
const LOST = 7000;

const secure = () => typeof window !== "undefined" && window.isSecureContext && !!crypto?.subtle;

async function listenNet(p: StagePairing, h: StageHandlers): Promise<() => void> {
  if (!secure() || !p.sign) throw new Error("The remote needs a secure page (https).");
  interface Line {
    ch: Channel;
    seen: number;
    /** Direct channels offered so far. */
    tries: number;
    /** When to offer the next one; Infinity until the phone has spoken. */
    next: number;
  }
  const lines = new Map<string, Line>();
  let link: Link | null = null;
  let ready = false;
  const drop = (id: string, tell: boolean) => {
    const line = lines.get(id);
    if (!line) return;
    lines.delete(id);
    // Its place is free again for another phone.
    link?.forget(id);
    if (tell) h.onClose(line.ch);
  };
  link = await Link.open(secretOf(p), "stage", { sign: p.sign, pub: p.pub }, {
    message: (e) => {
      const l = link;
      if (!l) return;
      let line = lines.get(e.i);
      if (e.t === "hello") {
        // Not a place yet: the phone must answer with the token first.
        if (line) line.seen = Date.now();
        return l.send(e.i, "welcome", { s: l.token(e.i) });
      }
      if (e.r !== l.id) return;
      if (!line) {
        // Its first word with the token: the phone is really there, and gets a place if one is free.
        const id = e.i;
        if (e.t === "bye" || lines.size >= MAX_REMOTES) return l.forget(id);
        const ch: Channel = {
          send: (m, loose) => l.send(id, "m", m, loose),
          close: () => {
            l.send(id, "bye");
            drop(id, false);
          },
        };
        line = { ch, seen: Date.now(), tries: 0, next: Infinity };
        lines.set(id, line);
        h.onOpen(ch);
      }
      line.seen = Date.now();
      // Its first word (the key) has been answered with the state: time to try a direct channel.
      if (e.t === "m" && line.next === Infinity) line.next = Date.now() + 1000;
      if (e.t === "m") h.onMessage(line.ch, e.d);
      else if (e.t === "ping") l.send(e.i, "pong", undefined, true);
      else if (e.t === "rtc") void l.rtc(e.i, e.d);
      else if (e.t === "bye") drop(e.i, true);
    },
    gap: () => {},
    status: () => {
      if (!ready && link && link.brokersUp > 0) {
        ready = true;
        clearTimeout(offline);
        h.onReady();
      }
    },
  });
  const offline = setTimeout(() => !ready && h.onError("This screen cannot reach the relay. Check its internet connection; it keeps trying."), 12000);
  const sweep = setInterval(() => {
    const l = link;
    if (!l) return;
    const now = Date.now();
    for (const [id, line] of lines) {
      if (now - line.seen > SILENT) drop(id, true);
      // A direct channel that failed or dropped is offered again, a few times.
      else if (!l.isDirect(id) && line.tries < 3 && now >= line.next) {
        line.tries++;
        line.next = now + 10000 * line.tries;
        void l.offerDirect(id);
      }
    }
  }, 1000);
  return () => {
    clearTimeout(offline);
    clearInterval(sweep);
    const l = link;
    link = null;
    if (!l) return;
    for (const id of lines.keys()) l.send(id, "bye");
    lines.clear();
    // Give the goodbyes a moment to leave.
    setTimeout(() => l.close(), 500);
  };
}

async function connectNet(p: Pairing, h: RemoteHandlers): Promise<() => void> {
  if (!secure()) {
    h.onError("The remote needs a secure page. Open the link from the QR code exactly as it is (https).");
    return () => {};
  }
  let stage: string | null = null;
  /** The stage has sent its state since the last hello: this phone is in. */
  let heard = false;
  let lastPong = Date.now();
  let lostAt = 0;
  let closed = false;
  let told = false;
  let carrier: Carrier = "none";
  const ch: Channel = {
    send: (m, loose) => stage && link.send(stage, "m", m, loose),
    close: () => stage && link.send(stage, "bye"),
  };
  const report = () => {
    const c: Carrier = stage && link.isDirect(stage) ? "direct" : link.brokersUp > 0 ? "relay" : "none";
    if (c !== carrier) h.onCarrier((carrier = c));
  };
  const verify = await importVerifier(p.pub);
  if (!verify) {
    h.onError("This code is damaged. Scan the code on the big screen again.");
    return () => {};
  }
  // This phone's own key: the stage holds it to the key in its first hello.
  const me = await newSigner();
  const link: Link = await Link.open(secretOf(p), "remote", { sign: me.sign, pub: me.pub, verify }, {
    message: (e) => {
      if (closed || e.r !== link.id) return;
      if (e.t === "welcome") {
        // Hold on to the first stage that answers; its id does not change while its remote runs.
        if (stage && stage !== e.i) return;
        const token = (e.d as { s?: unknown } | undefined)?.s;
        if (typeof token !== "string") return;
        // Sent back with everything from here on: it proves these are not old recordings.
        link.session = token;
        stage = e.i;
        lastPong = Date.now();
        lostAt = 0;
        clearTimeout(slow);
        report();
        h.onOpen(ch);
        return;
      }
      if (e.i !== stage) return;
      if (e.t === "m") {
        heard = true;
        lastPong = Date.now();
        h.onMessage(e.d);
      } else if (e.t === "pong") lastPong = Date.now();
      else if (e.t === "rtc") void link.rtc(e.i, e.d);
      else if (e.t === "bye") {
        closed = true;
        h.onClose();
      }
    },
    // Lost messages: say hello again and the stage answers with its whole state.
    gap: (sender) => {
      if (sender === stage) heard = false;
    },
    status: () => {
      if (closed) return;
      report();
      // A relay just came up: say hello now rather than at the next beat.
      if (!heard && link.brokersUp > 0) greet();
    },
  });
  const greet = () => link.send(null, "hello", { pub: me.pub });
  const slow = setTimeout(() => h.onError("The big screen has not answered yet. Check that its remote is still on; this keeps trying."), 20000);
  greet();
  report();
  const beat = setInterval(() => {
    if (closed) return;
    const now = Date.now();
    if (!heard || lostAt) greet();
    if (!stage) return;
    link.send(stage, "ping", undefined, true);
    if (!lostAt && now - lastPong > LOST) {
      lostAt = now;
      heard = false;
      h.onLost();
    }
    if (lostAt && now - lostAt > 30000 && !told) {
      told = true;
      h.onError("The big screen stopped answering. If its remote was stopped or restarted, scan the new code.");
    }
  }, BEAT);
  return () => {
    closed = true;
    clearTimeout(slow);
    clearInterval(beat);
    if (stage) link.send(stage, "bye");
    setTimeout(() => link.close(), 500);
  };
}

// Two tabs of one browser: a BroadcastChannel named after the stage. Each
// remote picks its own name, and messages are addressed to it.

interface TabEnvelope {
  from: string;
  to?: string;
  kind: "hi" | "msg" | "bye";
  body?: unknown;
}

function listenTab(p: Pairing, h: StageHandlers): () => void {
  const bc = new BroadcastChannel(`forma-remote-${p.id}`);
  const lines = new Map<string, Channel>();
  bc.onmessage = (e: MessageEvent<TabEnvelope>) => {
    const m = e.data;
    if (!m || typeof m.from !== "string" || m.to !== undefined) return;
    if (m.kind === "hi" && !lines.has(m.from)) {
      const ch: Channel = { send: (body) => bc.postMessage({ from: p.id, to: m.from, kind: "msg", body }), close: () => bc.postMessage({ from: p.id, to: m.from, kind: "bye" }) };
      lines.set(m.from, ch);
      bc.postMessage({ from: p.id, to: m.from, kind: "hi" });
      h.onOpen(ch);
    } else if (m.kind === "msg" && lines.has(m.from)) h.onMessage(lines.get(m.from)!, m.body);
    else if (m.kind === "bye" && lines.has(m.from)) {
      h.onClose(lines.get(m.from)!);
      lines.delete(m.from);
    }
  };
  queueMicrotask(() => h.onReady());
  return () => {
    for (const ch of lines.values()) ch.close();
    bc.close();
  };
}

function connectTab(p: Pairing, h: RemoteHandlers): () => void {
  const bc = new BroadcastChannel(`forma-remote-${p.id}`);
  const me = randomText(12, "abcdefghijklmnopqrstuvwxyz");
  const ch: Channel = { send: (body) => bc.postMessage({ from: me, kind: "msg", body }), close: () => bc.postMessage({ from: me, kind: "bye" }) };
  // A stage that is not open never answers.
  const t = setTimeout(() => h.onError("The big screen is not listening. Start the remote on it again."), 4000);
  bc.onmessage = (e: MessageEvent<TabEnvelope>) => {
    const m = e.data;
    if (!m || m.to !== me) return;
    if (m.kind === "hi") {
      clearTimeout(t);
      h.onOpen(ch);
    } else if (m.kind === "msg") h.onMessage(m.body);
    else if (m.kind === "bye") h.onClose();
  };
  bc.postMessage({ from: me, kind: "hi" });
  return () => {
    clearTimeout(t);
    ch.close();
    bc.close();
  };
}

// --------------------------------------------------------------- messages

/** What a remote may ask of the stage. Nothing else is obeyed. */
export type Command =
  | { t: "hello"; key: string }
  | { t: "orbit"; dx: number; dy: number }
  | { t: "release" }
  | { t: "view"; v: Viewpoint }
  | { t: "zoom"; f: number }
  | { t: "frame" }
  | { t: "dim"; id: string; v: number }
  | { t: "param"; key: string; v: number }
  | { t: "seal" }
  | { t: "step"; to: number }
  | { t: "hide"; on: boolean }
  | { t: "stage"; on: boolean }
  | { t: "play" };

const VIEWS: Viewpoint[] = ["iso", "top", "front", "right", "back", "left", "bottom"];
const fin = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);
const word = (v: unknown, max: number): v is string => typeof v === "string" && v.length > 0 && v.length <= max && /^[A-Za-z0-9_]+$/.test(v);

/** Check a message from a remote; null when it is not a command. Numbers are clamped to sane ranges. */
export function readCommand(raw: unknown): Command | null {
  if (!raw || typeof raw !== "object") return null;
  const m = raw as Record<string, unknown>;
  switch (m.t) {
    case "hello":
      return typeof m.key === "string" && KEY.test(m.key) ? { t: "hello", key: m.key } : null;
    case "orbit":
      return fin(m.dx) && fin(m.dy) ? { t: "orbit", dx: Math.max(-400, Math.min(400, m.dx)), dy: Math.max(-400, Math.min(400, m.dy)) } : null;
    case "release":
    case "frame":
    case "seal":
    case "play":
      return { t: m.t };
    case "view":
      return VIEWS.includes(m.v as Viewpoint) ? { t: "view", v: m.v as Viewpoint } : null;
    case "zoom":
      return fin(m.f) ? { t: "zoom", f: Math.max(0.5, Math.min(2, m.f)) } : null;
    case "dim":
      return word(m.id, 24) && fin(m.v) ? { t: "dim", id: m.id, v: m.v } : null;
    case "param":
      return word(m.key, 24) && fin(m.v) ? { t: "param", key: m.key, v: m.v } : null;
    case "step":
      return Number.isInteger(m.to) ? { t: "step", to: m.to as number } : null;
    case "hide":
    case "stage":
      return typeof m.on === "boolean" ? { t: m.t, on: m.on } : null;
    default:
      return null;
  }
}

/** A dimension the remote can set, with the range its slider covers. */
export interface Dim {
  id: string;
  name: string;
  value: number;
  unit: string;
  min: number;
  max: number;
  step: number;
}

export interface RemoteParam {
  key: string;
  name: string;
  min: number;
  max: number;
  step: number;
  value: number;
  options: string[];
  log: boolean;
}

/** What the stage tells its remotes, whenever it changes. */
export interface StageState {
  t: "state";
  title: string;
  bench: string;
  dims: Dim[];
  shape: { name: string; params: RemoteParam[]; play: boolean; playing: boolean } | null;
  steps: string[];
  at: number;
  hidden: boolean;
  stage: boolean;
}

const str = (v: unknown, max: number) => (typeof v === "string" ? v.slice(0, max) : "");

/** Check a state message from the stage before the remote draws it. */
export function readState(raw: unknown): StageState | null {
  if (!raw || typeof raw !== "object") return null;
  const m = raw as Record<string, unknown>;
  if (m.t !== "state") return null;
  const dims: Dim[] = (Array.isArray(m.dims) ? m.dims.slice(0, 16) : []).flatMap((d) => {
    const r = (d ?? {}) as Record<string, unknown>;
    return word(r.id, 24) && fin(r.value) && fin(r.min) && fin(r.max) && fin(r.step) && r.max > r.min
      ? [{ id: r.id, name: str(r.name, 40), value: r.value, unit: str(r.unit, 8), min: r.min, max: r.max, step: r.step }]
      : [];
  });
  const sh = m.shape && typeof m.shape === "object" ? (m.shape as Record<string, unknown>) : null;
  const params: RemoteParam[] = (sh && Array.isArray(sh.params) ? sh.params.slice(0, 16) : []).flatMap((d) => {
    const r = (d ?? {}) as Record<string, unknown>;
    return word(r.key, 24) && fin(r.value) && fin(r.min) && fin(r.max) && fin(r.step)
      ? [{ key: r.key, name: str(r.name, 60), min: r.min, max: r.max, step: r.step, value: r.value, options: Array.isArray(r.options) ? r.options.slice(0, 24).map((o) => str(o, 60)) : [], log: r.log === true }]
      : [];
  });
  return {
    t: "state",
    title: str(m.title, 120),
    bench: str(m.bench, 24),
    dims,
    shape: sh ? { name: str(sh.name, 120), params, play: sh.play === true, playing: sh.playing === true } : null,
    steps: (Array.isArray(m.steps) ? m.steps.slice(0, 40) : []).map((s) => str(s, 300)),
    at: Number.isInteger(m.at) ? (m.at as number) : -1,
    hidden: m.hidden === true,
    stage: m.stage === true,
  };
}
