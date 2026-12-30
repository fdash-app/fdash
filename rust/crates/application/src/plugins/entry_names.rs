//! The fields of a command's form that name a new entry (`format: entryName`).

use fdash_domain::{
    DomainError, DomainErrorCode, EntryName, FormFieldKind, FormSchema, FormValue, FormValues,
    NameProblem, VfsPath, name_problem,
};
use fdash_json::{Json, JsonObject, WireText};

use crate::mounts::RootResolver;

/// The fields that name a new entry, so the form needs the folder the command ran in.
pub(crate) fn entry_name_fields(schema: &FormSchema) -> Vec<WireText> {
    let fields = schema.properties.iter();
    let named = fields.filter(|(_, field)| is_entry_name(&field.kind));
    named.map(|(name, _)| name.clone()).collect()
}

fn is_entry_name(kind: &FormFieldKind) -> bool {
    matches!(kind, FormFieldKind::Text(text) if text.entry_name)
}

/// Checks each answered name of a new entry below `folder`: that it is a name, that the root can store it, by the rules
/// a job that makes it asks, and that nothing is there under it. Answers `VALIDATION_ERROR` with the problems of the
/// fields, as the check against the schema does. An empty text is left to `required`.
pub(crate) async fn check_entry_names(
    resolver: &RootResolver,
    folder: &VfsPath,
    schema: &FormSchema,
    values: &FormValues,
) -> Result<(), DomainError> {
    let mut problems = Vec::new();
    for (key, field) in &schema.properties {
        let answer = values.iter().find(|(name, _)| *name == *key);
        let Some((_, FormValue::Text(text))) = answer else {
            continue;
        };
        if !is_entry_name(&field.kind) || text.is_empty() {
            continue;
        }
        if let Some(problem) = refused(resolver, folder, text).await? {
            problems.push(problem_json(key, problem));
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    Err(DomainError::new(
        DomainErrorCode::ValidationError,
        "Some values are not valid",
    )
    .with_details([("problems", Json::List(problems))]))
}

/// Why `text` cannot be the name of a new entry of `folder`, for the user.
async fn refused(
    resolver: &RootResolver,
    folder: &VfsPath,
    text: &WireText,
) -> Result<Option<&'static str>, DomainError> {
    let invalid = Some("Not a valid name");
    // As the dialog of New folder takes a name: not blank, and one segment of a path.
    let Some(text) = text.as_str() else {
        return Ok(invalid);
    };
    if text.trim().is_empty() || text.contains('/') {
        return Ok(invalid);
    }
    let Ok(name) = EntryName::parse(text) else {
        return Ok(invalid);
    };
    let provider = resolver.provider(folder).await?;
    let rules = provider.capabilities().name_rules.as_ref();
    if let Some(problem) = rules.and_then(|rules| name_problem(&name, rules)) {
        return Ok(Some(words(problem)));
    }
    match provider.stat(&folder.child(&name)).await {
        Ok(_) => Ok(Some("An entry with this name exists")),
        Err(error) if error.code == DomainErrorCode::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn words(problem: NameProblem) -> &'static str {
    match problem {
        NameProblem::NotUtf8 => "Not a valid name",
        NameProblem::ReservedCharacter => "The name has a character that cannot be stored here",
        NameProblem::ReservedName => "This name is reserved here",
        NameProblem::TrailingDotOrSpace => "A name cannot end with a dot or a space here",
        NameProblem::TooLong => "The name is too long",
    }
}

fn problem_json(key: &WireText, message: &str) -> Json {
    let problem: JsonObject = [("key", key.clone().into()), ("message", message.into())]
        .into_iter()
        .collect();
    Json::Object(problem)
}
