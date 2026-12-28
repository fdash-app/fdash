import { viewerScreen } from "../define-screen.ts";
import { state } from "../state.ts";
import { ui } from "../ui.ts";

/** A viewer with everything a user can write into a file, and a search that stays from file to file. */
export const remarks = viewerScreen(({ file, viewer, savedState, remembered }) => {
  const { remark, share } = savedState({ remark: state(""), share: state(50) });
  const { search } = remembered({ search: state("") });
  const noMarks = () => ["1", "2"].map((line) => ({ line, mark: "" }));
  let shown = file;
  let lines = noMarks();
  return () => {
    const { next } = viewer.around();
    return [
      ui.button(
        "Next",
        async () => {
          if (next === undefined) return;
          shown = await viewer.show(next);
          lines = noMarks();
        },
        { disabled: next === undefined },
      ),
      ui.text(shown.displayName),
      ui.textField("Search").bind(search),
      ui.row([
        ui.column([ui.textField("Remark").bind(remark)]),
        ui.splitter().bind(share),
        ui.column([
          ui.table("Lines", lines, {
            rowKey: ({ line }) => line,
            columns: [
              {
                title: "Mark",
                value: ({ mark }) => mark,
                onEdit: (row, typed) => {
                  row.mark = typed;
                },
              },
            ],
          }),
        ]),
      ]),
    ];
  };
});
