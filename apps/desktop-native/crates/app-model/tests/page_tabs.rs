//! The pages of plugins in tabs, against a core in memory. The tests play the browser and the page in it.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests end where their own setup is wrong"
)]

mod support;

use fdash_app_model::image::Extent;
use fdash_app_model::page::PAGE_API;
use fdash_app_model::view::{BodyView, PageView};
use fdash_app_model::{CoreCall, Event, PageAct, PluginAsk, Side};
use fdash_contracts::{Contract as _, JobDto};
use fdash_json::Json;
use support::core::plugins::{plan_outcome, task};
use support::core::{Desk, job};
use support::{Vector, shared};

const TOKEN: &str = "abcdefghijklmnopqrstuvwx";

fn desk() -> Desk {
    let mut desk = Desk::new(None);
    let names = [
        "a.pdf", "b.pdf", "cat.gif", "dog.jpg", "note.txt", "old.txt",
    ];
    let names = names.map(str::to_owned).to_vec();
    desk.folders.insert("/work".to_owned(), names);
    desk.keys(&["ArrowDown", "Enter"]);
    desk
}

fn view(desk: &mut Desk, name: &str) {
    let side = desk.app.active_side();
    let rows = desk.app.rows(side, 0..20);
    let at = rows.iter().position(|row| row.text == name).unwrap();
    desk.keys(&["Home"]);
    desk.keys(&vec!["ArrowDown"; at]);
    desk.keys(&["F3"]);
}

fn act(desk: &mut Desk, page: u64, act: PageAct) {
    desk.send(Event::Page { page, act });
}

fn made(desk: &mut Desk, page: u64) {
    let size = Extent::new(800.0, 600.0);
    let act_made = PageAct::Made {
        token: TOKEN.to_owned(),
        size,
        pixel_ratio: 1.0,
    };
    act(desk, page, act_made);
}

fn say(desk: &mut Desk, page: u64, message: &str) {
    act(desk, page, PageAct::Said(message.to_owned()));
}

/// The browser gives the focus as the app wished.
fn focus(desk: &mut Desk) {
    if let Some(page) = desk.focused {
        act(desk, page, PageAct::FocusCame);
    }
}

