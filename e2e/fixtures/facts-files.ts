import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { WORK_ROOT } from "./work-root.ts";

/** Files for the viewer "Facts" of `tooling/sample-screens` in `/work/facts`: by size c, a, b. The log is none of its. */
const FILES = { "a.facts": "First", "b.facts": "The second", "c.facts": "3rd", "d.log": "A log" };

const place = (name: string) => join(WORK_ROOT, "facts", name);

export function writeFactsFiles(): void {
  mkdirSync(join(WORK_ROOT, "facts"), { recursive: true });
  for (const [name, text] of Object.entries(FILES)) writeFileSync(place(name), text);
}

export const writeFacts = (name: string, content: string | Uint8Array): void =>
  writeFileSync(place(name), content);

export const deleteFacts = (name: string): void => rmSync(place(name));
