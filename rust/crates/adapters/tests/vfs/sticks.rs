//! Disks that come and go (ADR-0066). The disks of these tests are folders; which are there is said by the test.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use fdash_adapters::system::SystemClock;
use fdash_adapters::vfs::{
    Connected, FileCallWatch, Identity, LocalItemLocator, LocalRoot, LocalRootRegistry, LocalRoots,
    SystemDrives,
};
use fdash_application::ports::{
    BlockingRoots as _, Changed, Clock, Drive, DrivePlace, Drives, ItemLocator as _, ListOptions,
    RootRegistry, Volume, Watching,
};
use fdash_application::testing::test_path;
use fdash_contracts::WorkerRootProvider;
use fdash_domain::{DomainError, DomainErrorCode as Code, RootId, RootKind};
use fdash_os::fs::Root;

use crate::folder::TestFolder;

const STICK: &str = "usb-1a2b3c4d";

fn id(id: &str) -> RootId {
    RootId::parse(id).unwrap()
}

fn place(letter: &str, os_path: PathBuf) -> DrivePlace {
    DrivePlace {
        id: id(letter),
        os_path,
        label: format!("{}:", letter.to_uppercase()),
    }
}

/// The disks that are there, changed by the test.
#[derive(Debug, Default)]
struct Plugged {
    places: Vec<DrivePlace>,
    there: Mutex<Vec<Drive>>,
}

#[derive(Debug, Clone)]
struct Fake(Arc<Plugged>);

#[async_trait]
impl Drives for Fake {
    fn places(&self) -> Vec<DrivePlace> {
        self.0.places.clone()
    }

    fn absent_label(&self, id: &RootId) -> Option<String> {
        id.as_str()
            .starts_with("usb-")
            .then(|| "USB disk".to_owned())
    }

    async fn present(&self) -> Vec<Drive> {
        self.0.there.lock().unwrap().clone()
    }

    async fn beyond_places(&self) -> Vec<Drive> {
        let there = self.0.there.lock().unwrap().clone();
        let is_place = |drive: &Drive| self.0.places.iter().any(|place| place.id == drive.id);
        there.into_iter().filter(|drive| !is_place(drive)).collect()
    }

    fn watch(&self, _: Changed) -> Result<Watching, DomainError> {
        Ok(Box::new(()))
    }

    async fn state(&self) -> u64 {
        0
    }

    async fn disk(&self, _: &Path) -> Option<u64> {
        None
    }
}

struct Machine {
    folder: TestFolder,
    plugged: Arc<Plugged>,
    roots: Arc<LocalRootRegistry>,
}

impl Machine {
    /// The letters `e` and `f` at folders of these names.
    fn new() -> Self {
        let folder = TestFolder::new();
        folder.folder("e");
        folder.folder("f");
        let places = ["e", "f"].map(|letter| place(letter, folder.path(letter)));
        let plugged = Arc::new(Plugged {
            places: places.to_vec(),
            there: Mutex::default(),
        });
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let drives: Arc<dyn Drives> = Arc::new(Fake(Arc::clone(&plugged)));
        let roots = LocalRootRegistry::open_with(&[], Some(drives), &clock).unwrap();
        Self {
            folder,
            plugged,
            roots: Arc::new(roots),
        }
    }

    /// A disk with the id `disk_id` at the folder of `letter`, numbered as the disk the test runs on, which the
    /// folder is really on.
    fn disk(&self, disk_id: &str, letter: &str, removable: bool) -> Drive {
        let path = self.folder.path(letter);
        let number = Root::open(&path).unwrap().device().unwrap();
        Drive {
            id: id(disk_id),
            os_path: path,
            label: format!("{}:", letter.to_uppercase()),
            removable,
            volume: Volume {
                disk: Some(number),
                ..Volume::default()
            },
        }
    }

    async fn now(&self, drives: Vec<Drive>) -> Vec<String> {
        *self.plugged.there.lock().unwrap() = drives;
        let listed = self.roots.list().await.into_iter();
        listed
            .map(|root| {
                let kind = root.kind.map_or("-", RootKind::as_str);
                format!("{} {} {kind}", root.path, root.label.to_string_lossy())
            })
            .collect()
    }

