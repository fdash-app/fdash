//! The app in a terminal, for trying the boundary: each line of the input is one key as the keymap writes it (`F5`,
//! `ArrowDown`, `Ctrl+A`, or a character), `=text` fills the field in use, and the screen follows. An empty line ends.

use std::io::{BufRead as _, Write as _};
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use fdash_app_model::image::{Extent, ImageAct, ImageStage};
use fdash_app_model::text::TextAct;
use fdash_app_model::view::BodyView;
use fdash_app_model::{App, Effect, Event, KeyPress, Setup, Side};
use fdash_core_link::{CoreLink, CoreSetup};
use fdash_json::Json;
use fdash_text_ui::draw;
use jiff::tz::TimeZone;

const WIDTH: usize = 100;
const ROWS: usize = 16;
/// How long the screen waits for the core before it is drawn.
const QUIET: Duration = Duration::from_millis(300);

fn main() -> Result<(), String> {
    let read = |text: &str| Json::parse(text).map_err(|error| error.to_string());
    let mut app = App::new(Setup {
        commands: read(include_str!("../../../shared/commands.json"))?,
        texts: read(include_str!("../../../shared/texts.json"))?,
        zone: TimeZone::system(),
        run_id: format!("text-{}", std::process::id()),
        session: None,
    })?;
    let (told, events) = channel();
    let (keys, fits) = (told.clone(), told.clone());
    let setup = CoreSetup::from_environment(env!("CARGO_PKG_VERSION"))?;
    let link = CoreLink::start(&setup, move |event| {
        let _ = told.send(Some(event));
    })?;
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let event = match line.strip_prefix('=') {
                Some(text) => Event::TextEdited(text.to_owned()),
                None if line.is_empty() => break,
                None => Event::Key(press(&line)),
            };
            // Slow enough for the core to answer between two keys of a script.
            std::thread::sleep(QUIET * 2);
            if keys.send(Some(event)).is_err() {
                return;
            }
        }
        std::thread::sleep(QUIET * 2);
        let _ = keys.send(None);
    });
    let start = Instant::now();
    let now = || u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
    let mut is_drawn = false;
    loop {
        match events.recv_timeout(QUIET) {
            Ok(None) => return Ok(()),
            Ok(Some(event)) => {
                for effect in app.handle(event, now()) {
                    match effect {
                        Effect::Call { call, key, request } => link.call(call, key, request),
                        Effect::Cancel(call) => link.cancel(call),
                        // Without a browser no page is ever made.
                        Effect::CopyText(_)
                        | Effect::OpenLink(_)
                        | Effect::SaveSession(_)
                        | Effect::PostToPage { .. }
                        | Effect::FocusPage(_)
                        | Effect::FocusApp => {}
                    }
                }
                is_drawn = false;
            }
            Err(_) if is_drawn => {}
            Err(_) => {
                fit_files(&app, &fits);
                let screen = draw(&app, now(), WIDTH, ROWS);
                let mut output = std::io::stdout().lock();
                writeln!(output, "{screen}").map_err(|error| error.to_string())?;
                is_drawn = true;
            }
        }
    }
}

/// Tells the files how much of them the panels show; what they ask for more comes with the next screen.
fn fit_files(app: &App, told: &Sender<Option<Event>>) {
    let size = (ROWS as f64, WIDTH.saturating_sub(1) / 2);
    // As if a character had 8 x 16 pixels.
    let stage = ImageStage {
        size: Extent::new(size.1 as f64 * 8.0, size.0 * 16.0),
        ratio: 1.0,
    };
    for side in Side::BOTH {
        let event = match app.body(side) {
            BodyView::Text(text) if text.size != size => {
                let (rows, columns) = size;
                let act = TextAct::Sized { rows, columns };
                Event::Text { side, act }
            }
            BodyView::Image(image) if image.stage != Some(stage) => {
                let act = ImageAct::Sized(stage);
                Event::Image { side, act }
            }
            _ => continue,
        };
        // Heard by the loop that draws.
        let _ = told.send(Some(event));
    }
}

fn press(line: &str) -> KeyPress {
    let mut parts: Vec<&str> = line.split('+').collect();
    let key = parts.pop().unwrap_or_default();
    let code = match key.chars().next() {
        Some(letter) if key.len() == 1 && letter.is_ascii_alphabetic() => {
            format!("Key{}", letter.to_ascii_uppercase())
        }
        Some(digit) if key.len() == 1 && digit.is_ascii_digit() => format!("Digit{digit}"),
        _ => key.to_owned(),
    };
    KeyPress {
        code,
        key: key.to_owned(),
        ctrl: parts.contains(&"Ctrl"),
        alt: parts.contains(&"Alt"),
        shift: parts.contains(&"Shift"),
        meta: parts.contains(&"Meta"),
    }
}
