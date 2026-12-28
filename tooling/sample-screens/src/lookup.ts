import { screen, state, ui } from "@fdash-app/plugin-sdk/screen";

const BOOKS = [
  { title: "Emma", year: 1815, shelf: "novels" },
  { title: "Dracula", year: 1897, shelf: "novels" },
  { title: "Solaris", year: 1961, shelf: "space" },
  { title: "Roadside Picnic", year: 1972, shelf: "space" },
];
const SHELVES = { all: "All shelves", novels: "Novels", space: "Space" };

/** A header with fields in the place of a title. */
export const lookup = screen(() => {
  const [from, shelf] = [state(""), state<keyof typeof SHELVES>("all")];
  const isWrong = () => !/^\d*$/.test(from.get());
  const inOrder = state(false);

  return () => {
    const books = BOOKS.filter(
      (book) => book.year >= Number(from.get()) && ["all", book.shelf].includes(shelf.get()),
    );
    if (inOrder.get()) books.sort((one, other) => one.title.localeCompare(other.title));
    const tools = ui.menu([
      ui.button("All again", () => from.set(""), { icon: "undo", show: "always" }),
      ui.checkbox("By title", { show: "never" }).bind(inOrder),
    ]);
    return [
      ui.header([
        ui.textField("From year", { error: isWrong() ? "Type a year" : undefined }).bind(from),
        ui.select("Shelf", SHELVES).bind(shelf),
        ui.spacer(),
        tools,
      ]),
      ui.table("Books", isWrong() ? [] : books, {
        rowKey: ({ title }) => title,
        columns: [
          { title: "Title", value: ({ title }) => title, width: "wide" },
          { title: "Year", kind: "number", value: ({ year }) => year },
        ],
      }),
    ];
  };
});
