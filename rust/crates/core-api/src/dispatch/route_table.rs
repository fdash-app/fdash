//! Which route a method and a path name. The length of a parameter has no limit here: the contract of the
//! route refuses a long one.

use std::cmp::Reverse;
use std::sync::LazyLock;

use fdash_contracts::{API_PREFIX, PUBLIC_PREFIX, ROUTES, Route, RouteName};
use fdash_json::{Json, JsonObject};

use crate::streams::is_stream_route;

/// A route that a request names, with its path parameters.
#[derive(Debug, Clone)]
pub struct RouteMatch {
    pub route: &'static Route,
    pub params: JsonObject,
}

impl RouteMatch {
    /// Whether the route is one for `CoreApi::stream`, not for `CoreApi::call`.
    pub fn is_stream(&self) -> bool {
        is_stream_route(self.route.name)
    }
}

/// A path with an invalid percent escape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadPath;

#[derive(Debug, Clone, Copy)]
enum Segment {
    Fixed(&'static str),
    Parameter(&'static str),
    /// The rest of the path, with its slashes.
    Rest,
}

struct Pattern {
    route: &'static Route,
    segments: Vec<Segment>,
}

/// The routes, those with a fixed segment before those with a parameter in its place.
static PATTERNS: LazyLock<Vec<Pattern>> = LazyLock::new(|| {
    let mut patterns: Vec<_> = ROUTES.iter().map(Pattern::of).collect();
    patterns.sort_by_cached_key(|pattern| {
        let fixed = pattern.segments.iter();
        let fixed = fixed.map(|segment| Reverse(matches!(segment, Segment::Fixed(_))));
        fixed.collect::<Vec<_>>()
    });
    patterns
});

impl Pattern {
    fn of(route: &'static Route) -> Self {
        let segments = route.path.split('/').skip(1).map(|segment| {
            if segment == "*" {
                return Segment::Rest;
            }
            match segment.strip_prefix(':') {
                Some(name) => Segment::Parameter(name),
                None => Segment::Fixed(segment),
            }
        });
        Self {
            route,
            segments: segments.collect(),
        }
    }

    /// The parameters of `path`, its segments decoded, when it is one of this route.
    fn parameters(&self, path: &[String]) -> Option<JsonObject> {
        let mut left = path;
        let mut parameters = Vec::new();
        for segment in &self.segments {
            let (first, rest) = left.split_first()?;
            match segment {
                Segment::Fixed(text) if text == first => {}
                Segment::Parameter(name) => {
                    parameters.push((*name, Json::from(first.as_str())));
                }
                Segment::Rest => {
                    parameters.push(("*", left.join("/").into()));
                    return Some(parameters.into_iter().collect());
                }
                Segment::Fixed(_) => return None,
            }
            left = rest;
        }
        left.is_empty().then(|| parameters.into_iter().collect())
    }
}

/// The route that answers `method` on `path` (as sent, without the query). `HEAD` names the route that
/// answers `GET`.
pub fn match_route(method: &str, path: &str) -> Result<Option<RouteMatch>, BadPath> {
    let method = if method == "HEAD" { "GET" } else { method };
    let below = path
        .strip_prefix(API_PREFIX)
        .and_then(|path| path.strip_prefix('/'));
    let Some(below) = below else {
        return Ok(None);
    };
    let segments: Vec<_> = below
        .split('/')
        .map(decode)
        .collect::<Option<_>>()
        .ok_or(BadPath)?;
    let named = PATTERNS
        .iter()
        .filter(|pattern| pattern.route.method.as_str() == method);
    let mut matches = named.filter_map(|pattern| {
        let params = pattern.parameters(&segments)?;
        let route = pattern.route;
        Some(RouteMatch { route, params })
    });
    let is_public = |found: &RouteMatch| found.route.path.starts_with(PUBLIC_PREFIX);
    let found = matches.next();
    Ok(found.filter(|found| is_public(found) || !reads_as_public(&segments)))
}

/// Whether a proxy may take the path for one below `/public/`, which it lets pass without a login: Authelia decodes a path and
/// follows its `..` before it compares. So `/jobs/..%2Fpublic%2Fa` must name no job.
fn reads_as_public(segments: &[String]) -> bool {
    let path = format!("{API_PREFIX}/{}", segments.join("/"));
    let mut followed = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(followed.pop()),
            part => followed.push(part),
        }
    }
    // In any version of the API.
    followed.first() == Some(&"api") && followed.get(2) == PUBLIC_PREFIX.strip_prefix('/').as_ref()
}

/// Whether a browser asks first (CORS) before a page of another origin reads `path`: the content of a file, which
/// is read in parts.
pub fn has_preflight(path: &str) -> bool {
    let route = match_route("GET", path).ok().flatten();
    route.is_some_and(|found| found.route.name == RouteName::CapabilityContent)
}

