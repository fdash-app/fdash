//! A folder as it comes in parts (`GET /fs/list/parts`, ADR-0057): the columns of each part become entries, and only a
//! listing with its end is one.

use fdash_contracts::{Contract as _, ListingItem, ListingItemPart, ListingTag};
use fdash_domain::VfsPath;

use super::{ContentHead, CoreFailure, CoreReply, CoreRequest};
use crate::listing::{Entry, Listed, NameOrder, RowKind};
use crate::path_dto::name_from_dto;
use crate::text::{ContentRequest, json_of, whole_lines};

pub(super) fn request(path: &VfsPath, known: Option<&ListingTag>) -> CoreRequest {
    let mut query = vec![("path", path.to_string()), ("hidden", "true".to_owned())];
    query.extend(known.map(|tag| ("known", tag.clone())));
    CoreRequest::Content(ContentRequest {
        path: "/fs/list/parts",
        query,
        range: None,
    })
}

/// The answer while it comes.
#[derive(Debug)]
pub(super) struct FolderReading {
    head: ContentHead,
    /// The line that has not ended, or the whole refusal.
    bytes: Vec<u8>,
    parts: Result<FolderParts, CoreFailure>,
}

impl FolderReading {
    pub fn new(head: ContentHead) -> Self {
        Self {
            head,
            bytes: Vec::new(),
            parts: FolderParts::new(),
        }
    }

    pub fn take(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
        if self.head.status != 200 {
            return;
        }
        for line in whole_lines(&mut self.bytes) {
            let Ok(parts) = &mut self.parts else { return };
            let item = json_of(&line).and_then(|json| ListingItem::parse(json).ok());
            let unknown = || CoreFailure::protocol("The answer cannot be read.");
            if let Err(failure) = item.ok_or_else(unknown).and_then(|item| parts.take(item)) {
                self.parts = Err(failure);
            }
        }
    }

    pub fn end(self) -> Result<CoreReply, CoreFailure> {
        if self.head.status != 200 {
            return Err(self.head.refusal(&self.bytes));
        }
        self.parts?.end()
    }
}

#[derive(Debug)]
struct FolderParts {
    names: NameOrder,
    entries: Vec<Entry>,
    end: End,
}

/// How the answer ended; one without an end was cut.
#[derive(Debug)]
enum End {
    Missing,
    Whole(ListingTag),
    Same,
}

impl FolderParts {
    pub fn new() -> Result<Self, CoreFailure> {
        Ok(Self {
            names: NameOrder::new()?,
            entries: Vec::new(),
            end: End::Missing,
        })
    }

    pub fn take(&mut self, item: ListingItem) -> Result<(), CoreFailure> {
        match item {
            ListingItem::Start(_) => Ok(()),
            ListingItem::Same(_) => {
                self.end = End::Same;
                Ok(())
            }
            ListingItem::Part(part) => self.add(&part),
            ListingItem::Error(told) => Err(CoreFailure::of_body(&told.error)),
            ListingItem::End(end) => {
                if end.count == self.entries.len() as u64 {
                    self.end = End::Whole(end.tag);
                }
                Ok(())
            }
        }
    }

    pub fn end(self) -> Result<CoreReply, CoreFailure> {
        match self.end {
            End::Whole(tag) => Ok(CoreReply::Entries {
                entries: self.entries.into(),
                tag: Some(tag),
            }),
            End::Same => Ok(CoreReply::SameEntries),
            End::Missing => Err(incomplete()),
        }
    }

    fn add(&mut self, part: &ListingItemPart) -> Result<(), CoreFailure> {
        let count = part.names.len();
        if part.kinds.len() != count || part.sizes.len() != count || part.times.len() != count {
            return Err(incomplete());
        }
        self.entries.reserve(count);
        let mut hidden = part.hidden.iter().flatten().peekable();
        let mut shown = part.display_names.iter().flatten().peekable();
        let columns = part.names.iter().zip(part.kinds.bytes());
        let columns = columns.zip(part.sizes.iter().zip(&part.times));
        // What few entries have is in the order of the entries.
        for (at, ((name, kind), (size, time))) in (0_u64..).zip(columns) {
            let name = name_from_dto(name).map_err(|error| error.to_string())?;
            let shown = shown.next_if(|shown| shown.at == at);
            self.entries.push(self.names.listed(Listed {
                shown: match shown {
                    Some(shown) => shown.name.to_string_lossy().into_owned(),
                    None => name.to_string(),
                },
                name,
                kind: match kind {
                    b'd' => RowKind::Directory,
                    b'f' => RowKind::File,
                    b's' => RowKind::Symlink,
                    _ => RowKind::Other,
                },
                size: *size,
                mtime_ms: *time,
                is_hidden: hidden.next_if(|hidden| **hidden == at).is_some(),
            }));
        }
        Ok(())
    }
}