    async fn names(&self, path: &str) -> Result<Vec<String>, DomainError> {
        let path = test_path(path);
        let vfs = self.roots.provider(path.root_id())?;
        let listed = vfs.list(&path, ListOptions::default()).await?;
        let names = listed.entries.iter();
        Ok(names
            .map(|entry| entry.path.name().unwrap().to_string())
            .collect())
    }
}

fn reason(error: &DomainError) -> String {
    let reason = error
        .details
        .as_ref()
        .and_then(|details| details.get("reason"));
    reason
        .and_then(|reason| reason.as_text())
        .and_then(|reason| reason.as_str().map(str::to_owned))
        .unwrap_or_default()
}

async fn missing(machine: &Machine, path: &str) {
    let error = machine.names(path).await.unwrap_err();
    assert_eq!(
        (error.code, reason(&error).as_str()),
        (Code::IoError, "rootMissing"),
        "{path}"
    );
}

#[tokio::test]
async fn a_stick_keeps_its_paths_wherever_it_is_plugged_in() {
    let machine = Machine::new();
    machine.folder.file("e/photos/a.jpg", "a");
    // Not seen yet: a stored path of it says that it is not connected.
    missing(&machine, "/usb-1a2b3c4d/photos").await;
    assert_eq!(
        machine
            .roots
            .root(&id(STICK))
            .unwrap()
            .label
            .to_string_lossy(),
        "USB disk"
    );
    let unknown = machine.roots.root(&id("nothing")).unwrap_err();
    assert_eq!(unknown.code, Code::NotFound);

    let at_e = machine.disk(STICK, "e", true);
    assert_eq!(
        machine.now(vec![at_e]).await,
        ["/usb-1a2b3c4d E: removable"]
    );
    assert_eq!(
        machine.names("/usb-1a2b3c4d/photos").await.unwrap(),
        ["a.jpg"]
    );

    assert_eq!(machine.now(Vec::new()).await, Vec::<String>::new());
    missing(&machine, "/usb-1a2b3c4d/photos").await;

    machine.folder.file("f/photos/b.jpg", "b");
    let at_f = machine.disk(STICK, "f", true);
    machine.now(vec![at_f]).await;
    assert_eq!(
        machine.names("/usb-1a2b3c4d/photos").await.unwrap(),
        ["b.jpg"]
    );
}

#[tokio::test]
async fn never_opens_another_disk_that_got_the_letter() {
    let machine = Machine::new();
    machine.folder.file("e/photos/a.jpg", "a");
    let first = machine.disk(STICK, "e", true);
    machine.now(vec![first]).await;
    let other = machine.disk("usb-99999999", "e", true);
    machine.now(vec![other]).await;
    missing(&machine, "/usb-1a2b3c4d/photos").await;
    // Nor is it reached as the letter, which stored paths of before may name.
    missing(&machine, "/e/photos").await;
    assert_eq!(
        machine.names("/usb-99999999/photos").await.unwrap(),
        ["a.jpg"]
    );
}

/// Between two looks another disk may come to the letter of a stick.
#[tokio::test]
async fn a_stick_is_asked_for_its_number_at_every_call() {
    let machine = Machine::new();
    let mut other = machine.disk(STICK, "e", true);
    other.volume.disk = other.volume.disk.map(|number| number.wrapping_add(1));
    machine.now(vec![other]).await;
    let error = machine.names("/usb-1a2b3c4d").await.unwrap_err();
    assert_eq!(reason(&error), "otherDisk");
}

