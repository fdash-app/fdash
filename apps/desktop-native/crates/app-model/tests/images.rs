//! What a user does with an image in a tab and sees of it, against a core in memory. The tests decode as a drawing does.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests end where their own setup is wrong"
)]

mod support;

use fdash_app_model::image::{Extent, ImageAct, ImageBody, ImageStage, ImageTool, Picture};
use fdash_app_model::view::BodyView;
use fdash_app_model::{CoreCall, CoreReply, Event, Side, SortKey};
use support::core::Desk;
use support::core::texts::Contents;

const SIDE: Side = Side::Right;

/// Five images, a text and a folder; the names are not in their order.
fn desk() -> Desk {
    let mut desk = Desk::new(None);
    let names = [
        "sub/", "p10.jpg", "p2.jpg", "p1.JPG", "p3.png", "p4.webp", "note.txt",
    ];
    let names = names.map(str::to_owned).to_vec();
    desk.folders.insert("/work".to_owned(), names);
    desk.keys(&["ArrowDown", "Enter"]);
    desk
}

/// Puts the cursor on an entry and views it; how much room there is for it is not known yet.
fn view(desk: &mut Desk, name: &str) {
    let rows = desk.app.rows(Side::Left, 0..20);
    let at = rows.iter().position(|row| row.text == name).unwrap();
    desk.keys(&["Home"]);
    desk.keys(&vec!["ArrowDown"; at]);
    desk.keys(&["F3"]);
}

/// Opens an entry in a stage of 800 x 600.
fn open(desk: &mut Desk, name: &str) {
    view(desk, name);
    size(desk, 800.0, 600.0);
    decode(desk);
}

fn opened(name: &str) -> Desk {
    let mut desk = desk();
    open(&mut desk, name);
    desk
}

fn size(desk: &mut Desk, width: f64, height: f64) {
    let stage = ImageStage {
        size: Extent::new(width, height),
        ratio: 1.0,
    };
    act(desk, ImageAct::Sized(stage));
}

fn act(desk: &mut Desk, act: ImageAct) {
    desk.send(Event::Image { side: SIDE, act });
}

fn body(desk: &Desk) -> ImageBody {
    match desk.app.body(SIDE) {
        BodyView::Image(image) => *image,
        other => panic!("an image, not {other:?}"),
    }
}

/// Decodes what is awaited until nothing is: of the size its rendition was asked at.
fn decode(desk: &mut Desk) {
    while let Some(Picture { number, .. }) = body(desk).awaited {
        let read = desk.contents.images.reads.clone();
        let name = body(desk).name;
        let read = read.iter().rev().find(|read| read.starts_with(&name));
        let edge: f64 = read.unwrap().split_once('@').unwrap().1.parse().unwrap();
        let known = desk.contents.images.sizes.get(&format!("/work/{name}"));
        let (width, height) = known.copied().unwrap_or((4000, 3000));
        let own = Extent::new(width as f64, height as f64);
        let by = (edge / own.longest()).min(1.0);
        let size = Some(Extent::new(
            (own.width * by).round(),
            (own.height * by).round(),
        ));
        act(desk, ImageAct::Decoded { number, size });
    }
}

/// Keys, each with what it makes a drawing decode.
fn keys(desk: &mut Desk, keys: &[&str]) {
    for key in keys {
        desk.keys(&[key]);
        decode(desk);
    }
}

fn reads(desk: &Desk) -> Vec<&str> {
    let reads = desk.contents.images.reads.iter();
    reads.map(String::as_str).collect()
}

/// Left, top, width and height of the picture.
fn place(desk: &Desk) -> [i64; 4] {
    let drawn = body(desk).drawn.unwrap();
    [drawn.x, drawn.y, drawn.width, drawn.height].map(|length| length.round() as i64)
}

fn list_cursor(desk: &Desk) -> String {
    let rows = desk.app.rows(Side::Left, 0..20);
    let row = rows.into_iter().find(|row| row.is_cursor);
    row.unwrap().text
}

