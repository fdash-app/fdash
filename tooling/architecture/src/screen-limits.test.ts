import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import {
  REMEMBERED_MAX_BYTES,
  SCREEN_LIMITS,
  ScreenUpdateSchema,
  VIEW_STATE_MAX_BYTES,
} from "@fdash-app/contracts";
import { expect, it } from "vitest";
import { z } from "zod";

const REPOSITORY = "../../../";
const SCREENS = "rust/crates/application/src/screens/";
const RUST_SDK = "packages/fdash-plugin-sdk/src/screen/limits.rs";

const textOf = (path: string) =>
  readFileSync(fileURLToPath(new URL(REPOSITORY + path, import.meta.url)), "utf8");
const sourceOf = (name: string) => textOf(SCREENS + name);

/** What a constant says as numbers with `*` between them. */
const product = (factors: string) =>
  factors.split("*").reduce((all, factor) => all * Number(factor.replaceAll("_", "")), 1);

it("the core takes updates of screens as large as the contract says", () => {
  const source = sourceOf("sessions.rs");
  const [, factors = ""] = /MAX_SCREEN_UPDATE_BYTES: usize = ([\d_ *]+);/.exec(source) ?? [];
  expect(product(factors)).toBe(SCREEN_LIMITS.updateBytes);
});

it("a screen watches as many files as the contract says", () => {
  const [, files] = /MAX_WATCHED_FILES: usize = (\d+);/.exec(sourceOf("files.rs")) ?? [];
  expect(Number(files)).toBe(SCREEN_LIMITS.watchedFiles);
});

// The SDK in Rust is published on its own, so it has no part of the contracts and its limits are written by hand.
it("the SDK in Rust keeps the limits that the contract says", () => {
  const written = [...textOf(RUST_SDK).matchAll(/const (\w+): \w+ = ([^;]+);/g)];
  expect(Object.fromEntries(written.map(([, name, factors = ""]) => [name, product(factors)]))).toEqual({
    UPDATE_BYTES: SCREEN_LIMITS.updateBytes,
    ELEMENTS: SCREEN_LIMITS.elements,
    DEPTH: SCREEN_LIMITS.depth,
    ROWS_AT_ONCE: SCREEN_LIMITS.rowsAtOnce,
    LABEL: SCREEN_LIMITS.label,
    WATCHED_FILES: SCREEN_LIMITS.watchedFiles,
    NEIGHBOURS: SCREEN_LIMITS.neighbours,
    CALLS_AT_ONCE: z.toJSONSchema(ScreenUpdateSchema.shape.calls.unwrap()).maxItems,
    OWN_TEXT_BYTES: SCREEN_LIMITS.ownTextBytes,
    BROKEN_LINE_LEAST: SCREEN_LIMITS.brokenLineLeast,
    BROKEN_LINE_MOST: SCREEN_LIMITS.brokenLineMost,
    KEPT_BYTES: VIEW_STATE_MAX_BYTES,
  });
  // One constant stands for both.
  expect(REMEMBERED_MAX_BYTES).toBe(VIEW_STATE_MAX_BYTES);
});
