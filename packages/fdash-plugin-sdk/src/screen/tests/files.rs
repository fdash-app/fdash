//! The files that a screen opens, listens to and closes.
use crate::screen::testing::{Opened, Options, file, open_screen};
use crate::screen::{Area, Cx, FilePath, OpenScreenFile, Result, Screen, Work};
use crate::types::ErrorCode;
use crate::{TextEncoding, open_text};

fn log_file() -> FilePath {
    file("media", ["log.txt"]).path
}

struct Log<const LISTENS: bool> {
    file: OpenScreenFile,
    text: String,
    heard: u32,
}

impl<const LISTENS: bool> Screen for Log<LISTENS> {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let file = cx.open_file(&log_file()).await?;
        if LISTENS {
            file.on_change(&cx, |this| {
                this.heard += 1;
                match this.file.problem() {
                    None => this.read(),
                    Some(_) => Self::work(async |_| Ok(())),
                }
            })?;
        }
        Ok(Self {
            file,
            text: String::new(),
            heard: 0,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        let code = match self.file.problem().map(|problem| problem.code) {
            Some(ErrorCode::NotFound) => "it is gone",
            Some(_) => "another problem",
            None => &self.text,
        };
        let (size, at) = (self.file.size(), self.file.modified_at());
        let (size, at) = (size.unwrap_or_default(), at.unwrap_or_default());
        ui.text(format!(
            "{size} bytes at {at}, heard {}: {code}",
            self.heard
        ));
        ui.button("Read").on_press(Self::read);
        ui.button("Stream").on_press(Self::stream);
        ui.button("Lines").on_press(Self::lines);
        ui.button("Close").on_press(|this| this.file.close());
        ui.button("Close in the middle").on_press(Self::close);
    }
}

impl<const LISTENS: bool> Log<LISTENS> {
    fn read(&mut self) -> Work<Self> {
        let file = self.file.clone();
        Self::work(async move |cx| {
            let bytes = file.read(0, 100).await?;
            cx.update(|this| this.text = String::from_utf8_lossy(&bytes).into_owned());
            Ok(())
        })
    }

    /// From the second byte, with the size of each piece.
    fn stream(&mut self) -> Work<Self> {
        let file = self.file.clone();
        Self::work(async move |cx| {
            let mut stream = file.stream(1, None).await?;
            let mut sizes = vec![];
            while let Some(piece) = stream.next().await? {
                sizes.push(piece.len());
            }
            cx.update(|this| this.text = format!("{sizes:?}"));
            Ok(())
        })
    }

    fn lines(&mut self) -> Work<Self> {
        let text = open_text(&self.file);
        Self::work(async move |cx| {
            let mut lines = text.lines();
            let mut all = vec![];
            while let Some(line) = lines.next().await? {
                all.push(format!("{} {}", line.number, line.text));
            }
            let is_utf16 = text.encoding() == Some(TextEncoding::Utf16le);
            cx.update(|this| this.text = format!("{} utf16={is_utf16}", all.join(", ")));
            Ok(())
        })
    }

