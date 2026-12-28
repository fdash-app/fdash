import { describe, expect, it } from "vitest";
import { definePlugin } from "../define-plugin.ts";
import { shortcuts } from "../screen/samples/shortcuts.ts";
import { SHORTCUTS } from "../screen/samples/shortcuts-in-manifest.ts";
import { type ScreenTask, screen, ui } from "../screen.ts";
import { createPluginHarness } from "./harness.ts";
import { openScreen } from "./open-screen.ts";

const place = (name: string) => ({
  rootId: "test",
  mounts: [],
  segments: [{ tag: "text" as const, val: name }],
});

const songs = screen(async ({ kv, startTask, savedState, chooseFiles, showFile }) => {
  let titles = await kv.get<string[]>("titles", []);
  const saved = savedState({ filter: "" });
  let search: ScreenTask | undefined;
  let details: string | undefined;
  return () => [
    ui.textField("Filter", saved.filter, (typed) => {
      saved.filter = typed;
    }),
    ui.button("Look for songs", async () => {
      search = await startTask("demo.look", { count: 2 }, "Looking");
      await search.done;
      titles = await kv.get("titles", []);
    }),
    ui.button("Add a folder", async () => {
      for (const { displayName } of await chooseFiles()) titles.push(displayName);
    }),
    ui.button("Never", () => undefined, { disabled: true }),
    search?.error && ui.banner(search.error, { tone: "error" }),
    ui.split(
      [
        ui.table(
          "Songs",
          titles.filter((title) => title.includes(saved.filter)),
          {
            rowKey: (title) => title,
            onOpen: (title) => {
              details = title;
            },
            actions: (title) => [ui.button("Show", () => showFile(place(title)))],
            columns: [{ title: "Title", value: (title) => title }],
          },
        ),
      ],
      details !== undefined && {
        key: details,
        title: details,
        parts: [ui.text("One song")],
        onClose: () => {
          details = undefined;
        },
      },
    ),
  ];
});

const plugin = definePlugin({
  tasks: {
    "demo.look": async (input, t) => {
      const { count } = input as { count: number };
      if (count > 1) await t.kv.set("user", "titles", ["A", "B"]);
      return {};
    },
  },
});

describe("openScreen", () => {
  it("runs the tasks of the screen in a harness, with the same stored data", async () => {
    const harness = createPluginHarness(plugin);
    const test = await openScreen(songs, { harness });
    await test.press("Look for songs");
    expect(test.rows().map(({ key }) => key)).toEqual(["A", "B"]);
    expect(test.kv.get("titles")).toEqual(["A", "B"]);
  });

  it("finds things by what the user reads, and says what is there otherwise", async () => {
    const test = await openScreen(songs, { kv: { titles: ["A", "B"] } });
    await test.type("Filter", "B");
    expect(test.rows().map(({ key }) => key)).toEqual(["B"]);
    await test.open("B");
    expect(test.texts).toContain("One song");
    await test.dismiss();
    expect(test.texts).not.toContain("One song");
    await expect(async () => test.press("Look")).rejects.toThrow(
      "The screen has not a button 'Look', but 'Look for songs', 'Add a folder', 'Never'",
    );
    await expect(async () => test.press("Never")).rejects.toThrow("disabled");
    await expect(async () => test.open("A")).rejects.toThrow("The table 'Songs' has no row 'A', but 'B'");
  });

  it("answers what the screen asks of fdash, and brings it back with its state", async () => {
    const asked: string[] = [];
    const test = await openScreen(songs, {
      kv: { titles: ["A"] },
      onCall: (call) => {
        asked.push(call.name);
        if (call.name === "showFile") throw new Error("It is gone");
        return undefined;
      },
    });
    await test.press("Show", { row: "A" });
    expect(asked).toEqual(["showFile"]);
    expect(test.rows()[0]?.actions?.[0]).toMatchObject({ error: "It is gone" });
    await test.type("Filter", "A");
    await test.pass(1_000);
    const again = await openScreen(songs, {
      state: test.state,
      files: [{ key: "x", path: place("x"), displayName: "x", kind: "file" }],
    });
    expect(again.element("textField", "Filter").value).toBe("A");
  });

  it("does what the keys of a shortcut do, by its name", async () => {
    const test = await openScreen(shortcuts, { shortcuts: SHORTCUTS });
    await test.shortcut("next");
    await test.shortcut("wrap");
    expect(test.texts).toContain("Page 2 of 3, wrapped");
    await test.shortcut("find");
    expect(test.element("textField", "Find").value).toBe("");
    expect(test.calls.at(-1)).toMatchObject({ name: "focus", field: "Find" });
    await test.shortcut("next");
    await expect(async () => test.shortcut("next")).rejects.toThrow("disabled");
    await expect(async () => test.shortcut("previous")).rejects.toThrow(
      "The screen has no shortcut 'previous', but 'next', 'undo', 'forget', 'wrap', 'find'",
    );
  });

  it("names a shortcut that the manifest does not have, and a field that the focus does not find", async () => {
    const opened = openScreen(shortcuts, { shortcuts: SHORTCUTS.slice(1) });
    await expect(opened).rejects.toThrow("The manifest names no shortcut 'find' for the screen");
    const lost = screen(({ focus }) => () => [ui.button("Go", () => focus("Nowhere"))]);
    const test = await openScreen(lost);
    await test.press("Go");
    expect(test.element("button", "Go")).toMatchObject({
      error: "The screen has no field 'Nowhere', but nothing of the kind",
    });
  });

  it("gives the error of a screen that does not open", async () => {
    const broken = screen(() => {
      throw new Error("No data");
    });
    await expect(openScreen(broken)).rejects.toThrow("No data");
  });
});

