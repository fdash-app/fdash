import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { DirectoryListingSchema, type EntryDto, EntrySchema, encodeQuery } from "@fdash-app/contracts";
import { beforeAll, describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { askParts, listingItems, wholeListing } from "../harness/listing-parts.ts";
import { inMedia } from "../harness/requests.ts";
import { shortcutTo } from "../harness/shortcut.ts";

describe("a shortcut of Windows", { timeout: 60_000 }, () => {
  const core = useTestedCore();
  const folder = (...names: string[]) => join(core().media, "shortcuts", ...names);
  const listed = async (): Promise<readonly EntryDto[]> => {
    const answer = await core().request(`/fs/list${encodeQuery({ path: "/media/shortcuts" })}`);
    return DirectoryListingSchema.parse(await answer.json()).entries;
  };
  const stat = async (name: string): Promise<EntryDto> => {
    const answer = await core().request(`/fs/stat${encodeQuery({ path: `/media/shortcuts/${name}` })}`);
    return EntrySchema.parse(await answer.json());
  };

  beforeAll(async () => {
    await mkdir(folder("target"), { recursive: true });
    const write = (name: string, path: string, kind: "folder" | "file" = "folder") =>
      writeFile(folder(name), shortcutTo(path, kind));
    await write("folder.lnk", folder("target"));
    await write("file.lnk", folder("target"), "file");
    await write("outside.lnk", join(core().media, ".."));
    await writeFile(folder("text.lnk"), "no shortcut");
  });

  it("to a folder of the storage says which and stays a file, and no other says anything", async () => {
    const to = inMedia("shortcuts", "target");
    const entries = await listed();
    const told = entries.filter((entry) => entry.kind === "file");
    expect(told.map((entry) => [entry.displayName, entry.shortcut])).toEqual([
      ["file.lnk", undefined],
      ["folder.lnk", to],
      ["outside.lnk", undefined],
      ["text.lnk", undefined],
    ]);
    expect((await stat("folder.lnk")).shortcut).toEqual(to);
    const parts = wholeListing(await listingItems(await askParts(core(), "/media/shortcuts", {})));
    expect(parts.entries).toEqual(entries);
  });
});