#[tokio::test]
async fn a_worker_reaches_a_stick_where_it_is_and_nothing_once_it_is_gone() {
    let machine = Machine::new();
    let stick = machine.disk(STICK, "e", true);
    let number = stick.volume.disk;
    machine.now(vec![stick]).await;
    let local = |root: &str| {
        let root = machine.roots.describe_for_worker(&id(root)).unwrap();
        let WorkerRootProvider::Local(local) = root.provider;
        (local.os_path.to_string_lossy().into_owned(), local.disk)
    };
    let (path, disk) = local(STICK);
    assert_eq!(Path::new(&path), machine.folder.path("e"));
    assert_eq!(disk, number);
    machine.now(Vec::new()).await;
    for root in [STICK, "usb-feedface"] {
        let (path, _) = local(root);
        let error = Root::open(Path::new(&path)).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{path}");
    }
}

#[tokio::test]
async fn a_path_of_the_system_is_the_stick_that_is_there() {
    let machine = Machine::new();
    let stick = machine.disk(STICK, "e", true);
    machine.now(vec![stick]).await;
    let locator = LocalItemLocator::new(Arc::clone(&machine.roots));
    let file = machine.folder.path("e/a.txt");
    let item = locator.item_at(file.as_os_str()).unwrap().unwrap();
    assert_eq!(item, test_path("/usb-1a2b3c4d/a.txt"));
    assert_eq!(Path::new(&locator.os_path(&item).unwrap()), file);
    machine.now(Vec::new()).await;
    let gone = locator.os_path(&item).unwrap_err();
    assert_eq!(reason(&gone), "rootMissing");
}

/// [`SystemDrives`] gives a removable disk the id of the number it answers with.
#[tokio::test]
async fn the_id_of_a_removable_disk_comes_from_what_it_answers() {
    let folder = TestFolder::new();
    let places = vec![place("e", folder.path("e")), place("f", folder.path("f"))];
    let connected = places.clone();
    let connected = move || {
        let disk = |place: &DrivePlace| Connected {
            place: place.clone(),
            removable: true,
            identity: Identity::OfDisk,
        };
        connected.iter().map(disk).collect()
    };
    let ask = |path: &Path| {
        // One stick, and its clone.
        let number = if path.ends_with("e") || path.ends_with("f") {
            0x1a2b_3c4d
        } else {
            0
        };
        Ok(Some(Volume {
            disk: Some(number),
            ..Volume::default()
        }))
    };
    let drives = SystemDrives::with_disks(places, connected, || 0, ask);
    let ids: Vec<_> = drives
        .present()
        .await
        .into_iter()
        .map(|one| one.id)
        .collect();
    assert_eq!(ids, [id(STICK), id("f")]);
    assert_eq!(drives.absent_label(&id(STICK)).as_deref(), Some("USB disk"));
    assert_eq!(drives.absent_label(&id("f")), None);
}

/// A card reader that has not said which card it holds: its id is not known, so it is not shown.
#[tokio::test]
async fn shows_no_removable_disk_before_it_said_which_it_is() {
    let folder = TestFolder::new();
    let places = vec![place("e", folder.path("e"))];
    let there = places[0].clone();
    let connected = move || {
        vec![Connected {
            place: there.clone(),
            removable: true,
            identity: Identity::OfDisk,
        }]
    };
    let (answer, answers) = std::sync::mpsc::channel::<u64>();
    let answers = Mutex::new(answers);
    let ask = move |_: &Path| {
        let number = answers.lock().unwrap().recv().ok();
        Ok(Some(Volume {
            disk: number,
            ..Volume::default()
        }))
    };
    let drives = SystemDrives::with_disks(places, connected, || 5, ask);
    let told = Arc::new(AtomicUsize::new(0));
    let tell = Arc::clone(&told);
    let watching = drives
        .watch(Arc::new(move || {
            tell.fetch_add(1, Ordering::SeqCst);
        }))
        .unwrap();
    let before = drives.state().await;
    assert_eq!(drives.present().await, []);
    answer.send(7).unwrap();
    // The answer that came late is news, and is told: nobody looks.
    while told.load(Ordering::SeqCst) == 0 {
        tokio::task::yield_now().await;
    }
    assert_ne!(drives.state().await, before);
    drop(watching);
    answer.send(7).unwrap();
    assert_eq!(drives.present().await[0].id, id("usb-00000007"));
}

