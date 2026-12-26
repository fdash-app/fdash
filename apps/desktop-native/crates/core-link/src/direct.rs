//! What is asked of the core past the app model: the JSON routes a page of a plugin needs, and the files a web view
//! loads. Each answer goes to whoever asked, on the thread of the link.

use std::collections::HashMap;

use fdash_app_model::CoreFailure;
use fdash_contracts::{
    DesktopClientMessage, DesktopClientMessageCall, DesktopClientMessageCallRequest,
    DesktopCoreMessageReplyOutcome, DesktopLinkClientMessage,
    DesktopLinkClientMessageSchemeRequest, DesktopLinkCoreMessageSchemeHead, Json, Record,
    RouteName, Wire as _, WireText,
};

/// Numbers of the model's calls stay below this; those from here on are ours.
const FIRST: u64 = 1 << 48;

/// A JSON route that changes nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct RouteRequest {
    pub route: RouteName,
    pub params: Vec<(&'static str, String)>,
    pub query: Vec<(&'static str, String)>,
}

/// A request of the `fdash:` scheme without a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRequest {
    pub method: String,
    /// With its query, such as `/api/v1/fs/content?path=/media/a.pdf`.
    pub path: String,
    pub headers: Vec<(String, String)>,
}

/// The whole answer to a [`FileRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileAnswer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

type OnRoute = Box<dyn FnOnce(Result<Json, CoreFailure>) + Send>;
type OnFile = Box<dyn FnOnce(Result<FileAnswer, String>) + Send>;

struct File {
    stream: Option<u32>,
    answer: FileAnswer,
    done: OnFile,
}

/// The questions under way.
#[derive(Default)]
pub(crate) struct Direct {
    count: u64,
    routes: HashMap<u64, OnRoute>,
    files: HashMap<u64, File>,
}

impl Direct {
    fn next(&mut self) -> u64 {
        self.count += 1;
        FIRST + self.count
    }

    /// The text to say as the window.
    pub fn ask(&mut self, request: RouteRequest, done: OnRoute) -> String {
        let id = self.next();
        self.routes.insert(id, done);
        let fields = |fields: Vec<(&'static str, String)>| {
            let fields = fields.into_iter();
            let fields: Record<WireText> =
                fields.map(|(name, value)| (name, value.into())).collect();
            Some(fields)
        };
        let message = DesktopClientMessageCall {
            id,
            route: request.route.as_str().into(),
            request: DesktopClientMessageCallRequest {
                params: fields(request.params),
                query: fields(request.query),
                body: None,
                base_revision: None,
                idempotency_key: None,
                device: None,
            },
        };
        DesktopClientMessage::Call(message).to_json_text()
    }

    pub fn fetch(&mut self, request: FileRequest, done: OnFile) -> DesktopLinkClientMessage {
        let id = self.next();
        let file = File {
            stream: None,
            answer: FileAnswer::default(),
            done,
        };
        self.files.insert(id, file);
        let headers = request.headers.into_iter();
        DesktopLinkClientMessage::SchemeRequest(DesktopLinkClientMessageSchemeRequest {
            id,
            method: request.method.into(),
            url: format!("fdash://app{}", request.path).into(),
            headers: headers
                .map(|(name, value)| (name.into(), value.into()))
                .collect(),
            body: None,
        })
    }

    /// Whether a number is one of ours.
    pub fn owns(id: u64) -> bool {
        id > FIRST
    }

    pub fn answered(&mut self, id: u64, outcome: DesktopCoreMessageReplyOutcome) {
        if let Some(done) = self.routes.remove(&id) {
            done(match outcome {
                DesktopCoreMessageReplyOutcome::OkTrue(answer) => Ok(answer.value),
                DesktopCoreMessageReplyOutcome::OkFalse(answer) => {
                    Err(CoreFailure::of(&answer.error))
                }
            });
        }
    }

    /// The head of a file's answer; without a body that is all of it.
    pub fn head(&mut self, head: &DesktopLinkCoreMessageSchemeHead) {
        let Some(mut file) = self.files.remove(&head.id) else {
            return;
        };
        let text = |text: &WireText| text.to_string_lossy().into_owned();
        file.answer.status = u16::try_from(head.status).unwrap_or(500);
        file.answer.headers = head
            .headers
            .iter()
            .map(|(name, value)| (text(name), text(value)))
            .collect();
        file.stream = head.body.and_then(|stream| u32::try_from(stream).ok());
        if file.stream.is_none() {
            (file.done)(Ok(file.answer));
        } else {
            self.files.insert(head.id, file);
        }
    }

    /// The question whose answer a stream carries.
    pub fn file_of(&self, stream: u32) -> Option<u64> {
        let mut files = self.files.iter();
        files
            .find(|(_, file)| file.stream == Some(stream))
            .map(|(id, _)| *id)
    }

    /// A body is here; one that was cut short is no answer.
    pub fn finish(&mut self, id: u64, body: Vec<u8>, is_whole: bool) {
        if let Some(mut file) = self.files.remove(&id) {
            file.answer.body = body;
            (file.done)(if is_whole {
                Ok(file.answer)
            } else {
                Err("The core gave up in the middle of a file.".to_owned())
            });
        }
    }
}
