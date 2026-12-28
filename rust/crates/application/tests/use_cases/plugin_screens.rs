//! Described screens of plugins (ADR-0050): who may open one, and what goes to and fro.

use std::pin::pin;
use std::sync::Arc;

use fdash_application::plugins::{ManifestScreen, ManifestViewer, PluginCaller, PluginFileAccess};
use fdash_application::ports::{AccessAction, ByteRange, PluginGuestAnswer, PluginGuestCall};
use fdash_application::screens::{
    MAX_SCREEN_UPDATE_BYTES, NewScreen, SaidOnScreen, ScreenLink, Sight,
};
use fdash_application::testing::{
    FixedAccessPolicy, Recording, TestCore, discovered, test_manifest, test_path,
};
use fdash_application::{CoreEvent, ScreenChange};
use fdash_domain::{DeviceKind, DomainError, DomainErrorCode, PluginSource, UserIdentity, VfsPath};
use fdash_json::Json;
use futures_util::future::poll_immediate;

use super::plugin_core::{PluginCore, bytes_of, code, guest, plugin_error};

const SCREEN: (&str, &str) = ("shelf", "shelf.books");

fn setup() -> PluginCore {
    setup_with(
        TestCore::new(FixedAccessPolicy::allow()),
        PluginFileAccess::Read,
    )
}

fn setup_with(core: TestCore, fs: PluginFileAccess) -> PluginCore {
    setup_showing(core, fs, Vec::new())
}

/// Its screen is the one of a viewer, so it shows a file.
fn setup_viewer(core: TestCore) -> PluginCore {
    let viewer = ManifestViewer {
        id: "shelf.view".to_owned(),
        title: "Books".into(),
        page: None,
        screen: Some(SCREEN.1.to_owned()),
        reads: None,
        file_types: Vec::new(),
        extensions: vec![".txt".to_owned()],
        mime_types: Vec::new(),
        mobile: None,
        shortcuts: Vec::new(),
    };
    setup_showing(core, PluginFileAccess::Read, vec![viewer])
}

fn setup_showing(core: TestCore, fs: PluginFileAccess, viewers: Vec<ManifestViewer>) -> PluginCore {
    let mut manifest = test_manifest("shelf");
    manifest.capabilities.uses = vec!["screens".to_owned()];
    manifest.contributes.screens = vec![ManifestScreen {
        id: SCREEN.1.to_owned(),
        title: "Books".into(),
        shortcuts: Vec::new(),
    }];
    manifest.contributes.viewers = viewers;
    manifest.permissions.fs = fs;
    let packages = [discovered(manifest, PluginSource::Installed)];
    let test = PluginCore::with(core, packages, |_| {});
    test.answer_with(|_, _| Ok(PluginGuestAnswer::RunScreen(())));
    test
}

impl PluginCore {
    fn open(&self, session: &str, screen_id: &str) -> Result<(), DomainError> {
        self.open_as(&(&self.owner).into(), session, screen_id)
    }

    fn open_as(
        &self,
        caller: &PluginCaller,
        session: &str,
        screen_id: &str,
    ) -> Result<(), DomainError> {
        self.open_new(caller, session, screen_id, None)
    }

    /// The viewer's screen on a file.
    fn view(&self, file: &str) -> Result<(), DomainErrorCode> {
        let caller = (&self.owner).into();
        let opened = self.open_new(&caller, "one", SCREEN.1, Some(test_path(file)));
        opened.map_err(|error| error.code)
    }

    fn open_new(
        &self,
        caller: &PluginCaller,
        session: &str,
        screen_id: &str,
        file: Option<VfsPath>,
    ) -> Result<(), DomainError> {
        let screen = NewScreen {
            session: session.to_owned(),
            plugin_id: SCREEN.0.to_owned(),
            screen_id: screen_id.to_owned(),
            file,
            opening: 7.into(),
        };
        let open = &self.use_cases.open_plugin_screen;
        let opened = self.run(open.execute(caller, screen));
        self.core.tasks.settle();
        opened
    }

