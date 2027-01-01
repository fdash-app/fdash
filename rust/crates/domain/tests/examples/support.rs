//! Short ways to write the values of the examples.

use fdash_domain::{
    DomainError, DomainErrorCode, EntryName, JobId, JobLabelItems, NewJob, Operation, PlanId,
    ProviderId, RootId, UserId, VfsPath,
};

pub(crate) fn path(text: &str) -> VfsPath {
    VfsPath::parse_text(text).expect("a valid path")
}

pub(crate) fn paths(texts: &[&str]) -> Vec<VfsPath> {
    texts.iter().map(|text| path(text)).collect()
}

pub(crate) fn texts(paths: &[VfsPath]) -> Vec<String> {
    paths.iter().map(ToString::to_string).collect()
}

pub(crate) fn name(text: &str) -> EntryName {
    EntryName::parse(text).expect("a valid name")
}

pub(crate) fn names(texts: &[&str]) -> Vec<EntryName> {
    texts.iter().map(|text| name(text)).collect()
}

pub(crate) fn job_id(text: &str) -> JobId {
    JobId::parse(text).expect("a valid id")
}

pub(crate) fn plan_id(text: &str) -> PlanId {
    PlanId::parse(text).expect("a valid id")
}

pub(crate) fn provider_id(text: &str) -> ProviderId {
    ProviderId::parse(text).expect("a valid id")
}

pub(crate) fn media() -> RootId {
    RootId::parse("media").expect("a valid id")
}

pub(crate) fn new_job(id: &str, now: i64) -> NewJob {
    NewJob {
        id: job_id(id),
        owner_id: UserId::owner(),
        now,
    }
}

pub(crate) fn items(shown: &[&str], count: usize) -> JobLabelItems {
    JobLabelItems {
        names: names(shown),
        count,
    }
}

pub(crate) fn mkdir(at: &str) -> Operation {
    Operation::Mkdir { path: path(at) }
}

pub(crate) fn delete(at: &str) -> Operation {
    Operation::Delete { path: path(at) }
}

pub(crate) fn copy(from: &str, to: &str) -> Operation {
    Operation::Copy {
        from: path(from),
        to: path(to),
    }
}

pub(crate) fn move_to(from: &str, to: &str) -> Operation {
    Operation::Move {
        from: path(from),
        to: path(to),
    }
}

pub(crate) fn rename(at: &str, new_name: &str) -> Operation {
    Operation::Rename {
        path: path(at),
        new_name: name(new_name),
    }
}

pub(crate) fn code<T>(result: Result<T, DomainError>) -> Option<DomainErrorCode> {
    result.err().map(|error| error.code)
}

pub(crate) fn message<T>(result: Result<T, DomainError>) -> Option<String> {
    result.err().map(|error| error.message)
}

/// The `reason` in the details of an error.
pub(crate) fn reason(error: &DomainError) -> Option<&str> {
    let details = error.details.as_ref()?;
    details.get("reason")?.as_text()?.as_str()
}

/// What a shortcut of Windows for a test holds.
#[derive(Default)]
pub(crate) struct Shortcut<'a> {
    pub local: Option<&'a str>,
    /// The local path in UTF-16, beside `local`.
    pub wide: Option<&'a str>,
    pub share: Option<&'a str>,
    pub device: Option<&'a str>,
    pub rest: &'a str,
    pub id_list: bool,
    pub to_file: bool,
}

/// The bytes of a shortcut as MS-SHLLINK lays them out.
pub(crate) fn shortcut(of: &Shortcut<'_>) -> Vec<u8> {
    let number = |value: usize| u32::try_from(value).expect("small").to_le_bytes();
    let text = |value: &str| [value.as_bytes(), &[0]].concat();
    let mut bytes = vec![
        0x4c, 0, 0, 0, 0x01, 0x14, 0x02, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46,
    ];
    bytes.extend(number(if of.id_list { 0x3 } else { 0x2 }));
    bytes.extend(number(if of.to_file { 0x20 } else { 0x10 }));
    bytes.resize(0x4c, 0);
    if of.id_list {
        bytes.extend([4, 0, 2, 0, 0, 0]);
    }
    let header = if of.wide.is_some() { 0x24 } else { 0x1c };
    let mut data = Vec::new();
    let mut place = |part: &[u8]| {
        let at = header + data.len();
        data.extend_from_slice(part);
        at
    };
    let rest = place(&text(of.rest));
    let local = of.local.map_or(0, |path| place(&text(path)));
    let wide = of.wide.map_or(0, |path| {
        let units = path.encode_utf16().chain([0]);
        place(&units.flat_map(u16::to_le_bytes).collect::<Vec<_>>())
    });
    let network = of.share.map_or(0, |share| {
        let name = text(share);
        let device = of.device.map_or_else(Vec::new, text);
        let device_at = of.device.map_or(0, |_| 0x14 + name.len());
        let mut part = number(0x14 + name.len() + device.len()).to_vec();
        part.extend(number(usize::from(of.device.is_some())));
        part.extend(number(0x14));
        part.extend(number(device_at));
        part.extend(number(0));
        place(&[part, name, device].concat())
    });
    let flags = usize::from(of.local.is_some()) + 2 * usize::from(of.share.is_some());
    bytes.extend(number(header + data.len()));
    for value in [header, flags, 0, local, network, rest] {
        bytes.extend(number(value));
    }
    if of.wide.is_some() {
        bytes.extend(number(wide));
        bytes.extend(number(0));
    }
    bytes.extend(data);
    bytes
}
