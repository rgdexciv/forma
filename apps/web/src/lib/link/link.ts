// The wire between the big screen and each phone: an encrypted, signed, ordered
// message stream that works from any network.
//
// Carriers, best first:
//   direct  a WebRTC data channel, one per phone, when the two networks allow it
//   relay   three public MQTT brokers at once; any of them can go down without dropping the link,
//           and one listens on port 443, which networks that block the others still let through
//
// Every frame is sealed (seal.ts) before it leaves, so the brokers see only ciphertext,
// and signed by the device that sent it. The stage's public key is in the QR code; a
// phone introduces its own in its first hello, and its id on the link is a hash of that
// key, so an id cannot be claimed without the private key behind it. Only the stage can
// speak as the stage, and no phone can speak as another.
//
// A recording cannot be played back either. The stage answers each hello with a token
// made for that admission, and every later frame from the phone must carry it inside
// its signature; a phone is only counted as present once such a frame arrives. Frames
// recorded from an earlier admission carry an older token and are dropped.
//
// Messages carry a sequence number per stream: the receiver drops repeats (the relay
// delivers each frame once per broker), holds early arrivals until the gap fills,
// and reports a gap it cannot fill.
//
// A message for one end carries that end's link id (`r`). Link ids are new every time a
// link opens, so frames recorded from an earlier link are addressed to nobody.

import { concat, fromUtf8, randomId, utf8 } from "./bytes";
import { type Broker, Mqtt } from "./mqtt";
import { type Direction, type Keys, deriveKeys, fingerprint, importVerifier, open, seal, sign, unsigned, verify } from "./seal";

export const BROKERS: Broker[] = [
  { url: "wss://broker.emqx.io:8084/mqtt" },
  { url: "wss://broker.hivemq.com:8884/mqtt" },
  // On port 443, for networks that only let ordinary web traffic through. Its open sign-in is the same for everyone.
  { url: "wss://public.cloud.shiftr.io:443", user: "public", pass: "public" },
];
const ICE: RTCIceServer[] = [{ urls: ["stun:stun.l.google.com:19302", "stun:stun.cloudflare.com:3478"] }];

const CHUNK = 48 * 1024;
const MAX_MESSAGE = 1024 * 1024;
const GAP_WAIT = 1500;
/** Phones a stage keeps a key for: those it is talking to, and those still proving they are there. */
const MAX_PEERS = 16;
/** A phone that said hello has this long to answer with the token (ms). */
const PROVE_WITHIN = 10000;
/** A hello this far ahead of a phone's numbering is the phone starting again (a reload), not a lost message. */
const RESTART = 1000;

export type Role = "stage" | "remote";

/** This device's key pair; on a phone, also the stage's public key from the QR code. */
export interface Signing {
  sign: CryptoKey;
  pub: string;
  verify?: CryptoKey;
}

export interface Envelope {
  /** Sender link id, taken from the signed frame. */
  i: string;
  /** Sequence number in its stream, or in the unordered counter when `u` is set. */
  n: number;
  /** Message type. */
  t: string;
  d?: unknown;
  u?: 1;
  /** Recipient link id; absent on a broadcast (a phone saying hello). */
  r?: string;
  /** From a phone: the token the stage gave it for this admission. */
  s?: string;
}

export interface LinkHandlers {
  message(e: Envelope): void;
  /** Messages from this sender were lost for good. */
  gap(sender: string): void;
  /** A broker came or went, or a direct channel opened or closed. */
  status(): void;
}

interface Stream {
  next: number;
  held: Map<number, Envelope>;
  timer: ReturnType<typeof setTimeout> | null;
}

interface Direct {
  pc: RTCPeerConnection;
  dc: RTCDataChannel | null;
}

/** A phone, as the stage knows it. */
interface Peer {
  key: CryptoKey;
  /** Made when the phone was let in; every frame it sends afterwards must carry it. */
  token: string;
  /** A frame with the token has arrived: the phone is really there, not a recording of its hello. */
  proved: boolean;
  at: number;
}

