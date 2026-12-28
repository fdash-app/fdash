import { SCREEN_LIMITS, type TextAskDto, type TextToldDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import SHARED from "../../../../../rust/vectors/text-search.json" with { type: "json" };
import { OwnTextSource } from "./own-text-source.ts";

interface Case {
  readonly text: string;
  readonly query: string;
  readonly matchCase?: true;
  readonly matches: readonly (readonly [byte: number, bytes: number])[];
}

/** Those of the core too. */
const CASES = SHARED as unknown as readonly Case[];

/** A source with what it told; the bytes as text. */
function opened(text: string) {
  const told: (TextToldDto | string)[] = [];
  const source = new OwnTextSource({
    text,
    tell: (message) => void told.push(message),
    take: (_id, bytes) => void told.push(new TextDecoder().decode(bytes)),
  });
  const ask = async (asked: Partial<Extract<TextAskDto, { ask: "read" }>>) => {
    told.length = 0;
    await source.read({ ask: "read", id: 7, path: "", query: {}, range: null, ...asked });
    return told;
  };
  const scan = async (path: string, query: Record<string, string>) => {
    const [head, lines, end] = await ask({ path, query });
    expect([head, end]).toEqual([
      { tell: "answer", id: 7, status: 200, contentRange: null, lastModified: null },
      { tell: "answered", id: 7 },
    ]);
    return (typeof lines === "string" ? lines : "")
      .trimEnd()
      .split("\n")
      .map((line) => JSON.parse(line) as unknown);
  };
  return { source, ask, scan, told };
}

describe("a text in memory", () => {
  it.each(CASES)(
    'finds "$query" in "$text" as the core does',
    async ({ text, query, matchCase, matches }) => {
      const asked = { query, limit: "100", ...(matchCase ? { matchCase: "true" } : {}) };
      const found = await opened(text).scan("/public/files/text/matches", asked);
      expect(found).toEqual([
        ...matches.map(([byte, bytes]) => ({ type: "match", byte, bytes })),
        { type: "end", size: new TextEncoder().encode(text).length },
      ]);
    },
  );

  it("gives matches from a place, from the end, and their number", async () => {
    const { scan } = opened("aa a aa");
    const bytes = async (query: Record<string, string>) =>
      (await scan("/public/files/text/matches", { query: "a", ...query })).flatMap((item) => {
        const { byte } = item as { byte?: number };
        return byte === undefined ? [] : [byte];
      });
    expect(await bytes({ limit: "2" })).toEqual([0, 1]);
    expect(await bytes({ limit: "2", direction: "back" })).toEqual([6, 5]);
    expect(await bytes({ limit: "9", from: "1", to: "5" })).toEqual([1, 3]);
    expect(await scan("/public/files/text/matches", { query: "a", limit: "0" })).toEqual([
      { type: "part", byte: 0, bytes: 7, matches: 5 },
      { type: "end", size: 7, matches: 5 },
    ]);
    const none = [{ type: "end", size: 7, matches: 0 }];
    expect(await scan("/public/files/text/matches", { query: "b", limit: "0" })).toEqual(none);
  });

  it("knows its lines", async () => {
    const line = async (text: string, query: Record<string, string>) =>
      (await opened(text).scan("/public/files/text/lines", query))[0];
    const text = "á\nb\n\nc\n";
    expect(await line(text, { byte: "0" })).toEqual({ type: "line", line: 1, byte: 0, lines: 4 });
    expect(await line(text, { byte: "2" })).toMatchObject({ line: 1, byte: 0 });
    expect(await line(text, { byte: "3" })).toMatchObject({ line: 2, byte: 3 });
    expect(await line(text, { line: "4" })).toMatchObject({ line: 4, byte: 6 });
    expect(await line(text, { line: "99" })).toMatchObject({ line: 4, byte: 6 });
    expect(await line("", { byte: "0" })).toMatchObject({ line: 1, byte: 0, lines: 1 });
  });

  it("gives its bytes, and says when it is another text", async () => {
    const { source, ask, told } = opened("áb\ud800");
    const [head, bytes] = await ask({ range: "bytes=2-99" });
    expect(head).toMatchObject({ status: 206, contentRange: "bytes 2-5/6" });
    expect(bytes).toBe("b\ufffd");
    source.set("other6");
    expect(told.at(-1)).toEqual({ tell: "replaced" });
    expect((await ask({ range: "bytes=0-5" })).slice(0, 2)).toMatchObject([
      { contentRange: "bytes 0-5/6" },
      "other6",
    ]);
    expect((await ask({ range: "bytes=6-9" }))[0]).toMatchObject({ status: 416, contentRange: "bytes */6" });
  });

  it("has at most 256 KiB", () => {
    const most = "é".repeat(SCREEN_LIMITS.ownTextBytes / 2);
    const { source } = opened(most);
    expect(() => source.set(`${most}a`)).toThrow("at most 262144 bytes");
    expect(() => opened(`${most}a`)).toThrow(RangeError);
  });

  it("answers nothing that nobody waits for", async () => {
    const told: unknown[] = [];
    const tell = (message: unknown) => void told.push(message);
    const source = new OwnTextSource({ text: "a", tell, take: tell });
    const read = (id: number) => source.read({ ask: "read", id, path: "", query: {}, range: "bytes=0-1" });
    const reads = [read(1), read(2)];
    source.cancel(1);
    source.end();
    await Promise.all(reads);
    expect(told).toEqual([]);
  });
});
