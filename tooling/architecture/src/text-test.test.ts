import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { expect, it } from "vitest";

const repo = fileURLToPath(new URL("../../../", import.meta.url));

/** The starts of files in the vectors of the core's content probe, and whether each is text. */
const starts = readFileSync(join(repo, "rust/vectors/domain/plugins.jsonl"), "utf8")
  .split("\n")
  .filter((line) => line.startsWith('["probeContent",'))
  .map((line) => {
    const [, [start], { text }] = JSON.parse(line) as [string, [number[], unknown], { text: boolean }];
    return { start, text };
  });

/** The core tells the type of a file by it, and the viewer whether to call the file binary. */
it("tells text from binary in the text viewer as in the core", async () => {
  const module = pathToFileURL(join(repo, "plugins/text-viewer/src/shown-text.ts")).href;
  const { looksBinary } = (await import(module)) as { looksBinary: (start: Uint8Array) => boolean };
  expect(new Set(starts.map(({ text }) => text)).size).toBe(2);
  expect(starts.map(({ start }) => ({ start, text: !looksBinary(Uint8Array.from(start)) }))).toEqual(starts);
});
