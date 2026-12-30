import { textView, ui, viewerScreen } from "@fdash-app/plugin-sdk/screen";
import { openText } from "@fdash-app/plugin-sdk/server";

/** The screen of an editor: it shows the text under a name of its own and changes nothing yet. */
export const draft = viewerScreen(({ file }) => {
  const view = textView(openText(file));
  return () => [
    ui.header([ui.title(`Editing ${file.displayName}`)]),
    ui.textView(view, { label: "Draft" }),
    ui.line([ui.textPlace(view)]),
  ];
});
