// @vitest-environment happy-dom
import type { EntryDto, PluginDto } from "@fdash-app/contracts";
import {
  activeTab,
  type CoreClient,
  DEFAULT_TAB_DEFAULTS,
  findTab,
  nameCollator,
  openViewer,
  type TabState,
} from "@fdash-app/web-core";
import { act, cleanup, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { answerListing, listingItems } from "../../test-support/listing.ts";
import { renderHookWithApp } from "../../test-support/render.tsx";
import { listingsQueryKey } from "../panel/listing-queries.ts";
import { type NarrowingOf, usePanelViews } from "../panel/use-panel-view.ts";
import { useWorkspace, WorkspaceStore } from "../workspace/workspace-store.ts";
import { useNeighbours } from "./use-neighbours.ts";

afterEach(cleanup);

const PHOTOS = { rootId: "media", segments: ["photos"] };
const pathOf = (name: string) => ({ ...PHOTOS, segments: [...PHOTOS.segments, name] });
const entry = (name: string, size: number): EntryDto => ({
  ...{ path: pathOf(name), displayName: name, kind: "file", size, mtimeMs: 0 },
  isHidden: name.startsWith("."),
});
const PLUGIN: PluginDto = {
  ...{ id: "image", name: "Image", version: "1.0.0", source: "builtin", status: "enabled", commands: [] },
  permissions: { fs: "read", network: [] },
  viewers: [
    {
      ...{ id: "image.view", title: "Image", page: "ui/index.html", mobile: true },
      ...{ extensions: [".png"], mimeTypes: [], fileTypes: [] },
    },
  ],
};

/** A viewer of `a.png` beside the list of the photos, which are sorted by name at first. */
async function viewing({ opener = true }: { readonly opener?: boolean } = {}) {
  const disk = { entries: [entry("a.png", 3), entry("b.png", 9), entry("c.png", 1), entry("d.txt", 5)] };
  const asked = { listings: 0 };
  const client: Partial<CoreClient> = {
    listRoots: async () => ({ ok: true, value: { roots: [] } }),
    listPlugins: async () => ({ ok: true, value: { plugins: [PLUGIN], restartRequired: false } }),
    readListing: async ({ known }, onItem) => {
      asked.listings += 1;
      return answerListing(listingItems(PHOTOS, disk.entries), known, onItem);
    },
  };
  const store = new WorkspaceStore();
  if (opener) store.dispatch({ type: "navigate", location: PHOTOS });
  const list = activeTab(store.getState()).id;
  const context = {
    workspace: store.getState(),
    dispatch: store.dispatch,
    newTabId: store.newTabId,
    noteTabMove: () => undefined,
    layout: "dual",
  } as const;
  openViewer(context, { viewerId: "image.view", path: pathOf("a.png"), opener: opener ? list : null });
  const viewer = activeTab(store.getState()).id;
  const looks = {
    collator: nameCollator("en"),
    tabDefaults: { ...DEFAULT_TAB_DEFAULTS, sort: { key: "size", dir: "asc" } as const },
    narrowing: (() => null) as NarrowingOf,
  };
  const { result, rerender, queryClient } = renderHookWithApp(() => {
    const workspace = useWorkspace(store);
    usePanelViews(workspace, looks.collator, looks.narrowing);
    const shown = [findTab(workspace, viewer)].filter((tab): tab is TabState => tab !== undefined);
    return useNeighbours(store, shown, looks);
  }, client);
  await waitFor(() => expect(result.current.madeOf(viewer)?.[0]).toHaveLength(disk.entries.length));
  /** The files from the first one on, by asking around each. */
  const sequence = async (name = "a.png") => {
    const names: string[] = [];
    const answer = async (of: string) => {
      const told = await result.current.neighbours(viewer, pathOf(of));
      if (!told.ok) throw new Error(told.error.code);
      return told.value as { first: { displayName: string }; next?: { displayName: string } };
    };
    let next: string | undefined = (await answer(name)).first.displayName;
    while (next !== undefined) {
      names.push(next);
      next = (await answer(next)).next?.displayName;
    }
    return names;
  };
  return { store, list, viewer, result, rerender, queryClient, looks, disk, asked, sequence };
}

describe("useNeighbours", () => {
  it("follows the order of the list the viewer was opened from, and says that it changed", async () => {
    const it = await viewing();
    expect(await it.sequence()).toEqual(["a.png", "b.png", "c.png"]);
    const before = it.result.current.madeOf(it.viewer);
    act(() => {
      it.store.dispatch({ type: "activateTab", tabId: it.list });
      it.store.dispatch({ type: "setSort", sort: { key: "size", dir: "desc" } });
    });
    expect(it.result.current.madeOf(it.viewer)).not.toEqual(before);
    expect(await it.sequence()).toEqual(["b.png", "a.png", "c.png"]);
  });

  it("lists the folder no second time while a panel shows it", async () => {
    const it = await viewing();
    await waitFor(() => expect(it.queryClient.isFetching()).toBe(0));
    expect(it.asked.listings).toBe(1);
    await it.sequence();
    expect(it.asked.listings).toBe(1);
  });

  it("tells what a narrowed list shows", async () => {
    const it = await viewing();
    const narrowing = {
      serverFilter: "c",
      keeps: (row: { displayName: string }) => row.displayName === "c.png",
    };
    it.looks.narrowing = (tab) => (tab.id === it.list ? narrowing : null);
    it.rerender();
    // The shown image counts although the filter hides it.
    expect(await it.sequence()).toEqual(["a.png", "c.png"]);
    expect(await it.sequence("c.png")).toEqual(["c.png"]);
  });

  it("follows the folder, and does not know a file that is gone", async () => {
    const it = await viewing();
    const before = it.result.current.madeOf(it.viewer);
    it.disk.entries = [entry("a.png", 3), entry("a2.png", 1)];
    await act(() => it.queryClient.invalidateQueries({ queryKey: listingsQueryKey }));
    await waitFor(() => expect(it.result.current.madeOf(it.viewer)?.[0]).toHaveLength(2));
    expect(it.result.current.madeOf(it.viewer)).not.toEqual(before);
    expect(await it.sequence()).toEqual(["a.png", "a2.png"]);
    expect(await it.result.current.neighbours(it.viewer, pathOf("b.png"))).toMatchObject({
      ok: false,
      error: { code: "NOT_FOUND" },
    });
  });

  it("still tells what is around a file that was deleted, also together with the next one", async () => {
    const it = await viewing();
    expect(await it.sequence()).toEqual(["a.png", "b.png", "c.png"]);
    await it.result.current.neighbours(it.viewer, pathOf("a.png"));
    it.disk.entries = [entry("c.png", 1), entry("d.png", 1)];
    await act(() => it.queryClient.invalidateQueries({ queryKey: listingsQueryKey }));
    await waitFor(() => expect(it.result.current.madeOf(it.viewer)?.[0]).toHaveLength(2));
    // The page may have stepped to b.png before it heard that both are gone.
    for (const name of ["a.png", "b.png"]) {
      expect(await it.result.current.neighbours(it.viewer, pathOf(name))).toMatchObject({
        value: { index: 0, count: 3, next: { displayName: "c.png" }, last: { displayName: "d.png" } },
      });
    }
    expect(await it.sequence("c.png")).toEqual(["c.png", "d.png"]);
  });

  it("knows what is around the file of a tab that is only about to be shown", async () => {
    const it = await viewing();
    const context = {
      workspace: it.store.getState(),
      dispatch: it.store.dispatch,
      newTabId: it.store.newTabId,
      noteTabMove: () => undefined,
      layout: "dual",
    } as const;
    openViewer(context, { viewerId: "image.view", path: pathOf("b.png"), opener: it.list });
    const next = activeTab(it.store.getState()).id;
    expect(it.result.current.madeOf(next)).toBeUndefined();
    expect(it.result.current.around(next, pathOf("b.png"))).toMatchObject({
      before: [{ displayName: "a.png" }],
      after: [{ displayName: "c.png" }],
      index: 1,
      count: 3,
    });
  });

  it("still knows a file that vanished while a screen was on its way to it", async () => {
    const it = await viewing();
    expect(it.result.current.around(it.viewer, pathOf("a.png"))?.after).toHaveLength(2);
    it.disk.entries = [entry("a.png", 3), entry("c.png", 1)];
    await act(() => it.queryClient.invalidateQueries({ queryKey: listingsQueryKey }));
    await waitFor(() => expect(it.result.current.madeOf(it.viewer)?.[0]).toHaveLength(2));
    // The change is told for the file that the screen still shows.
    expect(it.result.current.around(it.viewer, pathOf("a.png"))?.after).toHaveLength(1);
    act(() => {
      it.store.dispatch({ type: "activateTab", tabId: it.list });
      it.store.dispatch({ type: "setSort", sort: { key: "size", dir: "asc" } });
    });
    // By its size it is the last one, which only a listing that had it can tell.
    expect(it.result.current.around(it.viewer, pathOf("b.png"))).toMatchObject({
      before: [{ displayName: "a.png" }, { displayName: "c.png" }],
      after: [],
      index: 2,
    });
  });

  it("counts a file that no listing had where its name stands", async () => {
    const it = await viewing();
    expect(it.result.current.around(it.viewer, pathOf("bb.png"))).toMatchObject({
      before: [{ displayName: "b.png" }, { displayName: "a.png" }],
      after: [{ displayName: "c.png" }],
      index: 2,
    });
  });

  it("goes by the settings of new tabs without that list", async () => {
    const it = await viewing({ opener: false });
    expect(await it.sequence()).toEqual(["c.png", "a.png", "b.png"]);
  });
});
