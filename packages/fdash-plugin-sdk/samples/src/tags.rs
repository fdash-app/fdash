//! A table whose cells are edited, filled by a task of the plugin.
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen, State, Task, Work};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Serialize, Deserialize)]
struct Track {
    path: String,
    artist: String,
    title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    year: Option<u32>,
}

pub struct Tags {
    tracks: Vec<Track>,
    wanted: State<String>,
    reading: Option<Task>,
}

impl Screen for Tags {
    async fn open(_cx: Cx<Self>) -> Result<Self> {
        Ok(Self {
            tracks: vec![],
            wanted: State::default(),
            reading: None,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title("Tags"));
        ui.bar(|bar| {
            bar.text_field("Filter").bind(&self.wanted);
            bar.button("Read again").on_press(Self::read);
            bar.button("Write tags")
                .on_press(Self::write)
                .primary()
                .disabled(self.tracks.is_empty());
        });
        if let Some(reading) = &self.reading {
            ui.progress(reading);
        }
        ui.editable_table(
            "Tracks",
            self.shown(),
            |track| &track.path,
            |this| &mut this.tracks,
        )
        .columns(|columns| {
            columns
                .column("Artist", |track| &track.artist)
                .on_edit(|track, typed| track.artist = typed);
            columns
                .column("Title", |track| &track.title)
                .on_edit(|track, typed| track.title = typed);
            columns
                .column("Year", |track| track.year)
                .on_edit(|track, typed| track.year = typed);
        })
        .actions(|row, _| {
            row.button("Remove").on_press(Self::remove);
        })
        .empty("Read the files to see their tags.");
    }
}

impl Tags {
    fn shown(&self) -> impl Iterator<Item = &Track> {
        let wanted = self.wanted.get();
        self.tracks
            .iter()
            .filter(move |track| track.title.contains(&wanted))
    }

    fn read(&mut self) -> Work<Self> {
        Self::work(async |cx| {
            let files = json!({ "files": cx.files() });
            let reading = cx.start_task("tags.read", files, "Reading tags").await?;
            cx.update(|this| this.reading = Some(reading.clone()));
            reading.done().await?;
            if let Some(tracks) = cx.kv().get("tracks").await? {
                cx.update(|this| this.tracks = tracks);
            }
            Ok(())
        })
    }

    fn write(&mut self) -> Work<Self> {
        let tracks = json!({ "tracks": self.tracks });
        Self::work(async move |cx| cx.run_task("tags.write", tracks, "Writing tags").await)
    }

    fn remove(&mut self, path: String) {
        self.tracks.retain(|track| track.path != path);
    }
}
