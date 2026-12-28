import { screen, state, type TextView, textView, ui } from "../../screen.ts";
import { openText } from "../../server.ts";

const NOTES = "Milk and tea\nCall the dentist\nTea for two\n";

/** A text of its own with everything a view can do: how it looks is remembered, it is searched, and gone to by buttons. */
export const reader = screen(({ focus, remembered }) => {
  const look = remembered({ wrap: state(true), lineNumbers: state(false) });
  const text = openText(NOTES);
  const view = textView(text);
  const find = state("");
  const matchCase = state(false);
  let isSearching = false;
  let isHidden = false;
  let said = "";
  // It is gone to once the first view is drawn.
  view.goTo(13);

  return () => [
    ui.header([ui.title("Reader")]),
    ui.bar([
      ui.checkbox("Wrap").bind(look.wrap),
      ui.checkbox("Numbers").bind(look.lineNumbers),
      ui.button("Find", () => {
        isSearching = !isSearching;
        return isSearching ? focus("find") : focus("notes");
      }),
      ui.button("Line 3", async () => {
        const { line, lines } = await view.goToLine(3);
        said = `Line ${line} of ${lines ?? "?"}`;
      }),
      ui.button("End", view.goToEnd),
      ui.button("First word", () => view.select({ from: 0, to: 4 })),
      ui.button("Nothing", () => view.select(null)),
      ui.button("Match 0", () => view.findMatch(0)),
      ui.button("Shorter", () => text.set("Tea\n")),
      ui.button("Hide", () => {
        isHidden = !isHidden;
      }),
    ]),
    isSearching &&
      ui.bar([
        ui.textField("Find", { key: "find", onSubmit: view.findNext }).bind(find),
        ui.checkbox("Match case").bind(matchCase),
        ui.button("Next", view.findNext),
        ui.button("Previous", view.findPrevious),
        ui.button("Second", () => view.findMatch(2)),
        ui.button("Stop", view.stopSearch),
      ]),
    !isHidden &&
      ui.textView(view, {
        label: "Notes",
        key: "notes",
        wrap: look.wrap,
        lineNumbers: look.lineNumbers,
        search: isSearching ? { text: find, matchCase } : undefined,
      }),
    ui.line([
      ui.textPlace(view),
      ui.text(said),
      ui.text(placeOf(view)),
      ui.text(searchOf(view)),
      ui.text(`${text.size} bytes`),
    ]),
  ];
});

const placeOf = ({ place, line, selection }: TextView) =>
  [
    place ?? "",
    line === undefined ? "" : `line ${line}`,
    selection ? `${selection.from}-${selection.to}` : "",
  ]
    .filter((part) => part !== "")
    .join(", ");

function searchOf({ search, problem }: TextView): string {
  if (problem !== undefined) return problem;
  if (search === undefined) return "";
  switch (search.state) {
    case "found":
      return `${search.number ?? "?"} of ${search.count ?? "?"}`;
    case "searching":
      return `${search.percent ?? 0} %`;
    case "failed":
      return search.reason;
    case "waiting":
    case "notFound":
    case "stopped":
      return search.state;
  }
}
