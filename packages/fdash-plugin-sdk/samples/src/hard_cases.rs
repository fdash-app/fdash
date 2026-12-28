//! Not an example to follow: labels that change under the user's hands, and a view that can fail.
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen, State, Work};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    tag: String,
    written: State<String>,
    is_broken: bool,
}

pub struct HardCases {
    saved: Saved,
    changed: usize,
    is_renaming: bool,
}

impl Screen for HardCases {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            saved: cx.saved_state(),
            changed: 0,
            is_renaming: false,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title("Hard cases"));
        let changed = self.changed;
        ui.text_field("Tag")
            .value(&self.saved.tag)
            .on_change(|this, typed| {
                this.saved.tag = typed;
                this.changed += 1;
            });
        ui.key("write")
            .button(format!("Write {changed} tags"))
            .on_press(|this| this.saved.written.set(this.saved.tag.clone()));
        ui.button(format!("Forget {changed} tags"))
            .on_press(|this| this.saved.written.set(String::new()));
        ui.text_field(format!("Pattern for {changed} tags"))
            .bind(&self.saved.written);
        let rename = if self.is_renaming {
            "Renaming"
        } else {
            "Rename"
        };
        ui.button(rename).on_press(Self::rename);
        ui.button("Break")
            .on_press(|this| this.saved.is_broken = true);
        // Two rows with one key: that cannot be drawn.
        let rows: &[&str] = if self.saved.is_broken {
            &["a", "a"]
        } else {
            &["a"]
        };
        ui.table("Rows", rows, |row| *row).columns(|columns| {
            columns.column("Name", |row| *row);
        });
    }

    fn saved_state(&self) -> impl Serialize {
        &self.saved
    }
}

impl HardCases {
    fn rename(&mut self) -> Work<Self> {
        self.is_renaming = true;
        Self::work(async |cx| {
            let ended = cx.run_task("cases.rename", json!({}), "Renaming").await;
            cx.update(|this| this.is_renaming = false);
            ended
        })
    }
}
