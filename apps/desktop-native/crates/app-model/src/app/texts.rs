//! The texts of files in tabs: what they ask goes to the core, and what comes back to them.

use fdash_domain::VfsPath;

use super::replies::Waiting;
use super::{App, Effect, MessageTone};
use crate::core_call::{CoreCall, CoreFailure, CoreReply};
use crate::jobs::error_text;
use crate::tab::{TabContent, TabId};
use crate::text::{
    ScanFailure, ScanProgress, TextAct, TextAsk, TextOption, TextOptions, TextViewer,
};
use crate::workspace::Side;

/// What a text asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TextQuestion {
    Range(u64),
    Token,
    Scan(u64),
}

/// The options of all texts, saved as settings of the plugin that shows them in the web app.
#[derive(Debug, Default)]
pub(super) struct SavedOptions {
    pub options: TextOptions,
    /// Known once they are read.
    revision: Option<u64>,
    /// The change under way.
    saving: Option<(TextOption, bool)>,
}

impl App {
    /// The text the panel shows.
    pub(crate) fn text_of(&self, side: Side) -> Option<&TextViewer> {
        self.texts_shown
            .get(&self.workspace.panel(side).active().id)
    }

    pub(super) fn text_mut(&mut self, side: Side) -> Option<&mut TextViewer> {
        self.texts_shown
            .get_mut(&self.workspace.panel(side).active().id)
    }

    /// Opens the texts of shown tabs, and lets those that went out of sight rest.
    pub(super) fn settle_texts(&mut self, before: [TabId; 2]) {
        for id in before {
            let is_shown = Side::BOTH
                .into_iter()
                .any(|side| *self.on_screen.get(side) == id);
            if let Some(text) = self.texts_shown.get_mut(&id).filter(|_| !is_shown) {
                text.rest();
            }
        }
        let options = self.text_options.options;
        self.settle_shown_texts(options);
        // A text may have switched them.
        if self.text_options.options != options {
            self.settle_shown_texts(self.text_options.options);
        }
    }

    fn settle_shown_texts(&mut self, options: TextOptions) {
        for side in Side::BOTH {
            let tab = self.workspace.panel(side).active();
            let TabContent::Text { path, place, .. } = &tab.content else {
                continue;
            };
            if !self.is_connected {
                continue;
            }
            let (id, path) = (tab.id.clone(), path.clone());
            let (now, place) = (self.now, *place);
            let text = self.texts_shown.entry(id.clone());
            let text = text.or_insert_with(|| TextViewer::new(place, options, now));
            text.set_options(options);
            let asks = text.settle(now);
            let kept = text.place();
            self.workspace.keep_place(&id, kept);
            for ask in asks {
                self.ask_for_text(&id, &path, ask);
            }
        }
    }

    fn ask_for_text(&mut self, id: &TabId, path: &VfsPath, ask: TextAsk) {
        let (request, question) = match ask {
            TextAsk::Range(ask) => {
                let request = CoreCall::Range {
                    path: path.clone(),
                    from: ask.from,
                    to: ask.to,
                };
                (request, TextQuestion::Range(ask.id))
            }
            TextAsk::Token => (CoreCall::TextToken(path.clone()), TextQuestion::Token),
            TextAsk::Scan(scan, ask) => (CoreCall::Scan(ask), TextQuestion::Scan(scan)),
            TextAsk::CancelScan(scan) => return self.cancel_scan(id, scan),
            TextAsk::Copy(text) => return self.effects.push(Effect::CopyText(text)),
            TextAsk::Toggle(option) => return self.toggle_option(option),
        };
        self.call(request, Waiting::Text(id.clone(), question));
    }

    fn cancel_scan(&mut self, id: &TabId, scan: u64) {
        let is_it = |waiting: &Waiting| matches!(waiting, Waiting::Text(tab, TextQuestion::Scan(asked)) if tab == id && *asked == scan);
        let mut waiting = self.waiting.iter();
        let call = waiting.find(|(_, waiting)| is_it(waiting));
        if let Some(call) = call.map(|(call, _)| *call) {
            self.waiting.remove(&call);
            self.effects.push(Effect::Cancel(call));
        }
    }

    /// Ends the scans of closed tabs: nobody waits for them.
    pub(super) fn cancel_closed_texts(&mut self) {
        let is_gone = |waiting: &Waiting| match waiting {
            Waiting::Text(tab, _) => self.workspace.find(tab).is_none(),
            _ => false,
        };
        let waiting = self.waiting.iter();
        let gone: Vec<_> = waiting
            .filter(|(_, waiting)| is_gone(waiting))
            .map(|(call, _)| *call)
            .collect();
        for call in gone {
            self.waiting.remove(&call);
            self.effects.push(Effect::Cancel(call));
        }
    }

