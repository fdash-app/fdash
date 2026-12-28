//! Hears from fdash how the files are that a screen listens to.
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::shared::SharedCell;
use crate::bindings::host::fdash::plugin::files::FileChange;
use crate::log::LogLevel;
use crate::screen::error::{Error, Result};
use crate::screen::file::FilePath;
use crate::screen::limits::WATCHED_FILES;
use crate::screen::work::{AnyWork, Once};
use crate::types::{Entry, PathSegment, PluginError};

type OnChange = Rc<dyn Fn(&mut dyn Any) -> AnyWork>;

/// A file that a screen has open.
pub(crate) struct Open {
    pub path: FilePath,
    key: String,
    pub name: PathSegment,
    pub now: RefCell<FileState>,
    pub is_closed: Cell<bool>,
    /// A viewer went on to another file, so nobody has to hear why its reads ended.
    pub is_overtaken: Cell<bool>,
    listeners: RefCell<Vec<OnChange>>,
}

/// What the author sees of a file.
#[derive(Clone, Default)]
pub(crate) struct FileState {
    pub size: Option<u64>,
    pub modified_at: Option<i64>,
    pub problem: Option<PluginError>,
}

impl FileState {
    /// Whether the author sees the same.
    fn is_same(&self, other: &Self) -> bool {
        let code = |state: &Self| state.problem.as_ref().map(|problem| problem.code);
        self.size == other.size
            && self.modified_at == other.modified_at
            && code(self) == code(other)
    }

    /// How it is after `change`: one that cannot be read keeps its size and time.
    fn after(&self, change: &FileChange) -> Self {
        let entry = change.entry.as_ref();
        Self {
            size: entry.map_or(self.size, |entry| entry.size),
            modified_at: entry.map_or(self.modified_at, |entry| entry.mtime_ms),
            problem: change.problem.clone(),
        }
    }
}

impl Open {
    pub fn new(files: &mut OpenFiles, path: &FilePath, entry: &Entry) -> Rc<Self> {
        let state = FileState {
            size: entry.size,
            modified_at: entry.mtime_ms,
            problem: None,
        };
        Self::known(files, path, entry.name.clone(), state)
    }

    /// Of which fdash told already how it is.
    pub fn known(
        files: &mut OpenFiles,
        path: &FilePath,
        name: PathSegment,
        state: FileState,
    ) -> Rc<Self> {
        let open = Rc::new(Self {
            path: path.clone(),
            key: path.key(),
            name,
            now: RefCell::new(state),
            is_closed: Cell::new(false),
            is_overtaken: Cell::new(false),
            listeners: RefCell::default(),
        });
        files.all.retain(|one| one.strong_count() > 0);
        files.all.push(Rc::downgrade(&open));
        open
    }
}

/// A file that fdash is asked about.
struct Asked {
    key: String,
    /// The question since which it was asked about without a break.
    since: u64,
    /// What fdash told last since then.
    told: Option<FileState>,
}

/// The files with a listener, at most 32, and all others that are open: few enough for lists.
#[derive(Default)]
pub(crate) struct OpenFiles {
    /// In the order in which they were opened. One that the author keeps nowhere needs no news.
    all: Vec<Weak<Open>>,
    /// Those with a listener.
    open: Vec<Rc<Open>>,
    asked: Vec<Asked>,
    /// The files that fdash has to tell again, as somebody opened one as it is not told.
    anew: Vec<String>,
    /// The number of the last question.
    round: u64,
    /// The next question is on its way.
    is_asked: bool,
}

impl OpenFiles {
    /// Each file once.
    fn watched(&self) -> Vec<&Rc<Open>> {
        let mut watched: Vec<&Rc<Open>> = vec![];
        for open in &self.open {
            if !watched.iter().any(|known| known.key == open.key) {
                watched.push(open);
            }
        }
        watched
    }

    fn asked(&mut self, key: &str) -> Option<&mut Asked> {
        self.asked.iter_mut().find(|asked| asked.key == key)
    }

    /// The next question asks for all of them.
    fn ask(&mut self, round: u64) -> Vec<FilePath> {
        let watched: Vec<_> = self.watched().into_iter().cloned().collect();
        // fdash forgets them too, and tells how they are when they are watched again.
        self.asked
            .retain(|asked| watched.iter().any(|open| open.key == asked.key));
        for open in &watched {
            if self.asked(&open.key).is_none() {
                self.asked.push(Asked {
                    key: open.key.clone(),
                    since: round,
                    told: None,
                });
            }
        }
        watched.iter().map(|open| open.path.clone()).collect()
    }

