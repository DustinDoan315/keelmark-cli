import type { Rule } from './contracts.js';
import type { Finding, Level, Snapshot, Store } from './model.js';
import { builtInRules } from './rules.js';

export interface NotRun {
  ruleId: string;
  /** What no snapshot provided, e.g. ["ios submitted-build"]. */
  missing: string[];
}

export interface CheckResult {
  findings: Finding[];
  blockers: number;
  warnings: number;
  rulesRun: number;
  /** Rules skipped because a level they need is missing. Never counted as passed. */
  notRun: NotRun[];
  /** 0 ready · 1 an open blocker · 2 nothing could be checked. */
  exitCode: 0 | 1 | 2;
}

/** Later levels are closer to what the store sees; a finding is reported at the latest one. */
const LEVEL_ORDER: Level[] = ['project', 'local-build', 'submitted-build', 'store-data'];

/**
 * Run rules over snapshots: steps 4 and 6 of the check flow (run rules, report).
 * Reading sources and reconciling with saved findings happen outside this function.
 * Pass the app's `stores` (from storesFor) so rules for other stores are left out.
 */
export function runChecks(
  snapshots: Snapshot[],
  rules: Rule[] = builtInRules,
  options: { stores?: Store[] } = {},
): CheckResult {
  const byId = new Map<string, Finding>();
  const notRun: NotRun[] = [];
  let rulesRun = 0;

  for (const rule of rules) {
    // A rule for a store the app doesn't ship to doesn't apply; it's neither run nor "not run".
    if (options.stores && !rule.stores.some((s) => options.stores?.includes(s))) continue;
    const missing = missingInputs(rule, snapshots);
    if (missing) {
      notRun.push({ ruleId: rule.id, missing });
      continue;
    }
    rulesRun++;
    for (const finding of rule.run({ snapshots })) {
      const seen = byId.get(finding.id);
      if (!seen || rankLevel(finding.level) > rankLevel(seen.level)) byId.set(finding.id, finding);
    }
  }

  const findings = [...byId.values()].sort(
    (a, b) => rankSeverity(a) - rankSeverity(b) || a.id.localeCompare(b.id),
  );
  const open = findings.filter((f) => f.state === 'open' || f.state === 'awaiting-proof');
  const blockers = open.filter((f) => f.severity === 'blocker').length;
  const warnings = open.filter((f) => f.severity === 'warning').length;
  const exitCode = rulesRun === 0 ? 2 : blockers > 0 ? 1 : 0;
  return { findings, blockers, warnings, rulesRun, notRun, exitCode };
}

/**
 * A rule runs when, for at least one of its stores, every level it needs has a snapshot
 * (a rule that needs no particular level runs when the store has any snapshot).
 * Returns what is missing for the closest store, e.g. ["ios submitted-build"], or null when it can run.
 */
function missingInputs(rule: Rule, snapshots: Snapshot[]): string[] | null {
  let best: string[] | null = null;
  for (const store of rule.stores) {
    const missing =
      rule.needs.length === 0
        ? snapshots.some((s) => s.store === store)
          ? []
          : [`${store} snapshot`]
        : rule.needs.filter((level) => !has(snapshots, store, level)).map((l) => `${store} ${l}`);
    if (missing.length === 0) return null;
    if (!best || missing.length < best.length) best = missing;
  }
  return best ?? ['a store'];
}

function has(snapshots: Snapshot[], store: Store, level: Level): boolean {
  return snapshots.some((s) => s.store === store && s.level === level);
}

function rankLevel(level: Level): number {
  return LEVEL_ORDER.indexOf(level);
}

function rankSeverity(f: Finding): number {
  return f.severity === 'blocker' ? 0 : 1;
}
