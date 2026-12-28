import { screen, ui } from "../../screen.ts";

const BOOKS = [
  { id: "dune", title: "Dune", author: "Frank Herbert", year: "1965", topic: "space" },
  { id: "emma", title: "Emma", author: "Jane Austen", year: "1815", topic: "people" },
  { id: "solaris", title: "Solaris", author: "Stanisław Lem", year: "1961", topic: "space" },
  { id: "ulysses", title: "Ulysses", author: "James Joyce", year: "1922", topic: "people" },
] as const;

type Topic = "all" | "space" | "people";

/** The parts that arrange a screen: a bar that fits any width, a panel, details beside the list, and another arrangement for little room. */
export const shelf = screen(() => {
  const books = BOOKS.map((book) => ({ ...book, note: "", isRead: false }));
  let query = "";
  let topic: Topic = "all";
  let isLarge = false;
  let isLending = false;
  let lender = "";
  let chosen: string | undefined;
  let isOpen = false;
  let shelvesWidth = 25;
  let said = "Nothing changed";

  return () => {
    const shown = books.filter(
      (book) =>
        (topic === "all" || book.topic === topic) && book.title.toLowerCase().includes(query.toLowerCase()),
    );
    const book = books.find(({ id }) => id === chosen);
    const choose = (id: string) => {
      chosen = id;
    };
    const say = (text: string) => () => {
      said = text;
    };
    // Made once and put into both arrangements, so what is typed and the focus stay when the room changes.
    const byTopic = ui.filter("Topic", topic, { all: "All", space: "Space", people: "People" }, (next) => {
      topic = next;
    });
    const search = ui.textField(
      "Search",
      query,
      (typed) => {
        query = typed;
      },
      { kind: "search" },
    );
    const read = shown.filter(({ isRead }) => isRead).length;

    const tools = [
      ui.button("Lend", () => {
        isLending = !isLending;
      }),
      ui.checkbox("Large", isLarge, (next) => {
        isLarge = next;
      }),
      ui.button("Sort", say("Sorted")),
      ui.button("Export", say("Exported")),
      ui.button("Usual widths", () => {
        shelvesWidth = 25;
      }),
      ui.button("Forget all", say("Forgotten"), { confirm: "Forget all books?" }),
      ui.spacer(),
      ui.button("Help", say("Nobody can help"), { inBar: "always" }),
      ui.button("Add book", say("Added"), { style: "primary" }),
    ];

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
      ui.byRoom({
        wide: [ui.bar([byTopic, search, ...tools])],
        narrow: [ui.bar(tools), ui.bar([byTopic, search])],
      }),
      isLending &&
        ui.panel(
          "Lend a book",
          [
            ui.bar([
              ui.textField(
                "To whom",
                lender,
                (typed) => {
                  lender = typed;
                },
                { autoFocus: true },
              ),
              ui.text(book?.title ?? "Choose a book first", { style: "status" }),
              ui.button("Write down", say(`Lent to ${lender}`), { disabled: book === undefined }),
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
            ui.text(isLarge ? "Large covers" : "Small covers", { style: "quiet" }),
            ui.spacer(),
            ui.text("Four books in all", { style: "quiet" }),
          ],
          { shares: 8, atLeast: 6, hides: true },
        ),
        // The screen keeps this border itself, so it can put it back.
        ui.splitter({
          label: "Width of the shelves",
          value: shelvesWidth,
          onChange: (value) => {
            shelvesWidth = value;
          },
        }),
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
              ui.textField("Note", book.note, (typed) => {
                book.note = typed;
              }),
              ui.bar([
                ui.spacer(),
                ui.checkbox("Read", book.isRead, (next) => {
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
