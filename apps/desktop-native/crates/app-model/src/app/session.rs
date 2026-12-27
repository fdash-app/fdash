//! The tabs as text, to open again where the user left.

use fdash_contracts::{Contract as _, Json, VfsPathDto, Wire as _, WireText};
use fdash_domain::VfsPath;
use fdash_json::{from_integer, to_integer};

use super::App;
use crate::catalogue::{field, items, text};
use crate::folder::{Sort, SortKey, ViewOptions};
use crate::page::check_view_state;
use crate::panel::Panel;
use crate::path_dto::{from_dto, to_dto};
use crate::place::Place;
use crate::tab::{FileView, OwnPage, Tab, TabContent};
use crate::workspace::{Side, Workspace};

/// Raised when an older text can no longer be read; it is ignored then.
const VERSION: f64 = 1.0;

impl App {
    pub(super) fn session(&self) -> String {
        let panels = Side::BOTH.map(|side| {
            let panel = self.workspace.panel(side);
            object([
                (
                    "tabs",
                    Json::List(panel.tabs().iter().map(tab_json).collect()),
                ),
                ("active", index_json(panel.active_index())),
            ])
        });
        let session = object([
            ("version", Json::Number(VERSION)),
            ("panels", Json::List(panels.into())),
            ("active", index_json(self.workspace.active.index())),
            ("home", place_json(self.home.as_ref())),
            ("options", options_json(self.defaults)),
            ("split", Json::Number(f64::from(self.split))),
        ]);
        session.to_text()
    }

    /// Opens the tabs of a session; one that cannot be read changes nothing.
    pub(super) fn restore(&mut self, session: &str) {
        let Ok(session) = Json::parse(session) else {
            return;
        };
        if number(&session, "version") != Some(VERSION) {
            return;
        }
        self.home = place(&session, "home");
        self.defaults = options(field(&session, "options"));
        self.read_split(&session);
        let mut panels = Vec::new();
        for panel in items(field(&session, "panels")).take(2) {
            let mut tabs = items(field(panel, "tabs"))
                .map(|tab| self.read_tab(tab))
                .collect::<Vec<_>>();
            let active = index(panel, "active").min(tabs.len().saturating_sub(1));
            if tabs.is_empty() {
                return;
            }
            let ids: Vec<_> = tabs.iter().map(|tab| tab.id.clone()).collect();
            let rest = tabs.split_off(1);
            panels.extend(
                tabs.pop()
                    .map(|first| (Panel::new(first), rest, ids, active)),
            );
        }
        let Ok([left, right]) = <[_; 2]>::try_from(panels) else {
            return;
        };
        let mut workspace = Workspace::new(left.0, right.0);
        for (side, rest, ids, active) in [
            (Side::Left, left.1, left.2, left.3),
            (Side::Right, right.1, right.2, right.3),
        ] {
            for tab in rest {
                workspace.open(side, tab, true);
            }
            if let Some(id) = ids.get(active) {
                workspace.activate(id);
            }
        }
        let active = if index(&session, "active") == 1 {
            Side::Right
        } else {
            Side::Left
        };
        workspace.active = active;
        self.workspace = workspace;
    }

    #[expect(clippy::cast_possible_truncation, reason = "a part of the window")]
    fn read_split(&mut self, session: &Json) {
        if let Some(left) = number(session, "split") {
            self.set_split(left as f32);
        }
    }

    fn read_tab(&mut self, json: &Json) -> Tab {
        let id = self.new_tab_id();
        let locked = field(json, "locked") == Some(&Json::Bool(true));
        let folder = || Tab::of_folder(id.clone(), place(json, "place"), options(Some(json)), None);
        let text = || {
            let at = byte(json, "at");
            Some((place(json, "text")?, FileView::Text { place: at }))
        };
        let image = || {
            let scale = number(json, "scale");
            Some((place(json, "image")?, FileView::Image { scale }))
        };
        let state = || {
            let state = field(json, "state")?.clone();
            check_view_state(state)
                .ok()
                .filter(|state| *state != Json::Null)
        };
        let page = || {
            let viewer = text_of(json, "viewer")?;
            let state = state();
            Some((place(json, "file")?, FileView::Page { viewer, state }))
        };
        let own = || {
            Some(OwnPage {
                id: text_of(json, "page")?,
                title: text_of(json, "title")?,
                folder: place(json, "folder")?,
                files: None,
                opener: None,
                state: state(),
            })
        };
        let file = |(path, view)| TabContent::File {
            path,
            opener: None,
            view,
        };
        let shown = text().or_else(image).or_else(page).map(file);
        let shown = shown.or_else(|| own().map(TabContent::Page));
        let content = shown.unwrap_or_else(|| folder().content);
        Tab {
            id,
            locked,
            content,
        }
    }
}

