import type { VfsPathDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { fakeFilesCore } from "../../test-support/fake-files-core.ts";
import type { IdentifiedItem, ItemAnswer } from "../core/running-core.ts";
import { clipboardFiles } from "./clipboard-files.ts";
import { plainOsPath } from "./plain-os-path.ts";
import { recordingClipboard } from "./recording-clipboard.ts";
import type { ClipboardFiles, SystemClipboard } from "./system-clipboard.ts";

const item = (...segments: string[]): VfsPathDto => ({ rootId: "work", segments });
const inArchive: VfsPathDto = {
  rootId: "work",
  mount: { providerId: "zip.zip", source: item("a.zip") },
  segments: ["inside.txt"],
};

/** A core whose items are at `C:\work\…`; a name beginning with `gone` is nowhere. */
function setup() {
  let run = "first";
  let copied: ClipboardFiles | undefined;
  const lines: Record<string, unknown>[] = [];
  const asked: VfsPathDto[] = [];
  const clipboard: SystemClipboard = recordingClipboard(
    async (line) => void lines.push(JSON.parse(line) as Record<string, unknown>),
    async () => {
      const taken = copied;
      copied = undefined;
      return taken;
    },
  );
  const locate = async (path: VfsPathDto): Promise<ItemAnswer> => {
    asked.push(path);
    const name = (path.segments as string[]).join("\\");
    if (name.startsWith("gone")) return { type: "item.refused", id: 0, reason: "gone" };
    return { type: "item.located", id: 0, osPath: `C:\\work\\${name}`, kind: "file", mayRun: false };
  };
  const identify = async (osPaths: readonly string[]): Promise<IdentifiedItem[]> =>
    osPaths.map((path) => {
      if (path.startsWith("C:\\work\\gone")) return { type: "refused", reason: "gone" };
      if (!path.startsWith("C:\\work\\")) return { type: "refused", reason: "outside" };
      return { type: "found", path: item(...path.slice("C:\\work\\".length).split("\\")) };
    });
  const core = fakeFilesCore({
    "/work": [
      { name: "a.txt", kind: "f", text: "a" },
      { name: "gone", kind: "f", text: "g" },
    ],
    "/work/a.zip//zip.zip:/": [{ name: "inside.txt", kind: "f", text: "from the archive" }],
  });
  const ask = clipboardFiles({ clipboard, locate, identify, run: () => run, fetch: core.fetch });
  return {
    ask,
    asked,
    lines,
    otherCopies: (files: ClipboardFiles) => {
      copied = files;
    },
    restartCore: () => {
      run = "second";
    },
    written: () => lines.filter(({ how }) => how === "clipboard.write"),
    offered: () => lines.filter(({ how }) => how === "clipboard.offer"),
    cleared: () => lines.filter(({ how }) => how === "clipboard.clear"),
  };
}

const write = (mode: "copy" | "cut", ...sources: VfsPathDto[]) => ({ type: "write", mode, sources });
const read = { type: "read" };
const pasted = (token: number, accepted: boolean) => ({ type: "pasted", token, accepted });

describe("copy and cut", () => {
  it("writes the paths of the system and its own record", async () => {
    const { ask, written, offered } = setup();
    await expect(ask(write("copy", item("a.txt")))).resolves.toEqual({ type: "written", onlyHere: 0 });
    expect(written()).toEqual([expect.objectContaining({ mode: "copy", paths: ["C:\\work\\a.txt"] })]);
    expect(offered()).toEqual([]);
  });

  it("offers all items as files when one has no path, and no part of them as paths", async () => {
    const { ask, asked, written, offered } = setup();
    await expect(ask(write("copy", item("a.txt"), inArchive))).resolves.toEqual({
      type: "written",
      onlyHere: 0,
    });
    expect(asked).toEqual([item("a.txt")]);
    expect(written()).toEqual([]);
    expect(offered()[0]?.files).toEqual([
      { name: "a.txt", folder: false, text: "a" },
      { name: "inside.txt", folder: false, text: "from the archive" },
    ]);
    await expect(ask(read)).resolves.toEqual({
      type: "files",
      mode: "copy",
      sources: [item("a.txt"), inArchive],
      token: 1,
    });
  });

  it("keeps a cut of an item without a path for fdash alone", async () => {
    const { ask, written, offered } = setup();
    await expect(ask(write("cut", item("a.txt"), inArchive))).resolves.toEqual({
      type: "written",
      onlyHere: 2,
    });
    expect(written()).toEqual([expect.objectContaining({ mode: "cut", paths: [] })]);
    expect(offered()).toEqual([]);
  });

  it("keeps the order of many items, asked for together", async () => {
    const { ask, written } = setup();
    const sources = Array.from({ length: 200 }, (_, index) => item(`${index}.txt`));
    await ask(write("copy", ...sources));
    expect(written()[0]?.paths).toEqual(sources.map((_, index) => `C:\\work\\${index}.txt`));
  });

  it("reads the record of an earlier run of the core for its paths alone", async () => {
    const { ask, restartCore } = setup();
    await ask(write("copy", item("a.txt")));
    restartCore();
    await expect(ask(read)).resolves.toMatchObject({ type: "files", sources: [item("a.txt")] });
  });
});

describe("paste", () => {
  it("gives a copy as often as it is asked, from fdash or another program", async () => {
    const { ask, otherCopies } = setup();
    otherCopies({ mode: "copy", paths: ["C:\\work\\b.txt"] });
    const expected = { type: "files", mode: "copy", sources: [item("b.txt")], token: 1 };
    await expect(ask(read)).resolves.toEqual(expected);
    await ask(pasted(1, true));
    await expect(ask(read)).resolves.toEqual(expected);
  });

  it("pastes none when some are no items of fdash, and says how many of which kind", async () => {
    const { ask, otherCopies } = setup();
    otherCopies({ mode: "cut", paths: ["C:\\work\\a", "D:\\x", "D:\\y", "C:\\work\\gone"] });
    await expect(ask(read)).resolves.toEqual({
      type: "notItems",
      outside: 2,
      gone: 1,
      denied: 0,
      unsupported: 0,
      failed: 0,
    });
  });

  it("says that there is nothing", async () => {
    const { ask } = setup();
    await expect(ask(read)).resolves.toEqual({ type: "nothing", reason: "empty" });
  });

  it("uses a cut once: not while it is pasted, not after, and empties the clipboard", async () => {
    const { ask, cleared } = setup();
    await ask(write("cut", item("a.txt")));
    const [first, second] = await Promise.all([ask(read), ask(read)]);
    expect(first).toMatchObject({ type: "files", mode: "cut", token: 1 });
    expect(second).toEqual({ type: "nothing", reason: "pasting" });
    expect(cleared()).toEqual([]);
    await ask(pasted(1, true));
    expect(cleared()).toEqual([{ how: "clipboard.clear", cleared: true }]);
    await expect(ask(read)).resolves.toEqual({ type: "nothing", reason: "empty" });
  });

  it("keeps a cut that the core did not take", async () => {
    const { ask, cleared } = setup();
    await ask(write("cut", item("a.txt")));
    await ask(read);
    await ask(pasted(1, false));
    await expect(ask(read)).resolves.toMatchObject({ type: "files", mode: "cut" });
    expect(cleared()).toEqual([]);
  });

  it("does not paste a cut again when the clipboard could not be emptied", async () => {
    const held: SystemClipboard = {
      ...recordingClipboard(async () => undefined),
      read: async () => ({ ok: true, files: { mode: "cut", paths: ["C:\\a"] }, token: 7 }),
      clear: async () => "busy",
    };
    const ask = clipboardFiles({
      clipboard: held,
      locate: async () => undefined,
      identify: async () => [{ type: "found", path: item("a") }],
      run: () => "run",
      fetch: async () => new Response(null, { status: 503 }),
    });
    await ask(read);
    await ask(pasted(7, true));
    await expect(ask(read)).resolves.toEqual({ type: "nothing", reason: "empty" });
  });

  it("answers nothing to what is no question", async () => {
    const { ask, lines } = setup();
    await expect(ask({ type: "write", mode: "copy", sources: [] })).resolves.toBeNull();
    await expect(ask({ type: "read", path: "C:\\" })).resolves.toBeNull();
    expect(lines).toEqual([]);
  });
});

describe("a path of the system for other programs", () => {
  it.each([
    ["\\\\?\\C:\\a\\b", "C:\\a\\b"],
    ["\\\\?\\UNC\\server\\share\\a", "\\\\server\\share\\a"],
    ["C:\\a", "C:\\a"],
    ["/home/a", "/home/a"],
    [`\\\\?\\C:\\${"a".repeat(300)}`, `\\\\?\\C:\\${"a".repeat(300)}`],
  ])("%s", (given, plain) => {
    expect(plainOsPath(given)).toBe(plain);
  });
});
