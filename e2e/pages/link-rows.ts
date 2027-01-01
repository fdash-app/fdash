import { mkdirSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, type Locator } from "@playwright/test";
import { shortcutTo } from "../../tooling/conformance/src/harness/shortcut.ts";
import { WORK_ROOT } from "../fixtures/work-root.ts";

/** A link in the work root to `target` there: a junction for a folder, which needs no rights on Windows. */
export function linkInWorkRoot(target: string, path: string, type: "junction" | "file" = "junction"): void {
  symlinkSync(join(WORK_ROOT, target), join(WORK_ROOT, path), type);
}

/** A folder that no root holds, with a text file `name`, and a link to it at `path` in the work root. */
export function linkOutsideStorage(path: string, name: string): void {
  const beyond = join(WORK_ROOT, "..", "beyond-links");
  mkdirSync(beyond, { recursive: true });
  writeFileSync(join(beyond, name), "beyond the storage");
  symlinkSync(beyond, join(WORK_ROOT, path), "junction");
}

/** A shortcut of Windows in the work root to the folder `target` there, by its path on this machine. */
export function shortcutInWorkRoot(target: string, path: string): void {
  writeFileSync(join(WORK_ROOT, path), shortcutTo(join(WORK_ROOT, target), "folder"));
}

/** The row of a link in a file list: the mark on its icon. */
export async function expectLinkMark(row: Locator, marked: boolean): Promise<void> {
  await expect(row.getByTestId("link-mark")).toHaveCount(marked ? 1 : 0);
}
