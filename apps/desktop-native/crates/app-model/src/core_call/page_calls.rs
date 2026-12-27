//! What a plugin's page asks the core through the app, and what the app asks about plugins.

use fdash_contracts::{
    FileHintsBody, FileHintsBodyItemsItem, FileHintsResponse, FrameFileUrlResult, FrameRendition,
    InvokePluginCommandRequestDto, Json, ListPluginsResponse, OpenPluginScreenRequest,
    PluginFileUrlResponse, PluginSettingsPatchDto, PluginSettingsResponseDto, Record,
    RenditionHintState, RouteName, SendScreenMessagesRequest, SetPluginDataRequest,
    StartPluginTaskRequest, VfsPathDto, Wire as _, WireText,
};

use super::exchange::parse;
use super::{CoreFailure, CoreReply, CoreRequest, PluginAsk, ScreenAsk};
use crate::page::{DataCall, PAGE_API, PageAsk, encoded};
use crate::path_dto::{from_dto, to_dto};

/// A JSON route with its parts, all but the route left out until they are given.
struct Route {
    route: RouteName,
    params: Vec<(&'static str, WireText)>,
    query: Vec<(&'static str, WireText)>,
    body: Option<Json>,
    base_revision: Option<u64>,
}

impl Route {
    fn new(route: RouteName) -> Self {
        Self {
            route,
            params: Vec::new(),
            query: Vec::new(),
            body: None,
            base_revision: None,
        }
    }

    fn param(mut self, name: &'static str, value: impl Into<WireText>) -> Self {
        self.params.push((name, value.into()));
        self
    }

    fn query(mut self, name: &'static str, value: Option<WireText>) -> Self {
        self.query.extend(value.map(|value| (name, value)));
        self
    }

    fn body(mut self, body: Json) -> Self {
        self.body = Some(body);
        self
    }

    /// `key` for a change.
    fn request(self, key: Option<&str>) -> CoreRequest {
        let fields = |fields: Vec<(&str, WireText)>| -> Option<Record<WireText>> {
            (!fields.is_empty()).then(|| fields.into_iter().collect())
        };
        CoreRequest::Route {
            route: self.route,
            params: fields(self.params),
            query: fields(self.query),
            body: self.body,
            base_revision: self.base_revision,
            idempotency_key: key.map(str::to_owned),
        }
    }
}

/// The request of a question of this file, `key` naming it when it changes something.
pub(super) fn request(ask: &PluginAsk, key: &str) -> CoreRequest {
    let route = |route, plugin: &str| Route::new(route).param("id", plugin);
    match ask {
        PluginAsk::List => Route::new(RouteName::ListPlugins).request(None),
        PluginAsk::Settings(plugin) => route(RouteName::GetPluginSettings, plugin).request(None),
        PluginAsk::SaveSettings {
            plugin,
            revision,
            values,
        } => {
            let values = values.iter().cloned();
            let patch = PluginSettingsPatchDto {
                values: values.map(|(id, value)| (id, Some(value))).collect(),
            };
            let mut route = route(RouteName::UpdatePluginSettings, plugin).body(patch.to_json());
            route.base_revision = Some(*revision);
            route.request(Some(key))
        }
        PluginAsk::RunCommand {
            plugin,
            command,
            selection,
            folder,
        } => {
            let body = InvokePluginCommandRequestDto {
                selection: selection.iter().map(to_dto).collect(),
                cwd: folder.as_ref().map(to_dto),
                layout: "dual".into(),
                pointer: "fine".into(),
            };
            route(RouteName::InvokePluginCommand, plugin)
                .param("commandId", command.as_str())
                .body(body.to_json())
                .request(Some(key))
        }
        PluginAsk::CancelForm { plugin, form } => route(RouteName::CancelPluginForm, plugin)
            .param("formId", form.as_str())
            .request(Some(key)),
        PluginAsk::Plan(plan) => route(RouteName::GetPlan, plan).request(None),
        PluginAsk::DiscardPlan(plan) => route(RouteName::DiscardPlan, plan).request(Some(key)),
        PluginAsk::OfPage { plugin, ask } => of_page(plugin, ask, key),
        PluginAsk::OfScreen {
            plugin,
            screen,
            session,
            ask,
        } => {
            let of_screen = |name| route(name, plugin).param("screenId", screen.as_str());
            let session = session.clone();
            match ask {
                ScreenAsk::Open(opening) => {
                    let opening = opening.clone();
                    let body = OpenPluginScreenRequest { session, opening };
                    of_screen(RouteName::OpenPluginScreen).body(body.to_json())
                }
                ScreenAsk::Send(messages) => {
                    let messages = messages.clone();
                    let body = SendScreenMessagesRequest { session, messages };
                    of_screen(RouteName::SendScreenMessages).body(body.to_json())
                }
                ScreenAsk::Close => {
                    of_screen(RouteName::ClosePluginScreen).query("session", Some(session.into()))
                }
            }
            .request(Some(key))
        }
    }
}

fn of_page(plugin: &str, ask: &PageAsk, key: &str) -> CoreRequest {
    let of_plugin = |route| Route::new(route).param("id", plugin);
    let at = |path: &VfsPathDto| from_dto(path).ok().map(|path| path.to_string().into());
    match ask {
        PageAsk::ListDirectory { path, cursor } => Route::new(RouteName::ListDirectory)
            .query("path", at(path))
            .query("cursor", cursor.clone())
            .request(None),
        PageAsk::Stat(path) => Route::new(RouteName::Stat)
            .query("path", at(path))
            .request(None),
        PageAsk::FileUrl(path) => of_plugin(RouteName::PluginFileUrl)
            .query("path", at(path))
            .request(None),
        PageAsk::TextUrl(path) => of_plugin(RouteName::PluginTextUrl)
            .query("path", at(path))
            .request(None),
        PageAsk::Rendition {
            path,
            edge,
            with_facts,
        } => {
            let item = FileHintsBodyItemsItem {
                path: path.clone(),
                probe: None,
                any_type: None,
                rendition: Some(true),
                facts: with_facts.then_some(true),
            };
            let items = vec![item];
            let body = FileHintsBody { items, edge: *edge };
            Route::new(RouteName::FileHints)
                .body(body.to_json())
                .request(None)
        }
        PageAsk::StartTask {
            task_id,
            input,
            title,
        } => {
            let body = StartPluginTaskRequest {
                input: input.clone(),
                title: title.clone(),
            };
            of_plugin(RouteName::StartPluginTask)
                .param("taskId", task_id.clone())
                .body(body.to_json())
                .request(Some(key))
        }
        PageAsk::CancelTask(job) => Route::new(RouteName::CancelJob)
            .param("id", job.as_str())
            .request(Some(key)),
        PageAsk::FindJob(job) => Route::new(RouteName::GetJob)
            .param("id", job.as_str())
            .request(None),
        PageAsk::Data(DataCall::Get(name)) => of_plugin(RouteName::GetPluginData)
            .query("key", Some(name.clone()))
            .request(None),
        PageAsk::Data(DataCall::Set(name, value)) => {
            let body = SetPluginDataRequest {
                key: name.clone(),
                value: value.clone(),
            };
            of_plugin(RouteName::SetPluginData)
                .body(body.to_json())
                .request(Some(key))
        }
        PageAsk::Data(DataCall::Delete(name)) => of_plugin(RouteName::DeletePluginData)
            .query("key", Some(name.clone()))
            .request(Some(key)),
        PageAsk::Data(DataCall::List(prefix)) => of_plugin(RouteName::ListPluginData)
            .query("prefix", prefix.clone())
            .request(None),
    }
}

/// Reads the answer to a question of this file.
pub(super) fn answer(ask: &PluginAsk, json: Json) -> Result<CoreReply, CoreFailure> {
    Ok(match ask {
        PluginAsk::List => CoreReply::Plugins(parse::<ListPluginsResponse>(json)?.plugins),
        PluginAsk::Settings(_) | PluginAsk::SaveSettings { .. } => {
            let settings: PluginSettingsResponseDto = parse(json)?;
            CoreReply::PluginSettings(Box::new(settings))
        }
        PluginAsk::RunCommand { .. } => CoreReply::Outcome(Box::new(parse(json)?)),
        PluginAsk::Plan(_) => CoreReply::PlanToReview(Box::new(parse(json)?)),
        PluginAsk::OfPage { ask, .. } => of_page_answered(ask, json)?,
        PluginAsk::CancelForm { .. } | PluginAsk::DiscardPlan(_) | PluginAsk::OfScreen { .. } => {
            CoreReply::Done
        }
    })
}

fn of_page_answered(ask: &PageAsk, json: Json) -> Result<CoreReply, CoreFailure> {
    let url_of = |place: &str| -> Result<CoreReply, CoreFailure> {
        let answer: PluginFileUrlResponse = parse(json.clone())?;
        let result = FrameFileUrlResult {
            url: with_token(place, &answer.token).into(),
            expires_in_seconds: answer.expires_in_seconds,
        };
        Ok(CoreReply::OfPage(result.to_json()))
    };
    match ask {
        PageAsk::FileUrl(_) => url_of("/fs/cap"),
        PageAsk::TextUrl(_) => url_of("/fs/text"),
        PageAsk::Rendition { .. } => Ok(CoreReply::OfPage(rendition(parse(json)?).to_json())),
        PageAsk::StartTask { .. } | PageAsk::FindJob(_) => {
            Ok(CoreReply::Job(Box::new(parse(json)?)))
        }
        PageAsk::CancelTask(_) | PageAsk::Data(DataCall::Set(..) | DataCall::Delete(_)) => {
            Ok(CoreReply::OfPage(Json::Null))
        }
        _ => Ok(CoreReply::OfPage(json)),
    }
}

/// The address below the API that a token opens. A page has an origin of its own, so it needs the whole address.
fn with_token(place: &str, token: &str) -> String {
    format!("{PAGE_API}{place}?token={}", encoded(token))
}

/// A file's hint as a viewer gets it: an address while the rendition can be had, what is known of it always.
fn rendition(answer: FileHintsResponse) -> FrameRendition {
    let none = FrameRendition {
        url: None,
        edge: None,
        pixel_size: None,
        placeholder: None,
    };
    let hint = answer.items.into_iter().next();
    let hint = hint.filter(|hint| hint.error.is_none());
    let Some(hint) = hint.and_then(|hint| hint.rendition) else {
        return none;
    };
    let can_be_had = matches!(
        hint.state,
        RenditionHintState::Ready | RenditionHintState::Available
    );
    let token = hint.token.filter(|_| can_be_had);
    FrameRendition {
        edge: hint.edge.filter(|_| token.is_some()),
        url: token.map(|token| with_token("/fs/rendition", &token.to_string_lossy()).into()),
        pixel_size: hint.pixel_size,
        placeholder: hint.placeholder,
    }
}

#[cfg(test)]
mod tests {
    use fdash_contracts::Contract as _;

    use super::*;

    #[test]
    fn a_token_travels_in_a_whole_address() {
        let address = with_token("/fs/cap", "a.b+c");
        assert_eq!(address, format!("{PAGE_API}/fs/cap?token=a.b%2Bc"));
        assert!(FrameFileUrlResult::parse(Json::Null).is_err());
    }
}