fn start(desk: &mut Desk, page: u64) {
    made(desk, page);
    say(desk, page, r#"{"type":"ready","protocolVersion":2}"#);
    focus(desk);
}

/// Sends a call and answers what came back.
fn call(desk: &mut Desk, page: u64, method: &str, params: &str) -> Vector {
    desk.posts.clear();
    let call = format!(
        r#"{{"type":"rpc.call","token":"{TOKEN}","id":7,"method":"{method}","params":{params}}}"#
    );
    say(desk, page, &call);
    answer(desk)
}

fn answer(desk: &Desk) -> Vector {
    let posts = desk.posts.iter().map(|(_, message)| shared(message));
    let mut answers = posts.filter(|message| message.get("id").number() == Some(7.0));
    answers.next().unwrap_or(Vector(Json::Null))
}

fn kinds(desk: &Desk) -> Vec<String> {
    let posts = desk.posts.iter();
    posts
        .map(|(_, message)| shared(message).get("type").text().unwrap())
        .collect()
}

fn shown(desk: &Desk) -> PageView {
    let pages = desk.app.pages();
    let mut shown = pages.into_iter().filter(|page| page.side.is_some());
    shown.next().unwrap()
}

fn problem(desk: &Desk) -> Option<(String, String)> {
    match desk.app.body(Side::Right) {
        BodyView::Page { problem, .. } => problem,
        other => panic!("a page, not {other:?}"),
    }
}

fn path(name: &str) -> String {
    format!(r#"{{"rootId":"work","segments":["{name}"]}}"#)
}

fn opened(name: &str) -> (Desk, u64) {
    let mut desk = desk();
    view(&mut desk, name);
    let page = shown(&desk).id;
    start(&mut desk, page);
    (desk, page)
}

/// The desk's own page, in the right panel.
fn own() -> (Desk, u64) {
    let mut desk = desk();
    desk.send(Event::AppMenu);
    let menu = desk.app.menu().unwrap();
    let is_it = |item: &fdash_app_model::view::ActionView| item.text == "Open the desk";
    let at = menu.items.iter().position(is_it).unwrap();
    desk.send(Event::MenuPressed(at));
    let page = shown(&desk).id;
    start(&mut desk, page);
    (desk, page)
}

fn told(desk: &mut Desk, job: &str) {
    let job = JobDto::parse(Json::parse(job).unwrap()).unwrap();
    let message =
        fdash_contracts::WsServerMessage::JobUpdated(fdash_contracts::WsServerMessageJobUpdated {
            seq: 1,
            payload: fdash_contracts::WsServerMessageJobUpdatedPayload { job },
        });
    desk.send(Event::Core(Box::new(message)));
}

#[test]
fn a_pdf_opens_in_the_page_of_its_viewer() {
    let mut desk = desk();
    desk.send(Event::PageLook(vec![(
        "--fd-fg".to_owned(),
        "#111".to_owned(),
    )]));
    view(&mut desk, "a.pdf");
    let page = shown(&desk);
    assert_eq!(page.side, Some(Side::Right));
    assert_eq!(page.label, "a.pdf, PDF viewer");
    let address =
        format!("{PAGE_API}/plugins/pdf-viewer/1.2.0/assets/dist/ui/index.html#--fd-fg=%23111");
    assert_eq!(page.address, address);
    assert_eq!((problem(&desk), desk.focused), (None, None));
    made(&mut desk, page.id);
    assert!(desk.posts.is_empty(), "nothing before the page is ready");
    say(
        &mut desk,
        page.id,
        r#"{"type":"ready","protocolVersion":2}"#,
    );
    let init = shared(&desk.posts[0].1);
    assert_eq!(init.get("type").text().unwrap(), "init");
    assert_eq!(init.get("token").text().unwrap(), TOKEN);
    assert_eq!(init.get("file").get("displayName").text().unwrap(), "a.pdf");
    let url = init.get("fileUrl").get("url").text().unwrap();
    assert_eq!(url, format!("{PAGE_API}/fs/cap?token=abc.def"));
    assert_eq!(desk.focused, Some(page.id));
    focus(&mut desk);
    assert_eq!(kinds(&desk).last().unwrap(), "focus.enter");
}

#[test]
fn images_the_core_cannot_shrink_are_shown_by_the_page() {
    let mut desk = desk();
    view(&mut desk, "cat.gif");
    assert_eq!(shown(&desk).label, "cat.gif, Image viewer");
    desk.keys(&["Escape"]);
    assert!(desk.app.pages().is_empty());
    view(&mut desk, "dog.jpg");
    assert!(desk.app.pages().is_empty());
    assert!(matches!(desk.app.body(Side::Right), BodyView::Image(_)));
}

#[test]
fn keys_of_the_app_come_back_from_the_page() {
    let (mut desk, page) = opened("a.pdf");
    let key = |code: &str| {
        format!(
            r#"{{"type":"key","token":"{TOKEN}","code":"{code}","ctrl":false,"alt":false,"shift":false,"meta":false}}"#
        )
    };
    say(&mut desk, page, &key("Tab"));
    assert_eq!((desk.app.active_side(), desk.focused), (Side::Left, None));
    act(&mut desk, page, PageAct::FocusWent);
    desk.keys(&["Tab"]);
    assert_eq!(desk.focused, Some(page));
    focus(&mut desk);
    say(&mut desk, page, &key("KeyQ"));
    assert_eq!(desk.app.pages().len(), 1);
    say(&mut desk, page, &key("Escape"));
    assert!(desk.app.pages().is_empty());
    assert_eq!((desk.app.active_side(), desk.focused), (Side::Left, None));
}

#[test]
fn a_dialog_and_a_menu_take_the_focus_and_give_it_back() {
    let (mut desk, page) = opened("a.pdf");
    desk.send(Event::AppMenu);
    assert_eq!(desk.focused, None);
    act(&mut desk, page, PageAct::FocusWent);
    desk.keys(&["Escape"]);
    assert_eq!(desk.focused, Some(page));
    focus(&mut desk);
    desk.send(Event::Run("app.about".to_owned()));
    assert_eq!(desk.focused, None);
    // A press in the page beside the dialog does not take it.
    act(&mut desk, page, PageAct::FocusCame);
    assert!(desk.app.dialog().is_some());
    assert_eq!(desk.focused, None);
}

#[test]
fn a_page_that_does_not_start_offers_to_try_again() {
    let mut desk = desk();
    view(&mut desk, "a.pdf");
    let page = shown(&desk).id;
    made(&mut desk, page);
    desk.wait(14_000);
    assert_eq!(problem(&desk), None);
    desk.wait(2000);
    assert_eq!(problem(&desk).unwrap().1, "Retry");
    desk.keys(&["Enter"]);
    let again = shown(&desk).id;
    assert_ne!(again, page);
    assert_eq!(problem(&desk), None);
    start(&mut desk, again);
    assert_eq!(desk.focused, Some(again));
    act(&mut desk, again, PageAct::Failed("ended".to_owned()));
    assert!(problem(&desk).is_some());
    assert_eq!(desk.focused, None);
}

#[test]
fn a_page_that_starts_late_is_taken_all_the_same() {
    let mut desk = desk();
    view(&mut desk, "a.pdf");
    let page = shown(&desk).id;
    made(&mut desk, page);
    desk.wait(20_000);
    assert!(problem(&desk).is_some());
    say(&mut desk, page, r#"{"type":"ready","protocolVersion":2}"#);
    assert_eq!((problem(&desk), kinds(&desk)[0].as_str()), (None, "init"));
}

#[test]
fn a_viewer_opens_again_where_the_user_was() {
    let (mut desk, page) = opened("a.pdf");
    let params = format!(r#"{{"path":{},"state":{{"page":3}}}}"#, path("a.pdf"));
    assert!(
        call(&mut desk, page, "state.save", &params)
            .get("result")
            .is_null()
    );
    // Another file, then what was still under way for the one before.
    let params = format!(r#"{{"path":{}}}"#, path("b.pdf"));
    call(&mut desk, page, "viewer.showing", &params);
    assert_eq!(shown(&desk).id, page, "the page stays");
    assert_eq!(shown(&desk).label, "b.pdf, PDF viewer");
    let cursor = desk.app.rows(Side::Left, 0..20);
    let cursor = cursor.into_iter().find(|row| row.is_cursor).unwrap();
    assert_eq!(cursor.text, "b.pdf");
    let late = format!(r#"{{"path":{},"state":{{"page":4}}}}"#, path("a.pdf"));
    call(&mut desk, page, "state.save", &late);
    let now = format!(r#"{{"path":{},"state":{{"page":5}}}}"#, path("b.pdf"));
    call(&mut desk, page, "state.save", &now);
    let mut again = Desk::with(desk.session, desk.folders, desk.contents);
    let page = shown(&again).id;
    start(&mut again, page);
    let init = shared(&again.posts[0].1);
    assert_eq!(init.get("file").get("displayName").text().unwrap(), "b.pdf");
    assert_eq!(init.get("state").get("page").number(), Some(5.0));
}

#[test]
fn hidden_pages_are_ended_but_for_the_last_one() {
    let (mut desk, first) = opened("a.pdf");
    for name in ["b.pdf", "cat.gif"] {
        desk.keys(&["Tab"]);
        desk.send(Event::PanelPressed(Side::Left));
        view(&mut desk, name);
        let page = shown(&desk).id;
        start(&mut desk, page);
    }
    let pages = desk.app.pages();
    assert_eq!(pages.len(), 2);
    assert!(pages.iter().all(|page| page.id != first));
    let told = desk.posts.iter().rev();
    let mut told =
        told.filter(|(page, message)| *page == pages[0].id && message.contains("context.changed"));
    let context = shared(&told.next().unwrap().1);
    assert_eq!(context.get("shown").0, Json::Bool(false));
}

#[test]
fn a_page_of_its_own_keeps_its_state_and_not_its_files() {
    let (mut desk, page) = own();
    assert!(
        shown(&desk)
            .address
            .contains("/desk/0.1.0/assets/tab/a%20b.html")
    );
    let init = shared(&desk.posts[0].1);
    assert_eq!(init.get("slot").text().unwrap(), "tab");
    let files = init.get("files").items();
    assert_eq!(files[0].get("displayName").text().unwrap(), "a.pdf");
    assert_eq!(files[0].get("kind").text().unwrap(), "file");
    // Escape is the page's own key.
    let keys = init.get("appKeys").items();
    assert!(
        !keys
            .iter()
            .any(|key| key.text().as_deref() == Some("Escape"))
    );
    call(
        &mut desk,
        page,
        "state.save",
        r#"{"state":{"session":"s1"}}"#,
    );
    act(&mut desk, page, PageAct::Retry);
    let page = shown(&desk).id;
    desk.posts.clear();
    start(&mut desk, page);
    let init = shared(&desk.posts[0].1);
    assert_eq!(init.get("state").get("session").text().unwrap(), "s1");
    assert!(init.get("files").is_null());
    let again = Desk::with(desk.session, desk.folders, desk.contents);
    assert_eq!(shown(&again).label, "Desk");
}

#[test]
fn a_page_gives_the_focus_back_and_gets_it_again() {
    let (mut desk, page) = own();
    let leaves = format!(r#"{{"type":"focus.leave","token":"{TOKEN}","direction":"forward"}}"#);
    say(&mut desk, page, &leaves);
    assert_eq!(desk.focused, None);
    act(&mut desk, page, PageAct::FocusWent);
    desk.keys(&["Tab"]);
    assert_eq!(desk.focused, Some(page));
}

#[test]
fn settings_are_saved_again_when_another_window_was_faster() {
    let (mut desk, page) = own();
    let settings = call(&mut desk, page, "settings.get", "{}");
    assert_eq!(settings.get("result").get("size").number(), Some(10.0));
    desk.plugins.is_changed_meanwhile = true;
    let saved = call(&mut desk, page, "settings.set", r#"{"values":{"size":20}}"#);
    assert_eq!(saved.get("result").get("size").number(), Some(20.0));
    let refused = call(&mut desk, page, "settings.set", r#"{"values":{"other":1}}"#);
    let code = refused.get("error").get("code").text();
    assert_eq!(code.unwrap(), "VALIDATION_ERROR");
}

#[test]
fn a_failure_of_the_core_reaches_the_page() {
    let (mut desk, page) = own();
    let answer = call(&mut desk, page, "kv.get", r#"{"key":"a"}"#);
    assert_eq!(answer.get("error").get("code").text().unwrap(), "NOT_FOUND");
}

#[test]
fn a_command_runs_only_while_the_user_is_in_the_page() {
    let (mut desk, page) = own();
    desk.plugins.outcome = r#"{"type":"message","level":"info","text":"Done"}"#.to_owned();
    call(
        &mut desk,
        page,
        "invokeCommand",
        r#"{"commandId":"desk.run"}"#,
    );
    assert_eq!(desk.app.message().unwrap().text, "Done");
    desk.send(Event::PanelPressed(Side::Left));
    act(&mut desk, page, PageAct::FocusWent);
    let refused = call(
        &mut desk,
        page,
        "invokeCommand",
        r#"{"commandId":"desk.run"}"#,
    );
    assert_eq!(refused.get("error").get("code").text().unwrap(), "CONFLICT");
}

#[test]
fn a_command_opens_another_page_beside() {
    let (mut desk, page) = own();
    let answer = call(
        &mut desk,
        page,
        "invokeCommand",
        r#"{"commandId":"desk.open"}"#,
    );
    assert!(answer.get("error").is_null());
    assert_eq!(desk.app.tabs(Side::Left).len(), 2);
    assert_eq!(desk.app.active_side(), Side::Left);
}

#[test]
fn a_proposed_plan_waits_for_the_user() {
    let (mut desk, page) = own();
    desk.plugins.outcome = plan_outcome();
    call(
        &mut desk,
        page,
        "invokeCommand",
        r#"{"commandId":"desk.run"}"#,
    );
    let dialog = desk.app.dialog().unwrap();
    assert_eq!(dialog.title, "Plan: Tidy");
    assert_eq!(dialog.items, ["Delete /work/old.txt"]);
    desk.keys(&["Escape"]);
    assert!(desk.app.dialog().is_none());
    let asks = desk.plugins.take_asks();
    assert!(asks.contains(&PluginAsk::DiscardPlan("p1".to_owned())));
}

#[test]
fn the_plan_of_a_task_opens_in_its_page_and_runs_once_confirmed() {
    let (mut desk, page) = own();
    let started = call(
        &mut desk,
        page,
        "task.start",
        r#"{"taskId":"tidy","input":{}}"#,
    );
    assert_eq!(started.get("result").get("jobId").text().unwrap(), "t1");
    assert!(kinds(&desk).contains(&"job.changed".to_owned()));
    told(&mut desk, &task("succeeded", r#"{"planId":"p1"}"#));
    assert_eq!(desk.app.dialog().unwrap().title, "Plan: Tidy");
    // Enter would press Cancel: nothing pressed at that moment was meant for the plan.
    desk.keys(&["ArrowRight", "Enter"]);
    let plan = "p1".to_owned();
    assert!(desk.calls.contains(&CoreCall::Submit { plan }));
    assert!(desk.app.dialog().is_none());
    let jobs = desk.app.job_bar(desk.now);
    assert!(jobs.iter().all(|job| job.id != "t1"), "the task is over");
}

#[test]
fn the_plan_of_a_task_waits_on_its_tile_when_the_user_left() {
    let (mut desk, page) = own();
    call(
        &mut desk,
        page,
        "task.start",
        r#"{"taskId":"tidy","input":{}}"#,
    );
    desk.send(Event::PanelPressed(Side::Left));
    act(&mut desk, page, PageAct::FocusWent);
    told(&mut desk, &task("succeeded", r#"{"planId":"p1"}"#));
    assert!(desk.app.dialog().is_none());
    let tiles = desk.app.job_bar(desk.now + 60_000);
    assert_eq!(tiles[0].lead, Some("job.reviewPlan"));
    let command = "job.reviewPlan".to_owned();
    let job = "t1".to_owned();
    desk.send(Event::RunJob { command, job });
    assert_eq!(desk.app.dialog().unwrap().title, "Plan: Tidy");
}

#[test]
fn a_task_that_leaves_nothing_leaves_the_jobs() {
    let (mut desk, page) = own();
    call(
        &mut desk,
        page,
        "task.start",
        r#"{"taskId":"tidy","input":{}}"#,
    );
    assert_eq!(desk.app.job_bar(desk.now).len(), 1);
    told(&mut desk, &task("succeeded", "{}"));
    told(&mut desk, &job("j9", "running", ""));
    let ids: Vec<_> = desk
        .app
        .job_bar(desk.now)
        .into_iter()
        .map(|job| job.id)
        .collect();
    assert_eq!(ids, ["j9"]);
}

#[test]
fn a_viewer_makes_way_for_a_folder_and_a_page_of_its_own_stays() {
    let (mut desk, page) = opened("a.pdf");
    let folder = r#"{"path":{"rootId":"work","segments":["src"]}}"#;
    call(&mut desk, page, "openPath", folder);
    assert_eq!(desk.app.active_side(), Side::Left);
    assert_eq!(desk.app.tabs(Side::Left)[0].title.name, "src");
    let (mut desk, page) = own();
    call(&mut desk, page, "openPath", folder);
    let tabs = desk.app.tabs(Side::Right);
    let names: Vec<_> = tabs.iter().map(|tab| tab.title.name.as_str()).collect();
    assert_eq!(names.last(), Some(&"src"));
    assert!(names.contains(&"Desk"));
}

#[test]
fn a_document_that_took_the_place_of_the_page_hears_nothing() {
    let (mut desk, page) = opened("a.pdf");
    desk.posts.clear();
    say(&mut desk, page, r#"{"type":"ready","protocolVersion":2}"#);
    let answer = call(
        &mut desk,
        page,
        "file.url",
        &format!(r#"{{"path":{}}}"#, path("a.pdf")),
    );
    assert!(answer.is_null() && desk.posts.is_empty());
}
