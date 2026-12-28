import { describe, expect, it } from "vitest";
import { editedFile, expectedFile, filePart, newPiece } from "./file-edit.ts";
import type { EditPiece, VfsPath } from "./generated/runtime-types.ts";
import type { FileReader } from "./open-file.ts";

const PATH: VfsPath = { rootId: "media", mounts: [], segments: [{ tag: "text", val: "a.mp3" }] };

/** A file in memory, `size` bytes long as the plugin was told. */
function reader(content: string, size = content.length): Required<FileReader> {
  const bytes = new TextEncoder().encode(content);
  return { size, read: async (offset, length) => bytes.slice(offset, offset + length) };
}

describe("the edit of a file", () => {
  it("shows the new file before it is written, in any range", async () => {
    const old = reader("old tag, music");
    const cover = reader("xxCOVERyy");
    const pieces: EditPiece[] = [
      { tag: "new", val: { tag: "text", val: "é:" } },
      { tag: "file", val: { path: PATH, part: await filePart(cover, 2, 5) } },
      { tag: "zeros", val: { length: 2 } },
      newPiece(Uint8Array.of(0xff, 0x41, 0x00, 0x42)),
      { tag: "old", val: { offset: 7, length: 7 } },
    ];
    const edited = editedFile(old, pieces, [cover]);
    const whole = await edited.read(0, edited.size);
    const wanted = [
      ...new TextEncoder().encode("é:COVER\0\0"),
      0xff,
      0x41,
      0x00,
      0x42,
      ...new TextEncoder().encode(", music"),
    ];
    expect([...whole]).toEqual(wanted);
    for (let from = 0; from <= edited.size; from += 1)
      for (let length = 0; from + length <= edited.size; length += 1)
        expect([...(await edited.read(from, length))]).toEqual(wanted.slice(from, from + length));
    expect(await edited.read(edited.size - 1, 5)).toHaveLength(1);
    expect(await edited.read(edited.size + 3, 1)).toHaveLength(0);
  });

  it("keeps bytes of any length and value", async () => {
    for (let length = 0; length < 10; length += 1) {
      const bytes = Uint8Array.from({ length }, (_, index) => 255 - index * 37);
      const edited = editedFile(reader(""), [newPiece(bytes)]);
      expect(await edited.read(0, edited.size)).toEqual(bytes);
    }
  });

  it("tells what the plugin has read by its digest", async () => {
    const expected = await expectedFile(reader("abcdef"), 7, [{ offset: 0, length: 3 }]);
    const sha256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    expect(expected).toEqual({ size: 6, mtimeMs: 7, parts: [{ offset: 0, length: 3, sha256 }] });
  });

  it("refuses a file that ends too early and a piece without its file", async () => {
    const shrunk = reader("abc", 5);
    const tooShort = { code: "invalidInput" };
    await expect(filePart(shrunk, 1, 3)).rejects.toMatchObject(tooShort);
    await expect(expectedFile(shrunk, 7, [{ offset: 0, length: 4 }])).rejects.toMatchObject(tooShort);
    const kept = editedFile(shrunk, [{ tag: "old", val: { offset: 0, length: 5 } }]);
    await expect(kept.read(0, 5)).rejects.toMatchObject(tooShort);
    expect(await kept.read(1, 2)).toEqual(new TextEncoder().encode("bc"));
    const part = { offset: 0, length: 1, sha256: "" };
    expect(() => editedFile(reader("a"), [{ tag: "file", val: { path: PATH, part } }])).toThrow();
  });
});
