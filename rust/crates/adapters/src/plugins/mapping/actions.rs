//! What a command answers (brief 8.5) in core terms, with the path and plan rules of this module.

use fdash_application::plugins::{
    MessageLevel, PluginAction, PluginFormRequest, PluginPlanTemplate,
};
use fdash_contracts::plugin_runtime as runtime;
use fdash_contracts::{CommandFormSchema, Contract as _, FormSchema, Issue};
use fdash_core_api::wire::plain_text;
use fdash_domain::{DomainError, FormFieldKind, TemplateOperation};
use fdash_json::Json;

use super::errors::{invalid_answer, plugin_error};
use super::forms::from_form_schema;
use super::paths::{from_runtime_path, from_runtime_paths, from_runtime_segments};
use super::plans::{from_runtime_plan, from_runtime_policy};

/// What a command answered; an invalid path or plan is the plugin's error.
pub fn from_runtime_action(
    action: runtime::Action,
    plugin_id: &str,
) -> Result<PluginAction, DomainError> {
    let read = match action {
        runtime::Action::None => Ok(PluginAction::None),
        runtime::Action::ShowMessage(message) => Ok(PluginAction::ShowMessage {
            level: match message.val.level {
                runtime::MessageLevel::Info => MessageLevel::Info,
                runtime::MessageLevel::Warning => MessageLevel::Warning,
                runtime::MessageLevel::Error => MessageLevel::Error,
            },
            text: message.val.text,
        }),
        // Its own error says what is wrong with the form.
        runtime::Action::OpenForm(form) => return from_runtime_form(form.val, plugin_id),
        runtime::Action::StartTask(start) => {
            plain_text(&start.val.task_id).map(|task_id| PluginAction::StartTask {
                task_id,
                input: start.val.input,
                label: start.val.label,
            })
        }
        runtime::Action::SubmitPlan(plan) => {
            from_runtime_plan(plan.val, plugin_id).map(PluginAction::SubmitPlan)
        }
        runtime::Action::OpenPath(path) => from_runtime_path(path.val).map(PluginAction::OpenPath),
        runtime::Action::CreateDraft(template) => {
            from_runtime_template(template.val).map(PluginAction::CreateDraft)
        }
    };
    read.map_err(|error| invalid_answer(&error, plugin_id))
}

/// The schema of a command's form: that of settings, where a text field may also be the name of a new entry.
fn command_form(json: &Json) -> Result<fdash_domain::FormSchema, Vec<Issue>> {
    CommandFormSchema::parse(json.clone())?;
    let mut entry_names = Vec::new();
    let plain = mapped(json, "properties", |properties| {
        let Json::Object(properties) = properties else {
            return properties.clone();
        };
        let fields = properties.iter().map(|(name, field)| {
            let Json::Object(field) = field else {
                return (name.clone(), field.clone());
            };
            if field.get("format").is_some() {
                entry_names.push(name.clone());
            }
            let kept = field
                .iter()
                .filter(|(key, _)| key.as_str() != Some("format"));
            let kept = kept.map(|(key, value)| (key.clone(), value.clone()));
            (name.clone(), Json::Object(kept.collect()))
        });
        Json::Object(fields.collect())
    });
    let schema = from_form_schema(FormSchema::parse(plain)?);
    let properties = schema.properties.iter().map(|(name, field)| {
        let mut field = field.clone();
        if let FormFieldKind::Text(text) = &mut field.kind {
            text.entry_name = entry_names.contains(name);
        }
        (name.clone(), field)
    });
    let properties = properties.collect();
    Ok(fdash_domain::FormSchema {
        properties,
        ..schema
    })
}

/// `object` with the value of `member` replaced by what `change` makes of it.
fn mapped(object: &Json, member: &str, mut change: impl FnMut(&Json) -> Json) -> Json {
    let Json::Object(object) = object else {
        return object.clone();
    };
    let members = object.iter().map(|(key, value)| {
        let value = if key.as_str() == Some(member) {
            change(value)
        } else {
            value.clone()
        };
        (key.clone(), value)
    });
    Json::Object(members.collect())
}

