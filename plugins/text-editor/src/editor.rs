//! The screen of the editor. fdash keeps the text, undoes and saves it; this says what stands around it.
use fdash_plugin_sdk::screen::{
    Area, Cx, EditState, Icon, LineEnd, Menu, Result, Screen, Show, State, TextEdit, TextSearch,
    Tone, Work, text_edit,
};
use fdash_plugin_sdk::{encoding_name, open_text};
use fdash_text_parts::{Outcome, Replacing, Row, find_row, found, line_row, words};
use serde::{Deserialize, Serialize};

pub struct TextEditor {
    name: String,
    edit: TextEdit,
    /// The line that was asked for is behind the last one, which is this.
    last_line: Option<u64>,
    look: Look,
    saved: Saved,
}

/// How the user likes texts.
#[derive(Serialize, Deserialize)]
struct Look {
    wrap: State<bool>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            wrap: State::new(true),
        }
    }
}

/// Where the user is in this tab. The place in the text is kept by the element itself.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    row: State<Option<Row>>,
    find: State<String>,
    match_case: State<bool>,
    /// The field to replace with is shown below that of the search.
    replace: State<bool>,
    replacement: State<String>,
    line: State<String>,
}

impl Screen for TextEditor {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let file = cx.viewer()?.file();
        Ok(Self {
            name: file.display_name().to_owned(),
            edit: text_edit(&open_text(&file)),
            last_line: None,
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
            header.title(self.name.clone());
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
            .text_edit(&self.name, &self.edit)
            .wrap(&self.look.wrap)
            .search((row == Some(Row::Find)).then_some(&self.saved.find))
            .match_case(&self.saved.match_case)
            .replacement(self.saved.replace.get().then_some(&self.saved.replacement));
        ui.line(|line| {
            line.text_place(&self.edit);
            line.text(self.about()).tone(Tone::Quiet);
            line.text(self.state()).announce();
        });
    }
}

impl TextEditor {
    fn tools(&self) -> Menu<'_, Self> {
        Self::menu(|menu| {
            let row = self.saved.row.get();
            menu.button("Save")
                .does(self.edit.save_directly())
                .icon(Icon::Save)
                .show(Show::Always)
                .shortcut("save");
            menu.button("Undo")
                .does(self.edit.undo())
                .icon(Icon::Undo)
                .show(Show::Always)
                .shortcut("undo");
            menu.button("Redo")
                .does(self.edit.redo())
                .icon(Icon::Redo)
                .show(Show::Always)
                .shortcut("redo");
            menu.button("Find")
                .on_press(|this| this.switch_row(Row::Find))
                .icon(Icon::Search)
                .show(Show::Always)
                .open(row == Some(Row::Find))
                .shortcut("find");
            menu.button("Find and replace")
                .on_press(Self::switch_replace)
                .show(Show::Never)
                .shortcut("replace");
            menu.checkbox("Wrap")
                .bind(&self.look.wrap)
                .show(Show::Never)
                .shortcut("wrap");
            menu.button("Go to line")
                .on_press(|this| this.switch_row(Row::Line))
                .show(Show::Never)
                .shortcut("line");
            menu.button("Change to UTF-8")
                .does(self.edit.to_utf8())
                .show(Show::Never);
        })
    }

    /// Its button opens a row and closes it.
    fn switch_row(&mut self, row: Row) -> Work<Self> {
        if self.saved.row.get() == Some(row) {
            return self.close_row();
        }
        self.last_line = None;
        self.saved.row.set(Some(row));
        self.saved.replace.set(false);
        Self::focus(match row {
            Row::Find => "find",
            Row::Line => "line",
        })
    }

    /// Shows the field to replace with, or hides it; with the search, where that is closed.
    fn switch_replace(&mut self) -> Work<Self> {
        if self.saved.row.get() != Some(Row::Find) {
            let focus = self.switch_row(Row::Find);
            self.saved.replace.set(true);
            return focus;
        }
        let is_shown = !self.saved.replace.get();
        self.saved.replace.set(is_shown);
        Self::focus(if is_shown { "replacement" } else { "find" })
    }

    fn close_row(&mut self) -> Work<Self> {
        self.saved.row.set(None);
        Self::focus("text")
    }

    fn find_row(&self, ui: &mut Area<Self>) {
        let edit = &self.edit;
        let replaced = |count| format!("Replaced {}.", words::count(count));
        let outcome = Outcome {
            said: edit
                .replaced()
                .map_or_else(|| found(edit.search()), replaced),
            goes_on: matches!(edit.search(), Some(TextSearch::Searching { .. })),
            stop: None,
            close: Self::close_row,
        };
        let (next, previous) = (|| edit.find_next(), || edit.find_previous());
        let (one, all) = (|| edit.replace(), || edit.replace_all());
        let replacing = Replacing {
            is_open: self.saved.replace.get(),
            switch: Self::switch_replace,
            with: &self.saved.replacement,
            one: &one,
            all: &all,
        };
        find_row(
            ui,
            &self.saved.find,
            &self.saved.match_case,
            next,
            previous,
            Some(replacing),
            outcome,
        );
    }

    fn line_row(&self, ui: &mut Area<Self>) {
        let said = self.last_line.map_or_else(String::new, |last| {
            format!("The file has {} lines.", words::count(last))
        });
        let outcome = Outcome {
            said,
            goes_on: false,
            stop: None,
            close: Self::close_row,
        };
        line_row(ui, &self.saved.line, Self::go, outcome);
    }

    fn go(&mut self) -> Work<Self> {
        self.last_line = None;
        let Some(line) = words::typed_line(&self.saved.line.get()) else {
            return Self::refuse("Type the number of a line.");
        };
        let edit = self.edit.clone();
        Self::work(async move |cx| {
            let there = edit.go_to_line(line).await?;
            if there.line < line {
                cx.update(|this| this.last_line = Some(there.line));
                return Ok(());
            }
            cx.update(|this| this.saved.row.set(None));
            cx.focus("text").await
        })
    }

    /// The encoding of the file and what ends its lines.
    fn about(&self) -> String {
        let encoding = self.edit.encoding().map(encoding_name);
        let line_end = self.edit.line_end().map(|end| {
            let name = match end {
                LineEnd::Lf => "LF",
                LineEnd::CrLf => "CRLF",
                LineEnd::Cr => "CR",
            };
            match self.edit.has_mixed_line_ends() {
                true => format!("{name} (mixed)"),
                false => name.to_owned(),
            }
        });
        let known: Vec<_> = encoding
            .into_iter()
            .map(str::to_owned)
            .chain(line_end)
            .collect();
        known.join(" · ")
    }

    /// Whether what is typed is in the file; nothing while the text is only read.
    fn state(&self) -> &'static str {
        match self.edit.state() {
            Some(EditState::Editing | EditState::Elsewhere) if self.edit.is_saving() => "Saving…",
            Some(EditState::Editing | EditState::Elsewhere) if self.edit.is_changed() => "Changed",
            Some(EditState::Editing | EditState::Elsewhere) => "Saved",
            _ => "",
        }
    }
}
