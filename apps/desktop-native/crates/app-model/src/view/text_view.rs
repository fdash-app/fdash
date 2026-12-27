//! The words around a text, in the user's language: the shared logic gives their keys (`fdash_text_model`'s `said.rs`).

use fdash_contracts::{TextFrameDto, TextPanelViewDto, TextToolViewDto};

use crate::app::App;
use crate::text::{Panel, Said, SaidValue, TextBody, TextTool, TextViewer};

/// All that is drawn of a text.
#[derive(Debug, Clone, PartialEq)]
pub struct TextView {
    pub words: TextWords,
    pub body: TextBody,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextWords {
    pub status: String,
    /// Where the reader is.
    pub place: String,
    pub note: Option<TextNote>,
    pub tools: Vec<TextToolButton>,
    pub panel: Option<TextToolPanel>,
    /// What the place of the thumb is called while it is held.
    pub bar: Option<String>,
}

/// Said beside the status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextNote {
    pub text: String,
    /// A failure, with the button to try again.
    pub retry: Option<TextToolButton>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextToolButton {
    pub tool: TextTool,
    pub text: String,
    /// The accessible name and the tooltip, with the key.
    pub label: String,
    pub is_on: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextToolPanel {
    pub label: String,
    /// What its field holds.
    pub text: String,
    pub tools: Vec<TextToolButton>,
    pub outcome: String,
}

impl App {
    pub(crate) fn text_view(&self, viewer: &TextViewer) -> TextView {
        let body = viewer.body();
        let words = self.words_of(&body.frame);
        TextView { words, body }
    }

    fn words_of(&self, frame: &TextFrameDto) -> TextWords {
        let place: Vec<_> = frame.place.iter().map(|said| self.said(said)).collect();
        let retry = TextToolViewDto {
            tool: TextTool::Retry,
            key: None,
            is_on: false,
        };
        let note = frame.note.as_ref().map(|note| TextNote {
            text: self.said(&note.said),
            retry: note.is_failure.then(|| self.tool_button(&retry)),
        });
        let bar = frame.bar.as_ref().and_then(|bar| bar.label.as_ref());
        TextWords {
            status: self.said(&frame.status),
            place: place.join(" · "),
            note,
            tools: self.tool_buttons(&frame.tools),
            panel: frame.panel.as_ref().map(|panel| self.tool_panel(panel)),
            bar: bar.map(|label| self.said(label)),
        }
    }

    pub(crate) fn said(&self, said: &Said) -> String {
        let written = |value: &SaidValue| match value {
            SaidValue::Count(value) => crate::count(value.count),
            SaidValue::Size(value) => self.formats.size(value.bytes),
            SaidValue::Text(value) => value.text.to_string_lossy().into_owned(),
        };
        let values = said.values.iter();
        let values: Vec<_> = values
            .map(|(name, value)| (name.to_string_lossy().into_owned(), written(value)))
            .collect();
        let values: Vec<_> = values
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        let key = format!("textViewer.said.{}", said.key.as_str());
        self.texts.fill(&key, &values)
    }

    pub(super) fn panel_name(&self, panel: Panel) -> String {
        let key = format!("textViewer.panels.{}", panel.as_str());
        self.texts.get(&key)
    }

    fn tool_panel(&self, panel: &TextPanelViewDto) -> TextToolPanel {
        let outcome = panel.outcome.as_ref();
        TextToolPanel {
            label: self.panel_name(panel.panel),
            text: panel.text.to_string_lossy().into_owned(),
            tools: self.tool_buttons(&panel.tools),
            outcome: outcome.map_or_else(String::new, |outcome| self.said(outcome)),
        }
    }

    fn tool_buttons(&self, tools: &[TextToolViewDto]) -> Vec<TextToolButton> {
        tools.iter().map(|tool| self.tool_button(tool)).collect()
    }

    fn tool_button(&self, view: &TextToolViewDto) -> TextToolButton {
        let key = format!("textViewer.tools.{}", view.tool.as_str());
        let label = self.texts.get(&format!("{key}.label"));
        TextToolButton {
            tool: view.tool,
            text: self.texts.get(&format!("{key}.text")),
            label: match &view.key {
                Some(chord) => format!("{label} ({})", chord.to_string_lossy()),
                None => label,
            },
            is_on: view.is_on,
        }
    }
}
