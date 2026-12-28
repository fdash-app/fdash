import { viewerScreen } from "../define-screen.ts";
import { state } from "../state.ts";
import { ui } from "../ui.ts";

/** A viewer with everything a user can write into a file, and a search that stays from file to file. */
export const remarks = viewerScreen(({ file, viewer, savedState, remembered }) => {
  const { remark, share, colour } = savedState({
    remark: state(""),
    share: state(50),
    colour: state<"red" | "blue">("red"),
  });
  const { search } = remembered({ search: state("") });
  const noMarks = () => ["1", "2"].map((line) => ({ line, mark: "" }));
  let shown = file;
  let lines = noMarks();
  let chosen = new Set<string>();
  let done = "";
  return () => {
    const { next } = viewer.around();
    return [
      ui.button(
        "Next",
        async () => {
          if (next === undefined) return;
          shown = await viewer.show(next);
          lines = noMarks();
          chosen = new Set();
          done = "";
        },
        { disabled: next === undefined },
      ),
      ui.button(
        "Delete the remark",
        () => {
          remark.set("");
          done = "deleted";
        },
        { confirm: "Delete it?" },
      ),
      ui.text(`${shown.displayName}: ${chosen.size} chosen, ${done}`),
      ui.textField("Search").bind(search),
      ui.row([
        ui.column([
          ui
            .textField("Remark", {
              onSubmit: () => {
                done = `stored '${remark.get()}'`;
              },
            })
            .bind(remark),
          ui.select("Colour", { red: "Red", blue: "Blue" }).bind(colour),
        ]),
        ui.splitter().bind(share),
        ui.column([
          ui.table("Lines", lines, {
            rowKey: ({ line }) => line,
            actions: ({ line }) => [
              ui.button(
                "Clear",
                () => {
                  done = `cleared ${line}`;
                },
                { style: "danger" },
              ),
            ],
            selection: "rows",
            selected: ({ line }) => chosen.has(line),
            onSelect: (rows, isSelected) => {
              for (const { line } of rows) isSelected ? chosen.add(line) : chosen.delete(line);
            },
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
