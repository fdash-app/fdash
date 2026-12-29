//! A long list to review: how much there is of each kind, details beside the list, the main button always in sight.
use fdash_plugin_sdk::screen::{
    Area, Card, Choice, Cx, FilePath, Menu, Result, Row, Screen, Show, State, Tone, Work,
};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Serialize, Deserialize)]
struct Copy {
    /// `path.key()`, made by the task that found it.
    key: String,
    path: FilePath,
    name: String,
    folder: String,
}

/// Files with the same content. Until the user has chosen one to keep, nothing happens to a group.
#[derive(Clone, Serialize, Deserialize)]
struct Group {
    id: String,
    size: String,
    copies: Vec<Copy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kept: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Shown {
    Open,
    Chosen,
    All,
}

impl Shown {
    fn has(&self, group: &Group) -> bool {
        match self {
            Self::Open => group.kept.is_none(),
            Self::Chosen => group.kept.is_some(),
            Self::All => true,
        }
    }
}

/// Where the user puts the border: it stands there again when the screen is opened next.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Look {
    list_width: State<f64>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            list_width: State::new(50.0),
        }
    }
}

pub struct Duplicates {
    look: Look,
    groups: Vec<Group>,
    shown: State<Shown>,
    current: Option<String>,
    is_open: bool,
}

impl Screen for Duplicates {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            look: cx.remembered(),
            groups: cx.kv().get("groups").await?.unwrap_or_default(),
            shown: State::new(Shown::Open),
            current: None,
            is_open: false,
        })
    }

    fn remember(&self) -> impl Serialize {
        &self.look
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title("Duplicates"));
        let (open, chosen) = (self.count(&Shown::Open), self.count(&Shown::Chosen));
        ui.bar(|bar| {
            let kinds = [
                Choice::new(Shown::Open, "To check")
                    .count(open)
                    .tone(Tone::Warning),
                Choice::new(Shown::Chosen, "Chosen").count(chosen),
                Choice::new(Shown::All, "All").count(self.groups.len()),
            ];
            bar.filter("Show", kinds).bind(&self.shown);
            bar.menu(self.tools());
        });
        ui.row(|row| {
            self.list(row);
            row.splitter()
                .label("Width of the list")
                .bind(&self.look.list_width);
            if let Some(group) = self.current() {
                let title = format!("{} copies, {}", group.copies.len(), group.size);
                row.details(title, &group.id, |ui| self.copies(ui, group))
                    .on_close(|this| this.is_open = false)
                    .open(self.is_open);
            } else {
                // What stands there until a file is chosen; without room for both the list has all of it.
                row.column(|ui| {
                    ui.text("Choose a file to see its copies.")
                        .tone(Tone::Quiet);
                })
                .hides();
            }
        });
        ui.bar(|bar| {
            bar.text(format!("{chosen} of {} chosen", self.groups.len()));
            bar.spacer();
            bar.button("Remove the others")
                .on_press(Self::remove)
                .primary()
                .disabled(chosen == 0);
        });
    }
}

impl Duplicates {
    fn tools(&self) -> Menu<'_, Self> {
        Self::menu(|menu| {
            menu.button("Look again")
                .on_press(Self::find)
                .show(Show::Never);
        })
    }

    fn list(&self, row: &mut Row<Self>) {
        let shown = self.shown.get();
        let rows = self.groups.iter().filter(|group| shown.has(group));
        row.table("Files with copies", rows, |group| &group.id)
            .cursor(self.current.as_ref())
            .on_cursor(|this, id| this.current = Some(id))
            .on_open(|this, id| {
                this.current = Some(id);
                this.is_open = true;
            })
            .columns(|columns| {
                columns
                    .column("Name", |group| group.copies.first().map(|copy| &copy.name))
                    .wide();
                columns.column("Copies", |group| group.copies.len()).below();
                columns.column("Size", |group| &group.size).fit().hides();
            })
            .empty("Nothing to check")
            .empty_actions(|buttons| {
                buttons.button("Look for copies").on_press(Self::find);
            });
    }

    fn copies(&self, ui: &mut Area<Self>, group: &Group) {
        let cards = group.copies.iter().map(|copy| {
            Card::new(&copy.key, &copy.name)
                .subtitle(&copy.folder)
                .selected(group.kept.as_ref() == Some(&copy.key))
        });
        let id = group.id.clone();
        ui.cards("Which one stays?", cards)
            .on_open(move |this, key| this.keep(&id, key));
        let first = group.copies.first().map(|copy| copy.path.clone());
        ui.button("Show the first").on_press(move |_| {
            let Some(path) = first.clone() else {
                return Self::nothing();
            };
            Self::work(async move |cx| cx.show_file(&path).await)
        });
    }

    fn count(&self, shown: &Shown) -> usize {
        self.groups.iter().filter(|group| shown.has(group)).count()
    }

    fn current(&self) -> Option<&Group> {
        self.groups
            .iter()
            .find(|group| Some(&group.id) == self.current.as_ref())
    }

    fn keep(&mut self, id: &str, key: String) {
        if let Some(group) = self.groups.iter_mut().find(|group| group.id == id) {
            group.kept = Some(key);
        }
        let next = self.groups.iter().find(|group| group.kept.is_none());
        self.current = Some(next.map_or_else(|| id.to_owned(), |group| group.id.clone()));
    }

    fn find(&mut self) -> Work<Self> {
        Self::work(async |cx| {
            let files = json!({ "files": cx.files() });
            cx.run_task("duplicates.find", files, "Looking for duplicates")
                .await?;
            let groups = cx.kv().get("groups").await?.unwrap_or_default();
            cx.update(|this| {
                this.groups = groups;
                this.current = None;
            });
            Ok(())
        })
    }

    fn remove(&mut self) -> Work<Self> {
        let groups = self.groups.iter().filter(|group| Shown::Chosen.has(group));
        let groups = json!({ "groups": groups.collect::<Vec<_>>() });
        Self::work(async move |cx| {
            cx.run_task("duplicates.remove", groups, "Removing copies")
                .await
        })
    }
}
