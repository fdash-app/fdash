/**
 * The check of the native workspace, as one command: `node apps/desktop-native/tools/check.mjs` (after `tsc -b`). Format,
 * our copy of a crate of GPUI, the files shared with the web app, clippy and the tests, each over every crate with all targets, so that no test or
 * example is left behind by a change. On Linux the parts that need libraries of the system are left out where these are
 * missing: `--exclude <crate>`.
 */
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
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

/** What the lock file says of a crate; a crate of this workspace has no `source`. */
function locked(lock, name) {
  const entry = lock.split("[[package]]").find((part) => part.includes(`\nname = "${name}"\n`)) ?? "";
  const field = (key) => new RegExp(`^${key} = "(.*)"$`, "m").exec(entry)?.[1];
  return { version: field("version"), source: field("source") };
}

/**
 * GPUI draws above a plugin's page only with our copy of its renderer (`vendor/`). When its version is not the one GPUI
 * asks for, cargo takes the published one with a mere warning, and every menu over a page would be hidden.
 */
function copyFault() {
  const lock = readFileSync(join(NATIVE, "Cargo.lock"), "utf8").replaceAll("\r\n", "\n");
  const gpui = locked(lock, "gpui");
  const renderer = locked(lock, "gpui_renderer_d3d11");
  if (renderer.version === undefined || renderer.source !== undefined)
    return "Cargo.lock does not use vendor/gpui_renderer_d3d11";
  if (renderer.version !== gpui.version)
    return `vendor/gpui_renderer_d3d11 is ${renderer.version}, GPUI is ${String(gpui.version)}`;
  return undefined;
}

const failed = STEPS.filter(([name, command, options]) => {
  process.stdout.write(`== ${name}\n`);
  return spawnSync(command, options, { cwd: NATIVE, stdio: "inherit" }).status !== 0;
});
for (const [name] of failed) process.stdout.write(`failed: ${name}\n`);
const fault = copyFault();
if (fault !== undefined) process.stdout.write(`failed: ${fault}\n`);
process.exitCode = failed.length === 0 && fault === undefined ? 0 : 1;
