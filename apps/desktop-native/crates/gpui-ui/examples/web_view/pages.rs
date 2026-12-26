//! What the app itself serves: the page around a plugin's page, and a page that tries what it must not do.

use fdash_json::Json;
use fdash_web_view::Answer;

/// WebView2 lets no frame without an origin fetch from a scheme of ours, WebKit serves nothing but such schemes.
#[cfg(not(target_os = "linux"))]
pub const ORIGIN: &str = "https://fdash.localhost";
#[cfg(target_os = "linux")]
pub const ORIGIN: &str = "fdash://app";
/// The core serves nothing below it.
pub const OWN: &str = "/native/";

/// The version of a plugin as it was when the trial was built.
pub fn version_of(plugin: &str) -> String {
    let manifest = if plugin == "pdf-viewer" {
        include_str!("../../../../../../plugins/pdf-viewer/manifest.json")
    } else {
        include_str!("../../../../../../plugins/text-viewer/manifest.json")
    };
    let version = Json::parse(manifest).ok();
    let version = version.as_ref().and_then(Json::as_object);
    let version = version.and_then(|fields| fields.get("version"));
    version
        .and_then(Json::as_text)
        .map(|text| text.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Between the frame and the app. On Linux the engine has it, in a world of scripts that no page can reach.
const RELAY: &str = r#"<script nonce="native">
  const page = document.getElementById("page");
  const app = window.chrome.webview;
  window.addEventListener("message", (event) => {
    if (event.source === page.contentWindow) app.postMessage(event.data);
  });
  app.addEventListener("message", (event) => {
    if (event.data.type === "focus.enter") page.focus();
    page.contentWindow.postMessage(event.data, "*");
  });
</script>"#;

/// The page of the web view: one frame in a sandbox, and a relay between it and the app. It has the origin of the
/// plugin's files, because these let only their own origin frame them. The frame has none.
pub fn frame_page(source: &str, background: &str) -> Answer {
    let nonce = "native";
    let page = format!(
        r#"<!doctype html>
<meta charset="utf-8">
<title>fdash</title>
<style nonce="{nonce}">
  html, body {{ height: 100%; margin: 0; overflow: hidden; background: {background}; }}
  iframe {{ display: block; width: 100%; height: 100%; border: 0; }}
</style>
<iframe id="page" title="Viewer" sandbox="allow-scripts" src="{source}"></iframe>
{relay}
"#,
        relay = if cfg!(target_os = "linux") { "" } else { RELAY },
        source = source.replace('&', "&amp;").replace('"', "&quot;"),
    );
    let policy = format!(
        "default-src 'none'; frame-src {ORIGIN}; script-src 'nonce-{nonce}'; style-src 'nonce-{nonce}'"
    );
    html(page, &policy)
}

/// Tells what it could reach, as messages the frame host refuses and logs.
pub fn probe_page() -> Answer {
    let page = r#"<!doctype html>
<meta charset="utf-8"><title>probe</title>
<p>probe</p>
<script>
  const tell = (name, value) => parent.postMessage({ probe: name, value: String(value) }, "*");
  const attempt = async (name, act) => {
    try { tell(name, await act()); } catch (error) { tell(name, "refused: " + error.name); }
  };
  (async () => {
    tell("origin", self.origin);
    tell("prefers dark", matchMedia("(prefers-color-scheme: dark)").matches);
    let frames = 0;
    const count = () => { frames += 1; requestAnimationFrame(count); };
    count();
    setTimeout(() => tell("frames in 1 s", frames), 1000);
    await attempt("parent document", () => parent.document.title);
    await attempt("storage", () => localStorage.length);
    await attempt("network", async () => (await fetch("https://example.com/")).status);
    await attempt("JSON route", async () => (await fetch("/api/v1/settings")).status);
    await attempt("picture from the network", () => new Promise((done, failed) => {
      const picture = new Image();
      picture.onload = () => done("loaded");
      picture.onerror = () => failed(new Error());
      picture.src = "https://example.com/a.png";
    }));
    await attempt("socket", () => new Promise((done, failed) => {
      const socket = new WebSocket("wss://example.com/");
      socket.onopen = () => done("open");
      socket.onerror = () => failed(new Error());
    }));
    await attempt("local file", async () => (await fetch("file:///etc/passwd")).status);
    await attempt("RTCPeerConnection", () => typeof RTCPeerConnection);
    await attempt("window", () => window.open("https://example.com/"));
    await attempt("direct line", () => {
      const line = window.chrome?.webview ?? window.webkit.messageHandlers.app;
      line.postMessage(JSON.stringify({ probe: "direct line reached the app" }));
      return "posted";
    });
    await attempt("top", () => { top.location = "https://example.com/"; return "set"; });
    tell("done", true);
  })();
</script>
"#;
    // Without the policy of real plugin pages, so that only the web view and the sandbox hold it back.
    html(
        page.to_owned(),
        "sandbox allow-scripts; default-src * 'unsafe-inline'",
    )
}

fn html(page: String, policy: &str) -> Answer {
    let header = |name: &str, value: &str| (name.to_owned(), value.to_owned());
    Answer {
        status: 200,
        headers: vec![
            header("content-type", "text/html; charset=utf-8"),
            header("content-security-policy", policy),
            header("cache-control", "no-store"),
        ],
        body: page.into_bytes(),
    }
}