/// A part of a folder must never pass for the whole.
fn incomplete() -> CoreFailure {
    CoreFailure::protocol("The listing of this folder is not complete.")
}

#[cfg(test)]
mod tests {
    use fdash_contracts::{Contract as _, Json, ListingItem};

    use super::{ContentRequest, FolderParts};
    use crate::core_call::{CoreFailure, CoreReply, CoreRequest};
    use crate::listing::{Entry, RowKind};

    fn listed(lines: &[&str]) -> Result<Vec<Entry>, CoreFailure> {
        let mut parts = FolderParts::new()?;
        for line in lines {
            parts.take(ListingItem::parse(Json::parse(line).unwrap()).unwrap())?;
        }
        match parts.end()? {
            CoreReply::Entries { entries, .. } => Ok(entries.to_vec()),
            _ => Err(CoreFailure::default()),
        }
    }

    const START: &str = r#"{"type":"start","path":{"rootId":"work","segments":[]}}"#;
    const PART: &str = r#"{"type":"part","names":["a",{"bytes":"Yv8="},"c"],"kinds":"dfs","sizes":[null,5,null],"times":[1,2,3],
        "hidden":[2],"displayNames":[{"at":1,"name":"b?"}]}"#;

    #[test]
    fn the_columns_of_the_parts_are_one_folder() {
        let more = r#"{"type":"part","names":["d"],"kinds":"o","sizes":[0],"times":[4]}"#;
        let end = r#"{"type":"end","count":4,"tag":"x"}"#;
        let entries = listed(&[START, PART, more, end]).unwrap();
        let told: Vec<_> = entries
            .iter()
            .map(|entry| (entry.text(), entry.kind, entry.size, entry.is_hidden))
            .collect();
        assert_eq!(
            told,
            [
                ("a".to_owned(), RowKind::Directory, None, false),
                ("b?".to_owned(), RowKind::File, Some(5), false),
                ("c".to_owned(), RowKind::Symlink, None, true),
                ("d".to_owned(), RowKind::Other, Some(0), false),
            ]
        );
        assert_eq!(entries.last().map(|entry| entry.mtime_ms), Some(4));
    }

    #[test]
    fn an_empty_folder_has_an_end_too() {
        let end = r#"{"type":"end","count":0,"tag":"x"}"#;
        assert_eq!(listed(&[START, end]).unwrap(), []);
    }

    #[test]
    fn a_known_tag_is_sent_and_an_unchanged_folder_has_no_entries() {
        let path = fdash_domain::VfsPath::root(fdash_domain::RootId::parse("work").unwrap());
        let asked = |known: Option<&str>| {
            let request = super::request(&path, known.map(ToOwned::to_owned).as_ref());
            let CoreRequest::Content(ContentRequest { query, .. }) = request else {
                return None;
            };
            let known = query.into_iter().find(|(name, _)| *name == "known");
            known.map(|(_, tag)| tag)
        };
        assert_eq!(asked(None), None);
        assert_eq!(asked(Some("t1")).as_deref(), Some("t1"));

        let mut parts = FolderParts::new().unwrap();
        let same = Json::parse(r#"{"type":"same","tag":"t1"}"#).unwrap();
        parts.take(ListingItem::parse(same).unwrap()).unwrap();
        assert_eq!(parts.end(), Ok(CoreReply::SameEntries));
    }

    #[test]
    fn a_part_of_a_folder_is_not_the_folder() {
        let short = r#"{"type":"end","count":4,"tag":"x"}"#;
        let uneven = r#"{"type":"part","names":["d","e"],"kinds":"o","sizes":[0,1],"times":[4,5]}"#;
        assert!(listed(&[START, PART]).is_err());
        assert!(listed(&[START, PART, short]).is_err());
        assert!(listed(&[START, uneven]).is_err());
        let failed = r#"{"type":"error","error":{"code":"NOT_FOUND","message":"gone"}}"#;
        assert_eq!(
            listed(&[START, PART, failed]).unwrap_err().code,
            "NOT_FOUND"
        );
    }
}
