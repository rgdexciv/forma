// The phone remote. The big screen (the stage) and a phone or tablet (the
// remote) talk straight to each other over WebRTC. A public PeerJS server only
// introduces them: it stores nothing and never sees a command. The QR code on
// the stage carries the stage's address and a one-time key, and the stage
// obeys only a device that sends that key first.
//
// The same messages can also travel between two tabs of one browser ("tab"),
// which is how the end-to-end tests drive it without a network.
//
// Everything that arrives is checked here before anyone acts on it.

import type { Viewpoint } from "@/store/bus";

export type Via = "peer" | "tab";

export interface Pairing {
  /** The stage's address. */
  id: string;
  /** The one-time key a remote must present. */
  key: string;
  via: Via;
}

/** One open line to the other side. */
export interface Channel {
  send(msg: unknown): void;
  close(): void;
}

const ID = /^forma-[a-z0-9]{20}$/;
const KEY = /^[A-Za-z0-9_-]{22}$/;

function randomText(n: number, alphabet: string): string {
  const bytes = crypto.getRandomValues(new Uint8Array(n));
  return Array.from(bytes, (b) => alphabet[b % alphabet.length]).join("");
}

export function newPairing(via: Via): Pairing {
  return {
    id: `forma-${randomText(20, "abcdefghijklmnopqrstuvwxyz0123456789")}`,
    key: randomText(22, "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"),
    via,
  };
}

/** The address the QR code holds. */
export function pairingLink(p: Pairing): string {
  const q = new URLSearchParams({ remote: p.id, key: p.key });
  if (p.via === "tab") q.set("via", "tab");
  return `${location.origin}${location.pathname}#${q.toString()}`;
}

/** The pairing in this page's address, if it is a remote. */
export function readPairing(): Pairing | null {
  const q = new URLSearchParams(location.hash.replace(/^#/, ""));
  const id = q.get("remote");
  const key = q.get("key");
  if (!id || !key || !ID.test(id) || !KEY.test(key)) return null;
  return { id, key, via: q.get("via") === "tab" ? "tab" : "peer" };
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
  onOpen(ch: Channel): void;
  onMessage(msg: unknown): void;
  onClose(): void;
  onError(text: string): void;
}

const PEER_ERRORS: Record<string, string> = {
  "peer-unavailable": "The big screen is not listening. Start the remote on it again and scan the new code.",
  network: "No connection to the internet, which is needed for the first handshake.",
  "server-error": "The introduction service did not answer. Try again in a moment.",
  "socket-error": "The introduction service did not answer. Try again in a moment.",
  "socket-closed": "The introduction service closed the connection. Try again.",
  "unavailable-id": "That address is taken. Start the remote again for a fresh code.",
  "webrtc": "This network does not allow a direct link between the two devices.",
  "browser-incompatible": "This browser cannot make a direct link. Try a current Chrome, Edge, Firefox or Safari.",
};

const peerError = (type: string) => PEER_ERRORS[type] ?? "The two devices could not connect.";

/** Listen on the stage. Returns a function that stops listening and drops every remote. */
export async function listen(p: Pairing, h: StageHandlers): Promise<() => void> {
  if (p.via === "tab") return listenTab(p, h);
  const { Peer } = await import("peerjs");
  const peer = new Peer(p.id, { debug: 0 });
  const open = new Set<{ close(): void }>();
  peer.on("open", () => h.onReady());
  peer.on("connection", (conn) => {
    open.add(conn);
    const ch: Channel = { send: (m) => conn.open && conn.send(m), close: () => conn.close() };
    conn.on("open", () => h.onOpen(ch));
    conn.on("data", (d) => h.onMessage(ch, d));
    conn.on("close", () => {
      open.delete(conn);
      h.onClose(ch);
    });
    conn.on("error", () => conn.close());
  });
  // Losing the introduction service does not cut a remote that is already connected; reconnect for the next one.
  peer.on("disconnected", () => !peer.destroyed && peer.reconnect());
  peer.on("error", (e) => h.onError(peerError(e.type)));
  return () => {
    for (const c of open) c.close();
    peer.destroy();
  };
}

/** Connect from the remote. Returns a function that hangs up. */
export async function connect(p: Pairing, h: RemoteHandlers): Promise<() => void> {
  if (p.via === "tab") return connectTab(p, h);
  const { Peer } = await import("peerjs");
  const peer = new Peer({ debug: 0 });
  let closed = false;
  peer.on("open", () => {
    const conn = peer.connect(p.id, { reliable: true, serialization: "json" });
    const ch: Channel = { send: (m) => conn.open && conn.send(m), close: () => conn.close() };
    conn.on("open", () => h.onOpen(ch));
    conn.on("data", (d) => h.onMessage(d));
    conn.on("close", () => {
      if (!closed) h.onClose();
    });
  });
  peer.on("error", (e) => h.onError(peerError(e.type)));
  return () => {
    closed = true;
    peer.destroy();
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
