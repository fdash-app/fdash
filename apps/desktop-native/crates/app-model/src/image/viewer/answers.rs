//! What comes back to an image: offers and pictures of the core, and the sizes a drawing decoded.

use super::super::fit::Extent;
use super::super::loading::{Loading, Trouble};
use super::super::sources::{OfferState, Picture, PictureBytes, fitted_size, source_after};
use super::super::zoom::Zoom;
use super::ImageViewer;

impl ImageViewer {
    fn asked_by(&mut self, ask: u64) -> Option<&mut Loading> {
        let neighbours = self.neighbours.iter_mut().map(|held| &mut held.loading);
        self.shown
            .iter_mut()
            .chain(&mut self.sharper)
            .chain(neighbours)
            .find(|loading| loading.asked() == Some(ask))
    }

    /// Takes what the core has of an image.
    pub fn offered(&mut self, ask: u64, result: Result<OfferState, Trouble>) {
        if self.source_ask == Some(ask) {
            self.source_ask = None;
            if let Ok(OfferState::There(offer)) = result {
                self.set_source(offer.source);
            }
            return;
        }
        let (level, Some(stage)) = (self.level, self.stage) else {
            return;
        };
        let is_sharper = self.sharper.as_ref().and_then(Loading::asked) == Some(ask);
        let wanted = |source| fitted_size(level, stage.size, stage.ratio, source);
        if let Some(loading) = self.asked_by(ask) {
            loading.offered(result, wanted);
        }
        let edge = |loading: &Option<Loading>| loading.as_ref().and_then(Loading::edge);
        if is_sharper && edge(&self.sharper) <= edge(&self.shown) {
            self.sharper = None;
            self.is_sharpest = true;
        }
        self.settle_sharper();
        if self.source.is_none() {
            self.set_source(self.shown.as_ref().and_then(Loading::source));
        }
    }

    /// Takes a picture; `number` is not used for another one.
    pub fn read(&mut self, ask: u64, number: u64, result: Result<PictureBytes, Trouble>) {
        if let Some(loading) = self.asked_by(ask) {
            loading.read(result.map(|bytes| Picture { number, bytes }));
        }
        self.settle_sharper();
    }

    /// A larger rendition that cannot be had leaves the drawn one.
    fn settle_sharper(&mut self) {
        let is_lost = self
            .sharper
            .as_ref()
            .is_some_and(|sharper| sharper.trouble().is_some());
        if is_lost {
            self.sharper = None;
            self.is_sharpest = true;
        }
    }

    /// A drawing decoded a picture, or could not.
    pub(in crate::image) fn decoded(&mut self, number: u64, size: Option<Extent>) {
        if self
            .awaited()
            .is_none_or(|picture| picture.number != number)
        {
            return;
        }
        let Some(size) = size else {
            if self.size.is_some() {
                self.sharper = None;
                self.is_sharpest = true;
            } else if let Some(shown) = &mut self.shown {
                shown.fail(Trouble::Damaged);
            }
            return;
        };
        if self.size.is_some() {
            self.shown = self.sharper.take();
        }
        self.before = None;
        let before = self.natural();
        self.size = Some(size);
        let edge = self.shown.as_ref().and_then(Loading::edge);
        let source = source_after(self.source, size, edge.unwrap_or_default());
        self.rebase(before, source);
        self.source = source;
    }

    fn set_source(&mut self, source: Option<Extent>) {
        if source.is_some() {
            self.rebase(self.natural(), source);
            self.source = source;
        }
    }

    /// Keeps the drawn size of a chosen scale when what the scale is of changes; 100 % stays 100 %.
    fn rebase(&mut self, before: Option<Extent>, after: Option<Extent>) {
        if let (Zoom::Scale(scale), Some(before), Some(after)) =
            (self.zoom, before, after.or(self.size))
            && scale != 1.0
            && after.width > 0.0
        {
            self.zoom = Zoom::Scale(scale * before.width / after.width);
        }
    }
}