/// An ordinary drive that hangs, such as a network drive whose server is off, holds up no start.
#[tokio::test]
async fn a_start_asks_no_ordinary_drive_and_knows_a_stick_by_its_id() {
    let folder = TestFolder::new();
    folder.folder("f");
    let places = vec![place("e", folder.path("e")), place("f", folder.path("f"))];
    let connected = places.clone();
    let connected = move || {
        let stick = |place: &DrivePlace| place.id.as_str() == "f";
        let one = |place: &DrivePlace| Connected {
            place: place.clone(),
            removable: stick(place),
            identity: if stick(place) {
                Identity::OfDisk
            } else {
                Identity::None
            },
        };
        connected.iter().map(one).collect()
    };
    let number = Root::open(&folder.path("f")).unwrap().device().unwrap();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (noted, held) = (Arc::clone(&asked), std::sync::mpsc::channel::<()>());
    let hang = Mutex::new(held.1);
    let ask = move |path: &Path| {
        noted
            .lock()
            .unwrap()
            .push(path.file_name().unwrap().to_owned());
        if path.ends_with("e") {
            // Until the test ends and drops the other end.
            let _ended = hang.lock().unwrap().recv();
        }
        Ok(Some(Volume {
            disk: Some(number),
            ..Volume::default()
        }))
    };
    let drives = SystemDrives::with_disks(places, connected, || 0, ask);
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let drives: Arc<dyn Drives> = Arc::new(drives);
    let roots = LocalRootRegistry::open_with(&[], Some(drives), &clock).unwrap();

    roots.look_beyond_places().await.unwrap();

    assert_eq!(*asked.lock().unwrap(), ["f"]);
    // Its id is made of the number it answered with, and its files are reached by it.
    let stick = id(&format!("usb-{number:08x}"));
    let root = roots.describe_for_worker(&stick).unwrap();
    let WorkerRootProvider::Local(local) = root.provider;
    assert_eq!(
        Path::new(&*local.os_path.to_string_lossy()),
        folder.path("f")
    );
    drop(held.0);
}

/// Linux: a disk mounted beside `/` that has no identity has no place either, and its id is the folder's name.
#[tokio::test]
async fn a_job_knows_which_disk_is_mounted_where_there_is_no_place() {
    let folder = TestFolder::new();
    folder.folder("data");
    let mounted = place("data", folder.path("data"));
    let there = mounted.clone();
    let connected = move || {
        vec![Connected {
            place: there.clone(),
            removable: false,
            identity: Identity::None,
        }]
    };
    let real = Root::open(&mounted.os_path).unwrap().device().unwrap();
    // The disk the job is made for, which is not the one the folder is on later.
    let number = Arc::new(Mutex::new(real.wrapping_add(1)));
    let answers = Arc::clone(&number);
    let ask = move |_: &Path| {
        Ok(Some(Volume {
            disk: Some(*answers.lock().unwrap()),
            ..Volume::default()
        }))
    };
    let drives: Arc<dyn Drives> =
        Arc::new(SystemDrives::with_disks(Vec::new(), connected, || 0, ask));
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let roots = LocalRootRegistry::open_with(&[], Some(drives), &clock).unwrap();
    roots.look_beyond_places().await.unwrap();
    let kept = roots.disk(&id("data")).await;
    assert_eq!(kept, Some(real.wrapping_add(1)));

    // Another disk is mounted there, and the core has seen it.
    *number.lock().unwrap() = real;
    roots.list().await;
    assert_eq!(roots.disk(&id("data")).await, Some(real));

    // The worker of the job gets the number the job kept.
    let root = roots.describe_for_worker(&id("data")).unwrap();
    let WorkerRootProvider::Local(local) = root.provider;
    let reached = LocalRoot {
        id: id("data"),
        os_path: PathBuf::from(local.os_path.to_string_lossy().into_owned()),
        capabilities: roots.root(&id("data")).unwrap().capabilities,
        disk: kept,
    };
    let worker = LocalRoots::new([reached], &clock, &Arc::new(FileCallWatch::default()));
    let vfs = worker.provider(&id("data")).unwrap();
    let error = vfs
        .list(&test_path("/data"), &ListOptions::default())
        .unwrap_err();
    assert_eq!(reason(&error), "otherDisk");
}

