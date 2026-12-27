//! The drawing without a screen: GPUI's test platform lays out and takes input as a window does, but shows nothing.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests end where their own setup is wrong"
)]

#[path = "../../app-model/tests/support/core.rs"]
mod core;

use std::cell::RefCell;
use std::rc::Rc;

use fdash_app_model::image::ImageBody;
use fdash_app_model::text::TextBody;
use fdash_app_model::view::BodyView;
use fdash_app_model::{App as Model, CoreCall, Event, HALF, PageAct, Side};
use fdash_gpui_ui::theme::Themes;
use fdash_gpui_ui::{CoreAsk, Root, Shell};
use gpui::{
    AppContext as _, Entity, Modifiers, MouseButton, MouseDownEvent, TestAppContext,
    VisualTestContext, point, px,
};

type Calls = Rc<RefCell<Vec<CoreAsk>>>;

struct Desk<'a> {
    shell: Entity<Shell>,
    calls: Calls,
    folders: core::Folders,
    contents: core::texts::Contents,
    plugins: core::plugins::Plugins,
    cx: &'a mut VisualTestContext,
}

/// The app after its start, in a window of 1280 x 800.
fn desk(cx: &mut TestAppContext) -> Desk<'_> {
    cx.update(Root::bind_keys);
    let calls = Calls::default();
    let asked = Rc::clone(&calls);
    let shell = cx.update(|cx| {
        cx.new(|_| {
            let mut shell = Shell::new(None).unwrap();
            shell.ask(move |ask| asked.borrow_mut().push(ask));
            shell
        })
    });
    let own = shell.clone();
    let (_, cx) =
        cx.add_window_view(move |window, cx| Root::new(own, Themes::shared().unwrap(), window, cx));
    cx.simulate_resize(gpui::size(px(1280.0), px(800.0)));
    let folders = core::sample_folders();
    let mut desk = Desk {
        shell,
        calls,
        folders,
        contents: core::texts::Contents::default(),
        plugins: core::plugins::Plugins::default(),
        cx,
    };
    desk.send(Event::Connected);
    desk
}

impl Desk<'_> {
    fn send(&mut self, event: Event) {
        self.shell
            .update(self.cx, |shell, cx| shell.send(event, cx));
        self.settle();
    }

    /// The core answers until nothing is asked any more.
    fn settle(&mut self) {
        loop {
            self.cx.run_until_parked();
            let calls = std::mem::take(&mut *self.calls.borrow_mut());
            if calls.is_empty() {
                return;
            }
            for ask in calls {
                let CoreAsk::Call { call, key, request } = ask else {
                    continue;
                };
                let result = match &request {
                    CoreCall::Plugins(ask) => self.plugins.answer(ask, &request, key),
                    _ => core::answer(&self.folders, &mut self.contents, request, key),
                };
                self.shell.update(self.cx, |shell, cx| {
                    shell.send(Event::Reply { call, result }, cx)
                });
            }
        }
    }

    fn keys(&mut self, keys: &str) {
        for key in keys.split(' ') {
            self.cx.simulate_keystrokes(key);
            self.settle();
        }
    }

    fn click(&mut self, x: f32, y: f32) {
        self.cx
            .simulate_click(point(px(x), px(y)), Modifiers::none());
        self.settle();
    }

    fn model<R>(&self, read: impl FnOnce(&Model) -> R) -> R {
        self.shell.read_with(self.cx, |shell, _| read(&shell.model))
    }

    fn names(&self, side: Side) -> Vec<String> {
        self.model(|model| {
            model
                .rows(side, 0..100)
                .into_iter()
                .map(|row| row.text)
                .collect()
        })
    }

    fn cursor(&self) -> Option<usize> {
        self.model(|model| match model.body(model.active_side()) {
            BodyView::List { cursor, .. } => cursor,
            _ => None,
        })
    }
}

#[gpui::test]
fn keys_walk_through_folders(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    assert_eq!(desk.names(Side::Left), ["media", "work"]);
    desk.keys("end enter");
    assert_eq!(desk.names(Side::Left)[..3], ["..", "docs", "src"]);
    desk.keys("down down backspace");
    assert_eq!(desk.names(Side::Left), ["media", "work"]);
    desk.keys("tab");
    assert_eq!(desk.model(Model::active_side), Side::Right);
}

