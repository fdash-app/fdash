//! The longer example of the README.
use fdash_plugin_sdk::screen::{Area, Bar, Cx, Result, Screen, State, Work};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
struct Note {
    id: u32,
    title: String,
    text: String,
    stars: u32,
}

/// What this tab keeps for the next time it is opened.
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    query: State<String>,
    only_starred: State<bool>,
}

pub struct Notes {
    all: Vec<Note>,
    saved: Saved,
    chosen: Option<u32>,
    is_open: bool,
    /// The title of the note in the dialog, as long as it is open.
    new: Option<State<String>>,
}

impl Screen for Notes {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            all: cx.kv().get("notes").await?.unwrap_or_default(),
            saved: cx.saved_state(),
            chosen: None,
            is_open: false,
            new: None,
        })
    }

    fn saved_state(&self) -> impl Serialize {
        &self.saved
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title("Notes"));
        ui.bar(|bar| self.tools(bar));
        ui.row(|row| {
            row.table("Notes", self.shown(), |note| &note.id)
                .columns(|columns| {
                    columns.column("Title", |note| &note.title).sort().wide();
                    columns.column("Stars", |note| note.stars).sort();
                })
                .empty("No notes")
                .on_cursor(Self::choose)
                .on_open(|this, _| this.is_open = true);
            if let Some(note) = self.chosen() {
                row.details(&note.title, &note.id, |ui| Self::note(ui, note))
                    .on_close(|this| this.is_open = false)
                    .open(self.is_open);
            }
        });
        if let Some(title) = &self.new {
            ui.dialog("New note", |ui| {
                ui.key("title").text_field("Title").bind(title);
                ui.button("Create").on_press(Self::create).primary();
            })
            .on_close(|this| this.new = None);
        }
    }
}

impl Notes {
    fn tools(&self, bar: &mut Bar<Self>) {
        bar.text_field("Search").bind(&self.saved.query);
        bar.checkbox("Starred").bind(&self.saved.only_starred);
        bar.spacer();
        bar.button("Add").on_press(Self::begin).primary();
    }

    fn note(ui: &mut Area<Self>, note: &Note) {
        ui.number_field("Stars")
            .value(note.stars)
            .on_change(|this, stars| this.change(|note| note.stars = stars))
            .max(5);
        ui.text_field("Text")
            .value(&note.text)
            .on_change(|this, text| this.change(|note| note.text = text))
            .multiline();
    }

    fn shown(&self) -> Vec<&Note> {
        let (query, only_starred) = (self.saved.query.get(), self.saved.only_starred.get());
        let shown = self
            .all
            .iter()
            .filter(|note| note.title.contains(&query) && (note.stars > 0 || !only_starred));
        shown.collect()
    }

    fn chosen(&self) -> Option<&Note> {
        self.all.iter().find(|note| Some(note.id) == self.chosen)
    }

    /// A handler of a table gets the key of the row as it stands on the wire: a text.
    fn choose(&mut self, key: String) {
        self.chosen = key.parse().ok();
    }

    fn change(&mut self, change: impl FnOnce(&mut Note)) -> Work<Self> {
        let chosen = self.chosen;
        if let Some(note) = self.all.iter_mut().find(|note| Some(note.id) == chosen) {
            change(note);
        }
        self.store()
    }

    fn begin(&mut self) -> Work<Self> {
        self.new = Some(State::default());
        Self::focus("title")
    }

    fn create(&mut self) -> Work<Self> {
        let title = self.new.as_ref().map(State::get).unwrap_or_default();
        if title.is_empty() {
            return Self::refuse("Give it a title");
        }
        let id = self
            .all
            .iter()
            .map(|note| note.id + 1)
            .max()
            .unwrap_or_default();
        let text = String::new();
        self.all.push(Note {
            id,
            title,
            text,
            stars: 0,
        });
        self.new = None;
        self.store()
    }

    fn store(&self) -> Work<Self> {
        let all = self.all.clone();
        Self::work(async move |cx| cx.kv().set("notes", all).await)
    }
}
