//! The names of what is offered come from anywhere, an archive above all. Each becomes a path that Windows takes
//! as it stands, below the folder it is pasted in, or the whole list is refused: nothing is renamed or left out.

use std::collections::HashSet;

use fdash_contracts::ClipboardLinkAppMessageClipboardListedItemsItem as Listed;
use fdash_domain::{EntryName, NameCharset, NameRules, is_windows_device_name, name_problem};
use fdash_json::WireText;
use fdash_os::clipboard::{MOST_NAME_UNITS, OfferedItem, Unavailable, Units};

const RULES: NameRules = NameRules {
    charset: NameCharset::Windows,
    requires_utf8: true,
    max_length: 255,
};

/// One name of a path, as it is.
fn name(text: &WireText) -> Result<String, Unavailable> {
    let name = EntryName::from_text(text).map_err(|_| Unavailable)?;
    if name_problem(&name, &RULES).is_some() {
        return Err(Unavailable);
    }
    let name = name.as_str().ok_or(Unavailable)?;
    // Windows also reads spaces before the extension, and the two names of the console, as a device.
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ');
    if is_windows_device_name(stem.as_bytes())
        || stem.eq_ignore_ascii_case("conin$")
        || stem.eq_ignore_ascii_case("conout$")
    {
        return Err(Unavailable);
    }
    Ok(name.to_owned())
}

/// The items with their relative paths. A folder comes before what is in it, and no two paths are the same to
/// Windows, which has no case in them.
pub(crate) fn offered(listed: &[Listed]) -> Result<Vec<OfferedItem>, Unavailable> {
    let (mut all, mut folders) = (HashSet::new(), HashSet::new());
    let mut items = Vec::with_capacity(listed.len());
    for item in listed {
        let names: Vec<String> = item.segments.iter().map(name).collect::<Result<_, _>>()?;
        let (_, parents) = names.split_last().ok_or(Unavailable)?;
        let path = names.join("\\");
        let units: Units = path.encode_utf16().collect();
        let folded = path.to_uppercase();
        let orphan = !parents.is_empty() && !folders.contains(&parents.join("\\").to_uppercase());
        if units.len() > MOST_NAME_UNITS || orphan || !all.insert(folded.clone()) {
            return Err(Unavailable);
        }
        if item.folder {
            folders.insert(folded);
        }
        items.push(OfferedItem {
            name: units,
            folder: item.folder,
            size: item.size,
            modified: item.modified,
        });
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(segments: &[&str], folder: bool) -> Listed {
        Listed {
            segments: segments.iter().map(|segment| (*segment).into()).collect(),
            folder,
            size: None,
            modified: None,
        }
    }

    fn path(items: &[Listed]) -> Option<Vec<String>> {
        let offered = offered(items).ok()?;
        let text = |item: &OfferedItem| String::from_utf16(&item.name).unwrap();
        Some(offered.iter().map(text).collect())
    }

    #[test]
    fn keeps_names_as_they_are() {
        let items = [
            item(&["Žluťoučký kůň"], true),
            item(&["Žluťoučký kůň", " .hidden"], false),
            item(&["console.log"], false),
            item(&["com10"], false),
        ];
        assert_eq!(
            path(&items).unwrap(),
            [
                "Žluťoučký kůň",
                "Žluťoučký kůň\\ .hidden",
                "console.log",
                "com10"
            ]
        );
    }

    #[test]
    fn refuses_every_name_that_would_go_elsewhere_or_that_windows_does_not_take() {
        let names = [
            "",
            ".",
            "..",
            "...",
            "a\\b",
            "..\\..\\x",
            "a/b",
            "/x",
            "\\x",
            "\\\\host\\share",
            "C:",
            "C:x",
            "a:stream",
            "a*",
            "a?",
            "a<",
            "a>",
            "a|",
            "a\"",
            "a\0",
            "a\n",
            "a\u{1f}",
            "a.",
            "a ",
            "CON",
            "con.txt",
            "Nul",
            "aux.tar.gz",
            "COM1",
            "com0.log",
            "LPT9",
            "lpt²",
            "CON .txt",
            "conin$",
            "CONOUT$.x",
        ];
        for name in names {
            let alone = [item(&["good"], false), item(&[name], false)];
            assert_eq!(path(&alone), None, "{name:?}");
            let below = [item(&["d"], true), item(&["d", name], false)];
            assert_eq!(path(&below), None, "{name:?} below a folder");
            assert_eq!(path(&[item(&[name], true)]), None, "{name:?} as a folder");
        }
    }

    #[test]
    fn refuses_half_of_a_surrogate_pair() {
        let text = WireText::from_utf16(&[0x61, 0xd800]);
        let mut lone = item(&["x"], false);
        lone.segments = vec![text];
        assert_eq!(path(&[lone]), None);
    }

    #[test]
    fn refuses_paths_that_do_not_fit_twice_the_same_or_without_their_folder() {
        let long = "a".repeat(200);
        let deep = [item(&[&long], true), item(&[&long, &long], false)];
        assert_eq!(path(&deep), None);
        assert_eq!(path(&[item(&[&"a".repeat(256)], false)]), None);
        assert!(path(&[item(&[&"a".repeat(255)], false)]).is_some());
        assert_eq!(path(&[item(&["A"], false), item(&["a"], false)]), None);
        assert_eq!(path(&[item(&["d", "x"], false)]), None);
        assert_eq!(path(&[item(&["d"], false), item(&["d", "x"], false)]), None);
        assert_eq!(path(&[item(&[], false)]), None);
    }
}
