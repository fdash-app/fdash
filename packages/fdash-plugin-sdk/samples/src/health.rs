//! What things mean: a tone wherever one may stand, what counts more than the rest, and what is read out when it changes.
use fdash_plugin_sdk::screen::{Area, Card, Cell, Cx, Fact, Result, Screen, State, Tone};

struct Disk {
    id: &'static str,
    name: &'static str,
    free: &'static str,
    tone: Tone,
    said: &'static str,
}

const fn disk([id, name, free, said]: [&'static str; 4], tone: Tone) -> Disk {
    Disk {
        id,
        name,
        free,
        tone,
        said,
    }
}

const DISKS: [Disk; 5] = [
    disk(["archive", "Archive", "0 GB", "Full"], Tone::Error),
    disk(["films", "Films", "12 GB", "Nearly full"], Tone::Warning),
    disk(["photos", "Photos", "870 GB", "In order"], Tone::Success),
    disk(["music", "Music", "400 GB", "New here"], Tone::Info),
    disk(["old", "Old", "1 GB", "Not in use"], Tone::Quiet),
];

pub struct Health {
    disks: [Disk; 5],
    is_locked: State<bool>,
    current: String,
    checks: u32,
}

impl Screen for Health {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            disks: DISKS,
            is_locked: State::new(true),
            current: "archive".into(),
            checks: 0,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title("Two disks need you").tone(Tone::Warning));
        let (said, tone) = match self.is_locked.get() {
            true => ("Read only", Tone::Warning),
            false => ("Open for changes", Tone::Success),
        };
        ui.bar(|bar| {
            bar.text(said);
            bar.spacer();
            bar.checkbox("Locked").bind(&self.is_locked);
        })
        .label("Lock")
        .tone(tone);
        ui.text("Archive takes no more files.")
            .tone(Tone::Error)
            .strong();
        ui.text("Checked at noon.").tone(Tone::Quiet);
        ui.table("Disks", &self.disks, |disk| disk.id)
            .columns(|columns| {
                columns
                    .column("Disk", |disk| {
                        let name = Cell::new(disk.name);
                        match disk.tone {
                            Tone::Error => name.strong(),
                            _ => name,
                        }
                    })
                    .wide();
                columns.column("Free", |disk| disk.free).fit();
                columns.column("State", |disk| Cell::new(disk.said).tone(disk.tone));
            });
        let cards = self.disks.iter().map(|disk| {
            Card::new(disk.id, disk.name)
                .badge(disk.said)
                .badge_tone(disk.tone)
                .selected(disk.id == self.current)
        });
        ui.cards("Which one to look at", cards)
            .on_open(|this, id| this.current = id);
        if let Some(disk) = self.disks.iter().find(|disk| disk.id == self.current) {
            ui.section(disk.name, |ui| {
                ui.facts([
                    Fact::new("Free", disk.free).tone(disk.tone),
                    Fact::new("Files", "Checked"),
                ]);
            })
            .tone(disk.tone);
        }
        ui.line(|line| {
            line.text(format!("{} checks", self.checks)).announce();
            line.spacer();
            line.button("Check again").on_press(|this| this.checks += 1);
        })
        .tone(Tone::Info);
    }
}
