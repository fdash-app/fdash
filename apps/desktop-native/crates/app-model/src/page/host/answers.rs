//! What the page asks: the calls, the answers asked for ahead, and what comes back from the app.

use fdash_contracts::{
    Contract as _, ErrorBody, FORM_VALUES_SCHEMA, FormValuesDto, FrameFileUrlResult,
    FrameRendition, FrameToHostRpcCallMethod as Method, HostToFrame, HostToFrameInitSlot,
    HostToFrameRpcError, HostToFrameRpcResult, VfsPathDto, Wire as _, parse_with,
};
use fdash_json::{Json, Record};

use super::super::ahead::{Ahead, Taken};
use super::super::calls::{AskId, PageAnswer, PageAsk, PageCall};
use super::super::rules::{Rules, checked_answer};
use super::{PageHost, Purpose, RenditionFrame};
use crate::image::{Extent, fitted_edge};

impl PageHost {
    /// While the page loads, the core is asked for what a viewer's page asks first, so that its file comes without
    /// waiting for a round trip of the page's own.
    pub(super) fn ask_ahead(&mut self) {
        if let Some(path) = self.shown_file() {
            self.file_url = Ahead::Waiting(None);
            self.ask(Purpose::FileUrlAhead, PageAsk::FileUrl(path.clone()));
            if let Some(RenditionFrame { size, pixel_ratio }) = self.frame {
                self.rendition = Ahead::Waiting(None);
                let call = PageAsk::Rendition {
                    path,
                    edge: fitted_edge(size, pixel_ratio, None),
                    with_facts: true,
                };
                self.ask(Purpose::RenditionAhead, call);
            }
        }
        if self.rights.uses_settings {
            self.settings = Ahead::Waiting(None);
            self.ask(Purpose::SettingsAhead, PageCall::Settings);
        }
    }

    /// The file whose addresses are asked for ahead.
    fn shown_file(&self) -> Option<VfsPathDto> {
        let is_viewer = self.start.slot == HostToFrameInitSlot::Viewer;
        let file = self.start.file.as_ref();
        file.filter(|_| is_viewer && self.rights.reads_files)
            .map(|file| file.path.clone())
    }

    /// What was asked ahead and came in time for the start.
    pub(super) fn settled(&mut self) -> (Option<FrameFileUrlResult>, Option<FrameRendition>) {
        let url = self.file_url.take_settled();
        let rendition = self.rendition.take_settled();
        (
            url.and_then(|value| FrameFileUrlResult::parse(value).ok()),
            rendition.and_then(|value| FrameRendition::parse(value).ok()),
        )
    }

    pub(super) fn call(&mut self, id: u64, method: Method, params: Json) {
        let rules = Rules {
            start: &self.start,
            rights: self.rights,
            jobs: &self.jobs,
        };
        let call = match rules.check(method, params) {
            Ok(call) => call,
            Err(error) => return self.refuse(id, error),
        };
        match &call {
            PageCall::Core(PageAsk::FileUrl(path)) if self.shown_file().as_ref() == Some(path) => {
                match self.file_url.take(id) {
                    Taken::Nothing(_) => {}
                    Taken::Later => return,
                    Taken::Now(id, answer) => return self.file_url_came(id, answer),
                }
            }
            PageCall::Core(PageAsk::Rendition { path, edge, .. })
                if self.shown_file().as_ref() == Some(path) =>
            {
                match self.rendition.take((id, *edge)) {
                    Taken::Nothing(_) => {}
                    Taken::Later => return,
                    Taken::Now((id, edge), answer) => {
                        return self.rendition_came(id, edge, answer);
                    }
                }
            }
            PageCall::Settings => match self.settings.take(id) {
                Taken::Nothing(_) => {}
                Taken::Later => return,
                Taken::Now(id, answer) => return self.answer(id, method, answer),
            },
            PageCall::SaveSettings(_) => self.settings.forget(),
            _ => {}
        }
        self.ask(Purpose::Call { id, method }, call);
    }

    /// The app's answer to an ask.
    pub fn answered(&mut self, ask: AskId, answer: PageAnswer) {
        let Some(purpose) = self.asks.remove(&ask) else {
            return;
        };
        match purpose {
            Purpose::Call { id, method } => self.answer(id, method, answer),
            Purpose::FileUrlAhead => {
                if let Some((id, answer)) = self.file_url.came(answer) {
                    self.file_url_came(id, answer);
                }
            }
            Purpose::RenditionAhead => match self.smaller(&answer) {
                Some(call) => {
                    let first = answer.unwrap_or_default();
                    self.ask(Purpose::SmallerAhead(first), call);
                }
                None => self.rendition_ready(answer),
            },
            Purpose::SmallerAhead(first) => {
                let answer = match answer {
                    Ok(smaller) => with_size_of(&first, smaller),
                    Err(_) => first,
                };
                self.rendition_ready(Ok(answer));
            }
            Purpose::SettingsAhead => {
                if let Some((id, answer)) = self.settings.came(answer) {
                    self.answer(id, Method::SettingsGet, answer);
                }
            }
            // The message is the whole context, so a newer change says all of this one too.
            Purpose::Context(change) if change != self.change => {}
            Purpose::Context(_) => {
                let values = answer.ok();
                let known = values.and_then(|values| {
                    parse_with::<FormValuesDto>(&FORM_VALUES_SCHEMA, values).ok()
                });
                self.tell_context(known.map(|values| values.to_json()));
            }
            // A job is answered with `job_found`.
            Purpose::Job { .. } => {}
        }
    }

