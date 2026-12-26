/**
 * Starts the trial of the web view for a look on a real screen: `node apps/desktop-native/tools/try-web-view.mjs`.
 * It has a data folder of its own below `.test-tmp/`, with a PDF and a text that are invented, and offers nothing else of
 * the computer. The window says what to look at. The folder is removed when the window is closed.
 *
 * `--below` lays the page below what GPUI draws, on Windows too; `--below-window` does so there and leaves the browser its
 * own window (docs/progress/native-web-view-windows.md).
 *
 * On Linux it builds the web engine with WebKitGTK, or with WPE WebKit after `--wpe`; `--below` lets the compositor lay
 * the page below the window instead of having GPUI draw it (docs/progress/native-web-view-linux.md, "Run it").
 */
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, rm, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const NATIVE = join(dirname(fileURLToPath(import.meta.url)), "..");
const REPOSITORY = join(NATIVE, "../..");
const FOLDER = join(REPOSITORY, ".test-tmp/web-view-look");
const IS_WINDOWS = process.platform === "win32";
const PROGRAM = IS_WINDOWS ? ".exe" : "";
const CORE = join(REPOSITORY, `rust/target/ship/release/fdash-server${PROGRAM}`);
const ENGINE = process.argv.includes("--wpe") ? "wpe" : "gtk";
const ABOVE_CHILD_WINDOWS = { GPUI_ABOVE_CHILD_WINDOWS: "1" };
const BELOW = process.argv.includes("--below")
  ? { FDASH_WEB_BELOW: "1", ...ABOVE_CHILD_WINDOWS }
  : process.argv.includes("--below-window")
    ? { FDASH_WEB_BELOW: "window", ...ABOVE_CHILD_WINDOWS }
    : {};
const PAGES = 40;

function run(what, command, options = {}) {
  process.stdout.write(`${what}\n`);
  const { status } = spawnSync(command, { cwd: REPOSITORY, shell: true, stdio: "inherit", ...options });
  if (status !== 0) throw new Error(`${command} ended with ${String(status)}`);
}

/** A PDF of plain text: enough pages to scroll. */
function pdf() {
  const objects = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "",
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
  ];
  const kids = [];
  for (let page = 1; page <= PAGES; page += 1) {
    const lines = Array.from(
      { length: 35 },
      (_, line) => `0 -18 Td (Paragraph ${String(line + 1)}: nothing in this document is real.) Tj`,
    );
    const title = `(Invented report, page ${String(page)} of ${String(PAGES)}) Tj`;
    const text = `BT /F1 28 Tf 72 720 Td ${title} /F1 12 Tf ${lines.join(" ")} ET`;
    const number = objects.length + 1;
    kids.push(`${String(number)} 0 R`);
    objects.push(
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents ${String(number + 1)} 0 R >>`,
      `<< /Length ${String(text.length)} >>\nstream\n${text}\nendstream`,
    );
  }
  objects[1] = `<< /Type /Pages /Kids [${kids.join(" ")}] /Count ${String(PAGES)} >>`;
  let file = "%PDF-1.4\n";
  const places = objects.map((object, index) => {
    const at = file.length;
    file += `${String(index + 1)} 0 obj\n${object}\nendobj\n`;
    return `${String(at).padStart(10, "0")} 00000 n \n`;
  });
  const size = String(objects.length + 1);
  return `${file}xref\n0 ${size}\n0000000000 65535 f \n${places.join("")}trailer\n<< /Size ${size} /Root 1 0 R >>\nstartxref\n${String(file.length)}\n%%EOF\n`;
}

async function makeFolder() {
  await rm(FOLDER, { recursive: true, force: true });
  const media = join(FOLDER, "media");
  await mkdir(media, { recursive: true });
  await mkdir(join(FOLDER, "home"));
  await writeFile(join(media, "Report.pdf"), pdf(), "latin1");
  const lines = Array.from({ length: 2000 }, (_, line) => `Line ${String(line + 1)} of an invented text.`);
  await writeFile(join(media, "Notes.txt"), lines.join("\n"));
  await writeFile(
    join(FOLDER, "fdash.yaml"),
    `roots:\n  - id: media\n    label: Media\n    path: ${JSON.stringify(media)}\ndesktop:\n  drives: false\n`,
  );
}

if (!IS_WINDOWS && process.platform !== "linux") throw new Error("There is no web view for this system");
if (!existsSync(CORE)) run("Building the core, once", "pnpm build:rust");
for (const plugin of ["pdf-viewer", "text-viewer"])
  if (!existsSync(join(REPOSITORY, "plugins", plugin, "dist/ui/index.html")))
    run(`Building ${plugin}, once`, `pnpm exec tsc -b && pnpm --filter ./plugins/${plugin} build`);
run("Building the trial", "cargo build --release -p fdash-native --example web_view", { cwd: NATIVE });
if (!IS_WINDOWS)
  run("Building the web engine", `cargo build --release -p fdash-web-engine --features ${ENGINE}`, {
    cwd: NATIVE,
  });
await makeFolder();
process.stdout.write("The window says what to look at. Close it to end.\n");
const { status } = spawnSync(join(NATIVE, `target/release/examples/web_view${PROGRAM}`), [FOLDER], {
  stdio: "inherit",
  env: {
    ...process.env,
    FDASH_SERVER: CORE,
    FDASH_APP_DIR: REPOSITORY,
    FDASH_WEB_ENGINE: join(NATIVE, "target/release/fdash-web-engine"),
    ...BELOW,
  },
});
// The browser lets go of its files a moment after the window is closed.
await rm(FOLDER, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
process.exitCode = status ?? 1;
