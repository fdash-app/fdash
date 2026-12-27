//! Every `Content-Security-Policy` the server sends, in one place so they are reviewed together (brief 12,
//! m6-plan item 9). Each kind of response gets exactly one.

use std::borrow::Cow;

use super::own_origin::OwnOrigin;

/// Names and values of headers.
pub(super) type HeaderSet = &'static [(&'static str, &'static str)];

/// The web app (brief 12: `default-src 'self'`). Scripts only from the app's own files, never inline ones
/// or `eval`; `'wasm-unsafe-eval'` allows only the WebAssembly of the text logic (ADR-0058). `<style>`
/// elements are allowed because Radix dialogs lock scrolling with a generated one whose rules depend on
/// the scrollbar width, so no hash fits; `style` attributes in markup stay forbidden. `connect-src 'self'`
/// covers the API and the event WebSocket. The app is never framed.
const APP_CSP: &str = concat!(
    "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; ",
    "style-src-elem 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; ",
    "connect-src 'self'; frame-src 'self'; worker-src 'self'; object-src 'none'; base-uri 'none'; ",
    "form-action 'self'; frame-ancestors 'none'"
);

/// User file content (brief 12): a sandbox without scripts, forms, plugins or same-origin access, so an
/// HTML or SVG file opened directly never runs in the app's origin. No `frame-ancestors`: a plugin page
/// (an opaque origin) may frame a capability URL.
const FILE_CONTENT_CSP: &str =
    "sandbox; default-src 'none'; img-src 'self'; media-src 'self'; style-src 'unsafe-inline'";

/// Plugin page files (brief 8.7): `sandbox allow-scripts` gives a page an opaque origin even when it is
/// opened directly in a tab, so plugin code never runs with the app's origin; the rest allows only the
/// page's own files, images and media also from this server (capability URLs), and framing only by the
/// app. `connect-src` stands last, so `plugin_page_policy` can add to it.
const PLUGIN_PAGE_CSP: &str = concat!(
    "sandbox allow-scripts; default-src 'none'; script-src 'self'; ",
    "style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; ",
    "font-src 'self' data:; frame-ancestors 'self'; base-uri 'none'; form-action 'none'; ",
    "connect-src 'self'"
);

/// The policy of a plugin page itself. `WebKit` (Safari) compares a `fetch` of a sandboxed page with the page's opaque
/// origin, which `'self'` never is, so the server's own origin is named beside it. That allows what `'self'` allows in
/// other browsers, and nothing else is named (ADR-0003, amendment 2026-12-26).
pub(super) fn plugin_page_policy(own_origin: Option<&OwnOrigin>) -> Cow<'static, str> {
    match own_origin {
        Some(origin) => format!("{PLUGIN_PAGE_CSP} {}", origin.as_str()).into(),
        None => PLUGIN_PAGE_CSP.into(),
    }
}

/// Any other answer (JSON, errors): nothing may load or run, and it is never framed.
pub(super) const DEFAULT_CSP: &str =
    "default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

/// Headers of every file of the web app.
pub const APP_HEADERS: &[(&str, &str)] = &[
    ("content-security-policy", APP_CSP),
    ("x-content-type-options", "nosniff"),
    ("referrer-policy", "same-origin"),
];

/// Headers every file content response carries.
pub(super) const CONTENT_HEADERS: HeaderSet = &[
    ("content-security-policy", FILE_CONTENT_CSP),
    ("x-content-type-options", "nosniff"),
    ("cross-origin-resource-policy", "same-origin"),
];

/// Headers of every plugin page file. A sandboxed page's requests come from an opaque origin, so module
/// scripts and fetches need `Access-Control-Allow-Origin: *` and `<img>` and `<script>` need a
/// cross-origin resource policy; the files are the plugin's own code, the same for every user.
pub(super) const PLUGIN_ASSET_HEADERS: HeaderSet = &[
    ("content-security-policy", PLUGIN_PAGE_CSP),
    ("x-content-type-options", "nosniff"),
    ("access-control-allow-origin", "*"),
    ("cross-origin-resource-policy", "cross-origin"),
    ("referrer-policy", "no-referrer"),
];

/// Headers of file content read by capability (C-33): the file content policy, readable from any origin
/// and without cookies, because plugin pages have an opaque origin; the range headers are exposed so a
/// page can read a file in parts.
pub(super) const CAPABILITY_CONTENT_HEADERS: HeaderSet = &[
    ("content-security-policy", FILE_CONTENT_CSP),
    ("x-content-type-options", "nosniff"),
    ("access-control-allow-origin", "*"),
    (
        "access-control-expose-headers",
        "content-range, content-length, accept-ranges, content-type",
    ),
    ("cross-origin-resource-policy", "cross-origin"),
    ("referrer-policy", "no-referrer"),
];

/// The answer to a CORS preflight of a capability URL (a fetch with a `Range` header).
pub(super) const CAPABILITY_PREFLIGHT_HEADERS: HeaderSet = &[
    ("access-control-allow-origin", "*"),
    ("access-control-allow-methods", "GET, HEAD"),
    ("access-control-allow-headers", "range"),
    ("access-control-max-age", "600"),
];

/// Headers of a rendition: an image readable from any origin without cookies (the token carries the right
/// to read it, like a capability URL) and nothing active.
pub(super) const RENDITION_HEADERS: HeaderSet = &[
    ("content-security-policy", "sandbox; default-src 'none'"),
    ("x-content-type-options", "nosniff"),
    ("access-control-allow-origin", "*"),
    ("cross-origin-resource-policy", "cross-origin"),
    ("referrer-policy", "no-referrer"),
];

