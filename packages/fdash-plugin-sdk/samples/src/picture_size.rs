//! Shows how large the marked PNG is, always as it is now.
use fdash_plugin_sdk::screen::{Area, Cx, OpenScreenFile, Result, Screen, Work};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

pub struct PictureSize {
    file: Option<OpenScreenFile>,
    size: String,
}

impl Screen for PictureSize {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let files = cx.files().unwrap_or_default();
        let Some(marked) = files.first() else {
            let size = "Choose a file first.".to_owned();
            return Ok(Self { file: None, size });
        };
        let file = cx.open_file(&marked.path).await?;
        file.on_change(&cx, Self::changed)?;
        let size = size_of(&file).await?;
        Ok(Self {
            file: Some(file),
            size,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title("Size of a picture"));
        let problem = self.file.as_ref().and_then(OpenScreenFile::problem);
        ui.text(problem.map_or_else(|| self.size.clone(), |problem| problem.message));
    }
}

impl PictureSize {
    fn changed(&mut self) -> Work<Self> {
        let file = self.file.clone().filter(|file| file.problem().is_none());
        Self::work(async move |cx| {
            if let Some(file) = file {
                let size = size_of(&file).await?;
                cx.update(|this| this.size = size);
            }
            Ok(())
        })
    }
}

/// A PNG begins with its signature and has its width and height in the bytes 16 to 23.
async fn size_of(file: &OpenScreenFile) -> Result<String> {
    let begins = file.read(0, 24).await?;
    let numbers = begins.strip_prefix(PNG).and_then(|rest| rest.get(8..16));
    let Some(&[a, b, c, d, e, f, g, h]) = numbers else {
        return Ok("Not a PNG".to_owned());
    };
    let (width, height) = (
        u32::from_be_bytes([a, b, c, d]),
        u32::from_be_bytes([e, f, g, h]),
    );
    Ok(format!("{width} x {height}"))
}
