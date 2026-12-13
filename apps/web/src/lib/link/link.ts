// The remote's wire: an encrypted, ordered message stream between the big screen and each
// phone, that works from any network.
//
// Carriers, best first:
//   direct  a WebRTC data channel, one per phone, when the two networks allow it
//   relay   two public MQTT brokers at once; either can go down without dropping the link
//
// Every frame is sealed (seal.ts) before it leaves, so the brokers see only ciphertext.
// Messages carry a sequence number per stream: the receiver drops repeats (the relay delivers
// each frame twice, once per broker), holds early arrivals until the gap fills, and reports a
// gap it cannot fill.
//
// A message for one end carries that end's link id (`r`). Link ids are new every time a link
// opens, so frames recorded from an earlier link are addressed to nobody.
//
// The stage signs every frame it sends and phones drop any frame it did not sign
// (see seal.ts), so only the stage can speak as the stage.

import { concat, fromUtf8, randomId, utf8 } from "./bytes";
import { Mqtt } from "./mqtt";
import { type Direction, type Keys, deriveKeys, open, seal, sign, verify } from "./seal";

export const BROKERS = ["wss://broker.emqx.io:8084/mqtt", "wss://broker.hivemq.com:8884/mqtt"];
const ICE: RTCIceServer[] = [{ urls: ["stun:stun.l.google.com:19302", "stun:stun.cloudflare.com:3478"] }];

const CHUNK = 48 * 1024;
const MAX_MESSAGE = 1024 * 1024;
const GAP_WAIT = 1500;

export type Role = "stage" | "remote";

export interface Envelope {
  /** Sender link id. */
  i: string;
  /** Sequence number in its stream, or in the unordered counter when `u` is set. */
  n: number;
  /** Message type. */
  t: string;
  d?: unknown;
  u?: 1;
  /** Recipient link id; absent on a broadcast (a phone saying hello). */
  r?: string;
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

/** The stage's signing key, or the public key a phone checks the stage's frames with. */
export type Signing = { sign: CryptoKey } | { verify: CryptoKey };

export class Link {
  /** This end's id; a new one for every link, so replays of older links never match. */
  readonly id = randomId(9);
  private out: Direction;
  private in: Direction;
  private brokers: Mqtt[] = [];
  private direct = new Map<string, Direct>();
  /** Next sequence number per recipient ("*" for broadcasts). */
  private seqs = new Map<string, number>();
  private useq = 0;
  private streams = new Map<string, Stream>();
  private lastU = new Map<string, number>();
  private msgId = 1;
  private parts = new Map<number, { got: (Uint8Array | undefined)[]; count: number; at: number }>();
  private done = new Set<number>();
  private closed = false;
  /** Frames are opened one at a time so decryption can never reorder them. */
  private inbox: Promise<void> = Promise.resolve();
  /** Sealing is asynchronous; frames leave in the order they were queued. */
  private sending: Promise<void> = Promise.resolve();

  private constructor(
    private keys: Keys,
    role: Role,
    private signing: Signing,
    private h: LinkHandlers,
  ) {
    this.out = role === "stage" ? "s" : "r";
    this.in = role === "stage" ? "r" : "s";
  }

  /** The stage opens with its signing key; a phone with the stage's public key. */
  static async open(secret: Uint8Array, signing: Signing, h: LinkHandlers): Promise<Link> {
    const link = new Link(await deriveKeys(secret), "sign" in signing ? "stage" : "remote", signing, h);
    const inbound = `${link.keys.topic}/${link.in}`;
    for (const url of BROKERS) {
      const m = new Mqtt(
        url,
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

  /** Queue a message for one end, or for every end holding the key (`to` null). */
  send(to: string | null, t: string, d?: unknown, unordered = false): void {
    if (this.closed) return;
    let n: number;
    if (unordered) n = ++this.useq;
    else {
      const key = to ?? "*";
      n = (this.seqs.get(key) ?? 0) + 1;
      this.seqs.set(key, n);
    }
    const env: Envelope = { i: this.id, n, t };
    if (d !== undefined) env.d = d;
    if (unordered) env.u = 1;
    if (to) env.r = to;
    this.sending = this.sending.then(() => this.encode(env, to)).catch(() => {});
  }

  private async encode(env: Envelope, to: string | null) {
    const body = utf8.encode(JSON.stringify(env));
    const frames: Uint8Array[] = [];
    if (body.length <= CHUNK) frames.push(concat([Uint8Array.of(0), body]));
    else {
      if (body.length > MAX_MESSAGE) return;
      const id = this.msgId++;
      const total = Math.ceil(body.length / CHUNK);
      for (let k = 0; k < total; k++) {
        const head = new Uint8Array(9);
        const v = new DataView(head.buffer);
        head[0] = 2;
        v.setUint32(1, id);
        v.setUint16(5, k);
        v.setUint16(7, total);
        frames.push(concat([head, body.subarray(k * CHUNK, (k + 1) * CHUNK)]));
      }
    }
    for (const f of frames) {
      const sealed = await seal(this.keys, this.out, f);
      this.transmit(to, "sign" in this.signing ? await sign(this.signing.sign, sealed) : sealed);
    }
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
    const sealed = "verify" in this.signing ? await verify(this.signing.verify, bytes) : bytes;
    if (!sealed) return;
    const frame = await open(this.keys, this.in, sealed);
    if (!frame || frame.length < 1) return;
    let body: Uint8Array | null;
    if (frame[0] & 2) {
      if (frame.length < 9) return;
      const v = new DataView(frame.buffer, frame.byteOffset, frame.byteLength);
      const id = v.getUint32(1);
      const k = v.getUint16(5);
      const total = v.getUint16(7);
      if (total === 0 || k >= total || total * CHUNK > MAX_MESSAGE * 2 || this.done.has(id)) return;
      body = this.collect(id, k, total, frame.subarray(9));
      if (!body) return;
    } else body = frame.subarray(1);
    let env: Envelope;
    try {
      env = JSON.parse(fromUtf8.decode(body)) as Envelope;
    } catch {
      return;
    }
    if (typeof env !== "object" || env === null || typeof env.i !== "string" || env.i.length > 32 || typeof env.t !== "string" || env.t.length > 16) return;
    if (!Number.isSafeInteger(env.n) || env.n < 1) return;
    // Addressed to another end (or to an earlier link of this end): not ours.
    if (env.r !== undefined && env.r !== this.id) return;
    this.order(env);
  }

  private collect(id: number, k: number, total: number, data: Uint8Array): Uint8Array | null {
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
    if (this.done.size > 64) this.done.delete(this.done.values().next().value as number);
    return concat(p.got as Uint8Array[]);
  }

  private order(env: Envelope) {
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
