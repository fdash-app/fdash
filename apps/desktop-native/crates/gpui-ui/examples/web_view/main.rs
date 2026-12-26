//! A trial: pages of plugins and a PDF in a web view that is a part of a GPUI window, with everything served by the core
//! (docs/progress/gpui-prototype.md, "Web view"). `tools/try-web-view.mjs` starts it; its folder has a
//! `fdash.yaml` with a root `media` and `drives: false`, and gets the core's data and the browser's.
//!
//! Keys, unless the page has the focus: 1 PDF page of the plugin, 2 text page of the plugin, 3 and 4 the PDF viewer of
//! the browser with and without the core's headers, 5 a page that tries to break out, 0 closes it, S hides it and lets it rest or wakes it; M or F10 the menu, T
//! a tooltip, D a dialog, L light and dark, W the wrong way (a menu without a hole), Tab into the page.

mod frame_host;
mod guide;
mod look;
mod pages;
mod trial;
mod web_area;

use fdash_app_model::Event;
use fdash_core_link::{CoreLink, CoreSetup};
use fdash_gpui_ui::theme::Themes;
use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui::{
    App, AppContext as _, Bounds, SharedString, TitlebarOptions, WindowBounds, WindowOptions,
    point, px, size,
};

use trial::Trial;

fn main() -> Result<(), String> {
    let folder = std::env::args().nth(1).ok_or("name a folder")?;
    let folder = std::path::absolute(folder).map_err(|error| error.to_string())?;
    let setup = CoreSetup {
        executable: std::env::var_os("FDASH_SERVER")
            .ok_or("name the core in FDASH_SERVER")?
            .into(),
        state_dir: folder.clone(),
        app_dir: std::env::var_os("FDASH_APP_DIR")
            .ok_or("name the folder with the built plugins in FDASH_APP_DIR")?
            .into(),
        home_dir: folder.join("home"),
        node: "node".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
    };
    let themes = Themes::shared()?;
    let (told, mut events) = mpsc::unbounded();
    let core = CoreLink::start(&setup, move |event| {
        let _ = told.unbounded_send(event);
    })?;
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::new(point(px(120.0), px(80.0)), size(px(1200.0), px(760.0)));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(SharedString::from("fdash web view trial")),
                ..TitlebarOptions::default()
            }),
            ..WindowOptions::default()
        };
        let opened = cx.open_window(options, move |window, cx| {
            cx.new(|cx| {
                cx.spawn(async move |trial, cx| {
                    while let Some(event) = events.next().await {
                        let text = match event {
                            Event::Connected => "the core is ready".to_owned(),
                            Event::Disconnected { message } => message,
                            _ => continue,
                        };
                        if trial
                            .update(cx, |trial: &mut Trial, cx| trial.say(&text, cx))
                            .is_err()
                        {
                            return;
                        }
                    }
                })
                .detach();
                Trial::new(core, folder, themes, window, cx)
            })
        });
        opened.detach();
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
    });
    Ok(())
}

#[expect(clippy::print_stderr, reason = "there is no window to say it in")]
fn stop(error: &str) -> ! {
    eprintln!("{error}");
    std::process::exit(1)
}
