//! The tabs as text, to open again where the user left.

use fdash_contracts::{Contract as _, Json, VfsPathDto, Wire as _, WireText};
use fdash_domain::VfsPath;
use fdash_json::{from_integer, to_integer};

use super::App;
use crate::catalogue::{field, items, text};
use crate::folder::{Sort, SortKey, ViewOptions};
use crate::panel::Panel;
use crate::path_dto::{from_dto, to_dto};
use crate::place::Place;
use crate::tab::{FileView, Tab, TabContent};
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
        let content = match text().or_else(image) {
            Some((path, view)) => TabContent::File {
                path,
                opener: None,
                view,
            },
            None => folder().content,
        };
        Tab {
            id,
            locked,
            content,
        }
    }
}

fn tab_json(tab: &Tab) -> Json {
    let locked = ("locked", Json::Bool(tab.locked));
    match &tab.content {
        TabContent::File { path, view, .. } => {
            let ((kind, name), state) = match view {
                FileView::Text { place } => {
                    let place = from_integer(place.cast_signed());
                    (("text", "at"), Json::Number(place))
                }
                FileView::Image { scale } => {
                    (("image", "scale"), scale.map_or(Json::Null, Json::Number))
                }
            };
            object([(kind, place_json(Some(path))), (name, state), locked])
        }
        TabContent::Folder(folder) => {
            let mut fields = vec![("place", place_json(folder.place.as_ref())), locked];
            fields.extend(option_fields(folder.options));
            Json::Object(fields.into_iter().collect())
        }
    }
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
