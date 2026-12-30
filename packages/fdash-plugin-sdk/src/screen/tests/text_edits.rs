//! Texts that are edited: what a screen says of them, hears of them and does with them.
use serde_json::{Value, json};

use crate::screen::testing::{Opened, Options, file, open_screen};
use crate::screen::{Area, Cx, Result, Screen, TextEdit, Work, text_edit};
use crate::{TextEncoding, open_text};

struct Note {
    edit: TextEdit,
}

impl Screen for Note {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let file = cx.open_file(&file("media", ["note.txt"]).path).await?;
        let text = open_text(&file).read_as(TextEncoding::Windows1250);
        let edit = text_edit(&text);
        Ok(Self { edit })
    }

    fn view(&self, ui: &mut Area<Self>) {
        let edit = &self.edit;
        ui.button("Save").does(edit.save()).shortcut("save");
        ui.button("Store").does(edit.save_directly());
        ui.button("Save and look").on_press(Self::save);
        ui.key("note").text_edit("Note", edit);
        ui.text_place(edit);
        let flags = [
            edit.is_changed(),
            edit.is_saving(),
            edit.can_undo(),
            edit.can_redo(),
        ];
        ui.text(format!("{:?} {flags:?}", edit.state()));
        let (line_end, is_mixed) = (edit.line_end(), edit.has_mixed_line_ends());
        ui.text(format!("{:?} {line_end:?} {is_mixed}", edit.encoding()));
        let place = (edit.line(), edit.column(), edit.size());
        ui.text(format!("{place:?} {:?}", edit.problem()));
    }
}

impl Note {
    fn save(&mut self) -> Work<Self> {
        let edit = self.edit.clone();
        Self::work(async move |cx| {
            edit.save().await?;
            cx.focus("note").await
        })
    }
}

fn note() -> Opened<Note> {
    let path = file("media", ["note.txt"]).path;
    open_screen(Options::default().content(&path, "one\ntwo\n"))
}

#[track_caller]
fn says(screen: &Opened<Note>, text: &str) {
    let texts = screen.texts();
    assert!(texts.iter().any(|one| one == text), "{text} in {texts:#?}");
}

#[test]
fn it_names_the_file_and_the_encoding_and_its_place_has_the_same_number() {
    let screen = note();
    let element = screen.element("textEdit", "Note");
    let path = json!({ "rootId": "media", "segments": ["note.txt"] });
    assert_eq!(element["path"], path);
    assert_eq!(element["encoding"], "windows-1250");
    assert_eq!(
        (&element["key"], &element["view"]),
        (&json!("note"), &json!(1))
    );
}

#[test]
fn it_tells_how_the_text_is() {
    let mut screen = note();
    says(&screen, "None [false, false, false, false]");
    says(&screen, "None None false");
    let news = json!({
        "isChanged": true, "isSaving": true, "canUndo": true, "canRedo": true, "lineEnd": "crlf",
        "hasMixedLineEnds": true, "line": 2, "column": 4, "size": 9, "problem": "Full",
    });
    screen.see_edit("Note", news);
    says(&screen, "Some(Editing) [true, true, true, true]");
    says(&screen, "Some(TextEncoding::Utf8) Some(CrLf) true");
    says(&screen, "(Some(2), Some(4), Some(9)) Some(\"Full\")");
    screen.see_edit("Note", json!({ "state": "tooLarge" }));
    says(&screen, "Some(TooLarge) [false, false, false, false]");
    says(&screen, "(None, None, None) None");
}

#[test]
fn it_is_saved_by_a_button_its_keys_and_a_handler() {
    let mut screen = note();
    screen.press("Store");
    screen.shortcut("save");
    screen.press("Save and look");
    let acts: Vec<Value> = screen
        .calls()
        .iter()
        .filter(|call| call["name"] == "textView")
        .map(|call| call["act"].clone())
        .collect();
    let directly = json!({ "do": "save", "directly": true });
    assert_eq!(
        acts,
        [directly, json!({ "do": "save" }), json!({ "do": "save" })]
    );
}
