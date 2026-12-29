// The licence texts of everything in Rust that ships: of the crates in the core and in each built-in plugin (cargo-about
// with the `about.toml` of their workspace) and those of Rust's own library. They are the same for every platform, so a
// release makes them once (Dockerfile stage `licences-build`) and the image and the desktop app take them from here.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { PLUGINS } from "../rust-plugins/plugins.mjs";
import { builtElsewhere, isDelivered } from "./cargo.mjs";
import { cargoAbout } from "./cargo-about.mjs";

const CACHE = "node_modules/.cache/fdash-licences";
/** The texts of the core, as they lie beside its executable. */
export const coreLicences = (repo) => join(repo, CACHE, "core");
/** The text of the crates in one plugin. */
export const pluginLicences = (repo, id) => join(repo, CACHE, "plugins", `${id}.md`);

/** Makes all of them, or only looks that they are there when another job made them. */
export function makeLicences(repo) {
  const core = join(coreLicences(repo), "THIRD-PARTY-LICENSES-RUST.md");
  const library = join(coreLicences(repo), "licenses/rust-standard-library.html");
  const plugins = Object.entries(PLUGINS).map(([id, { folder }]) => [pluginLicences(repo, id), folder]);
  const files = [core, library, ...plugins.map(([file]) => file)];
  if (builtElsewhere()) {
    if (!files.every(isDelivered)) throw new Error("The licence texts were not made");
    return;
  }
  for (const file of files) mkdirSync(dirname(file), { recursive: true });
  cargoAbout(repo, "rust", "crates/server/Cargo.toml", core);
  for (const [file, folder] of plugins) cargoAbout(repo, "plugins", `${folder}/Cargo.toml`, file);
  const where = { cwd: join(repo, "rust"), encoding: "utf8" };
  const sysroot = execFileSync("rustc", ["--print", "sysroot"], where).trim();
  // Not copied with its mode, which in an image of Docker lets everybody write.
  writeFileSync(library, readFileSync(join(sysroot, "share/doc/rust/COPYRIGHT-library.html")));
}

if (process.argv[1] !== undefined && resolve(process.argv[1]) === fileURLToPath(import.meta.url))
  makeLicences(fileURLToPath(new URL("../..", import.meta.url)));
