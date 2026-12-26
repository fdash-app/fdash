//! The elements of a described screen that a drawing knows. What the contract adds later is [`Element::Unknown`].

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Info,
    Success,
    Warning,
    Error,
    Quiet,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Element {
    /// The whole screen.
    Group {
        children: Vec<String>,
    },
    Section {
        title: String,
        children: Vec<String>,
        actions: Vec<String>,
    },
    Split {
        main: Vec<String>,
        /// The title and the parts of the details, when something is chosen.
        details: Option<(String, Vec<String>)>,
        empty: Option<String>,
    },
    Toolbar {
        children: Vec<String>,
    },
    Footer {
        children: Vec<String>,
    },
    Dialog {
        title: String,
        children: Vec<String>,
    },
    Text {
        text: String,
        is_quiet: bool,
        is_strong: bool,
        tone: Option<Tone>,
    },
    Banner {
        tone: Tone,
        text: String,
        children: Vec<String>,
    },
    /// `share` from 0 to 1; `None` when nobody knows.
    Progress {
        label: String,
        share: Option<f64>,
        can_cancel: bool,
    },
    Button(ScreenButton),
    Link {
        label: String,
        url: String,
    },
    TextField {
        field: ScreenField,
        value: String,
        placeholder: Option<String>,
    },
    Checkbox {
        field: ScreenField,
        value: bool,
    },
    /// Options by key and label.
    Select {
        field: ScreenField,
        value: String,
        options: Vec<(String, String)>,
    },
    Filter {
        label: String,
        value: String,
        options: Vec<FilterOption>,
    },
    Table(Table),
    Cards {
        label: String,
        items: Vec<Card>,
    },
    /// Names with values.
    Facts {
        items: Vec<(String, String)>,
    },
    /// Drawn as nothing.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenField {
    pub label: String,
    pub info: Option<String>,
    pub error: Option<String>,
    pub is_disabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenButton {
    pub label: String,
    pub is_primary: bool,
    pub is_danger: bool,
    pub is_disabled: bool,
    pub is_busy: bool,
    pub error: Option<String>,
}

impl ScreenButton {
    pub const fn is_ready(&self) -> bool {
        !self.is_disabled && !self.is_busy
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterOption {
    pub key: String,
    pub label: String,
    pub count: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub label: String,
    pub columns: Vec<Column>,
    pub row_count: usize,
    /// In place of the rows: a title and buttons.
    pub empty: Option<(String, Vec<String>)>,
    pub follows_cursor: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    pub title: String,
    pub is_number: bool,
    pub is_editable: bool,
    pub is_wide: bool,
    /// No wider than what it shows.
    pub fits: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    pub key: String,
    pub cells: Vec<Cell>,
    pub is_heading: bool,
    pub opens: bool,
    /// By their ids.
    pub actions: Vec<(String, ScreenButton)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cell {
    pub text: String,
    pub info: Option<String>,
    pub tone: Option<Tone>,
    pub error: Option<String>,
    /// The value before a change.
    pub was: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub key: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub text: Option<String>,
    pub is_selected: bool,
    pub facts: Vec<String>,
}
