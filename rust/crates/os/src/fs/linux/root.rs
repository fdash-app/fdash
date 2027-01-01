//! The folder of a root on Linux, and the way to a path below it.

use std::ffi::OsString;
use std::io;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use rustix::fs::{AtFlags, CWD, Mode, OFlags, openat};

use super::Folder;
use super::folder::{FOLDER_FLAGS, READ_FLAGS, stats_at};
use crate::fs::{File, Stats};

/// The folder of a root, opened for one call: a kept handle would block unmounting its disk, and go on
/// using the old one after another was mounted there.
#[derive(Debug)]
pub struct Root {
    folder: Folder,
}

impl Root {
    pub fn open(path: &Path) -> io::Result<Self> {
        let folder = openat(CWD, path, FOLDER_FLAGS, Mode::empty())?;
        Ok(Self {
            folder: Folder::new(folder),
        })
    }

    /// The number of the disk that the folder is on.
    pub fn device(&self) -> io::Result<u64> {
        Ok(self.folder.stats()?.device)
    }

    /// The folder that `names` lead to, links followed wherever they lead.
    pub fn folder(&self, names: &[OsString]) -> io::Result<Folder> {
        self.open_below(names, FOLDER_FLAGS).map(Folder::new)
    }

    /// Opens a file to read, like [`Self::folder`]. It never waits for a pipe, which opens too, as does
    /// a folder: the caller looks at what it is.
    pub fn file(&self, names: &[OsString]) -> io::Result<File> {
        let file = self.open_below(names, READ_FLAGS)?;
        Ok(File::new(file.into()))
    }

    /// About what `names` lead to, a link at the end followed too.
    pub fn stats_through(&self, names: &[OsString]) -> io::Result<Stats> {
        let path = below(names);
        stats_at(self.folder.fd(), path.as_os_str(), AtFlags::empty())
    }

    fn open_below(&self, names: &[OsString], flags: OFlags) -> io::Result<OwnedFd> {
        let path = below(names);
        Ok(openat(self.folder.fd(), &path, flags, Mode::empty())?)
    }
}

fn below(names: &[OsString]) -> PathBuf {
    if names.is_empty() {
        PathBuf::from(".")
    } else {
        names.iter().collect()
    }
}

/// Where `path` really is, every link followed.
#[expect(
    clippy::disallowed_methods,
    reason = "this crate makes the system calls"
)]
pub fn real_path_of(path: &Path) -> io::Result<PathBuf> {
    std::fs::canonicalize(path)
}
