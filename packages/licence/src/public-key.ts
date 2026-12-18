/**
 * The Ed25519 public key that verifies licence keys (raw 32 bytes, base64url).
 * Set by the maintainers' key generator when the signing key is rotated.
 * Only the public half lives here. The private half is a Cloudflare secret and never enters the repo.
 */
export const LICENCE_PUBLIC_KEY = 'j9ZmHBDttrCgkaO2bMk06yKKfl7USU5_vYqQejaQrd8';