export class Link {
  private idBytes: Uint8Array;
  private out: Direction;
  private in: Direction;
  private brokers: Mqtt[] = [];
  private direct = new Map<string, Direct>();
  private peers = new Map<string, Peer>();
  /** On a phone: the token from the stage's welcome, sent back with everything addressed to it. */
  session: string | null = null;
  /**
   * Numbering starts from the clock, not from one, so a device that starts again (a reload,
   * with the key it kept) is always ahead of everything it sent before, never mistaken for a repeat.
   */
  private base = Date.now() * 1000;
  /** Last sequence number per recipient ("*" for broadcasts). */
  private seqs = new Map<string, number>();
  private useq = this.base;
  private streams = new Map<string, Stream>();
  /** Per sender that started again: the number below which its frames are from before the restart. */
  private floors = new Map<string, number>();
  private lastU = new Map<string, number>();
  private msgId = 1;
  private parts = new Map<string, { got: (Uint8Array | undefined)[]; count: number; at: number }>();
  private done = new Set<string>();
  private closed = false;
  /** Frames are opened one at a time so decryption can never reorder them. */
  private inbox: Promise<void> = Promise.resolve();
  /** Sealing is asynchronous; frames leave in the order they were queued. */
  private sending: Promise<void> = Promise.resolve();

  private constructor(
    private keys: Keys,
    private role: Role,
    private signing: Signing,
    /** This end's id: the fingerprint of its key, new with every key pair. */
    readonly id: string,
    private h: LinkHandlers,
  ) {
    this.idBytes = utf8.encode(id);
    this.out = role === "stage" ? "s" : "r";
    this.in = role === "stage" ? "r" : "s";
  }

  static async open(secret: Uint8Array, role: Role, signing: Signing, h: LinkHandlers): Promise<Link> {
    const link = new Link(await deriveKeys(secret), role, signing, await fingerprint(signing.pub), h);
    const inbound = `${link.keys.topic}/${link.in}`;
    for (const broker of BROKERS) {
      const m = new Mqtt(
        broker,
        (topic, payload) => {
          if (topic === inbound) link.receive(payload);
        },
        () => !link.closed && h.status(),
      );
      m.subscribe(inbound);
      link.brokers.push(m);
    }
    warmDirect();
    return link;
  }

  /** How many relay brokers are connected right now. */
  get brokersUp(): number {
    return this.brokers.filter((b) => b.state === "up").length;
  }

  /** A direct channel to this end is open. */
  isDirect(peer: string): boolean {
    return this.direct.get(peer)?.dc?.readyState === "open";
  }

  // ------------------------------------------------------------------ sending

  /**
   * Queue a message for one end, or for every end holding the key (`to` null).
   * An unordered message skips the ordering buffer: only the newest one counts.
   */
  send(to: string | null, t: string, d?: unknown, unordered = false): void {
    if (this.closed) return;
    let n: number;
    if (unordered) n = ++this.useq;
    else {
      const key = to ?? "*";
      n = (this.seqs.get(key) ?? this.base) + 1;
      this.seqs.set(key, n);
    }
    const env: Omit<Envelope, "i"> = { n, t };
    if (d !== undefined) env.d = d;
    if (unordered) env.u = 1;
    if (to) env.r = to;
    if (to && this.session) env.s = this.session;
    this.sending = this.sending.then(() => this.encode(env, to)).catch(() => {});
  }

  // A frame, before sealing: flags, the sender's id, then (flag 2) a chunk header, then the body.
  private async encode(env: Omit<Envelope, "i">, to: string | null) {
    const body = utf8.encode(JSON.stringify(env));
    if (body.length > MAX_MESSAGE) return;
    const who = concat([Uint8Array.of(this.idBytes.length), this.idBytes]);
    const frames: Uint8Array[] = [];
    if (body.length <= CHUNK) frames.push(concat([Uint8Array.of(0), who, body]));
    else {
      const id = this.msgId++;
      const total = Math.ceil(body.length / CHUNK);
      for (let k = 0; k < total; k++) {
        const head = new Uint8Array(8);
        const v = new DataView(head.buffer);
        v.setUint32(0, id);
        v.setUint16(4, k);
        v.setUint16(6, total);
        frames.push(concat([Uint8Array.of(2), who, head, body.subarray(k * CHUNK, (k + 1) * CHUNK)]));
      }
    }
    for (const f of frames) this.transmit(to, await sign(this.signing.sign, await seal(this.keys, this.out, f)));
  }

