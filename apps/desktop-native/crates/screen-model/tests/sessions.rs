//! `user-interface/`: after these updates and this input the session says these messages and shows these values, cursors
//! and buttons.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "tests end where something is wrong"
)]

mod support;

use std::collections::BTreeMap;

use fdash_contracts::{Json, ScreenMessage, Wire as _, WireText};
use fdash_screen_model::arrange::{
    Block, Shortcut, TableRoom, arranged, button_of_enter, button_of_shortcut, footer_parts,
    is_covered, numbered_cards,
};
use fdash_screen_model::{
    At, CellPlace, DraftValue, Id, ScreenSession, Shown, TableAround, TableHands, TypedAt,
    UserAction, value_of,
};
use support::{Look, after, assert_same, files, matches, number, object, press, texts, update};

#[derive(Default)]
struct Table {
    session: ScreenSession,
    hands: BTreeMap<WireText, TableHands>,
    room: TableRoom,
}

impl Table {
    /// Works with the hands of a table.
    fn hands<T>(
        &mut self,
        id: &WireText,
        with: impl FnOnce(&mut TableHands, &mut TableAround) -> T,
    ) -> T {
        let hands = self.hands.entry(id.clone());
        let hands = hands.or_insert_with(|| TableHands::new(id.clone()));
        let mut around = TableAround {
            shown: Shown::Open(&mut self.session),
            room: &self.room,
            is_fine: true,
        };
        with(hands, &mut around)
    }

    fn update(&mut self, step: &Json, what: &str) {
        let taken = self.session.update(update(step.get("update")));
        assert_eq!(taken.err(), step.at("wrong").map(Look::text), "{what}");
        let tables: Vec<_> = self.hands.keys().cloned().collect();
        for id in tables {
            self.hands(&id, TableHands::rows_changed);
        }
    }

    fn act(&mut self, user: &Json) {
        let id = || user.get("id").wire();
        let table = || user.get("table").wire();
        // A long text is written as a short one that comes several times.
        let times = |text: String| {
            let times = user.at("times").map_or(1, Look::whole);
            text.repeat(times.try_into().unwrap())
        };
        match user.get("do").text().as_str() {
            "repeat" => self.session.repeat(),
            "key" => {
                self.hands(&table(), |hands, around| {
                    hands.key(around, &press(user.get("press")), 10)
                });
            }
            "typeInCell" => {
                self.hands(&table(), |hands, _| {
                    hands.type_text(times(user.get("value").text()).into())
                });
            }
            "endEdit" => {
                let how = after(user.get("how"));
                self.hands(&table(), |hands, around| hands.end_edit(around, how));
            }
            "paste" => {
                let text = times(user.get("text").text());
                self.hands(&table(), |hands, around| hands.paste(around, &text));
            }
            "change" => {
                let at = user.at("at").map(|at| TypedAt {
                    from: at.get("from").whole().try_into().unwrap(),
                    caret: at.get("caret").whole().try_into().unwrap(),
                    is_undo: at.get("isUndo").is_true(),
                });
                self.session.change(&id(), value(user.get("value")), at);
            }
            "edit" => self
                .session
                .edit(cell(user.get("cell")), user.get("value").wire()),
            "act" => self.session.act(action(user.get("action"))),
            "cursorTo" => self.session.cursor_to(&table(), user.get("at").whole()),
            "showRows" => {
                let (first, end) = (user.get("first").whole(), user.get("end").whole());
                self.session.show_rows(&table(), first, end);
            }
            other => panic!("nobody does {other}"),
        }
    }
}

fn value(json: &Json) -> DraftValue {
    DraftValue::read(json.clone()).unwrap()
}

fn cell(json: &Json) -> CellPlace {
    CellPlace {
        table: json.get("table").wire(),
        row: json.get("row").wire(),
        column: json.get("column").wire(),
    }
}

