//! A viewer that says something about its file, steps through the list and keeps a note with the tab.
use fdash_plugin_sdk::open_text;
use fdash_plugin_sdk::screen::{
    Area, Bar, Cx, Error, Neighbour, Result, Screen, State, Viewer, Work,
};
use serde::{Deserialize, Serialize};

pub struct Facts {
    viewer: Viewer,
    begins: String,
    opened_before: u32,
    saved: Saved,
}

/// What belongs to the shown file, and begins anew with the next one.
#[derive(Default, Serialize, Deserialize)]
struct Saved {
    note: State<String>,
    opened: State<u32>,
}

impl Screen for Facts {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let saved: Saved = cx.saved_state();
        let opened_before = saved.opened.get();
        saved.opened.set(opened_before + 1);
        let viewer = cx.viewer()?;
        viewer.file().on_change(&cx, Self::look)?;
        Ok(Self {
            begins: beginning(&viewer).await?,
            viewer,
            opened_before,
            saved,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title(self.viewer.file().display_name()));
        let around = self.viewer.around();
        ui.bar(|bar| {
            Self::step(bar, "Previous", "previous", around.previous);
            Self::step(bar, "Next", "next", around.next);
            bar.button("End the plugin").on_press(Self::end);
        });
        let file = self.viewer.file();
        let size = file.size().unwrap_or_default();
        ui.text(format!("{}, {size} bytes", file.display_name()));
        ui.text(match file.problem() {
            None => format!("It begins with: {}", self.begins),
            Some(problem) => {
                format!(
                    "Problem: {}",
                    Error::from(problem).code().unwrap_or_default()
                )
            }
        });
        if let (Some(position), Some(count)) = (around.position, around.count) {
            ui.text(format!("File {position} of {count}"));
        }
        ui.text(format!("Opened before: {}", self.opened_before));
        ui.text_field("Note").bind(&self.saved.note);
    }

    fn saved_state(&self) -> impl Serialize {
        &self.saved
    }
}

impl Facts {
    #[track_caller]
    fn step(bar: &mut Bar<Self>, label: &str, shortcut: &str, to: Option<Neighbour>) {
        let is_end = to.is_none();
        let step = move |this: &mut Self| match to.clone() {
            Some(to) => this.go(to),
            None => Self::nothing(),
        };
        let button = bar.button(label).on_press(step).repeats();
        button.shortcut(shortcut).disabled(is_end);
    }

    fn go(&mut self, to: Neighbour) -> Work<Self> {
        let viewer = self.viewer.clone();
        Self::work(async move |cx| {
            // First of all, so that a second press goes on from there.
            let file = viewer.show(&to).await?;
            cx.update(|this| this.begins.clear());
            file.on_change(&cx, Self::look)?;
            let begins = beginning(&viewer).await?;
            cx.update(|this| this.begins = begins);
            Ok(())
        })
    }

    /// Ends the whole plugin, as a panic does: the tests of fdash look at what the user sees then.
    fn end(&mut self) {
        std::process::abort();
    }

    fn look(&mut self) -> Work<Self> {
        let viewer = self.viewer.clone();
        Self::work(async move |cx| {
            let begins = beginning(&viewer).await?;
            cx.update(|this| this.begins = begins);
            Ok(())
        })
    }
}

async fn beginning(viewer: &Viewer) -> Result<String> {
    let file = viewer.file();
    if file.problem().is_some() {
        return Ok(String::new());
    }
    let first = open_text(&file).lines().next().await?;
    Ok(first.map(|line| line.text).unwrap_or_default())
}
