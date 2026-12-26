//! The decoded pictures on screen. They are decoded away from the drawing thread and let go, with their copy on the
//! graphics card, as soon as no image shows them.

use std::collections::HashMap;
use std::sync::Arc;

use fdash_app_model::image::{Extent, ImageAct, ImageBody, Picture};
use fdash_app_model::view::BodyView;
use fdash_app_model::{Event, Side};
use gpui::{AppContext as _, Context, Image, ImageFormat, RenderImage, SvgRenderer, Task, Window};

use crate::views::Root;

enum Held {
    /// Ends when it is dropped.
    Decoding {
        _task: Task<()>,
    },
    Decoded(Arc<RenderImage>),
    Broken,
}

/// By the number the model gives a picture.
#[derive(Default)]
pub struct Pictures(HashMap<u64, Held>);

impl Pictures {
    pub fn get(&self, number: u64) -> Option<Arc<RenderImage>> {
        match self.0.get(&number)? {
            Held::Decoded(image) => Some(Arc::clone(image)),
            _ => None,
        }
    }
}

/// The formats renditions come in, by their first bytes.
fn format_of(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some(ImageFormat::Webp)
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some(ImageFormat::Jpeg)
    } else if bytes.starts_with(b"\x89PNG") {
        Some(ImageFormat::Png)
    } else {
        None
    }
}

pub(crate) fn decode(bytes: &[u8], svg: SvgRenderer) -> Option<Arc<RenderImage>> {
    let image = Image::from_bytes(format_of(bytes)?, bytes.to_vec());
    image.to_image_data(svg).ok()
}

fn size_of(image: &RenderImage) -> Extent {
    let size = image.size(0);
    Extent::new(f64::from(size.width.0), f64::from(size.height.0))
}

impl Root {
    /// Decodes what the shown images need and lets go of the rest.
    pub(crate) fn follow_pictures(
        &mut self,
        bodies: &[(Side, BodyView)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let images = || {
            bodies.iter().filter_map(|(side, body)| match body {
                BodyView::Image(image) => Some((*side, &**image)),
                _ => None,
            })
        };
        let shown = |body: &ImageBody, number: u64| {
            let drawn = body.drawn.as_ref().map(|drawn| drawn.picture.number);
            let awaited = body.awaited.as_ref().map(|picture| picture.number);
            [drawn, awaited].contains(&Some(number))
        };
        let gone = self
            .pictures
            .0
            .extract_if(|number, _| !images().any(|(_, body)| shown(body, *number)));
        for (_, held) in gone {
            if let Held::Decoded(image) = held {
                // Fails only for a window that is closed.
                let _ = window.drop_image(image);
            }
        }
        for (side, body) in images() {
            let Some(picture) = &body.awaited else {
                continue;
            };
            let size = match self.pictures.0.get(&picture.number) {
                None => {
                    self.decode(side, picture, cx);
                    continue;
                }
                Some(Held::Decoding { .. }) => continue,
                Some(Held::Decoded(image)) => Some(size_of(image)),
                Some(Held::Broken) => None,
            };
            let number = picture.number;
            let act = ImageAct::Decoded { number, size };
            self.send(Event::Image { side, act }, cx);
        }
    }

    fn decode(&mut self, side: Side, picture: &Picture, cx: &Context<Self>) {
        let number = picture.number;
        let bytes = Arc::clone(&picture.bytes.0);
        let svg = cx.svg_renderer();
        let task = cx.spawn(async move |root, cx| {
            let decoded = cx.background_spawn(async move { decode(&bytes, svg) });
            let decoded = decoded.await;
            // The window may be closed by then.
            let _ = root.update(cx, |root, cx| {
                let size = decoded.as_deref().map(size_of);
                let held = decoded.map_or(Held::Broken, Held::Decoded);
                root.pictures.0.insert(number, held);
                let act = ImageAct::Decoded { number, size };
                root.send(Event::Image { side, act }, cx);
            });
        });
        let held = Held::Decoding { _task: task };
        self.pictures.0.insert(number, held);
    }
}
