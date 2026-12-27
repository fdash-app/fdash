// Builds the text logic that the web app shares with the native app (`apps/desktop-native/crates/text-web`, ADR-0058) and
// puts it where the web app takes it from. It is not in git: `pnpm build` and the build and the dev server of the web app
// make it. Needs cargo with the target wasm32-unknown-unknown; built again only when something it is made from changed.
//
// Beside the module in the cache lies `named.wasm`: the same code with the names of its functions, which say where a
// trap happened (the browser tells only their numbers).
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { brotliCompressSync, gzipSync } from "node:zlib";
import { builtElsewhere, cargoVersion, isDelivered } from "./cargo.mjs";
import { checkTarget, inputHash, replace, run, sha256, TARGET, withoutLocalPaths } from "./wasm-module.mjs";

const REPOSITORY = fileURLToPath(new URL("../..", import.meta.url));
const NATIVE = join(REPOSITORY, "apps/desktop-native");
const CACHE = join(REPOSITORY, "node_modules/.cache/fdash-text-logic");
const MODULE = join(CACHE, "text-logic.wasm");
const PASS = join(CACHE, "built");
const PLACE = join(REPOSITORY, "apps/web/src/infrastructure/text-logic/text-logic.wasm");
const SOURCES = [
  ...["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "crates/text-model", "crates/text-web"].map(
    (name) => `apps/desktop-native/${name}`,
  ),
  ...["rust/Cargo.toml", "rust/crates/contracts", "rust/crates/json"],
  ...["tooling/rust/build-text-logic.mjs", "tooling/rust/wasm-module.mjs"],
];

/** A module without its custom sections: names and debug information, which nothing at run time reads. */
function withoutNames(module) {
  const parts = [module.subarray(0, 8)];
  let at = 8;
  while (at < module.length) {
    const begin = at;
    const id = module[at++];
    let size = 0;
    for (let shift = 0, more = true; more; shift += 7) {
      const byte = module[at++];
      size += (byte & 0x7f) * 2 ** shift;
      more = byte >= 0x80;
    }
    at += size;
    if (id !== 0) parts.push(module.subarray(begin, at));
  }
  return Buffer.concat(parts);
}

function build() {
  const cargo = cargoVersion(NATIVE);
  if (cargo === undefined) throw new Error("The text logic cannot be built without cargo");
  const inputs = inputHash(REPOSITORY, SOURCES, [cargo]);
  if (inputs !== undefined && existsSync(PASS) && existsSync(MODULE)) {
    if (readFileSync(PASS, "utf8") === `${inputs} ${sha256(MODULE)}`) return "unchanged";
  }
  checkTarget(NATIVE);
  const target = join(CACHE, "target");
  const args = ["build", ...withoutLocalPaths(REPOSITORY), "--profile", "web", "--locked"];
  args.push("--package", "fdash-text-web", "--target", TARGET);
  run("cargo", args, { cwd: NATIVE, env: { ...process.env, CARGO_TARGET_DIR: target } });
  const named = readFileSync(join(target, TARGET, "web/fdash_text_web.wasm"));
  const bytes = withoutNames(named);
  // Throws when it is no module; it can call nothing outside, so there is nothing to allow it.
  const imports = WebAssembly.Module.imports(new WebAssembly.Module(bytes));
  if (imports.length > 0) throw new Error(`The text logic asks for ${JSON.stringify(imports)}`);
  mkdirSync(CACHE, { recursive: true });
  writeFileSync(join(CACHE, "named.wasm"), named);
  writeFileSync(MODULE, bytes);
  if (inputs !== undefined) writeFileSync(PASS, `${inputs} ${sha256(MODULE)}`);
  const [gzip, brotli] = [gzipSync(bytes, { level: 9 }), brotliCompressSync(bytes)];
  return `${bytes.length} bytes, ${gzip.length} with gzip, ${brotli.length} with brotli`;
}

try {
  if (!builtElsewhere()) console.log(`text-logic: ${build()}`);
  else if (!isDelivered(MODULE)) throw new Error("The text logic was not built");
  replace(MODULE, PLACE);
} catch (error) {
  // Nothing goes on with an old one.
  rmSync(PLACE, { force: true });
  console.error(error.message);
  process.exitCode = 1;
}
