// Startup measurement (brief 14 item 9: "Measure startup in CI from M6 onwards (time to first
// listing) so regressions are visible"; docs/testing.md "Startup measurement").
//
// Starts the core several times, each time with a fresh configuration folder as on a first start: the
// release build, which it makes first. It needs `tsc -b` and the built web app
// (`pnpm --filter @fdash-app/web build`). It measures:
//   - health: from spawning the process to the first `GET /api/v1/health` answering 200;
//   - first listing: from spawning to the first complete listing of a 10,000-entry folder;
//   - web first listing: from loading the app's address in Chromium to the frame that draws the
//     first file of the same folder (`measure-web.mjs`); the server is up and has listed the folder
//     once by then, so this is the web's own part: loading the page, starting the app, fetching the
//     listing and drawing it. Needs Chromium (`pnpm exec playwright install chromium`);
//   - stop: from SIGTERM to the process exit (it must exit with code 0). Not on Windows, which has
//     no SIGTERM: there the signal ends the process at once.
// It reports the median of each (robust against CI noise, like the timing tests), writes a table to
// the GitHub job summary when GITHUB_STEP_SUMMARY is set, and fails when a median exceeds its
// budget.
//
// Usage: pnpm measure:startup [runs]
import { appendFileSync, existsSync, mkdirSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { launch } from "../bench/src/core-target.ts";
import { freePort } from "../bench/src/free-port.ts";
import { repositoryServer } from "../dev/src/repository-core.ts";
import { storageEnv } from "../dev/src/storage.ts";
import { buildRelease } from "../rust/build-release.mjs";
import { openWebMeter } from "./measure-web.mjs";

/**
 * Budgets for the medians, in milliseconds. Measured on the 3-core development machine on
 * 2026-12-21 (load average about 8 from other work): health 530 ms, first listing 750 ms, stop
 * 13 ms; one run right after a Docker build, with cold caches, took 1760 and 2510 ms. The budgets
 * allow about 3.5 times the usual medians, because CI runners differ and share their machine; a real
 * regression (startup doing a scan, activating plugins or migrating on every start, brief 14 item 9)
 * costs more. The web's budget follows the same rule (2026-12-23, docs/testing.md "Startup
 * measurement"). Never raise a budget to make a run pass without finding the cause.
 */
const BUDGET_MS = { health: 2000, firstListing: 2500, webFirstListing: 2500, stop: 1000 };
const ENTRIES = 10_000;
const TIMEOUT_MS = 30_000;
const STOPS_ON_SIGTERM = process.platform !== "win32";

const repo = resolve(".");
const runs = Number(process.argv[2] ?? 5);
// What a start needs from `tsc -b`.
const builtEntry = join(repo, "apps/plugin-host/dist/main.js");
const workDir = join(repo, ".test-tmp/startup");
const mediaDir = join(workDir, "media");
const folderName = `listing-${ENTRIES}`;
const webDir = join(repo, "apps/web/dist");

if (!existsSync(builtEntry)) {
  console.error(`${builtEntry} is missing: build first (pnpm run typecheck or pnpm build).`);
  process.exit(2);
}
if (!existsSync(join(webDir, "index.html"))) {
  console.error(`${webDir} has no web build: run pnpm --filter @fdash-app/web build first.`);
  process.exit(2);
}

const { command, env } = repositoryServer(repo, await buildRelease(repo));

/** The 10,000 empty files, built once and reused by later runs (like the timing tests' fixtures). */
function prepareFolder() {
  const folder = join(mediaDir, folderName);
  if (existsSync(folder) && readdirSync(folder).length === ENTRIES) return;
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  for (let index = 0; index < ENTRIES; index += 1) writeFileSync(join(folder, `file-${index}.txt`), "");
}

async function measureOnce(run, web) {
  const configDir = join(workDir, `config-${run}`);
  const { instance } = await launch(
    {
      kind: "start",
      command,
      cwd: repo,
      port: await freePort(),
      extraEnv: {
        ...env,
        ...storageEnv([{ id: "media", dir: mediaDir, readOnly: true }]),
        FDASH_WEB_DIR: webDir,
      },
    },
    configDir,
    [],
    TIMEOUT_MS,
  );
  const health = performance.now() - instance.spawnedAt;
  try {
    const path = encodeURIComponent(`/media/${folderName}`);
    const listing = await fetch(`${instance.origin}/api/v1/fs/list?path=${path}`);
    const body = await listing.json();
    if (!listing.ok || body.entries?.length !== ENTRIES) {
      throw new Error(`unexpected listing: ${listing.status} ${JSON.stringify(body).slice(0, 300)}`);
    }
    const firstListing = performance.now() - instance.spawnedAt;
    const webFirstListing = await web.measure(instance.origin, `/media/${folderName}`, "file-");
    if (!STOPS_ON_SIGTERM) return { health, firstListing, webFirstListing };
    const { stopMs, exitCode } = await instance.stop();
    if (exitCode !== 0) throw new Error(`SIGTERM ended the server with ${exitCode}:\n${instance.log()}`);
    return { health, firstListing, webFirstListing, stop: stopMs };
  } finally {
    // Windows keeps the folder of a running process's files locked.
    await instance.stop();
    rmSync(configDir, { recursive: true, force: true });
  }
}

const median = (values) => {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)] ?? Number.POSITIVE_INFINITY;
};

prepareFolder();
const samples = [];
const web = await openWebMeter();
try {
  for (let run = 0; run < runs; run += 1) samples.push(await measureOnce(run, web));
} finally {
  await web.close();
}

const rows = [
  ["health", "Start to `/api/v1/health` OK"],
  ["firstListing", `Start to first listing of ${ENTRIES.toLocaleString("en")} entries`],
  ["webFirstListing", `Web: page load to the first drawn file of ${ENTRIES.toLocaleString("en")}`],
  ...(STOPS_ON_SIGTERM ? [["stop", "SIGTERM to exit"]] : []),
].map(([key, label]) => {
  const values = samples.map((sample) => sample[key]);
  return { label, values, median: median(values), budget: BUDGET_MS[key] };
});

const table = [
  `### Startup of the core (median of ${runs} runs)`,
  "",
  "| Measure | Median | Budget | Runs |",
  "| --- | --- | --- | --- |",
  ...rows.map(
    (row) =>
      `| ${row.label} | ${row.median.toFixed(0)} ms | ${row.budget} ms | ${row.values.map((ms) => ms.toFixed(0)).join(", ")} |`,
  ),
  "",
].join("\n");
console.log(table);
// The job summary of GitHub Actions, when running there.
const { GITHUB_STEP_SUMMARY: summary } = process.env;
if (summary) appendFileSync(summary, `${table}\n`);

const over = rows.filter((row) => row.median > row.budget);
for (const row of over)
  console.error(`Over budget: ${row.label}: ${row.median.toFixed(0)} ms > ${row.budget} ms`);
process.exit(over.length > 0 ? 1 : 0);
