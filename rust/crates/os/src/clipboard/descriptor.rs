//! `FILEGROUPDESCRIPTORW`: the list of the offered files as Explorer takes it, a count and one entry of 592
//! bytes for each.

use super::{OfferedItem, Unavailable};

/// `cFileName` holds `MAX_PATH` units, the terminator included.
pub const MOST_NAME_UNITS: usize = 259;
pub const DESCRIPTOR_BYTES: usize = 592;

const FD_ATTRIBUTES: u32 = 0x4;
const FD_WRITESTIME: u32 = 0x20;
const FD_FILESIZE: u32 = 0x40;
/// Explorer shows the progress of the paste.
const FD_PROGRESSUI: u32 = 0x4000;
const FD_UNICODE: u32 = 0x8000_0000;
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
/// From 1601, where Windows counts from, to 1970, in milliseconds.
const EPOCH_MS: i64 = 11_644_473_600_000;

/// The time in the 100 ns steps of Windows; `None` when Windows cannot hold it.
fn file_time(modified: i64) -> Option<u64> {
    let since = modified.checked_add(EPOCH_MS)?;
    u64::try_from(since).ok()?.checked_mul(10_000)
}

fn entry(item: &OfferedItem, bytes: &mut Vec<u8>) -> Result<(), Unavailable> {
    let name = &item.name;
    if name.is_empty() || name.len() > MOST_NAME_UNITS || name.contains(&0) {
        return Err(Unavailable);
    }
    let size = item.size.filter(|_| !item.folder);
    let time = item.modified.and_then(file_time);
    let flags = FD_UNICODE
        | FD_PROGRESSUI
        | FD_ATTRIBUTES
        | size.map_or(0, |_| FD_FILESIZE)
        | time.map_or(0, |_| FD_WRITESTIME);
    let attributes = if item.folder {
        FILE_ATTRIBUTE_DIRECTORY
    } else {
        FILE_ATTRIBUTE_NORMAL
    };
    let start = bytes.len();
    bytes.extend_from_slice(&flags.to_le_bytes());
    // The class, the size and the point of an icon, which stay unsaid.
    bytes.resize(start + 36, 0);
    bytes.extend_from_slice(&attributes.to_le_bytes());
    // The times of creation and of the last access.
    bytes.resize(start + 56, 0);
    bytes.extend_from_slice(&time.unwrap_or_default().to_le_bytes());
    // The high half comes first.
    let size = size.unwrap_or_default().to_le_bytes();
    let (low, high) = size.split_at(4);
    bytes.extend_from_slice(high);
    bytes.extend_from_slice(low);
    bytes.extend(name.iter().flat_map(|unit| unit.to_le_bytes()));
    bytes.resize(start + DESCRIPTOR_BYTES, 0);
    Ok(())
}

/// The whole list, or nothing when one name does not fit.
pub fn descriptor(items: &[OfferedItem]) -> Result<Vec<u8>, Unavailable> {
    let count = u32::try_from(items.len()).map_err(|_| Unavailable)?;
    let mut bytes = Vec::with_capacity(4 + items.len() * DESCRIPTOR_BYTES);
    bytes.extend_from_slice(&count.to_le_bytes());
    for item in items {
        entry(item, &mut bytes)?;
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, folder: bool, size: Option<u64>) -> OfferedItem {
        OfferedItem {
            name: name.encode_utf16().collect(),
            folder,
            size,
            modified: Some(0),
        }
    }

    fn word(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn lays_out_a_folder_and_a_large_file() {
        let big = 5 * (1 << 32) + 7;
        let items = [item("a", true, Some(9)), item("a\\b.txt", false, Some(big))];
        let bytes = descriptor(&items).unwrap();
        assert_eq!(bytes.len(), 4 + 2 * DESCRIPTOR_BYTES);
        assert_eq!(word(&bytes, 0), 2);
        let folder = &bytes[4..4 + DESCRIPTOR_BYTES];
        assert_eq!(word(folder, 0), 0x8000_4024);
        assert_eq!(word(folder, 36), 0x10);
        assert_eq!((word(folder, 64), word(folder, 68)), (0, 0));
        let file = &bytes[4 + DESCRIPTOR_BYTES..];
        assert_eq!(word(file, 0), 0x8000_4064);
        assert_eq!(word(file, 36), 0x80);
        assert_eq!((word(file, 64), word(file, 68)), (5, 7));
        let written = u64::from_le_bytes(file[56..64].try_into().unwrap());
        assert_eq!(written, 116_444_736_000_000_000);
        let name: Vec<u16> = file[72..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .take_while(|unit| *unit != 0)
            .collect();
        assert_eq!(String::from_utf16(&name).unwrap(), "a\\b.txt");
    }

    #[test]
    fn leaves_unsaid_what_is_not_known() {
        let unknown = OfferedItem {
            modified: Some(i64::MIN),
            ..item("x", false, None)
        };
        let bytes = descriptor(&[unknown]).unwrap();
        assert_eq!(word(&bytes, 4), 0x8000_4004);
    }

    #[test]
    fn refuses_the_whole_list_for_one_name_that_does_not_fit() {
        for name in [String::new(), "a".repeat(260), "a\0b".into()] {
            let items = [item("good", false, None), item(&name, false, None)];
            assert_eq!(descriptor(&items), Err(Unavailable), "{name:?}");
        }
        assert!(descriptor(&[item(&"a".repeat(259), false, None)]).is_ok());
    }
}
