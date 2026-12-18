import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { homedir, platform } from 'node:os';
import { dirname, join } from 'node:path';
import { verifyLicence } from '@keelmark/licence';
import type { Command } from 'commander';

/** Where the key is kept: next to the local database, never in the repo's .keelmark/. */
export function licencePath(): string {
  const home = homedir();
  if (process.env.KEELMARK_HOME) return join(process.env.KEELMARK_HOME, 'licence.key');
  switch (platform()) {
    case 'darwin':
      return join(home, 'Library', 'Application Support', 'Keelmark', 'licence.key');
    case 'win32':
      return join(
        process.env.LOCALAPPDATA ?? join(home, 'AppData', 'Local'),
        'Keelmark',
        'licence.key',
      );
    default:
      return join(
        process.env.XDG_DATA_HOME ?? join(home, '.local', 'share'),
        'keelmark',
        'licence.key',
      );
  }
}

/** The key from KEELMARK_LICENCE (CI) or the saved file. */
export async function readLicence(): Promise<string | null> {
  if (process.env.KEELMARK_LICENCE) return process.env.KEELMARK_LICENCE.trim();
  try {
    return (await readFile(licencePath(), 'utf8')).trim();
  } catch {
    return null;
  }
}

const allowTest = () => process.env.KEELMARK_ALLOW_TEST_LICENCE === '1';

export function registerLicenceCommands(program: Command, fail: (message: string) => void): void {
  const licence = program.command('licence').description('Activate or show your Pro licence');

  licence
    .command('activate <key>')
    .description('Check a licence key offline and save it on this machine')
    .action(async (key: string) => {
      const result = await verifyLicence(key, { allowTest: allowTest() });
      if (!result.valid) {
        fail(`Licence not activated: ${result.reason}.`);
        return;
      }
      const file = licencePath();
      await mkdir(dirname(file), { recursive: true });
      await writeFile(file, `${key.trim()}\n`, { mode: 0o600 });
      const { plan, email, updatesUntil } = result.licence;
      console.log(`Keelmark ${plan === 'pro' ? 'Pro' : 'Agency'} activated for ${email}.`);
      console.log(`Updates included until ${updatesUntil.slice(0, 10)}. Saved to ${file}`);
    });

  licence
    .command('status')
    .description('Show the licence on this machine')
    .action(async () => {
      const key = await readLicence();
      if (!key) {
        console.log('Free plan. Activate Pro with: keelmark licence activate <key>');
        return;
      }
      const result = await verifyLicence(key, { allowTest: allowTest() });
      if (!result.valid) {
        fail(`The saved licence is not valid: ${result.reason}.`);
        return;
      }
      const { plan, email, updatesUntil, founding } = result.licence;
      const label = plan === 'pro' ? 'Pro' : 'Agency';
      console.log(`${label}${founding ? ' (founding)' : ''} · ${email}`);
      console.log(
        result.updatesActive
          ? `Updates included until ${updatesUntil.slice(0, 10)}`
          : `Updates ended ${updatesUntil.slice(0, 10)}. Pro keeps working; renew for new rules.`,
      );
    });
}
