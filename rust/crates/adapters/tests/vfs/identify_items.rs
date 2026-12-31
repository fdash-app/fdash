//! Which items paths of the system are, for files that another program copied (desktop app).

use std::ffi::OsString;
use std::path::{MAIN_SEPARATOR, Path};
use std::sync::Arc;

use fdash_adapters::vfs::LocalItemLocator;
use fdash_application::mounts::{RootResolver, RootResolverOptions};
use fdash_application::testing::{FakeArchiveFactory, FixedAccessPolicy, TestCore, test_path};
use fdash_application::use_cases::{IdentifyItems, UseCaseDeps};
use fdash_domain::{DomainError, DomainErrorCode as Code, UserIdentity, VfsPath};

use crate::folder::TestFolder;

/// `media` is the folder `root`, and `inner` the folder `docs` inside it.
const ROOTS: [(&str, &str, bool); 2] = [("media", "root", true), ("inner", "root/docs", true)];

fn identify_in(
    folder: &TestFolder,
    access: FixedAccessPolicy,
    os_path: impl Into<OsString>,
) -> Result<Option<VfsPath>, DomainError> {
    let registry = Arc::new(folder.registry(&ROOTS));
    let core = TestCore::new(access);
    let deps = UseCaseDeps {
        resolver: RootResolver::new(RootResolverOptions {
            registry: registry.clone(),
            factory: Arc::new(FakeArchiveFactory::new(core.clock.clone())),
            clock: core.clock.clone(),
            tasks: Arc::new(core.tasks.clone()),
            idle_grace_ms: 1_000,
        }),
        roots: registry.clone(),
        ..core.deps()
    };
    let items = IdentifyItems::new(Arc::new(deps), Arc::new(LocalItemLocator::new(registry)));
    let runtime = tokio::runtime::Builder::new_current_thread().build();
    runtime
        .unwrap()
        .block_on(items.execute(&UserIdentity::owner(), &os_path.into()))
}

fn identify(folder: &TestFolder, path: &Path) -> Result<Option<VfsPath>, DomainError> {
    identify_in(folder, FixedAccessPolicy::allow(), path)
}

fn is(folder: &TestFolder, path: &str, expected: &str) {
    let found = identify(folder, &folder.path(path)).unwrap();
    assert_eq!(found, Some(test_path(expected)), "{path}");
}

fn refused(folder: &TestFolder, path: impl Into<OsString>) -> Code {
    let path = path.into();
    let answer = identify_in(folder, FixedAccessPolicy::allow(), path);
    answer.unwrap_err().code
}

#[test]
fn finds_the_item_in_the_innermost_root_that_holds_it() {
    let folder = TestFolder::new();
    folder.file("root/b.txt", "b");
    is(&folder, "root/b.txt", "/media/b.txt");
    is(&folder, "root/docs/a.txt", "/inner/a.txt");
    // A root inside another is an item of the outer one; the outer root itself is none of any.
    is(&folder, "root/docs", "/media/docs");
    is(&folder, "root", "/media");
}

#[test]
fn says_when_a_path_is_in_no_root_gone_or_not_to_be_read() {
    let folder = TestFolder::new();
    folder.file("beside/c.txt", "c");
    folder.file("rootless.txt", "r");
    for path in ["beside/c.txt", "rootless.txt"] {
        assert_eq!(identify(&folder, &folder.path(path)).unwrap(), None);
    }
    let gone = folder.path("root/none");
    assert_eq!(refused(&folder, gone), Code::NotFound);
    let there = folder.path("root/docs/a.txt");
    let denied = identify_in(&folder, FixedAccessPolicy::deny(), there).unwrap_err();
    assert_eq!(denied.code, Code::PermissionDenied);
}

#[test]
fn refuses_what_is_not_absolute_or_goes_up() {
    let folder = TestFolder::new();
    assert_eq!(refused(&folder, "docs/a.txt"), Code::Unsupported);
    let up = folder.path("root").join("docs").join("..").join("docs");
    assert_eq!(refused(&folder, up), Code::Unsupported);
}

#[test]
fn takes_separators_as_the_system_does() {
    let folder = TestFolder::new();
    let written = format!(
        "{}{MAIN_SEPARATOR}{MAIN_SEPARATOR}docs{MAIN_SEPARATOR}a.txt{MAIN_SEPARATOR}",
        folder.path("root").display()
    );
    let found = identify(&folder, Path::new(&written)).unwrap();
    assert_eq!(found, Some(test_path("/inner/a.txt")));
}

#[cfg(windows)]
#[test]
fn compares_without_case_and_reads_the_long_form() {
    let folder = TestFolder::new();
    let shouted = folder.path("root/docs/a.txt").display().to_string();
    let shouted = shouted.to_uppercase().replace('/', "\\");
    let found = identify(&folder, Path::new(&shouted)).unwrap();
    // The names below the root stay as they came: its disk takes them so.
    assert_eq!(found, Some(test_path("/inner/A.TXT")));
    let long = format!(r"\\?\{}", folder.path("root").join("docs").display());
    let found = identify(&folder, &Path::new(&long).join("a.txt")).unwrap();
    assert_eq!(found, Some(test_path("/inner/a.txt")));
}

#[cfg(windows)]
#[test]
fn refuses_a_name_that_is_no_text_which_no_item_has_here() {
    use std::os::windows::ffi::OsStringExt as _;

    let folder = TestFolder::new();
    let odd = OsString::from_wide(&[0x61, 0xD800]);
    let path = folder.path("root").join(odd);
    assert_eq!(refused(&folder, path), Code::Unsupported);
}

#[cfg(unix)]
#[test]
fn keeps_a_name_that_is_no_text_and_never_leaves_a_root_through_a_link() {
    use std::os::unix::ffi::OsStringExt as _;
    use std::os::unix::fs::symlink;

    let folder = TestFolder::new();
    let odd = OsString::from_vec(b"a\xff".to_vec());
    std::fs::write(folder.path("root").join(&odd), "odd").unwrap();
    let found = identify(&folder, &folder.path("root").join(&odd));
    let found = found.unwrap().unwrap();
    assert_eq!(found.name().unwrap().as_bytes(), b"a\xff");
    folder.file("outside/b.txt", "b");
    symlink("../outside", folder.path("root/out")).unwrap();
    symlink("../outside/b.txt", folder.path("root/to")).unwrap();
    // The link itself is an item of the root; what lies behind it is not.
    is(&folder, "root/to", "/media/to");
    is(&folder, "root/out", "/media/out");
    let behind = folder.path("root/out/b.txt");
    assert_eq!(refused(&folder, behind), Code::OutsideRoot);
}
