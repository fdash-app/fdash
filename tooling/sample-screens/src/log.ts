import { type ScreenItem, screen, state, type TextView, textView, ui } from "@fdash-app/plugin-sdk/screen";
import { openText } from "@fdash-app/plugin-sdk/server";

/** The file it was opened for, of any size, which grows perhaps: a small text viewer. */
export const log = screen(async ({ files, savedState, openFile, focus }) => {
  const saved = savedState({ item: state<ScreenItem | undefined>(undefined) });
  // fdash tells the files until something is saved, and saves only what was set.
  if (files?.[0] !== undefined) saved.item.set(files[0]);
  const first = saved.item.get();
  if (first === undefined)
    return () => [ui.header([ui.title("Log")]), ui.text("Open it from the menu of a file.")];
  const file = await openFile(first.path);
  const text = openText(file);
  const view = textView(text);
  const follow = state(false);
  const wrap = state(true);
  const numbers = state(false);
  const find = state("");
  const line = state<number | undefined>(undefined);
  let isSearching = false;
  let said = "";

  return () => [
    ui.header([ui.title("Log")]),
    ui.bar([
      ui.checkbox("Follow").bind(follow),
      ui.checkbox("Wrap").bind(wrap),
      ui.checkbox("Numbers").bind(numbers),
      ui.numberField("Line").bind(line),
      ui.button("Go", async () => {
        const wanted = line.get() ?? 1;
        const there = await view.goToLine(wanted);
        said = there.line < wanted ? `The file has ${there.line} lines` : `At line ${there.line}`;
      }),
      ui.button("Find", () => {
        isSearching = !isSearching;
        return isSearching ? focus("find") : undefined;
      }),
      ui.button("Close the file", () => {
        file.close();
        said = "Closed";
      }),
    ]),
    isSearching &&
      ui.bar([
        ui.textField("Text", { key: "find", onSubmit: view.findNext }).bind(find),
        ui.button("Next", view.findNext),
        ui.button("Previous", view.findPrevious),
        ui.button("Stop", view.stopSearch),
      ]),
    ui.textView(view, {
      label: first.displayName,
      wrap,
      lineNumbers: numbers,
      follow,
      search: isSearching ? { text: find } : undefined,
    }),
    ui.line([
      ui.textPlace(view),
      ui.text(said),
      ui.text(searchOf(view)),
      ui.text(selectionOf(view)),
      ui.text(`${text.size} bytes in ${text.encoding}`),
    ]),
  ];
});

const selectionOf = ({ selection }: TextView) =>
  selection === undefined ? "Nothing selected" : `${selection.to - selection.from} bytes selected`;

function searchOf({ search }: TextView): string {
  if (search?.state === "found") return `${search.number ?? "?"} of ${search.count ?? "?"}`;
  return search === undefined ? "No search" : `Search: ${search.state}`;
}