#[gpui::test]
fn the_mouse_reaches_the_row_under_it(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.keys("enter");
    // Below the header, the path and the heads of the columns, in the third row.
    desk.click(100.0, 85.0 + 2.5 * 28.0);
    assert_eq!(desk.cursor(), Some(2));
    // The same in the other panel, which gets the focus.
    desk.click(740.0, 85.0 + 1.5 * 28.0);
    assert_eq!(
        (desk.model(Model::active_side), desk.cursor()),
        (Side::Right, Some(1))
    );
}

/// The side of the new place of the line between the panels, 1280 px wide together.
fn drag_the_line(desk: &mut Desk, from: f32, to: f32) {
    let (line, none) = (|x: f32| point(px(x), px(400.0)), Modifiers::none());
    desk.cx
        .simulate_mouse_down(line(from), MouseButton::Left, none);
    for x in [f32::midpoint(from, to), to] {
        desk.cx
            .simulate_mouse_move(line(x), MouseButton::Left, none);
    }
    desk.cx.simulate_mouse_up(line(to), MouseButton::Left, none);
    desk.settle();
}

/// Whether a click there goes to the right panel, in a row and in the status line's height.
fn is_right(desk: &mut Desk, x: f32) -> bool {
    desk.send(Event::PanelPressed(if x < 640.0 {
        Side::Right
    } else {
        Side::Left
    }));
    desk.click(x, 85.0 + 0.5 * 28.0);
    desk.model(Model::active_side) == Side::Right
}

#[gpui::test]
fn the_line_between_the_panels_is_dragged(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    assert!(!is_right(&mut desk, 630.0) && is_right(&mut desk, 650.0));
    drag_the_line(&mut desk, 641.0, 384.0);
    assert_eq!(desk.model(Model::split), 0.3);
    assert!(!is_right(&mut desk, 374.0) && is_right(&mut desk, 394.0));

    // No panel gets narrower than 280 px, on both sides.
    drag_the_line(&mut desk, 384.0, 10.0);
    assert!(!is_right(&mut desk, 270.0) && is_right(&mut desk, 290.0));
    drag_the_line(&mut desk, 281.0, 1270.0);
    assert!(!is_right(&mut desk, 990.0) && is_right(&mut desk, 1010.0));

    // A narrower window keeps the part; where the line is grabbed does not move it.
    drag_the_line(&mut desk, 1000.0, 640.0);
    desk.send(Event::Split(0.25));
    desk.cx.simulate_resize(gpui::size(px(700.0), px(800.0)));
    desk.settle();
    assert!(!is_right(&mut desk, 270.0) && is_right(&mut desk, 290.0));
    let press = |count| MouseDownEvent {
        button: MouseButton::Left,
        position: point(px(281.0), px(400.0)),
        modifiers: Modifiers::none(),
        click_count: count,
        first_mouse: false,
    };
    desk.cx.simulate_event(press(2));
    desk.settle();
    assert_eq!(desk.model(Model::split), HALF);
}

#[gpui::test]
fn typing_goes_to_the_field_of_a_dialog(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    desk.keys("enter f7");
    desk.cx.simulate_input("new folder");
    let text =
        |desk: &Desk| desk.model(|model| model.dialog().unwrap().field.clone().unwrap().text);
    assert_eq!(text(&desk), "new folder");
    desk.keys("backspace left delete");
    assert_eq!(text(&desk), "new fold");
    desk.keys("escape");
    assert!(desk.model(|model| model.dialog().is_none()));
    // The keys belong to the list again.
    desk.keys("down");
    assert_eq!(desk.cursor(), Some(2));
}

#[gpui::test]
fn a_page_is_as_long_as_the_list(cx: &mut TestAppContext) {
    let mut desk = desk(cx);
    let many = (0..100).map(|number| format!("{number}.txt")).collect();
    desk.folders.insert("/work".to_owned(), many);
    desk.keys("end enter home pagedown");
    // 800 px without the bars leave 23 whole rows.
    assert_eq!(desk.cursor(), Some(22));
}

