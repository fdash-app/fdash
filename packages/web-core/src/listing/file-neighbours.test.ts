import type { EntryDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { type FileList, fileNeighbours, filesAround } from "./file-neighbours.ts";
import { folderView } from "./folder-view.ts";
import { entryRows, nameCollator, type ViewOptions, viewEntries } from "./listing-view.ts";

const collator = nameCollator("en");
const entry = (name: string, size: number, mtimeMs: number, more: Partial<EntryDto> = {}): EntryDto => ({
  path: { rootId: "media", segments: ["photos", name] },
  displayName: name,
  kind: "file",
  size,
  mtimeMs,
  isHidden: name.startsWith("."),
  ...more,
});
const ROWS = entryRows([
  entry("img10.png", 5, 40),
  entry("img2.png", 30, 10),
  entry("a.png", 20, 20),
  entry("notes.txt", 1, 1),
  entry(".hidden.png", 25, 30),
  entry("album.png", 0, 50, { kind: "directory" }),
]);
const opens = (name: string) => name.endsWith(".png");
const list = (options: Partial<ViewOptions> = {}, more: Partial<FileList> = {}): FileList => ({
  rows: ROWS,
  options: { sort: { key: "name", dir: "asc" }, showHidden: false, collator, ...options },
  narrowing: null,
  opens,
  ...more,
});
/** The whole sequence from the first file on, by asking for each next one. */
function sequence(of: FileList, from: string): string[] {
  const start = fileNeighbours(of, from)?.first;
  const names: string[] = [];
  for (let at = start; at !== undefined; at = fileNeighbours(of, at.displayName)?.next)
    names.push(at.displayName);
  return names;
}

describe("fileNeighbours", () => {
  it("tells the files the viewer opens in the order of the list, without folders", () => {
    expect(sequence(list(), "a.png")).toEqual(["a.png", "img2.png", "img10.png"]);
    expect(sequence(list({ sort: { key: "size", dir: "desc" } }), "a.png")).toEqual([
      "img2.png",
      "a.png",
      "img10.png",
    ]);
    expect(sequence(list({ sort: { key: "mtime", dir: "asc" }, showHidden: true }), "a.png")).toEqual([
      "img2.png",
      "a.png",
      ".hidden.png",
      "img10.png",
    ]);
  });

  it("stops at the ends and names them", () => {
    const file = (name: string, size: number) => ({
      path: { rootId: "media", segments: ["photos", name] },
      displayName: name,
      size,
    });
    const [first, middle, last] = [file("a.png", 20), file("img2.png", 30), file("img10.png", 5)];
    expect(fileNeighbours(list(), "a.png")).toEqual({ index: 0, count: 3, first, next: middle, last });
    expect(fileNeighbours(list(), "img2.png")).toEqual({
      ...{ index: 1, count: 3, first, last },
      ...{ previous: first, next: last },
    });
    expect(fileNeighbours(list(), "img10.png")).toEqual({
      index: 2,
      count: 3,
      first,
      previous: middle,
      last,
    });
  });

  it("tells only what a narrowed list shows", () => {
    const narrowing = {
      serverFilter: "img",
      keeps: (row: { displayName: string }) => row.displayName.startsWith("img"),
    };
    expect(sequence(list({}, { narrowing }), "img2.png")).toEqual(["img2.png", "img10.png"]);
    // Another narrowing of the same view is another sequence.
    expect(fileNeighbours(list(), "img2.png")?.count).toBe(3);
  });

  it("counts the asked file where it would stand when the list does not show it", () => {
    const narrowing = {
      serverFilter: "img",
      keeps: (row: { displayName: string }) => row.displayName.startsWith("img"),
    };
    expect(fileNeighbours(list({}, { narrowing }), "a.png")).toMatchObject({
      ...{ index: 0, count: 3, next: { displayName: "img2.png" } },
      first: { displayName: "a.png" },
    });
    // Between a.png (20 bytes) and img2.png (30).
    expect(fileNeighbours(list({ sort: { key: "size", dir: "asc" } }), ".hidden.png")).toMatchObject({
      ...{ index: 2, count: 4 },
      previous: { displayName: "a.png" },
      next: { displayName: "img2.png" },
    });
    // The viewer was chosen for it by hand; as the largest it stands at the end.
    expect(fileNeighbours(list({ sort: { key: "ext", dir: "asc" } }), "notes.txt")).toMatchObject({
      ...{ index: 3, count: 4 },
      last: { displayName: "notes.txt" },
    });
  });

  it("compares no names again for the next step", () => {
    let compared = 0;
    const counting = {
      compare: (a: string, b: string) => {
        compared += 1;
        return collator.compare(a, b);
      },
    } as Intl.Collator;
    const { options } = list({ collator: counting });
    fileNeighbours(list(options), "a.png");
    expect(compared).toBeGreaterThan(0);
    compared = 0;
    fileNeighbours(list(options), "img2.png");
    expect(compared).toBe(0);
  });

  it("keeps the files picked for two viewers of one view", () => {
    let asked = 0;
    const picks = [".png", ".txt"].map((ending) => (name: string) => {
      asked += 1;
      return name.endsWith(ending);
    });
    const lists = picks.map((each) => list({}, { opens: each }));
    const counts = () => lists.map((each) => fileNeighbours(each, "notes.txt")?.count);
    expect(counts()).toEqual([4, 1]);
    asked = 0;
    expect(counts()).toEqual([4, 1]);
    expect(asked).toBe(0);
  });

  it("counts a file that is gone where it stood, by an earlier listing", () => {
    const left = ROWS.filter((row) => !["a.png", "img2.png"].includes(row.displayName));
    // Sorted by size: a.png had 20 bytes, img2.png 30, and img10.png has 5.
    const gone = list({ sort: { key: "size", dir: "desc" } }, { rows: left });
    expect(fileNeighbours(gone, "a.png", ROWS)).toMatchObject({
      ...{ index: 0, count: 2, first: { displayName: "a.png" } },
      next: { displayName: "img10.png" },
    });
    expect(fileNeighbours(gone, "a.png")).toBeUndefined();
    expect(sequence(gone, "img10.png")).toEqual(["img10.png"]);
  });

  it("knows nothing of a file the folder does not have", () => {
    expect(fileNeighbours(list(), "gone.png")).toBeUndefined();
  });
});

describe("filesAround", () => {
  const MANY = entryRows(Array.from({ length: 140 }, (_, at) => entry(`p${at}.png`, at, at)));
  const named = (names: readonly { displayName: string }[] | undefined) =>
    names?.map(({ displayName }) => displayName);

  it("tells fifty files on each side, the nearest first", () => {
    const around = filesAround(list({}, { rows: MANY }), "p70.png");
    const names = (from: number, step: number) =>
      Array.from({ length: 50 }, (_, by) => `p${from + step * by}.png`);
    expect(named(around?.before)).toEqual(names(69, -1));
    expect(named(around?.after)).toEqual(names(71, 1));
    expect(around).toMatchObject({
      first: { path: { rootId: "media", segments: ["photos", "p0.png"] }, displayName: "p0.png" },
      last: { displayName: "p139.png" },
      index: 70,
      count: 140,
    });
  });

  it("tells nothing beyond the ends", () => {
    const around = filesAround(list(), "a.png");
    expect([named(around?.before), named(around?.after)]).toEqual([[], ["img2.png", "img10.png"]]);
  });

  it("knows the old neighbours of a file that is gone, and nothing of one that never was there", () => {
    const rows = ROWS.filter(({ displayName }) => displayName !== "img2.png");
    const around = filesAround(list({}, { rows }), "img2.png", ROWS);
    expect([named(around?.before), named(around?.after)]).toEqual([["a.png"], ["img10.png"]]);
    expect(filesAround(list({}, { rows }), "img2.png")).toBeUndefined();
  });
});

describe("folderView", () => {
  it("is the panel's view, sorted once for the same listing and options", () => {
    const { options } = list();
    const view = folderView(ROWS, options);
    expect(view).toEqual(viewEntries(ROWS, options));
    expect(folderView(ROWS, { ...options, sort: { ...options.sort } })).toBe(view);
    const bySize = folderView(ROWS, { ...options, sort: { key: "size", dir: "asc" } });
    expect(bySize).not.toBe(view);
    expect(folderView(ROWS, options)).toBe(view);
    expect(folderView([...ROWS], options)).not.toBe(view);
  });
});
