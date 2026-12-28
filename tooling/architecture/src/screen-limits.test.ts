import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { SCREEN_LIMITS } from "@fdash-app/contracts";
import { expect, it } from "vitest";

const SCREENS = "../../../rust/crates/application/src/screens/";

const sourceOf = (name: string) =>
  readFileSync(fileURLToPath(new URL(SCREENS + name, import.meta.url)), "utf8");

it("the core takes updates of screens as large as the contract says", () => {
  const source = sourceOf("sessions.rs");
  const [, factors = ""] = /MAX_SCREEN_UPDATE_BYTES: usize = ([\d_ *]+);/.exec(source) ?? [];
  const bytes = factors.split("*").reduce((all, factor) => all * Number(factor.replaceAll("_", "")), 1);
  expect(bytes).toBe(SCREEN_LIMITS.updateBytes);
});

it("a screen watches as many files as the contract says", () => {
  const [, files] = /MAX_WATCHED_FILES: usize = (\d+);/.exec(sourceOf("files.rs")) ?? [];
  expect(Number(files)).toBe(SCREEN_LIMITS.watchedFiles);
});
