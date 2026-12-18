import { execFile } from 'node:child_process';
import { join, resolve } from 'node:path';
import type { Permission } from '../model.js';
import { ANDROID_MERGE_NOTE, normalizePermission } from './android.js';
import { exists, isRecord, readJson, str } from './files.js';
import { PURPOSE_KEY, PermissionSet } from './ios.js';

/** Returns the parsed output of `expo config --type introspect --json`, or throws. */
export type Introspect = (dir: string) => Promise<unknown>;

export class ExpoNotInstalled extends Error {}

/**
 * Ask the project's own Expo CLI for the final config. Introspection runs the config plugins in
 * memory, so purpose strings and permissions that plugins add or overwrite are included.
 * Runs offline with Expo telemetry off.
 */
export const runExpoIntrospect: Introspect = async (dir) => {
  const win = process.platform === 'win32';
  const bin = join(dir, 'node_modules', '.bin', win ? 'expo.cmd' : 'expo');
  if (!(await exists(bin))) throw new ExpoNotInstalled('node_modules/.bin/expo not found');
  const stdout = await new Promise<string>((done, fail) => {
    execFile(
      bin,
      ['config', '--type', 'introspect', '--json'],
      {
        cwd: dir,
        timeout: 60_000,
        maxBuffer: 32 * 1024 * 1024,
        shell: win,
        env: { ...process.env, EXPO_NO_TELEMETRY: '1', EXPO_OFFLINE: '1', CI: '1', NO_COLOR: '1' },
      },
      (error, out, err) => (error ? fail(new Error(firstLine(err) || error.message)) : done(out)),
    );
  });
  const start = stdout.indexOf('{');
  if (start < 0) throw new Error('Expo printed no config');
  return JSON.parse(stdout.slice(start));
};

export interface ExpoRead {
  status: 'ok' | 'partial' | 'failed';
  notes: string[];
  name?: string;
  iosBundleId?: string;
  androidPackage?: string;
  version?: string;
  iosBuild?: string;
  androidBuild?: string;
  runtimeVersion?: string;
  platforms?: Array<'ios' | 'android'>;
  ios: Permission[];
  android: Permission[];
}

export async function readExpo(
  dir: string,
  introspect: Introspect = runExpoIntrospect,
): Promise<ExpoRead> {
  const notes: string[] = [];
  let config: Record<string, unknown> | null = null;
  let status: ExpoRead['status'] = 'ok';

  try {
    const out = await introspect(dir);
    if (isRecord(out)) config = out;
  } catch (error) {
    const installed = !(error instanceof ExpoNotInstalled);
    const appJson = await readJson(join(dir, 'app.json'));
    const expo = isRecord(appJson) ? (isRecord(appJson.expo) ? appJson.expo : appJson) : null;
    const dynamic =
      (await exists(join(dir, 'app.config.js'))) || (await exists(join(dir, 'app.config.ts')));
    const why = installed
      ? `Expo couldn't load the config (${error instanceof Error ? error.message : String(error)})`
      : "Dependencies aren't installed, so Expo's CLI isn't available";
    if (!expo || dynamic) {
      return {
        status: 'failed',
        notes: [`${why}. Run your package manager's install in this folder, then check again.`],
        ios: [],
        android: [],
      };
    }
    config = expo;
    status = 'partial';
    notes.push(
      `${why}; read app.json directly. Config plugins didn't run, so purpose strings and permissions they add are missing. Install dependencies for the full picture.`,
    );
  }
  if (!config)
    return { status: 'failed', notes: ['Expo returned no config.'], ios: [], android: [] };

  const ios = isRecord(config.ios) ? config.ios : {};
  const android = isRecord(config.android) ? config.android : {};
  const mods = modResults(config);

  // iOS: the plugin-resolved Info.plist when introspection ran, else what app.json says.
  const iosPerms = new PermissionSet();
  const infoPlist = isRecord(mods.infoPlist)
    ? mods.infoPlist
    : isRecord(ios.infoPlist)
      ? ios.infoPlist
      : {};
  for (const [key, value] of Object.entries(infoPlist)) {
    if (PURPOSE_KEY.test(key) && typeof value === 'string') iosPerms.add(key, value, 'en');
  }
  for (const [locale, strings] of await localeStrings(dir, config.locales)) {
    for (const [key, value] of Object.entries(strings)) {
      if (PURPOSE_KEY.test(key) && typeof value === 'string')
        iosPerms.add(key, value, locale, true);
    }
  }

  // Android: the resolved manifest when introspection ran, else android.permissions.
  const declared = new Set<string>();
  const fromManifest = manifestPermissions(mods.manifest);
  if (fromManifest) {
    for (const p of fromManifest) declared.add(p);
  } else if (Array.isArray(android.permissions)) {
    for (const p of android.permissions)
      if (typeof p === 'string') declared.add(normalizePermission(p));
  }
  if (Array.isArray(android.blockedPermissions)) {
    for (const p of android.blockedPermissions) {
      if (typeof p === 'string') declared.delete(normalizePermission(p));
    }
  }
  notes.push(ANDROID_MERGE_NOTE);

  const platforms = Array.isArray(config.platforms)
    ? config.platforms.filter((p): p is 'ios' | 'android' => p === 'ios' || p === 'android')
    : undefined;
  const fields = {
    name: str(config.slug) ?? str(config.name),
    iosBundleId: str(ios.bundleIdentifier),
    androidPackage: str(android.package),
    version: str(config.version),
    iosBuild: str(ios.buildNumber),
    androidBuild: str(android.versionCode),
    runtimeVersion: str(config.runtimeVersion),
  };
  return {
    status,
    notes,
    ...defined(fields),
    ...(platforms ? { platforms } : {}),
    ios: iosPerms.list(),
    android: [...declared].sort().map((key) => ({ key, locale: 'en' })),
  };
}

