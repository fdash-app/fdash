//! The bars of a text on the grid. A file that is loaded whole tells how many rows it has; the place in any other one is
//! told by the shared logic.

use fdash_text_model::{LoadedBlock, TextAct};

use crate::wrap::columns_of;
use crate::{GridViewer, number};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAxis {
    Down,
    Across,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BarAct {
    /// The thumb was dragged to this part of its way.
    Drag(f64),
    /// The thumb was let go.
    Drop,
    /// The bar was pressed beside the thumb.
    Page { forward: bool },
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarView {
    /// How far through the text it is, from 0 to 1.
    pub position: f64,
    /// Which part of the text is seen; a file that is not loaded whole does not tell.
    pub share: Option<f64>,
    /// What the position is called while the thumb is held.
    pub label: Option<String>,
}

impl GridViewer {
    pub(super) fn move_bar(&mut self, axis: TextAxis, act: BarAct) {
        match (act, axis) {
            (BarAct::Drop, _) => {
                self.held = None;
                self.text.act(TextAct::BarHeld(None));
            }
            (BarAct::Page { forward }, _) => {
                let way = if forward { 1.0 } else { -1.0 };
                if axis == TextAxis::Down {
                    self.scroll_by(way * self.page());
                } else {
                    let left = self.left + way * number(self.text_columns());
                    self.left = left.clamp(0.0, self.most_left());
                }
            }
            (BarAct::Drag(position), TextAxis::Across) => {
                self.held = Some((axis, position));
                self.left = position.clamp(0.0, 1.0) * self.most_left();
            }
            (BarAct::Drag(position), TextAxis::Down) if self.text.is_whole() => {
                self.held = Some((axis, position));
                self.scroll_to(position * (self.total() - self.height).max(0.0));
            }
            (BarAct::Drag(position), TextAxis::Down) => {
                self.text.act(TextAct::BarHeld(Some(position)));
            }
        }
    }

    fn held_at(&self, axis: TextAxis) -> Option<f64> {
        let held = self.held.filter(|(held, _)| *held == axis);
        held.map(|(_, position)| position)
    }

    pub(super) fn down(&self, of_file: Option<fdash_text_model::BarView>) -> Option<BarView> {
        if let Some(view) = of_file {
            return Some(BarView {
                position: view.position,
                share: None,
                label: view.label,
            });
        }
        let most = self.total() - self.height;
        (most > 0.0 && self.text.is_whole()).then(|| BarView {
            position: self
                .held_at(TextAxis::Down)
                .unwrap_or(self.scrolled() / most),
            share: Some(self.height / self.total()),
            label: None,
        })
    }

    pub(super) fn across(&self) -> Option<BarView> {
        let most = self.most_left();
        let widest = most + number(self.text_columns());
        (most > 0.0).then(|| BarView {
            position: self.held_at(TextAxis::Across).unwrap_or(self.left / most),
            share: Some(1.0 - most / widest),
            label: None,
        })
    }

    /// How far the text can be scrolled across.
    pub(super) fn most_left(&self) -> f64 {
        if self.columns.is_some() {
            return 0.0;
        }
        let widths = self.text.blocks().map(|loaded| self.widest_of(loaded));
        let widest = widths.max().unwrap_or_default();
        number(widest.saturating_sub(self.text_columns()))
    }

    fn widest_of(&self, loaded: &LoadedBlock) -> usize {
        let rows = self.rows(loaded.id).iter();
        let columns = rows.map(|row| columns_of(row.bytes_in(&loaded.block), self.text.encoding()));
        columns.max().unwrap_or_default()
    }
}
