// What the builds of WebAssembly modules have in common (`tooling/rust-plugins`, `build-text-logic.mjs`): the same bytes
// on every machine, and nothing built again whose inputs did not change.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, renameSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";

export const TARGET = "wasm32-unknown-unknown";

export function run(command, args, options = {}) {
  const { status, error } = spawnSync(command, args, { stdio: "inherit", ...options });
  if (status !== 0) throw new Error(`${command} ${args[0]} ended with ${error?.message ?? status}`);
}

/**
 * rustup installs the target named in the rust-toolchain.toml of the folder `cwd`, but not where RUSTUP_TOOLCHAIN chooses
 * the toolchain.
 */
export function checkTarget(cwd) {
  const args = ["--print", "target-libdir", "--target", TARGET];
  const { status, stdout, stderr, error } = spawnSync("rustc", args, { cwd, encoding: "utf8" });
  if (status !== 0) throw new Error(`rustc ${args.join(" ")} failed: ${error?.message ?? stderr}`);
  if (!existsSync(stdout.trim()))
    throw new Error(`Rust has no target ${TARGET}: rustup target add ${TARGET}`);
}

/**
 * The paths of this machine that would end up in the module, in the places of panics, and with them the name of who
 * built it. As an option of cargo: joined to the flags in the folder of a plugin, which RUSTFLAGS would replace.
 */
export function withoutLocalPaths(repo) {
  // biome-ignore lint/suspicious/noUndeclaredEnvVars: where cargo keeps its files never changes the module.
  const cargoHome = process.env.CARGO_HOME ?? join(homedir(), ".cargo");
  const flags = [`${cargoHome}=/cargo`, `${repo}=/fdash`].map((prefix) => `--remap-path-prefix=${prefix}`);
  return ["--config", `target.${TARGET}.rustflags=${JSON.stringify(flags)}`];
}

/**
 * A hash of all files of the repository that `sources` name (as git does), and of `others`: what else the result depends
 * on. Undefined without git (the image build), which lists the files: then it is always built.
 */
export function inputHash(repo, sources, others) {
  const list = ["ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", ...sources];
  const listed = spawnSync("git", list, { cwd: repo, encoding: "utf8" });
  if (listed.status !== 0) return undefined;
  const files = new Set(listed.stdout.split("\0").filter((name) => name !== ""));
  const flags = Object.entries(process.env).filter(([name]) =>
    /^(RUSTFLAGS|CARGO_|C(C|FLAGS|XX)|AR)/.test(name),
  );
  const settings = flags
    .filter(([name]) => name !== "CARGO_TARGET_DIR" && name !== "CARGO_BUILD_JOBS")
    .sort();
  const hash = createHash("sha256").update(JSON.stringify([settings, others]));
  for (const name of [...files].sort()) {
    hash.update(`\0${name}\0`);
    if (existsSync(join(repo, name))) hash.update(readFileSync(join(repo, name)));
  }
  return hash.digest("hex");
}

export const sha256 = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");

/** Whoever reads `to` meanwhile finds the old file or the new one, never none or half of one. */
export function replace(from, to) {
  mkdirSync(dirname(to), { recursive: true });
  if (existsSync(to) && sha256(to) === sha256(from)) return;
  copyFileSync(from, `${to}.next`);
  renameSync(`${to}.next`, to);
}
