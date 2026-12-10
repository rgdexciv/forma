// Classroom rooms. An instructor freezes a scene and broadcasts it; students
// fork it, work alone, and submit back for comparison. Messages travel over
// Supabase Realtime when the project is configured, and over a
// BroadcastChannel (same browser, other tabs) when it is not, so the whole
// flow works with no backend.

import type { RealtimeChannel, SupabaseClient } from "@supabase/supabase-js";
import type { Scene } from "./scene";

export type RoomMessage =
  | { type: "hello"; from: string; name: string }
  | { type: "freeze"; from: string; scene: Scene; prompt: string }
  | { type: "submit"; from: string; name: string; scene: Scene }
  | { type: "poll"; from: string; question: string; options: string[] }
  | { type: "vote"; from: string; option: number }
  | { type: "reveal"; from: string };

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

export function joinRoom(id: string, onMessage: (m: RoomMessage) => void): Room {
  const sb = supabase();
  if (sb) {
    let channel: RealtimeChannel | null = null;
    const queue: RoomMessage[] = [];
    void sb.then((c) => {
      channel = c.channel(`room:${id}`, { config: { broadcast: { self: false } } });
      channel.on("broadcast", { event: "msg" }, ({ payload }) => onMessage(payload as RoomMessage));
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
  bc.onmessage = (e) => onMessage(e.data as RoomMessage);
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
    const { data, error } = await c.from("scenes").insert({ room, title: scene.title, graph: scene }).select("id").single();
    return error ? null : (data.id as string);
  } catch {
    return null;
  }
}

export async function fetchScene(id: string): Promise<unknown | null> {
  const sb = supabase();
  if (!sb) return null;
  try {
    const c = await sb;
    const { data, error } = await c.from("scenes").select("graph").eq("id", id).single();
    return error ? null : data.graph;
  } catch {
    return null;
  }
}