/// The message in the case without its numbers.
fn action(json: &Json) -> UserAction {
    let mut fields: Vec<_> = json.fields();
    let nothing = Json::from(1);
    fields.extend([
        (WireText::from("n"), &nothing),
        (WireText::from("seen"), &nothing),
    ]);
    let fields = fields
        .into_iter()
        .map(|(name, value)| (name, value.clone()));
    match ScreenMessage::read(Json::Object(fields.collect())).unwrap() {
        ScreenMessage::Submit(one) => UserAction::Submit { id: one.id },
        ScreenMessage::Press(one) => UserAction::Press {
            id: one.id,
            action: one.row.zip(one.action),
        },
        ScreenMessage::Dismiss(one) => UserAction::Dismiss { id: one.id },
        ScreenMessage::Select(one) => UserAction::Select {
            id: one.id,
            row: one.row,
            to: one.to,
            is_selected: one.selected,
            is_only: one.only,
        },
        ScreenMessage::Collapse(one) => UserAction::Collapse {
            id: one.id,
            row: one.row,
            is_collapsed: one.collapsed,
        },
        ScreenMessage::Open(one) => UserAction::Open {
            id: one.id,
            row: one.row,
        },
        ScreenMessage::Sort(one) => UserAction::Sort {
            id: one.id,
            column: one.column,
            is_descending: one.descending,
        },
        ScreenMessage::Paste(one) => UserAction::Paste {
            id: one.id,
            row: one.row,
            columns: one.columns,
            lines: one.lines,
            is_for_selected: one.every_selected,
        },
        other => panic!("no action: {other:?}"),
    }
}

fn some(id: Option<Id>) -> Json {
    id.map_or(Json::Null, Json::from)
}

fn check_texts(step: &Json, session: &ScreenSession, what: &str) {
    let view = session.view();
    for (id, expected) in step.get("shows").fields() {
        let typed = view
            .drafts
            .get(&At::Field(id.clone()))
            .map(|one| one.value.clone());
        let own = || view.screen.elements.get(&id).and_then(value_of);
        assert_eq!(typed.or_else(own), Some(value(expected)), "{what}");
    }
    if let Some(expected) = step.at("problems") {
        let problems = view.drafts.iter().filter_map(|(at, draft)| {
            let problem = draft.problem.as_ref()?.to_json();
            Some((at.element().clone(), problem))
        });
        assert_same(&Json::Object(problems.collect()), expected, what);
    }
    if let Some(expected) = step.at("cells") {
        let expected: Vec<_> = expected
            .items()
            .iter()
            .map(|one| match one.items() {
                [place, text] => (At::Cell(cell(place)), value(text)),
                other => panic!("{other:?} is no cell"),
            })
            .collect();
        let now = view
            .drafts
            .iter()
            .map(|(at, draft)| (at.clone(), draft.value.clone()));
        assert_eq!(now.collect::<Vec<_>>(), expected, "{what}");
    }
    if let Some(expected) = step.at("notices") {
        let notices = view.notices.list().iter().map(|one| one.to_json());
        assert_same(&Json::List(notices.collect()), expected, what);
    }
}

fn check_tables(step: &Json, table: &mut Table, what: &str) {
    for (id, expected) in step.get("cursor").fields() {
        let cursor = &table.session.view().tables.get(&id).unwrap().cursor;
        #[expect(clippy::cast_precision_loss, reason = "the cases have small numbers")]
        let at = Json::Number(cursor.at as f64);
        let now = object([
            ("at", Some(at)),
            ("row", cursor.row.clone().map(Json::from)),
        ]);
        assert_same(&now, expected, what);
    }
    for (id, expected) in step.get("known").fields() {
        let rows = table.session.view().screen.rows.get(&id).unwrap();
        let expected: Vec<i64> = expected.items().iter().map(Look::whole).collect();
        let places: Vec<i64> = rows.keys().copied().collect();
        assert_eq!(
            places,
            (expected[0]..expected[1]).collect::<Vec<_>>(),
            "{what}"
        );
    }
    for (id, expected) in step.get("editor").fields() {
        let editor = table.hands(&id, |hands, around| match &around.shown {
            Shown::Open(session) => hands.editor(session.view()),
            Shown::Still(_) => None,
        });
        let now = editor.map_or(Json::Null, |editor| {
            object([
                ("row", Some(Json::from(editor.edit.row))),
                ("column", Some(number(editor.edit.column))),
                ("title", Some(Json::from(editor.edit.title))),
                ("before", Some(Json::from(editor.edit.before))),
                ("value", Some(Json::from(editor.edit.value))),
                ("selectsAll", Some(Json::Bool(editor.edit.selects_all))),
                ("index", Some(number(editor.edit.index.try_into().unwrap()))),
                ("problem", editor.problem.map(|problem| problem.to_json())),
            ])
        });
        assert!(
            matches(&now, expected),
            "{what}: {now:?} is not {expected:?}"
        );
    }
}

