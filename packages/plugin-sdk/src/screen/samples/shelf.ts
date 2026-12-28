import { screen, state, ui } from "../../screen.ts";

const BOOKS = [
  { id: "dune", title: "Dune", author: "Frank Herbert", year: "1965", topic: "space" },
  { id: "emma", title: "Emma", author: "Jane Austen", year: "1815", topic: "people" },
  { id: "solaris", title: "Solaris", author: "Stanisław Lem", year: "1961", topic: "space" },
  { id: "ulysses", title: "Ulysses", author: "James Joyce", year: "1922", topic: "people" },
] as const;

type Topic = "all" | "space" | "people";

/** The parts that arrange a screen: a bar that fits any width, a panel, details beside the list, and another arrangement for little room. */
export const shelf = screen(({ focus, remembered }) => {
  const books = BOOKS.map((book) => ({ ...book, note: "", isRead: false }));
  // How the user likes the screen: it is so again when it is opened next.
  const look = remembered({ isLarge: state(false), shelvesWidth: state(25) });
  const query = state("");
  const topic = state<Topic>("all");
  let isLending = false;
  const lender = state("");
  let chosen: string | undefined;
  let isOpen = false;
  let said = "Nothing changed";

  return () => {
    const shown = books.filter(
      (book) =>
        (topic.get() === "all" || book.topic === topic.get()) &&
        book.title.toLowerCase().includes(query.get().toLowerCase()),
    );
    const book = books.find(({ id }) => id === chosen);
    const choose = (id: string) => {
      chosen = id;
    };
    const say = (text: string) => () => {
      said = text;
    };
    // Made once and put into both arrangements, so what is typed and the focus stay when the room changes.
    const byTopic = ui.filter("Topic", { all: "All", space: "Space", people: "People" }).bind(topic);
    const search = ui.textField("Search", { kind: "search" }).bind(query);
    const read = shown.filter(({ isRead }) => isRead).length;

    const tools = ui.menu([
      ui.button("Lend", () => {
        isLending = !isLending;
        return isLending ? focus("lender") : undefined;
      }),
      ui.checkbox("Large").bind(look.isLarge),
      ui.button("Sort", say("Sorted")),
      ui.button("Export", say("Exported")),
      ui.button("Usual widths", () => {
        look.shelvesWidth.set(25);
      }),
      ui.button("Forget all", say("Forgotten"), { confirm: "Forget all books?" }),
      ui.button("Help", say("Nobody can help"), { show: "always" }),
      ui.button("Add book", say("Added"), { style: "primary", show: "always" }),
    ]);

    const table = ui.column(
      [
        ui.table("Books", shown, {
          columns: [
            { title: "Title", value: (one) => one.title, width: "wide" },
            { title: "Author", value: (one) => one.author },
            { title: "Year", value: (one) => one.year, width: "fit" },
          ],
          rowKey: (one) => one.id,
          cursor: chosen,
          onCursor: ({ id }) => choose(id),
          onOpen: ({ id }) => {
            choose(id);
            isOpen = true;
          },
          empty: "No book has this title.",
        }),
      ],
      { shares: 3 },
    );
    const list = ui.column(
      [
        table,
        ui.splitter({ label: "Height of the books" }),
        ui.column([ui.text("What happened", { style: "strong" }), ui.text(said)], { atLeast: 3 }),
      ],
      { shares: 24 },
    );

    return [
      ui.header([ui.title("Shelf")]),
      ui.byRoom({
        wide: [ui.bar([byTopic, search, ui.spacer(), tools])],
        narrow: [tools, ui.bar([byTopic, search])],
      }),
      isLending &&
        ui.panel(
          "Lend a book",
          [
            ui.bar([
              ui.textField("To whom", { key: "lender" }).bind(lender),
              ui.text(book?.title ?? "Choose a book first", { style: "status" }),
              ui.button("Write down", say(`Lent to ${lender.get()}`), { disabled: book === undefined }),
            ]),
          ],
          () => {
            isLending = false;
          },
        ),
      ui.row([
        ui.column(
          [
            ui.text("Shelves", { style: "strong" }),
            ui.text(look.isLarge.get() ? "Large covers" : "Small covers", { style: "quiet" }),
            ui.spacer(),
            ui.text("Four books in all", { style: "quiet" }),
          ],
          { shares: 8, atLeast: 6, hides: true },
        ),
        // The screen keeps this border itself, so it can put it back.
        ui.splitter({ label: "Width of the shelves" }).bind(look.shelvesWidth),
        list,
        ui.splitter({ label: "Width of the book" }),
        book &&
          ui.details(
            book.title,
            [
              ui.facts([
                { name: "Author", value: book.author },
                { name: "Year", value: book.year },
              ]),
              ui
                .textField("Note")
                .value(book.note)
                .onChange((typed) => {
                  book.note = typed;
                }),
              ui.bar([
                ui.spacer(),
                ui
                  .checkbox("Read")
                  .value(book.isRead)
                  .onChange((next) => {
                    book.isRead = next;
                  }),
                ui.button("Give back", say(`Back: ${book.title}`)),
              ]),
            ],
            () => {
              isOpen = false;
            },
            { of: book.id, open: isOpen, shares: 14 },
          ),
      ]),
      ui.line([
        ui.text(`${read} of ${shown.length} read`, { style: "status" }),
        ui.spacer(),
        ui.text(said, { style: "quiet" }),
        ui.button("Undo", say("Nothing to undo")),
      ]),
    ];
  };
});
