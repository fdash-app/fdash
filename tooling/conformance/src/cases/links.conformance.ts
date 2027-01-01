import { lstat, mkdir, readdir, readFile, symlink, writeFile } from "node:fs/promises";
import { join } from "node:path";
import {
  DirectoryListingSchema,
  type EntryDto,
  EntrySchema,
  encodeQuery,
  type ListingItem,
} from "@fdash-app/contracts";
import { beforeAll, describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { askParts, listingItems, wholeListing } from "../harness/listing-parts.ts";
import { submitOperations, type TestOperation } from "../harness/operations.ts";
import { inMedia, refusal, stopped, succeeded } from "../harness/requests.ts";

/** Windows says of a link itself whether it is a folder, so a link to nothing and a circle are told as folders there. */
const LINK_SAYS_ITS_KIND = process.platform === "win32";

/** A junction needs no rights on Windows; elsewhere the type of a link is ignored. A link to a file needs rights there. */
const CANNOT_LINK_FILES = process.platform === "win32";

describe("what a link leads to", { timeout: 60_000 }, () => {
  const core = useTestedCore({ plugins: true });
  const folder = (...names: string[]) => join(core().media, "links", ...names);
  const linkTo = (target: string, name: string) => symlink(target, folder(name), "junction");
  const listed = async (path = "/media/links"): Promise<readonly EntryDto[]> =>
    DirectoryListingSchema.parse(await (await core().request(`/fs/list${encodeQuery({ path })}`)).json())
      .entries;
  const inParts = async (more: Readonly<Record<string, string>> = {}): Promise<readonly ListingItem[]> =>
    listingItems(await askParts(core(), "/media/links", more));
  const linkOf = async (name: string) =>
    (await listed()).find((entry) => entry.displayName === name)?.symlink;
  const target = (name: string) => inMedia("links", name);

  beforeAll(async () => {
    await mkdir(folder("folder"), { recursive: true });
    await writeFile(folder("file.txt"), "content");
    await linkTo(folder("folder"), "to-folder");
    await linkTo(folder("missing"), "broken");
    // Beside the root, where the core keeps nothing of the tests.
    await linkTo(join(core().media, ".."), "outside");
    await linkTo(folder("round"), "square");
    await linkTo(folder("square"), "round");
    if (!CANNOT_LINK_FILES) await symlink("file.txt", folder("to-file"));
  });

  it("is told beside the target, and also where it lies outside the storage", async () => {
    const folderTo = (name: string) => ({ target: target(name), targetKind: "directory" });
    expect(await linkOf("to-folder")).toEqual(folderTo("folder"));
    expect(await linkOf("outside")).toEqual({ targetKind: "directory" });
    const dead = { broken: "missing", square: "round", round: "square" };
    for (const [name, aimed] of Object.entries(dead))
      expect(await linkOf(name), name).toEqual(LINK_SAYS_ITS_KIND ? folderTo(aimed) : {});
    const { entries } = wholeListing(await inParts());
    expect(entries).toEqual(await listed());
    const stat = await core().request(`/fs/stat${encodeQuery({ path: "/media/links/to-folder" })}`);
    expect(EntrySchema.parse(await stat.json()).symlink?.targetKind).toBe("directory");
  });

  it("refuses to open a link to nothing", async () => {
    const answer = await core().request(`/fs/list${encodeQuery({ path: "/media/links/broken" })}`);
    await refusal(answer, 404, "NOT_FOUND");
  });

  it.skipIf(CANNOT_LINK_FILES)("is a file for a link to one", async () => {
    expect(await linkOf("to-file")).toEqual({ target: target("file.txt"), targetKind: "file" });
  });

  it("changes the tag of a listing when a link comes to lead somewhere", async () => {
    await linkTo(folder("later"), "waiting");
    const { tag } = wholeListing(await inParts());
    expect((await inParts({ known: tag }))[0]).toMatchObject({ type: "same" });
    await mkdir(folder("later"));
    expect((await inParts({ known: tag }))[0]).toMatchObject({ type: "start" });
    expect(await linkOf("waiting")).toEqual({ target: target("later"), targetKind: "directory" });
  });

  it("takes new items into a folder through a link to it, and never a folder into itself", async () => {
    await mkdir(folder("source", "deep"), { recursive: true });
    await writeFile(folder("source", "a.txt"), "A");
    await linkTo(folder("source", "deep"), "into-source");
    const copy = async (from: string[], to: string[]) => {
      const [fromPath, toPath] = [inMedia("links", ...from), inMedia("links", ...to)];
      const job = await submitOperations(core(), [{ type: "copy", from: fromPath, to: toPath }]);
      return stopped(core(), job.id);
    };
    succeeded(await copy(["file.txt"], ["to-folder", "copied.txt"]));
    expect(await readFile(folder("folder", "copied.txt"), "utf8")).toBe("content");
    const refused = await copy(["source"], ["into-source", "source"]);
    expect([refused.status, refused.error?.code]).toEqual(["failed", "CYCLE"]);
    expect(await readdir(folder("source", "deep"))).toEqual([]);
  });
});

describe("a link that leads out of the storage", { timeout: 60_000 }, () => {
  const core = useTestedCore({ plugins: true });
  /** Beside the root: in no folder of the storage. */
  const beyond = (...names: string[]) => join(core().media, "..", "beyond", ...names);
  const media = (...names: string[]) => join(core().media, ...names);
  const run = async (operation: TestOperation) =>
    stopped(core(), (await submitOperations(core(), [operation])).id);
  const names = async (path: string): Promise<readonly string[]> => {
    const answer = await core().request(`/fs/list${encodeQuery({ path })}`);
    expect(answer.status).toBe(200);
    return DirectoryListingSchema.parse(await answer.json()).entries.map((entry) => entry.displayName);
  };

  beforeAll(async () => {
    await mkdir(beyond("deep"), { recursive: true });
    await writeFile(beyond("deep", "far.txt"), "far away");
    await writeFile(media("here.txt"), "here");
    await symlink(beyond(), media("away"), "junction");
    await mkdir(media("holder"));
    await symlink(beyond(), media("holder", "away"), "junction");
    await mkdir(media("real"));
    await writeFile(media("real", "same.txt"), "one file");
    await symlink(media("real"), media("again"), "junction");
  });

  it("is listed, read and written as the folder it leads to", async () => {
    expect(await names("/media/away/deep")).toEqual(["far.txt"]);
    const path = "/media/away/deep/far.txt";
    const content = await core().request(`/fs/content${encodeQuery({ path })}`);
    expect([content.status, await content.text()]).toEqual([200, "far away"]);
    const from = inMedia("here.txt");
    succeeded(await run({ type: "copy", from, to: inMedia("away", "deep", "here.txt") }));
    expect(await readFile(beyond("deep", "here.txt"), "utf8")).toBe("here");
  });

  it("is moved and deleted as the link, and nothing walks through it", async () => {
    succeeded(await run({ type: "copy", from: inMedia("holder"), to: inMedia("copied") }));
    const copied = await lstat(media("copied", "away")).catch(() => undefined);
    // A link where the system can make one, and nothing where it cannot.
    expect(copied?.isSymbolicLink() ?? true).toBe(true);
    succeeded(await run({ type: "move", from: inMedia("holder", "away"), to: inMedia("moved") }));
    expect((await lstat(media("moved"))).isSymbolicLink()).toBe(true);
    succeeded(await run({ type: "delete", path: inMedia("moved") }));
    succeeded(await run({ type: "delete", path: inMedia("copied") }));
    expect(await readFile(beyond("deep", "far.txt"), "utf8")).toBe("far away");
  });

  it("knows one file reached through a link and directly", async () => {
    const [from, to] = [inMedia("real", "same.txt"), inMedia("again", "same.txt")];
    const job = await run({ type: "move", from, to });
    expect(job.status).toBe("failed");
    expect(await readFile(media("real", "same.txt"), "utf8")).toBe("one file");
    const folder = await run({ type: "copy", from: inMedia("real"), to: inMedia("again", "real") });
    expect([folder.status, folder.error?.code]).toEqual(["failed", "CYCLE"]);
  });
});

describe("a link into a storage that is read-only", { timeout: 60_000 }, () => {
  const core = useTestedCore({ plugins: true, roots: [{ id: "media" }, { id: "films", readOnly: true }] });

  beforeAll(async () => {
    await writeFile(join(core().media, "here.txt"), "here");
    await symlink(core().root("films"), join(core().media, "films"), "junction");
  });

  it("takes nothing into it", async () => {
    const [from, to] = [inMedia("here.txt"), inMedia("films", "here.txt")];
    const job = await stopped(core(), (await submitOperations(core(), [{ type: "copy", from, to }])).id);
    expect(job.status).toBe("failed");
    expect(await readdir(core().root("films"))).toEqual([]);
  });
});