    fn send(&self, user: &UserIdentity, messages: &[u64]) -> Result<(), DomainError> {
        self.say(user, messages, false)
    }

    /// The last words of a page that goes away.
    fn leave(&self, messages: &[u64]) -> Result<(), DomainError> {
        self.say(&self.owner, messages, true)
    }

    fn say(
        &self,
        user: &UserIdentity,
        messages: &[u64],
        is_leaving: bool,
    ) -> Result<(), DomainError> {
        let messages = messages
            .iter()
            .map(|&number| (number, u32::try_from(number).unwrap().into()));
        let send = &self.use_cases.send_screen_messages;
        let messages = messages.collect();
        let said = SaidOnScreen {
            messages,
            is_leaving,
            is_seen: None,
        };
        let answer = self.run(send.execute(user, SCREEN, "one", said));
        self.core.tasks.settle();
        answer
    }

    fn pass(&self, ms: i64) {
        self.core.clock.advance(ms);
        self.core.screens.sweep();
        self.core.tasks.settle();
    }

    fn close(&self, user: &UserIdentity) {
        let close = &self.use_cases.close_plugin_screen;
        self.run(close.execute(user, SCREEN, "one")).unwrap();
        self.core.tasks.settle();
    }

    /// What the plugin gets of what was sent.
    fn taken(&self) -> Option<Vec<Json>> {
        let (_, call) = self.calls.all().pop().unwrap();
        let PluginGuestCall::RunScreen(screen) = call else {
            panic!("no screen was run");
        };
        self.run(screen.link.next())
    }

    /// The page says whether the user sees the screen.
    fn see(&self, is_seen: Option<bool>, is_leaving: bool) {
        let said = SaidOnScreen {
            messages: Vec::new(),
            is_leaving,
            is_seen,
        };
        let send = &self.use_cases.send_screen_messages;
        let answer = send.execute(&self.owner, SCREEN, "one", said);
        self.run(answer).unwrap();
    }

    fn link(&self) -> Arc<ScreenLink> {
        let (_, call) = self.calls.all().pop().unwrap();
        let PluginGuestCall::RunScreen(screen) = call else {
            panic!("no screen was run");
        };
        screen.link
    }

    /// `ScreenFiles::stat` of the open screen, as text.
    fn stat(&self, path: &str, max_age_ms: i64) -> Result<(String, Option<u64>), DomainErrorCode> {
        let link = self.link();
        let found = self.run(link.files().unwrap().stat(&test_path(path), max_age_ms));
        found
            .map(|entry| (entry.path.to_string(), entry.size))
            .map_err(|error| error.code)
    }

    /// What was told of the screens since the last question.
    fn told(&self) -> Vec<(String, ScreenChange)> {
        let events = self.core.events.events.take().into_iter();
        let told = events.filter_map(|event| match event {
            CoreEvent::ScreenChanged {
                session, change, ..
            } => Some((session, change)),
            _ => None,
        });
        told.collect()
    }

    fn tell(&self, update: Json) {
        let (_, call) = self.calls.all().pop().unwrap();
        if let PluginGuestCall::RunScreen(screen) = call {
            screen.link.update(update);
        }
        self.core.tasks.settle();
    }
}

fn ended(error: Option<DomainErrorCode>) -> impl Fn(&(String, ScreenChange)) -> bool {
    move |(session, change)| {
        let ScreenChange::Ended(why) = change else {
            return false;
        };
        session == "one" && why.as_ref().map(|error| error.code) == error
    }
}

