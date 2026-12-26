import { describe, expect, it } from "vitest";
import { jsonLines } from "./json-lines.ts";

// Browsers and Node have them; this package compiles without the types of either.
const { TextDecoder, TextEncoder } = globalThis as unknown as {
  readonly TextDecoder: new () => Parameters<typeof jsonLines>[1];
  readonly TextEncoder: new () => { encode(text: string): Uint8Array };
};
const encoder = new TextEncoder();

/** A reader of a body that arrives in these pieces; `cancelled` says whether it was given up. */
function readerOf(pieces: readonly (string | Uint8Array)[]) {
  const left = [...pieces];
  const reader = {
    cancelled: false,
    read: async () => {
      const piece = left.shift();
      if (piece === undefined) return { done: true };
      return { done: false, value: typeof piece === "string" ? encoder.encode(piece) : piece };
    },
    cancel: async () => {
      reader.cancelled = true;
    },
  };
  return reader;
}

async function all(reader: ReturnType<typeof readerOf>): Promise<unknown[]> {
  const values: unknown[] = [];
  for await (const value of jsonLines(reader, new TextDecoder())) values.push(value);
  return values;
}

describe("jsonLines", () => {
  it("reads the same values however the bytes are cut", async () => {
    const bytes = encoder.encode('{"a":"é\\n"}\n[1,2]\n\n"last"\n');
    for (let size = 1; size <= bytes.length; size += 1) {
      const pieces: Uint8Array[] = [];
      for (let from = 0; from < bytes.length; from += size) pieces.push(bytes.slice(from, from + size));
      const reader = readerOf(pieces);
      expect(await all(reader)).toEqual([{ a: "é\n" }, [1, 2], "last"]);
      expect(reader.cancelled).toBe(false);
    }
  });

  it("leaves out a line that was cut off", async () => {
    expect(await all(readerOf(["1\n", '{"cut":']))).toEqual([1]);
  });

  it("gives up on the answer when its reader stops early or a line is not JSON", async () => {
    const stopped = readerOf(["1\n2\n"]);
    for await (const value of jsonLines(stopped, new TextDecoder())) {
      expect(value).toBe(1);
      break;
    }
    expect(stopped.cancelled).toBe(true);
    const broken = readerOf(["nonsense\n"]);
    await expect(all(broken)).rejects.toThrow(SyntaxError);
    expect(broken.cancelled).toBe(true);
  });
});
