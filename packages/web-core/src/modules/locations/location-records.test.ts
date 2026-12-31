import type { LocationRecordDto, RootDto, VfsPathDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { isEntryRow, rootRows } from "../../listing/listing-view.ts";
import { offeredLocations, rootsView } from "../../roots/app-root.ts";
import {
  presentLocations,
  withLocationAdded,
  withLocationHidden,
  withLocationName,
  withLocationRemoved,
} from "./location-records.ts";

const root = (rootId: string, label: string, writable = true): RootDto => ({
  path: { rootId, segments: [] },
  label,
  capabilities: { writable, caseSensitive: true, supportsSymlinks: true, supportsPosixPermissions: true },
});
const roots = [root("media", "Media"), root("work", "Work", false), root("e", "E:")];
const at = (rootId: string, ...segments: string[]): VfsPathDto => ({ rootId, segments });
const labels = (records: readonly LocationRecordDto[], home?: VfsPathDto) =>
  presentLocations(
    rootsView(roots, home === undefined ? undefined : { path: home, name: "Home" }),
    records,
  ).locations.map((one) => one.label);

describe("the storage as a user sees it", () => {
  it("shows every root under its own name without a record, so a new disk appears", () => {
    expect(labels([{ path: at("gone"), hidden: true }])).toEqual(["Media", "Work", "E:"]);
  });

  it("puts the home folder first where the core tells one that is no root", () => {
    expect(labels([], at("work", "home", "me"))).toEqual(["Home", "Media", "Work", "E:"]);
    expect(labels([], at("e"))).toEqual(["Media", "Work", "E:"]);
    const home = rootsView(roots, { path: at("work", "me"), name: "Home" }).locations[0];
    expect(home).toMatchObject({ readOnly: true });
    expect(home?.added).toBeUndefined();
  });

  it("gives a root the user's name, also in paths, and keeps its own", () => {
    const view = presentLocations(rootsView(roots), [{ path: at("e"), name: "Stick" }]);
    expect(view.roots[2]).toMatchObject({ label: "Stick", configuredLabel: "E:" });
    expect(view.locations[2]).toMatchObject({ label: "Stick", originalName: "E:" });
  });

  it("leaves a hidden one out of a choice and keeps the root known by name", () => {
    const view = presentLocations(rootsView(roots), [{ path: at("work"), hidden: true, name: "Job" }]);
    expect(view.roots.map((one) => one.label)).toEqual(["Media", "Job", "E:"]);
    expect(offeredLocations(view.locations).map((one) => one.label)).toEqual(["Media", "E:"]);
    expect(rootRows(view.locations).map((row) => row.displayName)).toEqual(["Media", "E:"]);
  });

  it("lists added folders after the storage, named after the folder", () => {
    const view = presentLocations(rootsView(roots), [
      { path: at("work", "a", "Films") },
      { path: at("gone", "Music"), name: "Songs" },
    ]);
    expect(view.locations.slice(3)).toEqual([
      { path: at("work", "a", "Films"), label: "Films", readOnly: true, added: true },
      { path: at("gone", "Music"), label: "Songs", originalName: "Music", readOnly: false, added: true },
    ]);
    expect(view.roots).toHaveLength(3);
  });

  it("gives an added folder a row of its own, which no root's row is", () => {
    const view = presentLocations(rootsView(roots), [{ path: at("media", "work") }]);
    const names = rootRows(view.locations).map((row) => row.name);
    expect(names.slice(0, 3)).toEqual(["media", "work", "e"]);
    expect(new Set(names).size).toBe(4);
  });
});

describe("the records", () => {
  it("hold one record per place and drop one about a root that says nothing", () => {
    let records = withLocationHidden([], at("media"), true);
    records = withLocationName(records, at("work"), "  Job  ", "Work");
    records = withLocationName(records, at("media"), "Films", "Media");
    expect(records).toEqual([
      { path: at("media"), name: "Films", hidden: true },
      { path: at("work"), name: "Job" },
    ]);
    records = withLocationHidden(records, at("media"), false);
    records = withLocationName(records, at("media"), null, "Media");
    expect(records).toEqual([{ path: at("work"), name: "Job" }]);
  });

  it("keep an added folder that says nothing until it is removed", () => {
    let records = withLocationAdded([], at("media", "Films"));
    records = withLocationAdded(records, at("media", "Films"));
    records = withLocationHidden(records, at("media", "Films"), true);
    records = withLocationHidden(records, at("media", "Films"), false);
    expect(records).toEqual([{ path: at("media", "Films") }]);
    expect(withLocationRemoved(records, at("media", "Films"))).toEqual([]);
  });

  it("add no root, which is there anyway", () => {
    expect(withLocationAdded([], at("media"))).toEqual([]);
  });

  it.each(["", "   ", "Work", " Work "])("go back to the own name for %j", (name) => {
    expect(withLocationName([{ path: at("work"), name: "Job" }], at("work"), name, "Work")).toEqual([]);
  });

  it("cut a name to the longest one", () => {
    expect(withLocationName([], at("work"), "a".repeat(200), "Work")[0]?.name).toHaveLength(100);
  });
});

describe("a location in the overview", () => {
  it("is a link: no row of it is an entry, so no command of files acts on the folder behind it", () => {
    const view = presentLocations(rootsView(roots, { path: at("media", "me"), name: "Home" }), [
      { path: at("media", "a", "Films") },
    ]);
    const rows = rootRows(view.locations);
    expect(rows).toHaveLength(5);
    expect(rows.map((row) => row.kind)).toEqual(["root", "root", "root", "root", "root"]);
    expect(rows.filter(isEntryRow)).toEqual([]);
  });
});
