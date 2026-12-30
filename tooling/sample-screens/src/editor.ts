import { state, textEdit, ui, viewerScreen } from "@fdash-app/plugin-sdk/screen";
import { openText } from "@fdash-app/plugin-sdk/server";

/** The screen of an editor: fdash keeps, undoes and saves the text, and the plugin says what stands around it. */
export const draft = viewerScreen(({ file, focus }) => {
  const edit = textEdit(openText(file));
  const wrap = state(true);
  const isLocked = state(false);
  const find = state("");
  let isSearching = false;
  return () => [
    ui.header([
      ui.title(`Editing ${file.displayName}`),
      ui.button("Undo", edit.undo, { shortcut: "undo" }),
      ui.button("Redo", edit.redo, { shortcut: "redo" }),
      ui.button("Save", edit.save, { shortcut: "save" }),
      ui.button("Save now", edit.saveDirectly, { shortcut: "saveNow" }),
    ]),
    ui.bar([
      ui.checkbox("Wrap").bind(wrap),
      ui.checkbox("Only read").bind(isLocked),
      ui.button("To UTF-8", edit.toUtf8),
      ui.button(
        "Find",
        () => {
          isSearching = !isSearching;
          return focus(isSearching ? "find" : "draft");
        },
        { open: isSearching },
      ),
      ui.button("Line 2", () => edit.goToLine(2)),
    ]),
    isSearching &&
      ui.bar([
        ui.textField("Find", { key: "find", onSubmit: edit.findNext }).bind(find),
        ui.button("Next match", edit.findNext),
      ]),
    ui.textEdit(edit, {
      label: "Draft",
      key: "draft",
      wrap,
      readOnly: isLocked,
      search: isSearching ? { text: find } : undefined,
    }),
    ui.line([
      ui.textPlace(edit),
      ui.text([edit.encoding, edit.lineEnd, edit.hasMixedLineEnds && "mixed"].filter(Boolean).join(" ")),
      ui.text(edit.isSaving ? "Saving" : edit.isChanged ? "Changed" : (edit.state ?? "")),
    ]),
  ];
});
