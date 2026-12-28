//! The parts that arrange a screen: a bar that fits any width, a panel, details beside the list, and another arrangement for little room.
use fdash_plugin_sdk::screen::{
    Area, Bar, Cx, Fact, FieldKind, InBar, Line, Result, Screen, State,
};
use serde::{Deserialize, Serialize};

struct Book {
    id: &'static str,
    title: &'static str,
    author: &'static str,
    year: &'static str,
    topic: Topic,
    note: State<String>,
    is_read: State<bool>,
}

#[derive(Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Topic {
    #[default]
    All,
    Space,
    People,
}

pub struct Shelf {
    books: Vec<Book>,
    query: State<String>,
    topic: State<Topic>,
    is_large: State<bool>,
    is_lending: bool,
    lender: State<String>,
    chosen: Option<String>,
    is_open: bool,
    shelves_width: State<f64>,
    said: String,
}

fn book(
    id: &'static str,
    title: &'static str,
    author: &'static str,
    year: &'static str,
    topic: Topic,
) -> Book {
    Book {
        id,
        title,
        author,
        year,
        topic,
        note: State::default(),
        is_read: State::default(),
    }
}

impl Screen for Shelf {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            books: vec![
                book("dune", "Dune", "Frank Herbert", "1965", Topic::Space),
                book("emma", "Emma", "Jane Austen", "1815", Topic::People),
                book("solaris", "Solaris", "Stanisław Lem", "1961", Topic::Space),
                book("ulysses", "Ulysses", "James Joyce", "1922", Topic::People),
            ],
            query: State::default(),
            topic: State::default(),
            is_large: State::default(),
            is_lending: false,
            lender: State::default(),
            chosen: None,
            is_open: false,
            shelves_width: State::new(25.0),
            said: "Nothing changed".to_owned(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        // The same lines write what is in both arrangements, so what is typed and the focus stay when the room changes.
        ui.by_room(
            |wide| {
                wide.bar(|bar| {
                    self.find(bar);
                    self.tools(bar);
                });
            },
            |narrow| {
                narrow.bar(|bar| self.tools(bar));
                narrow.bar(|bar| self.find(bar));
            },
        );
        if self.is_lending {
            ui.panel("Lend a book", |ui| {
                ui.bar(|bar| self.lend(bar));
            })
            .on_close(|this| this.is_lending = false);
        }
        ui.row(|row| {
            row.column(|ui| self.shelves(ui))
                .shares(8)
                .at_least(6)
                .hides();
            // The screen keeps this border itself, so it can put it back.
            row.splitter()
                .label("Width of the shelves")
                .bind(&self.shelves_width);
            row.column(|ui| self.list(ui)).shares(24);
            row.splitter().label("Width of the book");
            if let Some(book) = self.chosen() {
                row.details(book.title, book.id, |ui| Self::book(ui, book))
                    .on_close(|this| this.is_open = false)
                    .open(self.is_open)
                    .shares(14);
            }
        });
        ui.line(|line| self.status(line));
    }
}

impl Shelf {
    fn shown(&self) -> Vec<&Book> {
        let (topic, query) = (self.topic.get(), self.query.get().to_lowercase());
        let of_topic = |book: &&Book| topic == Topic::All || book.topic == topic;
        let books = self.books.iter().filter(of_topic);
        books
            .filter(|book| book.title.to_lowercase().contains(&query))
            .collect()
    }

    fn chosen(&self) -> Option<&Book> {
        self.books
            .iter()
            .find(|book| Some(book.id) == self.chosen.as_deref())
    }

    /// A handler that only says something.
    fn say(text: impl Into<String>) -> impl Fn(&mut Self) {
        let text = text.into();
        move |this| this.said.clone_from(&text)
    }

    fn find(&self, bar: &mut Bar<Self>) {
        let topics = [
            (Topic::All, "All"),
            (Topic::Space, "Space"),
            (Topic::People, "People"),
        ];
        bar.filter("Topic", topics).bind(&self.topic);
        bar.text_field("Search")
            .bind(&self.query)
            .kind(FieldKind::Search);
    }

    fn tools(&self, bar: &mut Bar<Self>) {
        bar.button("Lend")
            .on_press(|this| this.is_lending = !this.is_lending);
        bar.checkbox("Large").bind(&self.is_large);
        bar.button("Sort").on_press(Self::say("Sorted"));
        bar.button("Export").on_press(Self::say("Exported"));
        bar.button("Usual widths")
            .on_press(|this| this.shelves_width.set(25.0));
        bar.button("Forget all")
            .on_press(Self::say("Forgotten"))
            .confirm("Forget all books?");
        bar.spacer();
        bar.button("Help")
            .on_press(Self::say("Nobody can help"))
            .in_bar(InBar::Always);
        bar.button("Add book")
            .on_press(Self::say("Added"))
            .primary();
    }

    fn lend(&self, bar: &mut Bar<Self>) {
        let book = self.chosen();
        bar.text_field("To whom").bind(&self.lender).auto_focus();
        bar.text(book.map_or("Choose a book first", |book| book.title))
            .status();
        bar.button("Write down")
            .on_press(Self::say(format!("Lent to {}", self.lender.get())))
            .disabled(book.is_none());
    }

    fn shelves(&self, ui: &mut Area<Self>) {
        ui.text("Shelves").strong();
        ui.text(if self.is_large.get() {
            "Large covers"
        } else {
            "Small covers"
        })
        .quiet();
        ui.spacer();
        ui.text("Four books in all").quiet();
    }

    fn list(&self, ui: &mut Area<Self>) {
        ui.column(|ui| {
            ui.table("Books", self.shown(), |book| book.id)
                .cursor(self.chosen.as_ref())
                .on_cursor(|this, id| this.chosen = Some(id))
                .on_open(|this, id| {
                    this.chosen = Some(id);
                    this.is_open = true;
                })
                .columns(|columns| {
                    columns.column("Title", |book| book.title).wide();
                    columns.column("Author", |book| book.author);
                    columns.column("Year", |book| book.year).fit();
                })
                .empty("No book has this title.");
        })
        .shares(3);
        ui.splitter().label("Height of the books");
        ui.column(|ui| {
            ui.text("What happened").strong();
            ui.text(&self.said);
        })
        .at_least(3);
    }

    fn book(ui: &mut Area<Self>, book: &Book) {
        ui.facts([
            Fact::new("Author", book.author),
            Fact::new("Year", book.year),
        ]);
        ui.text_field("Note").bind(&book.note);
        ui.bar(|bar| {
            bar.spacer();
            bar.checkbox("Read").bind(&book.is_read);
            bar.button("Give back")
                .on_press(Self::say(format!("Back: {}", book.title)));
        });
    }

    fn status(&self, line: &mut Line<Self>) {
        let shown = self.shown();
        let read = shown.iter().filter(|book| book.is_read.get()).count();
        line.text(format!("{read} of {} read", shown.len()))
            .status();
        line.spacer();
        line.text(&self.said).quiet();
        line.button("Undo").on_press(Self::say("Nothing to undo"));
    }
}
