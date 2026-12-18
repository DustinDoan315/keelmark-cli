import { readdir, stat } from 'node:fs/promises';
import { basename, join, relative, resolve } from 'node:path';
import type { AppIdentity } from '../contracts.js';
import type { Snapshot } from '../model.js';
import { ANDROID_MERGE_NOTE } from '../project/android.js';
import { type BuildRead, readAab, readIpa } from './readers.js';

/** Where builds usually land: project root (eas build --local, fastlane), build/, Gradle output. */
const PLACES = [
  '.',
  'build',
  'dist',
  'ios/build',
  'android/app/build/outputs/bundle/release',
  'app/build/outputs/bundle/release',
  'androidApp/build/outputs/bundle/release',
  'composeApp/build/outputs/bundle/release',
  'build/app/outputs/bundle/release',
];

export interface FoundBuild {
  path: string;
  kind: 'ipa' | 'aab';
  modified: Date;
}

/** The newest .ipa and .aab in the usual output folders. Reads names and dates only. */
export async function findBuilds(dir: string): Promise<FoundBuild[]> {
  const found: FoundBuild[] = [];
  for (const place of PLACES) {
    const folder = join(dir, place);
    const names = await readdir(folder).catch(() => [] as string[]);
    for (const name of names) {
      const kind = name.endsWith('.ipa') ? 'ipa' : name.endsWith('.aab') ? 'aab' : null;
      if (!kind) continue;
      const path = join(folder, name);
      const info = await stat(path).catch(() => null);
      if (info?.isFile()) found.push({ path, kind, modified: info.mtime });
    }
  }
  const newest = (kind: 'ipa' | 'aab') =>
    found
      .filter((b) => b.kind === kind)
      .sort((a, b) => b.modified.getTime() - a.modified.getTime())[0];
  return [newest('ipa'), newest('aab')].filter((b): b is FoundBuild => b !== undefined);
}

export interface BuildsRead {
  snapshots: Snapshot[];
  notes: string[];
  /** Files actually used. */
  used: string[];
  /**
   * Builds the caller asked for by name (--ipa/--aab) that couldn't be read. The run should
   * fail on these instead of checking without the build it was told to check.
   */
  errors: string[];
}

export interface ReadBuildsOptions {
  ipa?: string;
  aab?: string;
  /** Look for builds in the project's output folders when no file is given. Default true. */
  autoFind?: boolean;
  clock?: () => Date;
}

/**
 * Read build files into "submitted-build" snapshots (the build you upload). A build whose
 * bundle ID or package doesn't match the project is skipped, so a stray file from another app
 * is never compared. Never throws: problems become notes, and a build passed by name that
 * can't be read also goes in `errors`.
 */
export async function readBuilds(
  dir: string,
  app: AppIdentity,
  options: ReadBuildsOptions = {},
): Promise<BuildsRead> {
  const clock = options.clock ?? (() => new Date());
  const root = resolve(dir);
  const targets: Array<{ path: string; kind: 'ipa' | 'aab'; explicit: boolean; modified?: Date }> =
    [];
  if (options.ipa) targets.push({ path: resolve(options.ipa), kind: 'ipa', explicit: true });
  if (options.aab) targets.push({ path: resolve(options.aab), kind: 'aab', explicit: true });
  if (options.autoFind !== false) {
    for (const b of await findBuilds(root)) {
      if (!targets.some((t) => t.kind === b.kind)) targets.push({ ...b, explicit: false });
    }
  }

  const out: BuildsRead = { snapshots: [], notes: [], used: [], errors: [] };
  for (const t of targets) {
    const shown = t.explicit ? t.path : relative(root, t.path) || basename(t.path);
    let read: BuildRead;
    try {
      read = t.kind === 'ipa' ? await readIpa(t.path) : await readAab(t.path);
    } catch (error) {
      const message = `Couldn't read ${shown}: ${error instanceof Error ? error.message : String(error)}`;
      out.notes.push(message);
      if (t.explicit) out.errors.push(message);
      continue;
    }
    const store = t.kind === 'ipa' ? 'ios' : 'android';
    const expected = store === 'ios' ? app.iosBundleId : app.androidPackage;
    if (expected && read.id && read.id !== expected) {
      out.notes.push(`Skipped ${shown}: it's ${read.id}, but this project is ${expected}.`);
      continue;
    }
    const age = t.modified ? `, built ${ago(t.modified, clock())}` : '';
    out.notes.push(
      `Read ${shown} (${[read.version, read.build && `build ${read.build}`].filter(Boolean).join(', ') || 'no version'}${age}).`,
    );
    out.used.push(t.path);
    out.snapshots.push({
      app: app.name,
      store,
      level: 'submitted-build',
      version: read.version,
      build: read.build,
      runtimeVersion: read.runtimeVersion,
      updateId: read.updateId,
      permissions: read.permissions,
      sdks: [],
      capturedAt: clock().toISOString(),
    });
  }
  return out;
}

/** Project and build notes together, minus the "read the .aab" hint once an .aab was read. */
export function combinedNotes(projectNotes: string[], builds: BuildsRead): string[] {
  const readAab = builds.snapshots.some((s) => s.store === 'android');
  return [...projectNotes.filter((n) => !(readAab && n === ANDROID_MERGE_NOTE)), ...builds.notes];
}

function ago(then: Date, now: Date): string {
  const mins = Math.max(0, Math.round((now.getTime() - then.getTime()) / 60000));
  if (mins < 1) return 'just now';
  if (mins < 60) return `${mins} min ago`;
  const hours = Math.round(mins / 60);
  if (hours < 48) return `${hours} h ago`;
  return `${Math.round(hours / 24)} days ago`;
}