/// The policies reviewed together (m6-plan item 9): what each kind of answer may load and run.
#[cfg(test)]
mod tests {
    use super::{
        APP_CSP, APP_HEADERS, CAPABILITY_CONTENT_HEADERS, CONTENT_HEADERS, DEFAULT_CSP,
        FILE_CONTENT_CSP, HeaderSet, OwnOrigin, PLUGIN_ASSET_HEADERS, PLUGIN_PAGE_CSP,
        RENDITION_HEADERS, plugin_page_policy,
    };

    /// The sources a policy names for a directive.
    fn sources<'policy>(policy: &'policy str, directive: &str) -> Option<Vec<&'policy str>> {
        policy.split(';').find_map(|part| {
            let mut words = part.split_whitespace();
            (words.next() == Some(directive)).then(|| words.collect())
        })
    }

    fn policy_of(headers: HeaderSet) -> &'static str {
        let mut policies = headers
            .iter()
            .filter(|(name, _)| *name == "content-security-policy");
        let (_, policy) = policies.next().expect("a policy");
        assert_eq!(policies.next(), None);
        policy
    }

    #[test]
    fn no_policy_allows_inline_scripts_or_eval() {
        let rendition = policy_of(RENDITION_HEADERS);
        for policy in [
            APP_CSP,
            FILE_CONTENT_CSP,
            PLUGIN_PAGE_CSP,
            DEFAULT_CSP,
            rendition,
        ] {
            let scripts = sources(policy, "script-src").or_else(|| sources(policy, "default-src"));
            let scripts = scripts.expect("a rule for scripts");
            assert!(!scripts.contains(&"'unsafe-inline'"), "{policy}");
            assert!(!policy.contains("'unsafe-eval'"), "{policy}");
            assert!(!policy.contains('*'), "{policy}");
        }
    }

    #[test]
    fn the_app_loads_only_its_own_origin_and_is_never_framed() {
        for (directive, allowed) in [
            ("default-src", "'self'"),
            // `style` attributes in markup stay forbidden; only `<style>` elements may be inline.
            ("style-src", "'self'"),
            ("connect-src", "'self'"),
            ("frame-src", "'self'"),
            ("object-src", "'none'"),
            ("base-uri", "'none'"),
            ("frame-ancestors", "'none'"),
        ] {
            assert_eq!(
                sources(APP_CSP, directive),
                Some(vec![allowed]),
                "{directive}"
            );
        }
        assert_eq!(
            sources(APP_CSP, "script-src"),
            Some(vec!["'self'", "'wasm-unsafe-eval'"])
        );
    }

    #[test]
    fn only_the_app_may_run_webassembly() {
        for policy in [
            FILE_CONTENT_CSP,
            PLUGIN_PAGE_CSP,
            DEFAULT_CSP,
            policy_of(RENDITION_HEADERS),
        ] {
            assert!(!policy.contains("wasm"), "{policy}");
        }
    }

    #[test]
    fn user_files_and_plugin_pages_are_in_a_sandbox_and_user_files_run_no_script() {
        assert_eq!(sources(FILE_CONTENT_CSP, "sandbox"), Some(vec![]));
        assert_eq!(
            sources(FILE_CONTENT_CSP, "default-src"),
            Some(vec!["'none'"])
        );
        assert_eq!(sources(FILE_CONTENT_CSP, "script-src"), None);
        assert_eq!(
            sources(PLUGIN_PAGE_CSP, "sandbox"),
            Some(vec!["allow-scripts"])
        );
        assert_eq!(sources(PLUGIN_PAGE_CSP, "script-src"), Some(vec!["'self'"]));
        assert_eq!(
            sources(PLUGIN_PAGE_CSP, "frame-ancestors"),
            Some(vec!["'self'"])
        );
    }

    #[test]
    fn a_plugin_page_connects_to_this_server_only_and_naming_it_changes_nothing_else() {
        assert_eq!(plugin_page_policy(None), PLUGIN_PAGE_CSP);
        assert_eq!(
            sources(PLUGIN_PAGE_CSP, "connect-src"),
            Some(vec!["'self'"])
        );
        let origin = OwnOrigin::new("https://files.example.com").unwrap();
        let policy = plugin_page_policy(Some(&origin));
        let named = Some(vec!["'self'", "https://files.example.com"]);
        assert_eq!(sources(&policy, "connect-src"), named);
        let others = |policy: &str| -> Vec<String> {
            let parts = policy.split(';').map(|part| part.trim().to_owned());
            parts
                .filter(|part| !part.starts_with("connect-src"))
                .collect()
        };
        assert_eq!(others(&policy), others(PLUGIN_PAGE_CSP));
    }

    #[test]
    fn every_kind_of_answer_carries_its_policy() {
        assert_eq!(policy_of(APP_HEADERS), APP_CSP);
        assert_eq!(policy_of(CONTENT_HEADERS), FILE_CONTENT_CSP);
        assert_eq!(policy_of(CAPABILITY_CONTENT_HEADERS), FILE_CONTENT_CSP);
        assert_eq!(policy_of(PLUGIN_ASSET_HEADERS), PLUGIN_PAGE_CSP);
    }
}