    fn close(&mut self) -> Work<Self> {
        let file = self.file.clone();
        Self::work(async move |_| {
            let mut stream = file.stream(0, None).await?;
            file.close();
            stream.next().await.map(drop)?;
            Ok(())
        })
    }
}

fn opened<const LISTENS: bool>() -> Opened<Log<LISTENS>> {
    open_screen(Options::default().content(&log_file(), "one"))
}

#[track_caller]
fn says<const LISTENS: bool>(screen: &Opened<Log<LISTENS>>, said: &str) {
    assert_eq!(screen.texts()[0], said);
}

#[test]
fn they_are_read_and_a_listener_hears_each_change() {
    let mut screen = opened::<true>();
    // What `open_file` has told is no change.
    says(&screen, "3 bytes at 0, heard 0: ");
    screen.press("Read");
    says(&screen, "3 bytes at 0, heard 0: one");
    screen.change_file(&log_file(), "one two");
    says(&screen, "7 bytes at 1, heard 1: one two");
    screen.change_file(&file("media", ["other.txt"]).path, "x");
    says(&screen, "7 bytes at 1, heard 1: one two");
    screen.remove_file(&log_file());
    says(&screen, "7 bytes at 1, heard 2: it is gone");
    screen.change_file(&log_file(), "back");
    says(&screen, "4 bytes at 2, heard 3: back");
    assert_eq!(screen.log(), Vec::<String>::new());
}

#[test]
fn they_are_read_as_they_are_also_when_nobody_listens() {
    let mut screen = opened::<false>();
    screen.change_file(&log_file(), "one two");
    says(&screen, "3 bytes at 0, heard 0: ");
    screen.press("Read");
    says(&screen, "3 bytes at 0, heard 0: one two");
}

#[test]
fn a_large_one_comes_in_pieces() {
    let mut screen = opened::<false>();
    screen.change_file(&log_file(), vec![b'x'; (1 << 20) + 11]);
    screen.press("Stream");
    says(&screen, "3 bytes at 0, heard 0: [1048576, 10]");
}

#[test]
fn they_give_their_text_line_by_line_while_they_are_open() {
    let mut screen = opened::<false>();
    screen.press("Lines");
    says(&screen, "3 bytes at 0, heard 0: 1 one utf16=false");
    screen.change_file(&log_file(), b"\xff\xfea\0\n\0\xe1\0".to_vec());
    screen.press("Lines");
    says(&screen, "3 bytes at 0, heard 0: 1 a, 2 á utf16=true");
    let error =
        |screen: &Opened<Log<false>>| screen.element("button", "Lines")["error"].to_string();
    screen.change_file(&log_file(), b"caf\xe9".to_vec());
    screen.press("Lines");
    assert!(error(&screen).contains("test harness"));
    screen.press("Close");
    screen.press("Lines");
    assert!(error(&screen).contains("The file is closed"));
}

#[test]
fn they_say_nothing_and_read_nothing_once_they_are_closed() {
    let mut screen = opened::<true>();
    screen.press("Close");
    screen.change_file(&log_file(), "one two");
    says(&screen, "3 bytes at 0, heard 0: ");
    screen.press("Read");
    assert_eq!(
        screen.element("button", "Read")["error"],
        "The file is closed"
    );
}

#[test]
fn closing_one_ends_a_stream_of_it() {
    let mut screen = opened::<true>();
    screen.press("Close in the middle");
    let button = screen.element("button", "Close in the middle");
    assert_eq!(button["error"], "The file is closed");
}

#[test]
#[should_panic(expected = "'log.txt' does not exist")]
fn they_do_not_open_when_they_are_not_there() {
    open_screen::<Log<true>>(Options::default());
}

struct Many {
    files: Vec<OpenScreenFile>,
    heard: u32,
}

fn numbered(number: usize) -> FilePath {
    file("media", [number.to_string().as_str()]).path
}

fn hear(this: &mut Many) {
    this.heard += 1;
}

impl Screen for Many {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let mut files = vec![];
        for number in 0..33 {
            files.push(cx.open_file(&numbered(number)).await?);
        }
        for file in &files[..32] {
            file.on_change(&cx, hear)?;
        }
        // Another listener of a file that is watched takes no place.
        cx.open_file(&numbered(1)).await?.on_change(&cx, |_| {})?;
        Ok(Self { files, heard: 0 })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.text(format!("heard {}", self.heard));
        ui.button("One more").on_press(|this| {
            let file = this.files[32].clone();
            Self::work(async move |cx| file.on_change(&cx, hear))
        });
        ui.button("One less").on_press(|this| this.files[0].close());
    }
}

#[test]
fn they_are_watched_up_to_a_limit() {
    let files = (0..33).fold(Options::default(), |options, number| {
        options.content(&numbered(number), "x")
    });
    let mut screen = open_screen::<Many>(files);
    screen.press("One more");
    let most = "A screen watches at most 32 files at once";
    assert_eq!(screen.element("button", "One more")["error"], most);
    screen.press("One less");
    screen.press("One more");
    screen.change_file(&numbered(32), "xx");
    screen.change_file(&numbered(0), "xx");
    assert_eq!(screen.texts()[0], "heard 1");
}

/// As much of a PNG as says how large it is.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend(width.to_be_bytes());
    png.extend(height.to_be_bytes());
    png
}

#[test]
fn the_sample_shows_the_size_of_a_picture_as_it_is_now() {
    use super::samples::picture_size::PictureSize;

    const TITLE: &str = "Size of a picture";
    let picture = file("media", ["log.txt"]);
    let options = Options::default()
        .content(&picture.path, png(640, 480))
        .files([picture]);
    let mut screen = open_screen::<PictureSize>(options);
    assert_eq!(screen.texts(), [TITLE, "640 x 480"]);
    screen.change_file(&log_file(), png(70_000, 2));
    assert_eq!(screen.texts(), [TITLE, "70000 x 2"]);
    screen.change_file(&log_file(), "x".repeat(24));
    assert_eq!(screen.texts(), [TITLE, "Not a PNG"]);
    screen.change_file(&log_file(), &png(1, 1)[..20]);
    assert_eq!(screen.texts(), [TITLE, "Not a PNG"]);
    screen.remove_file(&log_file());
    assert_eq!(screen.texts(), [TITLE, "'log.txt' does not exist"]);
    let screen = open_screen::<PictureSize>(Options::default());
    assert_eq!(screen.texts(), [TITLE, "Choose a file first."]);
}
