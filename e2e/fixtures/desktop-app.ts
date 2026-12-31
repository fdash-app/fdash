import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join, resolve } from "node:path";
import { env } from "node:process";
import { FuseV1Options, getCurrentFuseWire } from "@electron/fuses";
import { _electron, type ElectronApplication, type Page } from "@playwright/test";
import { type StorageFolder, storageEnv } from "../../tooling/dev/src/storage.ts";

/** The storage of the desktop app's test: a folder of 10,000 files first (shown at start) and a work folder. */
export const DESKTOP_ROOT = resolve(".test-tmp/e2e-desktop");
export const LISTING_ENTRIES = 10_000;

/**
 * Where the app writes what it would have asked of the system, one JSON line each, in place of asking
 * it: no test starts a program or opens another's window. Only the app of the repository records; a
 * packaged one asks the system, so no test may open a file or show an item in it.
 */
const systemRecord = (dataDir: string): string => join(dataDir, "system-record.jsonl");

/** What the app has asked of its clipboard so far, which the record stands in for. */
export function clipboardAsked(dataDir: string): Record<string, unknown>[] {
  return systemAsked(dataDir).filter(({ how }) => String(how).startsWith("clipboard."));
}

/** Each time the app asked to empty its clipboard, and whether it did. */
export function clipboardClears(dataDir: string): Record<string, unknown>[] {
  return clipboardAsked(dataDir).filter(({ how }) => how === "clipboard.clear");
}

/** Another program puts files into the clipboard: the app takes them with its next read. */
export function otherProgramCopies(dataDir: string, mode: "copy" | "cut", paths: readonly string[]): void {
  writeFileSync(`${systemRecord(dataDir)}.other`, JSON.stringify({ mode, paths }));
}

/** What the app has asked of the system so far. */
export function systemAsked(dataDir: string): Record<string, unknown>[] {
  const file = systemRecord(dataDir);
  if (!existsSync(file)) return [];
  const lines = readFileSync(file, "utf8").trimEnd().split("\n");
  return lines.map((line) => JSON.parse(line) as Record<string, unknown>);
}

/** The `n`-th file of the large folder, named so the list sorts them in order. */
export const listingFile = (n: number): string => `file-${String(n).padStart(5, "0")}.txt`;

const storageFile = (dataDir: string): string => join(dataDir, "test-storage");

/** What {@link launchDesktopApp} gives the app of this data folder as `FDASH_STORAGE`. */
export function giveStorage(dataDir: string, folders: readonly StorageFolder[]): void {
  mkdirSync(dataDir, { recursive: true });
  writeFileSync(storageFile(dataDir), storageEnv(folders).FDASH_STORAGE);
}

/** The drives of the machine in place of folders, for the test that is about them. */
export function giveDrives(dataDir: string): void {
  writeFileSync(storageFile(dataDir), "drives");
}

/** `FDASH_STORAGE` of this data folder. There is no start without it: the file is read, or the test fails. */
export const storageOf = (dataDir: string): string => readFileSync(storageFile(dataDir), "utf8");

/**
 * A fresh tree and data folder: `big` (10,000 empty files), `work/docs/readme.txt` and an empty
 * `work/target`. The app gets both folders as its storage ({@link giveStorage}), never the drives.
 */
export function prepareDesktopTree(): { readonly dataDir: string } {
  rmSync(DESKTOP_ROOT, { recursive: true, force: true });
  const big = join(DESKTOP_ROOT, "big");
  mkdirSync(big, { recursive: true });
  for (let n = 0; n < LISTING_ENTRIES; n += 1) writeFileSync(join(big, listingFile(n)), "");
  mkdirSync(join(DESKTOP_ROOT, "work", "docs"), { recursive: true });
  mkdirSync(join(DESKTOP_ROOT, "work", "target"), { recursive: true });
  writeFileSync(join(DESKTOP_ROOT, "work", "docs", "readme.txt"), "hello from the desktop app\n");
  const dataDir = join(DESKTOP_ROOT, "data");
  giveStorage(dataDir, [
    { id: "big", dir: big },
    { id: "work", dir: join(DESKTOP_ROOT, "work") },
  ]);
  return { dataDir };
}

/**
 * Starts the desktop app: the packaged executable `executable`, else the built app of the
 * repository (`pnpm build`) with the Electron of apps/desktop. `--no-sandbox`: the machine's
 * Chromium sandbox helper is not set up (spikes/electron/README.md); `--lang`: tests run in English
 * (docs/testing.md).
 */
export async function launchDesktopApp(
  dataDir: string,
  executable?: string,
): Promise<{ readonly app: ElectronApplication; readonly page: Page }> {
  const electron = createRequire(resolve("apps/desktop/package.json"))("electron") as string;
  const app = await _electron.launch({
    executablePath: executable ?? electron,
    // The record stands in for the system's programs and its clipboard: no test may reach the real ones.
    env: {
      ...(env as Record<string, string>),
      FDASH_STORAGE: storageOf(dataDir),
      FDASH_DESKTOP_SYSTEM_RECORD: systemRecord(dataDir),
      FDASH_DESKTOP_CLIPBOARD_EXECUTABLE: "",
    },
    args: [
      "--no-sandbox",
      "--lang=en-US",
      `--fdash-data-dir=${dataDir}`,
      ...(executable === undefined ? [resolve("apps/desktop")] : []),
    ],
  });
  return { app, page: await app.firstWindow() };
}

/** The packaged app the run tests (`FDASH_DESKTOP_EXECUTABLE`, read by the Playwright config). */
export function desktopExecutable(metadata: Readonly<Record<string, unknown>>): string | undefined {
  const value = metadata.desktopExecutable;
  return typeof value === "string" && value !== "" ? value : undefined;
}

/** Which of Electron's fuses that let its executable act as Node are off in `executable`. */
export async function nodeFusesOff(executable: string): Promise<string[]> {
  const wire = await getCurrentFuseWire(executable);
  const names = ["RunAsNode", "EnableNodeOptionsEnvironmentVariable"] as const;
  // The executable says it with the character `0`.
  return names.filter((name) => Number(wire[FuseV1Options[name]]) === 0x30);
}

/** The entries of the desktop log (`<data>/logs/fdash.log`), oldest first. */
export function desktopLog(dataDir: string): Record<string, unknown>[] {
  const lines = readFileSync(join(dataDir, "logs", "fdash.log"), "utf8")
    .trimEnd()
    .split("\n");
  return lines.map((line) => JSON.parse(line) as Record<string, unknown>);
}

/** The process ids of the cores the app has started, oldest first, as each logged it. */
export function corePids(dataDir: string): number[] {
  const starts = desktopLog(dataDir).filter(({ msg }) => msg === "fdash desktop core started");
  return starts.map(({ pid }) => Number(pid));
}