    /// Answers what the listeners have to hear.
    fn changed(&mut self, change: &FileChange, round: u64) -> Vec<Once> {
        let key = FilePath(change.path.clone()).key();
        let known = self.asked(&key).filter(|asked| asked.since <= round);
        let told = known.as_ref().and_then(|asked| asked.told.clone());
        if let Some(known) = known {
            known.told = Some(told.clone().unwrap_or_default().after(change));
        }
        // Told anew though it looks the same: another file took its place.
        let is_replaced = told.is_some_and(|told| told.is_same(&told.after(change)));
        let mut news: Vec<Once> = vec![];
        // Also one without a listener: the author sees the same of every file they opened there.
        let all = self.all.iter().filter_map(Weak::upgrade);
        for open in all.filter(|open| open.key == key && !open.is_closed.get()) {
            let now = open.now.borrow().after(change);
            let was = open.now.replace(now);
            if was.is_same(&open.now.borrow()) && !is_replaced {
                continue;
            }
            for listener in open.listeners.borrow().iter() {
                let (open, listener) = (Rc::clone(&open), Rc::clone(listener));
                news.push(Box::new(move |state| match open.is_closed.get() {
                    true => AnyWork::Nothing,
                    false => listener(state),
                }));
            }
        }
        news
    }
}

/// Calls `listener` whenever something about the file changes.
pub(crate) fn listen(shared: &SharedCell, open: &Rc<Open>, listener: OnChange) -> Result {
    {
        let files = &mut shared.borrow_mut().open_files;
        let watched = files.watched();
        if watched.len() >= WATCHED_FILES && watched.iter().all(|known| known.key != open.key) {
            let most = format!("A screen watches at most {WATCHED_FILES} files at once");
            return Err(Error::new(most));
        }
        let told = files.asked(&open.key).and_then(|asked| asked.told.as_ref());
        // fdash is silent while the file is as it told last, whichever of the two is the newer one.
        if told.is_some_and(|told| !told.is_same(&open.now.borrow())) {
            files.anew.push(open.key.clone());
        }
        if !files.open.iter().any(|known| Rc::ptr_eq(known, open)) {
            files.open.push(Rc::clone(open));
        }
        open.listeners.borrow_mut().push(listener);
    }
    watch(shared);
    Ok(())
}

pub(crate) fn stop_listening(shared: &SharedCell, open: &Rc<Open>) {
    let listened = {
        let open_files = &mut shared.borrow_mut().open_files.open;
        let place = open_files.iter().position(|known| Rc::ptr_eq(known, open));
        place.map(|place| open_files.remove(place))
    };
    if listened.is_some() {
        // A listener may hold the file itself.
        drop(open.listeners.take());
        watch(shared);
    }
}

/// The screen goes.
pub(super) fn end_files(shared: &SharedCell) {
    let (files, _begun, _news) = {
        let mut shared = shared.borrow_mut();
        let begun = std::mem::take(&mut shared.begun);
        let files = std::mem::take(&mut shared.open_files);
        shared.viewer.end();
        (files, begun, std::mem::take(&mut shared.news))
    };
    for open in files.open {
        open.is_closed.set(true);
        drop(open.listeners.take());
    }
}

/// Closes a file, as the viewer went on to another.
pub(super) fn overtake(shared: &SharedCell, open: &Rc<Open>) {
    // One that the author closed says so.
    open.is_overtaken.set(!open.is_closed.get());
    open.is_closed.set(true);
    stop_listening(shared, open);
}

/// Asks anew once everything of this moment is opened and closed.
fn watch(shared: &SharedCell) {
    if std::mem::replace(&mut shared.borrow_mut().open_files.is_asked, true) {
        return;
    }
    let later = Rc::clone(shared);
    shared.borrow_mut().begun.push(Box::pin(async move {
        later.borrow_mut().open_files.is_asked = false;
        forget(&later);
        let round = next_round(&later);
        ask(&later, round);
    }));
}

fn next_round(shared: &SharedCell) -> u64 {
    let files = &mut shared.borrow_mut().open_files;
    files.round += 1;
    files.round
}

