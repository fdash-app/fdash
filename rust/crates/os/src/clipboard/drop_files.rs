//! The layout of `CF_HDROP`: a `DROPFILES` head and a list of names that ends with an empty one.

use super::{ClipboardError, Units};

/// `pFiles`, the point, `fNC` and `fWide`.
const HEAD: usize = 20;

/// The bytes that hold `paths`. `Failed` for an empty path or one with a zero, which would end the list.
pub fn drop_files(paths: &[Units]) -> Result<Vec<u8>, ClipboardError> {
    if paths
        .iter()
        .any(|path| path.is_empty() || path.contains(&0))
    {
        return Err(ClipboardError::Failed);
    }
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&20_u32.to_le_bytes());
    bytes.extend_from_slice(&[0; 12]);
    bytes.extend_from_slice(&1_u32.to_le_bytes());
    let units = paths
        .iter()
        .flat_map(|path| path.iter().copied().chain([0]))
        .chain([0]);
    bytes.extend(units.flat_map(u16::to_le_bytes));
    Ok(bytes)
}

/// The names that another program wrote, at most `most`. `Failed` for bytes that are not such a list: an ANSI
/// one, which nothing of today writes, and one without its end as well.
pub fn paths_of_drop_files(bytes: &[u8], most: usize) -> Result<Vec<Units>, ClipboardError> {
    let number = |at: usize| {
        let part = bytes.get(at..at + 4)?;
        Some(u32::from_le_bytes(part.try_into().ok()?))
    };
    let (Some(start), Some(wide)) = (number(0), number(16)) else {
        return Err(ClipboardError::Failed);
    };
    let start = usize::try_from(start).map_err(|_| ClipboardError::Failed)?;
    let list = bytes.get(start..).filter(|_| start >= HEAD && wide != 0);
    let Some(list) = list else {
        return Err(ClipboardError::Failed);
    };
    let mut paths = Vec::new();
    let mut path = Units::new();
    for pair in list.as_chunks::<2>().0 {
        let unit = u16::from_le_bytes(*pair);
        if unit != 0 {
            path.push(unit);
        } else if path.is_empty() {
            return Ok(paths);
        } else if paths.len() == most {
            return Err(ClipboardError::TooLarge);
        } else {
            paths.push(std::mem::take(&mut path));
        }
    }
    Err(ClipboardError::Failed)
}

#[cfg(test)]
mod tests {
    use super::{drop_files, paths_of_drop_files};
    use crate::clipboard::ClipboardError;

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn reads_what_it_writes_half_a_pair_too() {
        let paths = vec![units(r"C:\a b\č.txt"), vec![0x61, 0xD800]];
        let bytes = drop_files(&paths).unwrap();
        assert_eq!(paths_of_drop_files(&bytes, 2).unwrap(), paths);
        // The system rounds the size of memory up.
        let longer = [bytes, vec![0; 7]].concat();
        assert_eq!(paths_of_drop_files(&longer, 2).unwrap(), paths);
    }

    #[test]
    fn refuses_what_is_no_list() {
        let good = drop_files(&[units("C:\\a")]).unwrap();
        let mut ansi = good.clone();
        ansi[16] = 0;
        let mut outside = good.clone();
        outside[0] = 200;
        let mut inside_head = good.clone();
        inside_head[0] = 4;
        let cut_short = good[..good.len() - 2].to_vec();
        for bytes in [
            Vec::new(),
            vec![20; 19],
            ansi,
            outside,
            inside_head,
            cut_short,
        ] {
            let refused = paths_of_drop_files(&bytes, 10);
            assert_eq!(refused, Err(ClipboardError::Failed), "{bytes:?}");
        }
    }

    #[test]
    fn refuses_more_names_than_asked_for_and_names_it_cannot_write() {
        let two = drop_files(&[units("a"), units("b")]).unwrap();
        assert_eq!(paths_of_drop_files(&two, 1), Err(ClipboardError::TooLarge));
        assert_eq!(drop_files(&[Vec::new()]), Err(ClipboardError::Failed));
        assert_eq!(
            drop_files(&[vec![0x61, 0, 0x62]]),
            Err(ClipboardError::Failed)
        );
    }
}
