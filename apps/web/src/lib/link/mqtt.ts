// A small MQTT 3.1.1 client over secure WebSocket: QoS 0 publish and subscribe, keepalive and
// automatic reconnection. That is all the remote needs, and it keeps a general-purpose MQTT
// library (and its Node polyfills) out of the bundle.

import { concat, fromUtf8, randomId, utf8 } from "./bytes";

const CONNECT = 1;
const CONNACK = 2;
const PUBLISH = 3;
const SUBSCRIBE = 8;
const PINGREQ = 12;
const DISCONNECT = 14;

const KEEPALIVE = 30; // seconds
/** Larger packets are refused locally; the link chunks well below this. */
const MAX_PACKET = 256 * 1024;

function varint(n: number): Uint8Array {
  const out: number[] = [];
  do {
    let b = n % 128;
    n = Math.floor(n / 128);
    if (n > 0) b |= 128;
    out.push(b);
  } while (n > 0);
  return Uint8Array.from(out);
}

function str(s: string): Uint8Array {
  const b = utf8.encode(s);
  return concat([Uint8Array.of(b.length >> 8, b.length & 255), b]);
}

function packet(type: number, flags: number, body: Uint8Array): Uint8Array {
  return concat([Uint8Array.of((type << 4) | flags), varint(body.length), body]);
}

export type MqttState = "connecting" | "up" | "down";

/** A broker to connect to. Some public brokers ask every client for the same open name and password. */
export interface Broker {
  url: string;
  user?: string;
  pass?: string;
}

export class Mqtt {
  private ws: WebSocket | null = null;
  private topics = new Set<string>();
  private pid = 1;
  private buf: Uint8Array = new Uint8Array(0);
  private ping: ReturnType<typeof setInterval> | null = null;
  private retry: ReturnType<typeof setTimeout> | null = null;
  private attempt = 0;
  private closed = false;
  private lastIn = 0;
  state: MqttState = "connecting";

  constructor(
    private broker: Broker,
    private onMessage: (topic: string, payload: Uint8Array) => void,
    private onState: (s: MqttState) => void = () => {},
  ) {
    this.open();
  }

  private open() {
    if (this.closed) return;
    this.setState("connecting");
    let ws: WebSocket;
    try {
      ws = new WebSocket(this.broker.url, ["mqtt"]);
    } catch {
      this.scheduleRetry();
      return;
    }
    ws.binaryType = "arraybuffer";
    this.ws = ws;
    this.buf = new Uint8Array(0);
    ws.onopen = () => {
      // Clean session; a fresh client id every time; a name and password where the broker asks for them.
      const { user, pass } = this.broker;
      const flags = 0x02 | (user !== undefined ? 0x80 : 0) | (pass !== undefined ? 0x40 : 0);
      const who = [str(`forma-${randomId(9)}`), ...(user !== undefined ? [str(user)] : []), ...(pass !== undefined ? [str(pass)] : [])];
      const body = concat([str("MQTT"), Uint8Array.of(4, flags, KEEPALIVE >> 8, KEEPALIVE & 255), ...who]);
      ws.send(packet(CONNECT, 0, body) as unknown as ArrayBuffer);
    };
    ws.onmessage = (e) => {
      if (!(e.data instanceof ArrayBuffer)) return;
      this.lastIn = Date.now();
      this.buf = concat([this.buf, new Uint8Array(e.data)]);
      this.drain();
    };
    ws.onclose = () => this.lost(ws);
    ws.onerror = () => ws.close();
  }

  private lost(ws: WebSocket) {
    if (this.ws !== ws) return;
    this.ws = null;
    if (this.ping) clearInterval(this.ping);
    this.ping = null;
    this.setState("down");
    this.scheduleRetry();
  }

  private scheduleRetry() {
    if (this.closed || this.retry) return;
    const wait = Math.min(500 * 2 ** this.attempt++, 8000) * (0.75 + Math.random() * 0.5);
    this.retry = setTimeout(() => {
      this.retry = null;
      this.open();
    }, wait);
  }

  private setState(s: MqttState) {
    if (this.state === s) return;
    this.state = s;
    this.onState(s);
  }

  /** Split the byte stream into packets: a WebSocket frame may hold part of one, or several. */
  private drain() {
    for (;;) {
      const b = this.buf;
      if (b.length < 2) return;
      let len = 0;
      let mul = 1;
      let i = 1;
      for (;;) {
        if (i >= b.length) return;
        const c = b[i++];
        len += (c & 127) * mul;
        if ((c & 128) === 0) break;
        mul *= 128;
        if (i > 4) {
          this.ws?.close();
          return;
        }
      }
      if (len > MAX_PACKET * 4) {
        this.ws?.close();
        return;
      }
      if (b.length < i + len) return;
      this.handle(b[0], b.subarray(i, i + len));
      this.buf = b.subarray(i + len);
    }
  }

  private handle(head: number, body: Uint8Array) {
    const type = head >> 4;
    if (type === CONNACK) {
      if (body[1] !== 0) {
        this.ws?.close();
        return;
      }
      this.attempt = 0;
      this.setState("up");
      for (const t of this.topics) this.sendSubscribe(t);
      this.ping = setInterval(() => {
        if (Date.now() - this.lastIn > KEEPALIVE * 1500) this.ws?.close();
        else this.send(packet(PINGREQ, 0, new Uint8Array(0)));
      }, (KEEPALIVE * 1000) / 2);
    } else if (type === PUBLISH) {
      const qos = (head >> 1) & 3;
      // QoS 0 carries no packet identifier; anything else is not something we asked for.
      if (qos !== 0 || body.length < 2) return;
      const tl = (body[0] << 8) | body[1];
      const topic = fromUtf8.decode(body.subarray(2, 2 + tl));
      this.onMessage(topic, body.slice(2 + tl));
    }
    // SUBACK and PINGRESP need no action.
  }

  private send(bytes: Uint8Array): boolean {
    const ws = this.ws;
    if (!ws || ws.readyState !== WebSocket.OPEN) return false;
    ws.send(bytes as unknown as ArrayBuffer);
    return true;
  }

  private nextId(): Uint8Array {
    this.pid = (this.pid % 65535) + 1;
    return Uint8Array.of(this.pid >> 8, this.pid & 255);
  }

  private sendSubscribe(topic: string) {
    this.send(packet(SUBSCRIBE, 2, concat([this.nextId(), str(topic), Uint8Array.of(0)])));
  }

  subscribe(topic: string) {
    if (this.topics.has(topic)) return;
    this.topics.add(topic);
    if (this.state === "up") this.sendSubscribe(topic);
  }

  /** Fire and forget (QoS 0). False when the broker is not reachable right now. */
  publish(topic: string, payload: Uint8Array): boolean {
    if (this.state !== "up") return false;
    const body = concat([str(topic), payload]);
    if (body.length > MAX_PACKET) return false;
    return this.send(packet(PUBLISH, 0, body));
  }

  close() {
    this.closed = true;
    if (this.retry) clearTimeout(this.retry);
    if (this.ping) clearInterval(this.ping);
    const ws = this.ws;
    this.ws = null;
    if (ws) {
      if (ws.readyState === WebSocket.OPEN) ws.send(packet(DISCONNECT, 0, new Uint8Array(0)) as unknown as ArrayBuffer);
      ws.close();
    }
    this.setState("down");
  }
}
