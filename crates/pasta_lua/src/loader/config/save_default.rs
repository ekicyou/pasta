//! `[save.default]`（グローバル変数の既定値）の書き方の検査。

use pasta_core::{SaveDefaultError, SaveDefaultValue, WrittenSaveDefaults, check_save_defaults};
use toml::de::DeTable;

/// `[save.default]` を確かめる。表そのものは custom_fields に残り、@pasta_config で Lua へ渡る
pub(super) fn check(content: &str, custom_fields: &toml::Table) -> Result<(), toml::de::Error> {
    let written = match custom_fields.get("save").and_then(|s| s.get("default")) {
        None => WrittenSaveDefaults::Absent,
        Some(toml::Value::Table(rows)) => WrittenSaveDefaults::Table(
            rows.iter()
                .map(|(name, value)| (name.as_str(), value_kind(value)))
                .collect(),
        ),
        Some(other) => WrittenSaveDefaults::NotTable(other.type_str()),
    };
    let errors = check_save_defaults(written, pasta_dsl::parser::is_id);
    if errors.is_empty() {
        return Ok(());
    }

    let doc = DeTable::parse(content)?;
    let messages: Vec<String> = errors
        .iter()
        .map(|e| e.at_line(error_line(content, doc.get_ref(), e)))
        .collect();
    Err(serde::de::Error::custom(messages.join(", ")))
}

fn value_kind(value: &toml::Value) -> SaveDefaultValue {
    match value {
        toml::Value::Integer(_) | toml::Value::Float(_) => SaveDefaultValue::Number,
        toml::Value::String(_) => SaveDefaultValue::Text,
        other => SaveDefaultValue::Other(other.type_str()),
    }
}

fn error_line(content: &str, doc: &DeTable<'_>, error: &SaveDefaultError) -> usize {
    match error {
        SaveDefaultError::NotTable { .. } => {
            super::line_end_wait::value_line(content, doc, &["save"], "default")
        }
        _ => super::line_end_wait::value_line(content, doc, &["save", "default"], error.name()),
    }
}
