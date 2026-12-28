// Builds the plugins in Rust into the cache of the repository, and from there into `plugins/<id>/dist/server.wasm`; with
// --testing also the parts of two and the sample screens, which only tests call:
//   node build-plugins.mjs [--fetch-clang] [--testing] [plugin...]
// Needs cargo with the target wasm32-unknown-unknown, and clang for `renditions` only (clang.mjs); --fetch-clang fetches
// a pinned one where none is installed. A component is made again only when something it is built from has changed.
// A plugin whose build fails has no `dist/server.wasm` afterwards, so nothing runs an old one.
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { dirname, join, relative } from "node:path";
import { parseArgs } from "node:util";
import { builtElsewhere, cargoVersion, isDelivered } from "../rust/cargo.mjs";
import {
  checkTarget,
  inputHash,
  replace,
  run,
  sha256,
  TARGET,
  withoutLocalPaths,
} from "../rust/wasm-module.mjs";
import { clangVariables, fetchClang, findClang, noClang } from "./clang.mjs";
import { ALL, cache, componentFile, here, PARTS, PLUGINS, repo, target, workspace } from "./plugins.mjs";

const distOf = (id) => join(workspace, id, "dist");
const SHIPPED = "server.wasm";

/**
 * Puts a component where its manifest names it, alone: what an older build left in `dist` would ship with it.
 */
function ship(id) {
  if (!Object.hasOwn(PLUGINS, id)) return;
  const [dist, component] = [distOf(id), componentFile(id)];
  replace(component, join(dist, SHIPPED));
  for (const name of readdirSync(dist))
    if (name !== SHIPPED && name !== ".tsbuildinfo") rmSync(join(dist, name), { recursive: true });
}

/** Takes the component of a failed build away. */
function withdraw(id) {
  if (Object.hasOwn(PLUGINS, id)) rmSync(join(distOf(id), SHIPPED), { force: true });
}

/** Everything a component is built from. The other plugins are in it for the workspace they share. */
const SOURCES = [
  ...["plugins/**/*.rs", "plugins/**/*.toml", "plugins/**/*.wit", "plugins/**/*.h"].map(
    (pattern) => `:(glob)${pattern}`,
  ),
  ...["plugins/Cargo.lock", "packages/fdash-plugin-sdk", "packages/contracts/wit"],
  ...["tooling/rust-plugins/component", "tooling/rust-plugins/parts", ":(glob)tooling/rust-plugins/*.mjs"],
  "tooling/rust/wasm-module.mjs",
];

function build(id, cargo) {
  const plugin = ALL[id];
  const folder = join(workspace, plugin.folder);
  const component = componentFile(id);
  const clang = plugin.c === true ? findClang(cache) : undefined;
  if (plugin.c === true && clang === undefined)
    throw new Error(noClang(id, `node ${relative(process.cwd(), process.argv[1])}`));
  const passFile = join(cache, "built", id);
  const inputs = inputHash(repo, SOURCES, [plugin, clang?.version, cargo]);
  if (inputs !== undefined && existsSync(passFile) && existsSync(component)) {
    if (readFileSync(passFile, "utf8") === `${inputs} ${sha256(component)}`) return "unchanged";
  }
  const env = { ...process.env, CARGO_TARGET_DIR: target, ...(clang && clangVariables(clang)) };
  const args = ["build", ...withoutLocalPaths(repo), "--release", "--locked"];
  args.push("--package", plugin.crate, "--target", TARGET);
  if (plugin.features !== undefined) args.push("--features", plugin.features);
  console.log(`${id}: building`);
  // The settings of cargo that a plugin needs lie in its folder.
  run("cargo", args, { cwd: folder, env });
  mkdirSync(dirname(component), { recursive: true });
  const module = join(target, TARGET, "release", `${plugin.crate.replaceAll("-", "_")}.wasm`);
  if (Object.hasOwn(PARTS, id)) copyFileSync(module, component);
  else makeComponent(module, component, env);
  if (inputs !== undefined) {
    mkdirSync(dirname(passFile), { recursive: true });
    // The inputs as they were when the build began: a change during it is built by the next one.
    writeFileSync(passFile, `${inputs} ${sha256(component)}`);
  }
  return `${readFileSync(component).length} bytes`;
}

function makeComponent(module, component, env) {
  const maker = ["run", "--manifest-path", join(here, "component/Cargo.toml"), "--release", "--locked"];
  // From `plugins/`, whose rust-toolchain.toml counts for it too.
  run("cargo", [...maker, "--", module, component], { cwd: workspace, env });
}

async function attempt(ids, work) {
  try {
    await work();
  } catch (error) {
    ids.forEach(withdraw);
    console.error(error.message);
    process.exitCode = 1;
  }
}

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: { "fetch-clang": { type: "boolean" }, testing: { type: "boolean" } },
});
const ids = positionals.length > 0 ? positionals : Object.keys(values.testing === true ? ALL : PLUGINS);
const unknown = ids.find((id) => !Object.hasOwn(ALL, id));
await attempt(unknown === undefined ? ids : [], async () => {
  if (unknown !== undefined) throw new Error(`Unknown plugin ${unknown}: ${Object.keys(ALL).join(", ")}`);
  if (builtElsewhere()) {
    for (const id of ids)
      await attempt([id], () => {
        if (!isDelivered(componentFile(id))) throw new Error(`${id} was not built`);
        ship(id);
      });
    return;
  }
  if (values["fetch-clang"] === true && findClang(cache) === undefined) await fetchClang(cache);
  const cargo = cargoVersion(workspace);
  if (cargo === undefined) throw new Error("The plugins in Rust cannot be built without cargo");
  checkTarget(workspace);
  // One that fails keeps no other from being built.
  for (const id of ids)
    await attempt([id], () => {
      console.log(`${id}: ${build(id, cargo)}`);
      ship(id);
    });
});
