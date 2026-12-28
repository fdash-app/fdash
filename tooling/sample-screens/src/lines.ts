import { state, textView, ui, viewerScreen } from "@fdash-app/plugin-sdk/screen";
import { openText } from "@fdash-app/plugin-sdk/server";

/** A viewer of texts that steps through the list, with a view of its own for every file. */
export const lines = viewerScreen(({ file, viewer }) => {
  const find = state("");
  let shown = file;
  let text = openText(shown);
  let view = textView(text);
  let said = "";
  return () => {
    const { previous, next } = viewer.around();
    const step = (label: string, to: typeof next) =>
      ui.button(
        label,
        async () => {
          if (to === undefined) return;
          shown = await viewer.show(to);
          text = openText(shown);
          view = textView(text);
          said = "";
        },
        { disabled: to === undefined },
      );
    const { search } = view;
    return [
      ui.header([ui.title(shown.displayName)]),
      ui.bar([
        step("Previous", previous),
        step("Next", next),
        ui.button("Line 70000", async () => {
          const { line } = await view.goToLine(70_000);
          said = `At line ${line}`;
        }),
        ui.textField("Search", { onSubmit: view.findNext }).bind(find),
      ]),
      ui.textView(view, { label: "Lines", search: { text: find } }),
      ui.line([
        ui.textPlace(view),
        ui.text(`${shown.displayName}, ${text.size} bytes`),
        ui.text(said),
        ui.text(search?.state === "found" ? `${search.number} of ${search.count}` : "Nothing found"),
      ]),
    ];
  };
});
