// End-to-end encryption for the remote. The relay is a public broker, so it only ever carries
// sealed bytes: AES-GCM with a key derived from a secret that travels in the QR code's URL
// fragment (which a browser never sends to any server). The relay topic is derived from the
// same secret with a different label, so it reveals nothing about the key.

import { fromBase64Url, toBase64Url, utf8 } from "./bytes";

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

// Every device holds the shared key, so each one also signs what it says, with a
// private key only it holds. The stage's public half travels in the QR code; a
// phone sends its own in its first hello. A phone that scanned the code can take
// part, but cannot pose as the stage or as another phone.

const ECDSA = { name: "ECDSA", hash: "SHA-256" } as const;
const P256 = { name: "ECDSA", namedCurve: "P-256" } as const;
/** A P-256 signature from WebCrypto: r and s, 32 bytes each. */
const SIG = 64;
/** An uncompressed P-256 point, 65 bytes, in base64url. */
export const PUB = /^[A-Za-z0-9_-]{87}$/;

/** A device's signing key and the public half others check it with. */
export interface Signer {
  sign: CryptoKey;
  pub: string;
}

/** A fresh key pair. The private key cannot be exported; it lives and dies with this page. */
export async function newSigner(): Promise<Signer> {
  const pair = await crypto.subtle.generateKey(P256, false, ["sign", "verify"]);
  return { sign: pair.privateKey, pub: toBase64Url(new Uint8Array(await crypto.subtle.exportKey("raw", pair.publicKey))) };
}

/**
 * A device's name on the link: a short hash of its public key. An id cannot be claimed
 * without the private key that goes with it, so nobody can take another device's.
 */
export async function fingerprint(pub: string): Promise<string> {
  const hash = await crypto.subtle.digest("SHA-256", fromBase64Url(pub) as BufferSource);
  return toBase64Url(new Uint8Array(hash).subarray(0, 12));
}

/** The key that checks a device's signatures, or null when `pub` is not a public key. */
export async function importVerifier(pub: unknown): Promise<CryptoKey | null> {
  if (typeof pub !== "string" || !PUB.test(pub)) return null;
  try {
    return await crypto.subtle.importKey("raw", fromBase64Url(pub) as BufferSource, P256, false, ["verify"]);
  } catch {
    return null;
  }
}

/** The sealed frame followed by its signature. */
export async function sign(key: CryptoKey, sealed: Uint8Array): Promise<Uint8Array> {
  const sig = new Uint8Array(await crypto.subtle.sign(ECDSA, key, sealed as BufferSource));
  const out = new Uint8Array(sealed.length + sig.length);
  out.set(sealed, 0);
  out.set(sig, sealed.length);
  return out;
}

/** Split a signed frame into the sealed part and its signature; null when it is too short to be one. */
export function unsigned(bytes: Uint8Array): { sealed: Uint8Array; sig: Uint8Array } | null {
  if (bytes.length < SIG + 12 + 16) return null;
  return { sealed: bytes.subarray(0, bytes.length - SIG), sig: bytes.subarray(bytes.length - SIG) };
}

/** True when `key`'s owner signed this sealed frame. */
export async function verify(key: CryptoKey, sealed: Uint8Array, sig: Uint8Array): Promise<boolean> {
  try {
    return await crypto.subtle.verify(ECDSA, key, sig as BufferSource, sealed as BufferSource);
  } catch {
    return false;
  }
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
