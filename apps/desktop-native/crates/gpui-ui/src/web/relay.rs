//! The page of a web view itself: a frame in a sandbox with the plugin's page, and a relay between it and the app.

use fdash_app_model::page::PAGE_ORIGIN;
use fdash_web_view::Answer;

/// Its address. The core serves nothing below `/native/`.
pub const RELAY: &str = "/native/page";

/// Between the frame and the app. WebKit has its own in a world of scripts that no page can reach (`crates/web-engine`).
const SCRIPT: &str = r#"
  const page = document.getElementById("page");
  const app = window.chrome.webview;
  window.addEventListener("message", (event) => {
    if (event.source === page.contentWindow) app.postMessage(event.data);
  });
  app.addEventListener("message", (event) => {
    if (event.data.type === "focus.enter") page.focus();
    page.contentWindow.postMessage(event.data, "*");
  });
"#;

/// It has the origin of the plugins' files, because these let only their own origin frame them; the frame has none. The
/// policy lets nothing run but the script below, whose word nobody else knows.
pub fn relay_page(source: &str, title: &str, background: &str, nonce: &str) -> Answer {
    let page = format!(
        r#"<!doctype html>
<meta charset="utf-8">
<title>fdash</title>
<style nonce="{nonce}">
  html, body {{ height: 100%; margin: 0; overflow: hidden; background: {background}; }}
  iframe {{ display: block; width: 100%; height: 100%; border: 0; }}
</style>
<iframe id="page" title="{title}" sandbox="allow-scripts" src="{source}"></iframe>
<script nonce="{nonce}">{script}</script>
"#,
        script = if cfg!(target_os = "linux") {
            ""
        } else {
            SCRIPT
        },
        title = escaped(title),
        source = escaped(source),
    );
    let policy = format!(
        "default-src 'none'; frame-src {PAGE_ORIGIN}; script-src 'nonce-{nonce}'; style-src 'nonce-{nonce}'"
    );
    let header = |name: &str, value: &str| (name.to_owned(), value.to_owned());
    Answer {
        status: 200,
        headers: vec![
            header("content-type", "text/html; charset=utf-8"),
            header("content-security-policy", &policy),
            header("cache-control", "no-store"),
        ],
        body: page.into_bytes(),
    }
}

/// For an attribute in double quotes.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_cannot_leave_its_attribute() {
        let title = r#"a"><script>x</script>&.pdf"#;
        let answer = relay_page("https://fdash.localhost/a?b&c", title, "#ffffff", "word");
        let page = String::from_utf8(answer.body).unwrap();
        assert!(page.contains(r#"title="a&quot;>&lt;script>x&lt;/script>&amp;.pdf""#));
        assert!(page.contains(r#"src="https://fdash.localhost/a?b&amp;c""#));
        assert_eq!(page.matches("<script").count(), 1);
    }
}
