//! The messages of the page, and how the text is after each.

use fdash_contracts::{
    TextEditStepDto, TextEditStepKind, TextEditToldDto, TextEditToldOpen, TextEditedDto,
    TextEditedShown, TextLineEndDto,
};
use fdash_file_changes::{Step, StepKind};
use fdash_text_edit::{EditStep, EditedText, LineEnd, Turned, Typed};
use fdash_text_model::Charset;

use crate::{FILE, TEXT, base64};

/// What a message did: the steps to keep, and where the cursor goes when the text is to be shown anew.
#[derive(Debug, Default)]
struct Done {
    steps: Vec<EditStep>,
    caret: Option<usize>,
}

impl Done {
    fn turned(turned: Option<Turned>) -> Self {
        turned.map_or_default(|Turned { steps, caret }| Self {
            steps,
            caret: Some(caret),
        })
    }

    fn step(step: Option<EditStep>) -> Self {
        Self {
            steps: step.into_iter().collect(),
            caret: None,
        }
    }
}

pub(crate) fn tell(page: &mut Option<EditedText>, told: TextEditToldDto) -> Option<TextEditedDto> {
    let done = match told {
        TextEditToldDto::Open(open) => {
            *page = Some(self::open(&open)?);
            Done {
                steps: Vec::new(),
                caret: Some(0),
            }
        }
        told => act(page.as_mut()?, &told)?,
    };
    Some(edited(page.as_ref()?, done))
}

fn act(text: &mut EditedText, told: &TextEditToldDto) -> Option<Done> {
    Some(match told {
        // Another file is another page.
        TextEditToldDto::Open(_) => return None,
        TextEditToldDto::Typed(told) => {
            let how = Typed {
                caret: usize::try_from(told.caret).ok()?,
                composition: told.composition,
            };
            Done::step(TEXT.with_borrow(|after| text.typed(after, how)))
        }
        TextEditToldDto::Undo => Done::turned(text.undo()),
        TextEditToldDto::Redo => Done::turned(text.redo()),
        TextEditToldDto::ToUtf8 => Done::step(text.change_to_utf8()),
        TextEditToldDto::Saved(told) => {
            text.saved(told.number).ok()?;
            Done::default()
        }
        TextEditToldDto::OneStep => Done::step(Some(text.as_one_step())),
        TextEditToldDto::KeepOver => Done::step(text.keep_over(FILE.take())),
    })
}

fn open(open: &TextEditToldOpen) -> Option<EditedText> {
    let charset = match &open.upper {
        Some(upper) => Charset::one_byte(open.encoding, &upper.to_string_lossy()),
        None => Charset::of(open.encoding),
    };
    let steps: Option<Vec<_>> = open.steps.iter().map(step_of).collect();
    EditedText::open(FILE.take(), &charset?, open.number, steps?).ok()
}

fn edited(text: &EditedText, done: Done) -> TextEditedDto {
    TextEditedDto {
        steps: done.steps.into_iter().map(step_to_dto).collect(),
        shown: done.caret.map(|caret| TextEditedShown {
            caret: caret as u64,
        }),
        last_number: text.last_number(),
        is_changed: text.is_changed(),
        can_undo: text.can_undo(),
        can_redo: text.can_redo(),
        encoding: text.encoding(),
        lacking: text
            .lacking()
            .into_iter()
            .map(|letter| String::from(letter).into())
            .collect(),
        line_end: match text.line_end() {
            LineEnd::LineFeed => TextLineEndDto::Lf,
            LineEnd::ReturnAndLineFeed => TextLineEndDto::Crlf,
            LineEnd::Return => TextLineEndDto::Cr,
        },
        has_mixed_line_ends: text.has_mixed_line_ends(),
        size: text.bytes().len() as u64,
        saved: hex(text.saved_digest()).into(),
    }
}

fn step_to_dto(EditStep { step, encoding }: EditStep) -> TextEditStepDto {
    TextEditStepDto {
        number: step.number,
        at: step.at,
        went: step.went,
        came: base64::encode(&step.came),
        kind: match step.kind {
            StepKind::Typed => TextEditStepKind::Typed,
            StepKind::Undo => TextEditStepKind::Undo,
            StepKind::Redo => TextEditStepKind::Redo,
        },
        group: step.group,
        encoding,
    }
}

fn step_of(step: &TextEditStepDto) -> Option<EditStep> {
    Some(EditStep {
        step: Step {
            number: step.number,
            at: step.at,
            went: step.went,
            came: base64::decode(&step.came)?,
            kind: match step.kind {
                TextEditStepKind::Typed => StepKind::Typed,
                TextEditStepKind::Undo => StepKind::Undo,
                TextEditStepKind::Redo => StepKind::Redo,
            },
            group: step.group,
        },
        encoding: step.encoding,
    })
}

fn hex(bytes: &[u8]) -> String {
    let digit = |four: u8| char::from_digit(u32::from(four), 16).unwrap_or_default();
    let digits = bytes.iter().flat_map(|byte| [byte >> 4, byte & 15]);
    digits.map(digit).collect()
}
