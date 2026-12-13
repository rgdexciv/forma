// End-to-end encryption for the remote. The relay is a public broker, so it only ever carries
// sealed bytes: AES-GCM with a key derived from a secret that travels in the QR code's URL
// fragment (which a browser never sends to any server). The relay topic is derived from the
// same secret with a different label, so it reveals nothing about the key.

import { toBase64Url, utf8 } from "./bytes";

/** "r": remote to stage. "s": stage to remote. */
export type Direction = "r" | "s";

export interface Keys {
  key: CryptoKey;
  /** Relay topic shared by both directions; each direction appends its own suffix. */
  topic: string;
}

const SALT = utf8.encode("forma/remote/v1");

async function hkdf(secret: Uint8Array, info: string, bits: number): Promise<ArrayBuffer> {
  const base = await crypto.subtle.importKey("raw", secret as BufferSource, "HKDF", false, ["deriveBits"]);
  return crypto.subtle.deriveBits({ name: "HKDF", hash: "SHA-256", salt: SALT, info: utf8.encode(info) }, base, bits);
}

export async function deriveKeys(secret: Uint8Array): Promise<Keys> {
  if (secret.length < 16) throw new Error("secret too short");
  const raw = await hkdf(secret, "seal", 256);
  const key = await crypto.subtle.importKey("raw", raw, { name: "AES-GCM" }, false, ["encrypt", "decrypt"]);
  const id = toBase64Url(new Uint8Array(await hkdf(secret, "topic", 96)));
  return { key, topic: `forma/v1/${id}` };
}

// The direction is bound into every frame, so a frame cannot be bounced back to its sender.
const aad = (dir: Direction) => utf8.encode(`forma/remote/v1/${dir}`);

/** iv (12 bytes) followed by the ciphertext and its tag. */
export async function seal(keys: Keys, dir: Direction, plain: Uint8Array): Promise<Uint8Array> {
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const ct = new Uint8Array(await crypto.subtle.encrypt({ name: "AES-GCM", iv, additionalData: aad(dir) }, keys.key, plain as BufferSource));
  const out = new Uint8Array(12 + ct.length);
  out.set(iv, 0);
  out.set(ct, 12);
  return out;
}

/** Null for anything that was not sealed with this key for this direction. */
export async function open(keys: Keys, dir: Direction, bytes: Uint8Array): Promise<Uint8Array | null> {
  if (bytes.length < 12 + 16) return null;
  try {
    const plain = await crypto.subtle.decrypt({ name: "AES-GCM", iv: bytes.subarray(0, 12) as BufferSource, additionalData: aad(dir) }, keys.key, bytes.subarray(12) as BufferSource);
    return new Uint8Array(plain);
  } catch {
    return null;
  }
}
