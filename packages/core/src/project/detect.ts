import { readdir } from 'node:fs/promises';
import { join } from 'node:path';
import type { Stack } from '../model.js';
import type { ProjectLayout } from '../platforms.js';
import { exists, findFiles, isRecord, readJson, readText } from './files.js';

export interface DetectedStack extends ProjectLayout {
  /** Names in package.json dependencies and devDependencies (Expo and React Native). */
  dependencies: string[];
}

/** Decide the stack from files on disk. Reads nothing outside `dir` and runs nothing. */
export async function detectStack(dir: string): Promise<DetectedStack> {
  const pkg = await readJson(join(dir, 'package.json'));
  const dependencies = isRecord(pkg)
    ? [...depNames(pkg.dependencies), ...depNames(pkg.devDependencies)].sort()
    : [];
  const layout = {
    hasIosFolder: await exists(join(dir, 'ios')),
    hasAndroidFolder: await exists(join(dir, 'android')),
    dependencies,
  };

  if (dependencies.includes('expo')) return { stack: 'expo', ...layout };
  if (dependencies.includes('react-native')) return { stack: 'react-native', ...layout };
  if (await exists(join(dir, 'pubspec.yaml'))) return { stack: 'flutter', ...layout };
  if (await isKmp(dir)) {
    return {
      stack: 'kmp',
      ...layout,
      hasIosFolder: layout.hasIosFolder || (await exists(join(dir, 'iosApp'))),
      hasAndroidFolder: true,
    };
  }
  if (await isSwift(dir)) return { stack: 'swift', ...layout };
  if (await isGradle(dir)) return { stack: 'kotlin', ...layout };
  return { stack: 'unknown' as Stack, ...layout };
}

function depNames(value: unknown): string[] {
  return isRecord(value) ? Object.keys(value) : [];
}

async function isKmp(dir: string): Promise<boolean> {
  for (const file of await findFiles(dir, (n) => n === 'build.gradle.kts', 2)) {
    const text = await readText(join(dir, file));
    if (text && /kotlin\("multiplatform"\)|org\.jetbrains\.kotlin\.multiplatform/.test(text)) {
      return true;
    }
  }
  return false;
}

async function isSwift(dir: string): Promise<boolean> {
  const top = await readdir(dir).catch(() => [] as string[]);
  if (top.includes('Package.swift')) return true;
  return (await findFiles(dir, (n) => n === 'project.pbxproj', 3)).length > 0;
}

async function isGradle(dir: string): Promise<boolean> {
  for (const name of [
    'settings.gradle',
    'settings.gradle.kts',
    'build.gradle',
    'build.gradle.kts',
  ]) {
    if (await exists(join(dir, name))) return true;
  }
  return false;
}
