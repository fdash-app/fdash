//! A table worked in like a spreadsheet: rows in groups, selected as in a file list, one step back for every change.
use std::collections::BTreeSet;

use fdash_plugin_sdk::screen::{
    About, Area, Cx, Group, Result, Row, Rows, Screen, Selection, Work,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Contact {
    id: String,
    team: String,
    /// Read from the directory: the name cannot be changed here.
    is_listed: bool,
    name: String,
    phone: String,
}

pub struct Contacts {
    all: Vec<Contact>,
    selected: BTreeSet<String>,
    /// In a narrow tab the details cover the table, so selecting alone does not open them.
    is_open: bool,
    folded: BTreeSet<String>,
    before: Vec<Vec<Contact>>,
    last: Vec<Contact>,
}

impl Screen for Contacts {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let all: Vec<Contact> = cx.kv().get("contacts").await?.unwrap_or_default();
        Ok(Self {
            last: all.clone(),
            all,
            selected: BTreeSet::new(),
            is_open: false,
            folded: BTreeSet::new(),
            before: vec![],
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title("Contacts"));
        ui.bar(|bar| {
            bar.button("Undo")
                .on_press(Self::undo)
                .shortcut("undo")
                .disabled(self.before.is_empty());
            bar.button("Done")
                .on_press(|_| Self::work(async |cx| cx.close().await))
                .shortcut("done");
        });
        ui.row(|row| {
            self.table(row);
            row.splitter().label("Width of the details");
            if !self.selected.is_empty() {
                let title = format!("{} selected", self.selected.len());
                row.details(title, About::all(&self.selected), |ui| self.together(ui))
                    .on_close(|this| this.is_open = false)
                    .open(self.is_open);
            }
        });
    }
}

impl Contacts {
    fn table(&self, row: &mut Row<Self>) {
        let mut teams: Vec<&str> = vec![];
        for contact in &self.all {
            if !teams.contains(&contact.team.as_str()) {
                teams.push(&contact.team);
            }
        }
        let groups = teams.into_iter().map(|team| {
            let rows: Vec<_> = self
                .all
                .iter()
                .filter(|contact| contact.team == team)
                .collect();
            let count = rows.len().to_string();
            Group::new(team, team, rows)
                .info(count)
                .collapsed(self.folded.contains(team))
        });
        row.editable_table(
            "Contacts",
            Rows::groups(groups),
            |contact| &contact.id,
            |this| &mut this.all,
        )
        .on_collapse(|this, team, is_folded| {
            match is_folded {
                true => this.folded.insert(team),
                false => this.folded.remove(&team),
            };
        })
        .selection(Selection::Rows)
        .selected(
            |contact| self.selected.contains(&contact.id),
            |this, ids, is_selected| match is_selected {
                true => this.selected.extend(ids),
                false => this.selected.retain(|id| !ids.contains(id)),
            },
        )
        .menu(|menu| {
            menu.button("Change together")
                .on_press(|this| this.is_open = true);
            menu.button(format!("Remove {}", self.selected.len()))
                .on_press(Self::remove)
                .danger();
        })
        .on_edited(|this, _| this.changed())
        .columns(|columns| {
            columns
                .column("Name", |contact| &contact.name)
                .sort()
                .on_edit(|contact, typed| {
                    if typed.is_empty() {
                        return Self::refuse("A contact needs a name");
                    }
                    contact.name = typed;
                    Self::nothing()
                })
                .editable(|contact| !contact.is_listed);
            columns
                .column("Phone", |contact| &contact.phone)
                .on_edit(|contact, typed| contact.phone = typed)
                .suggestions(["none"]);
        });
    }

    /// One field for all selected contacts.
    fn together(&self, ui: &mut Area<Self>) {
        let chosen = self
            .all
            .iter()
            .filter(|contact| self.selected.contains(&contact.id));
        let phones: BTreeSet<_> = chosen.map(|contact| &contact.phone).collect();
        let is_mixed = phones.len() > 1;
        let phone = phones.first().filter(|_| !is_mixed);
        ui.text_field("Phone")
            .value(phone.map_or("", |phone| phone.as_str()))
            .on_change(|this, typed| {
                let chosen = this.all.iter_mut();
                for contact in chosen.filter(|contact| this.selected.contains(&contact.id)) {
                    contact.phone.clone_from(&typed);
                }
                this.changed()
            })
            .mixed(is_mixed);
    }

    fn changed(&mut self) -> Work<Self> {
        self.before
            .push(std::mem::replace(&mut self.last, self.all.clone()));
        self.store()
    }

    fn undo(&mut self) -> Work<Self> {
        if let Some(before) = self.before.pop() {
            self.all = before;
        }
        self.last = self.all.clone();
        self.store()
    }

    fn remove(&mut self) -> Work<Self> {
        self.all
            .retain(|contact| !self.selected.contains(&contact.id));
        self.selected.clear();
        self.changed()
    }

    fn store(&self) -> Work<Self> {
        let all = self.all.clone();
        Self::work(async move |cx| cx.kv().set("contacts", all).await)
    }
}
