//! The app's side of a plugin page (frame protocol 2), as far as a viewer that reads one file needs it. It has no
//! browser and no clock: messages go in, what to do comes out. The whole of it is `web-core/src/plugins/frame-host.ts`.

use std::hash::{BuildHasher as _, RandomState};

use fdash_contracts::{
    Contract as _, FrameFile, FrameToHost, FrameToHostRpcCallMethod, HostToFrame, HostToFrameInit,
    HostToFrameInitSlot, HostToFrameRpcResult, HostToFrameTheme, Json, PluginFileUrlResponse,
    VfsPathDto, Wire as _,
};

/// The keys of the app that a page hands back, as in the web app's viewers.
const APP_KEYS: [&str; 2] = ["Escape", "F3"];

pub enum Act {
    /// To the page, as JSON.
    Post(String),
    /// A page's call wants a URL for its file; [`FrameHost::file_url`] takes the answer.
    AskFileUrl(u64),
    Key(String),
    LeaveFocus,
    /// A call this host does not know, or a message it did not accept.
    Refused(String),
}

pub struct FrameHost {
    plugin: &'static str,
    file: VfsPathDto,
    name: String,
    theme: Vec<(String, String)>,
    token: String,
    has_started: bool,
    is_closed: bool,
}

impl FrameHost {
    pub fn new(
        plugin: &'static str,
        file: VfsPathDto,
        name: String,
        theme: Vec<(String, String)>,
    ) -> Self {
        Self {
            plugin,
            file,
            name,
            theme,
            token: token(),
            has_started: false,
            is_closed: false,
        }
    }

    pub fn receive(&mut self, json: &str) -> Vec<Act> {
        if self.is_closed {
            return Vec::new();
        }
        let Some(message) = Json::parse(json)
            .ok()
            .and_then(|json| FrameToHost::parse(json).ok())
        else {
            return vec![Act::Refused(json.to_owned())];
        };
        let token = match &message {
            FrameToHost::Ready => None,
            FrameToHost::RpcCall(call) => Some(&call.token),
            FrameToHost::Key(key) => Some(&key.token),
            FrameToHost::FocusLeave(leave) => Some(&leave.token),
        };
        // Another page took the place of the first one: it gets nothing.
        let is_first = token.map_or(!self.has_started, |token| {
            self.has_started && token.to_string_lossy() == self.token
        });
        if !is_first {
            self.is_closed = true;
            return vec![Act::Refused("a page without the token".to_owned())];
        }
        match message {
            FrameToHost::Ready => {
                self.has_started = true;
                vec![Act::Post(
                    HostToFrame::Init(self.init()).to_json().to_text(),
                )]
            }
            FrameToHost::RpcCall(call) => match call.method {
                FrameToHostRpcCallMethod::FileUrl => vec![Act::AskFileUrl(call.id)],
                FrameToHostRpcCallMethod::StateSave => {
                    vec![Act::Post(result(call.id, Json::Null))]
                }
                other => vec![Act::Refused(format!("{other:?}"))],
            },
            FrameToHost::Key(key) => vec![Act::Key(key.code.to_string_lossy().into_owned())],
            FrameToHost::FocusLeave(_) => vec![Act::LeaveFocus],
        }
    }

    fn init(&self) -> HostToFrameInit {
        HostToFrameInit {
            token: self.token.as_str().into(),
            plugin_id: self.plugin.into(),
            slot: HostToFrameInitSlot::Viewer,
            theme: self.theme.iter().cloned().map(pair).collect(),
            locale: "en".into(),
            app_keys: APP_KEYS.iter().map(|key| (*key).into()).collect(),
            file: Some(FrameFile {
                path: self.file.clone(),
                display_name: self.name.as_str().into(),
                size: None,
                mime_type: None,
            }),
            files: None,
            state: None,
            detached: false,
            file_url: None,
            rendition: None,
            capabilities: Some(vec!["frame.v2".into(), "frame.state".into()]),
            device: None,
            shown: Some(true),
        }
    }

    /// The core's answer for a call of the page, for the page.
    pub fn file_url(&self, call: u64, answer: Json) -> Option<String> {
        let answer = PluginFileUrlResponse::parse(answer).ok()?;
        let text = format!(
            r#"{{"url":"/api/v1/fs/cap?token={}","expiresInSeconds":{}}}"#,
            answer.token, answer.expires_in_seconds
        );
        Some(result(call, Json::parse(&text).ok()?))
    }

    pub fn dress(&mut self, theme: Vec<(String, String)>) -> String {
        self.theme = theme;
        let theme = self.theme.iter().cloned().map(pair).collect();
        HostToFrame::Theme(HostToFrameTheme { theme })
            .to_json()
            .to_text()
    }

    pub fn focus_enters() -> String {
        HostToFrame::FocusEnter.to_json().to_text()
    }
}

fn pair((name, value): (String, String)) -> (fdash_contracts::WireText, fdash_contracts::WireText) {
    (name.into(), value.into())
}

fn result(id: u64, result: Json) -> String {
    HostToFrame::RpcResult(HostToFrameRpcResult { id, result })
        .to_json()
        .to_text()
}

/// 128 bits of the keys the standard library makes at random for its hash maps. An app would ask the system itself.
fn token() -> String {
    let part = || RandomState::new().hash_one(0_u8);
    format!("{:016x}{:016x}", part(), part())
}
