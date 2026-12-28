//! A batch rename: a column that is computed, a mark where two files would have one name, a question before it runs.
use std::collections::HashMap;

use fdash_plugin_sdk::screen::{Area, Cell, Cx, File, Result, Screen, State, Work};
use serde_json::{Value, json};

struct Row {
    file: File,
    typed_name: Option<String>,
}

pub struct Rename {
    pattern: State<String>,
    rows: Vec<Row>,
}

impl Screen for Rename {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let rows = cx.files().unwrap_or_default().into_iter().map(|file| Row {
            file,
            typed_name: None,
        });
        Ok(Self {
            pattern: State::new("{name}".to_owned()),
            rows: rows.collect(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title("Rename"));
        let mut count = HashMap::new();
        for row in &self.rows {
            *count.entry(self.new_name(row)).or_insert(0) += 1;
        }
        let is_twice = |name: &str| count.get(name).is_some_and(|files| *files > 1);

        ui.text_field("Pattern")
            .bind(&self.pattern)
            .info("{name} is the old name");
        ui.editable_table(
            "Files",
            &self.rows,
            |row| &row.file.key,
            |this| &mut this.rows,
        )
        .columns(|columns| {
            columns.column("Old name", |row| &row.file.display_name);
            columns
                .column("New name", |row| {
                    let name = self.new_name(row);
                    let twice = is_twice(&name).then_some("Two files would have this name");
                    Cell::new(name).error(twice)
                })
                .on_edit(|row, typed| {
                    if typed.contains('/') {
                        return Self::refuse("A name has no slash");
                    }
                    row.typed_name = Some(typed);
                    Self::nothing()
                });
        })
        .actions(|row, _| {
            row.button("Skip")
                .on_press(|this, key| this.rows.retain(|row| row.file.key != key));
        });
        ui.button("Rename")
            .on_press(Self::run)
            .primary()
            .disabled(count.len() < self.rows.len())
            .confirm(format!("Rename {} files?", self.rows.len()));
    }
}

impl Rename {
    fn new_name(&self, row: &Row) -> String {
        let made = || {
            self.pattern
                .get()
                .replacen("{name}", &row.file.display_name, 1)
        };
        row.typed_name.clone().unwrap_or_else(made)
    }

    fn run(&mut self) -> Work<Self> {
        let names = self.rows.iter();
        let names = names.map(|row| json!({ "path": row.file.path, "name": self.new_name(row) }));
        let names: Value = names.collect();
        Self::work(async move |cx| {
            cx.run_task("rename.run", json!({ "names": names }), "Renaming")
                .await?;
            cx.close().await
        })
    }
}