fn text(desk: &Desk) -> TextBody {
    desk.model(|model| match model.body(Side::Right) {
        BodyView::Text(text) => *text,
        other => panic!("a text, not {other:?}"),
    })
}

fn first_row(desk: &Desk) -> String {
    let row = text(desk).rows.into_iter().next().unwrap();
    row.pieces.into_iter().map(|piece| piece.text).collect()
}

/// A text of 1000 lines in the right panel.
fn desk_with_text(cx: &mut TestAppContext) -> Desk<'_> {
    let mut desk = desk(cx);
    let lines: String = (1..=1000).map(|line| format!("line {line}\n")).collect();
    desk.contents.put("/work/Notes.txt", lines);
    desk.keys("end enter down down f3");
    assert_eq!(first_row(&desk), "line 1");
    desk
}

#[gpui::test]
fn a_text_knows_how_much_of_it_fits(cx: &mut TestAppContext) {
    let desk = desk_with_text(cx);
    let (rows, columns) = text(&desk).size;
    assert!((20.0..50.0).contains(&rows), "{rows}");
    assert!((40..200).contains(&columns), "{columns}");
}

#[gpui::test]
fn the_keys_of_a_text_reach_it_past_its_field(cx: &mut TestAppContext) {
    let mut desk = desk_with_text(cx);
    desk.keys("down");
    assert_eq!(first_row(&desk), "line 2");
    desk.keys("ctrl-f");
    desk.cx.simulate_input("line 50");
    desk.keys("enter");
    let outcome = |desk: &Desk| text(desk).frame.panel.unwrap().outcome;
    // 50, and 500 to 509.
    assert_eq!(outcome(&desk), "1 of 11");
    desk.keys("enter shift-enter shift-enter");
    assert!(outcome(&desk).starts_with("11 of 11"), "{}", outcome(&desk));
    desk.keys("home backspace");
    assert_eq!(text(&desk).frame.panel.unwrap().text, "line 50");
    desk.keys("escape escape");
    assert_eq!(desk.model(Model::active_side), Side::Left);
}

#[gpui::test]
fn the_mouse_scrolls_selects_and_holds_the_bar(cx: &mut TestAppContext) {
    let mut desk = desk_with_text(cx);
    let wheel = gpui::ScrollEvent {
        position: point(px(900.0), px(400.0)),
        delta: gpui::ScrollDelta::Lines(point(0.0, -3.0)),
        ..Default::default()
    };
    desk.cx.simulate_event(wheel);
    desk.settle();
    assert_eq!(first_row(&desk), "line 4");

    // The thumb stands at the top right; it goes down to the end with the pointer.
    let from = point(px(1272.0), px(110.0));
    let button = Some(gpui::MouseButton::Left);
    desk.cx
        .simulate_mouse_down(from, gpui::MouseButton::Left, Modifiers::none());
    desk.settle();
    let to = point(px(1272.0), px(790.0));
    desk.cx.simulate_mouse_move(to, button, Modifiers::none());
    desk.settle();
    assert_eq!(text(&desk).down.unwrap().position, 1.0);
    desk.cx
        .simulate_mouse_up(to, gpui::MouseButton::Left, Modifiers::none());
    desk.settle();
    // Let go, it stays.
    desk.cx.simulate_mouse_move(from, None, Modifiers::none());
    desk.settle();
    assert_eq!(text(&desk).down.unwrap().position, 1.0);

    desk.click(900.0, 400.0);
    let place = point(px(900.0), px(400.0));
    desk.cx.simulate_event(gpui::MouseDownEvent {
        position: place,
        button: gpui::MouseButton::Left,
        click_count: 3,
        ..Default::default()
    });
    desk.cx
        .simulate_mouse_up(place, gpui::MouseButton::Left, Modifiers::none());
    desk.settle();
    desk.keys("ctrl-c");
    let copied = desk.cx.read_from_clipboard().unwrap().text().unwrap();
    assert!(
        copied.starts_with("line ") && copied.ends_with('\n'),
        "{copied:?}"
    );
}

fn image(desk: &Desk) -> ImageBody {
    desk.model(|model| match model.body(Side::Right) {
        BodyView::Image(image) => *image,
        other => panic!("an image, not {other:?}"),
    })
}

