//! A viewer with everything a user can write into a file, and a search that stays from file to file.
use fdash_plugin_sdk::screen::{Area, Cx, Neighbour, Result, Screen, State, Viewer, Work};
use serde::{Deserialize, Serialize};

pub struct Remarks {
    viewer: Viewer,
    of_file: OfFile,
    look: Look,
    lines: Vec<Line>,
}

#[derive(Serialize, Deserialize)]
struct OfFile {
    remark: State<String>,
    share: State<f64>,
}

impl Default for OfFile {
    fn default() -> Self {
        Self {
            remark: State::default(),
            share: State::new(50.0),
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
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        let next = self.viewer.around().next;
        let is_last = next.is_none();
        ui.button("Next")
            .on_press(move |this| this.go(next.clone()))
            .disabled(is_last);
        ui.text(self.viewer.file().display_name());
        ui.text_field("Search").bind(&self.look.search);
        ui.row(|row| {
            row.column(|ui| {
                ui.text_field("Remark").bind(&self.of_file.remark);
            });
            row.splitter().bind(&self.of_file.share);
            row.column(|ui| self.lines(ui));
        });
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
            cx.update(|this| this.lines = no_marks());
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
        .columns(|columns| {
            columns
                .column("Mark", |line| &line.mark)
                .on_edit(|line, typed| line.mark = typed);
        });
    }
}
