//! A plugin's settings as its pages get them on a computer (web-core's `pageSettings`).

use fdash_contracts::{
    FormSchema, FormSchemaPropertiesValue as Field, FormValueDto, FormValuesDto,
    PluginSettingsResponseDto,
};

/// The core answers only what was saved, so a field never saved gets its default here. Secrets are left out.
pub fn page_settings(stored: &PluginSettingsResponseDto) -> FormValuesDto {
    let defaults = stored.schema.properties.iter();
    let defaults = defaults.filter_map(|(id, field)| Some((id.clone(), default_of(field)?)));
    // A computer has no values of its own: those for every device hold.
    defaults.chain(stored.values.iter().cloned()).collect()
}

fn default_of(field: &Field) -> Option<FormValueDto> {
    match field {
        Field::String(field) if field.secret == Some(true) => None,
        Field::String(field) => field.default.clone().map(FormValueDto::Text),
        Field::NumberOrInteger(field) => field.default.map(FormValueDto::Number),
        Field::Boolean(field) => field.default.map(FormValueDto::Bool),
        Field::Array(field) => field.default.clone().map(FormValueDto::List),
    }
}

/// Why a page may not save these values. Whether a value fits its field is the core's to say.
pub fn page_settings_problem(schema: &FormSchema, values: &FormValuesDto) -> Option<String> {
    values.iter().find_map(|(id, _)| {
        let field = schema.properties.iter().find(|(known, _)| known == id);
        let name = id.to_string_lossy();
        match field {
            None => Some(format!("The plugin has no setting {name}")),
            Some((_, Field::String(field))) if field.secret == Some(true) => {
                Some(format!("A page cannot change the secret setting {name}"))
            }
            Some(_) => None,
        }
    })
}
