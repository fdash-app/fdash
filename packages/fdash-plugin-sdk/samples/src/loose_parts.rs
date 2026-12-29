//! Parts right where they are needed: controls and texts in a row, a picture and a menu in a line, and a filter that may have no choice yet.
use fdash_plugin_sdk::screen::{Area, Cx, ImageSize, Picture, Result, Screen, Show, State};

pub struct LooseParts {
    name: State<String>,
    topic: State<String>,
    topics: Vec<(String, &'static str)>,
    said: &'static str,
}

impl LooseParts {
    fn look(&mut self) {
        let topics = [("all", "All"), ("space", "Space"), ("sea", "The sea")];
        self.topics = topics.map(|(key, label)| (key.into(), label)).into();
        self.said = "2 topics";
    }

    fn forget(&mut self) {
        self.topics.clear();
        self.said = "Forgotten";
    }
}

impl Screen for LooseParts {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            name: State::new(String::new()),
            topic: State::new("all".into()),
            topics: vec![],
            said: "Nothing looked for yet",
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.row(|row| {
            row.column(|ui| {
                ui.text_field("Name").bind(&self.name);
            })
            .at_least(10.2);
            row.checkbox("Only new ones")
                .value(false)
                .on_change(|_, _| ());
            row.button("Look for topics").on_press(Self::look);
        });
        ui.filter("Topic", self.topics.clone()).bind(&self.topic);
        ui.line(|line| {
            let logo = Picture::assets("logo.svg", "logo-dark.svg");
            line.image(logo, "").size(ImageSize::Line);
            line.text(self.said);
            line.spacer();
            line.menu(Self::menu(|menu| {
                menu.button("Forget them").on_press(Self::forget);
                menu.link("What a topic is", "https://example.org/topics")
                    .show(Show::Never);
            }));
        });
    }
}