#[test]
fn opens_a_declared_screen_once() {
    let test = setup();
    assert_eq!(test.open("one", SCREEN.1), Ok(()));
    let (plugin, call) = test.calls.all().remove(0);
    let PluginGuestCall::RunScreen(screen) = call else {
        panic!("no screen was run");
    };
    assert_eq!((plugin.as_str(), &*screen.screen_id), SCREEN);
    assert_eq!(screen.opening, 7.into());
    let again = test.open("one", SCREEN.1);
    assert_eq!(code(&again), Some(DomainErrorCode::AlreadyExists));
    let missing = test.open("two", "shelf.missing");
    assert_eq!(code(&missing), Some(DomainErrorCode::NotFound));
    test.disable("shelf");
    assert!(test.open("two", SCREEN.1).is_err());
}

#[test]
fn acts_for_the_device_it_was_opened_on() {
    let test = setup();
    let asked = Recording::default();
    let callers = asked.clone();
    test.answer_with(move |_, caller| {
        callers.push(caller.device);
        Ok(PluginGuestAnswer::RunScreen(()))
    });
    for (session, device) in [("one", Some(DeviceKind::Phone)), ("two", None)] {
        let mut caller = PluginCaller::from(&test.owner);
        caller.device = device;
        assert_eq!(test.open_as(&caller, session, SCREEN.1), Ok(()));
    }
    assert_eq!(asked.all(), [Some(DeviceKind::Phone), None]);
}

#[test]
fn a_plugin_without_the_capability_has_no_screens() {
    let test = PluginCore::new([discovered(test_manifest("shelf"), PluginSource::Installed)]);
    assert!(test.open("one", SCREEN.1).is_err());
    assert_eq!(test.calls.all().len(), 0);
}

#[test]
fn hands_on_messages_in_order_and_each_one_once() {
    let test = setup();
    test.open("one", SCREEN.1).unwrap();
    test.send(&test.owner, &[1, 2]).unwrap();
    // A request that is sent again after its answer was lost.
    test.send(&test.owner, &[2, 3]).unwrap();
    assert_eq!(test.taken(), Some(vec![1.into(), 2.into(), 3.into()]));
    test.send(&test.owner, &[]).unwrap();
    test.send(&test.owner, &[4]).unwrap();
    assert_eq!(test.taken(), Some(vec![4.into()]));
}

#[test]
fn only_its_user_reaches_a_screen() {
    let test = setup();
    test.open("one", SCREEN.1).unwrap();
    let sent = test.send(&guest(), &[1]);
    assert_eq!(code(&sent), Some(DomainErrorCode::NotFound));
    test.close(&guest());
    assert_eq!(test.told(), []);
    test.send(&test.owner, &[1]).unwrap();
    assert_eq!(test.taken(), Some(vec![1.into()]));
}

#[test]
fn tells_updates_until_the_screen_is_closed() {
    let test = setup();
    test.open("one", SCREEN.1).unwrap();
    test.tell(5.into());
    assert_eq!(
        test.told(),
        [("one".to_owned(), ScreenChange::Update(5.into()))]
    );
    test.close(&test.owner);
    assert!(test.told().iter().all(ended(None)));
    test.tell(6.into());
    assert_eq!(test.told(), []);
    assert_eq!(test.taken(), None);
    let sent = test.send(&test.owner, &[1]);
    assert_eq!(code(&sent), Some(DomainErrorCode::NotFound));
    // The session is free again.
    assert_eq!(test.open("one", SCREEN.1), Ok(()));
}

#[test]
fn says_why_a_plugin_ended_its_screen() {
    let test = setup();
    test.answer_with(|_, _| Err(plugin_error("crashed")));
    test.open("one", SCREEN.1).unwrap();
    let told = test.told();
    assert_eq!(told.len(), 1);
    assert!(told.iter().all(ended(Some(DomainErrorCode::PluginError))));
}

#[test]
fn closes_a_screen_nobody_was_heard_of_for_long() {
    let test = setup();
    test.open("one", SCREEN.1).unwrap();
    test.core.clock.advance(100_000);
    test.send(&test.owner, &[]).unwrap();
    test.core.clock.advance(100_000);
    test.core.screens.sweep();
    test.core.tasks.settle();
    assert_eq!(test.told(), []);
    test.core.clock.advance(30_000);
    test.core.screens.sweep();
    test.core.tasks.settle();
    assert_eq!(test.told().len(), 1);
}

