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
fn a_border_says_what_its_state_began_with() {
    // Kept, kept but nothing that a border can be, and never changed.
    for kept in [json!({ "width": 60 }), json!({ "width": 200 }), json!({})] {
        let mut books = opened(kept);
        assert_eq!(books.element("splitter", "Width")["beginning"], 25);
        for percent in [40.0, 70.0] {
            books.move_splitter("Width", percent);
            let border = books.element("splitter", "Width");
            assert_eq!([&border["value"], &border["beginning"]], [percent, 25.0]);
        }
    }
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

/// The keys of a map are numbers here.
#[derive(Default, Serialize, Deserialize)]
struct Pages(std::collections::BTreeMap<u32, State<f64>>);

/// What is around the states changes with what was kept.
#[derive(Serialize, Deserialize)]
struct Lists {
    widths: Vec<State<f64>>,
    order: Option<State<String>>,
    by_name: std::collections::BTreeMap<String, State<f64>>,
    pages: Pages,
    main: State<f64>,
}

impl Default for Lists {
    fn default() -> Self {
        Self {
            widths: vec![State::new(30.0)],
            order: None,
            by_name: [("a".to_owned(), State::new(40.0))].into(),
            pages: Pages([(1, State::new(60.0))].into()),
            main: State::new(50.0),
        }
    }
}

struct Panes(Lists);

impl Screen for Panes {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        Ok(Self(cx.remembered()))
    }

    fn remember(&self) -> impl Serialize {
        &self.0
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.row(|row| {
            row.column(|ui| {
                ui.text(format!("{} {}", self.0.main.get(), self.0.widths[0].get()));
            });
            row.splitter().label("Main").bind(&self.0.main);
            row.column(|ui| {
                ui.text(self.0.by_name["a"].get().to_string());
            });
            row.splitter().label("First").bind(&self.0.widths[0]);
            row.column(|ui| {
                ui.text("Right");
            });
            row.splitter().label("Named").bind(&self.0.by_name["a"]);
            row.column(|ui| {
                ui.text(self.0.pages.0[&1].get().to_string());
            });
            row.splitter().label("Page").bind(&self.0.pages.0[&1]);
            row.column(|ui| {
                ui.text("End");
            });
        });
    }
}

#[test]
fn a_state_knows_its_beginning_whatever_else_was_kept() {
    let kept = json!({
        "widths": [200, 20, 10],
        "order": "title",
        "by_name": { "a": 0, "b": 1 },
        "pages": { "1": 300, "2": 5 },
        "main": 200,
    });
    let panes = open_screen::<Panes>(Options::default().remembered(values(kept.clone())));
    assert!(panes.texts().contains(&"50 30".to_owned()));
    assert!(panes.texts().contains(&"40".to_owned()));
    assert!(panes.texts().contains(&"60".to_owned()));
    assert_eq!(panes.remembered(), values(kept));
}

/// A screen whose `fn remember` and `open` do not fit together.
struct Mistaken<const READS: bool, const ANSWERS: u8> {
    look: Look,
}

impl<const READS: bool, const ANSWERS: u8> Screen for Mistaken<READS, ANSWERS> {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let look = if READS {
            cx.remembered()
        } else {
            Look::default()
        };
        Ok(Self { look })
    }

    fn remember(&self) -> impl Serialize {
        match ANSWERS {
            0 => Value::Null,
            1 => json!(self.look.wrap),
            2 => json!([self.look.wrap]),
            _ => json!(self.look),
        }
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.checkbox("Wrap").bind(&self.look.wrap);
    }
}

fn mistaken<const READS: bool, const ANSWERS: u8>(fix: &str) {
    let kept = values(json!({ "width": 40 }));
    let options = Options::default().remembered(kept.clone());
    let mut screen = open_screen::<Mistaken<READS, ANSWERS>>(options);
    screen.enter("Wrap", true);
    screen.enter("Wrap", false);
    assert_eq!(screen.remembered(), kept);
    let log = screen.log();
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(log[0].contains(fix), "{log:?}");
}

