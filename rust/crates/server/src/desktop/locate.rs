//! Answers the app where an item is on this machine (ADR-0062).

use fdash_application::use_cases::LocateItem;
use fdash_contracts::{
    DesktopLinkClientMessageItemLocate, DesktopLinkCoreMessage, DesktopLinkCoreMessageItemLocated,
    DesktopLinkCoreMessageItemLocatedKind as Kind, DesktopLinkCoreMessageItemRefused,
    DesktopLinkCoreMessageItemRefusedReason as Reason,
};
use fdash_core_api::wire::from_path_dto;
use fdash_domain::{DomainErrorCode, UserIdentity};

pub(super) async fn locate(
    items: &LocateItem,
    asked: DesktopLinkClientMessageItemLocate,
) -> DesktopLinkCoreMessage {
    let id = asked.id;
    let found = match from_path_dto(&asked.path) {
        Ok(path) => items.execute(&UserIdentity::owner(), &path).await,
        Err(error) => Err(error),
    };
    match found {
        Ok(item) => DesktopLinkCoreMessage::ItemLocated(DesktopLinkCoreMessageItemLocated {
            id,
            os_path: item.os_path.as_str().into(),
            kind: if item.is_folder {
                Kind::Folder
            } else {
                Kind::File
            },
            may_run: item.may_run,
        }),
        Err(error) => DesktopLinkCoreMessage::ItemRefused(DesktopLinkCoreMessageItemRefused {
            id,
            reason: match error.code {
                DomainErrorCode::NotFound => Reason::Gone,
                DomainErrorCode::PermissionDenied => Reason::Denied,
                DomainErrorCode::Unsupported
                | DomainErrorCode::InvalidName
                | DomainErrorCode::ValidationError => Reason::Unsupported,
                _ => Reason::Failed,
            },
        }),
    }
}