#[test]
fn closes_the_screen_of_a_page_that_went_away_soon() {
    let test = setup();
    test.open("one", SCREEN.1).unwrap();
    test.leave(&[1]).unwrap();
    test.pass(10_000);
    assert_eq!(test.told(), []);
    // The page came back.
    test.send(&test.owner, &[]).unwrap();
    test.pass(100_000);
    assert_eq!(test.told(), []);
    test.leave(&[]).unwrap();
    test.pass(10_001);
    assert_eq!(test.told().len(), 1);
}

#[test]
fn ends_a_screen_that_tells_too_much() {
    let test = setup();
    test.open("one", SCREEN.1).unwrap();
    test.tell("x".repeat(MAX_SCREEN_UPDATE_BYTES).as_str().into());
    let told = test.told();
    let first = told.first().unwrap();
    assert!(ended(Some(DomainErrorCode::PluginError))(first));
    let said = test.core.logger.records.all();
    let last = said.last().unwrap();
    assert_eq!(
        last.message,
        "The plugin told 513 KiB of its screen, and a screen can take 512 KiB at once"
    );
    assert_eq!(last.fields.get("screenId"), Some(&SCREEN.1.into()));

    test.open("one", SCREEN.1).unwrap();
    test.told();
    for number in 0..200 {
        test.tell(number.into());
        assert_eq!(test.told().len(), 1);
    }
    test.tell(200.into());
    let told = test.told();
    let first = told.first().unwrap();
    assert!(ended(Some(DomainErrorCode::PluginError))(first));
}

#[test]
fn reads_the_files_its_user_and_its_plugin_may_read() {
    let test = setup();
    test.core.media.seed_file("/a.txt", "hello");
    test.open("one", SCREEN.1).unwrap();
    let found = test.stat("/media/a.txt", 0);
    assert_eq!(found, Ok(("/media/a.txt".to_owned(), Some(5))));
    let range = ByteRange {
        start: 1,
        end: Some(3),
    };
    let link = test.link();
    let read = |range| {
        let files = link.files().unwrap();
        bytes_of(
            test.run(files.read(&test_path("/media/a.txt"), range))
                .unwrap(),
        )
    };
    assert_eq!(read(range), b"el");
    // Past the end there is nothing, as the file may have been cut.
    let past = ByteRange {
        start: 9,
        end: None,
    };
    assert_eq!(read(past), b"");
    assert_eq!(test.stat("/media/b.txt", 0), Err(DomainErrorCode::NotFound));
    assert_eq!(
        test.stat("/media", 0),
        Err(DomainErrorCode::ValidationError)
    );
    // It is asked at each use: the plugin was switched off while its screen still ran.
    test.disable("shelf");
    assert!(test.stat("/media/a.txt", 0).is_err());
}

#[test]
fn a_screen_reads_nothing_without_the_permission_of_its_plugin_or_its_user() {
    let refused = |policy, fs| {
        let test = setup_with(TestCore::new(policy), fs);
        test.core.media.seed_file("/a.txt", "hello");
        test.open("one", SCREEN.1).unwrap();
        // Also when another screen has just asked for it.
        [0, 1_000].map(|age| test.stat("/media/a.txt", age))
    };
    let denied = [const { Err(DomainErrorCode::PermissionDenied) }; 2];
    let allow = FixedAccessPolicy::allow();
    assert_eq!(refused(allow, PluginFileAccess::None), denied);
    let secret = FixedAccessPolicy::allow_but(AccessAction::Read, test_path("/media/a.txt"));
    assert_eq!(refused(secret, PluginFileAccess::Read), denied);
}

