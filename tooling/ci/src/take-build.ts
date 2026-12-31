import { createHash } from "node:crypto";
import { artifactsNamed, isTrustedRun, type Repository } from "./built-answers.ts";
import { type BuiltFiles, builtFiles, missingFiles } from "./built-files.ts";

/** How many runs that offer the same build are tried before compiling. */
const TRIES = 5;

export interface Wanted {
  /** The name of the artifact with the files. */
  readonly name: string;
  /** Names the content it was built from: a run that has it uploaded the artifact `built-<key>` beside it. */
  readonly key: string;
}

export interface BuildSources {
  /** A JSON answer of the API, by the path below the repository. */
  get(path: string): Promise<unknown>;
  /** The zip of an artifact. */
  download(id: number): Promise<Uint8Array>;
  /** Unzips `archive` out of the zip and lists it; `keep` moves it to where the job wants it. */
  unpack(
    zip: Uint8Array,
    archive: string,
  ): Promise<{ readonly listing: readonly string[]; keep(): Promise<void> }>;
}

async function takeFrom(
  run: number,
  name: string,
  built: BuiltFiles,
  repository: Repository,
  sources: BuildSources,
): Promise<void> {
  if (!isTrustedRun(await sources.get(`actions/runs/${run}`), repository))
    throw new Error("it is not a push or manual run of ci.yml of this repository");
  const listed = await sources.get(`actions/runs/${run}/artifacts?name=${encodeURIComponent(name)}`);
  const [file] = artifactsNamed(listed, name, repository);
  if (file === undefined) throw new Error(`it has no artifact ${name} any more`);
  if (!file.digest.startsWith("sha256:")) throw new Error("GitHub gives no digest of it");
  const zip = await sources.download(file.id);
  const digest = `sha256:${createHash("sha256").update(zip).digest("hex")}`;
  if (digest !== file.digest) throw new Error(`the download has ${digest}, not ${file.digest}`);
  const unpacked = await sources.unpack(zip, built.archive);
  const missing = missingFiles(built, unpacked.listing);
  if (missing.length > 0) throw new Error(`the archive lacks ${missing.join(", ")}`);
  await unpacked.keep();
}

/**
 * Takes the build of the same content that another run finished, on any branch. Answers the run it is from, or nothing:
 * then the job compiles, which is always right.
 */
export async function takeBuild(
  { name, key }: Wanted,
  repository: Repository,
  sources: BuildSources,
  say: (line: string) => void,
): Promise<number | undefined> {
  try {
    const built = builtFiles(name);
    const pointer = `built-${key}`;
    const listed = await sources.get(`actions/artifacts?name=${encodeURIComponent(pointer)}&per_page=100`);
    for (const { run } of artifactsNamed(listed, pointer, repository).slice(0, TRIES)) {
      try {
        await takeFrom(run, name, built, repository, sources);
        say(`Taken: ${name} as run ${run} built it (${pointer})`);
        return run;
      } catch (error) {
        say(`Not from run ${run}: ${String(error)}`);
      }
    }
    say(`Nothing to take for ${pointer}, so it is compiled`);
  } catch (error) {
    say(`::warning::No answer about ${name}, so it is compiled: ${String(error)}`);
  }
  return undefined;
}
