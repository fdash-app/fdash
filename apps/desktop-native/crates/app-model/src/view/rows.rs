//! What a panel shows between its path and its status line, and that line.

use std::ops::Range;

use super::{BodyView, ColumnView, RowView, StatusView};
use crate::app::App;
use crate::folder::SortKey;
use crate::folder_view::Listing;
use crate::format::count;
use crate::listing::RowKind;
use crate::tab::TabContent;
use crate::workspace::Side;

impl App {
    pub fn columns(&self, side: Side) -> Vec<ColumnView> {
        let sort = self
            .workspace
            .folder(side)
            .map(|folder| folder.options.sort);
        let column = |key: SortKey| ColumnView {
            key,
            text: self.texts.get(&format!("columns.{}", key.as_str())),
            descending: sort
                .filter(|sort| sort.key == key)
                .map(|sort| sort.descending),
        };
        SortKey::ALL.into_iter().map(column).collect()
    }

    /// Whether a panel lists entries, under the heads of its columns.
    pub fn has_rows(&self, side: Side) -> bool {
        self.workspace.panel(side).active().folder().is_some()
    }

    /// The accessible name of what a panel shows.
    pub fn list_label(&self, side: Side) -> String {
        let names = self.names_to(self.workspace.panel(side).active());
        let folder = names.last().map_or("", String::as_str);
        self.texts.fill("panel.files", &[("folder", folder)])
    }

    pub fn body(&self, side: Side) -> BodyView {
        let reveal = *self.reveals.get(side);
        let tab = self.workspace.panel(side).active();
        let notice = |key: &str| BodyView::Notice {
            text: self.texts.get(key),
            detail: None,
        };
        let failed = |message: &String| BodyView::Notice {
            text: self.texts.get("panel.cannotList"),
            detail: Some(message.clone()),
        };
        let TabContent::Folder(folder) = &tab.content else {
            let view = self.file_texts.get(&tab.id);
            return match view.and_then(|view| Some((view, view.content.as_ref()?))) {
                None => notice("panel.loading"),
                Some((_, Err(message))) => {
                    let values = [("message", message.as_str())];
                    let text = self.texts.fill("viewers.fileUrlFailed", &values);
                    BodyView::Notice { text, detail: None }
                }
                Some((view, Ok(lines))) => BodyView::Text {
                    lines: lines.len(),
                    top: view.top,
                    reveal,
                },
            };
        };
        let Some(view) = self.folders.get(&tab.id) else {
            return notice("panel.loading");
        };
        if let Listing::Failed(message) = &view.listing {
            return failed(message);
        }
        let (rows, cursor) = view.drawn(folder.cursor.as_ref());
        BodyView::List {
            rows: rows.len(),
            cursor,
            reveal,
        }
    }

    pub fn rows(&self, side: Side, range: Range<usize>) -> Vec<RowView> {
        let tab = self.workspace.panel(side).active();
        let (Some(folder), Some(view)) = (tab.folder(), self.folders.get(&tab.id)) else {
            return Vec::new();
        };
        let (rows, cursor) = view.drawn(folder.cursor.as_ref());
        let range = range.start..range.end.min(rows.len());
        let row = |index: usize| {
            let is_cursor = cursor == Some(index);
            let Some(entry) = rows.entry_at(index) else {
                return RowView {
                    text: "..".to_owned(),
                    secondary: None,
                    icon: "row-parent",
                    kind: RowKind::Parent,
                    extension: String::new(),
                    size: String::new(),
                    date: String::new(),
                    is_marked: false,
                    is_hidden: false,
                    is_cursor,
                };
            };
            let read_only = || self.texts.get("panel.readOnly");
            let secondary = entry.secondary.as_deref().map(str::to_owned);
            RowView {
                text: entry.text(),
                secondary: secondary.or_else(|| entry.is_read_only.then(read_only)),
                icon: icon_of(entry.kind),
                kind: entry.kind,
                extension: entry.extension(),
                size: match entry.kind {
                    RowKind::File => entry
                        .size
                        .map(|size| self.formats.size(size))
                        .unwrap_or_default(),
                    _ => String::new(),
                },
                date: match entry.kind {
                    RowKind::Root => String::new(),
                    _ => self.formats.date(entry.mtime_ms),
                },
                is_marked: folder.marked.contains(&entry.name),
                is_hidden: entry.is_hidden,
                is_cursor,
            }
        };
        range.map(row).collect()
    }

    /// The lines of the text a panel shows.
    pub fn text_lines(&self, side: Side, range: Range<usize>) -> Vec<String> {
        let view = self.file_texts.get(&self.workspace.panel(side).active().id);
        let Some(Ok(lines)) = view.and_then(|view| view.content.as_ref()) else {
            return Vec::new();
        };
        let range = range.start..range.end.min(lines.len());
        range
            .map(|index| lines.line(index).replace('\t', "    "))
            .collect()
    }

    pub fn status(&self, side: Side) -> StatusView {
        let id = &self.workspace.panel(side).active().id;
        let Some(view) = self.folders.get(id) else {
            return StatusView {
                text: String::new(),
                filter: None,
            };
        };
        let filter = view.filter.clone();
        let items = view.rows().entry_count() as u64;
        let text = match &view.listing {
            Listing::Loading => self.texts.get("panel.loading"),
            Listing::Failed(_) => self.texts.get("panel.cannotList"),
            Listing::Ready if view.marked.count > 0 => {
                let marked = view.marked.count as u64;
                let values = [
                    ("selected", &*count(marked)),
                    ("total", &*count(items)),
                    ("size", &*self.formats.size(view.marked.bytes)),
                ];
                self.texts.plural("panel.selection", marked, &values)
            }
            Listing::Ready if filter.is_some() => {
                let all = view.all().entry_count() as u64;
                self.texts
                    .plural("panel.itemsOf", all, &[("shown", &count(items))])
            }
            Listing::Ready if items == 0 => self.texts.get(if view.place.is_none() {
                "panel.noRoots"
            } else {
                "panel.empty"
            }),
            Listing::Ready => self.texts.plural("panel.items", items, &[]),
        };
        StatusView { text, filter }
    }
}

const fn icon_of(kind: RowKind) -> &'static str {
    match kind {
        RowKind::Root => "row-root",
        RowKind::Parent => "row-parent",
        RowKind::Directory => "row-folder",
        RowKind::File => "row-file",
        RowKind::Symlink => "row-symlink",
        RowKind::Other => "row-other",
    }
}
