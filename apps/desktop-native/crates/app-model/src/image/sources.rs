//! Which rendition of an image is asked for (`sources.ts` of the plugin).

use std::fmt;
use std::sync::Arc;

use super::fit::{Extent, fitted_edge, pixel_ratio, whole_edge};

/// The most a rendition may be asked at; the core makes none of that size, but its largest then.
const MOST_ASKED: f64 = 16_384.0;

/// The setting "Image size" of the plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SizeLevel {
    Small,
    Medium,
    Large,
    /// As large as it is drawn.
    #[default]
    Auto,
}

impl SizeLevel {
    /// Anything unknown is the usual one.
    pub fn from_text(text: &str) -> Self {
        match text {
            "small" => Self::Small,
            "medium" => Self::Medium,
            "large" => Self::Large,
            _ => Self::Auto,
        }
    }
}

/// The rendition size of a fitted picture, in device pixels.
pub fn fitted_size(level: SizeLevel, stage: Extent, ratio: f64, source: Option<Extent>) -> u64 {
    match level {
        SizeLevel::Small => 512,
        SizeLevel::Medium => 1024,
        SizeLevel::Large => 2048,
        SizeLevel::Auto => fitted_edge(stage, ratio, source),
    }
}

/// What the core says of the rendition of a file.
#[derive(Debug, Clone, PartialEq)]
pub enum OfferState {
    /// It can be read.
    There(Offer),
    /// It could not be made.
    Failed,
    /// Nothing makes renditions of such files.
    NoKind,
}

/// A rendition that can be read.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub token: String,
    /// The longest edge its size stands for.
    pub edge: u64,
    /// The size of the image itself, when the core knows it.
    pub source: Option<Extent>,
}

/// The bytes of an encoded picture; printed without them.
#[derive(Clone, PartialEq, Eq)]
pub struct PictureBytes(pub Arc<[u8]>);

impl fmt::Debug for PictureBytes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} bytes", self.0.len())
    }
}

/// A rendition that was read. A drawing keeps it decoded under its number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub number: u64,
    pub bytes: PictureBytes,
}

/// Whether a rendition offered before the image's size was known is of the wrong size for `wanted`: sizes double, so
/// at half of it a smaller one exists; or it is too small while the image is larger.
pub fn ask_again(wanted: u64, offer: &Offer) -> bool {
    if wanted * 2 <= offer.edge {
        return true;
    }
    let is_larger = |source: Extent| source.longest() > edge_length(offer.edge);
    wanted > offer.edge && offer.source.is_none_or(is_larger)
}

/// The rendition size the picture needs as it is drawn now: `fitted`, or its drawn edge.
pub fn needed_edge(scale: f64, fitted: Option<u64>, ratio: f64, source: Option<Extent>) -> u64 {
    if let Some(fitted) = fitted {
        return fitted;
    }
    let drawn = source.map(|source| source.longest() * scale * pixel_ratio(ratio));
    whole_edge(drawn.unwrap_or(MOST_ASKED).min(MOST_ASKED))
}

/// Whether a picture has fewer pixels than are needed; half a pixel is rounding.
pub fn is_too_small(needed: u64, picture: Extent) -> bool {
    edge_length(needed) > picture.longest() + 0.5
}

/// The size of the image once a rendition of it is there: a rendition is never enlarged, so one smaller than its size
/// is the whole image.
pub fn source_after(known: Option<Extent>, decoded: Extent, edge: u64) -> Option<Extent> {
    known.or_else(|| (decoded.longest() < edge_length(edge)).then_some(decoded))
}

#[expect(clippy::cast_precision_loss, reason = "sizes are at most 16,384")]
const fn edge_length(edge: u64) -> f64 {
    edge as f64
}
