//! Invented mountinfo, `/sys` and `/dev/disk` of a desktop with a stick, a card and an internal disk.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::{LinuxDisk, SystemFacts, mounted_disks};

#[derive(Default)]
struct Invented {
    real: HashMap<PathBuf, PathBuf>,
    text: HashMap<PathBuf, String>,
    links: HashMap<PathBuf, Vec<(String, PathBuf)>>,
}

impl SystemFacts for Invented {
    fn real(&self, path: &Path) -> Option<PathBuf> {
        self.real.get(path).cloned()
    }

    fn text(&self, path: &Path) -> Option<String> {
        self.text.get(path).cloned()
    }

    fn links(&self, folder: &Path) -> Vec<(String, PathBuf)> {
        self.links.get(folder).cloned().unwrap_or_default()
    }
}

const SATA: &str = "/sys/devices/pci0000:00/0000:00:17.0/ata1/host0/block";
const USB: &str = "/sys/devices/pci0000:00/0000:00:14.0/usb2/2-1/host6/block";

fn system() -> Invented {
    let mut system = Invented::default();
    let mut device = |name: &str, folder: &str| {
        system
            .real
            .insert(Path::new("/sys/class/block").join(name), folder.into());
    };
    device("sda2", &format!("{SATA}/sda/sda2"));
    device("sda3", &format!("{SATA}/sda/sda3"));
    device("sdb1", &format!("{USB}/sdb/sdb1"));
    device(
        "mmcblk0p1",
        "/sys/devices/pci0000:00/mmc_host/mmc0/block/mmcblk0/mmcblk0p1",
    );
    device("dm-0", "/sys/devices/virtual/block/dm-0");
    system.text.insert(
        "/sys/devices/pci0000:00/mmc_host/mmc0/block/mmcblk0/device/type".into(),
        "SD".into(),
    );
    system
        .text
        .insert(format!("{SATA}/sda/removable").into(), "0".into());
    system.links.insert(
        "/sys/devices/virtual/block/dm-0/slaves".into(),
        vec![("sdb1".into(), format!("{USB}/sdb/sdb1").into())],
    );
    system
        .real
        .insert("/dev/mapper/secret".into(), "/dev/dm-0".into());
    system.links.insert(
        "/dev/disk/by-uuid".into(),
        vec![
            ("1A2B-3C4D".into(), "/dev/sdb1".into()),
            ("0f1e2d3c-4b5a-6978".into(), "/dev/sda3".into()),
        ],
    );
    system.links.insert(
        "/dev/disk/by-label".into(),
        vec![("My\\x20Stick".into(), "/dev/sdb1".into())],
    );
    system
}

const MOUNTINFO: &[u8] = b"\
25 1 8:2 / / rw,relatime shared:1 - ext4 /dev/sda2 rw
26 25 8:1 / /boot/efi rw - vfat /dev/sda1 rw
27 25 8:3 / /mnt/data rw - ext4 /dev/sda3 rw
28 25 8:3 /films /srv/films rw - ext4 /dev/sda3 rw
29 25 7:0 / /snap/core/1 ro - squashfs /dev/loop0 ro
30 25 7:1 / /mnt/image ro - iso9660 /dev/loop1 ro
31 25 0:22 / /run rw - tmpfs tmpfs rw
32 31 8:17 / /run/media/ann/My\\040Stick rw - vfat /dev/sdb1 rw
33 25 179:1 / /media/card ro - exfat /dev/mmcblk0p1 ro
34 25 0:40 / /mnt/share rw - cifs //server/share rw
35 25 8:2 /home /home rw - ext4 /dev/sda2 rw
";

fn summary(disk: &LinuxDisk) -> String {
    format!(
        "{} {} {} {} {}{}{}",
        disk.id,
        disk.path.display(),
        disk.label,
        disk.uuid.as_deref().unwrap_or("-"),
        if disk.removable { "removable" } else { "fixed" },
        if disk.writable { "" } else { " ro" },
        if disk.stores_links { "" } else { " nolinks" },
    )
}

#[test]
fn shows_each_mounted_disk_but_those_of_the_system() {
    let disks = mounted_disks(MOUNTINFO, &system());
    let shown: Vec<_> = disks.iter().map(summary).collect();
    assert_eq!(
        shown,
        [
            "card /media/card card - removable ro nolinks",
            "data /mnt/data data 0f1e2d3c-4b5a-6978 fixed",
            "my-stick /run/media/ann/My Stick My Stick 1A2B-3C4D removable nolinks",
        ]
    );
}

#[test]
fn an_encrypted_stick_is_removable() {
    let mountinfo = b"40 25 253:0 / /media/secret rw - ext4 /dev/mapper/secret rw\n";
    let disks = mounted_disks(mountinfo, &system());
    assert!(disks[0].removable);
    assert_eq!(disks[0].id, "secret");
}
