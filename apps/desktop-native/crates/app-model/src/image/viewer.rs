//! The viewer of the images of a folder. [`ImageViewer::settle`] says what to ask, the answers come back to it, and a
//! drawing decodes the pictures it names. Pictures are held of three images at most: the shown one and one on each
//! side; what was drawn before a step goes when the next picture is decoded.

mod answers;

use std::sync::Weak;

use fdash_domain::{EntryName, VfsPath};

use super::fit::Extent;
use super::loading::{Loading, Trouble, Want};
use super::show::PlacedPicture;
use super::siblings::{Step, is_image_name, step_index};
use super::sources::{Picture, SizeLevel, fitted_size, is_too_small, needed_edge};
use super::zoom::{Zoom, saved_zoom};
use crate::listing::RowKind;
use crate::rows::Rows;

/// Where images are drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageStage {
    pub size: Extent,
    /// The device pixels of one of its pixels.
    pub ratio: f64,
}

/// A question to the core; the answer to it comes under its number.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ImageAsk {
    /// The images around the opened one, when no list shows them.
    Folder(VfsPath),
    Offer {
        ask: u64,
        path: VfsPath,
        edge: u64,
        with_facts: bool,
    },
    Picture {
        ask: u64,
        token: String,
    },
    /// Nobody waits for that answer any more.
    Cancel(u64),
}

/// An image beside the shown one, fetched ahead.
#[derive(Debug)]
struct Neighbour {
    name: EntryName,
    loading: Loading,
}

#[derive(Debug)]
pub(crate) struct ImageViewer {
    folder: VfsPath,
    pub(super) names: Vec<EntryName>,
    pub(super) at: usize,
    is_folder_asked: bool,
    /// The rows followed last, and whether the shown image is one of them.
    list: Option<Weak<[u32]>>,
    is_listed: bool,
    level: SizeLevel,
    pub(super) stage: Option<ImageStage>,
    pub(super) zoom: Zoom,
    /// The zoom the image was left at, until its own size is known: a scale is of that size.
    left: Option<Zoom>,
    /// The point of the image in the middle of the stage, as parts of its size.
    pub(super) middle: (f64, f64),
    /// The image's own size, once it is known.
    pub(super) source: Option<Extent>,
    shown: Option<Loading>,
    /// The size of the shown picture; nothing until it is decoded.
    pub(super) size: Option<Extent>,
    /// A larger rendition on its way.
    sharper: Option<Loading>,
    /// The core has no larger one.
    is_sharpest: bool,
    source_ask: Option<u64>,
    is_source_asked: bool,
    neighbours: Vec<Neighbour>,
    /// What was drawn before the step, until the new picture is decoded.
    pub(super) before: Option<PlacedPicture>,
    cancelled: Vec<u64>,
    last_ask: u64,
}

impl ImageViewer {
    /// `scale` is the zoom it was left at.
    pub fn new(path: &VfsPath, scale: Option<f64>, level: SizeLevel) -> Self {
        Self {
            folder: path.parent().unwrap_or_else(|| path.clone()),
            names: path.name().cloned().into_iter().collect(),
            at: 0,
            is_folder_asked: false,
            list: None,
            is_listed: false,
            level,
            stage: None,
            zoom: Zoom::Fit,
            left: Some(saved_zoom(scale)),
            middle: (0.5, 0.5),
            source: None,
            shown: None,
            size: None,
            sharper: None,
            is_sharpest: false,
            source_ask: None,
            is_source_asked: false,
            neighbours: Vec::new(),
            before: None,
            cancelled: Vec::new(),
            last_ask: 0,
        }
    }

    /// The image shown now.
    pub fn path(&self) -> VfsPath {
        self.path_at(self.at)
    }

    fn path_at(&self, at: usize) -> VfsPath {
        match self.names.get(at) {
            Some(name) => self.folder.child(name),
            None => self.folder.clone(),
        }
    }

    pub const fn set_level(&mut self, level: SizeLevel) {
        self.level = level;
    }

    /// The user zoomed: where the image was left does not matter any more.
    pub(super) const fn forget_left(&mut self) {
        self.left = None;
    }

