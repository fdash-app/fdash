//! An editor with everything a text to edit can do. Its text is typed, undone and saved without the plugin.
use fdash_plugin_sdk::screen::{
    Area, Cx, EditState, LineEnd, Result, Screen, State, TextEdit, TextSearch, Viewer, Work,
    text_edit,
};
use fdash_plugin_sdk::{ReadAs, TextEncoding, encodings, open_text};

pub struct Draft {
    viewer: Viewer,
    edit: TextEdit,
    encoding: State<ReadAs>,
    wrap: State<bool>,
    is_locked: State<bool>,
    find: State<String>,
    match_case: State<bool>,
    replacement: State<String>,
    is_searching: bool,
    there: String,
}

impl Screen for Draft {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let viewer = cx.viewer()?;
        Ok(Self {
            edit: text_edit(&open_text(&viewer.file())),
            viewer,
            encoding: State::default(),
            wrap: State::new(true),
            is_locked: State::default(),
            find: State::default(),
            match_case: State::default(),
            replacement: State::default(),
            is_searching: false,
            there: String::new(),
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        let edit = &self.edit;
        ui.header(|header| {
            header.title(self.viewer.file().display_name());
            header.button("Save").does(edit.save()).shortcut("save");
        });
        ui.bar(|bar| {
            bar.button("Undo").does(edit.undo());
            bar.button("Redo").does(edit.redo());
            bar.button("Save at once").does(edit.save_directly());
            bar.button("Make it UTF-8").does(edit.to_utf8());
            bar.select("Encoding", encodings())
                .bind(&self.encoding)
                .disabled(edit.is_changed());
            bar.checkbox("Wrap").bind(&self.wrap);
            bar.checkbox("Only read").bind(&self.is_locked);
            bar.button("Find").on_press(Self::toggle_find);
            bar.button("End").does(edit.go_to_end());
            bar.button("Line 2").on_press(Self::go);
            bar.button("First word")
                .on_press(|this| this.edit.select(0..3));
        });
        if self.is_searching {
            ui.bar(|bar| {
                bar.key("find")
                    .text_field("Find")
                    .bind(&self.find)
                    .does(edit.find_next());
                bar.checkbox("Match case").bind(&self.match_case);
                bar.button("Previous").does(edit.find_previous());
                bar.key("replacement")
                    .text_field("Replace with")
                    .bind(&self.replacement)
                    .does(edit.replace());
                bar.button("Replace").does(edit.replace());
                bar.button("Replace all").does(edit.replace_all());
            });
        }
        ui.key("draft")
            .text_edit("Draft", edit)
            .wrap(&self.wrap)
            .read_only(&self.is_locked)
            .encoding(&self.encoding)
            .search(self.is_searching.then_some(&self.find))
            .match_case(&self.match_case)
            .replacement(&self.replacement);
        ui.line(|line| {
            line.text_place(edit);
            line.text(self.there.clone());
            line.text(self.state());
            line.text(self.written());
            line.text(format!("{} bytes", or_dash(edit.size())));
            line.text(self.flags());
            line.text(match edit.replaced() {
                Some(count) => format!("replaced {count}"),
                None => self.found().to_owned(),
            });
            line.text(edit.problem().unwrap_or_default());
        });
    }
}

fn or_dash(number: Option<u64>) -> String {
    number.map_or("-".to_owned(), |number| number.to_string())
}

impl Draft {
    fn toggle_find(&mut self) -> Work<Self> {
        self.is_searching = !self.is_searching;
        Self::focus(if self.is_searching { "find" } else { "draft" })
    }

    fn go(&mut self) -> Work<Self> {
        let edit = self.edit.clone();
        Self::work(async move |cx| {
            let there = edit.go_to_line(2).await?;
            let lines = there
                .lines
                .map_or("?".to_owned(), |lines| lines.to_string());
            cx.update(|this| this.there = format!("Line {} of {lines}", there.line));
            Ok(())
        })
    }

    fn state(&self) -> String {
        let state = match self.edit.state() {
            None => "opening",
            Some(EditState::Editing) => "editing",
            Some(EditState::Elsewhere) => "elsewhere",
            Some(EditState::ReadOnly) => "readOnly",
            Some(EditState::TooLarge) => "tooLarge",
        };
        let (line, column) = (or_dash(self.edit.line()), or_dash(self.edit.column()));
        format!("{state} {line}:{column}")
    }

    fn written(&self) -> String {
        let encoding = match self.edit.encoding() {
            None => "-",
            Some(TextEncoding::Windows1250) => "windows-1250",
            Some(TextEncoding::Iso88592) => "iso-8859-2",
            Some(_) => "another",
        };
        let line_end = match self.edit.line_end() {
            None => "-",
            Some(LineEnd::Lf) => "lf",
            Some(LineEnd::CrLf) => "crlf",
            Some(LineEnd::Cr) => "cr",
        };
        let mixed = if self.edit.has_mixed_line_ends() {
            " mixed"
        } else {
            ""
        };
        format!("{encoding} {line_end}{mixed}")
    }

    fn flags(&self) -> String {
        let edit = &self.edit;
        let flags = [
            (edit.is_changed(), "changed"),
            (edit.is_saving(), "saving"),
            (edit.can_undo(), "undo"),
            (edit.can_redo(), "redo"),
        ];
        let on = flags
            .iter()
            .filter(|(is_on, _)| *is_on)
            .map(|(_, name)| *name);
        on.collect::<Vec<_>>().join(", ")
    }

    fn found(&self) -> &'static str {
        match self.edit.search() {
            None => "",
            Some(TextSearch::Found { .. }) => "found",
            Some(_) => "another",
        }
    }
}
