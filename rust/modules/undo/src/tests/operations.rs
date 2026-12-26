//! Short ways to write a plan.

use fdash_application::testing::test_path;
use fdash_domain::{EntryName, FileContent, Operation};

pub(super) fn copy(from: &str, to: &str) -> Operation {
    let (from, to) = (test_path(from), test_path(to));
    Operation::Copy { from, to }
}

pub(super) fn mv(from: &str, to: &str) -> Operation {
    let (from, to) = (test_path(from), test_path(to));
    Operation::Move { from, to }
}

pub(super) fn rename(path: &str, new_name: &str) -> Operation {
    Operation::Rename {
        path: test_path(path),
        new_name: EntryName::parse(new_name).expect("a name"),
    }
}

pub(super) fn delete(path: &str) -> Operation {
    let path = test_path(path);
    Operation::Delete { path }
}

pub(super) fn mkdir(path: &str) -> Operation {
    let path = test_path(path);
    Operation::Mkdir { path }
}

pub(super) fn write(path: &str, content: &str) -> Operation {
    Operation::WriteFile {
        path: test_path(path),
        content: FileContent::new(content.as_bytes()),
    }
}
