import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { DirectoryListingSchema, encodeQuery } from "@fdash-app/contracts";
import { beforeAll, describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { hideItem } from "../harness/hide-item.ts";
import { askParts, listingItems, wholeListing } from "../harness/listing-parts.ts";

const ON_WINDOWS = process.platform === "win32";

describe("hidden items", { timeout: 60_000 }, () => {
  const core = useTestedCore();
  const file = (name: string) => join(core().media, "hidden-items", name);
  const names = async (hidden: boolean) => {
    const query = encodeQuery({ path: "/media/hidden-items", ...(hidden ? { hidden: "true" } : {}) });
    const listing = DirectoryListingSchema.parse(await (await core().request(`/fs/list${query}`)).json());
    return listing.entries.map((entry) => entry.displayName).sort();
  };

  beforeAll(async () => {
    await mkdir(join(core().media, "hidden-items"));
    for (const name of [".dotted", ".fdash-tmp-1", "marked", "plain"]) await writeFile(file(name), "");
    await hideItem(file("marked"));
  });

  it("are what the system hides, and the temporary files of fdash", async () => {
    // Windows hides by a mark, so a dot says nothing there; elsewhere the dot is all there is.
    expect(await names(false)).toEqual(ON_WINDOWS ? [".dotted", "plain"] : ["marked", "plain"]);
    expect(await names(true)).toEqual([".dotted", ".fdash-tmp-1", "marked", "plain"]);
  });

  it.runIf(ON_WINDOWS)("make another listing when only the mark changed", async () => {
    const ask = async (more: Readonly<Record<string, string>>) =>
      listingItems(await askParts(core(), "/media/hidden-items", { hidden: "true", ...more }));
    const { tag } = wholeListing(await ask({}));
    expect(await ask({ known: tag })).toEqual([{ type: "same", tag }]);
    await hideItem(file("plain"));
    expect(wholeListing(await ask({ known: tag })).tag).not.toBe(tag);
  });
});
