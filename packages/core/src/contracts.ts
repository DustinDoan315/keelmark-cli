/**
 * The five contracts every part of Keelmark is built against.
 * Every source adapter, rule and output builds against these; change them with care.
 */
import type { Finding, Level, Snapshot, Stack, Store } from './model.js';

// 1. Source adapters ---------------------------------------------------------

export type SourceId =
  | 'project'
  | 'app-store-listing'
  | 'asc'
  | 'play'
  | 'eas'
  | 'ipa'
  | 'aab'
  | 'maestro'
  | 'xcresult';

export type Availability =
  | { status: 'ready' }
  /** e.g. reason "No App Store Connect key", fix "keelmark init --asc-key <file>" */
  | { status: 'missing'; reason: string; fix: string }
  | { status: 'locked'; reason: 'pro' };

export interface AdapterResult {
  source: SourceId;
  status: 'ok' | 'partial' | 'failed';
  /** One per store × level the adapter saw. */
  snapshots: Snapshot[];
  /** Shown in the report, e.g. "Play data is 3 days old". */
  notes: string[];
  /** ISO time; drives freshness. */
  readAt: string;
}

export interface SourceAdapter {
  id: SourceId;
  tier: 'free' | 'pro';
  /** Cheap: is this source present and readable right now? */
  detect(ctx: CheckContext): Promise<Availability>;
  /** Read and normalize. Never throws for "not found"; returns a status instead. */
  read(ctx: CheckContext): Promise<AdapterResult>;
}

// 2. Context -------------------------------------------------------------------

export interface AppIdentity {
  name: string;
  stack: Stack;
  iosBundleId?: string;
  androidPackage?: string;
  appleTeamId?: string;
}

export interface SecretStore {
  /** Keychain through the helper on a Mac; KEELMARK_* env vars in CI. */
  get(name: 'asc-key' | 'play-key'): Promise<string | null>;
}

export interface License {
  plan: 'free' | 'trial' | 'pro';
  /** New rule packs and app versions need updates; the app keeps working after this date. */
  updatesUntil?: string;
}

export interface CheckContext {
  projectDir?: string;
  app: AppIdentity;
  /** Decided by storesFor(). */
  stores: Store[];
  secrets: SecretStore;
  /** Absent on Linux, Windows and CI: OCR and AI checks are then "not run". */
  helper?: HelperClient;
  license: License;
  /** Injected so tests are deterministic. */
  clock: () => Date;
}

// 3. Rules ---------------------------------------------------------------------

export interface RuleInput {
  snapshots: Snapshot[];
}

export interface Rule {
  /** Prefix by area: AP (Apple), AN (Android), XS (both stores), MD (metadata), SK (StoreKit), CL (claims); R marks a rule learned from a rejection (AP-R03). */
  id: string;
  title: string;
  stores: Store[];
  /** Levels that must all be present for one of `stores`, or the rule is "not run". Empty: any level. */
  needs: Level[];
  kind: 'deterministic' | 'evidence' | 'ai-suggestion';
  /** Pure: no I/O, no clock reads, no randomness. */
  run(input: RuleInput): Finding[];
}

// 4. Storage -------------------------------------------------------------------

export interface CheckRun {
  id: string;
  app: string;
  startedAt: string;
  exitCode: 0 | 1 | 2;
  sources: Array<{ source: SourceId; status: AdapterResult['status'] | 'locked' | 'missing' }>;
}

export interface SnapshotStore {
  saveSnapshots(snapshots: Snapshot[]): Promise<void>;
  baseline(app: string, store: Store): Promise<Snapshot[] | null>;
  openFindings(app: string): Promise<Finding[]>;
  saveRun(run: CheckRun, findings: Finding[]): Promise<void>;
}

// 5. Swift helper (JSON lines on stdio) ------------------------------------------

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
  text: string;
}

export interface ClaimGuess {
  text: string;
  kind: 'feature' | 'privacy' | 'offline' | 'performance' | 'pricing' | 'opinion';
  testable: boolean;
}

export interface HelperClient {
  ocr(imagePath: string): Promise<{ text: string; boxes: Box[] }>;
  /** null when Foundation Models is unavailable (macOS < 26, Apple Intelligence off). */
  classifyClaim(text: string): Promise<ClaimGuess | null>;
  keychainGet(service: string): Promise<string | null>;
  /** Used by `keelmark init` to save store keys; never called in CI. */
  keychainSet(service: string, value: string): Promise<void>;
  entitlements(appPath: string): Promise<Record<string, unknown>>;
}