    pub(super) fn text_answered(
        &mut self,
        id: &TabId,
        question: TextQuestion,
        result: Result<CoreReply, CoreFailure>,
    ) {
        let texts = &self.texts;
        let said = |failure: &CoreFailure| error_text(&failure.code, &failure.message, texts);
        let Some(text) = self.texts_shown.get_mut(id) else {
            return;
        };
        match (question, result) {
            (TextQuestion::Range(ask), Ok(CoreReply::Range(answer))) => {
                text.ranged(ask, Ok(answer))
            }
            (TextQuestion::Range(ask), Err(failure)) => text.ranged(ask, Err(said(&failure))),
            (TextQuestion::Token, Ok(CoreReply::TextToken { token, seconds })) => {
                text.token(Ok((token, seconds)));
            }
            (TextQuestion::Token, Err(failure)) => text.token(Err(said(&failure))),
            (TextQuestion::Scan(scan), Ok(CoreReply::Scan(answer))) => {
                text.scanned(scan, Ok(answer));
            }
            (TextQuestion::Scan(scan), Err(failure)) => {
                let why = match (failure.code.as_str(), failure.reason.as_str()) {
                    (_, "sourceChanged") => ScanFailure::Changed,
                    ("PERMISSION_DENIED", _) => ScanFailure::Token,
                    _ => ScanFailure::Lasting,
                };
                text.scanned(scan, Err((why, said(&failure))));
            }
            // An answer of another kind than asked cannot come: the exchange made it.
            _ => {}
        }
    }

    pub(super) fn progressed(&mut self, call: u64, progress: ScanProgress) {
        if let Some(Waiting::Text(id, TextQuestion::Scan(scan))) = self.waiting.get(&call)
            && let Some(text) = self.texts_shown.get_mut(id)
        {
            text.progressed(*scan, progress);
        }
    }

    pub(super) fn act_on_text(&mut self, side: Side, act: TextAct) {
        if matches!(
            act,
            TextAct::Pressed { .. } | TextAct::Tool(_) | TextAct::FieldPressed
        ) {
            self.focus(side);
            self.path_edit = None;
        }
        if let Some(text) = self.text_mut(side) {
            text.act(act);
        }
    }

    pub(super) fn ask_text_options(&mut self) {
        self.call(CoreCall::TextOptions, Waiting::TextOptions);
    }

    /// Switches an option at once; it goes back when it cannot be saved.
    fn toggle_option(&mut self, option: TextOption) {
        let is_on = self.text_options.options.toggle(option);
        // One that comes while another is saved is saved after it.
        if self.text_options.saving.is_none() {
            self.save_option(option, is_on);
        }
    }

    fn save_option(&mut self, option: TextOption, is_on: bool) {
        // Without the saved ones it holds until the app ends.
        if let Some(revision) = self.text_options.revision {
            self.text_options.saving = Some((option, is_on));
            let request = CoreCall::SaveTextOption {
                revision,
                option,
                is_on,
            };
            self.call(request, Waiting::SavedTextOption);
        }
    }

    pub(super) fn options_answered(&mut self, result: Result<CoreReply, CoreFailure>) {
        // Until a change is saved, what the core says of the options is old.
        if self.text_options.saving.is_none()
            && let Ok(CoreReply::TextOptions { revision, options }) = result
        {
            self.text_options.revision = Some(revision);
            self.text_options.options = options;
        }
    }

    pub(super) fn option_saved(&mut self, result: Result<CoreReply, CoreFailure>) {
        let saved = self.text_options.saving.take();
        if let Ok(CoreReply::TextOptions { revision, options }) = result {
            self.text_options.revision = Some(revision);
            let wanted = self.text_options.options;
            // Another one than was asked for is what the core insists on.
            let is_saved = saved.is_none_or(|(option, is_on)| options.is_on(option) == is_on);
            let unsaved = [TextOption::WordWrap, TextOption::LineNumbers]
                .into_iter()
                .find(|option| wanted.is_on(*option) != options.is_on(*option));
            match unsaved.filter(|_| is_saved) {
                Some(option) => self.save_option(option, wanted.is_on(option)),
                None => self.text_options.options = options,
            }
            return;
        }
        if let Some((option, _)) = saved {
            self.text_options.options.toggle(option);
        }
        // Another window may have changed them.
        self.ask_text_options();
        if let Some(text) = self.text_mut(self.workspace.active) {
            text.tell("The setting could not be saved.");
        } else {
            self.tell(
                "The setting could not be saved.".to_owned(),
                MessageTone::Error,
            );
        }
    }
}