#[test]
fn a_mistake_of_the_author_takes_nothing_from_the_user() {
    mistaken::<true, 0>("has no `fn remember`");
    mistaken::<true, 1>("a struct whose fields have names");
    mistaken::<true, 2>("a struct whose fields have names");
    mistaken::<false, 3>("Begin with `cx.remembered()`");
}

#[test]
fn a_state_is_written_as_it_is_everywhere_else() {
    struct Copies(Look);
    impl Screen for Copies {
        async fn open(cx: Cx<Self>) -> Result<Self> {
            Ok(Self(cx.remembered()))
        }
        fn remember(&self) -> impl Serialize {
            &self.0
        }
        fn view(&self, ui: &mut Area<Self>) {
            ui.select("Order", [("title", "Title")]).bind(&self.0.order);
            ui.button("Copy").on_press(|this| {
                let order = json!(this.0.order);
                Self::work(async move |cx| cx.kv().set("order", order).await)
            });
        }
    }
    let kept = values(json!({ "order": "year" }));
    let mut copies = open_screen::<Copies>(Options::default().remembered(kept.clone()));
    copies.press("Copy");
    assert_eq!(copies.kv("order"), Some("title".into()));
    assert_eq!(copies.remembered(), kept);
}

#[test]
fn a_saved_state_may_be_put_together_by_the_author() {
    #[derive(Default, Serialize, Deserialize)]
    struct Saved {
        order: State<String>,
    }
    struct Sorted(Saved);
    impl Screen for Sorted {
        async fn open(cx: Cx<Self>) -> Result<Self> {
            Ok(Self(cx.saved_state()))
        }
        fn saved_state(&self) -> impl Serialize {
            json!({ "order": self.0.order })
        }
        fn view(&self, ui: &mut Area<Self>) {
            ui.select("Order", [("title", "Title")]).bind(&self.0.order);
        }
    }
    // The list does not offer it yet.
    let saved = json!({ "order": "author" });
    let mut sorted = open_screen::<Sorted>(Options::default().state(Some(saved.clone())));
    sorted.pass(1000);
    assert_eq!(sorted.state(), Some(saved));
}

/// Keeps an open row for the tab, if one is open.
struct Rows {
    row: Option<State<String>>,
}

impl Screen for Rows {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let row: Option<State<String>> = cx.saved_state();
        // The row that was open is there no more.
        let row = row.filter(|row| row.get() != "gone");
        Ok(Self { row })
    }

    fn saved_state(&self) -> impl Serialize {
        &self.row
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.text("Rows");
        ui.button("Close").on_press(|this| this.row = None);
    }
}

/// Reads what was saved and has no `fn saved_state`.
struct Forgetful;

impl Screen for Forgetful {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let _: Option<String> = cx.saved_state();
        Ok(Self)
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.button("Close").on_press(|_| {});
    }
}

#[test]
fn a_saved_state_that_nobody_answers_stays() {
    let mut rows = open_screen::<Forgetful>(Options::default().state(Some(json!("find"))));
    rows.pass(1000);
    rows.press("Close");
    rows.pass(1000);
    assert_eq!(rows.state(), Some(json!("find")));
    let log = rows.log();
    assert_eq!(log.len(), 1, "{log:?}");
    assert!(log[0].contains("has no `fn saved_state`"), "{log:?}");
}

#[test]
fn a_saved_state_that_becomes_nothing_is_told() {
    let mut rows = open_screen::<Rows>(Options::default().state(Some(json!("find"))));
    rows.pass(1000);
    assert_eq!(rows.state(), Some(json!("find")));
    rows.press("Close");
    rows.pass(1000);
    assert_eq!(rows.state(), Some(Value::Null));
    assert_eq!(rows.log(), [""; 0]);
}

#[test]
fn a_screen_may_begin_with_nothing_though_something_was_saved() {
    let mut rows = open_screen::<Rows>(Options::default().state(Some(json!("gone"))));
    rows.pass(1000);
    assert_eq!(rows.log(), [""; 0]);
    assert_eq!(rows.state(), Some(Value::Null));
}
