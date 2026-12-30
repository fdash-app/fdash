// @vitest-environment happy-dom
import type { PluginDto } from "@fdash-app/contracts";
import {
  activeTab,
  type CoreClient,
  type InputMode,
  isSureTab,
  openViewer,
  saveScreenState,
  viewerData,
} from "@fdash-app/web-core";
import { act, cleanup, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { renderHookWithApp } from "../../test-support/render.tsx";
import { DEFAULT_SETTINGS } from "../settings/use-settings.ts";
import { WorkspaceStore } from "../workspace/workspace-store.ts";
import { useViewers } from "./use-viewers.ts";

afterEach(cleanup);

const viewer = (id: string, source: PluginDto["source"]): PluginDto => ({
  id,
  name: id,
  version: "1.0.0",
  source,
  status: "enabled",
  permissions: { fs: "read", network: [] },
  commands: [],
  viewers: [
    {
      id: `${id}.text`,
      title: `${id} viewer`,
      page: "ui/index.html",
      fileTypes: [],
      extensions: [".log"],
      mimeTypes: [],
      mobile: true,
    },
  ],
});
const PLUGINS = [viewer("text-viewer", "builtin"), viewer("logs", "installed")];
const PATH = { rootId: "media", segments: ["app.log"] };
const FILE = { path: PATH, name: "app.log" };

function setup(
  defaultViewers: Record<string, string> = {},
  plugins: readonly PluginDto[] = PLUGINS,
  fileHints?: CoreClient["fileHints"],
  defaultEditors: Record<string, string> = {},
) {
  const saveDefault = vi.fn();
  const download = vi.fn();
  const store = new WorkspaceStore();
  const getSettings = async () => ({
    ok: true as const,
    value: {
      revision: 1,
      settings: { ...DEFAULT_SETTINGS, defaultViewers, defaultEditors },
      sets: { phone: {} },
      syncedAt: 0,
    },
  });
  let input: InputMode = "fine";
  const hook = renderHookWithApp(
    () =>
      useViewers({
        t: ((key: string) => key) as never,
        plugins,
        input,
        saveDefault,
        download,
        system: { offers: () => false, open: () => undefined },
        store,
        openContext: () => ({
          workspace: store.getState(),
          dispatch: store.dispatch,
          newTabId: store.newTabId,
          noteTabMove: () => undefined,
          layout: "dual",
        }),
      }),
    {
      getSettings,
      listPlugins: async () => ({ ok: true, value: { plugins: [...plugins], restartRequired: false } }),
      ...(fileHints === undefined ? {} : { fileHints }),
    },
  );
  /** The viewer's tab that is active. */
  const shown = () => viewerData(activeTab(store.getState()));
  const turnTo = (next: InputMode) => {
    input = next;
    hook.rerender();
  };
  return { hook, store, shown, saveDefault, download, turnTo };
}

/** A picture named as a text: `photo.log`. */
const ICON = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M0 0h24v24z"/></svg>';
const typesPlugin: PluginDto = {
  ...viewer("file-types", "builtin"),
  viewers: [],
  fileTypes: [
    {
      id: "text",
      title: "Text",
      extensions: [".log"],
      mimeTypes: [],
      iconSvg: ICON,
      content: [{ priority: 10, text: true }],
    },
    {
      id: "image",
      title: "Image",
      extensions: [".png"],
      mimeTypes: [],
      iconSvg: ICON,
      content: [{ priority: 50, magic: [{ offset: 0, hex: "89504e47" }] }],
    },
  ],
};
const imageViewer: PluginDto = {
  ...viewer("images", "builtin"),
  viewers: [
    {
      id: "images.view",
      title: "Images",
      page: "i.html",
      fileTypes: ["image"],
      extensions: [".png"],
      mimeTypes: [],
      mobile: true,
    },
  ],
};
const PHOTO = { path: { rootId: "media", segments: ["photo.log"] }, name: "photo.log", size: 10, mtimeMs: 5 };

const writer = (id: string): PluginDto => ({
  ...viewer(id, "installed"),
  viewers: [],
  screens: [{ id: `${id}.screen`, title: id }],
  editors: [
    {
      id: `${id}.edit`,
      title: `${id} editor`,
      screen: `${id}.screen`,
      fileTypes: [],
      extensions: [".log"],
      mimeTypes: [],
      mobile: true,
    },
  ],
});

describe("useViewers with editors", () => {
  const plugins = [...PLUGINS, writer("alpha"), writer("beta")];

  it("opens the file in its default editor, chosen apart from the viewer", async () => {
    const { hook, shown } = setup({ ".log": "text-viewer.text" }, plugins, undefined, {
      ".log": "beta.edit",
    });
    await waitFor(async () => {
      await act(async () => hook.result.current.controls.view(FILE, "editors"));
      expect(shown()?.viewerId).toBe("beta.edit");
    });
  });

  it("puts the editor in a viewer's tab and the viewer back", async () => {
    const { hook, store, shown } = setup({}, plugins);
    await act(async () => hook.result.current.controls.view(FILE));
    const tabId = activeTab(store.getState()).id;
    await act(async () => hook.result.current.controls.switchTo(FILE, tabId, "editors"));
    expect([activeTab(store.getState()).id, shown()?.viewerId]).toEqual([tabId, "alpha.edit"]);
    await act(async () => hook.result.current.controls.switchTo(FILE, tabId, "viewers"));
    expect(shown()?.viewerId).toBe("logs.text");
  });

  it("lists both in the question, and Always use of an editor leaves the viewers' choice", async () => {
    const { hook, shown, saveDefault } = setup({}, plugins);
    await act(async () => hook.result.current.controls.chooseViewer(FILE));
    const editor = hook.result.current.question?.editors.viewers[1];
    if (editor === undefined) throw new Error("no second editor");
    act(() => hook.result.current.choose(editor, true));
    expect(shown()?.viewerId).toBe("beta.edit");
    expect(saveDefault).toHaveBeenCalledWith(
      { defaultEditors: { ".log": "beta.edit" } },
      "viewers.remembered",
    );
  });

  it("offers the editors of the name when the content is of a type that none of them opens", async () => {
    const all = [typesPlugin, imageViewer, ...plugins];
    const { hook, shown } = setup({}, all, async () => ({
      ok: true,
      value: { items: [{ contentType: "image" }] },
    }));
    // Named as a log, a picture inside: the question, not an editor by itself.
    await waitFor(async () => {
      await act(async () => hook.result.current.controls.view(PHOTO, "editors"));
      expect(hook.result.current.question?.matches.viewers.map((each) => each.id)).toContain("images.view");
    });
    expect(hook.result.current.question?.editors.viewers.map((each) => each.id)).toEqual([
      "alpha.edit",
      "beta.edit",
    ]);
    expect(shown()).toBeUndefined();
    // Edit stays offered after the content is known.
    expect(hook.result.current.controls.count(PHOTO, "editors")).toBe(2);
  });

  it("offers nothing of editing while the plugin with the editor is switched off", () => {
    const off = [...PLUGINS, { ...writer("alpha"), status: "disabled" as const }];
    const { hook } = setup({}, off);
    expect(hook.result.current.controls.hasEditors).toBe(false);
    expect(hook.result.current.controls.count(FILE, "editors")).toBe(0);
  });
});

describe("useViewers", () => {
  it("opens the default viewer: a third-party one before a built-in one on a tie", async () => {
    const { hook, store, shown } = setup();
    const from = activeTab(store.getState()).id;
    expect(hook.result.current.controls.count(FILE)).toBe(2);
    await act(async () => hook.result.current.controls.view(FILE));
    expect(shown()).toEqual({ viewerId: "logs.text", path: PATH, opener: from, state: null });
  });

  it("keeps a viewer for the mouse open when the input turns to touch, and offers it no more", () => {
    const logs = viewer("logs", "installed");
    const plugins = [{ ...logs, viewers: logs.viewers?.map((each) => ({ ...each, mobile: false })) }];
    const atDesk = setup({}, plugins);
    atDesk.turnTo("coarse");
    expect(atDesk.hook.result.current.viewerOf("logs.text")?.id).toBe("logs.text");
    expect(atDesk.hook.result.current.controls.count(FILE)).toBe(0);
  });

  it("asks which viewer, opens the choice and remembers it for the extension", async () => {
    const { hook, shown, saveDefault } = setup();
    await act(async () => hook.result.current.controls.chooseViewer(FILE));
    const question = hook.result.current.question;
    expect(question?.matches.viewers.map((option) => option.id)).toEqual(["logs.text", "text-viewer.text"]);
    const builtin = question?.matches.viewers[1];
    if (builtin === undefined) throw new Error("no second viewer");
    act(() => hook.result.current.choose(builtin, true));
    expect(hook.result.current.question).toBeNull();
    expect(shown()?.viewerId).toBe("text-viewer.text");
    expect(saveDefault).toHaveBeenCalledWith(
      { defaultViewers: { ".log": "text-viewer.text" } },
      "viewers.remembered",
    );
  });

  it("remembers a viewer that is a described screen, and opens the next file in it on a phone too", async () => {
    const notes: PluginDto = {
      ...viewer("notes", "builtin"),
      screens: [{ id: "notes.show", title: "Notes" }],
      viewers: [
        {
          id: "notes.view",
          title: "Notes",
          screen: "notes.show",
          fileTypes: [],
          extensions: [".log"],
          mimeTypes: [],
          mobile: true,
        },
      ],
    };
    const plugins = [...PLUGINS, notes];
    const asked = setup({}, plugins);
    await act(async () => asked.hook.result.current.controls.chooseViewer(FILE));
    const option = asked.hook.result.current.question?.matches.viewers.find(({ id }) => id === "notes.view");
    if (option === undefined) throw new Error("the screen is not offered");
    act(() => asked.hook.result.current.choose(option, true));
    expect(asked.shown()?.viewerId).toBe("notes.view");
    expect(asked.saveDefault).toHaveBeenCalledWith(
      { defaultViewers: { ".log": "notes.view" } },
      "viewers.remembered",
    );
    cleanup();
    const next = setup({ ".log": "notes.view" }, plugins);
    next.turnTo("coarse");
    await waitFor(async () => {
      await act(async () => next.hook.result.current.controls.view(FILE));
      expect(next.shown()?.viewerId).toBe("notes.view");
    });
  });

  it("keeps what a screen saved when the other viewer has the same one", async () => {
    const both = ["notes.short", "notes.long"].map((id) => ({
      ...{ id, title: id, screen: "notes.show", mobile: true },
      ...{ fileTypes: [], extensions: [".log"], mimeTypes: [] },
    }));
    const notes: PluginDto = {
      ...viewer("notes", "builtin"),
      screens: [{ id: "notes.show", title: "Notes" }],
      viewers: both,
    };
    const { hook, store, shown } = setup({ ".log": "notes.short" }, [...PLUGINS, notes]);
    const { getState, dispatch, newTabId } = store;
    openViewer(
      { workspace: getState(), dispatch, newTabId, noteTabMove: () => undefined, layout: "dual" },
      { viewerId: "notes.short", path: PATH, opener: null },
    );
    const tab = activeTab(getState());
    const state = { note: "mine" };
    saveScreenState({ workspace: getState(), dispatch }, tab, state);
    const choose = async (id: string) => {
      await act(async () => hook.result.current.controls.chooseViewer(FILE, tab.id));
      const option = hook.result.current.question?.matches.viewers.find((each) => each.id === id);
      if (option === undefined) throw new Error(`${id} is not offered`);
      act(() => hook.result.current.choose(option, false));
    };
    await choose("notes.long");
    expect(shown()).toMatchObject({ viewerId: "notes.long", state });
    await choose("logs.text");
    expect(shown()).toMatchObject({ viewerId: "logs.text", state: null });
  });

  it("follows the user's choice from the settings", async () => {
    const { hook, shown } = setup({ ".log": "text-viewer.text" });
    await waitFor(async () => {
      await act(async () => hook.result.current.controls.view(FILE));
      expect(shown()?.viewerId).toBe("text-viewer.text");
    });
  });

  it("asks also about a file no viewer opens, and Download downloads it", async () => {
    const { hook, shown, download } = setup();
    const movie = { rootId: "media", segments: ["film.mkv"] };
    await act(async () => hook.result.current.controls.chooseViewer({ path: movie, name: "film.mkv" }));
    expect(hook.result.current.question).toMatchObject({ name: "film.mkv", matches: { viewers: [] } });
    act(() => hook.result.current.download());
    expect(download).toHaveBeenCalledWith(movie);
    expect(hook.result.current.question).toBeNull();
    expect(shown()).toBeUndefined();
  });

  it("asks by the file's name when its content cannot be looked at", async () => {
    const lost = async () => Promise.reject(new Error("no connection"));
    const gone: CoreClient["fileHints"] = async ({ body }) => ({
      ok: true,
      value: { items: body.items.map(() => ({ error: "not-found" })) },
    });
    for (const fileHints of [lost, gone]) {
      const { hook, store } = setup({}, [typesPlugin, imageViewer, ...PLUGINS], fileHints);
      const tabId = activeTab(store.getState()).id;
      await act(async () => hook.result.current.controls.chooseViewer(PHOTO, tabId));
      await waitFor(() => expect(hook.result.current.question).not.toBeNull());
      expect(hook.result.current.question).toMatchObject({ name: PHOTO.name, tabId });
      expect(hook.result.current.question?.matches.viewers.length).toBeGreaterThan(0);
      cleanup();
    }
  });

  it("replaces the viewer in the tab that asked for another one", async () => {
    const { hook, store, shown } = setup();
    await act(async () => hook.result.current.controls.view(FILE));
    const tabId = activeTab(store.getState()).id;
    await act(async () => hook.result.current.controls.chooseViewer(FILE, tabId));
    const builtin = hook.result.current.question?.matches.viewers[1];
    if (builtin === undefined) throw new Error("no second viewer");
    act(() => hook.result.current.choose(builtin, false));
    expect(activeTab(store.getState()).id).toBe(tabId);
    expect(shown()?.viewerId).toBe("text-viewer.text");
  });

  it("opens a file by the type its content tells, found by the probe, when its name says another", async () => {
    const asked: unknown[] = [];
    const { hook, shown } = setup({}, [typesPlugin, imageViewer, ...PLUGINS], async (body) => {
      asked.push(body);
      return { ok: true, value: { items: [{ contentType: "image" }] } };
    });
    const file = PHOTO;
    // Until the plugins are known (they decide the rules), answers are not kept: try until they are.
    await waitFor(async () => {
      await act(async () => hook.result.current.controls.view(file));
      expect(shown()?.viewerId).toBe("images.view");
      // Known now: counting the row's viewers uses the probed type.
      expect(hook.result.current.controls.count(file)).toBe(1);
    });
    expect(asked[0]).toEqual({ body: { items: [{ path: file.path, probe: true, anyType: true }], edge: 1 } });
  });

  /** The plugins are known, and the content of a file is told by `tell`. */
  async function withHeldProbe() {
    const answers: ((contentType: string | undefined) => void)[] = [];
    const fileHints: CoreClient["fileHints"] = () =>
      new Promise((resolve) => {
        answers.push((contentType) =>
          resolve({ ok: true, value: { items: [contentType === undefined ? {} : { contentType }] } }),
        );
      });
    const it = setup({}, [typesPlugin, imageViewer, ...PLUGINS], fileHints);
    await waitFor(() => expect(it.hook.queryClient.isFetching()).toBe(0));
    const tab = () => activeTab(it.store.getState());
    const isSure = () => isSureTab(tab());
    const tell = (contentType: string | undefined) => act(async () => answers.shift()?.(contentType));
    const view = () => act(async () => it.hook.result.current.controls.view(PHOTO));
    return { ...it, answers, tab, isSure, tell, view };
  }

  it("opens the tab at once by the name, and shows nothing of the file before its content agrees", async () => {
    const it = await withHeldProbe();
    await it.view();
    expect([it.shown()?.viewerId, it.isSure()]).toEqual(["logs.text", false]);
    await it.tell("text");
    expect([it.shown()?.viewerId, it.isSure()]).toEqual(["logs.text", true]);
  });

  it("puts the right viewer into the tab when the content contradicts the name", async () => {
    const it = await withHeldProbe();
    await it.view();
    const { id } = it.tab();
    await it.tell("image");
    expect([it.tab().id, it.shown()?.viewerId, it.isSure()]).toEqual([id, "images.view", true]);
    // Known from now on: the next time it opens right at once.
    act(() => it.store.dispatch({ type: "closeTab", tabId: id }));
    act(() => it.hook.result.current.controls.view(PHOTO));
    expect([it.shown()?.viewerId, it.isSure(), it.answers]).toEqual(["images.view", true, []]);
  });

  it("asks for a tab that was stored before its content was known, once the plugins are there", async () => {
    const it = await withHeldProbe();
    const { getState, dispatch, newTabId } = it.store;
    const context = { workspace: getState(), dispatch, newTabId, noteTabMove: () => undefined };
    const file = { viewerId: "logs.text", path: PHOTO.path, opener: null, byName: true } as const;
    act(() => void openViewer({ ...context, layout: "dual" }, file));
    await waitFor(() => expect(it.answers).toHaveLength(1));
    expect(it.isSure()).toBe(false);
    await it.tell("image");
    expect([it.shown()?.viewerId, it.isSure()]).toEqual(["images.view", true]);
  });

  it("goes by the name when the file went away, so that its viewer says what is wrong", async () => {
    const it = await withHeldProbe();
    await it.view();
    await it.tell(undefined);
    expect([it.shown()?.viewerId, it.isSure()]).toEqual(["logs.text", true]);
  });
});
