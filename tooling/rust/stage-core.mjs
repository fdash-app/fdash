// What the image and the desktop app ship of the Rust core, for `stage-runtime.mjs --rust-core <folder>`: the release
// executable (build-release.mjs), on Windows with the clipboard helper, and the licence texts (release-licences.mjs, which has to run before).
// `node tooling/rust/stage-core.mjs` fills `.test-tmp/rust-core`.
import { copyFileSync, cpSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { emptyOutputFolder } from "../release/src/output-folder.ts";
import { buildRelease, releaseHelpers } from "./build-release.mjs";
import { coreLicences } from "./release-licences.mjs";

/** Fills `.test-tmp/rust-core` and answers its path. */
export async function stageRustCore(repo) {
  const executable = await buildRelease(repo);
  const out = await emptyOutputFolder(join(repo, ".test-tmp/rust-core"), repo);
  for (const file of [executable, ...releaseHelpers(repo)]) copyFileSync(file, join(out, basename(file)));
  cpSync(coreLicences(repo), out, { recursive: true });
  return out;
}

if (process.argv[1] !== undefined && resolve(process.argv[1]) === fileURLToPath(import.meta.url))
  await stageRustCore(fileURLToPath(new URL("../..", import.meta.url)));
