import type { RootDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { rowEntryIcon } from "../listing/file-type.ts";
import { rootRows } from "../listing/listing-view.ts";
import { pathLabel } from "../navigation/crumbs.ts";
import { TEXT_FORM_STYLE } from "../paths/path-style.ts";
import { changedRoots, onRemovableDisk, placeIcon, rootName, rootsView } from "./app-root.ts";

const root = (rootId: string, kind?: "disk" | "removable"): RootDto => ({
  path: { rootId, segments: [] },
  label: rootId,
  ...(kind === undefined ? {} : { kind }),
  capabilities: {
    writable: true,
    caseSensitive: true,
    supportsSymlinks: true,
    supportsPosixPermissions: true,
  },
});

const STICK = "usb-1a2b3c4d";
const roots = [root("media"), root("c", "disk"), root(STICK, "removable")];

describe("a disk that is taken out", () => {
  it("has an icon of its own, and a folder on it that of a folder", () => {
    const { locations } = rootsView(roots);
    expect(locations.map(placeIcon)).toEqual(["root", "root", "removable"]);
    expect(rootRows(locations).map(rowEntryIcon)).toEqual(["root", "root", "removable"]);
    expect(placeIcon({ path: { rootId: STICK, segments: ["Photos"] }, removable: true })).toBe("folder");
  });

  it("is where a path of it is, also inside an archive", () => {
    const archive = { rootId: STICK, segments: ["a.zip"] };
    const inside = { rootId: STICK, mount: { source: archive, providerId: "p.zip" }, segments: ["b"] };
    expect(onRemovableDisk(inside, roots)).toBe(true);
    expect(onRemovableDisk({ rootId: "c", segments: [] }, roots)).toBe(false);
    expect(onRemovableDisk({ rootId: "usb-00000000", segments: [] }, roots)).toBe(false);
  });

  it("is among the roots that changed when it comes or goes, and no other is", () => {
    const without = roots.slice(0, 2);
    expect([...changedRoots(roots, without)]).toEqual([STICK]);
    expect([...changedRoots(without, roots)]).toEqual([STICK]);
    expect([...changedRoots(roots, roots)]).toEqual([]);
  });
});

describe("the name of a root", () => {
  const known = [{ path: { rootId: "usb-1a2b3c4d", segments: [] }, label: "E:", capabilities: {} as never }];

  it('is its label, and "USB disk" for a removable disk that is not there', () => {
    expect(rootName("usb-1a2b3c4d", known)).toBe("E:");
    expect(rootName("usb-1a2b3c4d", [])).toBe("USB disk");
    expect(rootName("media", [])).toBe("media");
    const path = { rootId: "usb-1a2b3c4d", segments: ["photos", "a.jpg"] };
    expect(pathLabel(path, [], "Locations", TEXT_FORM_STYLE)).toBe("USB disk / photos / a.jpg");
    // What is typed or copied says which disk.
    expect(TEXT_FORM_STYLE.text(path)).toBe("/usb-1a2b3c4d/photos/a.jpg");
  });
});
