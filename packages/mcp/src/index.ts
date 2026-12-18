import { readFile } from 'node:fs/promises';
import {
  Snapshot,
  VERSION,
  combinedNotes,
  readBuilds,
  readProject,
  runChecks,
} from '@keelmark/core';
import { McpServer } from '@modelcontextprotocol/sdk/server/mcp.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import { z } from 'zod';

/**
 * Build the server. Every tool is read-only: the agent fixes, Keelmark checks.
 * Planned tools: get_readiness, list_findings, get_finding,
 * run_check, list_claims, evidence_gaps. Only run_check exists so far.
 */
export function createServer(): McpServer {
  const server = new McpServer({ name: 'keelmark', version: VERSION });

  server.tool(
    'run_check',
    'Run Keelmark release checks on an app project folder (and the newest .ipa/.aab build in it) and list findings, blockers first, plus rules that could not run. Read-only: it never changes the project.',
    {
      projectDir: z
        .string()
        .optional()
        .describe('Absolute path to the app folder (Expo, React Native, Flutter, Swift or Kotlin)'),
      snapshotsPath: z
        .string()
        .optional()
        .describe('Instead of a folder: a JSON file of snapshots'),
    },
    async ({ projectDir, snapshotsPath }) => {
      const error = (text: string) => ({
        isError: true,
        content: [{ type: 'text' as const, text }],
      });
      try {
        if (snapshotsPath) {
          const raw: unknown = JSON.parse(await readFile(snapshotsPath, 'utf8'));
          const result = runChecks(Snapshot.array().parse(raw));
          return { content: [{ type: 'text', text: JSON.stringify(result, null, 2) }] };
        }
        if (!projectDir) return error('Pass projectDir (the app folder) or snapshotsPath.');
        const read = await readProject(projectDir);
        if (read.status === 'failed') return error(read.notes.join(' '));
        const builds = await readBuilds(read.dir, read.app);
        const result = runChecks([...read.snapshots, ...builds.snapshots], undefined, {
          stores: read.stores,
        });
        const notes = combinedNotes(read.notes, builds);
        const payload = { app: read.app, stores: read.stores, notes, ...result };
        return { content: [{ type: 'text', text: JSON.stringify(payload, null, 2) }] };
      } catch (e) {
        return error(`Check failed: ${e instanceof Error ? e.message : String(e)}`);
      }
    },
  );

  return server;
}

export async function startServer(): Promise<void> {
  await createServer().connect(new StdioServerTransport());
}
