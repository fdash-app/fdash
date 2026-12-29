//! The parts that arrange a screen: a bar that fits any width, a panel, details beside the list, and another arrangement for little room.
use fdash_plugin_sdk::screen::{
    Area, Bar, Cx, Fact, FieldKind, Line, Menu, Result, Screen, Show, State, Tone, Work,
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

/// How the user likes the screen: it is so again when it is opened next.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Look {
    is_large: State<bool>,
    shelves_width: State<f64>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            is_large: State::default(),
            shelves_width: State::new(25.0),
        }
    }
}

pub struct Shelf {
    look: Look,
    books: Vec<Book>,
    query: State<String>,
    topic: State<Topic>,
    is_lending: bool,
    lender: State<String>,
    chosen: Option<String>,
    is_open: bool,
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
    async fn open(cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            look: cx.remembered(),
            books: vec![
                book("dune", "Dune", "Frank Herbert", "1965", Topic::Space),
                book("emma", "Emma", "Jane Austen", "1815", Topic::People),
                book("solaris", "Solaris", "Stanisław Lem", "1961", Topic::Space),
                book("ulysses", "Ulysses", "James Joyce", "1922", Topic::People),
            ],
            query: State::default(),
            topic: State::default(),
            is_lending: false,
            lender: State::default(),
            chosen: None,
            is_open: false,
            said: "Nothing changed".to_owned(),
        })
    }

    fn remember(&self) -> impl Serialize {
        &self.look
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title("Shelf"));
        // The same lines write what is in both arrangements, so what is typed and the focus stay when the room changes.
        ui.by_room(
            |wide| {
                wide.bar(|bar| {
                    self.find(bar);
                    bar.spacer();
                    bar.menu(self.tools());
                });
            },
            |narrow| {
                narrow.menu(self.tools());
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
                .bind(&self.look.shelves_width);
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

    fn tools(&self) -> Menu<'_, Self> {
        Self::menu(|menu| {
            menu.button("Lend").on_press(Self::begin_to_lend);
            menu.checkbox("Large").bind(&self.look.is_large);
            menu.button("Sort").on_press(Self::say("Sorted"));
            menu.button("Export").on_press(Self::say("Exported"));
            menu.button("Usual widths")
                .on_press(|this| this.look.shelves_width.set(25.0));
            menu.button("Forget all")
                .on_press(Self::say("Forgotten"))
                .confirm("Forget all books?");
            menu.button("Help")
                .on_press(Self::say("Nobody can help"))
                .show(Show::Always);
            menu.button("Add book")
                .on_press(Self::say("Added"))
                .primary()
                .show(Show::Always);
        })
    }

    fn begin_to_lend(&mut self) -> Work<Self> {
        self.is_lending = !self.is_lending;
        if self.is_lending {
            Self::focus("lender")
        } else {
            Self::nothing()
        }
    }

    fn lend(&self, bar: &mut Bar<Self>) {
        let book = self.chosen();
        bar.key("lender").text_field("To whom").bind(&self.lender);
        bar.text(book.map_or("Choose a book first", |book| book.title))
            .announce();
        bar.button("Write down")
            .on_press(Self::say(format!("Lent to {}", self.lender.get())))
            .disabled(book.is_none());
    }

    fn shelves(&self, ui: &mut Area<Self>) {
        ui.text("Shelves").strong();
        ui.text(if self.look.is_large.get() {
            "Large covers"
        } else {
            "Small covers"
        })
        .tone(Tone::Quiet);
        ui.spacer();
        ui.text("Four books in all").tone(Tone::Quiet);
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
            .announce();
        line.spacer();
        line.text(&self.said).tone(Tone::Quiet);
        line.button("Undo").on_press(Self::say("Nothing to undo"));
    }
}
