//! Which route a method and a path name. The length of a parameter has no limit here: the contract of the
//! route refuses a long one.

use std::cmp::Reverse;
use std::sync::LazyLock;

use fdash_contracts::{API_PREFIX, PUBLIC_PREFIX, ROUTES, Route, RouteName};
use fdash_json::{Json, JsonObject, WireText};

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

/// A path with an invalid percent escape, or with a parameter that a proxy could take for more than one segment.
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
    match matches.next() {
        Some(found) if !is_public(found.route) && !found.params.iter().all(is_one_segment) => {
            Err(BadPath)
        }
        found => Ok(found),
    }
}

/// Whether the route lies below `/public/`, which a proxy with a login lets pass.
fn is_public(route: &Route) -> bool {
    let below = route.path.strip_prefix(PUBLIC_PREFIX);
    below.is_some_and(|below| below.starts_with('/'))
}

/// Whether a decoded parameter is one segment for everybody who reads the path. A proxy decodes a path as a whole, some twice, and
/// follows its `..` before it compares it with its rules, so `/jobs/..%2Fpublic%2Fa` would pass its login as something public. No id
/// has one of these characters. This stays whatever the rules of a proxy are: none can see such a path as fdash does.
fn is_one_segment((_, value): &(WireText, Json)) -> bool {
    let text = value.as_text().map(|text| text.to_string_lossy());
    text.is_none_or(|text| {
        !text.contains(['/', '\\', '%', '?', '#']) && !matches!(&*text, "." | "..")
    })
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

    use super::{BadPath, decode, has_preflight, is_public, match_route};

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
    fn decodes_parameters() {
        let text = |path| found("GET", path).map(|(_, params)| params);
        assert_eq!(text("/jobs/a%20b").as_deref(), Some(r#"{"id":"a b"}"#));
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
        for route in ROUTES.iter().filter(|route| !is_public(route)) {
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

    /// Whether the rule `^/api/v[0-9]+/public/` takes the path.
    fn meets_the_rule(path: &str) -> bool {
        let version = path.strip_prefix("/api/v").unwrap_or_default();
        let below = version.trim_start_matches(|digit: char| digit.is_ascii_digit());
        below.len() < version.len() && below.starts_with("/public/")
    }

    /// The path without empty segments and dots, its `..` followed.
    fn followed(path: &str) -> String {
        let mut parts = Vec::new();
        for part in path.split('/') {
            match part {
                "" | "." => {}
                ".." => drop(parts.pop()),
                part => parts.push(part),
            }
        }
        let end = if path.ends_with('/') { "/" } else { "" };
        format!("/{}{end}", parts.join("/"))
    }

    /// Whether some proxy may take the target for a public one. Authelia decodes the path once, follows its dots and adds the query
    /// as it was sent; Zoraxy decodes twice and leaves the query out. This asks more than both: dots followed or not
    /// after each decoding, a backslash as a slash or not, a decoded `?` or `#` as the end of the path or not.
    fn a_proxy_may_read_as_public(target: &str) -> bool {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let mut readings = vec![path.to_owned()];
        for _ in 0..2 {
            let decoded: Vec<_> = readings.iter().filter_map(|path| decode(path)).collect();
            readings.extend(decoded);
            let turned: Vec<_> = readings
                .iter()
                .map(|path| path.replace('\\', "/"))
                .collect();
            readings.extend(turned);
            let cut = readings
                .iter()
                .filter_map(|path| path.split(['?', '#']).next());
            let cut: Vec<_> = cut.map(str::to_owned).collect();
            readings.extend(cut);
            let dots: Vec<_> = readings.iter().map(|path| followed(path)).collect();
            readings.extend(dots);
            readings.sort();
            readings.dedup();
        }
        let mut readings = readings.iter();
        readings.any(|path| meets_the_rule(path) || meets_the_rule(&format!("{path}?{query}")))
    }

    /// `text` as it is, with its slashes encoded, and encoded once and twice.
    fn written(text: &str) -> [String; 4] {
        let once = |text: &str| {
            text.replace('%', "%25")
                .replace('/', "%2f")
                .replace('.', "%2E")
                .replace('\\', "%5C")
                .replace('?', "%3f")
                .replace('#', "%23")
        };
        let slashes = text.replace('/', "%2F");
        let twice = once(&once(text));
        [text.to_owned(), slashes, once(text), twice]
    }

    /// The other way round: what a proxy may read as public names no route behind the login, for every route, every place of a
    /// parameter in it and every depth of `..`.
    #[test]
    fn nothing_that_a_proxy_reads_as_public_names_a_route_elsewhere() {
        let mut read_as_public = 0;
        for route in ROUTES.iter().filter(|route| !is_public(route)) {
            let parts: Vec<_> = route.path.split('/').skip(1).collect();
            let mut asked = Vec::new();
            for place in 0..parts.len() {
                for up in 0..parts.len() + 2 {
                    for (dots, slash) in [("../", "/"), (".././/", "/"), ("..\\", "\\")] {
                        for goal in ["public/files/content", "api/v2/public/a"] {
                            let way = format!("{}{}", dots.repeat(up), goal.replace('/', slash));
                            for start in ["", "a?/", "a#/"] {
                                for way in written(&format!("{start}{way}")) {
                                    let mut path = parts.clone();
                                    path[place] = &way;
                                    asked.push(path.join("/").replace(':', "x"));
                                }
                            }
                        }
                    }
                }
            }
            let plain = route.path.replace(':', "x");
            for query in [
                "/public/",
                "/../public/",
                "/api/v1/public/",
                "a=/api/v1/public/a",
            ] {
                asked.push(format!("{}?{query}", plain.trim_start_matches('/')));
            }
            for asked in asked {
                let target = format!("/api/v1/{asked}");
                if !a_proxy_may_read_as_public(&target) {
                    continue;
                }
                read_as_public += 1;
                let path = target.split('?').next().unwrap();
                let named = match_route(route.method.as_str(), path).ok().flatten();
                assert!(named.is_none_or(|found| is_public(found.route)), "{target}");
            }
        }
        assert!(read_as_public > 5_000, "{read_as_public}");
    }

    #[test]
    fn a_parameter_behind_the_login_is_one_segment() {
        for bad in [
            "a%2Fb", "a%5cb", "a\\b", "%2e%2E", "..", ".", "a%252fb", "a%3Fb", "a%23b", "a#b",
        ] {
            for path in [
                "/jobs/",
                "/me/data/",
                "/me/data/bookmarks/",
                "/plugins/p/screens/",
            ] {
                let path = format!("/api/v1{path}{bad}");
                let named = ["GET", "DELETE"].map(|method| match_route(method, &path));
                assert!(
                    named
                        .iter()
                        .any(|named| named.as_ref().err() == Some(&BadPath)),
                    "{path}"
                );
                assert!(
                    !named.iter().any(|named| matches!(named, Ok(Some(_)))),
                    "{path}"
                );
            }
        }
        for (method, path) in [
            ("GET", "/jobs/..%2Ffs%2Fcap"),
            ("GET", "/jobs/..%2fplugins%2Fa%2Fb%2Fassets%2F"),
            ("POST", "/plugins/p/commands/x%2F..%2F..%2Fb%2Fassets%2F"),
        ] {
            let named = match_route(method, &format!("/api/v1{path}"));
            assert_eq!(named.err(), Some(BadPath), "{path}");
        }
        assert!(found("GET", "/jobs/public").is_some());
        assert!(found("GET", "/public/plugins/p/1.0/assets/a%2Fb").is_some());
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
