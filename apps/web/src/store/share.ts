// Share links. A scene is deflated and carried in the URL fragment, so a
// frozen scene can be handed to a class with no server at all. Opening the
// link makes an independent copy.

import { normalizeScene, uid, type Scene } from "./scene";

export const b64url = (bytes: Uint8Array) => {
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
};

export const unb64url = (s: string) => {
  const bin = atob(s.replace(/-/g, "+").replace(/_/g, "/"));
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
};

async function pipe(bytes: Uint8Array, stream: CompressionStream | DecompressionStream): Promise<Uint8Array> {
  const writer = stream.writable.getWriter();
  void writer.write(bytes as BufferSource);
  void writer.close();
  return new Uint8Array(await new Response(stream.readable).arrayBuffer());
}

export async function encodeScene(scene: Scene): Promise<string> {
  const raw = new TextEncoder().encode(JSON.stringify(scene));
  if (typeof CompressionStream === "undefined") return "j" + b64url(raw);
  return "z" + b64url(await pipe(raw, new CompressionStream("deflate-raw")));
}

/** Largest scene accepted from a link, before and after inflation. */
const MAX_ENCODED = 700_000;
const MAX_BYTES = 512 * 1024;

/** Inflate with a ceiling: a tiny payload must not be able to expand without limit. */
async function inflate(bytes: Uint8Array): Promise<Uint8Array | null> {
  const stream = new DecompressionStream("deflate-raw");
  const writer = stream.writable.getWriter();
  void writer.write(bytes as BufferSource).catch(() => {});
  void writer.close().catch(() => {});
  const reader = stream.readable.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    total += value.byteLength;
    if (total > MAX_BYTES) {
      await reader.cancel().catch(() => {});
      return null;
    }
    chunks.push(value);
  }
  const out = new Uint8Array(total);
  let at = 0;
  for (const c of chunks) {
    out.set(c, at);
    at += c.byteLength;
  }
  return out;
}

export async function decodeScene(data: string): Promise<Scene | null> {
  try {
    if (data.length < 2 || data.length > MAX_ENCODED) return null;
    const body = unb64url(data.slice(1));
    const raw = data[0] === "z" ? await inflate(body) : data[0] === "j" && body.byteLength <= MAX_BYTES ? body : null;
    if (!raw) return null;
    return normalizeScene(JSON.parse(new TextDecoder().decode(raw)));
  } catch {
    return null;
  }
}

export interface LinkParams {
  fork?: string;
  room?: string;
  scene?: string;
  /** The task the instructor set. */
  prompt?: string;
  /** The instructor's public key: students act only on messages it signed. */
  hk?: string;
  /** Messages older than this are ignored. */
  since?: number;
}

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

/** Read the link's parameters, keeping only values of the expected shape. */
export function readLink(): LinkParams {
  const p = new URLSearchParams(location.hash.replace(/^#/, ""));
  const pick = (name: string, ok: RegExp) => {
    const v = p.get(name);
    return v && ok.test(v) ? v : undefined;
  };
  const since = Number(p.get("since"));
  return {
    fork: pick("fork", /^[zj][A-Za-z0-9_-]{1,700000}$/),
    room: pick("room", /^[A-Za-z0-9]{6,64}$/),
    scene: pick("scene", UUID),
    hk: pick("hk", /^[A-Za-z0-9_-]{80,100}$/),
    prompt: p.get("prompt")?.slice(0, 300) || undefined,
    since: Number.isSafeInteger(since) && since > 0 ? since : undefined,
  };
}

export function buildLink(params: LinkParams): string {
  const p = new URLSearchParams();
  if (params.room) p.set("room", params.room);
  if (params.hk) p.set("hk", params.hk);
  if (params.since) p.set("since", String(params.since));
  if (params.scene) p.set("scene", params.scene);
  if (params.prompt) p.set("prompt", params.prompt);
  if (params.fork) p.set("fork", params.fork);
  return `${location.origin}${location.pathname}#${p.toString()}`;
}

export function clearLink() {
  history.replaceState(null, "", location.pathname + location.search);
}

/** A forked copy: same content, its own identity. */
export function forkScene(scene: Scene, title?: string): Scene {
  return { ...structuredClone(scene), id: uid(), title: title ?? scene.title };
}
