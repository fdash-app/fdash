//! The files of plugin pages and the content that capability tokens read (brief 8.7).

use fdash_contracts::{CapabilityQuery, PluginAssetParams};
use fdash_domain::DomainError;

use super::content_answer::{ContentOptions, answer_content};
use super::content_headers::{Disposition, plugin_asset_type};
use super::failed;
use super::request::StreamRequest;
use super::response::{ResponseBody, StreamResponse};
use super::security_headers::{
    CAPABILITY_CONTENT_HEADERS, PLUGIN_ASSET_HEADERS, plugin_page_policy,
};
use super::started_source::started;
use crate::dispatch::Context;

/// The URL names the version, so the file never changes under it.
const ASSET_CACHE: &str = "public, max-age=31536000, immutable";
/// The policy of a page depends on the configuration and on who asks, so the page is asked for each time it is opened and no
/// cache between gives it to others. It is a few KB; what it loads stays cached.
const PAGE_CACHE: &str = "private, no-cache";
/// The type of a page itself, unlike what it loads.
const PAGE_TYPE: &str = "text/html";

/// `GET /public/plugins/:id/:version/assets/*`: a file of a plugin page.
pub(super) async fn plugin_asset(api: &Context, request: StreamRequest) -> StreamResponse {
    let policy = plugin_page_policy(request.own_origin.as_ref());
    let answer = match asset(api, request).await {
        Ok(answer) => answer.with_all(PLUGIN_ASSET_HEADERS),
        Err(error) => return failed(api, &error).with_all(PLUGIN_ASSET_HEADERS),
    };
    let content_type = answer.headers.get("content-type");
    if !content_type.is_some_and(|content_type| content_type.starts_with(PAGE_TYPE)) {
        return answer;
    }
    answer
        .with("content-security-policy", policy)
        .with("cache-control", PAGE_CACHE)
}

async fn asset(api: &Context, request: StreamRequest) -> Result<StreamResponse, DomainError> {
    let head = request.head;
    let (mut input, _) = request.prepared(api).await?;
    let PluginAssetParams { id, version, rest } = input.params()?;
    let file = rest.to_string_lossy();
    let assets = &api.use_cases.read_plugin_asset;
    let asset = assets
        .execute(input.caller()?, &id, &version, &file)
        .await?;
    let body = if head {
        ResponseBody::Empty
    } else {
        ResponseBody::Stream(started(asset.data).await?)
    };
    Ok(StreamResponse::new(200, body)
        .with("content-type", plugin_asset_type(&file))
        .with("content-length", asset.size.to_string())
        .with("cache-control", ASSET_CACHE))
}

/// `GET /public/files/content`: content a plugin page reads with a capability token.
pub(super) async fn capability_content(api: &Context, request: StreamRequest) -> StreamResponse {
    let options = ContentOptions::new(
        &request.meta,
        request.head,
        Disposition::Inline,
        CAPABILITY_CONTENT_HEADERS,
    );
    let token = async {
        let (mut input, _) = request.prepared(api).await?;
        Ok::<_, DomainError>(input.query::<CapabilityQuery>()?.token)
    };
    let token = match token.await {
        Ok(token) => token,
        Err(error) => return failed(api, &error).with_all(CAPABILITY_CONTENT_HEADERS),
    };
    let files = &api.use_cases.read_content_by_capability;
    let choose = |size| options.choose(size);
    let content = files.execute(&token, &choose).await;
    answer_content(api, &options, content).await
}
