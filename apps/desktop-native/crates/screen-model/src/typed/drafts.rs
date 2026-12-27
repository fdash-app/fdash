//! What stands in fields and cells instead of the plugin's value.

/// Why a text is not told to the plugin; the renderer says it in the user's language.
pub use fdash_contracts::CarriedScreenNoticesItemNotStoredProblem as DraftProblem;
pub use fdash_contracts::ScreenMessageChangeValue as DraftValue;
use fdash_contracts::{
    CarriedScreenNoticesItemNotStoredProblemMinOrMaxOrLong as Limit,
    CarriedScreenNoticesItemNotStoredProblemMinOrMaxOrLongKind as LimitKind,
};
use fdash_contracts::{
    ScreenColumn, ScreenColumnKind, ScreenElementTextField, ScreenElementTextFieldKind,
};
use fdash_json::{WireText, is_space};

use crate::described::Id;
use crate::ordered::Ordered;

/// A cell by the keys of its row and column.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CellPlace {
    pub table: Id,
    pub row: WireText,
    pub column: WireText,
}

/// Where something was typed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum At {
    Field(Id),
    Cell(CellPlace),
}

impl At {
    /// The field, or the table of the cell.
    pub const fn element(&self) -> &Id {
        match self {
            Self::Field(id) => id,
            Self::Cell(cell) => &cell.table,
        }
    }
}

/// What the user typed and the plugin has not confirmed: it is what the field shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub value: DraftValue,
    pub problem: Option<DraftProblem>,
    /// Where the caret belongs, when fdash itself wrote the text into the field.
    pub caret: Option<usize>,
}

impl Draft {
    pub const fn of(value: DraftValue) -> Self {
        Self {
            value,
            problem: None,
            caret: None,
        }
    }
}

pub type Drafts = Ordered<At, Draft>;

/// A value as a text, for telling that it is lost.
pub fn text_value(value: &DraftValue) -> WireText {
    match value {
        DraftValue::Text(text) => text.clone(),
        DraftValue::Bool(value) => WireText::from(value.to_string()),
    }
}

/// What a field or a column for numbers takes.
#[derive(Debug, Clone, Copy)]
pub struct NumberRules {
    is_number: bool,
    min: Option<f64>,
    max: Option<f64>,
    is_required: bool,
}

impl From<&ScreenColumn> for NumberRules {
    fn from(column: &ScreenColumn) -> Self {
        Self {
            is_number: column.kind == Some(ScreenColumnKind::Number),
            min: column.min,
            max: column.max,
            is_required: column.required,
        }
    }
}

impl From<&ScreenElementTextField> for NumberRules {
    fn from(field: &ScreenElementTextField) -> Self {
        Self {
            is_number: field.kind == Some(ScreenElementTextFieldKind::Number),
            min: field.min,
            max: field.max,
            is_required: field.required,
        }
    }
}

/// What is wrong with a text typed into a field or a cell (`most`: how many UTF-16 units one there may have).
pub fn text_problem(
    rules: impl Into<NumberRules>,
    typed: &WireText,
    most: usize,
) -> Option<DraftProblem> {
    if typed.units().count() > most {
        #[expect(clippy::cast_precision_loss, reason = "a limit of the contract")]
        return Some(limit(LimitKind::Long, most as f64));
    }
    number_problem(rules.into(), &typed.to_string_lossy())
}

const fn limit(kind: LimitKind, limit: f64) -> DraftProblem {
    DraftProblem::MinOrMaxOrLong(Limit { kind, limit })
}

fn number_problem(rules: NumberRules, typed: &str) -> Option<DraftProblem> {
    let text = typed.trim_matches(is_space);
    if !rules.is_number {
        return None;
    }
    if text.is_empty() {
        return rules.is_required.then_some(DraftProblem::Required);
    }
    let Some(number) = number_of(text) else {
        return Some(DraftProblem::Number);
    };
    if let Some(min) = rules.min.filter(|min| number < *min) {
        return Some(limit(LimitKind::Min, min));
    }
    let max = rules.max.filter(|max| number > *max)?;
    Some(limit(LimitKind::Max, max))
}

/// A finite number as `Number` of JavaScript reads it, which the plugin does with the text too.
fn number_of(text: &str) -> Option<f64> {
    let digits = |radix| {
        let digits = text.get(2..).filter(|digits| !digits.starts_with('+'))?;
        #[expect(clippy::cast_precision_loss, reason = "as JavaScript does")]
        u64::from_str_radix(digits, radix)
            .ok()
            .map(|number| number as f64)
    };
    let number = match text.get(..2) {
        Some("0x" | "0X") => digits(16)?,
        Some("0o" | "0O") => digits(8)?,
        Some("0b" | "0B") => digits(2)?,
        // Rust reads "inf" and "nan" as well.
        _ if text.contains(|one: char| one.is_alphabetic() && !matches!(one, 'e' | 'E')) => {
            return None;
        }
        _ => text.parse().ok()?,
    };
    number.is_finite().then_some(number)
}

#[cfg(test)]
mod tests {
    use super::number_of;

    #[test]
    fn numbers_are_read_as_in_javascript() {
        let cases = [
            ("1986", Some(1986.0)),
            ("-1.5e2", Some(-150.0)),
            (".5", Some(0.5)),
            ("0x10", Some(16.0)),
            ("0b11", Some(3.0)),
            ("+7", Some(7.0)),
            ("19x", None),
            ("1 000", None),
            ("1,5", None),
            ("inf", None),
            ("Infinity", None),
            ("nan", None),
            ("0x", None),
            ("-0x10", None),
        ];
        for (text, number) in cases {
            assert_eq!(number_of(text), number, "{text}");
        }
    }
}
