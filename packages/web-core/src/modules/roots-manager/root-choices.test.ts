import type { RootChoiceDto, RootDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { rootRows } from "../../listing/listing-view.ts";
import { offeredRoots } from "../../roots/app-root.ts";
import { presentRoots, withRootHidden, withRootName } from "./root-choices.ts";

const root = (rootId: string, label: string): RootDto => ({
  path: { rootId, segments: [] },
  label,
  capabilities: {
    writable: true,
    caseSensitive: true,
    supportsSymlinks: true,
    supportsPosixPermissions: true,
  },
});
const roots = [root("media", "Media"), root("work", "Work"), root("e", "E:")];

describe("the user's choices of roots", () => {
  it("shows a root without a record under its own name, so a new disk appears", () => {
    expect(presentRoots(roots, [{ rootId: "gone", hidden: true }])).toEqual(roots);
  });

  it("gives a root the user's name and keeps the configured one", () => {
    const shown = presentRoots(roots, [{ rootId: "e", name: "Stick" }]);
    expect(shown[2]).toMatchObject({ label: "Stick", configuredLabel: "E:", path: { rootId: "e" } });
  });

  it("leaves a hidden root out of a choice and keeps it known by name", () => {
    const shown = presentRoots(roots, [{ rootId: "work", hidden: true, name: "Job" }]);
    expect(shown.map((one) => one.label)).toEqual(["Media", "Job", "E:"]);
    expect(offeredRoots(shown).map((one) => one.label)).toEqual(["Media", "E:"]);
    expect(rootRows(shown).map((row) => row.displayName)).toEqual(["Media", "E:"]);
  });

  it("writes one record per root and removes one that says nothing", () => {
    let records: RootChoiceDto[] = withRootHidden([], "media", true);
    records = withRootName(records, "work", "  Job  ", "Work");
    records = withRootName(records, "media", "Films", "Media");
    expect(records).toEqual([
      { rootId: "media", hidden: true, name: "Films" },
      { rootId: "work", name: "Job" },
    ]);
    records = withRootHidden(records, "media", false);
    expect(records[0]).toEqual({ rootId: "media", name: "Films" });
    records = withRootName(records, "media", null, "Media");
    expect(records).toEqual([{ rootId: "work", name: "Job" }]);
  });

  it.each(["", "   ", "Work", " Work "])("goes back to the configured name for %j", (name) => {
    expect(withRootName([{ rootId: "work", name: "Job" }], "work", name, "Work")).toEqual([]);
  });

  it("keeps the mark of a hidden root that goes back to its name", () => {
    expect(withRootName([{ rootId: "work", hidden: true, name: "Job" }], "work", null, "Work")).toEqual([
      { rootId: "work", hidden: true },
    ]);
  });

  it("cuts a name to the longest one", () => {
    expect(withRootName([], "work", "a".repeat(200), "Work")[0]?.name).toHaveLength(100);
  });
});
