//! Shortcuts by name: at a button, at a check box, and one that shows a field and puts the focus into it.
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen, Shortcuts, State, Work};

pub struct Pages {
    is_finding: bool,
    wanted: State<String>,
    is_wrapped: State<bool>,
    place: u32,
}

impl Screen for Pages {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            is_finding: false,
            wanted: State::default(),
            is_wrapped: State::default(),
            place: 1,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        if self.is_finding {
            ui.key("find").text_field("Find").bind(&self.wanted);
        }
        ui.toolbar(|bar| {
            bar.button("Next")
                .on_press(|this| this.place += 1)
                .shortcut("next")
                .disabled(self.place >= 3);
            bar.button("Back")
                .on_press(|this| this.place -= 1)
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
        let wrapped = if self.is_wrapped.get() {
            "wrapped"
        } else {
            "not wrapped"
        };
        ui.text(format!("Page {} of 3, {wrapped}", self.place));
    }

    fn shortcuts(&self, keys: &mut Shortcuts<Self>) {
        keys.on("find", Self::find);
    }
}

impl Pages {
    fn find(&mut self) -> Work<Self> {
        self.is_finding = true;
        Self::focus("find")
    }
}
