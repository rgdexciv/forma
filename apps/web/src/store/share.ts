// Share links. A scene is deflated and carried in the URL fragment, so a
// frozen scene can be handed to a class with no server at all. Opening the
// link makes an independent copy.

import { normalizeScene, uid, type Scene } from "./scene";

const b64url = (bytes: Uint8Array) => {
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
};

const unb64url = (s: string) => {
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

export async function decodeScene(data: string): Promise<Scene | null> {
  try {
    const body = unb64url(data.slice(1));
    const raw = data[0] === "z" ? await pipe(body, new DecompressionStream("deflate-raw")) : body;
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
}

export function readLink(): LinkParams {
  const p = new URLSearchParams(location.hash.replace(/^#/, ""));
  return { fork: p.get("fork") ?? undefined, room: p.get("room") ?? undefined, scene: p.get("scene") ?? undefined, prompt: p.get("prompt") ?? undefined };
}

export function buildLink(params: LinkParams): string {
  const p = new URLSearchParams();
  if (params.room) p.set("room", params.room);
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
