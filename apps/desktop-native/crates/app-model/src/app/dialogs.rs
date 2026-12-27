//! What the answers of dialogs do, and the dialogs of a job's question.

use fdash_contracts::{
    ChoiceAnswer, ConflictAnswer, ConflictPolicyDto, ConflictResolutionDto, JobQuestionDto,
    Wire as _,
};
use fdash_domain::EntryName;

use super::App;
use crate::app::replies::Waiting;
use crate::core_call::{CoreCall, CoreFailure};
use crate::dialog::{CANCEL, Check, Dialog, DialogOutcome, Purpose, Tone};
use crate::folder::RowName;
use crate::jobs::{LabelForm, job_label, path_text, question_id};
use crate::path_input::typed_place;

impl App {
    pub(super) fn dialog_pressed(&mut self, index: usize) {
        match self.dialog.as_ref().map(|dialog| dialog.press(index)) {
            Some(DialogOutcome::Closed) => self.close_dialog(),
            Some(DialogOutcome::Pressed(button)) => self.dialog_answered(&button),
            Some(DialogOutcome::Open) | None => {}
        }
    }

    pub(super) fn dialog_chosen(&mut self, index: usize) {
        let choice = self
            .dialog
            .as_mut()
            .and_then(|dialog| dialog.choice.as_mut());
        if let Some(choice) = choice.filter(|choice| index < choice.options.len()) {
            choice.chosen = index;
        }
    }

    pub(super) fn dialog_toggled(&mut self) {
        if let Some(dialog) = &mut self.dialog {
            dialog.toggle();
        }
    }

    /// Closes the dialog without an answer. A job's question waits then until its tile is pressed; a proposed plan
    /// is discarded.
    pub(super) fn close_dialog(&mut self) {
        match self.dialog.take().map(|dialog| dialog.purpose) {
            Some(Purpose::Answer { question, .. }) => {
                self.put_off.insert(question_id(&question));
            }
            Some(Purpose::Plan { plan, task }) => self.discard_plan(plan, task),
            _ => {}
        }
    }

    pub(super) fn dialog_failed(&mut self, failure: &CoreFailure) {
        let reason = self.reason(failure);
        match &mut self.dialog {
            Some(dialog) if dialog.is_busy => {
                dialog.is_busy = false;
                dialog.error = Some(reason);
            }
            _ => self.tell(reason, super::MessageTone::Error),
        }
    }

    pub(super) fn dialog_answered(&mut self, button: &str) {
        let Some(dialog) = self.dialog.as_ref().filter(|dialog| !dialog.is_busy) else {
            return;
        };
        let purpose = dialog.purpose.clone();
        let typed = dialog
            .field
            .as_ref()
            .map(|field| field.text.clone())
            .unwrap_or_default();
        let request = match purpose {
            Purpose::Info => return self.dialog = None,
            Purpose::Press { tab, press } => {
                self.dialog = None;
                if let Some(screen) = self.screen_mut(&tab) {
                    screen.act(press);
                }
                return;
            }
            Purpose::Answer { job, question } => {
                let applies_to_all = dialog.check.as_ref().is_some_and(|check| check.is_on);
                let answer = answer_to(&question, button, applies_to_all);
                self.begin(CoreCall::AnswerJob { job, answer }, Waiting::Answer);
                return;
            }
            Purpose::Plan { plan, .. } => {
                return self.begin(CoreCall::Submit { plan }, Waiting::Submit { lands: None });
            }
            Purpose::Delete { paths } => Ok((CoreCall::Delete(paths), None)),
            Purpose::Transfer { kind, sources } => {
                let chosen = dialog
                    .choice
                    .as_ref()
                    .and_then(|choice| choice.options.get(choice.chosen));
                let policy = chosen.and_then(|(id, _)| ConflictPolicyDto::from_text(id));
                match typed_place(&typed) {
                    Ok(Some(target)) => {
                        let policy = policy.unwrap_or(ConflictPolicyDto::Ask);
                        Ok((
                            CoreCall::Transfer {
                                kind,
                                sources,
                                target,
                                policy,
                            },
                            None,
                        ))
                    }
                    _ => Err(self
                        .texts
                        .fill("fileActions.targetNotFolder", &[("path", &typed)])),
                }
            }
            Purpose::CreateFolder { parent } => {
                self.named(&typed, |name| CoreCall::CreateFolder { parent, name })
            }
            Purpose::Rename { path } => self.named(&typed, |name| CoreCall::Rename { path, name }),
        };
        match request {
            Ok((request, lands)) => self.begin(request, Waiting::Plan { lands }),
            Err(error) => {
                if let Some(dialog) = &mut self.dialog {
                    dialog.error = Some(error);
                }
            }
        }
    }

