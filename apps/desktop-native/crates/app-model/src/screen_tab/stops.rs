//! Where the focus can stand in a screen, in the order Tab goes through it. A table, a filter and a list of cards are one
//! place each: arrows move within them.

use fdash_contracts::ScreenElement;
use fdash_screen_model::arrange::{
    Block, arranged, blocks_of, footer_parts, is_covered, is_folded, stand_beside,
};
use fdash_screen_model::{Id, ScreenView, is_disabled};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spot {
    /// An element that takes keys.
    Part(Id),
    /// The title of a section that folds.
    Fold(Id),
    /// What puts a notice of fdash away.
    Notice(u64),
    /// Back from the details that cover the rest, or the button that closes a dialog without one of its own.
    Leave(Id),
}

/// `width`: of the tab, in rem.
pub fn stops(view: &ScreenView, width: f64) -> Vec<Spot> {
    let screen = &view.screen;
    let parts = arranged(screen);
    let mut found = Found {
        view,
        width,
        spots: Vec::new(),
    };
    if let Some(dialog) = parts.dialog {
        let children = screen.elements.dialog(&dialog);
        let children = children.map_or(&[][..], |dialog| dialog.children.as_slice());
        found.list(children);
        if !matches!(
            blocks_of(screen, children, false).last(),
            Some(Block::Buttons(_))
        ) {
            found.spots.push(Spot::Leave(dialog));
        }
        return found.spots;
    }
    let notices = view.notices.list().iter();
    let notices = notices.map(|one| Spot::Notice(fdash_screen_model::number_of(one)));
    found.spots.extend(notices);
    let root = screen.elements.root();
    found.list(root.map_or(&[], |root| &root.children));
    if let Some(footer) = parts.footer.filter(|_| !is_covered(screen, width)) {
        let parts = footer_parts(screen, &footer, width);
        found.list(&parts.texts);
        found.list(&parts.buttons);
    }
    found.spots
}

struct Found<'a> {
    view: &'a ScreenView,
    width: f64,
    spots: Vec<Spot>,
}

impl Found<'_> {
    /// Footers and dialogs have places of their own.
    fn list(&mut self, ids: &[Id]) {
        for id in ids {
            if let Some(element) = self.view.screen.elements.get(id) {
                self.one(id, element);
            }
        }
    }

    fn one(&mut self, id: &Id, element: &ScreenElement) {
        match element {
            ScreenElement::Section(section) => {
                if section.collapsed.is_some() {
                    self.spots.push(Spot::Fold(id.clone()));
                }
                self.list(section.actions.as_deref().unwrap_or_default());
                let folded = self.view.folded.get(id).copied();
                if !is_folded(section, folded, self.width) {
                    self.list(&section.children);
                }
            }
            ScreenElement::Split(split) => {
                let is_beside = stand_beside(self.width);
                let covers = |open: bool| !is_beside && open;
                let details = split.details.as_ref();
                if !details.is_some_and(|details| covers(details.open)) {
                    self.list(&split.main);
                }
                if let Some(details) = details.filter(|one| is_beside || one.open) {
                    if covers(details.open) {
                        self.spots.push(Spot::Leave(id.clone()));
                    }
                    self.list(details.actions.as_deref().unwrap_or_default());
                    self.list(&details.children);
                }
            }
            ScreenElement::Toolbar(toolbar) => self.list(&toolbar.children),
            ScreenElement::Banner(banner) => {
                self.list(banner.children.as_deref().unwrap_or_default());
            }
            ScreenElement::Progress(progress) if progress.cancellable => {
                self.spots.push(Spot::Part(id.clone()));
            }
            ScreenElement::Table(table) => {
                if table.row_count > 0 || table.empty.is_none() {
                    self.spots.push(Spot::Part(id.clone()));
                } else if let Some(fdash_contracts::ScreenElementTableEmpty::Title(empty)) =
                    &table.empty
                {
                    self.list(empty.children.as_deref().unwrap_or_default());
                }
            }
            ScreenElement::Button(_)
            | ScreenElement::Link(_)
            | ScreenElement::TextField(_)
            | ScreenElement::Checkbox(_)
            | ScreenElement::Select(_)
            | ScreenElement::Filter(_)
            | ScreenElement::Cards(_)
                if !is_disabled(element) =>
            {
                self.spots.push(Spot::Part(id.clone()));
            }
            _ => {}
        }
    }
}