/// A network drive whose server is off answers after the limit each time. Telling of it each time would have the
/// roots read, and it asked, for ever.
#[tokio::test]
#[expect(clippy::disallowed_methods, reason = "the drive of the test is slow")]
async fn a_drive_that_is_always_slow_tells_only_of_an_answer_that_differs() {
    let folder = TestFolder::new();
    let places = vec![place("e", folder.path("e"))];
    let there = places[0].clone();
    let connected = move || {
        vec![Connected {
            place: there.clone(),
            removable: false,
            identity: Identity::None,
        }]
    };
    let name = Arc::new(Mutex::new("one"));
    let answers = Arc::clone(&name);
    let ask = move |_: &Path| {
        std::thread::sleep(Duration::from_millis(1100));
        Ok(Some(Volume {
            name: Some((*answers.lock().unwrap()).to_owned()),
            ..Volume::default()
        }))
    };
    let drives = SystemDrives::with_disks(places, connected, || 0, ask);
    let told = Arc::new(AtomicUsize::new(0));
    let tell = Arc::clone(&told);
    let _watching = drives
        .watch(Arc::new(move || {
            tell.fetch_add(1, Ordering::SeqCst);
        }))
        .unwrap();
    // A listing, and the time until its answer is surely there.
    let listed = async || {
        let shown = drives.present().await[0].volume.name.clone();
        tokio::time::sleep(Duration::from_millis(1300)).await;
        (shown, told.load(Ordering::SeqCst))
    };

    assert_eq!(listed().await, (None, 1));
    assert_eq!(listed().await, (Some("one".into()), 1));
    *name.lock().unwrap() = "two";
    assert_eq!(listed().await, (Some("one".into()), 2));
    assert_eq!(listed().await, (Some("two".into()), 2));
}

/// Only the text of the paths is read: no disk of this machine is asked anything.
#[cfg(windows)]
#[tokio::test]
async fn a_letter_leads_to_the_disk_that_is_there_else_to_the_stick_that_was_there() {
    use fdash_domain::DriveRoot;

    let letter = |letter: &str| {
        place(
            letter,
            PathBuf::from(format!(r"{}:\", letter.to_uppercase())),
        )
    };
    let places = vec![letter("q"), letter("r")];
    let plugged = Arc::new(Plugged {
        places: places.clone(),
        there: Mutex::default(),
    });
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let drives: Arc<dyn Drives> = Arc::new(Fake(Arc::clone(&plugged)));
    let roots = LocalRootRegistry::open_with(&[], Some(drives), &clock).unwrap();
    let disk = |disk_id: &str, at: &DrivePlace| Drive {
        id: id(disk_id),
        os_path: at.os_path.clone(),
        label: at.label.clone(),
        removable: true,
        volume: Volume::default(),
    };
    let plug = async |drives: Vec<Drive>| {
        *plugged.there.lock().unwrap() = drives;
        roots.list().await;
        let letters = roots.drive_letters().into_iter();
        let shown = letters.map(|DriveRoot { letter, root_id }| format!("{letter} {root_id}"));
        let mut shown: Vec<_> = shown.collect();
        shown.sort();
        shown
    };
    assert_eq!(plug(Vec::new()).await, ["Q q", "R r"]);
    assert_eq!(
        plug(vec![disk(STICK, &places[0])]).await,
        [format!("Q {STICK}"), "R r".into()]
    );
    // Taken out: its paths are still written with its letter.
    assert_eq!(plug(Vec::new()).await, [format!("Q {STICK}"), "R r".into()]);
    // At another letter.
    assert_eq!(
        plug(vec![disk(STICK, &places[1])]).await,
        ["Q q".to_owned(), format!("R {STICK}")]
    );
    // Another one has the letter it had.
    assert_eq!(
        plug(vec![disk("usb-99999999", &places[1])]).await,
        ["Q q", "R usb-99999999"]
    );
}
