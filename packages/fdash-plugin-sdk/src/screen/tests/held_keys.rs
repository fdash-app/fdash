//! A key that the user holds down counts once, and again only where the screen says so.
use crate::screen::testing::{Opened, Options, open_screen};
use crate::screen::{Area, Cx, Result, Screen, Shortcuts};

/// Counts what each of its shortcuts did.
#[derive(Default)]
struct Counting {
    next: u32,
    mark: u32,
    step: u32,
    save: u32,
}

impl Screen for Counting {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self::default())
    }

    fn view(&self, ui: &mut Area<Self>) {
        let Self {
            next,
            mark,
            step,
            save,
        } = self;
        ui.text(format!("{next} {mark} {step} {save}"));
        let next = ui.button("Next").on_press(|this| this.next += 1);
        next.repeats().shortcut("next").disabled(self.next == 3);
        let mark = ui.button("Mark").on_press(|this| this.mark += 1);
        mark.shortcut("mark");
    }

    fn shortcuts(&self, keys: &mut Shortcuts<Self>) {
        keys.on("step", |this| this.step += 1).repeats();
        keys.on("save", |this| this.save += 1);
    }
}

fn counts(screen: &Opened<Counting>) -> String {
    screen.texts()[0].clone()
}

#[test]
fn a_held_key_counts_again_only_where_the_screen_says_so() {
    let mut screen = open_screen::<Counting>(Options::default());
    for name in ["mark", "step", "save"] {
        screen.hold_shortcut(name, 2);
    }
    assert_eq!(counts(&screen), "0 1 3 1");
}

#[test]
fn a_held_key_ends_where_its_button_is_disabled() {
    let mut screen = open_screen::<Counting>(Options::default());
    screen.hold_shortcut("next", 9);
    assert_eq!(counts(&screen), "3 0 0 0");
}