fn block_json(block: &Block) -> Json {
    match block {
        Block::One { id, fills } => object([
            ("kind", Some(Json::from("one"))),
            ("id", Some(Json::from(id.clone()))),
            ("fills", Some(Json::Bool(*fills))),
        ]),
        Block::Buttons(ids) => object([
            ("kind", Some(Json::from("buttons"))),
            ("ids", Some(texts(ids))),
        ]),
        Block::Fields(ids) => object([
            ("kind", Some(Json::from("fields"))),
            ("ids", Some(texts(ids))),
        ]),
    }
}

fn check_parts(step: &Json, session: &ScreenSession, what: &str) {
    let screen = &session.view().screen;
    let now = arranged(screen);
    if let Some(expected) = step.at("dialog") {
        assert_same(&some(now.dialog.clone()), expected, what);
    }
    if let Some(expected) = step.at("unasked") {
        let unasked: Vec<_> = session.view().unasked.iter().cloned().collect();
        assert_same(&texts(&unasked), expected, what);
    }
    if let Some(expected) = step.at("arranged") {
        let blocks = now.blocks.iter().map(block_json).collect();
        let now = object([
            ("blocks", Some(Json::List(blocks))),
            ("footer", now.footer.map(Json::from)),
            ("dialog", now.dialog.map(Json::from)),
            ("primary", now.primary.map(Json::from)),
        ]);
        assert!(
            matches(&now, expected) && matches(expected, &now),
            "{what}: {now:?}"
        );
    }
    for (id, button) in step.get("enter").fields() {
        assert_same(&some(button_of_enter(screen, &id)), button, what);
    }
    let width = |width: WireText| -> f64 { width.into_string().unwrap().parse().unwrap() };
    for (rem, covered) in step.get("covered").fields() {
        assert_eq!(
            Json::Bool(is_covered(screen, width(rem))),
            *covered,
            "{what}"
        );
    }
    for (rem, expected) in step.get("footer").fields() {
        let parts = footer_parts(screen, &expected.get("id").wire(), width(rem));
        assert_same(&texts(&parts.texts), expected.get("texts"), what);
        assert_same(&texts(&parts.buttons), expected.get("buttons"), what);
    }
    if let Some(expected) = step.at("numbered") {
        assert_same(&some(numbered_cards(screen)), expected, what);
    }
    for (shortcut, button) in step.get("shortcuts").fields() {
        let shortcut = Shortcut::from_text(&shortcut.to_string_lossy()).unwrap();
        assert_eq!(
            some(button_of_shortcut(screen, shortcut)),
            *button,
            "{what}"
        );
    }
}

#[test]
fn every_session_goes_as_written() {
    for (name, case) in files("user-interface") {
        let mut table = Table::default();
        for step in case.get("steps").items() {
            let what = format!("{name}: {}", step.get("what").text());
            if step.at("update").is_some() {
                table.update(step, &what);
            }
            if let Some(user) = step.at("user") {
                table.act(user);
            }
            let said = table.session.take_messages();
            if let Some(expected) = step.at("says") {
                let said = said.iter().map(|one| one.to_json());
                assert_same(&Json::List(said.collect()), expected, &what);
            }
            check_texts(step, &table.session, &what);
            check_tables(step, &mut table, &what);
            check_parts(step, &table.session, &what);
        }
    }
}
