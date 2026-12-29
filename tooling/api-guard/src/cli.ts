import { execFile } from "node:child_process";
import { join } from "node:path";
import { parseArgs, promisify } from "node:util";
import { REPOSITORY_ROOT } from "@fdash-app/wit-codegen";
import type { Fingerprint } from "./judge.ts";
import { markReleased } from "./released-with.ts";
import { deleteFingerprint, readApis, readFingerprints, writeFingerprint } from "./stored-fingerprints.ts";
import { renotedOf, type Update, updateOf } from "./update.ts";

/**
 * `pnpm api:update`: writes the fingerprints of the plugin API and the HTTP API (docs/testing.md "Fingerprints of
 * the APIs"). `--released v0.9.0` marks instead what came out with that release, after which it never changes
 * (`released-with.ts`); `pnpm release:raise` calls it.
 * `--notation` writes the last released ones again after an upgrade of zod or TypeScript that changed only how they
 * are written, and refuses any change that a rule knows.
 */
const USAGE = "Usage: pnpm api:update [--released <tag> | --notation]";

async function main(argv: string[]): Promise<void> {
  const options = { released: { type: "string" }, notation: { type: "boolean" } } as const;
  const { released, notation = false } = parseArgs({ args: argv, options }).values;
  if (released !== undefined && notation) throw new Error(USAGE);
  if (released !== undefined) return report(await markReleased(released));
  if (notation) return report(await writtenAnew());
  // Both first: a refusal leaves everything as it was.
  const updates: [string, Update][] = [];
  for (const [name, api] of Object.entries(await readApis()))
    updates.push([name, updateOf(api, await readFingerprints(name))]);
  const written: string[] = [];
  for (const [name, { remove, write }] of updates) {
    for (const version of remove) await deleteFingerprint(name, version);
    if (write !== undefined) written.push(await writeFingerprint(name, write));
  }
  await report(written);
}

async function writtenAnew(): Promise<readonly string[]> {
  const fingerprints: [string, Fingerprint][] = [];
  for (const [name, api] of Object.entries(await readApis())) {
    const fingerprint = renotedOf(api, await readFingerprints(name));
    if (fingerprint !== undefined) fingerprints.push([name, fingerprint]);
  }
  return Promise.all(fingerprints.map(([name, fingerprint]) => writeFingerprint(name, fingerprint)));
}

async function report(written: readonly string[]): Promise<void> {
  if (written.length > 0) {
    // Started through Node: the command of pnpm is a script on Windows, which `execFile` cannot start.
    const biome = join(REPOSITORY_ROOT, "node_modules", "@biomejs", "biome", "bin", "biome");
    await promisify(execFile)(process.execPath, [biome, "format", "--write", ...written], {
      cwd: REPOSITORY_ROOT,
    });
  }
  process.stdout.write(`${written.length === 0 ? "Nothing to write" : written.join("\n")}\n`);
}

try {
  await main(process.argv.slice(2));
} catch (error) {
  process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
  process.exitCode = 1;
}
