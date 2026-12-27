//! What a user does in a described screen of a plugin, against a core in memory.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests end where their own setup is wrong"
)]

mod support;

use fdash_app_model::screen::{DraftValue, Id};
use fdash_app_model::view::ActionView;
use fdash_app_model::{App, Event, ScreenAct, Spot};
use fdash_contracts::{Contract as _, WsServerMessage};
use fdash_json::Json;
use support::core::Desk;
use support::core::plugins::{said, session_of, task};

/// A select, a table whose rows have actions, a field, and a button that asks first.
const FILMS: &str = r#"{"version":1,"answers":0,"whole":true,"elements":[
  {"type":"screen","id":"root","children":["kind","films","name","clean"]},
  {"type":"select","id":"kind","label":"Kind","value":"all",
   "options":[{"key":"all","label":"All"},{"key":"new","label":"New"}]},
  {"type":"table","id":"films","label":"Films","rowCount":3,"selection":"rows","menu":["rename"],
   "columns":[{"key":"title","title":"Title","editable":true},{"key":"year","title":"Year"}]},
  {"type":"textField","id":"name","label":"Stars","value":"","kind":"number","max":5},
  {"type":"button","id":"clean","label":"Clean","name":"Clean the shelf","style":"danger",
   "confirm":"Everything goes. Continue?"},
  {"type":"button","id":"rename","label":"Rename","disabled":true}],
  "rows":[{"table":"films","from":0,"rows":[
    {"key":"a","cells":["Film a","1986"],"selected":false,
     "actions":[{"id":"open","label":"Open"},{"id":"drop","label":"Drop","confirm":"Really?","style":"danger"}]},
    {"key":"b","cells":["Film b","1987"],"selected":false},
    {"key":"c","cells":["Film c","1988"],"selected":false}]}]}"#;

fn tell(desk: &mut Desk, update: &str) {
    let session = session_of(&desk.plugins.asks).unwrap();
    let json = format!(
        r#"{{"type":"screen.changed","version":1,"seq":1,"payload":{{"session":"{session}","update":{update}}}}}"#
    );
    core_says(desk, &json);
}

fn core_says(desk: &mut Desk, json: &str) {
    let message = WsServerMessage::parse(Json::parse(json).unwrap());
    let message = message.unwrap_or_else(|issues| panic!("{issues:?} in {json}"));
    desk.send(Event::Core(Box::new(message)));
}

/// The screen is open in the right panel, with its first drawing.
fn films() -> Desk {
    let mut desk = Desk::new(None);
    desk.keys(&["ArrowDown", "Enter"]);
    desk.send(Event::Run("plugin:shelf.open".to_owned()));
    tell(&mut desk, FILMS);
    desk
}

fn act(desk: &mut Desk, act: ScreenAct) {
    let side = desk.app.active_side();
    desk.send(Event::Screen { side, act });
}

fn at(id: &str) -> ScreenAct {
    ScreenAct::Focus(Spot::Part(Id::from(id)))
}

/// What was said to the plugin since this was asked last.
fn news(desk: &mut Desk) -> Vec<String> {
    desk.wait(1000);
    let news = said(&desk.plugins.asks);
    let last = session_of(&desk.plugins.asks);
    desk.plugins.asks.retain(|ask| {
        session_of(std::slice::from_ref(ask)) == last && said(std::slice::from_ref(ask)).is_empty()
    });
    news
}

/// The items of the open menu; those that cannot be chosen in brackets, the chosen one with a star.
fn menu(app: &App) -> Vec<String> {
    let items = app.menu().map(|menu| menu.items).unwrap_or_default();
    let text = |item: ActionView| match (item.is_enabled, item.is_checked) {
        (false, _) => format!("({})", item.text),
        (true, Some(true)) => format!("{}*", item.text),
        (true, _) => item.text,
    };
    items.into_iter().map(text).collect()
}

#[test]
fn the_focus_begins_in_the_table_and_goes_through_the_screen() {
    let mut desk = films();
    let side = desk.app.active_side();
    let mut seen = Vec::new();
    for _ in 0..3 {
        let screen = desk.app.screen(side).unwrap();
        let names = ["kind", "films", "name", "clean"];
        let spot = |name: &&&str| screen.has_focus(&Spot::Part(Id::from(**name)));
        seen.push(names.iter().find(spot).copied().unwrap_or("none"));
        desk.keys(&["Tab"]);
    }
    // Tab leaves the last one for the other panel.
    assert_eq!(seen, ["films", "name", "clean"]);
    assert_ne!(desk.app.active_side(), side);
}

