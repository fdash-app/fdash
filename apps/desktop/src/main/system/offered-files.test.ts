import { MAX_PLAN_SOURCES, type VfsPathDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { type FakeEntry, fakeFilesCore } from "../../test-support/fake-files-core.ts";
import { offeredFiles } from "./offered-files.ts";

const mount = { providerId: "zip.zip", source: { rootId: "work", segments: ["a.zip"] } };
const inside = (...segments: string[]): VfsPathDto => ({ rootId: "work", mount, segments });
const top = "/work/a.zip//zip.zip:/";

const tree: Record<string, readonly FakeEntry[]> = {
  [top]: [
    { name: "d", kind: "d" },
    { name: "f.txt", kind: "f", text: "0123456789" },
  ],
  [`${top}d`]: [
    { name: "e", kind: "d" },
    { name: ".hidden", kind: "f", text: "h" },
  ],
  [`${top}d/e`]: [{ name: "g", kind: "f", text: "" }],
};

function setup(sources: readonly VfsPathDto[], folders = tree) {
  const core = fakeFilesCore(folders);
  let running = true;
  const files = offeredFiles(sources, { fetch: core.fetch, current: () => running });
  return {
    ...core,
    files,
    stop: () => {
      running = false;
    },
  };
}

const text = async (stream: ReadableStream<Uint8Array> | undefined) =>
  stream === undefined ? undefined : new Response(stream).text();
const signal = new AbortController().signal;

describe("offered files", () => {
  it("lists the items and all in them, a folder before what is in it, hidden files too", async () => {
    const { files, requests } = setup([inside("d"), inside("f.txt")]);
    await expect(files.list()).resolves.toEqual([
      { segments: ["d"], folder: true, modified: 1000 },
      { segments: ["f.txt"], folder: false, size: 10, modified: 1000 },
      { segments: ["d", "e"], folder: true, modified: 1000 },
      { segments: ["d", ".hidden"], folder: false, size: 1, modified: 1000 },
      { segments: ["d", "e", "g"], folder: false, size: 0, modified: 1000 },
    ]);
    // The folder both sources are in is listed once.
    expect(requests).toHaveLength(3);
    expect(requests.every((request) => request.url.includes("hidden=true"))).toBe(true);
  });

  it("reads a file from where it is asked, by its path alone", async () => {
    const { files, requests } = setup([inside("d"), inside("f.txt")]);
    await files.list();
    await expect(text(await files.open(1, 0, signal))).resolves.toBe("0123456789");
    await expect(text(await files.open(1, 7, signal))).resolves.toBe("789");
    expect(requests.at(-1)?.headers.get("range")).toBe("bytes=7-");
    await expect(files.open(0, 0, signal)).resolves.toBeUndefined();
    await expect(files.open(99, 0, signal)).resolves.toBeUndefined();
  });

  it.each<[string, FakeEntry]>([
    ["a link", { name: "x", kind: "s" }],
    ["what is neither file nor folder", { name: "x", kind: "o" }],
    ["a name that is not text", { name: { bytes: "/w==" }, kind: "f", text: "" }],
  ])("gives nothing when something below is %s", async (_, entry) => {
    const { files } = setup([inside("d")], { ...tree, [`${top}d/e`]: [entry] });
    await expect(files.list()).resolves.toBeUndefined();
  });

  it.each(["cut", "error"] as const)("gives nothing when a listing is %s", async (how) => {
    const { files, spoiled } = setup([inside("d")]);
    spoiled.set(`${top}d/e`, how);
    await expect(files.list()).resolves.toBeUndefined();
  });

  it("gives nothing when an item or a folder is gone", async () => {
    await expect(setup([inside("nothing")]).files.list()).resolves.toBeUndefined();
    await expect(setup([inside("gone", "x")]).files.list()).resolves.toBeUndefined();
    await expect(setup([inside()]).files.list()).resolves.toBeUndefined();
  });

  it("gives nothing of more items than a plan has sources, rather than a part", async () => {
    const many = Array.from(
      { length: MAX_PLAN_SOURCES },
      (_, at): FakeEntry => ({ name: `${at}`, kind: "f" }),
    );
    await expect(setup([inside("d")], { ...tree, [`${top}d`]: many }).files.list()).resolves.toBeUndefined();
  });

  it("gives nothing once another core runs", async () => {
    const { files, stop, requests } = setup([inside("f.txt")]);
    await files.list();
    stop();
    await expect(files.open(0, 0, signal)).resolves.toBeUndefined();
    await expect(files.list()).resolves.toBeUndefined();
    expect(requests).toHaveLength(1);
  });
});
