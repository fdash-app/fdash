//! Shows a text file of any size. fdash reads, draws and searches it; this says what stands around it.
use fdash_plugin_sdk::screen::{
    Area, Cx, Icon, Menu, OpenScreenFile, Result, Screen, Show, State, TextSearch, TextView, Tone,
    Work, text_view,
};
use fdash_plugin_sdk::{ReadAs, Text, encoding_name, encodings, open_text};
use serde::{Deserialize, Serialize};

use fdash_text_parts::{Outcome, Row, find_row, found, line_row, words};

pub struct TextViewer {
    file: OpenScreenFile,
    text: Text<OpenScreenFile>,
    view: TextView,
    /// The line that was asked for is behind the last one, which is this.
    last_line: Option<u64>,
    /// How often a line was asked for, and which of these ended before the view was there.
    line_asked: u32,
    line_stopped: Option<u32>,
    /// Where a long line is broken, in bytes; `None`: where fdash does it by itself.
    break_lines_after: Option<u64>,
    look: Look,
    saved: Saved,
}

/// How the user likes texts.
#[derive(Serialize, Deserialize)]
struct Look {
    wrap: State<bool>,
    numbers: State<bool>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            wrap: State::new(true),
            numbers: State::new(false),
        }
    }
}

/// What the manifest declares.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    /// In KiB.
    break_lines_after: Option<String>,
}

/// `None` too when the settings cannot be read: a text is shown without them.
async fn length_of_lines(cx: &Cx<TextViewer>) -> Option<u64> {
    let settings: Settings = cx.settings().await.ok()?;
    let kib: u64 = settings.break_lines_after?.parse().ok()?;
    Some(kib * 1024)
}

/// Where the user is in this tab. The place in the text is kept by the view itself.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    row: State<Option<Row>>,
    find: State<String>,
    match_case: State<bool>,
    line: State<String>,
    follow: State<bool>,
    #[serde(default)]
    encoding: State<ReadAs>,
}

impl Screen for TextViewer {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let file = cx.viewer()?.file();
        let text = open_text(&file);
        cx.on_settings_changed(|_| {
            Self::work(async |cx| {
                let length = length_of_lines(&cx).await;
                cx.update(|this| this.break_lines_after = length);
                Ok(())
            })
        });
        Ok(Self {
            file,
            view: text_view(&text),
            text,
            last_line: None,
            line_asked: 0,
            line_stopped: None,
            break_lines_after: length_of_lines(&cx).await,
            look: cx.remembered(),
            saved: cx.saved_state(),
        })
    }

    fn remember(&self) -> impl Serialize {
        &self.look
    }

    fn saved_state(&self) -> impl Serialize {
        &self.saved
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| {
            header.title(self.file.display_name());
            header.spacer();
            header.menu(self.tools());
        });
        let row = self.saved.row.get();
        match row {
            Some(Row::Find) => self.find_row(ui),
            Some(Row::Line) => self.line_row(ui),
            None => {}
        }
        ui.key("text")
            .text_view(self.file.display_name(), &self.view)
            .wrap(&self.look.wrap)
            .line_numbers(&self.look.numbers)
            .break_lines_after(self.break_lines_after)
            .encoding(&self.saved.encoding)
            .follow(&self.saved.follow)
            .search((row == Some(Row::Find)).then_some(&self.saved.find))
            .match_case(&self.saved.match_case);
        ui.line(|line| {
            line.text(self.about()).tone(Tone::Quiet);
            line.text_place(&self.view);
        });
    }
}

impl TextViewer {
    fn tools(&self) -> Menu<'_, Self> {
        Self::menu(|menu| {
            let row = self.saved.row.get();
            menu.button("Find")
                .on_press(|this| this.switch_row(Row::Find))
                .icon(Icon::Search)
                .show(Show::Always)
                .open(row == Some(Row::Find))
                .shortcut("find");
            menu.button("Go to")
                .on_press(|this| this.switch_row(Row::Line))
                .icon(Icon::GoTo)
                .show(Show::Always)
                .open(row == Some(Row::Line))
                .shortcut("line");
            menu.checkbox("Wrap")
                .bind(&self.look.wrap)
                .show(Show::Never)
                .shortcut("wrap");
            menu.checkbox("Follow")
                .bind(&self.saved.follow)
                .show(Show::Never)
                .shortcut("follow");
            menu.checkbox("Numbers")
                .bind(&self.look.numbers)
                .show(Show::Never)
                .shortcut("numbers");
            menu.select("Encoding", encodings())
                .bind(&self.saved.encoding)
                .show(Show::Never);
        })
    }

    /// Its button opens a row and closes it.
    fn switch_row(&mut self, row: Row) -> Work<Self> {
        if self.saved.row.get() == Some(row) {
            return self.close_row();
        }
        self.last_line = None;
        self.line_stopped = None;
        self.saved.row.set(Some(row));
        Self::focus(match row {
            Row::Find => "find",
            Row::Line => "line",
        })
    }

    fn close_row(&mut self) -> Work<Self> {
        self.saved.row.set(None);
        Self::focus("text")
    }

    fn find_row(&self, ui: &mut Area<Self>) {
        let view = &self.view;
        let stop = || view.stop_search();
        let outcome = Outcome {
            said: found(view.search()),
            goes_on: matches!(view.search(), Some(TextSearch::Searching { .. })),
            stop: Some(&stop),
            close: Self::close_row,
        };
        let (next, previous) = (|| view.find_next(), || view.find_previous());
        find_row(
            ui,
            &self.saved.find,
            &self.saved.match_case,
            next,
            previous,
            None,
            outcome,
        );
    }

    fn line_row(&self, ui: &mut Area<Self>) {
        let stop = || self.view.stop_search();
        let outcome = Outcome {
            said: self.came(),
            goes_on: self.view.counting().is_some(),
            stop: Some(&stop),
            close: Self::close_row,
        };
        line_row(ui, &self.saved.line, Self::go, outcome);
    }

    /// What came of going to a line.
    fn came(&self) -> String {
        if let Some(counting) = self.view.counting() {
            words::doing("Counting lines", counting.percent)
        } else if let Some(last) = self.last_line {
            format!("The file has {} lines.", words::count(last))
        } else if self.line_stopped == Some(self.line_asked) {
            "Stopped".into()
        } else {
            String::new()
        }
    }

    fn go(&mut self) -> Work<Self> {
        self.last_line = None;
        let Some(line) = words::typed_line(&self.saved.line.get()) else {
            return Self::refuse("Type the number of a line.");
        };
        self.line_asked += 1;
        let (view, asked) = (self.view.clone(), self.line_asked);
        Self::work(async move |cx| {
            let there = match view.go_to_line(line).await {
                // The user stopped the counting, or went elsewhere meanwhile.
                Err(error) if error.code() == Some("CANCELLED") => {
                    cx.update(|this| this.line_stopped = Some(asked));
                    return Ok(());
                }
                there => there?,
            };
            if there.line < line {
                cx.update(|this| this.last_line = Some(there.line));
                return Ok(());
            }
            cx.update(|this| this.saved.row.set(None));
            cx.focus("text").await
        })
    }

    /// The size and the encoding, and whether that may be wrong.
    fn about(&self) -> String {
        let size = self.text.size().map(words::size);
        let encoding = self.text.encoding().map(encoding_name);
        let encoding = encoding.map(|name| match self.text.is_encoding_guessed() {
            true => format!("{name} (guessed)"),
            false => name.to_owned(),
        });
        let known: Vec<_> = size.into_iter().chain(encoding).collect();
        known.join(" · ")
    }
}
