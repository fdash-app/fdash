//! What the screens of plugins remember for the user (ADR-0060).

use fdash_application::ports::RememberedChange;
use fdash_contracts::{
    PluginIdParams, PluginScreenParams, RememberOnScreenRequest, RememberedScreensDto,
    RememberedScreensItemsItem, RememberedScreensItemsItemDevice,
};
use fdash_domain::DeviceKind;

use super::{Handled, name};
use crate::dispatch::{Context, Input, Reply};

pub(super) async fn remember(api: &Context, mut input: Input) -> Handled {
    let RememberOnScreenRequest { values, names } = input.body()?;
    let change = RememberedChange { values, names };
    let PluginScreenParams { id, screen_id } = input.params()?;
    let remember = &api.use_cases.remember_on_screen;
    let (caller, screen_id) = (input.plugin_caller()?, name(&screen_id));
    let remembered = remember.execute(&caller, (&id, &screen_id), change);
    remembered.await?;
    Ok(Reply::empty())
}

pub(super) async fn forget_screen(api: &Context, mut input: Input) -> Handled {
    let PluginScreenParams { id, screen_id } = input.params()?;
    let forget = &api.use_cases.forget_on_screen;
    let (caller, screen_id) = (input.plugin_caller()?, name(&screen_id));
    let forgotten = forget.execute(&caller, (&id, &screen_id));
    forgotten.await?;
    Ok(Reply::empty())
}

pub(super) async fn list(api: &Context, mut input: Input) -> Handled {
    let id = input.params::<PluginIdParams>()?.id;
    let list = &api.use_cases.list_remembered;
    let places = list.execute(input.caller()?, &id).await?;
    let items = places.into_iter().map(|(screen_id, device)| {
        let device = match device {
            None => RememberedScreensItemsItemDevice::Computer,
            Some(DeviceKind::Phone) => RememberedScreensItemsItemDevice::Phone,
        };
        RememberedScreensItemsItem {
            screen_id: screen_id.into(),
            device,
        }
    });
    let items = items.collect();
    Ok(Reply::new(RememberedScreensDto { items }))
}

pub(super) async fn forget_all(api: &Context, mut input: Input) -> Handled {
    let id = input.params::<PluginIdParams>()?.id;
    let forget = &api.use_cases.forget_remembered;
    forget.execute(input.caller()?, &id).await?;
    Ok(Reply::empty())
}

#[cfg(test)]
mod tests {
    use fdash_application::use_cases::MAX_REMEMBERED_BYTES;
    use fdash_contracts::REMEMBERED_MAX_BYTES;

    #[test]
    fn the_core_and_the_sdk_have_the_same_limit() {
        assert_eq!(
            u64::try_from(MAX_REMEMBERED_BYTES),
            Ok(REMEMBERED_MAX_BYTES)
        );
    }
}
