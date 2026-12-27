//! The plugins of the core in memory: a viewer of PDF files, those of images and texts, and `desk`, whose page has a tab
//! of its own, settings and a task that proposes a plan.

use fdash_app_model::page::{DataCall, PageAsk};
use fdash_app_model::{CoreCall, CoreFailure, CoreReply, Exchange, PluginAsk, ScreenAsk};
use fdash_contracts::Wire as _;
use fdash_json::Json;

pub struct Plugins {
    pub asks: Vec<PluginAsk>,
    /// What a command of `desk` answers.
    pub outcome: String,
    /// The setting `size` of `desk` with its revision.
    pub size: (u64, u64),
    /// Another window saves first, once.
    pub is_changed_meanwhile: bool,
}

impl Default for Plugins {
    fn default() -> Self {
        Self {
            asks: Vec::new(),
            outcome: r#"{"type":"none"}"#.to_owned(),
            size: (1, 10),
            is_changed_meanwhile: false,
        }
    }
}

const LIST: &str = r#"{"restartRequired":false,"plugins":[
  {"id":"pdf-viewer","name":"PDF viewer","version":"1.2.0","source":"builtin","status":"enabled",
   "permissions":{"fs":"read","network":[]},"commands":[],"capabilities":["frame.state"],
   "viewers":[{"id":"pdf-viewer.pdf","title":"PDF viewer","page":"dist/ui/index.html","fileTypes":[],"extensions":[".pdf"],
               "mimeTypes":["application/pdf"],"mobile":true}]},
  {"id":"image-viewer","name":"Image viewer","version":"1.0.0","source":"builtin","status":"enabled",
   "permissions":{"fs":"read","network":[]},"commands":[],"capabilities":["frame.renditions"],
   "viewers":[{"id":"image-viewer.image","title":"Image viewer","page":"dist/ui/index.html",
               "fileTypes":[],"extensions":[".jpg",".gif"],"mimeTypes":[],"mobile":true}]},
  {"id":"renditions","name":"Renditions","version":"1.0.0","source":"builtin","status":"enabled",
   "permissions":{"fs":"read","network":[]},"commands":[],
   "renditions":[{"id":"renditions.images","fileTypes":[],"extensions":[".jpg"]}]},
  {"id":"desk","name":"Desk","version":"0.1.0","source":"installed","status":"enabled",
   "permissions":{"fs":"none","network":[]},"capabilities":["frame.tasks","frame.settings"],
   "commands":[{"id":"desk.open","title":"Open the desk","placements":[],"keys":[],"page":"desk.tab"},
               {"id":"desk.run","title":"Run","placements":[],"keys":[]}],
   "pages":[{"id":"desk.tab","title":"Desk","page":"tab/a b.html","mobile":false}]},
  {"id":"shelf","name":"Shelf","version":"0.1.0","source":"installed","status":"enabled",
   "permissions":{"fs":"none","network":[]},"capabilities":[],
   "commands":[{"id":"shelf.open","title":"Open the shelf","placements":[],"keys":[],"page":"shelf.films"}],
   "screens":[{"id":"shelf.films","title":"Films"}]}
]}"#;

const PLAN: &str = r#"{"id":"p1","title":"Tidy","origin":{"kind":"plugin","pluginId":"desk"},
  "operations":[{"type":"delete","path":{"rootId":"work","segments":["old.txt"]}}],
  "conflictPolicy":"ask","requiresConfirmation":true}"#;

pub fn plan_outcome() -> String {
    format!(r#"{{"type":"plan","plan":{PLAN}}}"#)
}

/// The running session of the screen of `shelf`.
pub fn session_of(asks: &[PluginAsk]) -> Option<String> {
    let mut asks = asks.iter().rev();
    asks.find_map(|ask| match ask {
        PluginAsk::OfScreen { session, .. } => Some(session.clone()),
        _ => None,
    })
}

/// What was said to the screen of `shelf`, as JSON.
pub fn said(asks: &[PluginAsk]) -> Vec<String> {
    let messages = asks.iter().filter_map(|ask| match ask {
        PluginAsk::OfScreen {
            ask: ScreenAsk::Send(messages),
            ..
        } => Some(messages),
        _ => None,
    });
    let messages = messages.flatten();
    messages.map(|one| one.to_json().to_text()).collect()
}

/// A task of `desk`; `result` is JSON.
pub fn task(status: &str, result: &str) -> String {
    format!(
        r#"{{"id":"t1","kind":"pluginTask","status":"{status}","label":{{"kind":"text","text":"Tidy"}},"createdAt":7,
        "progress":{{"phase":"working","bytesDone":0,"itemsDone":0}},"attempt":1,
        "task":{{"pluginId":"desk","taskName":"tidy","pluginVersion":"0.1.0","quiet":true}},"result":{result}}}"#
    )
}

impl Plugins {
    pub fn answer(
        &mut self,
        ask: &PluginAsk,
        call: &CoreCall,
        key: String,
    ) -> Result<CoreReply, CoreFailure> {
        self.asks.push(ask.clone());
        let json = match ask {
            PluginAsk::List => LIST.to_owned(),
            PluginAsk::Settings(_) => self.settings(),
            PluginAsk::SaveSettings { revision, .. } => {
                if std::mem::take(&mut self.is_changed_meanwhile) {
                    self.size.0 += 1;
                }
                if *revision != self.size.0 {
                    return Err(failure("CONFLICT"));
                }
                self.size = (self.size.0 + 1, 20);
                self.settings()
            }
            PluginAsk::RunCommand { .. } => self.outcome.clone(),
            PluginAsk::Plan(_) => PLAN.to_owned(),
            PluginAsk::CancelForm { .. } | PluginAsk::DiscardPlan(_) => "null".to_owned(),
            PluginAsk::OfScreen { .. } => "null".to_owned(),
            PluginAsk::OfPage { ask, .. } => match ask {
                PageAsk::StartTask { .. } => task("running", "{}"),
                PageAsk::FileUrl(_) | PageAsk::TextUrl(_) => {
                    r#"{"token":"abc.def","expiresInSeconds":60}"#.to_owned()
                }
                PageAsk::Data(DataCall::Set(..)) | PageAsk::CancelTask(_) => "null".to_owned(),
                _ => return Err(failure("NOT_FOUND")),
            },
        };
        // What this file writes is as agreed.
        let exchange = Exchange::new(call.clone(), key);
        Ok(exchange.answer(Json::parse(&json).unwrap()).unwrap())
    }

    fn settings(&self) -> String {
        let (revision, size) = self.size;
        format!(
            r#"{{"revision":{revision},"values":{{"size":{size}}},"sets":{{"phone":{{}}}},"secrets":{{}},
            "schema":{{"type":"object","properties":{{"size":{{"type":"integer","title":"Size"}}}}}}}}"#
        )
    }

    /// What was asked since this was asked last.
    pub fn take_asks(&mut self) -> Vec<PluginAsk> {
        std::mem::take(&mut self.asks)
    }
}

fn failure(code: &str) -> CoreFailure {
    CoreFailure {
        code: code.to_owned(),
        message: "no".to_owned(),
        reason: String::new(),
    }
}
