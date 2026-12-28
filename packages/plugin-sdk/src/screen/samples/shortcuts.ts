import { screen } from "../define-screen.ts";
import { state } from "../state.ts";
import { ui } from "../ui.ts";

/** Shortcuts by name: at a button, at a check box, and one that shows a field and puts the focus into it. */
export const shortcuts = screen(({ focus }) => {
  let isFinding = false;
  const wanted = state("");
  const isWrapped = state(false);
  let place = 1;
  return {
    view: () => [
      isFinding && ui.textField("Find", { key: "find" }).bind(wanted),
      ui.toolbar([
        ui.button(
          "Next",
          () => {
            place += 1;
          },
          { shortcut: "next", disabled: place >= 3 },
        ),
        ui.button(
          "Back",
          () => {
            place -= 1;
          },
          { shortcut: "undo", disabled: place <= 1 },
        ),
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
    },
  };
});