fn tab_json(tab: &Tab) -> Json {
    let text = |text: &str| Json::Text(WireText::from(text));
    let state = |state: &Option<Json>| state.clone().unwrap_or_default();
    let mut fields = match &tab.content {
        TabContent::Folder(folder) => {
            let mut fields = vec![("place", place_json(folder.place.as_ref()))];
            fields.extend(option_fields(folder.options));
            fields
        }
        TabContent::File { path, view, .. } => {
            let path = place_json(Some(path));
            match view {
                FileView::Text { place } => {
                    let place = Json::Number(from_integer(place.cast_signed()));
                    vec![("text", path), ("at", place)]
                }
                FileView::Image { scale } => {
                    let scale = scale.map_or(Json::Null, Json::Number);
                    vec![("image", path), ("scale", scale)]
                }
                FileView::Page { viewer, state: now } => {
                    vec![
                        ("file", path),
                        ("viewer", text(viewer)),
                        ("state", state(now)),
                    ]
                }
            }
        }
        TabContent::Page(page) => vec![
            ("page", text(&page.id)),
            ("title", text(&page.title)),
            ("folder", place_json(Some(&page.folder))),
            ("state", state(&page.state)),
        ],
    };
    fields.push(("locked", Json::Bool(tab.locked)));
    Json::Object(fields.into_iter().collect())
}

fn option_fields(options: ViewOptions) -> [(&'static str, Json); 3] {
    [
        (
            "sort",
            Json::Text(WireText::from(options.sort.key.as_str())),
        ),
        ("descending", Json::Bool(options.sort.descending)),
        ("hidden", Json::Bool(options.show_hidden)),
    ]
}

fn options_json(options: ViewOptions) -> Json {
    object(option_fields(options))
}

fn options(json: Option<&Json>) -> ViewOptions {
    let Some(json) = json else {
        return ViewOptions::default();
    };
    let is_on = |name| field(json, name) == Some(&Json::Bool(true));
    ViewOptions {
        sort: Sort {
            key: SortKey::from_text(&text(json, "sort")).unwrap_or(SortKey::Name),
            descending: is_on("descending"),
        },
        show_hidden: is_on("hidden"),
    }
}

fn object<const N: usize>(fields: [(&'static str, Json); N]) -> Json {
    Json::Object(fields.into_iter().collect())
}

fn place_json(place: Option<&VfsPath>) -> Json {
    place.map_or(Json::Null, |path| to_dto(path).to_json())
}

fn place(json: &Json, name: &str) -> Place {
    let dto = VfsPathDto::parse(field(json, name)?.clone()).ok()?;
    from_dto(&dto).ok()
}

/// A text that says something.
fn text_of(json: &Json, name: &str) -> Option<String> {
    Some(text(json, name)).filter(|text| !text.is_empty())
}

fn number(json: &Json, name: &str) -> Option<f64> {
    field(json, name).and_then(Json::as_number)
}

/// A place in a file; its beginning when it is none.
fn byte(json: &Json, name: &str) -> u64 {
    let place = number(json, name).and_then(to_integer);
    place
        .and_then(|place| u64::try_from(place).ok())
        .unwrap_or_default()
}

fn index_json(index: usize) -> Json {
    Json::Number(if index == 0 {
        0.0
    } else {
        f64::from(u32::try_from(index).unwrap_or(0))
    })
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a small index"
)]
fn index(json: &Json, name: &str) -> usize {
    number(json, name).unwrap_or_default().max(0.0) as usize
}