  private transmit(to: string | null, bytes: Uint8Array) {
    const dc = to ? this.direct.get(to)?.dc : null;
    if (dc?.readyState === "open") {
      try {
        dc.send(bytes as unknown as ArrayBuffer);
        return;
      } catch {
        // A channel that just died: fall through to the relay.
      }
    }
    const topic = `${this.keys.topic}/${this.out}`;
    for (const b of this.brokers) b.publish(topic, bytes);
  }

  // ------------------------------------------------------------------ receiving

  private receive(bytes: Uint8Array) {
    this.inbox = this.inbox.then(() => this.decode(bytes)).catch(() => {});
  }

  private async decode(bytes: Uint8Array) {
    if (this.closed) return;
    const signed = unsigned(bytes);
    if (!signed) return;
    // A phone knows the stage's key from the QR code: anything else is dropped before it is opened.
    if (this.signing.verify && !(await verify(this.signing.verify, signed.sealed, signed.sig))) return;
    const frame = await open(this.keys, this.in, signed.sealed);
    if (!frame || frame.length < 3) return;
    const flags = frame[0];
    const idLen = frame[1];
    if (idLen < 1 || idLen > 32 || frame.length < 2 + idLen) return;
    const sender = fromUtf8.decode(frame.subarray(2, 2 + idLen));
    const rest = frame.subarray(2 + idLen);

    if (this.role === "stage") {
      const known = this.peers.get(sender);
      if (known) {
        if (!(await verify(known.key, signed.sealed, signed.sig))) return;
      } else {
        // A phone's first frame: a hello to everyone, carrying its public key, signed
        // with that key, from the id that key hashes to.
        if (flags & 2) return;
        const hello = parse(rest);
        if (!hello || hello.t !== "hello" || hello.r !== undefined) return;
        const pub = (hello.d as { pub?: unknown } | undefined)?.pub;
        const key = await importVerifier(pub);
        if (!key || (await fingerprint(pub as string)) !== sender) return;
        if (!(await verify(key, signed.sealed, signed.sig))) return;
        if (this.closed || !this.room()) return;
        this.peers.set(sender, { key, token: randomId(12), proved: false, at: Date.now() });
      }
    }

    let body: Uint8Array | null = rest;
    if (flags & 2) {
      if (rest.length < 8) return;
      const v = new DataView(rest.buffer, rest.byteOffset, rest.byteLength);
      const total = v.getUint16(6);
      const k = v.getUint16(4);
      const id = `${sender}:${v.getUint32(0)}`;
      if (total === 0 || k >= total || total * CHUNK > MAX_MESSAGE * 2 || this.done.has(id)) return;
      body = this.collect(id, k, total, rest.subarray(8));
      if (!body) return;
    }
    const env = parse(body);
    if (!env) return;
    // Addressed to another end (or to an earlier link of this end): not ours.
    if (env.r !== undefined && env.r !== this.id) return;
    if (this.role === "stage" && env.t !== "hello") {
      // Everything after the hello must carry the token of this admission: a recording does not.
      const peer = this.peers.get(sender);
      if (!peer || env.s !== peer.token) return;
      peer.proved = true;
    } else if (this.role === "stage") {
      // A hello far ahead of where this phone's numbering stood: the phone started again. Take it up
      // from here. (An old hello played back is behind, not ahead, and is dropped as a repeat.)
      const said = this.streams.get(`${sender}*`);
      if (said && env.n > said.next + RESTART) {
        this.restart(sender);
        // Nothing numbered before the restart counts any more, so frames kept from before it cannot be played back.
        this.floors.set(sender, env.n - RESTART);
      }
    }
    this.order({ ...env, i: sender });
  }

  /** Make room for one more phone: let go of hellos that were never followed up. False when every place is taken. */
  private room(): boolean {
    const now = Date.now();
    for (const [id, p] of this.peers) if (!p.proved && now - p.at > PROVE_WITHIN) this.forget(id);
    if (this.peers.size < MAX_PEERS) return true;
    // Full: the oldest phone that has not proved itself gives way, a proved one never does.
    for (const [id, p] of this.peers) {
      if (p.proved) continue;
      this.forget(id);
      return true;
    }
    return false;
  }

  /** On the stage: the token to welcome this phone with, or null when it has not been let in. */
  token(peer: string): string | null {
    return this.peers.get(peer)?.token ?? null;
  }

