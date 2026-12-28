import { screen } from "../define-screen.ts";
import { state } from "../state.ts";
import { ui } from "../ui.ts";

/**
 * Shortcuts by name: at a button, at a check box, and at a field, whose keys put the focus into it. While the field is not there, the
 * handler of the same name shows it first. In the field Enter goes on and Shift+Enter, which the manifest gives to `previous`, goes back,
 * also while they are held.
 */
export const shortcuts = screen(({ focus }) => {
  let isFinding = false;
  const wanted = state("");
  const isWrapped = state(false);
  let place = 1;
  const goBy = (step: number) => () => {
    place = Math.min(Math.max(place + step, 1), 3);
  };
  return {
    view: () => [
      ui.header([ui.title("Shortcuts")]),
      isFinding &&
        ui
          .textField("Find", { key: "find", shortcut: "find", onSubmit: goBy(1), repeats: true })
          .bind(wanted),
      ui.bar([
        ui.button("Next", goBy(1), { shortcut: "next", disabled: place >= 3 }),
        ui.button("Back", goBy(-1), { shortcut: "undo", disabled: place <= 1 }),
        ui.button(
          "Forget",
          () => {
            place = 1;
            wanted.set("");
          },
          { shortcut: "forget", confirm: "Forget everything?" },
        ),
        ui.checkbox("Wrap", { shortcut: "wrap" }).bind(isWrapped),
      ]),
      ui.text(`Page ${place} of 3, ${isWrapped.get() ? "wrapped" : "not wrapped"}`),
    ],
    shortcuts: {
      find: () => {
        isFinding = true;
        return focus("find");
      },
      previous: { run: goBy(-1), repeats: true },
    },
  };
});
