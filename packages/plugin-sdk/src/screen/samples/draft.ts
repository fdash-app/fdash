import { encodings, type ScreenTextEncoding, state, textEdit, ui, viewerScreen } from "../../screen.ts";
import { openText } from "../../server.ts";

/** An editor with everything a text to edit can do. Its text is typed, undone and saved without the plugin. */
export const draft = viewerScreen(({ file, focus }) => {
  const edit = textEdit(openText(file));
  const encoding = state<ScreenTextEncoding>("automatic");
  const wrap = state(true);
  const isLocked = state(false);
  const find = state("");
  const matchCase = state(false);
  const replacement = state("");
  let isSearching = false;
  let there = "";

  return () => [
    ui.header([ui.title(file.displayName), ui.button("Save", edit.save, { shortcut: "save" })]),
    ui.bar([
      ui.button("Undo", edit.undo),
      ui.button("Redo", edit.redo),
      ui.button("Save at once", edit.saveDirectly),
      ui.button("Make it UTF-8", edit.toUtf8),
      ui.select("Encoding", encodings(), { disabled: edit.isChanged }).bind(encoding),
      ui.checkbox("Wrap").bind(wrap),
      ui.checkbox("Only read").bind(isLocked),
      ui.button("Find", () => {
        isSearching = !isSearching;
        return focus(isSearching ? "find" : "draft");
      }),
      ui.button("End", edit.goToEnd),
      ui.button("Line 2", async () => {
        const { line, lines } = await edit.goToLine(2);
        there = `Line ${line} of ${lines ?? "?"}`;
      }),
      ui.button("First word", () => edit.select({ from: 0, to: 3 })),
    ]),
    isSearching &&
      ui.bar([
        ui.textField("Find", { key: "find", onSubmit: edit.findNext }).bind(find),
        ui.checkbox("Match case").bind(matchCase),
        ui.button("Previous", edit.findPrevious),
        ui.textField("Replace with", { key: "replacement", onSubmit: edit.replace }).bind(replacement),
        ui.button("Replace", edit.replace),
        ui.button("Replace all", edit.replaceAll),
      ]),
    ui.textEdit(edit, {
      label: "Draft",
      key: "draft",
      wrap,
      readOnly: isLocked,
      encoding,
      search: isSearching ? { text: find, matchCase, replacement } : undefined,
    }),
    ui.line([
      ui.textPlace(edit),
      ui.text(there),
      ui.text(`${edit.state ?? "opening"} ${edit.line ?? "-"}:${edit.column ?? "-"}`),
      ui.text(`${edit.encoding ?? "-"} ${edit.lineEnd ?? "-"}${edit.hasMixedLineEnds ? " mixed" : ""}`),
      ui.text(`${edit.size ?? "-"} bytes`),
      ui.text(
        [
          edit.isChanged && "changed",
          edit.isSaving && "saving",
          edit.canUndo && "undo",
          edit.canRedo && "redo",
        ]
          .filter(Boolean)
          .join(", "),
      ),
      ui.text(edit.replaced === undefined ? (edit.search?.state ?? "") : `replaced ${edit.replaced}`),
      ui.text(edit.problem ?? ""),
    ]),
  ];
});
