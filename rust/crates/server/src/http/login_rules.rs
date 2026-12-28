//! Refuses requests that a proxy lets through without a login by mistake.
//!
//! The files of plugin pages need no login, so the proxy has a rule that lets their addresses through. In the
//! example of fdash (`deploy/authelia/configuration.yml`) up to 0.13.0 that rule was
//! `^/api/v1/plugins/[^/]+/[^/]+/assets/`. Authelia compares it with the path, decoded and without dot
//! segments, and the query as it was sent, so `[^/]+` also took a `?` and the rule was met by a query. An
//! update of fdash does not change the rules of an installation: this stays as long as that one may be in use.

use fdash_contracts::RouteName;
use fdash_core_api::RouteMatch;
use fdash_domain::{DomainError, DomainErrorCode};
use fdash_json::Json;

/// What the rule looks for after the version of a plugin.
const FILES: &str = "/assets/";

/// Refuses a request for `route` that could be taken for one of a plugin page's files, or for any other route
/// than its own. The clients of fdash send none: they escape every `/` in a query, and no parameter of a path
/// has one.
pub(super) fn check_address(route: &RouteMatch, query: &str) -> Result<(), DomainError> {
    // The one route the rule is for.
    if route.route.name == RouteName::PluginAsset {
        return Ok(());
    }
    if route.route.path.starts_with("/plugins/") && query.contains(FILES) {
        return Err(refused("Malformed request: write a / in its query as %2F"));
    }
    let mut parameters = route.params.iter();
    if parameters.any(|(_, value)| leads_elsewhere(value)) {
        return Err(refused("Malformed request: a / or dots in its path"));
    }
    Ok(())
}

/// Whether a decoded parameter is no single segment for whoever decodes the path as a whole.
fn leads_elsewhere(parameter: &Json) -> bool {
    let text = parameter.as_text().map(|text| text.to_string_lossy());
    text.is_some_and(|text| text.contains('/') || matches!(&*text, "." | ".."))
}

fn refused(message: &str) -> DomainError {
    DomainError::new(DomainErrorCode::ValidationError, message)
}

#[cfg(test)]
mod tests {
    use fdash_core_api::match_route;

    use super::check_address;

    fn passes(method: &str, target: &str) -> bool {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let route = match_route(method, &format!("/api/v1{path}"));
        check_address(&route.unwrap().unwrap(), query).is_ok()
    }

    #[test]
    fn a_query_is_not_taken_for_the_files_of_a_page() {
        for (method, target) in [
            ("GET", "/plugins/p/file-url?path=%2Fm%2Fa&/assets/"),
            ("HEAD", "/plugins/p/file-url?path=%2Fm%2Fa&/assets/"),
            ("GET", "/plugins/p/text-url?path=/assets/a"),
            ("GET", "/plugins/p/settings?a=b?/assets/x"),
            ("GET", "/plugins/settings?/x/assets/"),
            ("GET", "/%70lugins/settings?/x/assets/"),
            ("DELETE", "/plugins/p?a/b/assets/"),
            ("POST", "/plugins/p/disable?/assets/"),
        ] {
            assert!(!passes(method, target), "{method} {target}");
        }
    }

    #[test]
    fn a_parameter_is_not_taken_for_a_longer_path() {
        for (method, target) in [
            ("GET", "/jobs/..%2Ffs%2Fcap"),
            ("GET", "/jobs/..%2fplugins%2Fa%2Fb%2Fassets%2F"),
            ("POST", "/plugins/p/commands/x%2F..%2F..%2Fb%2Fassets%2F"),
            ("GET", "/me/data/%2E%2E"),
            ("GET", "/me/data/."),
        ] {
            assert!(!passes(method, target), "{method} {target}");
        }
    }

    #[test]
    fn what_clients_send_passes() {
        for (method, target) in [
            ("GET", "/public/plugins/p/1.0.0/assets/dist/ui/index.html"),
            ("GET", "/public/plugins/p/1.0.0/assets/a%2Fb?/assets/"),
            ("GET", "/plugins/p/file-url?path=%2Fassets%2Fassets%2Fa.png"),
            ("GET", "/fs/list?path=/media/assets/icons"),
            ("GET", "/public/files/content?token=a.b"),
            ("POST", "/plugins/p/commands/p.run"),
        ] {
            assert!(passes(method, target), "{method} {target}");
        }
    }
}
