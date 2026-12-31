//! Invented mountinfo texts, as Docker, Docker Desktop, Podman and Unraid write them.

use std::path::Path;

use fdash_domain::RootId;

use super::mounted_folders;
use crate::storage_folder::StorageFolder;

/// A line of mountinfo: the mount point, the options of the mount and the file system.
fn line(point: &str, options: &str, file_system: &str) -> String {
    format!("36 35 98:0 /x {point} {options},relatime shared:1 - {file_system} /dev/sda1 rw\n")
}

fn folders(lines: &[String]) -> Vec<StorageFolder> {
    let text = lines.concat();
    let own = [Path::new("/config"), Path::new("/app")];
    let file = |path: &Path| path.extension().is_none();
    mounted_folders(text.as_bytes(), &own, file)
}

/// Each folder as `id | name | path | rw`.
fn shown(lines: &[String]) -> Vec<String> {
    let folders = folders(lines).into_iter();
    let shown = folders.map(|folder| {
        let path = folder.path.to_string_lossy().replace('\\', "/");
        let mode = if folder.writable { "rw" } else { "ro" };
        format!("{} | {} | {path} | {mode}", folder.id, folder.name)
    });
    shown.collect()
}

#[test]
fn takes_the_mounted_folders_of_a_docker_container_and_nothing_of_the_system() {
    let lines = [
        line("/", "rw", "overlay"),
        line("/proc", "rw", "proc"),
        line("/proc/bus", "ro", "proc"),
        line("/dev", "rw", "tmpfs"),
        line("/dev/pts", "rw", "devpts"),
        line("/sys", "ro", "sysfs"),
        line("/sys/fs/cgroup", "ro", "cgroup2"),
        line("/dev/mqueue", "rw", "mqueue"),
        line("/tmp", "rw", "tmpfs"),
        line("/run/secrets/key", "ro", "ext4"),
        line("/etc/resolv.conf", "rw", "ext4"),
        line("/etc/extra", "rw", "ext4"),
        line("/config", "rw", "ext4"),
        line("/config/plugins", "rw", "ext4"),
        line("/app", "ro", "ext4"),
        line("/sbin/docker-init.bin", "ro", "ext4"),
        line("/data/media", "rw", "ext4"),
        line("/data/backup", "ro", "ext4"),
    ];
    assert_eq!(
        shown(&lines),
        [
            "backup | backup | /data/backup | ro",
            "media | media | /data/media | rw"
        ]
    );
}

#[test]
fn takes_those_of_docker_desktop_podman_and_unraid() {
    let lines = [
        line("/", "rw", "overlay"),
        line("/films", "rw", "fuse.grpcfuse"),
        line("/music", "rw", "virtiofs"),
        line("/share", "rw", "9p"),
        line("/mnt/user/photos", "rw", "fuse.shfs"),
        // Podman writes no optional field, and a whole file system may be read-only.
        "90 80 0:40 / /srv/nas rw - nfs4 nas:/export ro,vers=4.2\n".to_owned(),
        line("/var/overlay", "rw", "overlay"),
    ];
    assert_eq!(
        shown(&lines),
        [
            "films | films | /films | rw",
            "photos | photos | /mnt/user/photos | rw",
            "music | music | /music | rw",
            "share | share | /share | rw",
            "nas | nas | /srv/nas | ro",
            "overlay | overlay | /var/overlay | rw",
        ]
    );
}

#[test]
fn takes_the_outermost_of_nested_mounts_and_the_mount_on_top() {
    let lines = [
        line("/data/media/films", "ro", "ext4"),
        line("/data", "rw", "ext4"),
        line("/data-old", "rw", "ext4"),
        line("/srv", "rw", "tmpfs"),
        line("/srv/inside", "rw", "ext4"),
        line("/top", "rw", "ext4"),
        line("/top", "ro", "xfs"),
    ];
    assert_eq!(
        shown(&lines),
        [
            "data | data | /data | rw",
            "data-old | data-old | /data-old | rw",
            "inside | inside | /srv/inside | rw",
            "top | top | /top | ro",
        ]
    );
}

#[test]
fn decodes_escapes_and_keeps_the_letters_that_have_marks() {
    let lines = [
        line(r"/data/My\040Films\040(2)", "rw", "ext4"),
        line("/data/Dovolená", "rw", "ext4"),
        line("/data/фото", "rw", "ext4"),
    ];
    assert_eq!(
        shown(&lines),
        [
            "dovolena | Dovolená | /data/Dovolená | rw",
            "my-films-2 | My Films (2) | /data/My Films (2) | rw",
            "folder | фото | /data/фото | rw",
        ]
    );
}

#[test]
fn gives_equal_names_to_the_first_by_path_whatever_the_order() {
    let mut lines = vec![
        line("/mnt/b/media", "rw", "ext4"),
        line("/data/media", "rw", "ext4"),
        line("/mnt/c/Media", "rw", "ext4"),
    ];
    let expected = [
        "media | media | /data/media | rw",
        "mnt-b-media | /mnt/b/media | /mnt/b/media | rw",
        "mnt-c-media | Media | /mnt/c/Media | rw",
    ];
    assert_eq!(shown(&lines), expected);
    lines.reverse();
    assert_eq!(shown(&lines), expected);
}

#[test]
fn makes_valid_ids_that_differ_of_long_and_alike_paths() {
    let long = "a-very-long-name-of-a-folder-that-goes-on-and-on";
    let lines = [
        line(&format!("/a/{long}"), "rw", "ext4"),
        line(&format!("/b/{long}"), "rw", "ext4"),
        line("/c/x-y", "rw", "ext4"),
        line("/d/x/y", "rw", "ext4"),
        line("/e/x y", "rw", "ext4"),
        line("/e/x-y", "rw", "ext4"),
    ];
    let folders = folders(&lines);
    let mut ids: Vec<_> = folders.iter().map(|folder| folder.id.as_str()).collect();
    assert!(ids.iter().all(|id| RootId::parse(id).is_ok()), "{ids:?}");
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), folders.len());
}

#[test]
fn takes_nothing_from_an_empty_or_broken_text() {
    assert_eq!(folders(&[]), []);
    assert_eq!(folders(&["not a line of mountinfo\n".to_owned()]), []);
    assert_eq!(folders(&[line("/", "rw", "overlay")]), []);
}
