//! The questions about the renditions of an image (ADR-0034) and how their answers are read.

use fdash_contracts::{
    FileHintsBody, FileHintsBodyItemsItem, FileHintsResponse, FormValueDto, PixelSizeDto,
    PluginSettingsResponseDto, RenditionHintDto, RenditionHintState, RouteName, Wire as _,
};
use fdash_domain::VfsPath;

use super::{CoreFailure, CoreReply, CoreRequest};
use crate::image::{Extent, Offer, OfferState, SizeLevel};
use crate::path_dto::to_dto;
use crate::text::ContentRequest;

/// The plugin that shows images in the web app; its setting says how sharp they are.
pub(super) const IMAGE_VIEWER: &str = "image-viewer";

pub(super) fn offer_request(path: &VfsPath, edge: u64, with_facts: bool) -> CoreRequest {
    let item = FileHintsBodyItemsItem {
        path: to_dto(path),
        probe: None,
        any_type: None,
        rendition: Some(true),
        facts: with_facts.then_some(true),
    };
    let body = FileHintsBody {
        items: vec![item],
        edge,
    };
    CoreRequest::Route {
        route: RouteName::FileHints,
        params: None,
        query: None,
        body: Some(body.to_json()),
        base_revision: None,
        idempotency_key: None,
    }
}

pub(super) fn picture_request(token: &str) -> CoreRequest {
    CoreRequest::Content(ContentRequest {
        path: "/fs/rendition",
        query: vec![("token", token.to_owned())],
        range: None,
    })
}

pub(super) fn offer_of(answer: FileHintsResponse) -> Result<CoreReply, CoreFailure> {
    let hint = answer.items.into_iter().next();
    let hint = hint.ok_or_else(|| CoreFailure::protocol("there is no answer for the file"))?;
    if let Some(code) = hint.error {
        return Err(CoreFailure {
            code: code.to_string_lossy().into_owned(),
            ..CoreFailure::default()
        });
    }
    let state = hint.rendition.map_or(OfferState::NoKind, state_of);
    Ok(CoreReply::ImageOffer(state))
}

fn state_of(hint: RenditionHintDto) -> OfferState {
    match (hint.state, hint.token, hint.edge) {
        (RenditionHintState::Failed, ..) => OfferState::Failed,
        (_, Some(token), Some(edge)) => OfferState::There(Offer {
            token: token.to_string_lossy().into_owned(),
            edge,
            source: hint.pixel_size.map(extent_of),
        }),
        _ => OfferState::NoKind,
    }
}

#[expect(clippy::cast_precision_loss, reason = "at most 65,535")]
const fn extent_of(size: PixelSizeDto) -> Extent {
    Extent::new(size.width as f64, size.height as f64)
}

pub(super) fn level_of(answer: PluginSettingsResponseDto) -> CoreReply {
    CoreReply::ImageLevel(match answer.values.get("imageSize") {
        Some(FormValueDto::Text(level)) => SizeLevel::from_text(&level.to_string_lossy()),
        _ => SizeLevel::default(),
    })
}