/// Asks without the files that are to be told again; the question after it brings them back.
fn forget(shared: &SharedCell) {
    let anew = std::mem::take(&mut shared.borrow_mut().open_files.anew);
    if anew.is_empty() {
        return;
    }
    let round = next_round(shared);
    let others = {
        let files = &mut shared.borrow_mut().open_files;
        files.asked.retain(|asked| !anew.contains(&asked.key));
        let others = files.watched().into_iter();
        let others = others.filter(|open| !anew.contains(&open.key));
        others.map(|open| open.path.clone()).collect()
    };
    let asking = Rc::clone(shared);
    shared.borrow_mut().begun.push(Box::pin(async move {
        // What is wrong with it is wrong with the next one too, which says it.
        let _ = take(&asking, others, round).await;
    }));
}

/// One question; the next one follows when the listeners have heard the answer.
fn ask(shared: &SharedCell, round: u64) {
    let asking = Rc::clone(shared);
    shared.borrow_mut().begun.push(Box::pin(async move {
        let paths = {
            let files = &mut asking.borrow_mut().open_files;
            if files.round != round {
                return;
            }
            files.ask(round)
        };
        let is_last = paths.is_empty();
        match take(&asking, paths, round).await {
            Ok(()) if is_last => {}
            Ok(()) => ask(&asking, round),
            Err(error) => {
                let host = asking.borrow().host.clone();
                let problem = format!("The open files are not watched any more: {error}");
                host.log(LogLevel::Error, &problem);
            }
        }
    }));
}

