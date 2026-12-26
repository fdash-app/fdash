//! The app drawn as text after the same keys a user presses: what no drawing may have to add on its own.

#[path = "../../app-model/tests/support/core.rs"]
mod core;

use core::Desk;

fn drawn(desk: &Desk) -> String {
    fdash_text_ui::draw(&desk.app, desk.now, 79, 4)
}

#[test]
fn two_panels_and_the_keys_that_work() {
    let mut desk = Desk::new(None);
    desk.keys(&["Down", "Enter"]);
    assert_eq!(
        drawn(&desk),
        "\
[media]                                │[Roots]
/ media                                │/
  ..                                   │> media/
> music/                               │  work/
  song.mp3                        10 B │
                                       │
2 items                                │2 items
F2 Rename  F5 Copy  F6 Move  F7 New folder  F8 Delete
"
    );
}

#[test]
fn a_marked_entry_and_the_question_of_a_copy() {
    let mut desk = Desk::new(None);
    desk.keys(&["Down", "Enter", "Insert", "F5"]);
    assert_eq!(
        drawn(&desk),
        "\
[media]                                │[Roots]
/ media                                │/
  ..                                   │> media/
 *music/                               │  work/
> song.mp3                        10 B │
                                       │
1 of 2 selected, 0 B                   │2 items
F2 Rename  F3 View  F5 Copy  F6 Move  F7 New folder  F8 Delete
== Copy
Copy 1 item to the target folder?
- music
  Target folder: _
  If a name exists: Ask me
 [Cancel] >[Copy]
"
    );
}
