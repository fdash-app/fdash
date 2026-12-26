/**
 * The check of the native workspace, as one command: `node apps/desktop-native/tools/check.mjs` (after `tsc -b`). Format,
 * the files shared with the web app, clippy and the tests, each over every crate with all targets, so that no test or
 * example is left behind by a change. On Linux the parts that need libraries of the system are left out where these are
 * missing: `--exclude <crate>`.
 */
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const NATIVE = join(dirname(fileURLToPath(import.meta.url)), "..");
const WORKSPACE = ["--workspace", ...process.argv.slice(2)];
const STEPS = [
  ["format", "cargo", ["fmt", "--all", "--check"]],
  ["shared files", process.execPath, [join(NATIVE, "tools/export-shared.mjs"), "--check"]],
  [
    "clippy",
    "cargo",
    ["clippy", ...WORKSPACE, "--all-targets", "--all-features", "--", "--deny", "warnings"],
  ],
  ["tests", "cargo", ["test", ...WORKSPACE, "--no-fail-fast"]],
];

const failed = STEPS.filter(([name, command, options]) => {
  process.stdout.write(`== ${name}\n`);
  return spawnSync(command, options, { cwd: NATIVE, stdio: "inherit" }).status !== 0;
});
for (const [name] of failed) process.stdout.write(`failed: ${name}\n`);
process.exitCode = failed.length === 0 ? 0 : 1;
