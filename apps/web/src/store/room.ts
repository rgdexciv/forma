// Classroom rooms. An instructor freezes a scene and broadcasts it; students
// fork it, work alone, and submit back for comparison. Messages travel over
// Supabase Realtime when the project is configured, and over a
// BroadcastChannel (same browser, other tabs) when it is not, so the whole
// flow works with no backend.

import type { RealtimeChannel, SupabaseClient } from "@supabase/supabase-js";
import type { Scene } from "./scene";
import { b64url, unb64url } from "./share";

/** Sent by the instructor only, and signed so nobody else in the room can forge them. */
export type HostMessage =
  | { type: "freeze"; from: string; seq: number; sig: string; scene: Scene; prompt: string }
  | { type: "poll"; from: string; seq: number; sig: string; question: string; options: string[] }
  | { type: "reveal"; from: string; seq: number; sig: string };

export type RoomMessage =
  | HostMessage
  | { type: "hello"; from: string }
  | { type: "submit"; from: string; name: string; scene: Scene }
  | { type: "vote"; from: string; option: number };

const CURVE = { name: "ECDSA", namedCurve: "P-256" } as const;
const SIGNING = { name: "ECDSA", hash: "SHA-256" } as const;

/** A fresh signing key for a room. Null where WebCrypto is unavailable (a page not served securely). */
export async function makeHostKeys(): Promise<{ sign: CryptoKey; pub: string } | null> {
  try {
    const pair = await crypto.subtle.generateKey(CURVE, false, ["sign", "verify"]);
    const raw = new Uint8Array(await crypto.subtle.exportKey("raw", pair.publicKey));
    return { sign: pair.privateKey, pub: b64url(raw) };
  } catch {
    return null;
  }
}

export async function importHostKey(pub: string): Promise<CryptoKey | null> {
  try {
    return await crypto.subtle.importKey("raw", unb64url(pub) as BufferSource, CURVE, false, ["verify"]);
  } catch {
    return null;
  }
}

/** The bytes that are signed: the room, the kind, the sequence number and the content. */
function signedBytes(roomId: string, m: HostMessage): BufferSource {
  const parts: unknown[] = [roomId, m.type, m.seq];
  if (m.type === "freeze") parts.push(m.prompt, m.scene);
  if (m.type === "poll") parts.push(m.question, m.options);
  return new TextEncoder().encode(JSON.stringify(parts)) as BufferSource;
}

export async function signHost(key: CryptoKey, roomId: string, m: HostMessage): Promise<string> {
  return b64url(new Uint8Array(await crypto.subtle.sign(SIGNING, key, signedBytes(roomId, m))));
}

export async function verifyHost(key: CryptoKey, roomId: string, m: HostMessage): Promise<boolean> {
  try {
    return await crypto.subtle.verify(SIGNING, key, unb64url(m.sig) as BufferSource, signedBytes(roomId, m));
  } catch {
    return false;
  }
}

/** An identifier nobody can guess. */
export function secureId(): string {
  try {
    return crypto.randomUUID().replace(/-/g, "");
  } catch {
    const b = new Uint8Array(16);
    crypto.getRandomValues(b);
    return Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
  }
}

export interface Room {
  id: string;
  backend: "supabase" | "local";
  send(msg: RoomMessage): void;
  close(): void;
}

const URL_ = process.env.NEXT_PUBLIC_SUPABASE_URL;
const KEY = process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY;

export const supabaseConfigured = !!(URL_ && KEY);

let client: Promise<SupabaseClient> | null = null;

export function supabase(): Promise<SupabaseClient> | null {
  if (!supabaseConfigured) return null;
  if (!client) {
    client = import("@supabase/supabase-js").then(async ({ createClient }) => {
      const c = createClient(URL_!, KEY!, { auth: { persistSession: true } });
      // Anonymous session so row-level security has an author to check.
      const { data } = await c.auth.getSession();
      if (!data.session) await c.auth.signInAnonymously().catch(() => {});
      return c;
    });
  }
  return client;
}

export function joinRoom(id: string, onMessage: (m: unknown) => void): Room {
  const sb = supabase();
  if (sb) {
    let channel: RealtimeChannel | null = null;
    const queue: RoomMessage[] = [];
    void sb.then((c) => {
      channel = c.channel(`room:${id}`, { config: { broadcast: { self: false } } });
      channel.on("broadcast", { event: "msg" }, ({ payload }) => onMessage(payload));
      channel.subscribe((status) => {
        if (status === "SUBSCRIBED") for (const m of queue.splice(0)) void channel!.send({ type: "broadcast", event: "msg", payload: m });
      });
    });
    return {
      id,
      backend: "supabase",
      send(msg) {
        if (channel?.state === "joined") void channel.send({ type: "broadcast", event: "msg", payload: msg });
        else queue.push(msg);
      },
      close() {
        void channel?.unsubscribe();
      },
    };
  }
  const bc = new BroadcastChannel(`forma-room-${id}`);
  bc.onmessage = (e) => onMessage(e.data);
  return {
    id,
    backend: "local",
    send: (msg) => bc.postMessage(msg),
    close: () => bc.close(),
  };
}

/** Store a frozen scene in Postgres so the link stays short. Null without Supabase. */
export async function publishScene(scene: Scene, room: string): Promise<string | null> {
  const sb = supabase();
  if (!sb) return null;
  try {
    const c = await sb;
    // The id is made here: the table cannot be read back by anyone but its author.
    const id = crypto.randomUUID();
    const { error } = await c.from("scenes").insert({ id, room, title: scene.title.slice(0, 200), graph: scene });
    return error ? null : id;
  } catch {
    return null;
  }
}

/** Fetch one scene by the id in a link. The database returns that scene's graph and nothing else. */
export async function fetchScene(id: string): Promise<unknown | null> {
  const sb = supabase();
  if (!sb) return null;
  try {
    const c = await sb;
    const { data, error } = await c.rpc("get_scene", { p_id: id });
    return error ? null : data;
  } catch {
    return null;
  }
}
