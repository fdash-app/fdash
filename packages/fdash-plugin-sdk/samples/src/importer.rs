//! A flow in steps. Where it is, what was typed and the running task survive a restart of the plugin and of fdash.
use fdash_plugin_sdk::screen::{Area, Cx, Result, Screen, State, Task, TaskStatus, Work};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Step {
    #[default]
    Source,
    Check,
    Import,
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    step: Step,
    address: State<String>,
    job: String,
}

pub struct Importer {
    saved: Saved,
    found: Vec<String>,
    importing: Option<Task>,
}

impl Screen for Importer {
    async fn open(cx: Cx<Self>) -> Result<Self> {
        let saved: Saved = cx.saved_state();
        let found = found(&cx, &saved.address.get()).await?;
        let importing = (!saved.job.is_empty()).then(|| cx.follow_task(&saved.job, "Importing"));
        Ok(Self {
            saved,
            found,
            importing,
        })
    }

    fn view(&self, ui: &mut Area<Self>) {
        ui.header(|header| header.title("Importer"));
        match self.saved.step {
            Step::Source => ui.step("source", |ui| self.source(ui)),
            Step::Check => ui.step("check", |ui| self.check(ui)),
            Step::Import => ui.step("import", |ui| self.import(ui)),
        }
    }

    fn saved_state(&self) -> impl Serialize {
        &self.saved
    }
}

async fn found(cx: &Cx<Importer>, address: &str) -> Result<Vec<String>> {
    let found = cx.kv().get(&format!("found/{address}")).await?;
    Ok(found.unwrap_or_default())
}

impl Importer {
    fn source(&self, ui: &mut Area<Self>) {
        ui.text_field("Address").bind(&self.saved.address);
        ui.button("Next")
            .on_press(Self::look)
            .primary()
            .disabled(self.saved.address.get().is_empty());
    }

    fn check(&self, ui: &mut Area<Self>) {
        ui.text(format!("{} albums were found.", self.found.len()));
        ui.button("Back")
            .on_press(|this| this.saved.step = Step::Source);
        ui.button("Import")
            .on_press(Self::bring)
            .primary()
            .disabled(self.found.is_empty());
    }

    fn import(&self, ui: &mut Area<Self>) {
        let status = self.importing.as_ref().map(Task::status);
        if let Some(importing) = &self.importing {
            ui.progress(importing);
        }
        match status {
            Some(TaskStatus::Succeeded) => {
                ui.text("All albums are here.");
            }
            // It may have ended well: look first, before anything is imported twice.
            Some(TaskStatus::Unknown) => {
                ui.button("Look again").on_press(Self::look);
            }
            Some(TaskStatus::Failed | TaskStatus::Cancelled) => {
                ui.button("Try again").on_press(Self::bring);
            }
            _ => {}
        }
        ui.button("Close")
            .on_press(|_| Self::work(async |cx| cx.close().await))
            .primary()
            .disabled(status.is_some_and(TaskStatus::is_running));
    }

    fn look(&mut self) -> Work<Self> {
        let address = self.saved.address.get();
        Self::work(async move |cx| {
            let input = json!({ "address": address });
            cx.run_task("import.look", input, "Looking at the source")
                .await?;
            let found = found(&cx, &address).await?;
            cx.update(|this| {
                this.found = found;
                this.saved.step = Step::Check;
            });
            Ok(())
        })
    }

    fn bring(&mut self) -> Work<Self> {
        let input = json!({ "address": self.saved.address });
        Self::work(async move |cx| {
            let importing = cx.start_task("import.bring", input, "Importing").await?;
            cx.update(|this| {
                this.saved.job = importing.job_id().to_owned();
                this.saved.step = Step::Import;
                this.importing = Some(importing);
            });
            Ok(())
        })
    }
}
