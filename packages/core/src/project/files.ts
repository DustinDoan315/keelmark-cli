import { readFile, readdir, stat } from 'node:fs/promises';
import { join } from 'node:path';

export async function exists(path: string): Promise<boolean> {
  try {
    await stat(path);
    return true;
  } catch {
    return false;
  }
}

/** Read a text file, or null if it can't be read. Xcode `.strings` files are often UTF-16. */
export async function readText(path: string): Promise<string | null> {
  let buf: Buffer;
  try {
    buf = await readFile(path);
  } catch {
    return null;
  }
  if (buf[0] === 0xff && buf[1] === 0xfe) return buf.subarray(2).toString('utf16le');
  if (buf[0] === 0xfe && buf[1] === 0xff)
    return Buffer.from(buf.subarray(2)).swap16().toString('utf16le');
  const text = buf.toString('utf8');
  return text.charCodeAt(0) === 0xfeff ? text.slice(1) : text;
}

export async function readJson(path: string): Promise<unknown> {
  const text = await readText(path);
  if (text === null) return null;
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

/** Folders that hold dependencies or build output, never the app's own config. */
const SKIP_DIRS = new Set([
  'node_modules',
  '.git',
  'Pods',
  'build',
  'DerivedData',
  '.build',
  '.gradle',
  '.expo',
  'dist',
  '.dart_tool',
  'vendor',
  'Carthage',
]);

/** Test targets have their own Info.plist and manifests that never ship. */
const TEST_DIR = /(^|\/)(\w*Tests|androidTest|test|debug)(\/|$)/;

/**
 * Files under `root` whose name matches, as sorted relative paths (shallowest first, so the
 * app's own files come before nested modules). Skips dependency, build and test folders.
 */
export async function findFiles(
  root: string,
  match: (name: string) => boolean,
  maxDepth = 6,
): Promise<string[]> {
  const found: string[] = [];
  async function walk(rel: string, depth: number): Promise<void> {
    let entries: import('node:fs').Dirent[];
    try {
      entries = await readdir(join(root, rel), { withFileTypes: true });
    } catch {
      return;
    }
    for (const entry of entries) {
      const path = rel ? `${rel}/${entry.name}` : entry.name;
      if (entry.isDirectory()) {
        if (depth < maxDepth && !SKIP_DIRS.has(entry.name) && !TEST_DIR.test(path)) {
          await walk(path, depth + 1);
        }
      } else if (match(entry.name)) {
        found.push(path);
      }
    }
  }
  await walk('', 0);
  return found.sort((a, b) => a.split('/').length - b.split('/').length || a.localeCompare(b));
}

export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function str(value: unknown): string | undefined {
  if (typeof value === 'string' && value.trim() !== '') return value;
  if (typeof value === 'number') return String(value);
  return undefined;
}