    /// A change that makes an entry of the typed name, on which the cursor lands then.
    fn named(
        &self,
        typed: &str,
        request: impl FnOnce(EntryName) -> CoreCall,
    ) -> Result<(CoreCall, Option<(String, RowName)>), String> {
        let Ok(name) = EntryName::parse(typed) else {
            return Err(self.texts.get("fileActions.rename.invalid"));
        };
        let tab = self.workspace.active_tab().id.clone();
        Ok((request(name.clone()), Some((tab, RowName::Entry(name)))))
    }

    fn begin(&mut self, request: CoreCall, waiting: Waiting) {
        if let Some(dialog) = &mut self.dialog {
            dialog.is_busy = true;
            dialog.error = None;
        }
        self.call(request, waiting);
    }

    /// Opens the question of a job.
    pub(super) fn ask(&mut self, job: &str) {
        let Some(job) = self.jobs.find(job) else {
            return;
        };
        let Some(question) = job.question.clone() else {
            return;
        };
        let label = job_label(&job.label, &self.texts, LabelForm::Long);
        let purpose = Purpose::Answer {
            job: job.id.clone(),
            question: question.clone(),
        };
        let dialog = match &question {
            JobQuestionDto::Conflict(question) => {
                let target = path_text(&question.target);
                let values = [("job", label.as_str()), ("target", target.as_str())];
                let describe = |size: Option<f64>, mtime: Option<i64>| {
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "a file's size"
                    )]
                    let size = size.map(|size| self.formats.size(size as u64));
                    let date = mtime.map(|mtime| self.formats.date(mtime));
                    size.into_iter().chain(date).collect::<Vec<_>>().join(", ")
                };
                let term = |key: &str| self.texts.get(&format!("conflict.{key}"));
                let mut dialog = Dialog::new(term("title"), purpose);
                dialog.lines = vec![self.texts.fill("conflict.question", &values)];
                dialog.details = vec![
                    (
                        term("existing"),
                        describe(question.target_size, question.target_mtime_ms),
                    ),
                    (
                        term("incoming"),
                        describe(question.source_size, question.source_mtime_ms),
                    ),
                    (term("from"), path_text(&question.source)),
                ];
                dialog.check = Some(Check {
                    text: term("applyToAll"),
                    is_on: false,
                });
                // The first one has the focus: the safest.
                for resolution in ["skip", "rename", "overwrite"] {
                    dialog = dialog.button(resolution, term(resolution), Tone::Plain);
                }
                dialog
            }
            JobQuestionDto::Choice(question) => {
                let asks = self.texts.fill("choice.asks", &[("job", &label)]);
                let mut dialog =
                    Dialog::new(question.title.to_string_lossy().into_owned(), purpose);
                dialog.lines = vec![asks, question.message.to_string_lossy().into_owned()];
                for choice in &question.choices {
                    let text = choice.label.to_string_lossy().into_owned();
                    dialog = dialog.button(choice.id.to_string_lossy(), text, Tone::Plain);
                }
                dialog
            }
            JobQuestionDto::InvalidName(question) => {
                let target = path_text(&question.target);
                let problem = format!("invalidName.problem.{}", question.problem.as_str());
                let reason = self.texts.get(&problem);
                let values = [
                    ("job", label.as_str()),
                    ("target", target.as_str()),
                    ("reason", reason.as_str()),
                ];
                let mut dialog = Dialog::new(self.texts.get("invalidName.title"), purpose);
                dialog.lines = vec![self.texts.fill("invalidName.question", &values)];
                // Another name needs a dialog of its own; the prototype leaves the job waiting.
                dialog.button(CANCEL, self.texts.get("fileActions.cancel"), Tone::Plain)
            }
        };
        self.dialog = Some(dialog.focused());
    }
}

fn answer_to(question: &JobQuestionDto, button: &str, apply_to_all: bool) -> fdash_contracts::Json {
    let question_id = question_id(question).into();
    match question {
        JobQuestionDto::Conflict(_) => ConflictAnswer {
            question_id,
            resolution: ConflictResolutionDto::from_text(button)
                .unwrap_or(ConflictResolutionDto::Skip),
            apply_to_all,
        }
        .to_json(),
        JobQuestionDto::Choice(_) | JobQuestionDto::InvalidName(_) => ChoiceAnswer {
            question_id,
            choice: button.into(),
        }
        .to_json(),
    }
}
