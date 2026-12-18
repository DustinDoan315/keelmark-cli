#!/usr/bin/env node
import { readFile } from 'node:fs/promises';
import {
  type CheckResult,
  DEMO_SNAPSHOTS,
  STACK_LABEL,
  Snapshot,
  type Store,
  VERSION,
  combinedNotes,
  readBuilds,
  readProject,
  runChecks,
} from '@keelmark/core';
import { Command } from 'commander';
import pc from 'picocolors';
import { registerInitCommand } from './init.js';
import { registerLicenceCommands } from './licence.js';

const program = new Command()
  .name('keelmark')
  .description('Know what changed before App Review does.')
  .version(VERSION);

interface CheckOptions {
  project?: string;
  ipa?: string;
  aab?: string;
  builds?: boolean;
  snapshots?: string;
  demo?: boolean;
  ci?: boolean;
  json?: boolean;
}

program
  .command('check')
  .description(
    'Check the app in this folder. Exit 0 ready, 1 open blocker, 2 the run failed or nothing was checked',
  )
  .option('--project <dir>', 'the app folder (default: the current folder)')
  .option('--ipa <file>', 'the iOS build to check (default: the newest .ipa in the project)')
  .option('--aab <file>', 'the Android build to check (default: the newest .aab in the project)')
  .option('--no-builds', "don't look for build files, check the project only")
  .option(
    '--demo',
    'try it on a built-in sample app with a planted problem (no project or keys needed)',
  )
  .option('--snapshots <file>', 'check snapshots from a JSON file instead of a project')
  .option('--ci', 'plain output for CI logs, no colour')
  .option('--json', 'print the result as JSON')
  .action(async (opts: CheckOptions) => {
    const c = pc.createColors(!opts.ci && !opts.json && pc.isColorSupported);
    const say = (line: string) => {
      if (!opts.json) console.log(line);
    };

    let snapshots: Snapshot[];
    let stores: Store[] | undefined;
    if (opts.demo) {
      say(c.dim('Demo: a sample app, Glimpsed 1.4, with a planted problem.\n'));
      snapshots = DEMO_SNAPSHOTS;
      stores = ['ios'];
    } else if (opts.snapshots) {
      try {
        const raw: unknown = JSON.parse(await readFile(opts.snapshots, 'utf8'));
        snapshots = Snapshot.array().parse(raw);
      } catch (error) {
        fail(`Could not read ${opts.snapshots}: ${describe(error)}`);
        return;
      }
    } else {
      const read = await readProject(opts.project ?? process.cwd());
      if (read.status === 'failed') {
        fail(read.notes[0] ?? 'Could not read the project.');
        return;
      }
      const storeNames = read.stores
        .filter((s) => s !== 'both')
        .map((s) => (s === 'ios' ? 'iOS' : 'Android'))
        .join(' + ');
      say(
        `${c.bold(read.app.name)} ${c.dim(`· ${STACK_LABEL[read.app.stack]} · ${storeNames} · project folder`)}`,
      );
      const builds = await readBuilds(read.dir, read.app, {
        ...(opts.ipa ? { ipa: opts.ipa } : {}),
        ...(opts.aab ? { aab: opts.aab } : {}),
        autoFind: opts.builds !== false,
      });
      if (builds.errors.length > 0) {
        fail(builds.errors.join('\n'));
        return;
      }
      for (const note of combinedNotes(read.notes, builds)) say(c.dim(`note: ${note}`));
      say('');
      snapshots = [...read.snapshots, ...builds.snapshots];
      stores = read.stores;
    }

    const result = runChecks(snapshots, undefined, stores ? { stores } : {});
    if (opts.json) console.log(JSON.stringify(result, null, 2));
    else printReport(result, c);
    process.exitCode = result.exitCode;
  });

function printReport(result: CheckResult, c: ReturnType<typeof pc.createColors>): void {
  for (const f of result.findings) {
    const badge = f.severity === 'blocker' ? c.red('BLOCKER') : c.yellow('WARNING');
    console.log(`${badge} ${c.dim(`[${f.store} · ${f.level}]`)} ${f.title}`);
    console.log(`  ${c.dim('closes when:')} ${f.closesWhen}`);
  }
  for (const n of result.notRun) {
    const needsBuild = n.missing.some((m) => m.endsWith('build'));
    const hint = needsBuild ? ' · put an .ipa/.aab in the project folder, or pass --ipa/--aab' : '';
    console.log(
      `${c.dim('NOT RUN')} ${n.ruleId} ${c.dim(`missing ${n.missing.join(' + ')}${hint}`)}`,
    );
  }
  const summary = `${plural(result.blockers, 'blocker')} · ${plural(result.warnings, 'warning')} · ${plural(result.rulesRun, 'rule')} run, ${result.notRun.length} not run`;
  const verdict =
    result.exitCode === 2
      ? c.red(`Nothing checked · ${summary}`)
      : result.exitCode === 1
        ? c.red(`Not ready · ${summary}`)
        : c.green(`Ready · ${summary}`);
  console.log(verdict);
}

function plural(n: number, word: string): string {
  return `${n} ${word}${n === 1 ? '' : 's'}`;
}

program
  .command('mcp')
  .description('Start the read-only MCP server on stdio (see @keelmark/mcp)')
  .action(async () => {
    const { startServer } = await import('@keelmark/mcp');
    await startServer();
  });

registerInitCommand(program, fail);
registerLicenceCommands(program, fail);

/** Exit 2 means the run itself failed, so CI never mistakes it for an open blocker (exit 1). */
function fail(message: string): void {
  console.error(`keelmark: ${message}`);
  process.exitCode = 2;
}

function describe(error: unknown): string {
  if (error instanceof Error) return error.message.split('\n')[0] ?? error.name;
  return String(error);
}

try {
  await program.parseAsync();
} catch (error) {
  fail(describe(error));
}
