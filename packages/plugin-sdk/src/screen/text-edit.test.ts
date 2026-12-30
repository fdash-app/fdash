import type { ScreenElementOf } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { type State, screen, state, textEdit, ui } from "../screen.ts";
import { definePlugin, openText } from "../server.ts";
import { createPluginHarness } from "../testing/harness.ts";
import { type OpenedScreen, openScreen } from "../testing/open-screen.ts";

/** A screen that edits the file `note.txt`. */
async function shown(options: { readonly readOnly?: State<boolean> } = {}) {
  const around = createPluginHarness(definePlugin({}), { files: { "note.txt": "one\ntwo\n" } });
  const note = screen(async ({ openFile, focus }) => {
    const edit = textEdit(openText(await openFile(around.path("note.txt")), { encoding: "windows-1250" }));
    return () => [
      ui.button("Save", edit.save, { shortcut: "save" }),
      ui.button("Store", edit.saveDirectly),
      ui.button("Save and look", async () => {
        edit.save();
        await focus("note");
      }),
      ui.button("Go", () => edit.goToLine(2)),
      ui
        .textField("Find", { onSubmit: edit.findNext })
        .value("")
        .onChange(() => undefined),
      ui.textEdit(edit, { label: "Note", key: "note", ...options }),
      ui.textPlace(edit),
      ui.text(`${edit.state} ${edit.isChanged} ${edit.isSaving} ${edit.canUndo} ${edit.canRedo}`),
      ui.text(`${edit.encoding} ${edit.lineEnd} ${edit.hasMixedLineEnds} ${edit.size}`),
      ui.text(`${edit.line}:${edit.column} ${edit.problem}`),
    ];
  });
  return openScreen(note, { harness: around });
}

const elementOf = (test: OpenedScreen): ScreenElementOf<"textEdit"> => test.element("textEdit");
const actsOf = (test: OpenedScreen) =>
  test.calls.flatMap((call) => (call.name === "textView" ? [call.act] : []));

describe("a text to edit", () => {
  it("names the file and the encoding the plugin gave it, and its place has the same number", async () => {
    const test = await shown();
    const path = { rootId: "test", segments: ["note.txt"] };
    expect(elementOf(test)).toMatchObject({ view: 1, key: "note", path, encoding: "windows-1250" });
    expect(test.element("textPlace").view).toBe(1);
  });

  it("tells how the text is, but knows nothing before it is there", async () => {
    const test = await shown();
    expect(test.texts).toContain("undefined false false false false");
    expect(test.texts).toContain("undefined undefined false undefined");
    await test.seeEdit({ isChanged: true, isSaving: true, canUndo: true, canRedo: true, line: 2, column: 4 });
    expect(test.texts).toContain("editing true true true true");
    expect(test.texts).toContain("2:4 undefined");
    await test.seeEdit({
      encoding: "utf-16le",
      lineEnd: "crlf",
      hasMixedLineEnds: true,
      size: 9,
      problem: "Full",
    });
    expect(test.texts).toContain("utf-16le crlf true 9");
    expect(test.texts).toContain("1:1 Full");
    await test.seeEdit({ state: "tooLarge" });
    expect(test.texts).toContain("tooLarge false false false false");
    expect(test.texts).toContain("undefined:undefined undefined");
  });

  it("is saved by fdash at a button or its keys, and by the plugin in a handler", async () => {
    const test = await shown();
    expect(test.element("button", "Store").act).toEqual({ view: 1, do: "save", directly: true });
    await test.press("Store");
    await test.shortcut("save");
    await test.submit("Find");
    await test.press("Save and look");
    expect(actsOf(test)).toEqual([
      { do: "save", directly: true },
      { do: "save" },
      { do: "findNext" },
      { do: "save" },
    ]);
    await test.press("Go");
    expect(actsOf(test).at(-1)).toEqual({ do: "goToLine", line: 2 });
  });

  it("is only read while the screen says so", async () => {
    const readOnly = state(true);
    const test = await shown({ readOnly });
    expect(elementOf(test).readOnly).toBe(true);
    readOnly.set(false);
    await test.seeEdit({});
    expect(elementOf(test)).not.toHaveProperty("readOnly");
  });

  it("is of a file, which alone can be saved", () => {
    expect(() => textEdit(openText("own"))).toThrow("an own text has nowhere to be saved");
  });

  it("is made where the states are made", async () => {
    const around = createPluginHarness(definePlugin({}), { files: { "note.txt": "" } });
    const each = screen(async ({ openFile }) => {
      const file = await openFile(around.path("note.txt"));
      return () => [ui.textEdit(textEdit(openText(file)), { label: "Note" })];
    });
    await expect(openScreen(each, { harness: around })).rejects.toThrow("where the states are made");
  });
});
