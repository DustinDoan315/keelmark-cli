import type { Stack, Store } from './model.js';

export interface ProjectLayout {
  stack: Stack;
  hasIosFolder: boolean;
  hasAndroidFolder: boolean;
  /** Platforms listed in app.json / app.config (Expo). Undefined when not set. */
  configuredPlatforms?: Array<'ios' | 'android'>;
}

/**
 * The stack decides which stores Keelmark checks.
 * Expo, React Native, Flutter and KMP: iOS + Android, as configured.
 * Swift: iOS only. Kotlin: Android only.
 */
export function storesFor(layout: ProjectLayout): Store[] {
  switch (layout.stack) {
    case 'swift':
      return ['ios'];
    case 'kotlin':
      return ['android'];
    case 'expo': {
      const configured = layout.configuredPlatforms ?? ['ios', 'android'];
      return withBoth(configured);
    }
    case 'react-native':
    case 'flutter':
    case 'kmp': {
      const found: Array<'ios' | 'android'> = [];
      if (layout.hasIosFolder) found.push('ios');
      if (layout.hasAndroidFolder) found.push('android');
      return withBoth(found);
    }
    default:
      return [];
  }
}

/** "both" checks (same version, price parity) only run when both stores exist. */
function withBoth(platforms: Array<'ios' | 'android'>): Store[] {
  const stores: Store[] = [...platforms];
  if (platforms.includes('ios') && platforms.includes('android')) stores.push('both');
  return stores;
}
