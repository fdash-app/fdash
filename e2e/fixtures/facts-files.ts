import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { WORK_ROOT } from "./work-root.ts";

/** The viewer "Facts" is written with both SDKs, each in a plugin and for files of its own (`tooling/sample-screens/build.mjs`). */
export const FACTS_SAMPLES = [
  { language: "TypeScript", plugin: "sample-screens", ending: "facts" },
  { language: "Rust", plugin: "sample-screens-rust", ending: "rsfacts" },
] as const;
type Ending = (typeof FACTS_SAMPLES)[number]["ending"];

/** By size c, a, b. The log is none of its. */
const textsOf = (ending: Ending) => ({
  [`a.${ending}`]: "First",
  [`b.${ending}`]: "The second",
  [`c.${ending}`]: "3rd",
  "d.log": "A log",
});

/** In the folder `/work/<ending>`. */
const place = (name: string, ending = name.slice(name.indexOf(".") + 1)) => join(WORK_ROOT, ending, name);

export function writeFactsFiles(ending: Ending = "facts"): void {
  for (const [name, text] of Object.entries(textsOf(ending))) {
    const file = place(name, ending);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
}

export const writeFacts = (name: string, content: string | Uint8Array): void =>
  writeFileSync(place(name), content);

export const deleteFacts = (name: string): void => rmSync(place(name));
