//! Reads a shortcut of Windows (a `.lnk` file, MS-SHLLINK) as far as it takes to know which folder it names. Only
//! the bytes of the shortcut are read: no call of the system, and nothing is asked about what it names.

/// The most of a shortcut that is read. What says where it leads stands at its start.
pub const SHORTCUT_BYTES: usize = 64 * 1024;

/// What every shortcut begins with: the size of its header and the class of shortcuts.
const START: [u8; 20] = [
    0x4c, 0, 0, 0, 0x01, 0x14, 0x02, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46,
];
const HEADER_BYTES: usize = 0x4c;
const HAS_ID_LIST: u32 = 0x1;
const HAS_LINK_INFO: u32 = 0x2;
const NO_LINK_INFO: u32 = 0x100;
const FOLDER_ATTRIBUTE: u32 = 0x10;
const LOCAL_PATH: u32 = 0x1;
const NETWORK_PATH: u32 = 0x2;
const HAS_DEVICE: u32 = 0x1;
/// From this header size on a `LinkInfo` also has its paths in UTF-16.
const UNICODE_INFO_BYTES: u32 = 0x24;
/// The network part has its names in UTF-16 when its ANSI name does not follow its header at once.
const PLAIN_NETWORK_BYTES: u32 = 0x14;

/// A piece of a path as the shortcut holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellText {
    /// UTF-16.
    Wide(Vec<u16>),
    /// Bytes of the code page of the system that made the shortcut.
    Ansi(Vec<u8>),
}

impl ShellText {
    /// As text; `ansi` reads the bytes that are not ASCII.
    fn read(&self, ansi: &dyn Fn(&[u8]) -> Option<String>) -> Option<String> {
        match self {
            Self::Wide(units) => String::from_utf16(units).ok(),
            Self::Ansi(bytes) if bytes.is_ascii() => String::from_utf8(bytes.clone()).ok(),
            Self::Ansi(bytes) => ansi(bytes),
        }
    }
}

/// A folder a shortcut names: a path of Windows in two pieces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellPath {
    base: ShellText,
    rest: ShellText,
}

impl ShellPath {
    /// The whole path, such as `C:\Users\me` or `\\server\share\folder`; none when a piece cannot be read.
    pub fn text(&self, ansi: &dyn Fn(&[u8]) -> Option<String>) -> Option<String> {
        let (mut base, rest) = (self.base.read(ansi)?, self.rest.read(ansi)?);
        if !rest.is_empty() {
            if !base.ends_with('\\') {
                base.push('\\');
            }
            base.push_str(&rest);
        }
        (!base.is_empty()).then_some(base)
    }
}

/// The paths a shortcut to a folder gives for it, the one of this machine first; none for a shortcut to anything else
/// and for bytes that are no shortcut.
pub fn folder_shortcut(bytes: &[u8]) -> Vec<ShellPath> {
    link_info(bytes).map_or_else(Vec::new, paths)
}

/// The `LinkInfo` of a shortcut to a folder.
fn link_info(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.get(..START.len())? != START {
        return None;
    }
    let flags = number(bytes, 20)?;
    let attributes = number(bytes, 24)?;
    if attributes & FOLDER_ATTRIBUTE == 0 || flags & HAS_LINK_INFO == 0 || flags & NO_LINK_INFO != 0
    {
        return None;
    }
    let mut at = HEADER_BYTES;
    if flags & HAS_ID_LIST != 0 {
        let length = bytes.get(at..)?.first_chunk::<2>()?;
        at += 2 + usize::from(u16::from_le_bytes(*length));
    }
    part(bytes, at)
}

/// A part that says its own size in its first number.
fn part(bytes: &[u8], at: usize) -> Option<&[u8]> {
    let size = offset(bytes, at)?;
    bytes.get(at..at.checked_add(size)?)
}

fn paths(info: &[u8]) -> Vec<ShellPath> {
    let (Some(header), Some(flags)) = (number(info, 4), number(info, 8)) else {
        return Vec::new();
    };
    let unicode = header >= UNICODE_INFO_BYTES;
    let rest = either(info, unicode.then_some(32), 24);
    let Some(rest) = rest else {
        return Vec::new();
    };
    let mut found = Vec::new();
    if flags & LOCAL_PATH != 0
        && let Some(base) = either(info, unicode.then_some(28), 16)
    {
        let rest = rest.clone();
        found.push(ShellPath { base, rest });
    }
    if flags & NETWORK_PATH != 0
        && let Some(network) = offset(info, 20).and_then(|at| part(info, at))
    {
        let bases = network_names(network).into_iter();
        found.extend(bases.map(|base| ShellPath {
            base,
            rest: rest.clone(),
        }));
    }
    found
}

/// The drive the share was connected to, then the share.
fn network_names(network: &[u8]) -> Vec<ShellText> {
    let (Some(flags), Some(name_at)) = (number(network, 4), number(network, 8)) else {
        return Vec::new();
    };
    let unicode = name_at > PLAIN_NETWORK_BYTES;
    let device = (flags & HAS_DEVICE != 0)
        .then(|| either(network, unicode.then_some(24), 12))
        .flatten();
    let share = either(network, unicode.then_some(20), 8);
    device.into_iter().chain(share).collect()
}

/// The text whose place stands at `wide`, in UTF-16, or else the one whose place stands at `ansi`.
fn either(part: &[u8], wide: Option<usize>, ansi: usize) -> Option<ShellText> {
    let wide = wide
        .and_then(|at| offset(part, at))
        .filter(|at| *at != 0)
        .and_then(|at| wide_text(part.get(at..)?));
    wide.map(ShellText::Wide).or_else(|| {
        let text = part.get(offset(part, ansi).filter(|at| *at != 0)?..)?;
        let end = text.iter().position(|byte| *byte == 0)?;
        Some(ShellText::Ansi(text.get(..end)?.to_vec()))
    })
}

/// Units up to the one that is 0.
fn wide_text(bytes: &[u8]) -> Option<Vec<u16>> {
    let mut units = Vec::new();
    for pair in bytes.as_chunks::<2>().0 {
        let unit = u16::from_le_bytes(*pair);
        if unit == 0 {
            return Some(units);
        }
        units.push(unit);
    }
    None
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    let four = bytes.get(at..)?.first_chunk::<4>()?;
    Some(u32::from_le_bytes(*four))
}

fn offset(bytes: &[u8], at: usize) -> Option<usize> {
    usize::try_from(number(bytes, at)?).ok()
}
