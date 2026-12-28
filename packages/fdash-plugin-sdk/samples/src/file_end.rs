//! Shows the end of the marked file, always as it is now.
use fdash_plugin_sdk::screen::{Area, Cx, OpenScreenFile, Result, Screen, Work};

const SHOWN: u64 = 2000;

pub struct FileEnd {
    file: Option<OpenScreenFile>,
    text: String,
}

impl Screen for FileEnd {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let files = cx.files().unwrap_or_default();
        let Some(marked) = files.first() else {
            let text = "Choose a file first.".to_owned();
            return Ok(Self { file: None, text });
        };
        let file = cx.open_file(&marked.path).await?;
        file.on_change(&cx, Self::changed)?;
        let text = end_of(&file).await?;
        Ok(Self {
            file: Some(file),
            text,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        let problem = self.file.as_ref().and_then(OpenScreenFile::problem);
        ui.text(problem.map_or_else(|| self.text.clone(), |problem| problem.message));
    }
}

impl FileEnd {
    fn changed(&mut self) -> Work<Self> {
        let file = self.file.clone().filter(|file| file.problem().is_none());
        Self::work(async move |cx| {
            if let Some(file) = file {
                let text = end_of(&file).await?;
                cx.update(|this| this.text = text);
            }
            Ok(())
        })
    }
}

async fn end_of(file: &OpenScreenFile) -> Result<String> {
    let from = file.size().unwrap_or_default().saturating_sub(SHOWN);
    let end = file.read(from, SHOWN).await?;
    Ok(String::from_utf8_lossy(&end).into_owned())
}
