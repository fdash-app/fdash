//! The drawing without a screen: GPUI's test platform lays out and takes input as a window does, but shows nothing.

#![expect(
    clippy::unwrap_used,
    reason = "tests end where their own setup is wrong"
)]

#[path = "../../app-model/tests/support/core.rs"]
mod core;

use std::cell::RefCell;
use std::rc::Rc;

use fdash_app_model::view::BodyView;
use fdash_app_model::{App as Model, Event, Side};
use fdash_gpui_ui::theme::Themes;
use fdash_gpui_ui::{CoreAsk, Root, Shell};
use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

type Calls = Rc<RefCell<Vec<CoreAsk>>>;

struct Desk<'a> {
    shell: Entity<Shell>,
    calls: Calls,
    folders: core::Folders,
    contents: core::texts::Contents,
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
                let result = core::answer(&self.folders, &mut self.contents, request, key);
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