    /// The scale to keep: nothing for a fitted image. `None` while it is not known what a scale is of.
    pub fn kept_scale(&self) -> Option<Option<f64>> {
        let is_known = self.source.is_some() && self.left.is_none();
        is_known.then_some(match self.zoom {
            Zoom::Fit => None,
            Zoom::Scale(scale) => Some(scale),
        })
    }

    /// What zoom works in: the image's own size, else the picture's.
    pub(super) fn natural(&self) -> Option<Extent> {
        self.source.or(self.size)
    }

    pub(super) fn scale(&self) -> Option<f64> {
        Some(self.zoom.scale(self.natural()?, self.stage?.size))
    }

    pub(super) fn trouble(&self) -> Option<&Trouble> {
        self.shown.as_ref()?.trouble()
    }

    pub(super) fn picture(&self) -> Option<&Picture> {
        self.shown.as_ref()?.picture()
    }

    /// The picture a drawing has not decoded yet.
    pub(super) fn awaited(&self) -> Option<&Picture> {
        match self.size {
            None => self.picture(),
            Some(_) => self.sharper.as_ref()?.picture(),
        }
    }

    fn fitted(&self, stage: ImageStage, source: Option<Extent>) -> u64 {
        fitted_size(self.level, stage.size, stage.ratio, source)
    }

    /// The rendition size the image needs as it is drawn now.
    fn needed(&self, stage: ImageStage) -> Option<u64> {
        let fitted = (self.zoom == Zoom::Fit).then(|| self.fitted(stage, self.source));
        Some(needed_edge(self.scale()?, fitted, stage.ratio, self.source))
    }

    /// Whether the zoom shows more pixels than any rendition has.
    pub(super) fn is_past_largest(&self) -> bool {
        let needed = self.stage.and_then(|stage| self.needed(stage));
        let is_small = |(needed, size)| is_too_small(needed, size);
        let is_soft = needed.zip(self.size).is_some_and(is_small);
        self.is_sharpest && is_soft && self.zoom != Zoom::Fit
    }

    /// Whether a larger rendition than the drawn one can exist and is needed.
    fn wants_sharper(&self, stage: ImageStage) -> Option<u64> {
        let size = self.size.filter(|_| !self.is_sharpest)?;
        let is_whole = self
            .source
            .is_some_and(|source| source.longest() <= size.longest() + 0.5);
        self.needed(stage)
            .filter(|needed| !is_whole && is_too_small(*needed, size))
    }

    /// Brings what is asked in line with what is shown.
    pub fn settle(&mut self) -> Vec<ImageAsk> {
        let mut asks: Vec<_> = self.cancelled.drain(..).map(ImageAsk::Cancel).collect();
        if !self.is_folder_asked {
            self.is_folder_asked = true;
            asks.push(ImageAsk::Folder(self.folder.clone()));
        }
        let Some(stage) = self.stage else {
            return asks;
        };
        if self.source.is_some()
            && let Some(left) = self.left.take()
        {
            self.zoom = left;
        }
        // The opened image: its size decides what a stored zoom means.
        let edge = self.fitted(stage, None);
        self.shown.get_or_insert_with(|| Loading::new(edge, true));
        if self.sharper.is_none()
            && let Some(needed) = self.wants_sharper(stage)
        {
            self.sharper = Some(Loading::exactly(needed));
        }
        if self.trouble().is_some() {
            self.before = None;
        }
        if self.size.is_some() || self.trouble().is_some() {
            self.fetch_neighbours(edge);
        }
        let path = self.path();
        let last = &mut self.last_ask;
        for loading in self.shown.iter_mut().chain(&mut self.sharper) {
            asks.extend(ask(loading, &path, last));
        }
        for neighbour in &mut self.neighbours {
            let path = self.folder.child(&neighbour.name);
            asks.extend(ask(&mut neighbour.loading, &path, last));
        }
        if self.size.is_some() && self.source.is_none() && !self.is_source_asked {
            // The core learned it when it made the rendition.
            self.is_source_asked = true;
            self.last_ask += 1;
            self.source_ask = Some(self.last_ask);
            asks.push(ImageAsk::Offer {
                ask: self.last_ask,
                path,
                edge,
                with_facts: false,
            });
        }
        asks
    }