/// What an ended question still answers is news too: fdash does not say it again.
async fn take(shared: &SharedCell, paths: Vec<FilePath>, round: u64) -> Result {
    let host = shared.borrow().host.clone();
    let changes = host
        .changes(paths.into_iter().map(Into::into).collect())
        .await?;
    let mut shared = shared.borrow_mut();
    for change in &changes {
        let news = shared.open_files.changed(change, round);
        shared.news.extend(news);
        shared.redraw_soon();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::task::{Context, Waker};

    use serde_json::json;

    use super::*;
    use crate::screen::open_file::OpenScreenFile;
    use crate::screen::session::Shared;
    use crate::screen::testing::file;
    use crate::screen::testing::host::{TestHost, turn};
    use crate::screen::work::LocalFuture;
    use crate::types::ErrorCode;

    /// The files as a session goes on with them.
    struct Going {
        host: TestHost,
        shared: SharedCell,
        beside: Vec<LocalFuture<()>>,
    }

    impl Going {
        fn new(random: u32) -> Self {
            let host = TestHost::default();
            host.0.borrow_mut().random = random;
            Self {
                shared: Shared::new(host.clone().into(), &json!({})),
                host,
                beside: vec![],
            }
        }

        fn write(&self, name: &str, size: Option<usize>) {
            let bytes = size.map(|size| vec![0; size]);
            self.host.0.borrow_mut().files.write(&path(name), bytes);
        }

        fn turns(&mut self, turns: usize) {
            for _ in 0..turns {
                let mut at = 0;
                loop {
                    self.beside.append(&mut self.shared.borrow_mut().begun);
                    let Some(one) = self.beside.get_mut(at) else {
                        break;
                    };
                    let waker = &mut Context::from_waker(Waker::noop());
                    match one.as_mut().poll(waker).is_ready() {
                        true => drop(self.beside.remove(at)),
                        false => at += 1,
                    }
                    let news = std::mem::take(&mut self.shared.borrow_mut().news);
                    for listener in news {
                        assert!(listener(&mut ()).is_nothing());
                    }
                }
            }
        }
    }

    fn path(name: &str) -> FilePath {
        file("test", [name]).path
    }

    type Seen = (Option<u64>, Option<i64>, Option<ErrorCode>);

    fn seen(file: &OpenScreenFile) -> Seen {
        let code = file.problem().map(|problem| problem.code);
        (file.size(), file.modified_at(), code)
    }

    /// Numbers that are the same in every run (xorshift).
    struct Numbers(u32);

    impl Numbers {
        fn below(&mut self, below: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            self.0 as usize % below
        }
    }

    struct Opened {
        file: OpenScreenFile,
        name: &'static str,
        last: RefCell<Seen>,
    }

    /// Opens a file and listens to it a while later, unless it was closed meanwhile.
    async fn open(
        shared: SharedCell,
        name: &'static str,
        wait: usize,
        opens: Rc<RefCell<Vec<Rc<Opened>>>>,
        seed: u32,
    ) {
        let Ok(file) = OpenScreenFile::at(&shared, &path(name)).await else {
            return;
        };
        let last = RefCell::new(seen(&file));
        let own = Rc::new(Opened { file, name, last });
        opens.borrow_mut().push(Rc::clone(&own));
        for _ in 0..wait {
            turn().await;
        }
        if own.file.open.is_closed.get() {
            return;
        }
        own.last.replace(seen(&own.file));
        let heard = Rc::clone(&own);
        let listener = move |_: &mut dyn Any| {
            let now = seen(&heard.file);
            assert_ne!(now, *heard.last.borrow(), "seed {seed}");
            heard.last.replace(now);
            AnyWork::Nothing
        };
        listen(&shared, &own.file.open, Rc::new(listener)).unwrap();
    }

    #[test]
    fn they_are_told_as_they_are_in_the_end_and_listeners_hear_only_what_is_new() {
        for seed in 1..=1000_u32 {
            let mut random = Numbers(seed.wrapping_mul(2_654_435_761));
            let mut going = Going::new(seed);
            for name in ["a", "b"] {
                going.write(name, Some(0));
            }
            let opens = Rc::new(RefCell::new(vec![]));
            for _ in 0..60 {
                let name = ["a", "b"][random.below(2)];
                match random.below(6) {
                    0 | 1 if random.below(4) == 0 => going.write(name, None),
                    0 | 1 => going.write(name, Some(random.below(5))),
                    2 => {
                        let (shared, wait) = (Rc::clone(&going.shared), random.below(9));
                        let opening = open(shared, name, wait, Rc::clone(&opens), seed);
                        going.beside.push(Box::pin(opening));
                    }
                    3 => {
                        let chosen = random.below(opens.borrow().len().max(1));
                        let chosen: Option<Rc<Opened>> = opens.borrow().get(chosen).cloned();
                        if let Some(chosen) = chosen {
                            chosen.file.close();
                        }
                    }
                    _ => going.turns(random.below(12)),
                }
            }
            going.turns(200);
            for own in opens.borrow().iter() {
                if own.file.open.is_closed.get() {
                    continue;
                }
                let now = seen(&own.file);
                match going.host.0.borrow().files.stat(&path(own.name).into()) {
                    Ok(entry) => assert_eq!(now, (entry.size, entry.mtime_ms, None), "seed {seed}"),
                    Err(problem) => assert_eq!(now.2, Some(problem.code), "seed {seed}"),
                }
                assert_eq!(*own.last.borrow(), now, "seed {seed}");
            }
            end_files(&going.shared);
            assert!(going.host.0.borrow().log.is_empty());
        }
    }

    #[test]
    fn another_file_with_the_same_size_and_time_is_told() {
        let mut going = Going::new(0);
        going.write("a", Some(1));
        let shared = Rc::clone(&going.shared);
        let heard = Rc::new(Cell::new(0));
        let hears = Rc::clone(&heard);
        going.beside.push(Box::pin(async move {
            let file = OpenScreenFile::at(&shared, &path("a")).await.unwrap();
            let listener = move |_: &mut dyn Any| {
                hears.set(hears.get() + 1);
                AnyWork::Nothing
            };
            listen(&shared, &file.open, Rc::new(listener)).unwrap();
        }));
        going.turns(20);
        assert_eq!(heard.get(), 0);
        going.host.0.borrow_mut().files.told.clear();
        going.turns(20);
        assert_eq!(heard.get(), 1);
        end_files(&going.shared);
    }

    #[test]
    fn a_second_one_without_a_listener_says_the_same_and_closing_one_ends_its_other_listeners() {
        let mut going = Going::new(0);
        going.write("a", Some(1));
        let shared = Rc::clone(&going.shared);
        let opened = Rc::new(RefCell::new(vec![]));
        let heard = Rc::new(Cell::new(0));
        let (opens, hears) = (Rc::clone(&opened), Rc::clone(&heard));
        going.beside.push(Box::pin(async move {
            for _ in 0..2 {
                let file = OpenScreenFile::at(&shared, &path("a")).await.unwrap();
                opens.borrow_mut().push(file);
            }
            let first = opens.borrow()[0].clone();
            for _ in 0..2 {
                let (own, hears) = (first.clone(), Rc::clone(&hears));
                let listener = move |_: &mut dyn Any| {
                    hears.set(hears.get() + 1);
                    own.close();
                    AnyWork::Nothing
                };
                listen(&shared, &first.open, Rc::new(listener)).unwrap();
            }
        }));
        going.turns(20);
        going.write("a", Some(5));
        going.turns(20);
        assert_eq!(opened.borrow()[1].size(), Some(5));
        assert_eq!(heard.get(), 1);
        end_files(&going.shared);
    }
}
