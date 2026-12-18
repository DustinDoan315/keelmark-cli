/**
 * Keelmark licence keys, checked offline.
 *
 * A key is `KM1.<payload>.<signature>`: base64url JSON, then a base64url Ed25519 signature
 * over the bytes `KM1.<payload>`. The website's payment webhook signs keys with the private
 * key (a Cloudflare secret); the CLI and Mac app verify them with the public key shipped in
 * the code. Nothing phones home. Uses WebCrypto only, so it runs in Node 22, Bun and Workers.
 */
import { LICENCE_PUBLIC_KEY } from './public-key.js';

export { LICENCE_PUBLIC_KEY };

export const PREFIX = 'KM1';

export type Plan = 'pro' | 'agency';

export interface LicencePayload {
  v: 1;
  plan: Plan;
  email: string;
  /** Paddle transaction ID. */
  orderId: string;
  /** ISO date. */
  issuedAt: string;
  /** ISO date. Pro keeps working after it; new rule packs and versions need a renewal. */
  updatesUntil: string;
  /** Bought as a founding customer. */
  founding?: boolean;
  /** Issued for a test-mode order. Rejected unless the caller allows test keys. */
  test?: boolean;
}

export type Verified =
  | { valid: true; licence: LicencePayload; updatesActive: boolean }
  | { valid: false; reason: string };

const enc = new TextEncoder();
const dec = new TextDecoder();

/** Sign a payload with a PKCS#8 Ed25519 private key given as base64. */
export async function signLicence(
  payload: LicencePayload,
  privateKeyPkcs8: string,
): Promise<string> {
  const key = await crypto.subtle.importKey(
    'pkcs8',
    fromBase64(privateKeyPkcs8),
    { name: 'Ed25519' },
    false,
    ['sign'],
  );
  const body = `${PREFIX}.${toBase64Url(enc.encode(JSON.stringify(payload)))}`;
  const signature = new Uint8Array(await crypto.subtle.sign('Ed25519', key, enc.encode(body)));
  return `${body}.${toBase64Url(signature)}`;
}

export interface VerifyOptions {
  /** Raw 32-byte Ed25519 public key, base64url. Defaults to the key shipped in the code. */
  publicKey?: string;
  /** Accept keys from test-mode orders (for staging the webhook). */
  allowTest?: boolean;
  now?: Date;
}

/** Check a key's signature and shape. Never throws. */
export async function verifyLicence(token: string, options: VerifyOptions = {}): Promise<Verified> {
  const publicKey = options.publicKey ?? LICENCE_PUBLIC_KEY;
  if (!publicKey)
    return { valid: false, reason: 'This build has no licence public key configured' };

  const parts = token.trim().split('.');
  if (parts.length !== 3 || parts[0] !== PREFIX) {
    return { valid: false, reason: 'Not a Keelmark licence key' };
  }
  const [prefix, payloadPart, signaturePart] = parts as [string, string, string];

  let ok = false;
  try {
    const key = await crypto.subtle.importKey(
      'raw',
      fromBase64Url(publicKey),
      { name: 'Ed25519' },
      false,
      ['verify'],
    );
    ok = await crypto.subtle.verify(
      'Ed25519',
      key,
      fromBase64Url(signaturePart),
      enc.encode(`${prefix}.${payloadPart}`),
    );
  } catch {
    ok = false;
  }
  if (!ok)
    return {
      valid: false,
      reason: 'The signature does not match; the key was changed or is not ours',
    };

  let licence: LicencePayload;
  try {
    licence = JSON.parse(dec.decode(fromBase64Url(payloadPart))) as LicencePayload;
  } catch {
    return { valid: false, reason: 'The key is signed but unreadable' };
  }
  if (licence.v !== 1 || (licence.plan !== 'pro' && licence.plan !== 'agency') || !licence.email) {
    return { valid: false, reason: 'Unknown licence format' };
  }
  if (licence.test && !options.allowTest) {
    return { valid: false, reason: 'This key came from a test-mode order' };
  }
  const now = options.now ?? new Date();
  return { valid: true, licence, updatesActive: now <= new Date(licence.updatesUntil) };
}

/** `issuedAt` plus 12 months, as an ISO date. */
export function updatesWindow(issuedAt: Date, months = 12): string {
  const end = new Date(issuedAt);
  end.setUTCMonth(end.getUTCMonth() + months);
  return end.toISOString();
}

/** Generate a key pair: the private key for the webhook secret, the public key for the code. */
export async function generateKeyPair(): Promise<{ privateKeyPkcs8: string; publicKey: string }> {
  type Key = Parameters<typeof crypto.subtle.exportKey>[1];
  const pair = (await crypto.subtle.generateKey({ name: 'Ed25519' }, true, ['sign', 'verify'])) as {
    privateKey: Key;
    publicKey: Key;
  };
  const pkcs8 = new Uint8Array(await crypto.subtle.exportKey('pkcs8', pair.privateKey));
  const raw = new Uint8Array(await crypto.subtle.exportKey('raw', pair.publicKey));
  return { privateKeyPkcs8: toBase64(pkcs8), publicKey: toBase64Url(raw) };
}

function toBase64(bytes: Uint8Array): string {
  let s = '';
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s);
}

function fromBase64(text: string): Uint8Array {
  const s = atob(text);
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}

function toBase64Url(bytes: Uint8Array): string {
  return toBase64(bytes).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function fromBase64Url(text: string): Uint8Array {
  const b64 = text.replace(/-/g, '+').replace(/_/g, '/');
  return fromBase64(b64 + '='.repeat((4 - (b64.length % 4)) % 4));
}