/// `decodeURIComponent`; nothing for an escape that is none or gives no UTF-8.
fn decode(segment: &str) -> Option<String> {
    if !segment.contains('%') {
        return Some(segment.to_owned());
    }
    let mut parts = segment.split('%');
    let mut bytes = parts.next()?.as_bytes().to_vec();
    for part in parts {
        let (digits, rest) = part.as_bytes().split_first_chunk::<2>()?;
        let [high, low] = digits.map(|digit| char::from(digit).to_digit(16));
        bytes.push(u8::try_from(high? * 16 + low?).ok()?);
        bytes.extend_from_slice(rest);
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use fdash_contracts::{ROUTES, RouteName};
    use fdash_json::Json;

    use super::{BadPath, has_preflight, match_route};

    /// The name of the route and its parameters as JSON.
    fn found(method: &str, path: &str) -> Option<(RouteName, String)> {
        let found = match_route(method, &format!("/api/v1{path}")).unwrap()?;
        Some((found.route.name, Json::Object(found.params).to_text()))
    }

    #[test]
    fn finds_every_route_by_its_own_path() {
        for route in ROUTES {
            let path = route.path.replace(':', "x").replace('*', "a/b");
            let name = found(route.method.as_str(), &path).map(|(name, _)| name);
            assert_eq!(name, Some(route.name), "{path}");
        }
    }

    #[test]
    fn a_fixed_segment_wins_over_a_parameter() {
        let job = Some((RouteName::GetJob, r#"{"id":"upload"}"#.to_owned()));
        assert_eq!(found("GET", "/jobs/upload"), job);
        let upload = Some((RouteName::CreateUploadJob, "{}".to_owned()));
        assert_eq!(found("POST", "/jobs/upload"), upload);
        let enabled = Some((RouteName::EnablePlugin, r#"{"id":"staged"}"#.to_owned()));
        assert_eq!(found("POST", "/plugins/staged/enable"), enabled);
    }

    #[test]
    fn decodes_parameters_and_keeps_an_encoded_slash_in_its_segment() {
        let text = |path| found("GET", path).map(|(_, params)| params);
        assert_eq!(text("/jobs/a%2Fb").as_deref(), Some(r#"{"id":"a/b"}"#));
        assert_eq!(
            text("/public/plugins/p/1.0/assets/ui/index%20.html").as_deref(),
            Some(r#"{"id":"p","version":"1.0","*":"ui/index .html"}"#)
        );
        for bad in ["/jobs/%zz", "/jobs/%F", "/jobs/%FF", "/jobs/%+1"] {
            let path = format!("/api/v1{bad}");
            assert_eq!(match_route("GET", &path).err(), Some(BadPath), "{bad}");
        }
    }

    #[test]
    fn answers_head_like_get_and_nothing_else() {
        assert_eq!(found("HEAD", "/health"), found("GET", "/health"));
        assert_eq!(found("OPTIONS", "/health"), None);
        assert_eq!(found("POST", "/health"), None);
        assert_eq!(found("GET", "/health/"), None);
        assert_eq!(found("GET", "/nothing"), None);
        assert!(match_route("GET", "/health").unwrap().is_none());
    }

    /// `/public/` passes the login of a proxy, so no way of writing a path below it may lead out of it.
    #[test]
    fn nothing_below_public_names_a_route_elsewhere() {
        for route in ROUTES
            .iter()
            .filter(|route| !route.path.starts_with("/public/"))
        {
            let path = route.path.replace(':', "x").replace('*', "a/b");
            for up in ["..", "%2e%2e", "%2E.", ".", "", "%2e%2e%2f..", "..%2f"] {
                let path = format!("/public/{up}{path}");
                assert_eq!(found(route.method.as_str(), &path), None, "{path}");
            }
        }
        for like in [
            "/publicity/files/content",
            "/PUBLIC/files/content",
            "/public%2ffiles/content",
            "//public/files/content",
        ] {
            assert_eq!(found("GET", like), None, "{like}");
        }
    }

    /// The other way round: what a proxy reads as public names no route behind the login.
    #[test]
    fn nothing_that_a_proxy_reads_as_public_names_a_route_elsewhere() {
        for route in ROUTES.iter().filter(|route| route.path.contains(':')) {
            let depth = route.path.split('/').count();
            for (up, public) in [
                ("..%2f", "public%2fa"),
                ("%2e%2e%2F", "%70ublic"),
                (".%2e%2f%2f.%2f", "public"),
            ] {
                for depth in 1..depth + 2 {
                    let way = format!("a%2f{}{public}", up.repeat(depth));
                    let again = format!("a%2f{}api%2fv2%2f{public}", up.repeat(depth));
                    let names = route.path.split('/').filter(|part| part.starts_with(':'));
                    for name in names {
                        for way in [&way, &again] {
                            let path = route.path.replace(name, way).replace(':', "x");
                            let method = route.method.as_str();
                            let full: Vec<_> =
                                path.split('/').skip(1).filter_map(super::decode).collect();
                            if super::reads_as_public(&full) && !route.path.starts_with("/public/")
                            {
                                assert_eq!(found(method, &path), None, "{path}");
                            }
                        }
                    }
                }
            }
        }
        for path in [
            "/jobs/..%2fpublic%2fa",
            "/jobs/%2e%2e%2f%2e%2e%2fv2%2fpublic%2fa",
            "/jobs/..%2F%2Fpublic",
        ] {
            assert_eq!(found("GET", path), None, "{path}");
        }
        assert!(found("GET", "/jobs/public").is_some());
        assert!(found("GET", "/jobs/a%2f..%2fpublic").is_some());
    }

    #[test]
    fn only_the_content_of_a_token_has_a_preflight() {
        assert!(has_preflight("/api/v1/public/files/content"));
        for path in [
            "/api/v1/public/files/rendition",
            "/api/v1/fs/content",
            "/public/files/content",
            "/%zz",
        ] {
            assert!(!has_preflight(path), "{path}");
        }
    }
}
