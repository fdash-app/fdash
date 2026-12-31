//! An offer on the clipboard of Windows, pasted by another process.

use std::io::Read as _;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use fdash_os::clipboard::{
    OfferSource, OfferedContent, OfferedItem, Offers, Unavailable, clear_clipboard, write_clipboard,
};

use super::{files, read, units};

const LARGE: u64 = 200 * 1024 * 1024;

/// Byte `at` of every offered file.
fn byte(at: u64) -> u8 {
    at.to_le_bytes()[0].wrapping_add(at.to_le_bytes()[2])
}

struct Generated;

struct Content {
    at: u64,
    end: u64,
    fails: bool,
}

impl OfferedContent for Content {
    fn read(&mut self, into: &mut [u8], _: &mut dyn FnMut()) -> Result<usize, Unavailable> {
        if self.fails && self.at > 0 {
            return Err(Unavailable);
        }
        let mut count = 0;
        for (slot, at) in into.iter_mut().zip(self.at..self.end) {
            *slot = byte(at);
            count += 1;
        }
        self.at += count as u64;
        Ok(count)
    }
}

impl OfferSource for Generated {
    fn list(&self, _: &mut dyn FnMut()) -> Result<Vec<OfferedItem>, Unavailable> {
        let item = |name: &str, folder, size| OfferedItem {
            name: units(name),
            folder,
            size,
            modified: Some(1_700_000_000_000),
        };
        Ok(vec![
            item("Žluťoučký kůň", true, None),
            item("Žluťoučký kůň\\large.bin", false, Some(LARGE)),
            item("small.bin", false, Some(5)),
            item("empty.bin", false, Some(0)),
            item("broken.bin", false, Some(100)),
        ])
    }

    fn open(&self, item: usize, from: u64) -> Result<Box<dyn OfferedContent>, Unavailable> {
        let end = match item {
            1 => LARGE,
            2 => 5,
            4 => 100,
            _ => return Err(Unavailable),
        };
        Ok(Box::new(Content {
            at: from,
            end: if item == 4 { 7 } else { end },
            fails: item == 4,
        }))
    }
}

fn holds_the_bytes(path: &Path, size: u64) {
    let mut file = std::fs::File::open(path).unwrap();
    let mut buffer = vec![0; 1 << 20];
    let mut at = 0;
    loop {
        let count = file.read(&mut buffer).unwrap();
        if count == 0 {
            break;
        }
        let right = buffer
            .iter()
            .take(count)
            .zip(at..)
            .all(|(got, at)| *got == byte(at));
        assert!(right, "{} differs near {at}", path.display());
        at += count as u64;
    }
    assert_eq!(at, size, "{}", path.display());
}

fn paste(into: &Path) -> String {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/system_clipboard/paste.cs.ps1");
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(script)
        .env("FDASH_PATHS", into)
        .env_remove("PSModulePath")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// The source is let go of when the serving thread ends, a moment after the clipboard is another's.
fn let_go(source: &Arc<Generated>) -> bool {
    for _ in 0..500 {
        if Arc::strong_count(source) == 1 {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    false
}

pub(super) fn another_program_pastes_an_offer() {
    let (dir, _) = files();
    let into = dir.path().join("pasted");
    std::fs::create_dir(&into).unwrap();
    let mut offers = Offers::default();
    let source = Arc::new(Generated);
    let offered = || Arc::clone(&source) as Arc<dyn OfferSource>;
    offers.offer(&units("first"), offered()).unwrap();
    let held = read();
    assert_eq!(held.record, Some(units("first")));
    assert!(held.paths.is_empty() && !held.cut);

    let said = paste(&into);
    let large = LARGE.to_string();
    assert_eq!(
        said.lines().collect::<Vec<_>>(),
        [
            format!("1 whole {large}").as_str(),
            "2 whole 5",
            "3 whole 0",
            "4 failed"
        ]
    );
    holds_the_bytes(&into.join("Žluťoučký kůň\\large.bin"), LARGE);
    holds_the_bytes(&into.join("small.bin"), 5);
    holds_the_bytes(&into.join("empty.bin"), 0);

    // Another copy lets the offer go.
    write_clipboard(false, &units("other"), &[]).unwrap();
    assert!(let_go(&source), "the offer is still held");

    // Emptied by its token like any other content.
    offers.offer(&units("second"), offered()).unwrap();
    assert_eq!(clear_clipboard(read().token), Ok(true));
    assert!(let_go(&source), "the offer is still held");

    // The end of the helper takes back what is still there.
    offers.offer(&units("third"), offered()).unwrap();
    offers.close();
    assert_eq!(read().record, None);
    assert!(let_go(&source), "the offer is still held");
}
