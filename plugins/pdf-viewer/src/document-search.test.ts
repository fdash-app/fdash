import { describe, expect, it } from "vitest";
import { DocumentSearch, type FoundMatch } from "./document-search.ts";

/** A search over pages of text, whose clock goes on by a millisecond with each page. */
function searchOf(texts: readonly (string | undefined)[], options: { readonly place?: number } = {}) {
  const shown: string[] = [];
  const reads: number[] = [];
  const said: string[] = [];
  let now = 0;
  let steps = 0;
  let onShow: () => void = () => undefined;
  let onRead: (page: number) => void = () => undefined;
  const search = new DocumentSearch({
    pages: texts.length,
    textOf: async (page) => {
      reads.push(page);
      now += 1;
      onRead(page);
      return texts[page];
    },
    place: () => options.place ?? 0,
    show: async ({ page, at }: FoundMatch) => {
      shown.push(`${String(page)}:${String(at)}`);
      onShow();
    },
    step: async () => {
      steps += 1;
    },
    now: () => now,
  });
  search.onChanged = () => {
    if (said.at(-1) !== search.outcome) said.push(search.outcome);
  };
  return {
    search,
    shown,
    reads,
    said,
    steps: () => steps,
    whenShown: (listener: () => void) => (onShow = listener),
    whenRead: (listener: (page: number) => void) => (onRead = listener),
  };
}

const query = (text: string) => ({ query: text, matchCase: false });

describe("searching a document", () => {
  it("goes through the matches from the page in view on, around the ends, with their numbers", async () => {
    const { search, shown } = searchOf(["one one", "", "one", "none"], { place: 2 });
    search.reset(query("one"));
    const outcomes: string[] = [];
    for (const back of [false, false, false, false, true, true]) {
      await search.find(back);
      outcomes.push(search.outcome);
    }
    expect(shown).toEqual(["2:0", "3:1", "0:0", "0:4", "0:0", "3:1"]);
    expect(outcomes).toEqual(["3 of 4", "4 of 4", "1 of 4", "2 of 4", "1 of 4", "4 of 4"]);
  });

  it("stays at the match while the query grows", async () => {
    const { search, shown } = searchOf(["lamp lantern lantern"]);
    search.reset(query("lan"));
    await search.find();
    await search.find();
    search.reset(query("lant"));
    await search.find();
    expect(shown).toEqual(["0:5", "0:13", "0:13"]);
  });

  it("finds a single match again from itself, both ways", async () => {
    const { search } = searchOf(["", "x one", ""]);
    search.reset(query("one"));
    await search.find();
    await search.find();
    await search.find(true);
    expect(search.outcome).toBe("1 of 1");
  });

  it("says when there is nothing, and when the document has no text at all", async () => {
    const { search } = searchOf(["some", "text"]);
    search.reset(query("one"));
    await search.find();
    expect(search.outcome).toBe("Not found");
    const scan = searchOf(["", " \n"]).search;
    scan.reset(query("one"));
    await scan.find();
    expect(scan.outcome).toBe("This document has no text to search");
  });

  it("says the growing count while it counts, and lets the browser work between pages", async () => {
    const { search, said, steps } = searchOf(Array.from({ length: 600 }, () => "one"));
    search.reset(query("one"));
    await search.find();
    expect(said).toEqual(["", "Found", "250 found so far", "500 found so far", "1 of 600"]);
    expect(steps()).toBeGreaterThanOrEqual(600);
  });

  it("stops counting when it is told to, and does not start again for this query", async () => {
    const { search, reads, whenRead } = searchOf(Array.from({ length: 50 }, () => "one"));
    search.reset(query("one"));
    whenRead((page) => {
      if (page === 20) search.stop();
    });
    await search.find();
    expect(search.isBusy).toBe(false);
    expect(search.outcome).toBe("Found, not counted");
    expect(reads.at(-1)).toBe(20);
    await search.find();
    expect(search.outcome).toBe("Found, not counted");
    expect(reads.length).toBeLessThan(30);
  });

  it("reads no further when the query changes or the search is closed", async () => {
    const { search, reads, whenRead, shown } = searchOf([...Array.from({ length: 50 }, () => "two"), "one"]);
    search.reset(query("one"));
    whenRead((page) => {
      if (page === 10) search.clear();
    });
    await search.find();
    expect(reads.at(-1)).toBe(10);
    expect(shown).toEqual([]);
    expect(search.outcome).toBe("");
  });

  it("counts nothing for a query that changed while its match was shown", async () => {
    const { search, whenShown } = searchOf(["one two", "one"]);
    search.reset(query("one"));
    whenShown(() => search.reset(query("two")));
    await search.find();
    expect(search.outcome).toBe("");
    whenShown(() => undefined);
    await search.find();
    expect(search.outcome).toBe("1 of 1");
  });

  it("searches the other pages when some cannot be read, and says how many", async () => {
    const { search, shown } = searchOf(["one", undefined, "one one"]);
    search.reset(query("one"));
    const outcomes: string[] = [];
    for (const back of [false, false, true, true]) {
      await search.find(back);
      outcomes.push(search.outcome);
    }
    expect(shown).toEqual(["0:0", "2:0", "0:0", "2:4"]);
    expect(outcomes).toEqual(["1", "2", "1", "3"].map((at) => `${at} of 3, 1 page could not be read`));
    search.reset(query("two"));
    await search.find();
    expect(search.outcome).toBe("Not found, 1 page could not be read");
    const lost = searchOf([undefined, undefined, ""]).search;
    lost.reset(query("one"));
    await lost.find();
    expect(lost.outcome).toBe("This document has no text to search, 2 pages could not be read");
  });

  it("ends when it fails, without the words of the error", async () => {
    const { search, whenRead } = searchOf(["a", "b"]);
    search.reset(query("one"));
    whenRead(() => {
      throw new Error("Cannot read properties of undefined");
    });
    await search.find();
    expect(search.outcome).toBe("The search failed");
    expect(search.isBusy).toBe(false);
  });
});
