//! Reads the end of the marked file, again when the user wants it. Only in Rust: the test harness has no files to read yet.
use fdash_plugin_sdk::OpenFile;
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen, Work};

const SHOWN: u64 = 2000;

pub struct FileEnd {
    text: String,
}

impl Screen for FileEnd {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let text = read(&cx).await?;
        Ok(Self { text })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.text(&self.text);
        ui.button("Read again").on_press(Self::again);
    }
}

impl FileEnd {
    fn again(&mut self) -> Work<Self> {
        Self::work(async |cx| {
            let text = read(&cx).await?;
            cx.update(|this| this.text = text);
            Ok(())
        })
    }
}

async fn read(cx: &Cx<FileEnd>) -> Result<String> {
    let files = cx.files().unwrap_or_default();
    let Some(file) = files.first() else {
        return Ok("Choose a file first.".to_owned());
    };
    let file: OpenFile = cx.open_file(&file.path).await?;
    let from = file.size().unwrap_or_default().saturating_sub(SHOWN);
    let end = file.read(from, SHOWN).await?;
    Ok(String::from_utf8_lossy(&end).into_owned())
}
