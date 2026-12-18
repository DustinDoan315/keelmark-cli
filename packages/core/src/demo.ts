import { Snapshot } from './model.js';

/**
 * A made-up app ("Glimpsed 1.4") with a planted problem, so `keelmark check --demo` works
 * with no project, keys or network. The shipped build's permission text drifted from the
 * project (Expo's default string), which App Review rejects. Mirrors examples/glimpsed-1.4.snapshots.json.
 */
export const DEMO_SNAPSHOTS: Snapshot[] = Snapshot.array().parse([
  {
    app: 'glimpsed',
    store: 'ios',
    level: 'project',
    version: '1.4',
    capturedAt: '2026-11-27T00:00:00Z',
    permissions: [
      {
        key: 'NSPhotoLibraryUsageDescription',
        purpose: 'Glimpsed reads your screenshots so you can search their text.',
        locale: 'en',
      },
    ],
    sdks: ['@sentry/react-native', 'posthog-react-native'],
  },
  {
    app: 'glimpsed',
    store: 'ios',
    level: 'submitted-build',
    version: '1.4',
    build: '82',
    runtimeVersion: '1.4.0',
    updateId: '7c1e',
    capturedAt: '2026-11-27T00:00:00Z',
    permissions: [
      {
        key: 'NSPhotoLibraryUsageDescription',
        purpose: 'Allow $(PRODUCT_NAME) to access your photos',
        locale: 'en',
      },
    ],
    sdks: ['@sentry/react-native', 'posthog-react-native'],
  },
]);