    /// The ask for the source fitted into the page, when the first answer tells its size and a smaller rendition does.
    fn smaller(&self, first: &PageAnswer) -> Option<PageAsk> {
        let RenditionFrame { size, pixel_ratio } = self.frame?;
        let first = first.as_ref().ok()?.as_object()?;
        let edge = first.get("edge")?.as_number()?;
        let source = first.get("pixelSize")?.as_object()?;
        let side = |name: &str| source.get(name).and_then(Json::as_number);
        let source = Extent::new(side("width")?, side("height")?);
        let fitted = fitted_edge(size, pixel_ratio, Some(source));
        // Rendition sizes double, so a smaller one exists only at half the size.
        let is_worth_it = u32::try_from(fitted).is_ok_and(|fitted| f64::from(fitted) <= edge / 2.0);
        let path = self.shown_file().filter(|_| is_worth_it)?;
        Some(PageAsk::Rendition {
            path,
            edge: fitted,
            with_facts: false,
        })
    }

    fn rendition_ready(&mut self, answer: PageAnswer) {
        if let Some(((id, edge), answer)) = self.rendition.came(answer) {
            self.rendition_came(id, edge, answer);
        }
    }

    /// The address asked for ahead; a failure is asked again.
    fn file_url_came(&mut self, id: u64, answer: PageAnswer) {
        match (answer, self.shown_file()) {
            (Err(_), Some(path)) => {
                let method = Method::FileUrl;
                self.ask(Purpose::Call { id, method }, PageAsk::FileUrl(path));
            }
            (answer, _) => self.answer(id, Method::FileUrl, answer),
        }
    }

    /// The rendition asked for ahead; one that does not suit what the page asks for is asked again.
    fn rendition_came(&mut self, id: u64, edge: u64, answer: PageAnswer) {
        let method = Method::RenditionUrl;
        let suits = answer.as_ref().is_ok_and(|value| suits(value, edge));
        match self.shown_file().filter(|_| !suits) {
            Some(path) => {
                let call = PageAsk::Rendition {
                    path,
                    edge,
                    with_facts: false,
                };
                self.ask(Purpose::Call { id, method }, call);
            }
            None => self.answer(id, method, answer),
        }
    }

    fn answer(&mut self, id: u64, method: Method, answer: PageAnswer) {
        let result = match checked_answer(method, answer) {
            Ok(result) => result,
            Err(error) => return self.refuse(id, error),
        };
        if self.rights.uses_settings && matches!(method, Method::SettingsGet | Method::SettingsSet)
        {
            self.told_settings = Some(result.clone());
        }
        let started = (method == Method::TaskStart).then(|| {
            let job = result.as_object().and_then(|result| result.get("jobId"));
            job.and_then(Json::as_text)
                .map(|id| id.to_string_lossy().into_owned())
        });
        self.post(HostToFrame::RpcResult(HostToFrameRpcResult { id, result }));
        if let Some(job) = started.flatten() {
            let news = self.jobs.known(&job);
            self.tell_jobs(news);
        }
    }

    fn refuse(&mut self, id: u64, error: ErrorBody) {
        self.post(HostToFrame::RpcError(HostToFrameRpcError { id, error }));
    }
}

/// Whether a rendition asked for ahead answers an ask at `edge`: there is none at any size, it is large enough, or it
/// is known to be the source fitted into the page.
fn suits(rendition: &Json, edge: u64) -> bool {
    let Some(rendition) = rendition.as_object() else {
        return false;
    };
    let is_large_enough = || {
        let largest = rendition.get("edge").and_then(Json::as_number);
        let asked = u32::try_from(edge).unwrap_or(u32::MAX);
        largest.unwrap_or_default() >= f64::from(asked)
    };
    rendition.get("url").is_none() || rendition.get("pixelSize").is_some() || is_large_enough()
}

/// The size is the same file's; it is kept when the second answer has none.
fn with_size_of(first: &Json, second: Json) -> Json {
    let size = first.as_object().and_then(|first| first.get("pixelSize"));
    match (size, second) {
        (Some(size), Json::Object(second)) => {
            let fields = std::iter::once(("pixelSize".into(), size.clone())).chain(second);
            Json::Object(fields.collect::<Record<Json>>())
        }
        (_, second) => second,
    }
}