#[test]
fn an_image_opens_fitted_and_its_neighbours_are_read_after_it() {
    let mut desk = desk();
    view(&mut desk, "p2.jpg");
    // Nothing is asked before the room is known.
    assert_eq!(reads(&desk), [""; 0]);
    size(&mut desk, 800.0, 600.0);
    assert_eq!(reads(&desk), ["p2.jpg@1024"]);
    assert_eq!(body(&desk).drawn, None);
    decode(&mut desk);
    assert_eq!(reads(&desk), ["p2.jpg@1024", "p3.png@1024", "p1.JPG@1024"]);
    let image = body(&desk);
    assert_eq!(image.position, "2 of 5 · p2.jpg");
    assert_eq!(image.zoom, "Fit · 20 %");
    assert_eq!(image.note, None);
    assert_eq!(place(&desk), [0, 0, 800, 600]);
}

#[test]
fn stepping_goes_in_the_order_of_names_and_the_list_follows() {
    let mut desk = opened("p1.JPG");
    keys(&mut desk, &["PageDown", "ArrowRight", "Space"]);
    assert_eq!(body(&desk).position, "4 of 5 · p4.webp");
    assert_eq!(list_cursor(&desk), "p4.webp");
    keys(&mut desk, &["End", "ArrowRight"]);
    let image = body(&desk);
    assert_eq!(image.name, "p10.jpg");
    assert_eq!(image.steps.map(|step| step.is_enabled), [true, false]);
    keys(&mut desk, &["PageUp", "ArrowLeft"]);
    assert_eq!(body(&desk).name, "p3.png");
    keys(&mut desk, &["Home"]);
    assert_eq!(body(&desk).name, "p1.JPG");
    act(&mut desk, ImageAct::Tool(ImageTool::Next));
    // The old picture stays until the next one is decoded.
    let image = body(&desk);
    assert_eq!(image.name, "p2.jpg");
    assert!(image.drawn.is_some() && image.awaited.is_some());
    assert_ne!(image.drawn.unwrap().picture, image.awaited.unwrap());
}

#[test]
fn an_image_stepped_back_to_is_there_already() {
    let mut desk = opened("p2.jpg");
    keys(&mut desk, &["PageDown", "PageUp"]);
    let count = |name: &str| {
        let reads = reads(&desk).into_iter();
        reads.filter(|read| read.starts_with(name)).count()
    };
    // The one that was two steps away was let go in between.
    assert_eq!(["p1", "p2", "p3", "p4"].map(count), [2, 1, 1, 1]);
}

#[test]
fn what_nobody_waits_for_any_more_is_cancelled() {
    let mut desk = opened("p1.JPG");
    desk.is_slow = true;
    desk.keys(&["PageDown", "PageDown", "End"]);
    let asked = desk.waiting.len();
    assert_eq!(asked, 1, "only what is shown now: {:?}", desk.waiting);
    assert!(!desk.cancelled.is_empty());
    desk.keys(&["Escape"]);
    let is_image = |event: &Event| {
        let Event::Reply { result, .. } = event else {
            return false;
        };
        matches!(
            result,
            Ok(CoreReply::ImageOffer(_) | CoreReply::ImagePicture(_))
        )
    };
    assert!(!desk.waiting.iter().any(is_image));
}

#[test]
fn zooming_asks_for_a_sharper_rendition_and_says_when_there_is_none() {
    let mut desk = opened("p2.jpg");
    keys(&mut desk, &["+"]);
    assert_eq!(body(&desk).zoom, "25 %");
    assert_eq!(place(&desk), [-100, -75, 1000, 750]);
    assert_eq!(reads(&desk).len(), 3);
    keys(&mut desk, &["1"]);
    assert_eq!(body(&desk).zoom, "100 %");
    assert_eq!(reads(&desk)[3..], ["p2.jpg@2048"]);
    assert_eq!(place(&desk), [-1600, -1200, 4000, 3000]);
    assert!(body(&desk).note.unwrap().text.starts_with("No sharper"));
    keys(&mut desk, &["0"]);
    assert_eq!(body(&desk).zoom, "Fit · 20 %");
    assert_eq!(body(&desk).note, None);
}