  private collect(id: string, k: number, total: number, data: Uint8Array): Uint8Array | null {
    const now = Date.now();
    for (const [key, p] of this.parts) if (now - p.at > 15000) this.parts.delete(key);
    let p = this.parts.get(id);
    if (!p) {
      if (this.parts.size > 16) return null;
      p = { got: new Array(total), count: 0, at: now };
      this.parts.set(id, p);
    }
    if (p.got.length !== total || p.got[k]) return null;
    p.got[k] = data.slice();
    p.count++;
    if (p.count < total) return null;
    this.parts.delete(id);
    this.done.add(id);
    if (this.done.size > 64) this.done.delete(this.done.values().next().value as string);
    return concat(p.got as Uint8Array[]);
  }

  private order(env: Envelope) {
    if (env.n < (this.floors.get(env.i) ?? 0)) return; // from before its sender started again
    if (env.u) {
      if (env.n <= (this.lastU.get(env.i) ?? 0)) return;
      this.lastU.set(env.i, env.n);
      if (this.lastU.size > 64) this.lastU.delete(this.lastU.keys().next().value as string);
      this.h.message(env);
      return;
    }
    // One stream per sender for its broadcasts, one for what it addressed to this end.
    const key = `${env.i}${env.r ? ">" : "*"}`;
    let s = this.streams.get(key);
    if (!s) {
      // A sender not heard from yet starts wherever it is now.
      s = { next: env.n, held: new Map(), timer: null };
      this.streams.set(key, s);
      if (this.streams.size > 64) {
        const [old, gone] = this.streams.entries().next().value as [string, Stream];
        if (gone.timer) clearTimeout(gone.timer);
        this.streams.delete(old);
      }
    }
    if (env.n < s.next) return; // a repeat or a replay
    if (env.n > s.next) {
      if (s.held.size < 400) s.held.set(env.n, env);
      s.timer ??= setTimeout(() => this.skip(key, env.i), GAP_WAIT);
      return;
    }
    this.flush(s, env);
  }

  private flush(s: Stream, env: Envelope) {
    this.h.message(env);
    s.next = env.n + 1;
    for (let e = s.held.get(s.next); e; e = s.held.get(s.next)) {
      s.held.delete(s.next);
      this.h.message(e);
      s.next++;
    }
    if (s.held.size === 0 && s.timer) {
      clearTimeout(s.timer);
      s.timer = null;
    }
  }

  /** The gap did not fill in time: carry on from what arrived, and say so. */
  private skip(key: string, sender: string) {
    const s = this.streams.get(key);
    if (!s || this.closed) return;
    s.timer = null;
    if (s.held.size === 0) return;
    const first = Math.min(...s.held.keys());
    const env = s.held.get(first)!;
    s.held.delete(first);
    this.h.gap(sender);
    this.flush(s, env);
  }

  // ------------------------------------------------------------------ direct (WebRTC)

  /** Offer one end a direct channel. Its answer arrives through `rtc()`. */
  async offerDirect(peer: string): Promise<void> {
    if (this.closed || typeof RTCPeerConnection === "undefined") return;
    this.dropDirect(peer);
    try {
      const pc = new RTCPeerConnection({ iceServers: ICE });
      const d: Direct = { pc, dc: null };
      this.direct.set(peer, d);
      this.watch(peer, d);
      this.bind(peer, d, pc.createDataChannel("forma", { ordered: true }));
      await pc.setLocalDescription(await pc.createOffer());
      await gathered(pc);
      if (this.direct.get(peer) !== d || !pc.localDescription) return;
      this.send(peer, "rtc", { type: "offer", sdp: pc.localDescription.sdp });
    } catch {
      // The relay keeps carrying everything.
      this.dropDirect(peer);
    }
  }

  /** An offer or answer from the other end. */
  async rtc(peer: string, data: unknown): Promise<void> {
    if (this.closed || typeof RTCPeerConnection === "undefined") return;
    const o = data as { type?: unknown; sdp?: unknown } | null;
    if (typeof o?.sdp !== "string" || o.sdp.length > 20000) return;
    try {
      if (o.type === "offer") {
        this.dropDirect(peer);
        const pc = new RTCPeerConnection({ iceServers: ICE });
        const d: Direct = { pc, dc: null };
        this.direct.set(peer, d);
        this.watch(peer, d);
        pc.ondatachannel = (e) => this.bind(peer, d, e.channel);
        await pc.setRemoteDescription({ type: "offer", sdp: o.sdp });
        await pc.setLocalDescription(await pc.createAnswer());
        await gathered(pc);
        if (this.direct.get(peer) !== d || !pc.localDescription) return;
        this.send(peer, "rtc", { type: "answer", sdp: pc.localDescription.sdp });
      } else if (o.type === "answer") {
        const d = this.direct.get(peer);
        if (d && d.pc.signalingState === "have-local-offer") await d.pc.setRemoteDescription({ type: "answer", sdp: o.sdp });
      }
    } catch {
      this.dropDirect(peer);
    }
  }

