import { type OpenScreenFile, state, ui, viewerScreen } from "@fdash-app/plugin-sdk/screen";
import { openText } from "@fdash-app/plugin-sdk/server";

/** A viewer that says something about its file, steps through the list and keeps a note with the tab. */
export const facts = viewerScreen(async ({ file, viewer, savedState, log }) => {
  const saved = savedState({ note: state(""), opened: state(0) });
  const openedBefore = saved.opened.get();
  saved.opened.set(openedBefore + 1);
  let shown = file;
  let begins = "";
  const look = async (of: OpenScreenFile) => {
    begins = "";
    of.onChange(() => read(of));
    await read(of);
  };
  const read = async (of: OpenScreenFile) => {
    if (of.problem !== undefined) return;
    begins = await firstLine(of);
  };
  await look(shown);
  return () => {
    const { previous, next, position, count } = viewer.around();
    const step = (label: string, to: typeof next, shortcut: string) =>
      ui.button(
        label,
        async () => {
          if (to === undefined) return;
          shown = await viewer.show(to);
          await look(shown);
        },
        { shortcut, repeats: true, disabled: to === undefined },
      );
    const { displayName, size = 0, problem } = shown;
    return [
      ui.header([ui.title(displayName)]),
      ui.bar([
        step("Previous", previous, "previous"),
        step("Next", next, "next"),
        ui.button("End the plugin", () => {
          log.write("warn", "The plugin ends, as a test of fdash wants");
          // Nobody handles it, which ends the process.
          void Promise.reject(new Error("The plugin was told to end"));
        }),
      ]),
      ui.text(`${displayName}, ${size} bytes`),
      ui.text(problem === undefined ? `It begins with: ${begins}` : `Problem: ${problem.code}`),
      position !== undefined && count !== undefined && ui.text(`File ${position} of ${count}`),
      ui.text(`Opened before: ${openedBefore}`),
      ui.textField("Note").bind(saved.note),
    ];
  };
});

async function firstLine(file: OpenScreenFile): Promise<string> {
  for await (const { text } of openText(file).lines()) return text;
  return "";
}
