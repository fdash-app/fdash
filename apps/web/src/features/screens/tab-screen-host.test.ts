import type { VfsPathDto } from "@fdash-app/contracts";
import {
  activeTab,
  type CoreClient,
  type FilesAround,
  NOT_IN_PAGE,
  openViewer,
  type ScreenOption,
  switchViewer,
} from "@fdash-app/web-core";
import { expect, it } from "vitest";
import { WorkspaceStore } from "../workspace/workspace-store.ts";
import { type ScreenShell, tabScreenHost } from "./tab-screen-host.ts";

const FOLDER: VfsPathDto = { rootId: "work", segments: [] };

function hostOf(isAttended: boolean) {
  const done: string[] = [];
  const note = (what: string) => {
    done.push(what);
    return null;
  };
  const shell: Partial<ScreenShell> = {
    isAttended: () => isAttended,
    openPluginSettings: () => note("settings"),
    showFile: () => note("show"),
    viewFile: () => note("view"),
    pickFolder: async () => {
      done.push("choose");
      return FOLDER;
    },
  };
  const host = tabScreenHost({
    client: {} as CoreClient,
    store: {} as WorkspaceStore,
    tabId: "1",
    screen: {} as ScreenOption,
    isShown: () => true,
    rowsOfTab: () => undefined,
    aroundNow: () => undefined,
    tellAround: () => undefined,
    shell: () => shell as ScreenShell,
  });
  const all = async () => [
    host.openSettings(undefined),
    host.showFile(FOLDER, false),
    host.showFile(FOLDER, true),
    await host.chooseFiles(undefined),
  ];
  return { done, all };
}

it("takes the user elsewhere only out of the screen they are in", async () => {
  const { done, all } = hostOf(false);
  const refused = NOT_IN_PAGE;
  expect(await all()).toMatchObject([refused, refused, refused, refused]);
  expect(done).toEqual([]);
});

it("does what the screen asks while the user is in it", async () => {
  const { done, all } = hostOf(true);
  expect(await all()).toMatchObject([null, null, null, [{ path: FOLDER, kind: "directory" }]]);
  expect(done).toEqual(["settings", "show", "view", "choose"]);
});

it("waits for the content of a file it was opened for by name, and goes on when another viewer has the same screen", async () => {
  const store = new WorkspaceStore();
  const { getState, dispatch, newTabId } = store;
  const path = { rootId: "work", segments: ["a.txt"] };
  openViewer(
    { workspace: getState(), dispatch, newTabId, noteTabMove: () => undefined, layout: "dual" },
    { viewerId: "notes.short", path, opener: null, byName: true },
  );
  const { id } = activeTab(getState());
  const host = tabScreenHost({
    client: {} as CoreClient,
    store,
    tabId: id,
    screen: {} as ScreenOption,
    isShown: () => true,
    rowsOfTab: () => undefined,
    aroundNow: () => undefined,
    tellAround: () => undefined,
    shell: () => ({}) as ScreenShell,
  });
  const right = host.whenRight();
  switchViewer({ workspace: getState(), dispatch }, id, "notes.long");
  expect(await right).toBe(true);
  expect(host.whenRight()).toBeUndefined();
});

it("opens a viewer with the files around its own, and without them while the list is not loaded", () => {
  const store = new WorkspaceStore();
  const { getState, dispatch, newTabId } = store;
  const path = { rootId: "work", segments: ["a.txt"] };
  openViewer(
    { workspace: getState(), dispatch, newTabId, noteTabMove: () => undefined, layout: "dual" },
    { viewerId: "notes.short", path, opener: null },
  );
  let around: FilesAround | undefined;
  const asked: VfsPathDto[] = [];
  const host = tabScreenHost({
    client: {} as CoreClient,
    store,
    tabId: activeTab(getState()).id,
    screen: {} as ScreenOption,
    isShown: () => true,
    rowsOfTab: () => undefined,
    aroundNow: (of) => {
      asked.push(of);
      return around;
    },
    tellAround: () => undefined,
    shell: () => ({ locale: "en" }) as ScreenShell,
  });
  expect(host.opening()).toEqual({ locale: "en", file: { path } });
  around = { before: [], after: [], index: 0, count: 1 };
  expect(host.opening()).toEqual({ locale: "en", file: { path }, around });
  expect(asked).toEqual([path, path]);
});
