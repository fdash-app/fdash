import { existsSync, globSync, readFileSync } from "node:fs";
import { join, posix } from "node:path";
import { describe, expect, it } from "vitest";
import { AREAS } from "./areas.ts";
import { TEXT_LOGIC_IN_APP } from "./gated-jobs.ts";

const REPOSITORY = join(import.meta.dirname, "../../..");
const APP = "apps/web/";
/** The one test of the process suite in the areas of the web app. */
const TEST = `${APP}src/infrastructure/text-logic/text-logic.process.test.ts`;
/** Made by the build from `rust/` and not in git. */
const BUILT = /\.wasm$/;

/** What a module imports, without its types: those are gone when it runs. */
function importsOf(path: string): readonly string[] {
  const text = readFileSync(join(REPOSITORY, path), "utf8");
  const found = text.matchAll(/^(?:import|export)\s(?!type\b)[^;]*?"([^"]+)"|\bimport\("([^"]+)"\)/gm);
  return [...found].map(([, first, second]) => first ?? second ?? "");
}

/** The file and all it imports in this repository, and the packages. */
function readBy(path: string, seen = new Set<string>()): Set<string> {
  if (seen.has(path)) return seen;
  seen.add(path);
  for (const name of importsOf(path)) {
    if (!name.startsWith(".")) seen.add(name);
    else if (!BUILT.test(name)) readBy(posix.join(posix.dirname(path), name), seen);
  }
  return seen;
}

describe("what the process suite reads of the web app", () => {
  const read = [...readBy(TEST)];

  it("is listed file by file, so that a change of it runs the suite and no other one does", () => {
    const configuration = [`${APP}package.json`, `${APP}tsconfig.json`];
    const files = read.filter((name) => name.startsWith(APP));
    expect([...TEXT_LOGIC_IN_APP].sort()).toEqual([...files, ...configuration].sort());
    for (const path of TEXT_LOGIC_IN_APP) expect(existsSync(join(REPOSITORY, path)), path).toBe(true);
  });

  it("is no other package that its job ignores", () => {
    expect(read.filter((name) => name.startsWith("@fdash-app/"))).toEqual(["@fdash-app/contracts"]);
  });

  it("is read by one test alone", () => {
    const patterns = AREAS.web.map((folder) => `${folder}src/**/*.process.test.{ts,tsx}`);
    const tests = globSync(patterns, { cwd: REPOSITORY }).map((path) => path.replaceAll("\\", "/"));
    expect(tests).toEqual([TEST]);
  });
});
