//! What fdash keeps for a screen: how the user likes it, and what becomes of it when it does not fit any more.
use std::cell::Cell;
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::screen::testing::{Opened, Options, open_screen};
use crate::screen::{Area, Cx, Error, Result, Screen, State};

#[derive(Serialize, Deserialize)]
struct Look {
    wrap: State<bool>,
    order: State<String>,
    width: State<f64>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            wrap: State::default(),
            order: State::new("title".to_owned()),
            width: State::new(25.0),
        }
    }
}

struct Books {
    /// The list comes later than the first drawing.
    has_authors: bool,
    look: Look,
    query: State<String>,
}

impl Screen for Books {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        cx.focus("find").await?;
        Ok(Self {
            has_authors: false,
            look: cx.remembered(),
            query: State::default(),
        })
    }

    fn remember(&self) -> impl Serialize {
        &self.look
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.text(format!(
            "By {} at {}",
            self.look.order.get(),
            self.look.width.get()
        ));
        ui.key("find").text_field("Find").bind(&self.query);
        ui.checkbox("Wrap").bind(&self.look.wrap);
        let authors = self.has_authors.then_some(("author", "Author"));
        let orders = [("title", "Title"), ("year", "Year")];
        ui.select("Order", orders.into_iter().chain(authors))
            .bind(&self.look.order);
        ui.button("Load").on_press(|books| books.has_authors = true);
        ui.row(|row| {
            row.column(|ui| {
                ui.text("Left");
            });
            row.splitter().label("Width").bind(&self.look.width);
            row.column(|ui| {
                ui.text("Right");
            });
        });
    }
}

fn values(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap()
}

fn opened(remembered: Value) -> Opened<Books> {
    open_screen(Options::default().remembered(values(remembered)))
}

#[test]
fn is_there_again_and_told_with_what_changed_it() {
    let mut books = opened(json!({ "wrap": true, "order": "year" }));
    assert!(books.texts().contains(&"By year at 25".to_owned()));
    books.move_splitter("Width", 40.0);
    let updates = books.updates();
    let call = updates
        .iter()
        .filter_map(|update| update.get("calls"))
        .filter_map(Value::as_array)
        .flatten()
        .find(|call| call["name"] == "remember")
        .unwrap();
    assert_eq!(call["values"], json!({ "width": 40 }));
    assert_eq!(call["names"], json!(["order", "width", "wrap"]));
    let again = open_screen::<Books>(Options::default().remembered(books.remembered()));
    assert!(again.texts().contains(&"By year at 40".to_owned()));
}

#[test]
fn begins_as_the_author_has_it_where_an_element_cannot_show_it() {
    let mut books = opened(json!({ "wrap": true, "order": "author", "width": 200 }));
    // Also in what stands before the element.
    assert!(books.texts().contains(&"By title at 25".to_owned()));
    // Nobody changed it, so fdash keeps it, also when something else changes.
    books.enter("Wrap", false);
    let now = json!({ "wrap": false, "order": "author", "width": 200 });
    assert_eq!(books.remembered(), values(now));
}

#[test]
fn a_choice_that_comes_late_is_taken_again() {
    let mut books = opened(json!({ "order": "author" }));
    assert!(books.texts().contains(&"By title at 25".to_owned()));
    books.press("Load");
    assert!(books.texts().contains(&"By author at 25".to_owned()));
    let kept = values(json!({ "order": "author" }));
    assert_eq!(books.remembered(), kept);
}

#[test]
fn what_the_user_chooses_meanwhile_counts() {
    let mut books = opened(json!({ "order": "author" }));
    books.enter("Order", "year");
    books.press("Load");
    assert!(books.texts().contains(&"By year at 25".to_owned()));
    let kept = values(json!({ "order": "year" }));
    assert_eq!(books.remembered(), kept);
}

#[test]
fn a_name_that_the_screen_has_no_more_goes_with_the_next_change() {
    let mut books = opened(json!({ "old": "x" }));
    assert!(books.remembered().contains_key("old"));
    books.enter("Wrap", true);
    assert_eq!(books.remembered(), values(json!({ "wrap": true })));
}

#[test]
fn a_refusal_is_told_to_the_user_and_goes_again_with_the_next_change() {
    let is_full = Rc::new(Cell::new(true));
    let is_refused = Rc::clone(&is_full);
    let refuse = move |call: &Value| {
        let is_it = call["name"] == "remember" && is_refused.get();
        is_it.then(|| Err(Error::new("There is no room")))
    };
    let mut books = open_screen::<Books>(Options::default().on_call(refuse));
    books.enter("Wrap", true);
    assert_eq!(books.element("banner", "")["text"], "There is no room");
    assert_eq!(books.remembered(), Map::new());
    is_full.set(false);
    books.move_splitter("Width", 40.0);
    let now = json!({ "wrap": true, "width": 40 });
    assert_eq!(books.remembered(), values(now));
    assert!(!books.texts().contains(&"There is no room".to_owned()));
}

#[test]
fn the_focus_that_open_gives_goes_out_with_the_first_drawing() {
    let books = opened(json!({}));
    let first = books.updates().remove(0);
    assert_eq!(first["version"], 1);
    assert!(first["elements"].is_array());
    let focus = json!([{ "name": "focus", "field": "find", "id": 1 }]);
    assert_eq!(first["calls"], focus);
    assert_eq!(books.log(), [""; 0]);
}
