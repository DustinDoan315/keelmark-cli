import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { type ProjectRead, STACK_LABEL, readProject } from '@keelmark/core';
import type { Command } from 'commander';
import pc from 'picocolors';

const STORE_LABEL = { ios: 'iOS', android: 'Android', both: 'both' } as const;

/** `keelmark init`: detect the app, show what Keelmark can read, save `.keelmark/app.yaml`. */
export function registerInitCommand(program: Command, fail: (message: string) => void): void {
  program
    .command('init [dir]')
    .description('Find the app in a folder (default: here) and save .keelmark/app.yaml')
    .option('--force', 'rewrite .keelmark/app.yaml if it exists')
    .action(async (dir: string | undefined, opts: { force?: boolean }) => {
      const read = await readProject(dir ?? process.cwd());
      if (read.status === 'failed') {
        fail(read.notes[0] ?? 'Could not read the project.');
        return;
      }
      printSummary(read);

      const file = join(read.dir, '.keelmark', 'app.yaml');
      await mkdir(join(read.dir, '.keelmark'), { recursive: true });
      try {
        await writeFile(file, appYaml(read), { flag: opts.force ? 'w' : 'wx' });
        console.log(`\nSaved .keelmark/app.yaml ${pc.dim('(commit it; it holds no secrets)')}`);
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== 'EEXIST') throw error;
        console.log(`\nKept the existing .keelmark/app.yaml ${pc.dim('(--force rewrites it)')}`);
      }
      console.log(`Next: ${pc.bold('keelmark check')}`);
    });
}

function printSummary(read: ProjectRead): void {
  const stores = read.stores.filter((s) => s !== 'both');
  console.log(`Found ${pc.bold(read.app.name)} ${pc.dim(`(${STACK_LABEL[read.app.stack]})`)}`);
  console.log(
    `  Stores    ${stores.map((s) => STORE_LABEL[s]).join(', ') || pc.yellow('none found')}`,
  );
  for (const snap of read.snapshots) {
    const id = snap.store === 'ios' ? read.app.iosBundleId : read.app.androidPackage;
    const what = snap.store === 'ios' ? 'purpose strings' : 'permissions';
    const count = snap.permissions.length;
    console.log(
      `  ${STORE_LABEL[snap.store].padEnd(9)} ${id ?? pc.dim('no ID found')} · ${count} ${what}`,
    );
  }
  for (const note of read.notes) console.log(pc.dim(`  note: ${note}`));
}

function appYaml(read: ProjectRead): string {
  const q = (s: string) => JSON.stringify(s);
  const lines = [
    '# Keelmark app settings. Commit this file; it holds no secrets.',
    `name: ${q(read.app.name)}`,
    `stack: ${read.app.stack}`,
    `stores: [${read.stores.filter((s) => s !== 'both').join(', ')}]`,
  ];
  if (read.app.iosBundleId) lines.push('ios:', `  bundleId: ${q(read.app.iosBundleId)}`);
  if (read.app.androidPackage) lines.push('android:', `  package: ${q(read.app.androidPackage)}`);
  return `${lines.join('\n')}\n`;
}