describe("the settings of a screen", () => {
  const manifest = {
    id: "demo",
    name: "Demo",
    version: "1.0.0",
    api: "^0.6.3",
    entry: { server: "server.js" },
    capabilities: { requires: ["screens"], uses: ["tasks", "kv.global"] },
    contributes: {
      screens: [{ id: "demo.view", title: "View" }],
      settings: {
        type: "object",
        properties: {
          wrap: { type: "boolean", default: true },
          size: { type: "integer", default: 2, maximum: 5 },
          key: { type: "string", secret: true },
          mark: { type: "string", minLength: 1, maxLength: 1 },
        },
      },
    },
  };
  const read = async (from: () => Promise<unknown>) => (await from()) as { wrap: boolean; size: number };
  const view = screen(async ({ settings, saveSettings, onSettingsChanged }) => {
    let now = await read(settings);
    let heard = 0;
    onSettingsChanged(async () => {
      heard += 1;
      now = await read(settings);
    });
    const save = (values: object) => async () => {
      now = await read(() => saveSettings({ ...values }));
    };
    return () => [
      ui.text(`wrap ${now.wrap}, size ${now.size}, heard ${heard}`),
      ui.button("Wrap", save({ wrap: !now.wrap })),
      ui.button("Same", save({ size: now.size })),
      ui.button("Too large", save({ size: 6 })),
      ui.button("Unknown", save({ sise: 1 })),
      ui.button("Secret", save({ key: "x" })),
    ];
  });
  const plugin = definePlugin({
    screens: { "demo.view": view },
    tasks: {
      keep: async (_input, t) => {
        await t.kv.set("global", "seen", await t.settings());
        return {};
      },
    },
  });

  it("have the defaults of the manifest, and a change is saved, told and there for a task", async () => {
    const harness = createPluginHarness(plugin, { manifest, settings: { size: 3 } });
    const test = await openScreen(view, { harness });
    expect(test.texts[0]).toBe("wrap true, size 3, heard 0");
    await test.press("Wrap");
    expect(test.texts[0]).toBe("wrap false, size 3, heard 1");
    await test.press("Same");
    expect(test.texts[0]).toBe("wrap false, size 3, heard 1");
    await harness.task("keep", null);
    expect(harness.kv.get("global/seen")).toEqual({ wrap: false, size: 3 });
    await test.changeSettings({});
    expect(test.texts[0]).toBe("wrap true, size 2, heard 2");
  });

  it("tell every open screen of a harness of a change, until it closes", async () => {
    const harness = createPluginHarness(plugin, { manifest });
    const [one, other] = [await openScreen(view, { harness }), await openScreen(view, { harness })];
    await one.press("Wrap");
    for (const test of [one, other]) expect(test.texts[0]).toBe("wrap false, size 2, heard 1");
    await other.press("Wrap");
    for (const test of [one, other]) expect(test.texts[0]).toBe("wrap true, size 2, heard 2");
    await one.changeSettings({ size: 4 });
    for (const test of [one, other]) expect(test.texts[0]).toBe("wrap true, size 4, heard 3");
    one.close();
    await other.press("Wrap");
    expect(one.texts[0]).toBe("wrap true, size 4, heard 3");
    expect(other.texts[0]).toBe("wrap false, size 4, heard 4");
  });

  it("are saved while a required one that is not named has no value", async () => {
    const { contributes } = manifest;
    const required = { ...contributes.settings, required: ["key"] };
    const harness = createPluginHarness(plugin, {
      manifest: { ...manifest, contributes: { ...contributes, settings: required } },
    });
    const test = await openScreen(view, { harness });
    await test.press("Wrap");
    expect(test.settings).toEqual({ wrap: false, size: 2 });
  });

  it("refuse what the manifest does not declare", async () => {
    const harness = createPluginHarness(plugin, { manifest });
    const test = await openScreen(view, { harness });
    for (const [button, why] of [
      ["Too large", "'size': At most 5"],
      ["Unknown", "'sise': Unknown field"],
      ["Secret", "'key': A plugin cannot change a secret"],
    ] as const) {
      await test.press(button);
      expect(test.texts.join()).toContain(why);
    }
    expect(test.settings).toEqual({ wrap: true, size: 2 });
    expect(() => createPluginHarness(plugin, { manifest, settings: { sise: 1 } })).toThrow("Unknown field");
    for (const [mark, why] of [
      ["", /: At least 1 character$/],
      ["ab", /: At most 1 character$/],
    ] as const)
      expect(() => harness.settings.choose({ mark })).toThrow(why);
  });
});
