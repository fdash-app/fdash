import { execFile } from "node:child_process";
import { mkdir, rm, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { promisify } from "node:util";
import { withoutRepository } from "@fdash-app/release";
import { REPOSITORY_ROOT } from "@fdash-app/wit-codegen";
import { CURRENT } from "./component-seal.ts";
import type { Fingerprint, StoredFingerprint } from "./judge.ts";
import { keptComponent } from "./kept-components.ts";
import { hasScreens, keptSamples } from "./kept-screens.ts";
import { readApis, readFingerprints, versionFile, writeFingerprint } from "./stored-fingerprints.ts";

/**
 * The fingerprints that came out with the release `tag` and that no earlier one has, with its mark. `then` are the files of the tag;
 * those of a line that was dropped since then are left out.
 */
export function newlyReleased(
  tag: string,
  then: readonly StoredFingerprint[],
  now: readonly StoredFingerprint[],
): readonly Fingerprint[] {
  const folders = new Set(now.map(({ folder }) => folder));
  const marked = new Set(
    now.flatMap(({ fingerprint }) => (fingerprint.released === null ? [] : [fingerprint.version])),
  );
  return then
    .filter(
      ({ folder, fingerprint }) =>
        fingerprint.released === null && folders.has(folder) && !marked.has(fingerprint.version),
    )
    .map(({ fingerprint }) => ({ ...fingerprint, released: tag }));
}

/**
 * Marks what came out with a release, and keeps the WebAssembly test plugin and the sample screens of that release beside the
 * fingerprint of the plugin API (ADR-0048). All of it is taken from the tag, so whatever changed since is not in it.
 */
export async function markReleased(tag: string): Promise<readonly string[]> {
  const written: string[] = [];
  for (const name of Object.keys(await readApis())) {
    const then = await fingerprintsAt(tag, name);
    for (const fingerprint of newlyReleased(tag, then, await readFingerprints(name))) {
      written.push(await writeFingerprint(name, fingerprint));
      if (name !== "plugin") continue;
      await write(keptComponent(fingerprint.version), await git("show", `${tag}:${CURRENT}`));
      if (hasScreens(fingerprint)) await buildSamples(tag, keptSamples(fingerprint.version));
    }
  }
  return written;
}

const write = async (file: string, content: Uint8Array) => {
  await mkdir(dirname(join(REPOSITORY_ROOT, file)), { recursive: true });
  await writeFile(join(REPOSITORY_ROOT, file), content);
};

const run = promisify(execFile);
const git = async (...args: string[]): Promise<Buffer> =>
  (
    await run("git", args, {
      cwd: REPOSITORY_ROOT,
      env: withoutRepository(process.env),
      encoding: "buffer",
      maxBuffer: 1 << 26,
    })
  ).stdout;

async function fingerprintsAt(tag: string, name: string): Promise<readonly StoredFingerprint[]> {
  const folder = dirname(dirname(versionFile(name, "0.0.0", "json")));
  const listed = (await git("ls-tree", "-r", "--name-only", tag, "--", folder)).toString();
  const files = listed.split("\n").filter((file) => file.endsWith(".json"));
  return Promise.all(
    files.map(async (file) => ({
      folder: dirname(file).slice(folder.length + 1),
      fingerprint: JSON.parse((await git("show", `${tag}:${file}`)).toString()) as Fingerprint,
    })),
  );
}

/** Builds the sample screens with the SDK of the tag, in a checkout of its own. */
async function buildSamples(tag: string, file: string): Promise<void> {
  const checkout = join(REPOSITORY_ROOT, ".test-tmp", `release-${tag}`);
  // Never through git, which could follow the links in `node_modules`.
  const remove = async () => {
    await rm(checkout, { recursive: true, force: true });
    await git("worktree", "prune");
  };
  await remove();
  try {
    await git("worktree", "add", "--detach", checkout, tag);
    const shell = process.platform === "win32";
    await run("pnpm", ["install", "--frozen-lockfile", "--prefer-offline", "--ignore-scripts"], {
      cwd: checkout,
      shell,
    });
    const code = join(REPOSITORY_ROOT, file);
    await run(process.execPath, ["tooling/sample-screens/build.mjs", "--code", code], { cwd: checkout });
  } finally {
    await remove();
  }
}
