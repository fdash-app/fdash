import { screen } from "../define-screen.ts";
import { state } from "../state.ts";
import { ui } from "../ui.ts";

/** Not an example to follow: labels that change under the user's hands, and a view that can fail. */
export const hardCases = screen(({ savedState, runTask }) => {
  const saved = savedState({ tag: state(""), written: state(""), isBroken: state(false) });
  let changed = 0;
  let isRenaming = false;

  async function rename() {
    isRenaming = true;
    try {
      await runTask("cases.rename", {}, "Renaming");
    } finally {
      isRenaming = false;
    }
  }

  return () => {
    // Two rows with one key: that cannot be drawn.
    const rows = saved.isBroken.get() ? ["a", "a"] : ["a"];
    return [
      ui.header([ui.title("Hard cases")]),
      ui
        .textField("Tag")
        .bind(saved.tag)
        .onChange(() => {
          changed += 1;
        }),
      ui.button(
        `Write ${changed} tags`,
        () => {
          saved.written.set(saved.tag.get());
        },
        { key: "write" },
      ),
      ui.button(`Forget ${changed} tags`, () => {
        saved.written.set("");
      }),
      ui.textField(`Pattern for ${changed} tags`).bind(saved.written),
      ui.button(isRenaming ? "Renaming" : "Rename", rename),
      ui.button("Break", () => {
        saved.isBroken.set(true);
      }),
      ui.table("Rows", rows, { rowKey: (row) => row, columns: [{ title: "Name", value: (row) => row }] }),
    ];
  };
});
