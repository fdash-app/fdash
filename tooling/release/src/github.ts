import { execFile } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";
import { promisify } from "node:util";
import {
  filesState,
  type ListedArtifact,
  type ListedJob,
  type ListedRun,
  runOfDev,
  runState,
  runsPath,
} from "./dev-run.ts";
import {
  filesProblem,
  type ListedRelease,
  releaseArguments,
  releaseState,
  type TagRef,
} from "./github-release.ts";
import { packagesOf } from "./packages.ts";
import type { ReleaseTag } from "./release-tag.ts";

/** What the workflow `release.yml` asks GitHub and tells it, through `gh`, which every runner has. */

function variable(name: string): string {
  const value = process.env[name];
  if (value === undefined || value === "")
    throw new Error(`${name} is not set: this command runs in the workflow release.yml`);
  return value;
}

const gh = async (args: readonly string[]): Promise<string> =>
  (await promisify(execFile)("gh", [...args], { maxBuffer: 1 << 26 })).stdout;

const list = async (path: string): Promise<unknown> =>
  JSON.parse(await gh(["api", `repos/${variable("GITHUB_REPOSITORY")}/${path}`]));

const EVERY_MS = 20_000;
/** A push to `main` right after that to `dev` may come before GitHub knows the run. */
const UNTIL_KNOWN_MS = 3 * 60_000;

/** Waits until the run of `dev` for the commit of this workflow has passed and has the files of the releases. */
export async function findDevRun(releases: readonly ReleaseTag[]): Promise<ListedRun> {
  const commit = variable("GITHUB_SHA");
  const started = Date.now();
  for (;;) {
    const { workflow_runs: runs } = (await list(runsPath(commit))) as { workflow_runs: ListedRun[] };
    const run = runOfDev(runs, commit, variable("GITHUB_REPOSITORY"));
    if (run === undefined && Date.now() - started > UNTIL_KNOWN_MS)
      throw new Error(
        `No push to dev ran CI for ${commit}, so nothing was built and checked for it. main moves only forward to a commit that dev was pushed to.`,
      );
    if (run !== undefined) {
      const of = `actions/runs/${String(run.id)}`;
      const { jobs } = (await list(`${of}/jobs?per_page=100`)) as { jobs: ListedJob[] };
      if (runState(run, jobs) === "passed") {
        const { artifacts } = (await list(`${of}/artifacts?per_page=100`)) as { artifacts: ListedArtifact[] };
        const needed = releases.flatMap(({ line, version }) =>
          packagesOf(line, version.text, "stable").map(({ artifact }) => artifact),
        );
        if (filesState(run, needed, artifacts) === "there") return run;
      }
    }
    console.log(run === undefined ? "Waiting for the run of dev to appear" : `Waiting for ${run.html_url}`);
    await sleep(EVERY_MS);
  }
}

/** Makes the release on GitHub, and with it the tag, unless an earlier try did. */
export async function publish(
  release: ReleaseTag,
  files: readonly string[],
  notes: string,
  tags: readonly string[],
): Promise<void> {
  const commit = variable("GITHUB_SHA");
  const problem = filesProblem(release, files);
  if (problem !== undefined) throw new Error(problem);
  const refs = (await list(`git/matching-refs/tags/${release.tag}`)) as TagRef[];
  const releases = (await list("releases?per_page=100")) as ListedRelease[];
  if (releaseState(release.tag, commit, refs, releases) === "done") {
    console.log(`${release.tag} is released already for this commit`);
    return;
  }
  const args = releaseArguments(release, commit, notes, tags, files);
  console.log(await gh([...args, "--repo", variable("GITHUB_REPOSITORY")]));
}
