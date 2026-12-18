import { basename, join, resolve } from 'node:path';
import type { AdapterResult, AppIdentity, SourceAdapter } from '../contracts.js';
import type { Permission, Snapshot, Stack, Store } from '../model.js';
import { storesFor } from '../platforms.js';
import { ANDROID_MERGE_NOTE, type AndroidRead, readAndroidNative } from './android.js';
import { detectStack } from './detect.js';
import { type Introspect, readExpo, runExpoIntrospect } from './expo.js';
import { readText } from './files.js';
import { type IosRead, readIosNative } from './ios.js';

export interface ProjectRead extends AdapterResult {
  dir: string;
  app: AppIdentity;
  stores: Store[];
}

export interface ReadProjectOptions {
  clock?: () => Date;
  /** Swappable for tests; defaults to running the project's own Expo CLI. */
  introspect?: Introspect;
}

/** SDKs worth tracking because they collect data or add permissions (privacy labels, ATT). */
const TRACKED_SDK =
  /sentry|posthog|firebase|amplitude|mixpanel|segment|onesignal|branch|appsflyer|adjust|facebook|fbsdk|google-mobile-ads|admob|revenuecat|purchases|datadog|bugsnag|instabug|clevertap|braze|intercom/i;

export const STACK_LABEL: Record<Stack, string> = {
  expo: 'Expo',
  'react-native': 'React Native',
  flutter: 'Flutter',
  kmp: 'Kotlin Multiplatform',
  swift: 'Swift',
  kotlin: 'Kotlin',
  unknown: 'Unknown',
};

/**
 * Read the app's project folder into one project-level snapshot per store. Never throws for a
 * missing or unreadable project: it returns status "failed" with a note saying what to do.
 */
export async function readProject(
  dirInput: string,
  options: ReadProjectOptions = {},
): Promise<ProjectRead> {
  const dir = resolve(dirInput);
  const clock = options.clock ?? (() => new Date());
  const readAt = clock().toISOString();
  const detected = await detectStack(dir);
  const notes: string[] = [];

  if (detected.stack === 'unknown') {
    return {
      source: 'project',
      status: 'failed',
      snapshots: [],
      notes: [`No app project found in ${dir}. Run Keelmark in your app's folder, or try --demo.`],
      readAt,
      dir,
      app: { name: basename(dir), stack: 'unknown' },
      stores: [],
    };
  }

  let status: AdapterResult['status'] = 'ok';
  let ios: Partial<IosRead> & { permissions: Permission[] } = { permissions: [] };
  let android: Partial<AndroidRead> & { permissions: Permission[] } = { permissions: [] };
  let name = basename(dir);
  let runtimeVersion: string | undefined;
  let platforms: Array<'ios' | 'android'> | undefined;
  let iosBundleId: string | undefined;
  let androidPackage: string | undefined;
  let version: string | undefined;

  if (detected.stack === 'expo') {
    const expo = await readExpo(dir, options.introspect ?? runExpoIntrospect);
    status = expo.status;
    notes.push(...expo.notes);
    name = expo.name ?? name;
    runtimeVersion = expo.runtimeVersion;
    platforms = expo.platforms;
    iosBundleId = expo.iosBundleId;
    androidPackage = expo.androidPackage;
    version = expo.version;
    ios = { permissions: expo.ios, ...(expo.iosBuild ? { build: expo.iosBuild } : {}) };
    android = {
      permissions: expo.android,
      ...(expo.androidBuild ? { build: expo.androidBuild } : {}),
    };

    // A committed ios/ or android/ folder is what EAS builds from (no prebuild), so it wins.
    const ignored = await gitignored(dir);
    if (detected.hasIosFolder && !ignored.has('ios')) {
      const native = await readIosNative(join(dir, 'ios'));
      if (native.files.length > 0) {
        ios = native;
        notes.push(
          'Read ios/ instead of the Expo config: the folder is committed, so builds use it.',
        );
      }
    }
    if (detected.hasAndroidFolder && !ignored.has('android')) {
      const native = await readAndroidNative(join(dir, 'android'));
      if (native.files.length > 0) {
        android = native;
        notes.push(
          'Read android/ instead of the Expo config: the folder is committed, so builds use it.',
        );
      }
    }
  } else {
    const iosRoot =
      detected.stack === 'swift' ? dir : join(dir, detected.stack === 'kmp' ? '' : 'ios');
    const androidRoot =
      detected.stack === 'kotlin' || detected.stack === 'kmp' ? dir : join(dir, 'android');
    if (detected.stack !== 'kotlin') ios = await readIosNative(iosRoot);
    if (detected.stack !== 'swift') android = await readAndroidNative(androidRoot);
    iosBundleId = ios.bundleId;
    androidPackage = android.package;
    version = ios.version ?? android.version;
    if (detected.stack === 'swift' && ios.files?.length === 0) {
      status = 'partial';
      notes.push('Found the Xcode project but no Info.plist or project.pbxproj to read.');
    }
    if (detected.stack !== 'swift' && detected.stack !== 'kotlin') {
      notes.push(ANDROID_MERGE_NOTE);
    }
  }

  const stores = storesFor(platforms ? { ...detected, configuredPlatforms: platforms } : detected);
  const sdks = detected.dependencies.filter((d) => TRACKED_SDK.test(d));
  const snapshots: Snapshot[] = [];
  for (const store of stores) {
    if (store === 'both') continue;
    const side = store === 'ios' ? ios : android;
    snapshots.push({
      app: name,
      store,
      level: 'project',
      version: (store === 'ios' ? ios.version : android.version) ?? version,
      build: side.build,
      runtimeVersion,
      permissions: side.permissions,
      sdks,
      capturedAt: readAt,
    });
  }

  const app: AppIdentity = {
    name,
    stack: detected.stack,
    ...(iosBundleId ? { iosBundleId } : {}),
    ...(androidPackage ? { androidPackage } : {}),
  };
  return { source: 'project', status, snapshots, notes, readAt, dir, app, stores };
}

/** Top-level folders a .gitignore excludes, e.g. Expo's prebuild output (`/ios`, `/android`). */
async function gitignored(dir: string): Promise<Set<string>> {
  const text = (await readText(join(dir, '.gitignore'))) ?? '';
  const out = new Set<string>();
  for (const line of text.split('\n')) {
    const m = /^\/?(ios|android)\/?\s*$/.exec(line.trim());
    if (m?.[1]) out.add(m[1]);
  }
  return out;
}

/** The project folder as a source adapter (free tier). */
export const projectAdapter: SourceAdapter = {
  id: 'project',
  tier: 'free',
  async detect(ctx) {
    return ctx.projectDir
      ? { status: 'ready' }
      : { status: 'missing', reason: 'No project folder', fix: 'Run keelmark in your app folder' };
  },
  async read(ctx) {
    if (!ctx.projectDir) {
      return {
        source: 'project',
        status: 'failed',
        snapshots: [],
        notes: ['No project folder.'],
        readAt: ctx.clock().toISOString(),
      };
    }
    const { source, status, snapshots, notes, readAt } = await readProject(ctx.projectDir, {
      clock: ctx.clock,
    });
    return { source, status, snapshots, notes, readAt };
  },
};
