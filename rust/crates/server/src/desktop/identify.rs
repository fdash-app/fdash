//! Answers the app which items of fdash paths of the system are.

use std::ffi::OsStr;

use fdash_application::use_cases::IdentifyItems;
use fdash_contracts::{
    DesktopLinkClientMessageItemIdentify, DesktopLinkCoreMessage,
    DesktopLinkCoreMessageItemIdentified, DesktopLinkCoreMessageItemIdentifiedItemsItem as Item,
    DesktopLinkCoreMessageItemIdentifiedItemsItemFound as Found,
    DesktopLinkCoreMessageItemIdentifiedItemsItemRefused as Refused,
    DesktopLinkCoreMessageItemIdentifiedItemsItemRefusedReason as Reason,
};
use fdash_core_api::wire::to_path_dto;
use fdash_domain::{DomainErrorCode, UserIdentity};
use fdash_json::WireText;

pub(super) async fn identify(
    items: &IdentifyItems,
    asked: DesktopLinkClientMessageItemIdentify,
) -> DesktopLinkCoreMessage {
    let mut answers = Vec::with_capacity(asked.os_paths.len());
    for text in &asked.os_paths {
        answers.push(one(items, text).await);
    }
    DesktopLinkCoreMessage::ItemIdentified(DesktopLinkCoreMessageItemIdentified {
        id: asked.id,
        items: answers,
    })
}

async fn one(items: &IdentifyItems, text: &WireText) -> Item {
    let refused = |reason| Item::Refused(Refused { reason });
    // Half a pair names nothing that the core can reach on any system.
    let Some(os_path) = text.as_str().map(OsStr::new) else {
        return refused(Reason::Unsupported);
    };
    match items.execute(&UserIdentity::owner(), os_path).await {
        Ok(Some(path)) => Item::Found(Found {
            path: to_path_dto(&path),
        }),
        Ok(None) => refused(Reason::Outside),
        Err(error) => refused(match error.code {
            DomainErrorCode::NotFound | DomainErrorCode::NotADirectory => Reason::Gone,
            DomainErrorCode::PermissionDenied => Reason::Denied,
            DomainErrorCode::Unsupported
            | DomainErrorCode::OutsideRoot
            | DomainErrorCode::InvalidName
            | DomainErrorCode::ValidationError => Reason::Unsupported,
            _ => Reason::Failed,
        }),
    }
}
