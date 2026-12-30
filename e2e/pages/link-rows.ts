import { symlinkSync } from "node:fs";
import { join } from "node:path";
import { expect, type Locator } from "@playwright/test";
import { WORK_ROOT } from "../fixtures/work-root.ts";

/** A link in the work root to `target` there: a junction for a folder, which needs no rights on Windows. */
export function linkInWorkRoot(target: string, path: string, type: "junction" | "file" = "junction"): void {
  symlinkSync(join(WORK_ROOT, target), join(WORK_ROOT, path), type);
}

/** The row of a link in a file list: the mark on its icon. */
export async function expectLinkMark(row: Locator, marked: boolean): Promise<void> {
  await expect(row.getByTestId("link-mark")).toHaveCount(marked ? 1 : 0);
}
