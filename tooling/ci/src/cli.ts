import { execFile } from "node:child_process";
import { appendFile } from "node:fs/promises";
import { promisify } from "node:util";
import { buildSources } from "./build-sources.ts";
import { parseTree, type TreeFile } from "./content-hash.ts";
import { RUNNERS } from "./gated-jobs.ts";
import { makePlan, type Plan, planSummary } from "./plan.ts";
import { type Images, parseEntries, provesPass } from "./records.ts";
import { takeBuild } from "./take-build.ts";
import { type JobResults, verdictProblems } from "./verdict.ts";

const USAGE =
  "Usage: node tooling/ci/src/cli.ts plan | verdict | take <artifact> <key> <folder> (in ci.yml, which sets the variables)";

function variable(name: string): string {
  const value = process.env[name];
  if (value === undefined || value === "") throw new Error(`${name} is not set`);
  return value;
}

/** Asks GitHub for a record. Without an answer the part runs, which is always right. */
async function hasPassed(key: string): Promise<boolean> {
  const url = `${variable("GITHUB_API_URL")}/repos/${variable("GITHUB_REPOSITORY")}/actions/caches`;
  try {
    const response = await fetch(`${url}?${new URLSearchParams({ key, per_page: "100" })}`, {
      headers: { authorization: `Bearer ${variable("GH_TOKEN")}`, accept: "application/vnd.github+json" },
      signal: AbortSignal.timeout(20_000),
    });
    if (!response.ok) throw new Error(`GitHub answered ${response.status}`);
    return provesPass(parseEntries(await response.json()), key);
  } catch (error) {
    console.log(`::warning::No answer about ${key}, so it runs: ${String(error)}`);
    return false;
  }
}

/** The image of each runner, from the job `images`. */
function images(): Images {
  const found = JSON.parse(variable("IMAGES")) as Partial<Images>;
  for (const runner of Object.keys(RUNNERS) as (keyof Images)[])
    if (!found[runner]) throw new Error(`Nobody told the image of ${runner}`);
  return found as Images;
}

/** The commit and not the folder: this is what every job checks out. */
async function treeOfCommit(): Promise<readonly TreeFile[]> {
  const args = ["ls-tree", "-r", "-z", "HEAD"];
  return parseTree((await promisify(execFile)("git", args, { maxBuffer: 1 << 26 })).stdout);
}

async function plan(): Promise<void> {
  const made = await makePlan(
    await treeOfCommit(),
    images(),
    {
      name: variable("GITHUB_EVENT_NAME"),
      ref: variable("GITHUB_REF"),
      hasPackages: (process.env.UNRELEASED ?? "") !== "",
    },
    hasPassed,
  );
  await appendFile(variable("GITHUB_OUTPUT"), `plan=${JSON.stringify(made)}\n`);
  const summary = planSummary(made);
  await appendFile(variable("GITHUB_STEP_SUMMARY"), summary);
  console.log(summary);
}

function verdict(): void {
  const results = JSON.parse(variable("NEEDS")) as JobResults;
  // Empty when the job that plans failed.
  const text = process.env.PLAN ?? "";
  const problems = verdictProblems(results, text === "" ? undefined : (JSON.parse(text) as Plan));
  for (const problem of problems) console.log(`::error::${problem}`);
  if (problems.length > 0) process.exitCode = 1;
  else console.log("Every job passed, now or before with the same content");
}

/** Takes what another run built of the same content (.github/actions/take-build). Never fails: then the job compiles. */
async function take(name: string, key: string, folder: string): Promise<void> {
  const repository = { name: variable("GITHUB_REPOSITORY"), id: Number(variable("GITHUB_REPOSITORY_ID")) };
  const api = `${variable("GITHUB_API_URL")}/repos/${repository.name}`;
  const sources = buildSources(api, variable("GH_TOKEN"), folder);
  const run = await takeBuild({ name, key }, repository, sources, (line) => console.log(line));
  await appendFile(variable("GITHUB_OUTPUT"), `hit=${run !== undefined}\n`);
}

const [command, ...args] = process.argv.slice(2);
if (command === "plan") await plan();
else if (command === "verdict") verdict();
else if (command === "take" && args.length === 3) await take(...(args as [string, string, string]));
else {
  console.error(USAGE);
  process.exitCode = 64;
}
