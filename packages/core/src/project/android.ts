import { join } from 'node:path';
import type { Permission } from '../model.js';
import { findFiles, readText } from './files.js';

/** Shown until an .aab is read; the bundle's merged manifest has the final list. */
export const ANDROID_MERGE_NOTE =
  'Libraries can add Android permissions when the app is built; checking the .aab sees the final list.';

export interface AndroidRead {
  permissions: Permission[];
  package?: string;
  version?: string;
  build?: string;
  files: string[];
}

/** Turn `CAMERA` into `android.permission.CAMERA`; leave full names alone. */
export function normalizePermission(name: string): string {
  return name.includes('.') ? name : `android.permission.${name}`;
}

/**
 * Permissions declared in a manifest. `tools:node="remove"` entries are returned separately:
 * they strip a permission a library would otherwise merge in.
 */
export function parseManifest(xml: string): {
  declared: string[];
  removed: string[];
  pkg?: string;
} {
  const clean = xml.replace(/<!--[\s\S]*?-->/g, '');
  const declared: string[] = [];
  const removed: string[] = [];
  for (const m of clean.matchAll(/<uses-permission(?:-sdk-23)?\b([^>]*)>/g)) {
    const attrs = m[1] ?? '';
    const name = /android:name\s*=\s*"([^"]+)"/.exec(attrs)?.[1];
    if (!name) continue;
    if (/tools:node\s*=\s*"remove"/.test(attrs)) removed.push(name);
    else declared.push(name);
  }
  const pkg = /<manifest\b[^>]*\bpackage\s*=\s*"([^"]+)"/.exec(clean)?.[1];
  return pkg ? { declared, removed, pkg } : { declared, removed };
}

/** Read the app's own AndroidManifest.xml files and Gradle settings. */
export async function readAndroidNative(root: string): Promise<AndroidRead> {
  const declared = new Set<string>();
  const removed = new Set<string>();
  const files: string[] = [];
  let pkg: string | undefined;

  const manifests = await findFiles(root, (n) => n === 'AndroidManifest.xml', 7);
  for (const file of manifests.filter((f) => f.includes('src/main/'))) {
    const text = await readText(join(root, file));
    if (!text) continue;
    files.push(file);
    const parsed = parseManifest(text);
    for (const p of parsed.declared) declared.add(p);
    for (const p of parsed.removed) removed.add(p);
    pkg ??= parsed.pkg;
  }

  let version: string | undefined;
  let build: string | undefined;
  for (const file of await findFiles(root, (n) => /^build\.gradle(\.kts)?$/.test(n), 4)) {
    const text = await readText(join(root, file));
    if (!text) continue;
    const appId = /applicationId\s*=?\s*["']([^"']+)["']/.exec(text)?.[1];
    if (appId) {
      files.push(file);
      pkg = appId;
      version ??= /versionName\s*=?\s*["']([^"']+)["']/.exec(text)?.[1];
      build ??= /versionCode\s*=?\s*(\d+)/.exec(text)?.[1];
      break;
    }
    pkg ??= /namespace\s*=?\s*["']([^"']+)["']/.exec(text)?.[1];
  }

  const permissions: Permission[] = [...declared]
    .filter((p) => !removed.has(p))
    .sort()
    .map((key) => ({ key, locale: 'en' }));
  return {
    permissions,
    files,
    ...(pkg ? { package: pkg } : {}),
    ...(version ? { version } : {}),
    ...(build ? { build } : {}),
  };
}
