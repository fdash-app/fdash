import { describe, expect, it } from "vitest";
import { definePlugin } from "./define-plugin.ts";
import { type OpenFile, openText, type TaskResult, type Text, type TextEncoding } from "./server.ts";
import { createPluginHarness } from "./testing/harness.ts";

/** What `read` answers of the text of `content`, which comes in pieces of `chunkSize` bytes. */
async function ofText(
  content: string | Uint8Array,
  chunkSize: number,
  read: (text: Text) => Promise<unknown>,
  encoding?: TextEncoding,
) {
  let answer: unknown;
  const plugin = definePlugin({
    tasks: {
      async read(_input, t): Promise<TaskResult> {
        const path = harness.path("a.txt");
        answer = await read(openText(t.files.open(path, await t.files.stat(path)), { encoding }));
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

  const read = async (text: Text) => [await linesOf(text), text.encoding];

  it.each([
    ["utf-8", [0xef, 0xbb, 0xbf, 0xc3, 0xa1], "á"],
    ["utf-16le", [0xff, 0xfe, 0xe1, 0, 0x3d, 0xd8, 0, 0xde], "á\u{1f600}"],
    ["utf-16be", [0xfe, 0xff, 0, 0xe1, 0xd8, 0x3d, 0], "á\ufffd\ufffd"],
  ])("in %s by its mark is read by the harness as by fdash", async (encoding, bytes, line) => {
    expect(await ofText(Uint8Array.from(bytes), 100, read)).toEqual([[[1, line]], encoding]);
  });

  it("is read in the encoding that is given, whatever its bytes say", async () => {
    const bytes = Uint8Array.of(0x61, 0, 0xe1, 0);
    expect(await ofText(bytes, 100, read, "utf-16le")).toEqual([[[1, "aá"]], "utf-16le"]);
    await expect(ofText("a", 100, read, "windows-1250")).rejects.toMatchObject({ code: "unsupported" });
    // From plain JavaScript.
    const unknown = "latin2" as TextEncoding;
    await expect(ofText("a", 100, read, unknown)).rejects.toThrow(/no encoding "latin2", only .*iso-8859-2/);
  });

  it("in an encoding that the harness cannot find out is refused there", async () => {
    await expect(ofText(Uint8Array.of(0x63, 0xe1), 100, read)).rejects.toMatchObject({
      code: "unsupported",
      message: expect.stringContaining("test harness") as string,
    });
  });

  it("is that of an archive and of the source of a rendition too", async () => {
    const seen: unknown[] = [];
    const harness = createPluginHarness(
      definePlugin({
        vfsProviders: {
          notes: {
            async open(source) {
              seen.push(await linesOf(openText(source)));
              return {
                stat: () => ({ name: source.name, kind: "directory" }),
                list: () => [],
                async *read() {
                  yield new Uint8Array();
                },
              };
            },
          },
        },
        renditions: {
          async note(source) {
            seen.push(await linesOf(openText(source)));
            return { format: "png", width: 1, height: 1, bytes: new Uint8Array(1) };
          },
        },
      }),
    );
    await harness.mount("notes", Uint8Array.of(0xff, 0xfe, 0xe1, 0));
    await harness.render("note", Uint8Array.of(0xfe, 0xff, 0, 0xe1));
    expect(seen).toEqual([[[1, "á"]], [[1, "á"]]]);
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
