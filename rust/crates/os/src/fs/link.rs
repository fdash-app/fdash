//! What a link says and where that is.

use std::path::{Component, Path, PathBuf};

use super::ItemKind;

/// A link as it is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredLink {
    /// The absolute path that the text of the link names, seen from the real folder of the link. The target is not
    /// looked at, so it may be missing.
    pub destination: PathBuf,
    /// Windows tells links to folders from links to files. False on Linux, which has one kind of link.
    pub to_folder: bool,
}

/// Where a link leads, as far as it can be told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkAhead {
    pub target: PathBuf,
    /// Never [`ItemKind::Link`].
    pub kind: ItemKind,
}

/// `text` of a link in `folder`, a real path, as an absolute path. A `..` is taken back only as long as it stands
/// before every name of the text: behind a name, which may be a link, only the system knows where it leads.
pub(super) fn destination(folder: &Path, text: &Path) -> PathBuf {
    let text = plain(text);
    if text.is_absolute() {
        return text;
    }
    let mut path = plain(folder);
    if text.has_root() {
        // `\x` on Windows: from the top of the drive of the folder.
        let prefix = path
            .components()
            .next()
            .map(|first| first.as_os_str().to_owned());
        path = prefix.map_or_else(PathBuf::new, PathBuf::from);
        path.push(Component::RootDir);
    }
    let mut names_follow = false;
    for component in text.components() {
        match component {
            Component::ParentDir if !names_follow => {
                path.pop();
            }
            Component::Normal(name) => {
                names_follow = true;
                path.push(name);
            }
            Component::ParentDir => path.push(".."),
            Component::RootDir | Component::CurDir | Component::Prefix(_) => {}
        }
    }
    path
}

/// The path without the prefix `\\?\`, which a real path has on Windows and the text of a link may not. A volume by its
/// identifier (`\\?\Volume{...}`) has no other way to be written.
fn plain(path: &Path) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path.to_path_buf();
    };
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{share}"));
    }
    let drive = text
        .strip_prefix(r"\\?\")
        .filter(|rest| rest.as_bytes().get(1) == Some(&b':'));
    PathBuf::from(drive.unwrap_or(text))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::destination;

    #[test]
    fn a_relative_text_goes_from_the_folder_of_the_link() {
        let at = |text: &str| destination(Path::new("/a/b"), Path::new(text));
        assert_eq!(at("c"), Path::new("/a/b/c"));
        assert_eq!(at("./../c/d"), Path::new("/a/c/d"));
        assert_eq!(at("c/../d"), Path::new("/a/b/c/../d"));
    }

    #[cfg(windows)]
    #[test]
    fn a_text_of_windows_may_start_at_the_top_of_the_drive_or_say_another() {
        let at = |text: &str| destination(Path::new(r"\\?\C:\a\b"), Path::new(text));
        assert_eq!(at(r"\c"), Path::new(r"C:\c"));
        assert_eq!(at(r"\\?\D:\c"), Path::new(r"D:\c"));
        assert_eq!(at(r"\\?\UNC\host\share\c"), Path::new(r"\\host\share\c"));
        assert_eq!(at(r"\\?\Volume{1}\"), Path::new(r"\\?\Volume{1}\"));
    }
}
