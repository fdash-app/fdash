/**
 * Starts the native app for a look at the pages of plugins on a real screen:
 * `node apps/desktop-native/tools/try-web-view.mjs`. It has a data folder of its own below `.test-tmp/` with invented
 * files and offers nothing else of the computer. The folder is removed when the window is closed.
 */
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { rm } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { makeTrialFolder } from "./trial-files.mjs";

const NATIVE = join(dirname(fileURLToPath(import.meta.url)), "..");
const REPOSITORY = join(NATIVE, "../..");
const FOLDER = join(REPOSITORY, ".test-tmp/web-view-look");
const EXE = process.platform === "win32" ? ".exe" : "";
const CORE = join(REPOSITORY, `rust/target/ship/release/fdash-server${EXE}`);
const LOOK = `Things to look at:
- Enter opens the root "Files". F3 on Report.pdf opens the PDF viewer in the other panel; Tab goes into it and back.
- F3 on Blink.gif and Drawing.svg opens the image viewer's page.
- The menu of the logo has "Trial page": a page with a note that is kept with its tab, and a count of its own.
- A menu, the jobs and a message lie over a page; below a dialog the page is a picture.
Close the window to end.
`;

function run(what, command, options = {}) {
  process.stdout.write(`${what}\n`);
  const { status } = spawnSync(command, { cwd: REPOSITORY, shell: true, stdio: "inherit", ...options });
  if (status !== 0) throw new Error(`${command} ended with ${String(status)}`);
}

if (!existsSync(CORE)) run("Building the core, once", "pnpm build:rust");
for (const plugin of ["pdf-viewer", "image-viewer"])
  if (!existsSync(join(REPOSITORY, "plugins", plugin, "dist/ui/index.html")))
    run(`Building ${plugin}, once`, `pnpm exec tsc -b && pnpm --filter ./plugins/${plugin} build`);
run("Building the app", "cargo build --release -p fdash-native", { cwd: NATIVE });
await makeTrialFolder(FOLDER);
process.stdout.write(LOOK);
const home = join(FOLDER, "home");
const { status } = spawnSync(join(NATIVE, `target/release/fdash-native${EXE}`), {
  stdio: "inherit",
  env: {
    ...process.env,
    FDASH_SERVER: CORE,
    FDASH_APP_DIR: REPOSITORY,
    FDASH_NATIVE_DATA: join(FOLDER, "native"),
    HOME: home,
    USERPROFILE: home,
    APPDATA: join(home, "AppData"),
  },
});
// The browser lets go of its files a moment after the window is closed.
await rm(FOLDER, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
process.exitCode = status ?? 1;