#[test]
fn a_button_that_asks_is_pressed_after_the_answer() {
    let mut desk = films();
    act(&mut desk, at("clean"));
    desk.keys(&["Enter"]);
    let dialog = desk.app.dialog().unwrap();
    assert_eq!(dialog.title, "Clean the shelf");
    assert_eq!(dialog.lines[0], "Everything goes. Continue?");
    assert!(dialog.lines[1].contains("Shelf"));
    desk.keys(&["Escape"]);
    assert_eq!(desk.app.dialog(), None);
    assert_eq!(news(&mut desk), Vec::<String>::new());

    desk.keys(&["Enter"]);
    desk.keys(&["Enter"]);
    assert_eq!(desk.app.dialog(), None);
    let news = news(&mut desk);
    assert_eq!(news.len(), 1, "{news:?}");
    assert!(news[0].contains(r#""type":"press""#) && news[0].contains(r#""id":"clean""#));
}

#[test]
fn a_row_has_a_menu_of_its_own_actions_and_those_for_the_selected_ones() {
    let mut desk = films();
    desk.keys(&["Shift+F10"]);
    assert_eq!(menu(&desk.app), ["Open", "Drop", "(Rename)"]);
    desk.keys(&["ArrowDown", "Enter"]);
    assert_eq!(desk.app.dialog().unwrap().lines[0], "Really?");
    desk.keys(&["Enter"]);
    let news = news(&mut desk);
    // The cursor shows its row, as the menu covers the place of the pointer.
    assert_eq!(news.len(), 2, "{news:?}");
    assert!(news[1].contains(r#""row":"a""#) && news[1].contains(r#""action":"drop""#));

    // The one below has only what is for the selected rows, and nothing of it can be done now.
    let table = Id::from("films");
    act(&mut desk, ScreenAct::Menu { id: table, at: 1 });
    assert!(desk.app.menu().is_none());
}

#[test]
fn a_select_opens_a_menu_with_its_options() {
    let mut desk = films();
    act(&mut desk, at("kind"));
    desk.keys(&["Enter"]);
    assert_eq!(menu(&desk.app), ["All*", "New"]);
    desk.keys(&["ArrowDown", "Enter"]);
    assert!(desk.app.menu().is_none());
    let value = |desk: &Desk| {
        let screen = desk.app.screen(desk.app.active_side()).unwrap();
        screen.value(&Id::from("kind"))
    };
    assert_eq!(value(&desk), Some(DraftValue::Text("new".into())));
    let first = news(&mut desk);
    assert!(first[0].contains(r#""type":"change""#) && first[0].contains(r#""value":"new""#));

    // Arrows choose without the menu.
    desk.keys(&["ArrowUp"]);
    assert_eq!(value(&desk), Some(DraftValue::Text("all".into())));
}

#[test]
fn a_field_says_why_its_text_is_not_taken() {
    let mut desk = films();
    act(&mut desk, at("name"));
    desk.type_text("6");
    let screen = desk.app.screen(desk.app.active_side()).unwrap();
    let problem = desk.app.field_problem(screen, &Id::from("name"));
    assert!(problem.is_some_and(|problem| problem.contains('5')));
}

/// The screen starts a task, which ends with a plan.
fn plan_comes(desk: &mut Desk, call: u64) {
    let version = call + 1;
    let update = format!(
        r#"{{"version":{version},"answers":0,"calls":[{{"name":"startTask","id":{call},"taskId":"tidy","input":{{}}}}]}}"#
    );
    tell(desk, &update);
    let job = task("succeeded", r#"{"planId":"p1"}"#).replace("\"desk\"", "\"shelf\"");
    core_says(
        desk,
        &format!(r#"{{"type":"job.updated","version":7,"seq":1,"payload":{{"job":{job}}}}}"#),
    );
}

#[test]
fn a_screen_hears_what_becomes_of_a_plan() {
    let mut desk = films();
    let states = |news: Vec<String>| -> Vec<String> {
        let plans = news
            .into_iter()
            .filter(|one| one.contains(r#""type":"plan""#));
        let state = |one: String| one.split(r#""state":""#).nth(1).unwrap()[..5].to_owned();
        plans.map(state).collect()
    };
    plan_comes(&mut desk, 1);
    assert_eq!(desk.app.dialog().unwrap().title, "Plan: Tidy");
    desk.keys(&["Escape"]);
    let first = news(&mut desk);
    assert_eq!(states(first), ["shown", "close"]);

    plan_comes(&mut desk, 2);
    desk.keys(&["ArrowRight", "Enter"]);
    let second = news(&mut desk);
    assert_eq!(states(second), ["shown", "start"]);

    // Its user is elsewhere.
    desk.keys(&["Tab", "Tab", "Tab"]);
    plan_comes(&mut desk, 3);
    let third = news(&mut desk);
    assert_eq!(states(third), ["waiti"]);
}

#[test]
fn details_over_the_rest_take_the_focus_and_give_it_back() {
    let mut desk = films();
    let split = |version: u64, is_open: bool| {
        let open = if is_open { r#""open":true,"# } else { "" };
        format!(
            r#"{{"version":{version},"answers":0,"whole":true,"elements":[
              {{"type":"screen","id":"root","children":["split"]}},
              {{"type":"split","id":"split","main":["name","more"],
                "details":{{"record":"a","title":"Film a",{open}"children":["year"]}}}},
              {{"type":"textField","id":"name","label":"Name","value":""}},
              {{"type":"button","id":"more","label":"More"}},
              {{"type":"textField","id":"year","label":"Year","value":""}}]}}"#
        )
    };
    act(&mut desk, ScreenAct::Width(30.0));
    tell(&mut desk, &split(2, false));
    act(&mut desk, at("more"));
    let has = |desk: &Desk, spot: Spot| {
        let screen = desk.app.screen(desk.app.active_side()).unwrap();
        screen.has_focus(&spot)
    };
    tell(&mut desk, &split(3, true));
    assert!(has(&desk, Spot::Leave(Id::from("split"))));
    desk.keys(&["Tab"]);
    assert!(has(&desk, Spot::Part(Id::from("year"))));
    desk.keys(&["Escape"]);
    let news = news(&mut desk);
    assert!(news[0].contains(r#""type":"dismiss""#), "{news:?}");
    tell(&mut desk, &split(4, false));
    assert!(has(&desk, Spot::Part(Id::from("more"))));
}
