import { mkdir, readdir, readFile, symlink, writeFile } from "node:fs/promises";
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
import { submitOperations } from "../harness/operations.ts";
import { inMedia, stopped, succeeded } from "../harness/requests.ts";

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

  it("is told beside the target, and nothing of what leads nowhere, in a circle or out of the root", async () => {
    expect(await linkOf("to-folder")).toEqual({ target: target("folder"), targetKind: "directory" });
    for (const name of ["broken", "outside", "round", "square"]) expect(await linkOf(name), name).toEqual({});
    const { entries } = wholeListing(await inParts());
    expect(entries).toEqual(await listed());
    const stat = await core().request(`/fs/stat${encodeQuery({ path: "/media/links/to-folder" })}`);
    expect(EntrySchema.parse(await stat.json()).symlink?.targetKind).toBe("directory");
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
