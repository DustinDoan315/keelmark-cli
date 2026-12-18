import { readFile } from 'node:fs/promises';
import bplist from 'bplist-parser';
import { unzipSync } from 'fflate';
import plist from 'plist';
import type { Permission } from '../model.js';
import { isRecord, str } from '../project/files.js';
import { PURPOSE_KEY, PermissionSet, parseStrings } from '../project/ios.js';
import { decodeXmlNode } from './proto.js';

export interface BuildRead {
  kind: 'ipa' | 'aab';
  /** Bundle ID (iOS) or package name (Android). */
  id?: string | undefined;
  version?: string | undefined;
  build?: string | undefined;
  runtimeVersion?: string | undefined;
  updateId?: string | undefined;
  permissions: Permission[];
}

const ANDROID_NS = 'http://schemas.android.com/apk/res/android';

async function unzip(path: string, want: (name: string) => boolean) {
  const data = new Uint8Array(await readFile(path));
  return unzipSync(data, { filter: (f) => want(f.name) });
}

/** Binary plist (what Xcode ships), XML plist, or an old-style `.strings` file. */
export function parsePlistLike(bytes: Uint8Array): Record<string, unknown> | null {
  const buf = Buffer.from(bytes);
  try {
    if (buf.subarray(0, 8).toString('latin1') === 'bplist00') {
      const [value] = bplist.parseBuffer(buf);
      return isRecord(value) ? value : null;
    }
    let textValue = buf.toString('utf8');
    if (buf[0] === 0xff && buf[1] === 0xfe) textValue = buf.subarray(2).toString('utf16le');
    if (textValue.charCodeAt(0) === 0xfeff) textValue = textValue.slice(1);
    if (/^\s*<\?xml|^\s*<plist/.test(textValue)) {
      const value = plist.parse(textValue);
      return isRecord(value) ? value : null;
    }
    return Object.fromEntries(parseStrings(textValue));
  } catch {
    return null;
  }
}

const APP = /^Payload\/[^/]+\.app\//;

/** Read an .ipa: the app's Info.plist, translated purpose strings, Expo runtime and update IDs. */
export async function readIpa(path: string): Promise<BuildRead> {
  const files = await unzip(path, (name) => {
    if (!APP.test(name)) return false;
    const rest = name.replace(APP, '');
    return (
      rest === 'Info.plist' ||
      rest === 'Expo.plist' ||
      rest === 'EXUpdates.bundle/app.manifest' ||
      rest === 'app.manifest' ||
      /^[^/]+\.lproj\/InfoPlist\.strings$/.test(rest)
    );
  });
  const entries = Object.entries(files).sort(([a], [b]) => a.localeCompare(b));
  const infoEntry = entries.find(([n]) => n.replace(APP, '') === 'Info.plist');
  if (!infoEntry) throw new Error('No Payload/*.app/Info.plist inside; is this an .ipa?');
  const info = parsePlistLike(infoEntry[1]);
  if (!info) throw new Error("Couldn't read the app's Info.plist");

  const perms = new PermissionSet();
  for (const [key, value] of Object.entries(info)) {
    if (PURPOSE_KEY.test(key) && typeof value === 'string') perms.add(key, value, 'en');
  }
  for (const [name, bytes] of entries) {
    const m = /([^/]+)\.lproj\/InfoPlist\.strings$/.exec(name);
    if (!m?.[1]) continue;
    const locale = m[1] === 'Base' ? 'en' : m[1];
    for (const [key, value] of Object.entries(parsePlistLike(bytes) ?? {})) {
      if (PURPOSE_KEY.test(key) && typeof value === 'string') perms.add(key, value, locale, true);
    }
  }

  const expoEntry = entries.find(([n]) => n.endsWith('/Expo.plist'));
  const expo = expoEntry ? parsePlistLike(expoEntry[1]) : null;
  const manifestEntry = entries.find(([n]) => n.endsWith('app.manifest'));
  let updateId: string | undefined;
  if (manifestEntry) {
    try {
      const manifest: unknown = JSON.parse(Buffer.from(manifestEntry[1]).toString('utf8'));
      if (isRecord(manifest)) updateId = str(manifest.id);
    } catch {
      // Not every app embeds an update manifest.
    }
  }

  return compact({
    kind: 'ipa',
    id: str(info.CFBundleIdentifier),
    version: str(info.CFBundleShortVersionString),
    build: str(info.CFBundleVersion),
    runtimeVersion: str(expo?.EXUpdatesRuntimeVersion),
    updateId,
    permissions: perms.list(),
  });
}

/** Read an .aab: the merged AndroidManifest (libraries' permissions included). */
export async function readAab(path: string): Promise<BuildRead> {
  const files = await unzip(path, (name) => name === 'base/manifest/AndroidManifest.xml');
  const bytes = files['base/manifest/AndroidManifest.xml'];
  if (!bytes) throw new Error('No base/manifest/AndroidManifest.xml inside; is this an .aab?');
  const root = decodeXmlNode(bytes);
  if (root?.name !== 'manifest') throw new Error("Couldn't read the bundle's AndroidManifest");

  const attr = (el: typeof root, name: string, ns = ANDROID_NS) =>
    el.attributes.find((a) => a.name === name && a.namespaceUri === ns)?.value;
  const permissions = new Set<string>();
  for (const child of root.children) {
    if (child.name !== 'uses-permission' && child.name !== 'uses-permission-sdk-23') continue;
    const name = attr(child, 'name');
    if (name) permissions.add(name);
  }
  return compact({
    kind: 'aab',
    id: attr(root, 'package', ''),
    version: attr(root, 'versionName'),
    build: attr(root, 'versionCode'),
    permissions: [...permissions].sort().map((key) => ({ key, locale: 'en' })),
  });
}

/** Drop undefined fields so JSON output stays clean. */
function compact(obj: BuildRead): BuildRead {
  return Object.fromEntries(Object.entries(obj).filter(([, v]) => v !== undefined)) as BuildRead;
}
