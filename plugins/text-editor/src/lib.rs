//! The text editor: the screen that edits a text, and "New text file", which asks for a name and makes an empty file of it.
mod editor;

#[cfg(test)]
mod tests;

use fdash_plugin_sdk::screen::run;
use fdash_plugin_sdk::screens::{ScreenRequest, Screens};

use fdash_plugin_sdk::commands::{Action, CommandRequest, Commands, FormRequest};
use fdash_plugin_sdk::types::{
    CallInfo, ConflictPolicy, ErrorCode, FileContent, Operation, PathSegment, Plan, PluginError,
    VfsPath, WriteFileOp,
};
use fdash_plugin_sdk::{failure, submit_plan};
use serde_json::{Value, json};

struct Plugin;

const COMMAND: &str = "text-editor.new";

/// The form with the one field, which fdash checks as the name of a new folder.
fn name_form() -> Action {
    let schema = json!({
        "type": "object",
        "properties": { "name": { "type": "string", "title": "Name", "format": "entryName" } },
        "required": ["name"],
    });
    Action::OpenForm(FormRequest {
        title: "New text file".to_owned(),
        schema: schema.to_string(),
        initial_values: None,
        submit_command: COMMAND.to_owned(),
        context: None,
    })
}

/// The plan of the empty file `name` in `folder`. A file made meanwhile stays, and the cursor goes to it.
fn new_file(mut folder: VfsPath, name: String) -> Plan {
    let title = format!("Create file \"{name}\"");
    folder.segments.push(PathSegment::Text(name));
    Plan {
        title,
        operations: vec![Operation::WriteFile(WriteFileOp {
            path: folder.clone(),
            content: FileContent::Text(String::new()),
        })],
        conflict_policy: ConflictPolicy::Skip,
        direct: None,
        shows: Some(folder),
    }
}

impl fdash_plugin_sdk::Plugin for Plugin {
    const REQUIRES: &'static [&'static str] = &["commands", "forms", "screens", "files.read"];
}

impl Commands for Plugin {
    async fn invoke(_call: CallInfo, request: CommandRequest) -> Result<Action, PluginError> {
        if request.command_id != COMMAND {
            let message = format!("Unknown command '{}'", request.command_id);
            return Err(failure(ErrorCode::Unsupported, message));
        }
        let Some(folder) = request.cwd else {
            return Err(failure(ErrorCode::Unsupported, "Open a folder first"));
        };
        let Some(values) = request.form_values else {
            return Ok(name_form());
        };
        let values: Value = serde_json::from_str(&values).unwrap_or_default();
        match values.get("name").and_then(Value::as_str) {
            Some(name) => Ok(submit_plan(new_file(folder, name.to_owned()))
                .directly()
                .into()),
            None => Err(failure(ErrorCode::InvalidInput, "Enter a name")),
        }
    }
}

impl Screens for Plugin {
    async fn run(call: CallInfo, request: ScreenRequest) -> Result<(), PluginError> {
        run::<editor::TextEditor>(call, request).await
    }
}

fdash_plugin_sdk::export!(Plugin: commands, screens);
