// The built-in plugins in Rust and where they are built.
import { join } from "node:path";
import { fileURLToPath } from "node:url";

export const here = fileURLToPath(new URL(".", import.meta.url));
export const repo = join(here, "../..");
export const workspace = join(repo, "plugins");
export const cache = join(repo, "node_modules/.cache/fdash-plugins");
/** The same as in plugins/.cargo/config.toml. */
export const target = join(cache, "target");

/** `features`: of the crate; `c`: has C in it, so it needs clang; `tests`: has tests that need no fdash. */
export const PLUGINS = {
  checksum: { folder: "checksum", crate: "fdash-checksum" },
  renditions: { folder: "renditions", crate: "fdash-renditions", c: true },
  "archive-zip": { folder: "archive-zip/plugin", crate: "fdash-archive-zip" },
  "text-editor": { folder: "text-editor", crate: "fdash-text-editor", tests: true },
  "text-viewer": { folder: "text-viewer", crate: "fdash-text-viewer", tests: true },
};
/** Not plugins but the parts of one, plain modules that only its tests call (tests/parts-module.ts). */
export const PARTS = {
  "renditions-testing": { folder: "renditions", crate: "fdash-renditions", features: "testing", c: true },
  "archive-zip-testing": { folder: "archive-zip/testing", crate: "fdash-zip-testing" },
};
/** Plugins that only tests run; they go into no `dist`. */
export const SAMPLES = {
  "sample-screens": { folder: "../packages/fdash-plugin-sdk/samples", crate: "fdash-sample-screens" },
};
export const ALL = { ...PLUGINS, ...PARTS, ...SAMPLES };

/** Where build-plugins.mjs builds a component or a module of parts; a plugin goes into its `dist` too. */
export const componentFile = (id) => join(cache, "components", `${id}.wasm`);
