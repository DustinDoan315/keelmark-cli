import { describe, expect, it } from 'vitest';
import {
  type Snapshot,
  purposeStringDrift,
  purposeStringStatesUse,
  runChecks,
  sameAfterBuildSettings,
  storesFor,
} from '../src/index.js';

/** The two iOS rules these engine tests were written against. */
const iosRules = [purposeStringDrift, purposeStringStatesUse];

const base = { app: 'glimpsed', capturedAt: '2026-11-27T00:00:00Z', sdks: [] as string[] };

describe('storesFor', () => {
  it('checks both stores for Expo unless the config narrows it', () => {
    expect(storesFor({ stack: 'expo', hasIosFolder: false, hasAndroidFolder: false })).toEqual([
      'ios',
      'android',
      'both',
    ]);
    expect(
      storesFor({
        stack: 'expo',
        hasIosFolder: false,
        hasAndroidFolder: false,
        configuredPlatforms: ['ios'],
      }),
    ).toEqual(['ios']);
  });

  it('checks one store for native stacks', () => {
    expect(storesFor({ stack: 'swift', hasIosFolder: true, hasAndroidFolder: false })).toEqual([
      'ios',
    ]);
    expect(storesFor({ stack: 'kotlin', hasIosFolder: false, hasAndroidFolder: true })).toEqual([
      'android',
    ]);
  });
});

describe('runChecks', () => {
  const project: Snapshot = {
    ...base,
    store: 'ios',
    level: 'project',
    permissions: [
      {
        key: 'NSPhotoLibraryUsageDescription',
        purpose: 'Glimpsed reads your screenshots so you can search their text.',
        locale: 'en',
      },
    ],
  };
  const build: Snapshot = {
    ...base,
    store: 'ios',
    level: 'submitted-build',
    build: '82',
    permissions: [
      {
        key: 'NSPhotoLibraryUsageDescription',
        purpose: 'Allow $(PRODUCT_NAME) to access your photos',
        locale: 'en',
      },
    ],
  };

  it('finds the photo-string drift (AP-031) and the generic purpose (AP-R03)', () => {
    const result = runChecks([project, build]);
    expect(result.findings.map((f) => f.ruleId).sort()).toEqual(['AP-031', 'AP-R03']);
    expect(result.blockers).toBe(2);
    expect(result.exitCode).toBe(1);
  });

  it('passes when the build keeps the project text', () => {
    const fixed: Snapshot = { ...build, permissions: project.permissions };
    const result = runChecks([project, fixed]);
    expect(result.findings).toEqual([]);
    expect(result.exitCode).toBe(0);
  });

  it('reports a finding once, at the latest level it was seen', () => {
    const genericProject: Snapshot = { ...project, permissions: build.permissions };
    const result = runChecks([genericProject, build]);
    const generic = result.findings.filter((f) => f.ruleId === 'AP-R03');
    expect(generic).toHaveLength(1);
    expect(generic[0]?.level).toBe('submitted-build');
  });

  it('marks rules "not run" when a level they need is missing, never passed', () => {
    const result = runChecks([project], iosRules);
    expect(result.notRun).toEqual([{ ruleId: 'AP-031', missing: ['ios submitted-build'] }]);
    expect(result.rulesRun).toBe(1);
  });

  it('exits 2 when no rule could run', () => {
    const android: Snapshot = { ...base, store: 'android', level: 'project', permissions: [] };
    const result = runChecks([android], iosRules);
    expect(result.rulesRun).toBe(0);
    expect(result.exitCode).toBe(2);
  });
});

describe('demo snapshots', () => {
  it('plant blockers so the demo shows what Keelmark catches', async () => {
    const { DEMO_SNAPSHOTS } = await import('../src/index.js');
    const result = runChecks(DEMO_SNAPSHOTS);
    expect(result.exitCode).toBe(1);
    expect(result.blockers).toBeGreaterThan(0);
  });

  it('match examples/glimpsed-1.4.snapshots.json', async () => {
    const { readFile } = await import('node:fs/promises');
    const { DEMO_SNAPSHOTS } = await import('../src/index.js');
    const file = new URL('../../../examples/glimpsed-1.4.snapshots.json', import.meta.url);
    expect(DEMO_SNAPSHOTS).toEqual(JSON.parse(await readFile(file, 'utf8')));
  });
});

describe('AP-031 and build settings', () => {
  const snap = (level: 'project' | 'submitted-build', purpose: string): Snapshot => ({
    ...base,
    store: 'ios',
    level,
    version: '1.0',
    permissions: [{ key: 'NSCameraUsageDescription', locale: 'en', purpose }],
  });

  it('treats $(PRODUCT_NAME) filled in by Xcode as the same text', () => {
    const result = runChecks(
      [
        snap('project', '$(PRODUCT_NAME) uses the camera to scan receipts.'),
        snap('submitted-build', 'ReceiptApp uses the camera to scan receipts.'),
      ],
      [purposeStringDrift],
    );
    expect(result.findings).toEqual([]);
  });

  it('still flags text that changed around the build setting', () => {
    const result = runChecks(
      [
        snap('project', '$(PRODUCT_NAME) uses the camera to scan receipts.'),
        snap('submitted-build', 'ReceiptApp needs camera access.'),
      ],
      [purposeStringDrift],
    );
    expect(result.findings.map((f) => f.ruleId)).toEqual(['AP-031']);
  });

  it('matches only what a build setting could produce', () => {
    expect(sameAfterBuildSettings('Scan with ${APP_NAME}.', 'Scan with Receipts.')).toBe(true);
    expect(sameAfterBuildSettings('Costs $(PRICE) (approx.)', 'Costs 5 (approx)')).toBe(false);
    expect(sameAfterBuildSettings('Plain text', 'Plain text')).toBe(true);
    expect(sameAfterBuildSettings('Plain text', undefined)).toBe(false);
  });
});
