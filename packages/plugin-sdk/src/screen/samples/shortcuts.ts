import { screen } from "../screen.ts";
import { ui } from "../ui.ts";

/** Shortcuts by name: at a button, at a check box, and one that shows a field and puts the focus into it. */
export const shortcuts = screen(({ focus }) => {
  let isFinding = false;
  let wanted = "";
  let isWrapped = false;
  let place = 1;
  return {
    view: () => [
      isFinding &&
        ui.textField("Find", wanted, (typed) => {
          wanted = typed;
        }),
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
            wanted = "";
          },
          { shortcut: "forget", confirm: "Forget everything?" },
        ),
        ui.checkbox(
          "Wrap",
          isWrapped,
          (is) => {
            isWrapped = is;
          },
          { shortcut: "wrap" },
        ),
      ]),
      ui.text(`Page ${place} of 3, ${isWrapped ? "wrapped" : "not wrapped"}`),
    ],
    shortcuts: {
      find: () => {
        isFinding = true;
        return focus("Find");
      },
    },
  };
});
