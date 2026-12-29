import { readdir, readFile } from "node:fs/promises";
import { join } from "node:path";
import { REPOSITORY_ROOT } from "@fdash-app/wit-codegen";
import type { Fingerprint, StoredFingerprint } from "./judge.ts";
import { PLUGIN_VERSIONS, versionFile } from "./stored-fingerprints.ts";

/**
 * The sample screens as the SDK of each released version of the plugin API built them, beside the fingerprint of the
 * version. `desktop-released-screens.spec.ts` uses every one as a user does, which shows that the screens of a plugin that is not
 * built again still work. The samples of a version without a release are the current ones, which the other specs use.
 */
export const keptSamples = (version: string) => versionFile("plugin", version, "js");

const read = (file: string) => readFile(join(REPOSITORY_ROOT, file), "utf8").catch(() => undefined);

export const hasScreens = ({ shape }: Fingerprint) => shape.facts["capability screens"] !== undefined;

/** Every built plugin beside the fingerprints of the plugin API, relative to the repository. */
export async function keptScreens(): Promise<readonly string[]> {
  const files = await readdir(join(REPOSITORY_ROOT, PLUGIN_VERSIONS), { recursive: true });
  return files
    .filter((file) => file.endsWith(".js"))
    .map((file) => `${PLUGIN_VERSIONS}/${file.replaceAll("\\", "/")}`);
}

/** What is wrong with the kept screens. `kept`: every file that is there; `readCode` answers nothing for one that is not. */
export async function screensProblems(
  stored: readonly StoredFingerprint[],
  kept: readonly string[],
  readCode: (file: string) => Promise<string | undefined> = read,
): Promise<readonly string[]> {
  const versions = stored
    .map(({ fingerprint }) => fingerprint)
    .filter((each) => each.released !== null && hasScreens(each))
    .map(({ version }) => version);
  const expected = versions.map(keptSamples);
  const leftOver = kept
    .filter((file) => !expected.includes(file))
    .map((file) => `${file} belongs to no released version that is supported: delete it.`);
  const problems = versions.map(async (version) => {
    const code = await readCode(keptSamples(version));
    if (code === undefined)
      return `${keptSamples(version)} is missing: build it from the tag of its release.`;
    // The SDK writes its version into what the plugin says first.
    const isBuiltForIt = new RegExp(`["'\`]${version.replaceAll(".", "\\.")}["'\`]`).test(code);
    return isBuiltForIt ? undefined : `${keptSamples(version)} is not built for ${version}.`;
  });
  return [...leftOver, ...(await Promise.all(problems)).filter((problem) => problem !== undefined)];
}
