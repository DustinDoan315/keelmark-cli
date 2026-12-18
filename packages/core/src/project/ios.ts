import { basename, dirname, join } from 'node:path';
import plist from 'plist';
import type { Permission } from '../model.js';
import { findFiles, isRecord, readText, str } from './files.js';

/** Info.plist keys that hold text shown in a permission prompt. */
export const PURPOSE_KEY = /^NS\w*UsageDescription$/;

export interface IosRead {
  permissions: Permission[];
  bundleId?: string;
  version?: string;
  build?: string;
  /** Relative paths read, for the report. */
  files: string[];
}

/**
 * Read purpose strings from a native iOS project: every Info.plist, `INFOPLIST_KEY_*` build
 * settings in project.pbxproj (where Xcode's generated Info.plist keeps them), and
 * `<locale>.lproj/InfoPlist.strings` translations.
 */
export async function readIosNative(root: string): Promise<IosRead> {
  const perms = new PermissionSet();
  const files: string[] = [];
  let version: string | undefined;
  let build: string | undefined;
  const bundleIds: string[] = [];

  for (const file of await findFiles(root, (n) => n === 'Info.plist', 7)) {
    const text = await readText(join(root, file));
    if (!text) continue;
    let parsed: unknown;
    try {
      parsed = plist.parse(text);
    } catch {
      continue;
    }
    if (!isRecord(parsed)) continue;
    files.push(file);
    for (const [key, value] of Object.entries(parsed)) {
      if (PURPOSE_KEY.test(key) && typeof value === 'string') perms.add(key, value, 'en');
    }
    version ??= literal(parsed.CFBundleShortVersionString);
    build ??= literal(parsed.CFBundleVersion);
    const id = literal(parsed.CFBundleIdentifier);
    if (id) bundleIds.push(id);
  }

  for (const file of await findFiles(root, (n) => n === 'project.pbxproj', 4)) {
    const text = await readText(join(root, file));
    if (!text) continue;
    files.push(file);
    for (const [key, value] of pbxSettings(text, /INFOPLIST_KEY_(NS\w*UsageDescription)/)) {
      perms.add(key, value, 'en');
    }
    for (const [, value] of pbxSettings(text, /(PRODUCT_BUNDLE_IDENTIFIER)/)) {
      if (literal(value)) bundleIds.push(value);
    }
    version ??= first(pbxSettings(text, /(MARKETING_VERSION)/));
    build ??= first(pbxSettings(text, /(CURRENT_PROJECT_VERSION)/));
  }

  for (const file of await findFiles(root, (n) => n === 'InfoPlist.strings', 8)) {
    const folder = basename(dirname(file));
    if (!folder.endsWith('.lproj')) continue;
    const locale = folder === 'Base.lproj' ? 'en' : folder.slice(0, -'.lproj'.length);
    const text = await readText(join(root, file));
    if (!text) continue;
    files.push(file);
    for (const [key, value] of parseStrings(text)) {
      if (PURPOSE_KEY.test(key)) perms.add(key, value, locale, true);
    }
  }

  const appId = bundleIds
    .filter((id) => !/tests?$/i.test(id))
    .sort((a, b) => a.length - b.length)[0];
  return {
    permissions: perms.list(),
    files,
    ...(appId ? { bundleId: appId } : {}),
    ...(version ? { version } : {}),
    ...(build ? { build } : {}),
  };
}

/** Collects permissions once per key and locale. */
export class PermissionSet {
  private readonly byKey = new Map<string, Permission>();

  add(key: string, purpose: string | undefined, locale = 'en', override = false): void {
    const id = `${key}\u0000${locale}`;
    if (this.byKey.has(id) && !override) return;
    this.byKey.set(id, purpose === undefined ? { key, locale } : { key, purpose, locale });
  }

  list(): Permission[] {
    return [...this.byKey.values()].sort(
      (a, b) => a.key.localeCompare(b.key) || a.locale.localeCompare(b.locale),
    );
  }
}

/** `KEY = value;` pairs in a project.pbxproj whose key matches; group 1 of `key` is returned. */
function pbxSettings(text: string, key: RegExp): Array<[string, string]> {
  const re = new RegExp(`${key.source}\\s*=\\s*("((?:[^"\\\\]|\\\\.)*)"|[^;\\s]+)\\s*;`, 'g');
  const out: Array<[string, string]> = [];
  for (const m of text.matchAll(re)) {
    const name = m[1];
    const value = m[3] !== undefined ? unescapeQuoted(m[3]) : m[2];
    if (name && value !== undefined) out.push([name, value]);
  }
  return out;
}

/** Parse an Apple `.strings` file: `"KEY" = "value";` with comments. */
export function parseStrings(text: string): Array<[string, string]> {
  const clean = text.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '');
  const out: Array<[string, string]> = [];
  for (const m of clean.matchAll(/"?([A-Za-z0-9_.-]+)"?\s*=\s*"((?:[^"\\]|\\.)*)"\s*;/g)) {
    if (m[1] && m[2] !== undefined) out.push([m[1], unescapeQuoted(m[2])]);
  }
  return out;
}

function unescapeQuoted(s: string): string {
  return s.replace(/\\(["\\n])/g, (_, c: string) => (c === 'n' ? '\n' : c));
}

/** A real value, not a build-setting reference like `$(MARKETING_VERSION)`. */
function literal(value: unknown): string | undefined {
  const s = str(value);
  return s && !s.includes('$(') && !s.includes('${') ? s : undefined;
}

function first(pairs: Array<[string, string]>): string | undefined {
  for (const [, value] of pairs) {
    const v = literal(value);
    if (v) return v;
  }
  return undefined;
}
