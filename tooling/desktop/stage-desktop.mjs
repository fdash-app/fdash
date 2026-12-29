// Stages the desktop app for electron-builder (docs/releasing.md "Desktop line"), from the repo
// root after `VITE_FDASH_BUILD=<root version> pnpm build`:
//
// - `<out>/core`: the desktop runtime (`tooling/docker/stage-runtime.mjs --desktop`), shipped outside
//   app.asar as `resources/core`;
// - `<out>/app`: what goes into app.asar, the bootstrap entry and a package.json without
//   dependencies (electron-builder collects none), with the identity of the app (tooling/release/src/app-identity.ts);
// - `<out>/node`: the Node that runs plugins in JavaScript (stage-node.mjs), shipped as `resources/node`.
//
// It makes the release build of the core and the licence texts of what is in Rust first (tooling/rust/release-licences.mjs,
// stage-core.mjs, tooling/rust-plugins/licence-texts.mjs), or takes those of another job (FDASH_BUILT).
//
// Usage: node tooling/desktop/stage-desktop.mjs <out folder> [--beta]
//   --beta: an app of its own beside the released one, named by the commit.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { appIdentity } from "../release/src/app-identity.ts";
import { emptyOutputFolder } from "../release/src/output-folder.ts";
import { packagedVersions } from "../release/src/repository.ts";
import { makeLicences } from "../rust/release-licences.mjs";
import { stageRustCore } from "../rust/stage-core.mjs";
import { writeLicenceTexts } from "../rust-plugins/licence-texts.mjs";
import { stageNode } from "./stage-node.mjs";

const args = process.argv.slice(2);
const channel = args.includes("--beta") ? "beta" : "stable";
const [target, ...others] = args.filter((arg) => arg !== "--beta");
if (target === undefined || target.startsWith("-") || others.length > 0) {
  console.error("Usage: node tooling/desktop/stage-desktop.mjs <out folder> [--beta]");
  process.exit(2);
}
const desktop = JSON.parse(readFileSync("apps/desktop/package.json", "utf8"));
const identity = appIdentity(channel);
// The packaged core reports this version (apps/desktop `readPackagedVersion`), so the web bundle must have been built as it
// (`VITE_FDASH_BUILD`); the staging check fails otherwise.
const versions = await packagedVersions(channel);

makeLicences(resolve("."));
const rustCore = await stageRustCore(resolve("."));
writeLicenceTexts();
const out = await emptyOutputFolder(target, resolve("."));
execFileSync(
  process.execPath,
  [
    "tooling/docker/stage-runtime.mjs",
    join(out, "core"),
    "--desktop",
    "--without-source-maps",
    "--core-version",
    versions.server,
    "--rust-core",
    rustCore,
  ],
  { stdio: "inherit" },
);
await stageNode(resolve("."), join(out, "node"));
mkdirSync(join(out, "app"), { recursive: true });
copyFileSync("apps/desktop/packaging/bootstrap.cjs", join(out, "app", "bootstrap.cjs"));
writeFileSync(
  join(out, "app", "package.json"),
  `${JSON.stringify(
    {
      name: identity.packageName,
      productName: identity.productName,
      version: versions.desktop,
      description: desktop.description,
      license: desktop.license,
      author: desktop.author,
      homepage: desktop.homepage,
      main: "bootstrap.cjs",
      // The window class on Linux, so desktops link the window to the installed entry.
      desktopName: identity.desktopName,
      // Read by the app (apps/desktop `dataFolderOf`), and the rest by electron-builder.config.cjs.
      dataFolder: identity.dataFolder,
      appId: identity.appId,
      windowsExecutable: identity.windowsExecutable,
      coreVersion: versions.server,
    },
    null,
    2,
  )}\n`,
);
console.log(`Staged ${identity.productName} ${versions.desktop} into ${out}`);
