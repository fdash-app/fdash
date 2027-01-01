//! What the desktop app is told of an item on a real disk (ADR-0062).

use std::path::Path;
use std::sync::Arc;

use fdash_adapters::vfs::LocalItemLocator;
use fdash_application::mounts::{RootResolver, RootResolverOptions};
use fdash_application::testing::{FakeArchiveFactory, FixedAccessPolicy, TestCore, test_path};
use fdash_application::use_cases::{LocateItem, LocatedItem, UseCaseDeps};
use fdash_domain::{DomainError, DomainErrorCode as Code, UserIdentity};

use crate::folder::TestFolder;

fn locate(
    folder: &TestFolder,
    access: FixedAccessPolicy,
    path: &str,
) -> Result<LocatedItem, DomainError> {
    let registry = Arc::new(folder.registry(&[("media", "root", true)]));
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
    let locator = Arc::new(LocalItemLocator::new(registry));
    let items = LocateItem::new(Arc::new(deps), locator);
    let runtime = tokio::runtime::Builder::new_current_thread().build();
    runtime
        .unwrap()
        .block_on(items.execute(&UserIdentity::owner(), &test_path(path)))
}

fn found(folder: &TestFolder, path: &str) -> Result<LocatedItem, DomainError> {
    locate(folder, FixedAccessPolicy::allow(), path)
}

#[test]
fn tells_where_a_file_and_a_folder_are() {
    let folder = TestFolder::new();
    let file = found(&folder, "/media/docs/a.txt").unwrap();
    assert_eq!(Path::new(&file.os_path), folder.path("root/docs/a.txt"));
    assert_eq!((file.is_folder, file.may_run), (false, false));
    let docs = found(&folder, "/media/docs").unwrap();
    assert_eq!((docs.is_folder, docs.may_run), (true, false));
}

#[test]
fn refuses_what_is_gone_and_what_may_not_be_read() {
    let folder = TestFolder::new();
    let gone = found(&folder, "/media/docs/none").unwrap_err();
    assert_eq!(gone.code, Code::NotFound);
    let denied = locate(&folder, FixedAccessPolicy::deny(), "/media/docs/a.txt").unwrap_err();
    assert_eq!(denied.code, Code::PermissionDenied);
}

#[cfg(unix)]
#[test]
fn a_link_is_handed_over_as_itself_wherever_it_leads_and_only_while_it_leads_somewhere() {
    use std::os::unix::fs::symlink;

    let folder = TestFolder::new();
    folder.file("outside/b.txt", "b");
    symlink("docs/a.txt", folder.path("root/in")).unwrap();
    symlink("../outside/b.txt", folder.path("root/out")).unwrap();
    symlink("none", folder.path("root/dead")).unwrap();
    let inside = found(&folder, "/media/in").unwrap();
    assert_eq!(Path::new(&inside.os_path), folder.path("root/in"));
    let outside = found(&folder, "/media/out").unwrap();
    assert_eq!(Path::new(&outside.os_path), folder.path("root/out"));
    let dead = found(&folder, "/media/dead").unwrap_err();
    assert_eq!(dead.code, Code::Unsupported);
}

#[cfg(unix)]
#[test]
fn only_a_program_with_the_right_to_run_is_started() {
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    let folder = TestFolder::new();
    let items = [
        ("program", "\u{7f}ELF\u{2}", 0o755),
        ("script", "#!/bin/sh\n", 0o755),
        ("stored", "\u{7f}ELF\u{2}", 0o644),
    ];
    for (name, content, mode) in items {
        let path = format!("root/{name}");
        folder.file(&path, content);
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(folder.path(&path), mode).unwrap();
    }
    symlink("program", folder.path("root/link")).unwrap();
    let may_run = |name: &str| found(&folder, &format!("/media/{name}")).unwrap().may_run;
    assert_eq!(
        ["program", "script", "stored", "link"].map(may_run),
        [true, false, false, true]
    );
}
