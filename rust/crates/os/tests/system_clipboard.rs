//! `fdash_os::clipboard` on the clipboard of Windows itself, with Windows PowerShell as the other program.
//!
//! A test must never open the clipboard of who runs it, so these run in CI alone: they need
//! `FDASH_TEST_SYSTEM_CLIPBOARD=1`, which only the workflow sets, and `GITHUB_ACTIONS=true` together (ADR-0063).

#![cfg(windows)]
#![expect(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    reason = "the test reads its switch, makes real files and starts another program"
)]

#[path = "system_clipboard/offer.rs"]
mod offer;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdash_os::clipboard::{
    ClipboardFiles, ClipboardLimits, Units, clear_clipboard, read_clipboard, write_clipboard,
};
use tempfile::TempDir;

const LIMITS: ClipboardLimits = ClipboardLimits {
    paths: 100,
    record: 1000,
};

fn allowed(switch: Option<&str>, actions: Option<&str>) -> bool {
    switch == Some("1") && actions == Some("true")
}

#[test]
fn the_clipboard_is_opened_in_ci_alone() {
    assert!(allowed(Some("1"), Some("true")));
    for (switch, actions) in [
        (None, None),
        (Some("1"), None),
        (None, Some("true")),
        (Some(""), Some("true")),
        (Some("1"), Some("false")),
    ] {
        assert!(!allowed(switch, actions), "{switch:?} {actions:?}");
    }
}

fn units(text: &str) -> Units {
    text.encode_utf16().collect()
}

fn units_of(path: &Path) -> Units {
    units(path.to_str().unwrap())
}

/// Files with names outside ASCII below `.test-tmp/` of the repository.
fn files() -> (TempDir, Vec<PathBuf>) {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.test-tmp");
    std::fs::create_dir_all(&base).unwrap();
    let dir = tempfile::Builder::new()
        .prefix("clipboard-")
        .tempdir_in(std::path::absolute(&base).unwrap())
        .unwrap();
    let paths: Vec<PathBuf> = ["plain.txt", "Žluťoučký kůň.txt", "日本 😀.bin"]
        .iter()
        .map(|name| dir.path().join(name))
        .collect();
    for path in &paths {
        std::fs::write(path, b"invented").unwrap();
    }
    (dir, paths)
}

/// Runs a script of Windows PowerShell 5.1; `paths` reach it as `$env:FDASH_PATHS`, one per line, never as its text.
fn powershell(script: &str, paths: &str) -> String {
    let script = format!(
        "$ErrorActionPreference = 'Stop'; [Console]::OutputEncoding = [Text.Encoding]::UTF8; {script}"
    );
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", &script])
        .env("FDASH_PATHS", paths)
        // What the PowerShell of the CI step leaves here keeps Windows PowerShell from its own modules.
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

fn read() -> ClipboardFiles {
    read_clipboard(LIMITS).unwrap()
}

fn write_and_read_back(paths: &[Units]) {
    let record = units("record: Žluťoučký 😀");
    for cut in [false, true] {
        write_clipboard(cut, &record, paths).unwrap();
        let held = read();
        assert_eq!(held.cut, cut);
        assert_eq!(held.paths, paths);
        assert_eq!(held.record.as_ref(), Some(&record));
    }
    write_clipboard(false, &record, &[]).unwrap();
    let held = read();
    assert!(held.paths.is_empty() && !held.cut);
    assert_eq!(held.record, Some(record));
}

fn clear_takes_the_state_that_was_read(paths: &[Units]) {
    write_clipboard(true, &units("first"), paths).unwrap();
    let old = read().token;
    write_clipboard(true, &units("second"), paths).unwrap();
    assert_eq!(clear_clipboard(old), Ok(false));
    let held = read();
    assert_eq!(held.record, Some(units("second")));
    assert_eq!(clear_clipboard(held.token), Ok(true));
    let empty = read();
    assert!(empty.paths.is_empty() && empty.record.is_none());
}

fn another_program_and_fdash_read_each_other(paths: &[PathBuf]) {
    let lines: Vec<&str> = paths.iter().map(|path| path.to_str().unwrap()).collect();
    let lines = lines.join("\n");
    powershell(
        r#"Set-Clipboard -LiteralPath ($env:FDASH_PATHS -split "`n")"#,
        &lines,
    );
    let held = read();
    let expected: Vec<Units> = paths.iter().map(|path| units_of(path)).collect();
    assert_eq!(held.paths, expected);
    assert!(!held.cut && held.record.is_none());

    write_clipboard(false, &units("fdash"), &expected).unwrap();
    let said = powershell(
        "Get-Clipboard -Format FileDropList | ForEach-Object { $_.FullName }",
        "",
    );
    assert_eq!(
        said.lines().collect::<Vec<_>>(),
        lines.lines().collect::<Vec<_>>()
    );
}

/// One test with every case in turn, as there is one clipboard.
#[test]
fn files_go_through_the_clipboard_of_windows() {
    let var = |name| std::env::var(name).ok();
    if !allowed(
        var("FDASH_TEST_SYSTEM_CLIPBOARD").as_deref(),
        var("GITHUB_ACTIONS").as_deref(),
    ) {
        // Written directly, so that the runner of the tests does not swallow it.
        writeln!(
            std::io::stderr(),
            "Left out: the clipboard of the system is tested in CI alone."
        )
        .unwrap();
        return;
    }
    let (_dir, paths) = files();
    let named: Vec<Units> = paths.iter().map(|path| units_of(path)).collect();
    write_and_read_back(&named);
    clear_takes_the_state_that_was_read(&named);
    another_program_and_fdash_read_each_other(&paths);
    offer::another_program_pastes_an_offer();
    let held = read();
    assert_eq!(clear_clipboard(held.token), Ok(true));
}
