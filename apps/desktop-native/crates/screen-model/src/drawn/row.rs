//! A row of a table as it is drawn, with what the user typed in its cells.

use fdash_contracts::{ScreenRowCellsItem, ScreenRowSelected, ScreenTone};

use super::words::{Say, problem_text};
use crate::arrange::{ColumnAway, TableRoom};
use crate::described::Id;
use crate::session::ScreenView;
use crate::typed::{At, CellPlace, DraftValue};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CellView {
    pub text: String,
    /// A second line; at the end of a heading.
    pub info: Option<String>,
    pub tone: Option<ScreenTone>,
    /// The value before a change.
    pub was: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RowView {
    /// One for each column.
    pub cells: Vec<CellView>,
    /// The columns without a place of their own, in one line.
    pub below: String,
    pub is_heading: bool,
    /// `None`: it cannot be selected. A group of rows may be selected in part.
    pub ticked: Option<Ticked>,
    pub level: u64,
    pub collapsed: Option<bool>,
    pub has_actions: bool,
    /// What an action of it failed with.
    pub problem: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ticked {
    No,
    Some,
    Yes,
}

/// `None`: the row is not known yet.
pub fn row_view(
    view: &ScreenView,
    id: &Id,
    at: i64,
    room: &TableRoom,
    say: Say<'_>,
) -> Option<RowView> {
    let table = view.screen.elements.table(id)?;
    let row = view.screen.row(id, at)?;
    let cells = table.columns.iter().enumerate().map(|(at, column)| {
        let mut cell = match row.cells.get(at) {
            None => CellView::default(),
            Some(ScreenRowCellsItem::Text(text)) => CellView {
                text: text.to_string_lossy().into_owned(),
                ..CellView::default()
            },
            Some(ScreenRowCellsItem::ScreenCell(cell)) => CellView {
                text: cell.text.to_string_lossy().into_owned(),
                info: owned(cell.info.as_ref()),
                tone: cell.tone,
                was: owned(cell.was.as_ref()),
                error: owned(cell.error.as_ref()),
            },
        };
        let draft = view.drafts.get(&At::Cell(CellPlace {
            table: id.clone(),
            row: row.key.clone(),
            column: column.key.clone(),
        }));
        if let Some(draft) = draft {
            if let DraftValue::Text(text) = &draft.value {
                cell.text = text.to_string_lossy().into_owned();
            }
            let problem = draft.problem.as_ref();
            cell.error = problem
                .map(|problem| problem_text(problem, say))
                .or(cell.error);
        }
        cell
    });
    let cells: Vec<CellView> = cells.collect();
    let actions = row.actions.as_deref().unwrap_or_default();
    let has_menu = table.menu.as_ref().is_some_and(|menu| !menu.is_empty());
    let columns = || table.columns.iter().zip(&cells);
    let away = |key| room.away.get(key);
    let has_below = room.away.values().any(|away| *away == ColumnAway::Below);
    let infos = columns().filter(|(column, _)| has_below && away(&column.key).is_none());
    let infos = infos.filter_map(|(_, cell)| cell.info.clone());
    let others = columns().filter(|(column, cell)| {
        away(&column.key) == Some(&ColumnAway::Below) && !cell.text.is_empty()
    });
    let others = others.map(|(column, cell)| {
        let title = column.title.to_string_lossy();
        format!("{title} {}", cell.text)
    });
    let below: Vec<String> = infos.chain(others).collect();
    Some(RowView {
        below: below.join(" · "),
        is_heading: row.heading,
        ticked: row.selected.as_ref().map(|selected| match selected {
            ScreenRowSelected::Bool(true) => Ticked::Yes,
            ScreenRowSelected::Bool(false) => Ticked::No,
            ScreenRowSelected::Values(_) => Ticked::Some,
        }),
        level: row.level.unwrap_or_default(),
        collapsed: row.collapsed,
        has_actions: !actions.is_empty() || has_menu && row.selected.is_some(),
        problem: owned(actions.iter().find_map(|action| action.error.as_ref())),
        cells,
    })
}

fn owned(text: Option<&fdash_contracts::WireText>) -> Option<String> {
    text.map(|text| text.to_string_lossy().into_owned())
}
