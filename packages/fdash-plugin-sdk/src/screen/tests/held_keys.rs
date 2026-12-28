//! A key that the user holds down counts once, and again only where the screen says so.
use crate::screen::testing::{Opened, Options, open_screen};
use crate::screen::{Area, Cx, Result, Screen, Shortcuts, State, Work};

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

/// Two fields with Enter; the first one repeats it. `slow` is at work for good.
#[derive(Default)]
struct Finding {
    wanted: State<String>,
    found: u32,
    named: u32,
    is_slow: bool,
}

impl Screen for Finding {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self::default())
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.text(format!("{} {}", self.found, self.named));
        ui.button("Slow").on_press(|this| this.is_slow = true);
        let find = ui.text_field("Find").bind(&self.wanted);
        // The options of a field are there after `on_submit`, too.
        find.on_submit(Self::find).repeats().on_change(|_, _| {});
        let name = ui.text_field("Name").bind(&self.wanted);
        name.on_submit(|this| this.named += 1);
    }
}

impl Finding {
    fn find(&mut self) -> Work<Self> {
        self.found += 1;
        if self.is_slow {
            return Self::work(async |_| std::future::pending().await);
        }
        Self::nothing()
    }
}

#[test]
fn a_held_enter_submits_again_only_where_the_field_says_so() {
    let mut screen = open_screen::<Finding>(Options::default());
    screen.hold_submit("Find", 2);
    screen.hold_submit("Name", 2);
    assert_eq!(screen.texts()[0], "3 1");
    // Nothing goes ahead of what is still at work.
    screen.press("Slow");
    screen.hold_submit("Find", 2);
    assert_eq!(screen.texts()[0], "4 1");
}
