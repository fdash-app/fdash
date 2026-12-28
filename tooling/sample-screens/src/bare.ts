import { screen, state, ui } from "@fdash-app/plugin-sdk/screen";

/** A screen without a header, as it writes none until the user wants one. */
export const bare = screen(() => {
  const hasHeader = state(false);
  const year = state<number | undefined>(1815);
  return () => [
    hasHeader.get() && ui.header([ui.title("Bare")]),
    ui.bar([
      ui.numberField("Year").bind(year),
      ui.spacer(),
      ui.menu([ui.checkbox("Header", { show: "always" }).bind(hasHeader)]),
    ]),
    ui.table("Books", ["Emma", "Dracula", "Solaris"], {
      rowKey: (title) => title,
      columns: [{ title: "Title", value: (title) => title }],
    }),
  ];
});
