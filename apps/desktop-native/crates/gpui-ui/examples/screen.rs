//! Shows a described screen from a recorded session: `cargo run --example screen -- <session.json> [steps] [dark]`.
//! What the user does is printed as the message a plugin would get; no plugin answers.

#![expect(
    clippy::print_stdout,
    reason = "the messages are what the example shows"
)]

use fdash_app_model::screen::Screen;
use fdash_gpui_ui::assets::Assets;
use fdash_gpui_ui::theme::Themes;
use fdash_gpui_ui::{ScreenView, ui_font};
use fdash_json::Json;
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, WindowOptions, div,
};

struct Player {
    view: Entity<ScreenView>,
    font: SharedString,
}

impl Render for Player {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .font_family(self.font.clone())
            .child(self.view.clone())
    }
}

fn list<'a>(json: &'a Json, name: &str) -> &'a [Json] {
    match json.as_object().and_then(|fields| fields.get(name)) {
        Some(Json::List(items)) => items,
        _ => &[],
    }
}

fn main() -> Result<(), String> {
    let mut arguments = std::env::args().skip(1);
    let file = arguments
        .next()
        .ok_or("name a session, such as shared/screens/tags.json")?;
    let steps = arguments
        .next()
        .and_then(|steps| steps.parse().ok())
        .unwrap_or(usize::MAX);
    let is_dark = arguments.next().is_some();
    let text = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
    let session = Json::parse(&text).map_err(|error| error.to_string())?;
    let mut screen = Screen::default();
    for update in list(&session, "steps")
        .iter()
        .take(steps)
        .flat_map(|step| list(step, "updates"))
    {
        screen.apply(update).map_err(|_| "an update is missing")?;
    }
    let themes = Themes::shared()?;
    let theme = if is_dark { themes.dark } else { themes.light };
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx| {
            let opened = cx.open_window(WindowOptions::default(), move |_, cx| {
                let view = cx.new(|_| ScreenView::new(screen, theme));
                cx.new(|cx: &mut Context<Player>| {
                    cx.subscribe(&view, |_, view, action, cx| {
                        let message = view.update(cx, |view, _| view.screen.message(action));
                        println!(
                            "{}",
                            message
                                .map_or_else(|| "does not count".to_owned(), |json| json.to_text())
                        );
                    })
                    .detach();
                    Player {
                        view,
                        font: ui_font(&cx.text_system().all_font_names()),
                    }
                })
            });
            opened.detach();
        });
    Ok(())
}
