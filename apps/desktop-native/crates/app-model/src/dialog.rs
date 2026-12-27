//! A dialog as data: what it says, its one field, choice and check box, its buttons, and where the focus is. Any
//! drawing shows all of them with one component.

use fdash_contracts::{JobQuestionDto, TransferPlanRequestKind};
use fdash_domain::VfsPath;
use fdash_screen_model::UserAction;

use crate::chord::KeyPress;
use crate::tab::TabId;

#[derive(Debug, Clone, PartialEq)]
pub struct Dialog {
    pub title: String,
    pub lines: Vec<String>,
    /// The names of what it is about.
    pub items: Vec<String>,
    /// Terms with their values, such as the sizes of two files.
    pub details: Vec<(String, String)>,
    pub field: Option<Field>,
    pub choice: Option<Choice>,
    pub check: Option<Check>,
    pub buttons: Vec<Button>,
    pub error: Option<String>,
    /// The core works on the answer: the buttons rest.
    pub is_busy: bool,
    pub focus: DialogPart,
    pub purpose: Purpose,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub label: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    /// Ids with their texts.
    pub options: Vec<(String, String)>,
    pub chosen: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub text: String,
    pub is_on: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub id: String,
    pub text: String,
    pub tone: Tone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Primary,
    Danger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogPart {
    Field,
    Choice,
    Check,
    Button(usize),
}

/// What the dialog's answer is for.
#[derive(Debug, Clone, PartialEq)]
pub enum Purpose {
    Transfer {
        kind: TransferPlanRequestKind,
        sources: Vec<VfsPath>,
    },
    CreateFolder {
        parent: VfsPath,
    },
    Rename {
        path: VfsPath,
    },
    Delete {
        paths: Vec<VfsPath>,
    },
    Answer {
        job: String,
        question: JobQuestionDto,
    },
    /// The review of a plan that a plugin proposed.
    Plan {
        plan: String,
        /// The job of the task that left it.
        task: Option<String>,
    },
    /// Before a press in a described screen.
    Press {
        tab: TabId,
        press: UserAction,
    },
    /// Only tells something.
    Info,
}

/// What the user did in a dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogOutcome {
    Open,
    /// Escape or the button that means no.
    Closed,
    Pressed(String),
}

pub const CANCEL: &str = "cancel";
pub const CONFIRM: &str = "confirm";

impl Dialog {
    pub fn new(title: String, purpose: Purpose) -> Self {
        Self {
            title,
            lines: Vec::new(),
            items: Vec::new(),
            details: Vec::new(),
            field: None,
            choice: None,
            check: None,
            buttons: Vec::new(),
            error: None,
            is_busy: false,
            focus: DialogPart::Button(0),
            purpose,
        }
    }

    pub fn button(mut self, id: impl Into<String>, text: String, tone: Tone) -> Self {
        self.buttons.push(Button {
            id: id.into(),
            text,
            tone,
        });
        self
    }

    /// Puts the focus where the user answers first: the field, else the button Enter presses.
    pub fn focused(mut self) -> Self {
        self.focus = match self.field {
            Some(_) => DialogPart::Field,
            None => DialogPart::Button(self.default_button()),
        };
        self
    }

    /// The button Enter presses from a field.
    pub fn default_button(&self) -> usize {
        let is_main = |button: &Button| button.tone != Tone::Plain;
        self.buttons.iter().position(is_main).unwrap_or_default()
    }

    fn parts(&self) -> Vec<DialogPart> {
        let field = self.field.as_ref().map(|_| DialogPart::Field);
        let choice = self.choice.as_ref().map(|_| DialogPart::Choice);
        let check = self.check.as_ref().map(|_| DialogPart::Check);
        let buttons = (0..self.buttons.len()).map(DialogPart::Button);
        field
            .into_iter()
            .chain(choice)
            .chain(check)
            .chain(buttons)
            .collect()
    }

    fn move_focus(&mut self, forward: bool) {
        let parts = self.parts();
        let at = parts
            .iter()
            .position(|part| *part == self.focus)
            .unwrap_or_default();
        let step = if forward {
            1
        } else {
            parts.len().saturating_sub(1)
        };
        if let Some(part) = parts.get((at + step) % parts.len().max(1)) {
            self.focus = *part;
        }
    }

    fn choose(&mut self, forward: bool) {
        if let Some(choice) = &mut self.choice {
            let last = choice.options.len().saturating_sub(1);
            choice.chosen = if forward {
                (choice.chosen + 1).min(last)
            } else {
                choice.chosen.saturating_sub(1)
            };
        }
    }

    pub fn key(&mut self, press: &KeyPress) -> DialogOutcome {
        let part = self.focus;
        match (press.chord().as_deref().unwrap_or_default(), part) {
            ("Escape", _) => return DialogOutcome::Closed,
            ("Tab", _) => self.move_focus(true),
            ("Shift+Tab", _) => self.move_focus(false),
            ("Enter" | "NumpadEnter" | "Space", DialogPart::Button(index)) => {
                return self.press(index);
            }
            ("Enter" | "NumpadEnter", _) => return self.press(self.default_button()),
            ("Space", DialogPart::Check) => self.toggle(),
            ("ArrowDown" | "ArrowRight", DialogPart::Choice) => self.choose(true),
            ("ArrowUp" | "ArrowLeft", DialogPart::Choice) => self.choose(false),
            ("ArrowRight", DialogPart::Button(_)) => self.move_focus(true),
            ("ArrowLeft", DialogPart::Button(_)) => self.move_focus(false),
            _ => {}
        }
        DialogOutcome::Open
    }

    pub fn toggle(&mut self) {
        if let Some(check) = &mut self.check {
            check.is_on = !check.is_on;
        }
    }

    pub fn press(&self, index: usize) -> DialogOutcome {
        match self.buttons.get(index) {
            Some(button) if button.id == CANCEL => DialogOutcome::Closed,
            Some(button) if !self.is_busy => DialogOutcome::Pressed(button.id.clone()),
            _ => DialogOutcome::Open,
        }
    }
}
