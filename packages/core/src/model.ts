import { z } from 'zod';

/** Stores Keelmark checks. "both" is for cross-store checks (same version, price parity). */
export const Store = z.enum(['ios', 'android', 'both']);
export type Store = z.infer<typeof Store>;

/** Where a fact was read. Findings say which level they need before they can close. */
export const Level = z.enum(['project', 'local-build', 'submitted-build', 'store-data']);
export type Level = z.infer<typeof Level>;

export const Stack = z.enum([
  'expo',
  'react-native',
  'flutter',
  'kmp',
  'swift',
  'kotlin',
  'unknown',
]);
export type Stack = z.infer<typeof Stack>;

export const Severity = z.enum(['blocker', 'warning']);
export type Severity = z.infer<typeof Severity>;

export const FindingState = z.enum(['open', 'awaiting-proof', 'intended', 'closed']);
export type FindingState = z.infer<typeof FindingState>;

/** A permission the app asks for, normalized across iOS purpose strings and Android manifest entries. */
export const Permission = z.object({
  /** iOS Info.plist key (NSCameraUsageDescription) or Android permission (android.permission.CAMERA). */
  key: z.string(),
  /** The text users see. Android permissions have none. */
  purpose: z.string().optional(),
  locale: z.string().default('en'),
});
export type Permission = z.infer<typeof Permission>;

/** Everything Keelmark knows about one store at one level, at one moment. */
export const Snapshot = z.object({
  app: z.string(),
  store: Store,
  level: Level,
  version: z.string().optional(),
  build: z.string().optional(),
  /** Expo runtime version and EAS Update ID. Together with build, the evidence key. */
  runtimeVersion: z.string().optional(),
  updateId: z.string().optional(),
  permissions: z.array(Permission).default([]),
  /** Native SDKs found in the project or build, e.g. "@sentry/react-native". */
  sdks: z.array(z.string()).default([]),
  capturedAt: z.string(),
});
export type Snapshot = z.infer<typeof Snapshot>;

export const Finding = z.object({
  /** Stable key: rule + store + subject. The same problem keeps the same ID across runs. */
  id: z.string(),
  ruleId: z.string(),
  severity: Severity,
  store: Store,
  level: Level,
  title: z.string(),
  /** What proof closes this finding. Shown to the user and to agents. */
  closesWhen: z.string(),
  state: FindingState.default('open'),
  /** Deterministic findings can block a release; AI suggestions never do. */
  source: z.enum(['deterministic', 'evidence', 'ai-suggestion']),
});
export type Finding = z.infer<typeof Finding>;