/// A picture of the app itself, 192 x 192 pixels, for each of two images; the core says they are larger.
fn desk_with_image(cx: &mut TestAppContext) -> Desk<'_> {
    let mut desk = desk(cx);
    let icon = include_bytes!("../../../../web/public/icons/icon-maskable-192.png");
    desk.contents.images.bytes = icon.to_vec();
    for name in ["photo2.jpg", "photo10.jpg"] {
        let sizes = &mut desk.contents.images.sizes;
        sizes.insert(format!("/work/{name}"), (3000, 3000));
    }
    desk.keys("end enter end up up f3");
    desk
}

#[gpui::test]
fn an_image_is_decoded_and_drawn_in_its_room(cx: &mut TestAppContext) {
    let mut desk = desk_with_image(cx);
    let shown = image(&desk);
    assert_eq!(shown.position, "1 of 2 · photo2.jpg");
    assert_eq!(shown.awaited, None);
    let (stage, drawn) = (shown.stage.unwrap().size, shown.drawn.unwrap());
    assert!((500.0..640.0).contains(&stage.width), "{stage:?}");
    assert!((drawn.width - stage.width.min(stage.height)).abs() < 1.0);
    desk.keys("pagedown");
    let next = image(&desk);
    assert_eq!((next.name.as_str(), next.awaited), ("photo10.jpg", None));
    assert_ne!(next.drawn.unwrap().picture, drawn.picture);
    desk.keys("escape");
    assert_eq!(desk.model(Model::active_side), Side::Left);
}

#[gpui::test]
fn the_mouse_zooms_drags_and_swipes_an_image(cx: &mut TestAppContext) {
    let mut desk = desk_with_image(cx);
    let (from, button) = (point(px(900.0), px(400.0)), gpui::MouseButton::Left);
    desk.cx.simulate_event(gpui::MouseDownEvent {
        position: from,
        button,
        click_count: 2,
        ..Default::default()
    });
    desk.cx.simulate_mouse_up(from, button, Modifiers::none());
    desk.settle();
    assert_eq!(image(&desk).zoom, "100 %");
    let before = image(&desk).drawn.unwrap();
    let drag = |desk: &mut Desk| {
        let to = point(px(820.0), px(410.0));
        desk.cx.simulate_mouse_down(from, button, Modifiers::none());
        desk.settle();
        desk.cx
            .simulate_mouse_move(to, Some(button), Modifiers::none());
        desk.settle();
        desk.cx.simulate_mouse_up(to, button, Modifiers::none());
        desk.settle();
    };
    drag(&mut desk);
    let after = image(&desk).drawn.unwrap();
    let moved = [after.x - before.x, after.y - before.y].map(f64::round);
    assert_eq!(moved, [-80.0, 10.0]);
    desk.keys("0");
    drag(&mut desk);
    assert_eq!(image(&desk).name, "photo10.jpg");
}

/// A PDF in the right panel, whose browser the tests play: there is none without a real window.
fn desk_with_page(cx: &mut TestAppContext) -> (Desk<'_>, u64) {
    let mut desk = desk(cx);
    let names = vec!["a.pdf".to_owned()];
    desk.folders.insert("/work".to_owned(), names);
    desk.keys("end enter down f3");
    let pages = desk.model(Model::pages);
    let [page] = pages.as_slice() else {
        panic!("one page, not {pages:?}");
    };
    assert!(page.address.contains("#--fd-fg=%23"), "{}", page.address);
    let page = page.id;
    (desk, page)
}

fn problem(desk: &Desk) -> Option<(u64, bool)> {
    desk.model(|model| match model.body(Side::Right) {
        BodyView::Page { page, problem } => Some((page, problem.is_some())),
        _ => None,
    })
}

#[gpui::test]
fn a_page_without_its_browser_offers_to_try_again(cx: &mut TestAppContext) {
    let (mut desk, page) = desk_with_page(cx);
    assert_eq!(problem(&desk), Some((page, false)));
    let act = PageAct::Failed("no browser".to_owned());
    desk.send(Event::Page { page, act });
    assert_eq!(problem(&desk), Some((page, true)));
    // The button below the text.
    desk.click(670.0, 134.0);
    let (again, has_problem) = problem(&desk).unwrap();
    assert_ne!(again, page);
    assert!(!has_problem);
}
