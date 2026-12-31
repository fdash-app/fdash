import type { EntryDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { rootsView } from "../roots/app-root.ts";
import { entryIcon, rowEntryIcon } from "./file-type.ts";
import { entryRows, rootRows } from "./listing-view.ts";

function row(displayName: string, kind: EntryDto["kind"] = "file") {
  const [entry] = entryRows([
    { path: { rootId: "m", segments: [displayName] }, displayName, kind, mtimeMs: 0, isHidden: false },
  ]);
  if (entry === undefined) throw new Error("no row");
  return entry;
}

describe("rowEntryIcon", () => {
  it("shows an added folder as a folder and a root as a disk", () => {
    const rows = rootRows(
      [[], ["Photos"]].map((segments) => ({
        path: { rootId: "media", segments },
        label: "x",
        readOnly: false,
      })),
    );
    expect(rows.map(rowEntryIcon)).toEqual(["root", "folder"]);
  });
});

describe("entryIcon", () => {
  it("gives every file the generic file icon: formats are file types of plugins (OQ-7)", () => {
    expect(["a.MP3", "b.jpeg", "f.bin", "noext", ".hidden"].map((name) => entryIcon(row(name).kind))).toEqual(
      ["file", "file", "file", "file", "file"],
    );
  });

  it("uses the kind for folders, links, other items and roots", () => {
    expect(entryIcon(row("x.mp3", "directory").kind)).toBe("folder");
    expect(entryIcon(row("x.mp3", "symlink").kind)).toBe("symlink");
    expect(entryIcon(row("fifo", "other").kind)).toBe("other");
    const [root] = rootRows(
      rootsView([
        {
          path: { rootId: "media", segments: [] },
          label: "Media",
          capabilities: {
            writable: true,
            caseSensitive: true,
            supportsSymlinks: true,
            supportsPosixPermissions: true,
          },
        },
      ]).locations,
    );
    expect(root === undefined ? undefined : entryIcon(root.kind)).toBe("root");
  });
});
