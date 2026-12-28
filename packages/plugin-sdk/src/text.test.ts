import { describe, expect, it } from "vitest";
import { definePlugin } from "./define-plugin.ts";
import { type OpenFile, openText, type TaskResult, type Text } from "./server.ts";
import { createPluginHarness } from "./testing/harness.ts";

/** What `read` answers of the text of `content`, which comes in pieces of `chunkSize` bytes. */
async function ofText(content: string, chunkSize: number, read: (text: Text) => Promise<unknown>) {
  let answer: unknown;
  const plugin = definePlugin({
    tasks: {
      async read(_input, t): Promise<TaskResult> {
        const path = harness.path("a.txt");
        answer = await read(openText(t.files.open(path, await t.files.stat(path))));
        return {};
      },
    },
  });
  const harness = createPluginHarness(plugin, { files: { "a.txt": content }, chunkSize });
  await harness.task("read", null);
  return answer;
}

async function linesOf(text: Text): Promise<(readonly [number, string])[]> {
  const lines: (readonly [number, string])[] = [];
  for await (const { number, text: line } of text.lines()) lines.push([number, line]);
  return lines;
}

describe("the text of a file", () => {
  it.each([1, 2, 3, 5, 100])("comes line by line, by %i bytes", async (chunkSize) => {
    const lines = (content: string) => ofText(content, chunkSize, linesOf);
    expect(await lines("á\r\n\nb\rc\n")).toEqual([
      [1, "á"],
      [2, ""],
      [3, "b\rc"],
    ]);
    expect(await lines("a\n€\r")).toEqual([
      [1, "a"],
      [2, "€\r"],
    ]);
    expect(await lines("")).toEqual([]);
  });

  it("tells its size at once, its encoding with the first line, and is read again by each call", async () => {
    const told = await ofText("á\nb", 100, async (text) => {
      const before = [text.size, text.encoding];
      for await (const _ of text.lines()) break;
      return [before, text.encoding, await linesOf(text)];
    });
    const lines = [
      [1, "á"],
      [2, "b"],
    ];
    expect(told).toEqual([[4, undefined], "utf-8", lines]);
  });

  it("is only that of a file that fdash opened", async () => {
    const own: OpenFile = {
      name: { tag: "text", val: "a" },
      read: async () => new Uint8Array(),
      async *stream() {
        yield new Uint8Array();
      },
    };
    await expect(linesOf(openText(own))).rejects.toMatchObject({ code: "invalidInput" });
  });
});