#[test]
fn several_screens_with_one_file_ask_its_disk_once() {
    let test = setup();
    test.core.media.seed_file("/a.txt", "1");
    test.open("one", SCREEN.1).unwrap();
    let size = |age| test.stat("/media/a.txt", age).unwrap().1;
    assert_eq!(size(1_000), Some(1));
    test.core.media.seed_file("/a.txt", "22");
    test.core.clock.advance(999);
    assert_eq!(size(1_000), Some(1));
    // Who opens the file gets it as it is, and the others then too.
    assert_eq!(size(0), Some(2));
    assert_eq!(size(1_000), Some(2));
    test.core.media.seed_file("/a.txt", "333");
    test.core.clock.advance(1_000);
    assert_eq!(size(1_000), Some(3));
}

#[test]
fn a_viewer_opens_with_its_file_as_it_is() {
    let test = setup_viewer(TestCore::new(FixedAccessPolicy::allow()));
    test.core.media.seed_file("/a.txt", "hello");
    assert_eq!(test.view("/media/a.txt"), Ok(()));
    let (_, call) = test.calls.all().pop().unwrap();
    let PluginGuestCall::RunScreen(screen) = call else {
        panic!("no screen was run");
    };
    let file = screen.file.unwrap().unwrap();
    assert_eq!((file.path, file.size), (test_path("/media/a.txt"), Some(5)));
}

#[test]
fn a_viewer_opens_with_a_file_that_is_gone_and_hears_so() {
    let test = setup_viewer(TestCore::new(FixedAccessPolicy::allow()));
    assert_eq!(test.view("/media/gone.txt"), Ok(()));
    let (_, call) = test.calls.all().pop().unwrap();
    let PluginGuestCall::RunScreen(screen) = call else {
        panic!("no screen was run");
    };
    let problem = screen.file.unwrap().unwrap_err();
    assert_eq!(problem.code, DomainErrorCode::NotFound);
}

#[test]
fn a_viewer_starts_no_plugin_for_a_file_that_may_not_be_shown() {
    let secret = FixedAccessPolicy::allow_but(AccessAction::Read, test_path("/media/a.txt"));
    let test = setup_viewer(TestCore::new(secret));
    test.core.media.seed_file("/a.txt", "hello");
    let refused = [
        ("/media/a.txt", DomainErrorCode::PermissionDenied),
        ("/media", DomainErrorCode::ValidationError),
    ];
    for (file, code) in refused {
        assert_eq!(test.view(file), Err(code), "{file}");
    }
    assert_eq!(test.calls.all().len(), 0);
}

#[test]
fn only_a_viewer_opens_with_a_file_and_it_always_does() {
    let viewer = setup_viewer(TestCore::new(FixedAccessPolicy::allow()));
    let without = viewer.open("one", SCREEN.1);
    assert_eq!(code(&without), Some(DomainErrorCode::ValidationError));
    let other = setup();
    other.core.media.seed_file("/a.txt", "hello");
    assert_eq!(
        other.view("/media/a.txt"),
        Err(DomainErrorCode::ValidationError)
    );
}

#[test]
fn a_page_says_whether_its_screen_is_seen() {
    let test = setup();
    test.open("one", SCREEN.1).unwrap();
    let link = test.link();
    let sight = || link.sight();
    assert_eq!(sight(), Sight::Unsaid);
    test.see(None, false);
    assert_eq!(sight(), Sight::Unsaid);
    test.see(Some(true), false);
    assert_eq!(sight(), Sight::Seen);
    test.see(None, false);
    assert_eq!(sight(), Sight::Seen);
    let mut change = pin!(link.sight_other_than(Sight::Seen));
    assert_eq!(test.run(poll_immediate(change.as_mut())), None);
    test.see(Some(false), false);
    assert_eq!(test.run(poll_immediate(change)), Some(Sight::Hidden));
    test.see(Some(true), false);
    // The page goes away, whatever it says of the screen.
    test.see(Some(true), true);
    assert_eq!(sight(), Sight::Hidden);
}
