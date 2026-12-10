// Local-first storage. Workspaces live in IndexedDB so a first visit needs no
// account and no network. Everything degrades to "not saved" if the browser
// refuses storage (private windows, blocked site data).

import { normalizeScene, type Scene } from "./scene";

const DB = "forma";
const STORE = "workspaces";

export interface WorkspaceMeta {
  id: string;
  title: string;
  updated: number;
  mode: string;
}

function open(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB, 1);
    req.onupgradeneeded = () => {
      req.result.createObjectStore(STORE, { keyPath: "id" });
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

async function tx<T>(mode: IDBTransactionMode, run: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const db = await open();
  return new Promise<T>((resolve, reject) => {
    const req = run(db.transaction(STORE, mode).objectStore(STORE));
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  }).finally(() => db.close());
}

export async function saveWorkspace(scene: Scene): Promise<boolean> {
  try {
    await tx("readwrite", (s) => s.put({ id: scene.id, title: scene.title, updated: Date.now(), mode: scene.mode, scene }));
    try {
      localStorage.setItem("forma-last", scene.id);
    } catch {}
    return true;
  } catch {
    return false;
  }
}

export async function loadWorkspace(id: string): Promise<Scene | null> {
  try {
    const row = await tx<{ scene: unknown } | undefined>("readonly", (s) => s.get(id));
    return row ? normalizeScene(row.scene) : null;
  } catch {
    return null;
  }
}

export async function listWorkspaces(): Promise<WorkspaceMeta[]> {
  try {
    const rows = await tx<WorkspaceMeta[]>("readonly", (s) => s.getAll());
    return rows.map(({ id, title, updated, mode }) => ({ id, title, updated, mode })).sort((a, b) => b.updated - a.updated);
  } catch {
    return [];
  }
}

export async function deleteWorkspace(id: string): Promise<void> {
  try {
    await tx("readwrite", (s) => s.delete(id));
  } catch {}
}

export function lastWorkspaceId(): string | null {
  try {
    return localStorage.getItem("forma-last");
  } catch {
    return null;
  }
}