    /// The images beside the shown one, which are fetched once it is drawn: they never slow it down.
    fn beside(&self) -> impl Iterator<Item = &EntryName> {
        let before = self.at.checked_sub(1).and_then(|at| self.names.get(at));
        self.names.get(self.at + 1).into_iter().chain(before)
    }

    fn fetch_neighbours(&mut self, edge: u64) {
        let missing: Vec<_> = self
            .beside()
            .filter(|name| !self.neighbours.iter().any(|held| held.name == **name))
            .cloned()
            .collect();
        let new = missing.into_iter().map(|name| Neighbour {
            name,
            loading: Loading::new(edge, false),
        });
        self.neighbours.extend(new);
    }

    /// Lets go of what is no longer beside the shown image.
    fn keep_beside(&mut self) {
        let beside: Vec<_> = self.beside().cloned().collect();
        let is_beside = |held: &Neighbour| beside.contains(&held.name);
        let (kept, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut self.neighbours)
            .into_iter()
            .partition(is_beside);
        self.neighbours = kept;
        let asked = gone.iter().filter_map(|held| held.loading.asked());
        self.cancelled.extend(asked);
    }

    /// Steps through the images as a list has them, and anew when it has others or another order.
    pub fn follow(&mut self, rows: &Rows) {
        self.is_folder_asked = true;
        let is_known = |mark: &Weak<[u32]>| rows.is_marked_by(mark);
        if !self.list.as_ref().is_some_and(is_known) {
            self.list = Some(rows.mark());
            self.listed(rows);
        }
    }

    /// The images of the folder; when the shown one is not among them, those known before stay.
    pub fn listed(&mut self, rows: &Rows) {
        let images = rows
            .shown()
            .filter(|entry| entry.kind == RowKind::File && is_image_name(&entry.text()));
        let names: Vec<_> = images.map(|entry| entry.name.clone()).collect();
        let shown = self.names.get(self.at);
        let at = names.iter().position(|name| Some(name) == shown);
        self.is_listed = at.is_some();
        if let Some(at) = at {
            self.names = names;
            self.at = at;
            self.keep_beside();
        }
    }

    pub(super) fn step(&mut self, step: Step) {
        let to = step_index(self.at, self.names.len(), step);
        let (Some(to), Some(name)) = (
            to.filter(|to| *to != self.at),
            self.names.get(self.at).cloned(),
        ) else {
            return;
        };
        self.before = self.placed().or(self.before.take());
        self.drop_extras();
        if let Some(loading) = self.shown.take() {
            self.neighbours.push(Neighbour { name, loading });
        }
        self.at = to;
        if !self.is_listed {
            // The list may have this one.
            self.list = None;
        }
        let next = self.names.get(to).cloned();
        let held = self
            .neighbours
            .iter()
            .position(|held| Some(&held.name) == next.as_ref());
        let held = held.map(|at| self.neighbours.swap_remove(at).loading);
        self.show(held);
        self.keep_beside();
    }

    /// Shows the image from its beginning, fitted; `held` is what is there of it already.
    fn show(&mut self, held: Option<Loading>) {
        self.zoom = Zoom::Fit;
        self.left = None;
        self.middle = (0.5, 0.5);
        self.size = None;
        self.source = held.as_ref().and_then(Loading::source);
        self.is_sharpest = false;
        self.is_source_asked = false;
        let stage = self.stage;
        let new = || {
            let edge = self.fitted(stage?, None);
            Some(Loading::new(edge, false))
        };
        self.shown = held.or_else(new);
    }

    /// Reads the shown image once more.
    pub(super) fn retry(&mut self) {
        self.drop_extras();
        self.show(None);
    }

    fn drop_extras(&mut self) {
        let sharper = self.sharper.take();
        self.cancelled
            .extend(sharper.and_then(|sharper| sharper.asked()));
        self.cancelled.extend(self.source_ask.take());
    }
}

fn ask(loading: &mut Loading, path: &VfsPath, last: &mut u64) -> Option<ImageAsk> {
    let ask = *last + 1;
    let wanted = loading.next(ask)?;
    *last = ask;
    Some(match wanted {
        Want::Offer { edge, with_facts } => ImageAsk::Offer {
            ask,
            path: path.clone(),
            edge,
            with_facts,
        },
        Want::Picture { token } => ImageAsk::Picture { ask, token },
    })
}
