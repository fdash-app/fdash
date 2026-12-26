//! What a job does, in words.

use fdash_contracts::{JobLabelCopyOrMoveKind, JobLabelDto, JobLabelItemsDto, VfsPathDto};

use crate::path_dto::{from_dto, name_from_dto};
use crate::texts::Texts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelForm {
    /// `Copy · a.txt, b.txt`, for tiles.
    Short,
    /// `Copy 2 items to /work/dst`, for accessible names and messages.
    Long,
}

/// What a job does, in words.
pub fn job_label(label: &JobLabelDto, texts: &Texts, form: LabelForm) -> String {
    let (kind, items, more) = match label {
        JobLabelDto::Text(label) => return label.text.to_string_lossy().into_owned(),
        JobLabelDto::Plugin(label) => {
            let title = label.title.to_string_lossy();
            let Some(items) = &label.items else {
                return title.into_owned();
            };
            let what = short_items(items, texts);
            return texts.fill(
                "jobLabel.short.plugin",
                &[("title", &title), ("what", &what)],
            );
        }
        JobLabelDto::CopyOrMove(label) => {
            let kind = match label.kind {
                JobLabelCopyOrMoveKind::Copy => "copy",
                JobLabelCopyOrMoveKind::Move => "move",
            };
            (
                kind,
                &label.items,
                label
                    .target
                    .as_ref()
                    .map(|path| ("target", path_text(path))),
            )
        }
        JobLabelDto::Delete(label) => ("delete", &label.items, Some(("", String::new()))),
        JobLabelDto::Rename(label) => (
            "rename",
            &label.items,
            Some(("newName", segment_text(&label.new_name))),
        ),
        JobLabelDto::NewFolder(label) => (
            "newFolder",
            &label.items,
            Some(("target", path_text(&label.target))),
        ),
        JobLabelDto::Upload(label) => (
            "upload",
            &label.items,
            Some(("target", path_text(&label.target))),
        ),
        JobLabelDto::Download(label) => (
            "download",
            &label.items,
            Some(("fileName", segment_text(&label.file_name))),
        ),
    };
    match more {
        Some((name, value)) if form == LabelForm::Long => {
            let what = long_items(items, texts);
            let values = [("what", what.as_str()), (name, value.as_str())];
            let key = format!("jobLabel.long.{kind}");
            if kind == "newFolder" {
                texts.plural(&key, items.count, &values)
            } else {
                texts.fill(&key, &values)
            }
        }
        _ => {
            // A download is named by its file.
            let what = match label {
                JobLabelDto::Download(label) => segment_text(&label.file_name),
                _ => short_items(items, texts),
            };
            texts.fill(&format!("jobLabel.short.{kind}"), &[("what", &what)])
        }
    }
}

fn short_items(items: &JobLabelItemsDto, texts: &Texts) -> String {
    let is_named = items.count > 0 && items.names.len() as u64 == items.count;
    if is_named {
        let names: Vec<_> = items.names.iter().map(segment_text).collect();
        names.join(", ")
    } else {
        texts.plural("jobLabel.items", items.count, &[])
    }
}

fn long_items(items: &JobLabelItemsDto, texts: &Texts) -> String {
    match items.names.as_slice() {
        [only, ..] if items.count == 1 => {
            texts.fill("jobLabel.quoted", &[("name", &segment_text(only))])
        }
        _ => texts.plural("jobLabel.items", items.count, &[]),
    }
}

fn segment_text(name: &fdash_contracts::PathSegmentDto) -> String {
    name_from_dto(name)
        .map(|name| name.to_string())
        .unwrap_or_default()
}

pub fn path_text(path: &VfsPathDto) -> String {
    from_dto(path)
        .map(|path| path.to_string())
        .unwrap_or_default()
}
