import { describe, expect, it } from 'vitest';
import {
  type LicencePayload,
  generateKeyPair,
  signLicence,
  updatesWindow,
  verifyLicence,
} from '../src/index.js';

const issuedAt = new Date('2026-12-01T00:00:00Z');
const payload: LicencePayload = {
  v: 1,
  plan: 'pro',
  email: 'dev@example.com',
  orderId: '4242',
  issuedAt: issuedAt.toISOString(),
  updatesUntil: updatesWindow(issuedAt),
  founding: true,
};

describe('licence keys', () => {
  it('round-trips a signed key', async () => {
    const keys = await generateKeyPair();
    const token = await signLicence(payload, keys.privateKeyPkcs8);
    expect(token.startsWith('KM1.')).toBe(true);
    const result = await verifyLicence(token, { publicKey: keys.publicKey, now: issuedAt });
    expect(result).toEqual({ valid: true, licence: payload, updatesActive: true });
  });

  it('keeps Pro working after the update window, with updates off', async () => {
    const keys = await generateKeyPair();
    const token = await signLicence(payload, keys.privateKeyPkcs8);
    const later = new Date('2028-01-01T00:00:00Z');
    const result = await verifyLicence(token, { publicKey: keys.publicKey, now: later });
    expect(result.valid && result.updatesActive).toBe(false);
    expect(result.valid).toBe(true);
  });

  it('rejects an edited payload', async () => {
    const keys = await generateKeyPair();
    const token = await signLicence(payload, keys.privateKeyPkcs8);
    const [p, , s] = token.split('.');
    const forged = Buffer.from(JSON.stringify({ ...payload, plan: 'agency' })).toString(
      'base64url',
    );
    const result = await verifyLicence(`${p}.${forged}.${s}`, { publicKey: keys.publicKey });
    expect(result.valid).toBe(false);
  });

  it('rejects a key signed by someone else', async () => {
    const ours = await generateKeyPair();
    const theirs = await generateKeyPair();
    const token = await signLicence(payload, theirs.privateKeyPkcs8);
    expect((await verifyLicence(token, { publicKey: ours.publicKey })).valid).toBe(false);
  });

  it('rejects test-mode keys unless allowed', async () => {
    const keys = await generateKeyPair();
    const token = await signLicence({ ...payload, test: true }, keys.privateKeyPkcs8);
    expect((await verifyLicence(token, { publicKey: keys.publicKey })).valid).toBe(false);
    const allowed = await verifyLicence(token, { publicKey: keys.publicKey, allowTest: true });
    expect(allowed.valid).toBe(true);
  });

  it('fails closed when no public key is configured', async () => {
    const result = await verifyLicence('KM1.a.b', { publicKey: '' });
    expect(result).toEqual({
      valid: false,
      reason: 'This build has no licence public key configured',
    });
  });

  it('adds 12 months for the update window', () => {
    expect(updatesWindow(new Date('2026-12-15T10:00:00Z'))).toBe('2027-12-15T10:00:00.000Z');
  });
});
