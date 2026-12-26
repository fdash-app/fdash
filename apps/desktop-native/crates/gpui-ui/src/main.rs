//! The native desktop app: `fdash-native`. `FDASH_SERVER` and `FDASH_NATIVE_DATA` name the core and the data folder
//! (docs/progress/gpui-prototype.md, "Run it").
#![cfg_attr(windows, windows_subsystem = "windows")]

use fdash_core_link::CoreSetup;
use fdash_gpui_ui::assets::Assets;
use fdash_gpui_ui::theme::Themes;
use fdash_gpui_ui::{Root, Shell, StoredSession};
use gpui::{
    App, AppContext as _, Bounds, SharedString, TitlebarOptions, WindowBounds, WindowDecorations,
    WindowOptions, px, size,
};

fn main() -> Result<(), String> {
    let setup = CoreSetup::from_environment(env!("CARGO_PKG_VERSION"))?;
    let themes = Themes::shared()?;
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            Root::bind_keys(cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1280.0), px(800.0)),
                    cx,
                ))),
                titlebar: Some(TitlebarOptions {
                    title: Some(SharedString::from("fdash")),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                window_min_size: Some(size(px(560.0), px(320.0))),
                window_decorations: Some(WindowDecorations::Client),
                app_id: Some("fdash-native".to_owned()),
                ..WindowOptions::default()
            };
            let opened = cx.open_window(options, move |window, cx| {
                #[cfg(feature = "frame-times")]
                fdash_gpui_ui::frame_times::watch(window, std::time::Instant::now());
                let shell = cx.new(|cx| {
                    let session = StoredSession::of(&setup);
                    let mut shell = Shell::new(Some(session)).unwrap_or_else(|error| stop(&error));
                    shell
                        .connect(&setup, cx)
                        .unwrap_or_else(|error| stop(&error));
                    shell
                });
                cx.new(|cx| Root::new(shell, themes, window, cx))
            });
            cx.spawn(async move |_| {
                if let Err(error) = opened.await {
                    stop(&error.to_string());
                }
            })
            .detach();
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.activate(true);
        });
    Ok(())
}

/// Ends a start that cannot go on.
#[expect(clippy::print_stderr, reason = "there is no window to say it in")]
fn stop(error: &str) -> ! {
    eprintln!("fdash-native: {error}");
    std::process::exit(1)
}
