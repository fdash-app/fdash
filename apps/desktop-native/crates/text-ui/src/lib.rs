//! A second, small drawing of the same view models, as text. It proves that nothing of the app hides in the GPUI one.

use fdash_app_model::image::ImageBody;
use fdash_app_model::text::TextBody;
use fdash_app_model::view::{BodyView, PathView, RowView};
use fdash_app_model::{App, Dialog, DialogPart, JobTile, Side};

/// The whole app in `width` columns and as many lines as `rows` of a list need.
pub fn draw(app: &App, now: u64, width: usize, rows: usize) -> String {
    let half = width.saturating_sub(1) / 2;
    let [left, right] = Side::BOTH.map(|side| panel(app, side, half, rows));
    let mut lines: Vec<String> = left
        .iter()
        .zip(&right)
        .map(|(left, right)| format!("{left}│{right}"))
        .collect();
    for job in app.job_list().unwrap_or_else(|| app.job_bar(now)) {
        lines.push(job_line(&job, width));
    }
    lines.extend(app.message().map(|message| fit(&message.text, width)));
    let keys = app.function_keys();
    let keys = keys.iter().filter(|key| key.is_enabled);
    let keys: Vec<_> = keys
        .map(|key| format!("{} {}", key.hint.as_deref().unwrap_or_default(), key.text))
        .collect();
    lines.push(fit(&keys.join("  "), width));
    lines.extend(app.dialog().into_iter().flat_map(dialog));
    if let Some(menu) = app.menu() {
        lines.push(format!("== {}", menu.title));
        for (index, item) in menu.items.iter().enumerate() {
            let mark = if menu.focused == Some(index) {
                '>'
            } else {
                ' '
            };
            lines.push(format!(
                "{mark} {}  {}",
                item.text,
                item.hint.as_deref().unwrap_or_default()
            ));
        }
    }
    lines
        .iter()
        .map(|line| line.trim_end())
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn panel(app: &App, side: Side, width: usize, rows: usize) -> Vec<String> {
    let tabs = app.tabs(side).into_iter().map(|tab| {
        let title = format!("{}{}{}", tab.title.start, tab.title.middle, tab.title.name);
        if tab.is_active {
            format!("[{title}]")
        } else {
            format!(" {title} ")
        }
    });
    let path = match app.path(side) {
        PathView::Crumbs(crumbs) => {
            let shown = crumbs.iter().take_while(|crumb| !crumb.is_ahead);
            let names: Vec<_> = shown.skip(1).map(|crumb| crumb.text.as_str()).collect();
            format!("/ {}", names.join(" / "))
        }
        PathView::Edited { label, text } => format!("{label}: {text}_"),
    };
    let status = app.status(side);
    let filter = status
        .filter
        .map(|filter| format!("  /{filter}_"))
        .unwrap_or_default();
    let mut lines = vec![tabs.collect(), path];
    let mut body = match app.body(side) {
        BodyView::Notice { text, detail } => [Some(text), detail].into_iter().flatten().collect(),
        BodyView::Page { .. } => vec!["A page needs a browser.".to_owned()],
        BodyView::Screen(_) => vec!["A screen of a plugin is not drawn here.".to_owned()],
        BodyView::Image(image) => image_lines(&image),
        BodyView::Text(text) => text_lines(&text),
        BodyView::List { cursor, .. } => {
            let first = cursor.unwrap_or(0).saturating_sub(rows.saturating_sub(1));
            let shown = app.rows(side, first..first + rows);
            shown.iter().map(|row| list_row(row, width)).collect()
        }
    };
    body.resize(rows, String::new());
    lines.append(&mut body);
    lines.push(status.text + &filter);
    lines.iter().map(|line| fit(line, width)).collect()
}

/// The header of an image, and in place of its picture where that would be.
fn image_lines(image: &ImageBody) -> Vec<String> {
    let header = format!("{}  {}", image.position, image.zoom);
    let note = image.note.as_ref().map(|note| note.text.clone());
    let picture = image.drawn.as_ref().map(|drawn| {
        let (width, height) = (drawn.width, drawn.height);
        format!(
            "[picture {width:.0} x {height:.0} at {:.0}, {:.0}]",
            drawn.x, drawn.y
        )
    });
    [Some(header), note, picture]
        .into_iter()
        .flatten()
        .collect()
}

/// The header of a text, its open panel, and its rows.
fn text_lines(text: &TextBody) -> Vec<String> {
    let note = text
        .frame
        .note
        .as_ref()
        .map(|note| format!("  {}", note.text));
    let mut lines = vec![format!(
        "{}  {}{}",
        text.frame.status,
        text.frame.place,
        note.unwrap_or_default()
    )];
    lines.extend(
        text.frame
            .panel
            .as_ref()
            .map(|panel| format!("{}: {}_  {}", panel.label, panel.text, panel.outcome)),
    );
    lines.extend(text.rows.iter().map(|row| {
        let number = row.number.as_deref().unwrap_or_default();
        let width = text.frame.number_columns.saturating_sub(2);
        let mut line = if width > 0 {
            format!("{number:>width$}  ")
        } else {
            String::new()
        };
        line.extend(row.pieces.iter().map(|piece| piece.text.as_str()));
        line
    }));
    lines
}

fn list_row(row: &RowView, width: usize) -> String {
    let cursor = if row.is_cursor { '>' } else { ' ' };
    let mark = if row.is_marked { '*' } else { ' ' };
    let slash = if row.kind.is_folder() { "/" } else { "" };
    let name = fit(&format!("{}{slash}", row.text), width.saturating_sub(12));
    format!("{cursor}{mark}{name}{:>9}", row.size)
}

fn job_line(job: &JobTile, width: usize) -> String {
    fit(&format!("{} ({})", job.label, job.status), width)
}

fn dialog(dialog: &Dialog) -> Vec<String> {
    let focus = |part| if dialog.focus == part { '>' } else { ' ' };
    let mut lines = vec![format!("== {}", dialog.title)];
    lines.extend(dialog.lines.iter().cloned());
    lines.extend(dialog.items.iter().map(|name| format!("- {name}")));
    for (term, value) in &dialog.details {
        lines.push(format!("{term}: {}", value.replace('\n', ", ")));
    }
    if let Some(field) = &dialog.field {
        lines.push(format!(
            "{} {}: {}_",
            focus(DialogPart::Field),
            field.label,
            field.text
        ));
    }
    if let Some(choice) = &dialog.choice {
        let chosen = choice
            .options
            .get(choice.chosen)
            .map_or("", |(_, text)| text);
        lines.push(format!(
            "{} {}: {chosen}",
            focus(DialogPart::Choice),
            choice.label
        ));
    }
    if let Some(check) = &dialog.check {
        let mark = if check.is_on { 'x' } else { ' ' };
        lines.push(format!(
            "{} [{mark}] {}",
            focus(DialogPart::Check),
            check.text
        ));
    }
    lines.extend(dialog.error.iter().map(|error| format!("! {error}")));
    let buttons = dialog.buttons.iter().enumerate();
    let buttons =
        buttons.map(|(at, button)| format!("{}[{}]", focus(DialogPart::Button(at)), button.text));
    lines.push(buttons.collect::<Vec<_>>().join(" "));
    lines
}

/// Cut or filled up to `width` characters.
fn fit(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count > width {
        let mut cut: String = text.chars().take(width.saturating_sub(1)).collect();
        cut.push('…');
        return cut;
    }
    format!("{text}{}", " ".repeat(width - count))
}
