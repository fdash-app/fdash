// Builds the text logic (`rust/shared/text-web`, ADR-0058, and `rust/shared/text-edit-web`, ADR-0061) as WebAssembly and puts it where
// the web app takes it from. It is not in git: `pnpm build` and the build and the dev server of the web app make it. Needs cargo with the target wasm32-unknown-unknown; built again only when something it is made from changed.
//
// Beside each module in the cache lies `<name>.named.wasm`: the same code with the names of its functions, which say where a
// trap happened (the browser tells only their numbers).
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { brotliCompressSync, gzipSync } from "node:zlib";
import { builtElsewhere, cargoVersion, isDelivered } from "./cargo.mjs";
import { checkTarget, inputHash, replace, run, sha256, TARGET, withoutLocalPaths } from "./wasm-module.mjs";

const REPOSITORY = fileURLToPath(new URL("../..", import.meta.url));
const WORKSPACE = join(REPOSITORY, "rust");
const CACHE = join(REPOSITORY, "node_modules/.cache/fdash-text-logic");
const PASS = join(CACHE, "built");
const PLACE = join(REPOSITORY, "apps/web/src/infrastructure/text-logic");
/** A phone loads a module with its first text, or its first edit: the size with gzip is at most about an eighth over what it was at first. */
const MODULES = [
  { name: "text-logic", crate: "fdash-text-web", mostGzipBytes: 125_000 },
  { name: "text-edit-logic", crate: "fdash-text-edit-web", mostGzipBytes: 72_000 },
];
const moduleOf = (name) => join(CACHE, `${name}.wasm`);
const SOURCES = [
  ...["Cargo.toml", "Cargo.lock", "crates/contracts", "crates/file-changes", "crates/json", "shared"].map(
    (name) => `rust/${name}`,
  ),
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

function check({ name, crate, mostGzipBytes }, target) {
  const named = readFileSync(join(target, TARGET, "web", `${crate.replaceAll("-", "_")}.wasm`));
  const bytes = withoutNames(named);
  // Throws when it is no module; it can call nothing outside, so there is nothing to allow it.
  const imports = WebAssembly.Module.imports(new WebAssembly.Module(bytes));
  if (imports.length > 0) throw new Error(`${name} asks for ${JSON.stringify(imports)}`);
  const [gzip, brotli] = [gzipSync(bytes, { level: 9 }), brotliCompressSync(bytes)];
  if (gzip.length > mostGzipBytes)
    throw new Error(`${name} has ${gzip.length} bytes with gzip, more than ${mostGzipBytes}`);
  mkdirSync(CACHE, { recursive: true });
  writeFileSync(join(CACHE, `${name}.named.wasm`), named);
  writeFileSync(moduleOf(name), bytes);
  return `${name}: ${bytes.length} bytes, ${gzip.length} with gzip, ${brotli.length} with brotli`;
}

function build() {
  const cargo = cargoVersion(WORKSPACE);
  if (cargo === undefined) throw new Error("The text logic cannot be built without cargo");
  const inputs = inputHash(REPOSITORY, SOURCES, [cargo]);
  const built = () => [inputs, ...MODULES.map(({ name }) => sha256(moduleOf(name)))].join(" ");
  const isThere = [PASS, ...MODULES.map(({ name }) => moduleOf(name))].every((file) => existsSync(file));
  if (inputs !== undefined && isThere && readFileSync(PASS, "utf8") === built())
    return "text-logic: unchanged";
  checkTarget(WORKSPACE);
  const target = join(CACHE, "target");
  const args = ["build", ...withoutLocalPaths(REPOSITORY), "--profile", "web", "--locked"];
  args.push(...MODULES.flatMap(({ crate }) => ["--package", crate]), "--target", TARGET);
  run("cargo", args, { cwd: WORKSPACE, env: { ...process.env, CARGO_TARGET_DIR: target } });
  const sizes = MODULES.map((module) => check(module, target));
  if (inputs !== undefined) writeFileSync(PASS, built());
  return sizes.join("\n");
}

const places = MODULES.map(({ name }) => ({ from: moduleOf(name), to: join(PLACE, `${name}.wasm`) }));
try {
  if (!builtElsewhere()) console.log(build());
  else if (!places.every(({ from }) => isDelivered(from))) throw new Error("The text logic was not built");
  for (const { from, to } of places) replace(from, to);
} catch (error) {
  // Nothing goes on with an old one.
  for (const { to } of places) rmSync(to, { force: true });
  console.error(error.message);
  process.exitCode = 1;
}