  private watch(peer: string, d: Direct) {
    d.pc.onconnectionstatechange = () => {
      const s = d.pc.connectionState;
      if ((s === "failed" || s === "closed") && this.direct.get(peer) === d) this.dropDirect(peer);
    };
  }

  private bind(peer: string, d: Direct, dc: RTCDataChannel) {
    dc.binaryType = "arraybuffer";
    dc.onopen = () => {
      if (this.direct.get(peer) !== d) return;
      d.dc = dc;
      this.h.status();
    };
    dc.onclose = () => {
      if (d.dc !== dc) return;
      d.dc = null;
      if (!this.closed) this.h.status();
    };
    dc.onmessage = (e) => {
      if (e.data instanceof ArrayBuffer) this.receive(new Uint8Array(e.data));
    };
  }

  /** Let go of everything kept for one end: its key, its place in the streams, its direct channel. */
  forget(peer: string) {
    this.peers.delete(peer);
    this.floors.delete(peer);
    this.restart(peer);
  }

  /** Forget where one end's numbering stood, and its direct channel: it begins again. */
  private restart(peer: string) {
    this.lastU.delete(peer);
    for (const key of [`${peer}>`, `${peer}*`]) {
      const s = this.streams.get(key);
      if (s?.timer) clearTimeout(s.timer);
      this.streams.delete(key);
    }
    for (const key of this.parts.keys()) if (key.startsWith(`${peer}:`)) this.parts.delete(key);
    this.dropDirect(peer);
  }

  dropDirect(peer: string) {
    const d = this.direct.get(peer);
    if (!d) return;
    this.direct.delete(peer);
    const had = d.dc !== null;
    d.dc = null;
    try {
      d.pc.close();
    } catch {
      // already gone
    }
    if (had && !this.closed) this.h.status();
  }

  close() {
    if (this.closed) return;
    this.closed = true;
    for (const peer of [...this.direct.keys()]) this.dropDirect(peer);
    for (const b of this.brokers) b.close();
    this.brokers = [];
    for (const s of this.streams.values()) if (s.timer) clearTimeout(s.timer);
  }
}

/** The message in a frame's body, or null when it is not one. */
function parse(body: Uint8Array): Omit<Envelope, "i"> | null {
  let env: Omit<Envelope, "i">;
  try {
    env = JSON.parse(fromUtf8.decode(body)) as Omit<Envelope, "i">;
  } catch {
    return null;
  }
  if (typeof env !== "object" || env === null || typeof env.t !== "string" || env.t.length > 16) return null;
  if (!Number.isSafeInteger(env.n) || env.n < 1) return null;
  if (env.r !== undefined && (typeof env.r !== "string" || env.r.length > 32)) return null;
  if (env.s !== undefined && (typeof env.s !== "string" || env.s.length > 32)) return null;
  return env;
}

let warm = false;

/**
 * The first WebRTC connection in a page can hold the main thread for a second or more while
 * the browser starts its network stack. Pay that once, now, while the relay is still
 * connecting, rather than in the middle of a handshake or a lesson.
 */
function warmDirect() {
  if (warm || typeof RTCPeerConnection === "undefined") return;
  warm = true;
  try {
    new RTCPeerConnection({ iceServers: ICE }).close();
  } catch {
    // No direct channel in this browser: the relay carries everything.
  }
}

/** Wait for ICE gathering to finish (one offer, one answer, no trickle), at most 2.5 s. */
function gathered(pc: RTCPeerConnection): Promise<void> {
  if (pc.iceGatheringState === "complete") return Promise.resolve();
  return new Promise((resolve) => {
    const t = setTimeout(resolve, 2500);
    pc.addEventListener("icegatheringstatechange", () => {
      if (pc.iceGatheringState === "complete") {
        clearTimeout(t);
        resolve();
      }
    });
  });
}