#[test]
fn a_small_image_is_not_enlarged_to_fit() {
    let mut desk = desk();
    let sizes = &mut desk.contents.images.sizes;
    sizes.insert("/work/p2.jpg".to_owned(), (300, 200));
    open(&mut desk, "p2.jpg");
    assert_eq!(body(&desk).zoom, "Fit · 100 %");
    assert_eq!(place(&desk), [250, 200, 300, 200]);
    keys(&mut desk, &["+", "+", "+"]);
    // It is whole already: nothing sharper is asked for or missed.
    assert_eq!(body(&desk).note, None);
    let own = reads(&desk)
        .into_iter()
        .filter(|read| read.starts_with("p2"));
    assert_eq!(own.count(), 1);
}

#[test]
fn a_larger_image_moves_to_its_edges_and_a_fitted_one_is_swiped() {
    let mut desk = opened("p2.jpg");
    act(&mut desk, ImageAct::DoubleClicked);
    decode(&mut desk);
    act(&mut desk, ImageAct::Dragged { x: 100.0, y: -50.0 });
    assert_eq!(place(&desk)[..2], [-1500, -1250]);
    act(&mut desk, ImageAct::Released { x: 100.0, y: -50.0 });
    act(&mut desk, ImageAct::Scrolled { x: 0.0, y: 40.0 });
    keys(&mut desk, &["ArrowRight"]);
    assert_eq!(place(&desk)[..2], [-1540, -1290]);
    act(
        &mut desk,
        ImageAct::Dragged {
            x: 9000.0,
            y: 9000.0,
        },
    );
    assert_eq!(place(&desk)[..2], [0, 0]);
    act(
        &mut desk,
        ImageAct::Dragged {
            x: -9000.0,
            y: -9000.0,
        },
    );
    assert_eq!(place(&desk)[..2], [-3200, -2400]);
    assert_eq!(body(&desk).name, "p2.jpg");

    act(&mut desk, ImageAct::DoubleClicked);
    act(&mut desk, ImageAct::Released { x: -30.0, y: 0.0 });
    assert_eq!(body(&desk).name, "p2.jpg");
    act(&mut desk, ImageAct::Released { x: -60.0, y: 10.0 });
    assert_eq!(body(&desk).name, "p3.png");
}

#[test]
fn the_setting_of_the_plugin_says_how_sharp_a_fitted_image_is() {
    let mut contents = Contents::default();
    contents.images.level = "small".to_owned();
    let mut desk = Desk::with(None, support::core::sample_folders(), contents);
    desk.keys(&["ArrowDown", "Enter"]);
    open(&mut desk, "photo2.jpg");
    assert_eq!(reads(&desk), ["photo2.jpg@512", "photo10.jpg@512"]);
}

#[test]
fn an_old_token_is_renewed_once() {
    let mut desk = desk();
    view(&mut desk, "p2.jpg");
    desk.is_slow = true;
    size(&mut desk, 800.0, 600.0);
    // The offer is on its way when the file changes.
    desk.contents.images.token = 2;
    desk.answer_waiting();
    decode(&mut desk);
    assert_eq!(body(&desk).note, None);
    assert_eq!(reads(&desk)[0], "p2.jpg@1024");
}

#[test]
fn a_file_without_a_picture_says_why_and_others_can_be_reached() {
    let mut desk = desk();
    desk.contents
        .images
        .broken
        .insert("/work/p2.jpg".to_owned());
    desk.contents
        .images
        .unknown
        .insert("/work/p3.png".to_owned());
    open(&mut desk, "p2.jpg");
    let note = body(&desk).note.unwrap();
    assert!(note.is_failure && !note.can_retry && note.text.contains("damaged"));
    keys(&mut desk, &["PageDown"]);
    let image = body(&desk);
    assert!(image.note.unwrap().text.starts_with("Images of this kind"));
    assert_eq!(image.drawn, None);
    keys(&mut desk, &["PageDown"]);
    assert_eq!(body(&desk).note, None);
    // One that cannot be decoded is as good as damaged.
    let mut desk = opened("p1.JPG");
    desk.keys(&["End"]);
    let number = body(&desk).awaited.unwrap().number;
    act(&mut desk, ImageAct::Decoded { number, size: None });
    assert!(body(&desk).note.unwrap().text.contains("damaged"));
}