function modResults(config: Record<string, unknown>): { infoPlist?: unknown; manifest?: unknown } {
  const internal = isRecord(config._internal) ? config._internal : {};
  const mods = isRecord(internal.modResults) ? internal.modResults : {};
  const ios = isRecord(mods.ios) ? mods.ios : {};
  const android = isRecord(mods.android) ? mods.android : {};
  return { infoPlist: ios.infoPlist, manifest: android.manifest };
}

/** Permissions from an introspected AndroidManifest (xml2js shape), or null if there is none. */
function manifestPermissions(manifest: unknown): string[] | null {
  if (!isRecord(manifest) || !isRecord(manifest.manifest)) return null;
  const root = manifest.manifest;
  const out: string[] = [];
  for (const tag of ['uses-permission', 'uses-permission-sdk-23']) {
    const list = root[tag];
    if (!Array.isArray(list)) continue;
    for (const entry of list) {
      const attrs = isRecord(entry) && isRecord(entry.$) ? entry.$ : {};
      const name = str(attrs['android:name']);
      if (name && attrs['tools:node'] !== 'remove') out.push(name);
    }
  }
  return out;
}

/** Expo `locales`: language → JSON file (or object) with Info.plist strings, flat or under `ios`. */
async function localeStrings(
  dir: string,
  locales: unknown,
): Promise<Array<[string, Record<string, unknown>]>> {
  if (!isRecord(locales)) return [];
  const out: Array<[string, Record<string, unknown>]> = [];
  for (const [locale, value] of Object.entries(locales).sort(([a], [b]) => a.localeCompare(b))) {
    const data = typeof value === 'string' ? await readJson(resolve(dir, value)) : value;
    if (!isRecord(data)) continue;
    out.push([locale, isRecord(data.ios) ? data.ios : data]);
  }
  return out;
}

function defined<T extends Record<string, string | undefined>>(
  obj: T,
): { [K in keyof T]?: string } {
  const out: { [K in keyof T]?: string } = {};
  for (const [k, v] of Object.entries(obj)) if (v !== undefined) out[k as keyof T] = v;
  return out;
}

function firstLine(text: string): string {
  return (
    text
      .split('\n')
      .map((l) => l.trim())
      .find(Boolean) ?? ''
  );
}
