//! Where the storage comes from, as whoever starts fdash says it in `FDASH_STORAGE` (ADR-0064). It is no setting
//! of a user: unset it is the drives, the image says `mounts`, and tests and development give a list.

use std::collections::HashSet;

use fdash_domain::RootId;

use super::load_config::{ConfigError, PathRules};
use crate::storage_folder::StorageFolder;

/// The one value that says what fdash works with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Storage {
    /// Every drive of the machine (ADR-0044).
    Drives,
    /// The folders mounted into the container.
    Mounts,
    /// These folders and no others; none is nothing.
    Listed(Vec<StorageFolder>),
}

/// The variable that says it.
pub const STORAGE_VARIABLE: &str = "FDASH_STORAGE";

/// `drives` (also without the variable), `mounts`, or a list such as
/// `media=/data/media:rw,backup=/data/backup:ro,nas=/data/nas:rw:windows`. The mode is optional (default `rw`),
/// a final `:windows` declares Windows name rules (G45). Suffixes are taken from the end only, so a Windows path
/// keeps its drive colon (`media=D:\Media:ro`).
pub fn parse_storage(value: Option<&str>, path_rules: PathRules) -> Result<Storage, ConfigError> {
    match value {
        None | Some("drives") => Ok(Storage::Drives),
        Some("mounts") => Ok(Storage::Mounts),
        Some(list) => listed(list, path_rules).map(Storage::Listed),
    }
}

fn listed(list: &str, path_rules: PathRules) -> Result<Vec<StorageFolder>, ConfigError> {
    let items = list.split(',').map(str::trim);
    let mut ids = HashSet::new();
    items
        .filter(|item| !item.is_empty())
        .map(|item| {
            let folder = one(item, path_rules)?;
            if ids.insert(folder.id.clone()) {
                Ok(folder)
            } else {
                Err(refused(item, "has an id that another one has"))
            }
        })
        .collect()
}

fn one(item: &str, path_rules: PathRules) -> Result<StorageFolder, ConfigError> {
    let entry = item.split_once('=').filter(|(id, _)| !id.is_empty());
    let Some((id, path)) = entry else {
        return Err(refused(item, "must look like id=/path[:rw|:ro][:windows]"));
    };
    let (path, windows_names) = without_suffix(path, ":windows");
    let (path, read_only) = without_suffix(path, ":ro");
    let path = if read_only {
        path
    } else {
        without_suffix(path, ":rw").0
    };
    if RootId::parse(id).is_err() {
        return Err(refused(
            item,
            "needs an id of a-z, 0-9, _ and -, at most 32",
        ));
    }
    // A relative path would depend on the folder the process was started from.
    if !path_rules.is_absolute(path) {
        return Err(refused(item, "needs an absolute path"));
    }
    Ok(StorageFolder {
        id: id.to_owned(),
        name: id.to_owned(),
        path: path.into(),
        writable: !read_only,
        windows_names,
    })
}

fn refused(item: &str, problem: &str) -> ConfigError {
    ConfigError(format!("{STORAGE_VARIABLE} entry '{item}' {problem}"))
}

/// The text before `suffix`, and whether it had one.
fn without_suffix<'text>(text: &'text str, suffix: &str) -> (&'text str, bool) {
    let shorter = text.strip_suffix(suffix);
    (shorter.unwrap_or(text), shorter.is_some())
}

#[cfg(test)]
mod tests {
    use super::{PathRules, Storage, parse_storage};

    /// Each folder as `id path writable windows`.
    fn folders(text: &str, rules: PathRules) -> Vec<String> {
        let Ok(Storage::Listed(folders)) = parse_storage(Some(text), rules) else {
            return vec!["no list".to_owned()];
        };
        let shown = folders.into_iter().map(|folder| {
            let path = folder.path.to_string_lossy().into_owned();
            let windows = folder.windows_names;
            format!("{} {path} {} {windows}", folder.id, folder.writable)
        });
        shown.collect()
    }

    #[test]
    fn is_the_drives_without_the_variable() {
        for value in [None, Some("drives")] {
            assert_eq!(parse_storage(value, PathRules::Posix), Ok(Storage::Drives));
        }
        let mounts = parse_storage(Some("mounts"), PathRules::Posix);
        assert_eq!(mounts, Ok(Storage::Mounts));
        // Set and empty it is nothing at all, never everything.
        let none = parse_storage(Some(""), PathRules::Posix);
        assert_eq!(none, Ok(Storage::Listed(Vec::new())));
    }

    #[test]
    fn reads_modes_and_windows_name_rules() {
        assert_eq!(
            folders(
                "nas=/data/nas:rw:windows,ro=/data/ro:ro,a=/mnt/x:y",
                PathRules::Posix
            ),
            [
                "nas /data/nas true true",
                "ro /data/ro false false",
                "a /mnt/x:y true false"
            ]
        );
    }

    #[test]
    fn keeps_the_drive_colon_of_windows_paths_and_accepts_unc_paths() {
        assert_eq!(
            folders(
                r"media=D:\Media:ro,c=C:\,nas=\\server\share:rw:windows",
                PathRules::Windows
            ),
            [
                r"media D:\Media false false",
                r"c C:\ true false",
                r"nas \\server\share true true",
            ]
        );
    }

    #[test]
    fn refuses_what_is_no_list_and_says_why() {
        for (list, why) in [
            ("/data/media", "must look like"),
            ("=/data/media", "must look like"),
            ("Media=/m", "needs an id"),
            ("a=data", "needs an absolute path"),
            ("a=/a,a=/b", "another one has"),
        ] {
            let error = parse_storage(Some(list), PathRules::Posix).unwrap_err();
            assert!(error.0.contains(why), "{error}");
        }
    }
}