#[test]
fn a_hidden_image_rests_and_comes_back_as_it_was_left() {
    let mut desk = opened("p2.jpg");
    keys(&mut desk, &["PageDown", "1"]);
    let session = desk.session.clone();
    // The folder of the right panel comes to the front, and the image again.
    desk.keys(&["Alt+Period"]);
    assert!(!matches!(desk.app.body(SIDE), BodyView::Image(_)));
    desk.keys(&["Alt+Period"]);
    // The room is measured anew.
    size(&mut desk, 800.0, 600.0);
    decode(&mut desk);
    assert_eq!(
        (body(&desk).name.as_str(), body(&desk).zoom.as_str()),
        ("p3.png", "100 %")
    );

    let folders = desk.folders.clone();
    let mut again = Desk::with(session, folders, Contents::default());
    size(&mut again, 800.0, 600.0);
    decode(&mut again);
    assert_eq!(
        (body(&again).name.as_str(), body(&again).zoom.as_str()),
        ("p3.png", "100 %")
    );
}

#[test]
fn escape_closes_it_and_a_text_is_no_image() {
    let mut desk = opened("p2.jpg");
    desk.keys(&["Escape"]);
    assert!(!matches!(desk.app.body(SIDE), BodyView::Image(_)));
    assert_eq!(desk.app.active_side(), Side::Left);
    view(&mut desk, "note.txt");
    assert!(matches!(desk.app.body(SIDE), BodyView::Text(_)));
    let offers = |call: &CoreCall| matches!(call, CoreCall::ImageOffer { path, .. } if path.to_string().ends_with("txt"));
    assert!(!desk.calls.iter().any(offers));
}

/// The names from the first image to the last.
fn walk(desk: &mut Desk) -> Vec<String> {
    keys(desk, &["Home"]);
    let mut names = vec![body(desk).name];
    while body(desk).steps[1].is_enabled {
        keys(desk, &["PageDown"]);
        names.push(body(desk).name);
    }
    names
}

#[test]
fn the_steps_follow_the_list_the_image_was_opened_from() {
    let mut desk = opened("p2.jpg");
    let by_name = ["p1.JPG", "p2.jpg", "p3.png", "p4.webp", "p10.jpg"];
    assert_eq!(walk(&mut desk), by_name);

    // Another order of the list, with the image still open.
    desk.send(Event::PanelPressed(Side::Left));
    desk.send(Event::SortBy(SortKey::Name));
    desk.send(Event::PanelPressed(SIDE));
    let mut backwards = by_name;
    backwards.reverse();
    assert_eq!(body(&desk).position, "1 of 5 · p10.jpg");
    assert_eq!(walk(&mut desk), backwards);

    // Only what the filter of the list leaves, and what is new in the folder.
    desk.send(Event::PanelPressed(Side::Left));
    desk.keys(&["J", "P", "G"]);
    assert_eq!(body(&desk).position, "3 of 3 · p1.JPG");
    let files = desk.folders.get_mut("/work").unwrap();
    files.push("p0.jpg".to_owned());
    desk.send(Event::WindowFocused);
    assert_eq!(body(&desk).position, "3 of 4 · p1.JPG");

    // A list without the shown image, or of another folder: the images known before stay.
    desk.keys(&["Escape", "P", "N", "G"]);
    assert_eq!(desk.app.rows(Side::Left, 0..9).len(), 2);
    assert_eq!(body(&desk).position, "5 of 6 · p1.JPG");
    desk.keys(&["Escape", "Backspace"]);
    desk.send(Event::PanelPressed(SIDE));
    assert_eq!(body(&desk).position, "5 of 6 · p1.JPG");
    keys(&mut desk, &["PageUp"]);
    assert_eq!(body(&desk).name, "p2.jpg");

    // The folder was never asked for beside the list.
    let lists = desk
        .calls
        .iter()
        .filter(|call| matches!(call, CoreCall::List { known: None, .. }));
    assert_eq!(lists.count(), 1);
}

#[test]
fn an_image_without_its_list_steps_as_a_new_tab_would_show_the_folder() {
    let mut desk = opened("p2.jpg");
    desk.send(Event::PanelPressed(Side::Left));
    desk.send(Event::SortBy(SortKey::Name));
    desk.send(Event::PanelPressed(SIDE));
    let mut again = Desk::with(desk.session.clone(), desk.folders, Contents::default());
    size(&mut again, 800.0, 600.0);
    decode(&mut again);
    assert_eq!(body(&again).position, "4 of 5 · p2.jpg");
}