/// A form request: its schema must be the form subset fdash renders (brief 8.6).
fn from_runtime_form(
    form: runtime::FormRequest,
    plugin_id: &str,
) -> Result<PluginAction, DomainError> {
    let schema = command_form(&form.schema).map_err(|issues| {
        let message = format!("Plugin '{plugin_id}' opened a form with an invalid schema");
        let issues = issues.into_iter().take(5);
        let issues = issues.map(|issue| Json::from(format!("{}: {}", issue.path, issue.message)));
        plugin_error(message, plugin_id).with_details([
            ("pluginId", plugin_id.into()),
            ("issues", Json::List(issues.collect())),
        ])
    })?;
    let submit_command = plain_text(&form.submit_command);
    Ok(PluginAction::OpenForm(PluginFormRequest {
        title: form.title,
        schema,
        initial_values: form.initial_values,
        submit_command: submit_command.map_err(|error| invalid_answer(&error, plugin_id))?,
        context: form.context,
    }))
}

/// A plan template (ADR-0027): inputs are full paths, outputs names below the folder chosen at
/// Start; names are checked like path segments.
fn from_runtime_template(
    template: runtime::PlanTemplate,
) -> Result<PluginPlanTemplate, DomainError> {
    let operation = |operation: runtime::TemplateOperation| {
        let outputs = operation.declared_outputs.into_iter();
        let outputs = outputs.map(|output| from_runtime_segments(output.segments));
        Ok(TemplateOperation {
            operation_id: plain_text(&operation.operation_id)?,
            input: operation.input,
            inputs: from_runtime_paths(operation.inputs)?,
            declared_outputs: outputs.collect::<Result<_, _>>()?,
        })
    };
    let operations = template.operations.into_iter().map(operation);
    Ok(PluginPlanTemplate {
        title: template.title,
        operations: operations.collect::<Result<_, DomainError>>()?,
        conflict_policy: from_runtime_policy(template.conflict_policy),
    })
}

#[cfg(test)]
mod tests {
    use fdash_domain::{ConflictPolicy, DomainErrorCode, EntryName, VfsPath};

    use super::*;

    fn read(action: &str) -> Result<PluginAction, DomainError> {
        let action = runtime::Action::parse(Json::parse(action).unwrap()).unwrap();
        from_runtime_action(action, "archive-zip")
    }

    fn draft(output: &str) -> Result<PluginAction, DomainError> {
        read(&format!(
            r#"{{"tag":"createDraft","val":{{"title":"Unpack a.zip","conflictPolicy":"skip","operations":[{{
                "operationId":"unpack","input":null,
                "inputs":[{{"rootId":"media","mounts":[],"segments":[{{"tag":"text","val":"in"}},{{"tag":"text","val":"a.zip"}}]}}],
                "declaredOutputs":[{{"segments":[{{"tag":"text","val":"{output}"}}]}},{{"segments":[]}}]
            }}]}}}}"#
        ))
    }

    #[test]
    fn a_draft_has_inputs_as_paths_and_outputs_as_names() {
        let expected = PluginAction::CreateDraft(PluginPlanTemplate {
            title: "Unpack a.zip".into(),
            conflict_policy: ConflictPolicy::Skip,
            operations: vec![TemplateOperation {
                operation_id: "unpack".to_owned(),
                input: Json::Null,
                inputs: vec![VfsPath::parse_text("/media/in/a.zip").unwrap()],
                declared_outputs: vec![vec![EntryName::parse("a").unwrap()], Vec::new()],
            }],
        });
        assert_eq!(draft("a"), Ok(expected));
        assert_eq!(draft("..").unwrap_err().code, DomainErrorCode::PluginError);
    }

    #[test]
    fn an_invalid_path_is_the_plugins_error() {
        let path = r#"{"tag":"openPath","val":{"rootId":"media","mounts":[],"segments":[{"tag":"text","val":".."}]}}"#;
        let error = read(path).unwrap_err();
        assert_eq!(error.code, DomainErrorCode::PluginError);
        assert!(
            error
                .message
                .starts_with("The plugin answered an invalid value: ")
        );
    }

    #[test]
    fn a_form_has_the_schema_that_fdash_renders() {
        let form = |schema: &str| {
            read(&format!(
                r#"{{"tag":"openForm","val":{{"title":"Pack","schema":{schema},"submitCommand":"zip.pack","context":7}}}}"#
            ))
        };
        let Ok(PluginAction::OpenForm(opened)) =
            form(r#"{"type":"object","properties":{"a":{"type":"boolean"}}}"#)
        else {
            panic!("no form");
        };
        assert_eq!(opened.submit_command, "zip.pack");
        assert_eq!(opened.schema.properties.iter().count(), 1);
        let error = form(r#"{"type":"list"}"#).unwrap_err();
        let expected = "Plugin 'archive-zip' opened a form with an invalid schema";
        assert_eq!(error.message, expected);
        assert!(error.details.unwrap().get("issues").is_some());
    }
}
