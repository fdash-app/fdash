//! A viewer with everything a user can write into a file, and a search that stays from file to file.
use std::collections::BTreeSet;

use fdash_plugin_sdk::screen::{
    Area, Card, Cx, Neighbour, Result, Screen, Selection, State, Viewer, Work,
};
use serde::{Deserialize, Serialize};

pub struct Remarks {
    viewer: Viewer,
    of_file: OfFile,
    look: Look,
    lines: Vec<Line>,
    chosen: BTreeSet<String>,
    done: String,
    title: String,
}

#[derive(Serialize, Deserialize)]
struct OfFile {
    remark: State<String>,
    share: State<f64>,
    colour: State<String>,
}

impl Default for OfFile {
    fn default() -> Self {
        Self {
            remark: State::default(),
            share: State::new(50.0),
            colour: State::new("red".to_owned()),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Look {
    search: State<String>,
}

struct Line {
    line: &'static str,
    mark: String,
}

fn no_marks() -> Vec<Line> {
    let line = |line| Line {
        line,
        mark: String::new(),
    };
    ["1", "2"].map(line).into()
}

impl Screen for Remarks {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            viewer: cx.viewer()?,
            of_file: cx.saved_state(),
            look: cx.remembered(),
            lines: no_marks(),
            chosen: BTreeSet::new(),
            done: String::new(),
            title: String::new(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title(self.viewer.file().display_name()));
        let next = self.viewer.around().next;
        let is_last = next.is_none();
        ui.button("Next")
            .on_press(move |this| this.go(next.clone()))
            .disabled(is_last);
        ui.button("Delete the remark")
            .on_press(|this| {
                this.of_file.remark.set(String::new());
                this.done = "deleted".to_owned();
            })
            .confirm("Delete it?");
        let (name, chosen) = (self.viewer.file().display_name(), self.chosen.len());
        ui.text(format!("{name}: {chosen} chosen, {}", self.done));
        ui.text_field("Search").bind(&self.look.search);
        ui.row(|row| {
            row.column(|ui| {
                ui.text_field("Remark")
                    .bind(&self.of_file.remark)
                    .on_submit(|this| {
                        this.done = format!("stored '{}'", this.of_file.remark.get());
                    });
                let colours = [("red".to_owned(), "Red"), ("blue".to_owned(), "Blue")];
                ui.select("Colour", colours).bind(&self.of_file.colour);
            });
            row.splitter().bind(&self.of_file.share);
            row.column(|ui| self.lines(ui));
        });
        ui.text_field("Title")
            .value(&self.title)
            .on_change(|this, typed| {
                if typed.len() < 8 {
                    return Self::refuse("Too short");
                }
                this.title = typed;
                Self::nothing()
            });
        let reset = ui.button("Reset").on_press(|this| {
            this.of_file.remark.set(String::new());
            this.done = "reset".to_owned();
        });
        if !self.of_file.remark.get().is_empty() {
            reset.confirm("Forget the remark?");
        }
        ui.cards("Cover", [Card::new("1", "One")])
            .on_open(|this, _| this.done = "chose a cover".to_owned());
    }

    fn saved_state(&self) -> impl Serialize {
        &self.of_file
    }

    fn remember(&self) -> impl Serialize {
        &self.look
    }
}

impl Remarks {
    fn go(&mut self, next: Option<Neighbour>) -> Work<Self> {
        let Some(next) = next else {
            return Self::nothing();
        };
        let viewer = self.viewer.clone();
        Self::work(async move |cx| {
            viewer.show(&next).await?;
            cx.update(|this| {
                this.lines = no_marks();
                this.chosen.clear();
                this.done.clear();
                this.title.clear();
            });
            Ok(())
        })
    }

    fn lines(&self, ui: &mut Area<Self>) {
        ui.editable_table(
            "Lines",
            &self.lines,
            |line| line.line,
            |this| &mut this.lines,
        )
        .selection(Selection::Rows)
        .selected(
            |line| self.chosen.contains(line.line),
            |this, ids, is_selected| match is_selected {
                true => this.chosen.extend(ids),
                false => this.chosen.retain(|id| !ids.contains(id)),
            },
        )
        .columns(|columns| {
            columns
                .column("Mark", |line| &line.mark)
                .on_edit(|line, typed| line.mark = typed);
        })
        .actions(|row, _| {
            row.button("Clear")
                .on_press(|this, line| this.done = format!("cleared {line}"))
                .danger();
        });
    }
}
