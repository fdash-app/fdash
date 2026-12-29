//! Shortcuts by name: at a button, at a check box, at a link, and at a field, a select or a filter, whose keys put the focus into it.
//! While the field is not there, the handler of the same name shows it first.
//! In the field Enter goes on and Shift+Enter, which the manifest gives to `previous`, goes back, also while they are held.
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen, Shortcuts, State, Work};

pub struct Pages {
    is_finding: bool,
    wanted: State<String>,
    is_wrapped: State<bool>,
    order: State<String>,
    kind: State<String>,
    place: u32,
}

impl Screen for Pages {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            is_finding: false,
            wanted: State::default(),
            is_wrapped: State::default(),
            order: State::new("name".into()),
            kind: State::new("all".into()),
            place: 1,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title("Shortcuts"));
        if self.is_finding {
            ui.key("find")
                .text_field("Find")
                .bind(&self.wanted)
                .shortcut("find")
                .on_submit(Self::next)
                .repeats();
        }
        ui.bar(|bar| {
            bar.button("Next")
                .on_press(Self::next)
                .shortcut("next")
                .disabled(self.place >= 3);
            bar.button("Back")
                .on_press(Self::back)
                .shortcut("undo")
                .disabled(self.place <= 1);
            bar.button("Forget")
                .on_press(|this| {
                    this.place = 1;
                    this.wanted.set(String::new());
                })
                .shortcut("forget")
                .confirm("Forget everything?");
            bar.checkbox("Wrap").bind(&self.is_wrapped).shortcut("wrap");
        });
        ui.bar(|bar| {
            bar.select("Order", [("name", "By name"), ("size", "By size")])
                .bind(&self.order)
                .shortcut("order");
            bar.filter("Kind", [("all", "All"), ("new", "New")])
                .bind(&self.kind)
                .shortcut("kind");
            bar.link("Help", "https://example.org/help")
                .shortcut("help");
        });
        let wrapped = if self.is_wrapped.get() {
            "wrapped"
        } else {
            "not wrapped"
        };
        ui.text(format!("Page {} of 3, {wrapped}", self.place));
    }

    fn shortcuts(&self, keys: &mut Shortcuts<Self>) {
        keys.on("find", Self::find);
        keys.on("previous", Self::back).repeats();
    }
}

impl Pages {
    fn next(&mut self) {
        self.place = (self.place + 1).min(3);
    }

    fn back(&mut self) {
        self.place = (self.place - 1).max(1);
    }

    fn find(&mut self) -> Work<Self> {
        self.is_finding = true;
        Self::focus("find")
    }
}
