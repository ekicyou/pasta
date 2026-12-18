//! `[save.default]`（グローバル変数の既定値）の書き方の規則と誤りの文言。

use thiserror::Error;

/// 読み込みで pasta.dll が必ず値を入れるグローバル変数。
pub const ENGINE_SAVE_VARS: [&str; 6] = [
    "既読スキップモード",
    "クリック待ちモード",
    "クリック待ち時間",
    "pasta_volume_music",
    "pasta_volume_effect",
    "pasta_volume_voice",
];

/// 起動のたびに `切` にする変数。既定値に書けない。
pub const EVERY_BOOT_SAVE_VAR: &str = "既読スキップモード";

const LUA_KEYWORDS: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in",
    "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

/// toml の値を、判定に要る分だけ写したもの。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveDefaultValue {
    Number,
    Text,
    /// toml の type_str（"boolean"・"array"・"table"・"datetime"）
    Other(&'static str),
}

/// `[save]` の `default` の書かれ方。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WrittenSaveDefaults<'a> {
    /// `[save]` が無い・表でない・`default` が無い
    Absent,
    /// `default` が表でない（type_str）
    NotTable(&'static str),
    /// キーの名前順（`toml::Table` の順）
    Table(Vec<(&'a str, SaveDefaultValue)>),
}

/// 既定値の誤り。文言はここだけで作る。
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum SaveDefaultError {
    #[error("[save] の default は表で書きます: {}が書かれています", type_label(.found))]
    NotTable { found: &'static str },

    #[error("[save.default] の {name} は数値か文字列で書きます: {}が書かれています", type_label(.found))]
    WrongType { name: String, found: &'static str },

    #[error("[save.default] の {name} は起動のたびに 切 になる変数なので、既定値を書けません")]
    EveryBoot { name: String },

    #[error("[save.default] の {name} は pasta の予約の名前なので、既定値を書けません")]
    Reserved { name: String },

    #[error("[save.default] の {name:?} は ＄＊ の変数の名前に書けません")]
    BadName { name: String },
}

impl SaveDefaultError {
    /// 誤りのキーの名前（NotTable は "default"）。
    pub fn name(&self) -> &str {
        match self {
            Self::NotTable { .. } => "default",
            Self::WrongType { name, .. }
            | Self::EveryBoot { name }
            | Self::Reserved { name }
            | Self::BadName { name } => name,
        }
    }

    /// pasta.dll が出す、`pasta.toml` の行を付けた文言。
    pub fn at_line(&self, line: usize) -> String {
        match self {
            Self::NotTable { .. } => format!("{self}; at [save] default (line {line})"),
            _ => format!("{self}; at [save.default] {} (line {line})", self.name()),
        }
    }
}

/// `[save.default]` の誤りを全部返す。空なら正しい。
pub fn check_save_defaults(
    written: WrittenSaveDefaults<'_>,
    is_id: impl Fn(&str) -> bool,
) -> Vec<SaveDefaultError> {
    let rows = match written {
        WrittenSaveDefaults::Absent => return Vec::new(),
        WrittenSaveDefaults::NotTable(found) => return vec![SaveDefaultError::NotTable { found }],
        WrittenSaveDefaults::Table(rows) => rows,
    };
    rows.into_iter()
        .filter_map(|(name, value)| check_row(name, value, &is_id))
        .collect()
}

fn check_row(
    name: &str,
    value: SaveDefaultValue,
    is_id: &impl Fn(&str) -> bool,
) -> Option<SaveDefaultError> {
    let owned = || name.to_string();
    if !is_id(name) || LUA_KEYWORDS.contains(&name) {
        Some(SaveDefaultError::BadName { name: owned() })
    } else if name == EVERY_BOOT_SAVE_VAR {
        Some(SaveDefaultError::EveryBoot { name: owned() })
    } else if is_reserved(name) {
        Some(SaveDefaultError::Reserved { name: owned() })
    } else if let SaveDefaultValue::Other(found) = value {
        Some(SaveDefaultError::WrongType {
            name: owned(),
            found,
        })
    } else {
        None
    }
}

fn is_reserved(name: &str) -> bool {
    (name.starts_with("pasta_") || name == "デバッグ" || name == "debug")
        && !ENGINE_SAVE_VARS.contains(&name)
}

fn type_label(type_name: &str) -> &'static str {
    match type_name {
        "string" => "文字列",
        "integer" => "整数",
        "float" => "小数",
        "boolean" => "真偽値",
        "array" => "配列",
        "table" => "表",
        "datetime" => "日時",
        _ => "ほかの型",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_id(name: &str) -> bool {
        !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit())
    }

    fn check(rows: Vec<(&str, SaveDefaultValue)>) -> Vec<SaveDefaultError> {
        check_save_defaults(WrittenSaveDefaults::Table(rows), is_id)
    }

    fn one(name: &str, value: SaveDefaultValue) -> Vec<SaveDefaultError> {
        check(vec![(name, value)])
    }

    #[test]
    fn numbers_and_text_pass() {
        assert!(
            check(vec![
                ("好感度", SaveDefaultValue::Number),
                ("所持金", SaveDefaultValue::Number),
                ("呼び名", SaveDefaultValue::Text),
            ])
            .is_empty()
        );
    }

    #[test]
    fn other_types_are_wrong_type() {
        for found in ["boolean", "array", "table", "datetime"] {
            assert_eq!(
                one("好感度", SaveDefaultValue::Other(found)),
                vec![SaveDefaultError::WrongType {
                    name: "好感度".into(),
                    found
                }]
            );
        }
    }

    #[test]
    fn absent_and_empty_table_pass() {
        assert!(check_save_defaults(WrittenSaveDefaults::Absent, is_id).is_empty());
        assert!(check(vec![]).is_empty());
    }

    #[test]
    fn not_table_is_error() {
        assert_eq!(
            check_save_defaults(WrittenSaveDefaults::NotTable("integer"), is_id),
            vec![SaveDefaultError::NotTable { found: "integer" }]
        );
    }

    #[test]
    fn every_boot_var_is_error() {
        assert_eq!(
            one(EVERY_BOOT_SAVE_VAR, SaveDefaultValue::Text),
            vec![SaveDefaultError::EveryBoot {
                name: EVERY_BOOT_SAVE_VAR.into()
            }]
        );
    }

    #[test]
    fn reserved_names_are_errors() {
        for name in ["pasta_slots", "pasta_", "デバッグ", "debug"] {
            assert_eq!(
                one(name, SaveDefaultValue::Number),
                vec![SaveDefaultError::Reserved { name: name.into() }],
                "{name}"
            );
        }
    }

    #[test]
    fn engine_vars_other_than_every_boot_pass() {
        for name in ENGINE_SAVE_VARS
            .iter()
            .filter(|&&n| n != EVERY_BOOT_SAVE_VAR)
        {
            assert!(one(name, SaveDefaultValue::Number).is_empty(), "{name}");
        }
    }

    #[test]
    fn lua_keywords_and_bad_names_are_errors() {
        for name in ["end", "goto", "and", "while", "", "1番"] {
            assert_eq!(
                one(name, SaveDefaultValue::Number),
                vec![SaveDefaultError::BadName { name: name.into() }],
                "{name:?}"
            );
        }
    }

    #[test]
    fn first_hit_per_key_in_order() {
        assert_eq!(
            one("end", SaveDefaultValue::Other("boolean")),
            vec![SaveDefaultError::BadName { name: "end".into() }]
        );
        assert_eq!(
            one(EVERY_BOOT_SAVE_VAR, SaveDefaultValue::Other("array")),
            vec![SaveDefaultError::EveryBoot {
                name: EVERY_BOOT_SAVE_VAR.into()
            }]
        );
        assert_eq!(
            one("debug", SaveDefaultValue::Other("table")),
            vec![SaveDefaultError::Reserved {
                name: "debug".into()
            }]
        );
    }

    #[test]
    fn all_keys_reported_in_given_order() {
        let errors = check(vec![
            ("debug", SaveDefaultValue::Number),
            ("end", SaveDefaultValue::Number),
            ("好感度", SaveDefaultValue::Number),
            ("呼び名", SaveDefaultValue::Other("boolean")),
        ]);
        let names: Vec<&str> = errors.iter().map(SaveDefaultError::name).collect();
        assert_eq!(names, ["debug", "end", "呼び名"]);
    }

    #[test]
    fn messages_name_the_key_and_the_problem() {
        let wrong = SaveDefaultError::WrongType {
            name: "好感度".into(),
            found: "boolean",
        };
        assert_eq!(
            wrong.to_string(),
            "[save.default] の 好感度 は数値か文字列で書きます: 真偽値が書かれています"
        );
        assert_eq!(
            wrong.at_line(12),
            "[save.default] の 好感度 は数値か文字列で書きます: 真偽値が書かれています; at [save.default] 好感度 (line 12)"
        );

        let not_table = SaveDefaultError::NotTable { found: "integer" };
        assert_eq!(not_table.name(), "default");
        assert!(not_table.to_string().contains("[save] の default"));
        assert!(
            not_table
                .at_line(3)
                .ends_with("; at [save] default (line 3)")
        );

        for error in [
            SaveDefaultError::EveryBoot {
                name: EVERY_BOOT_SAVE_VAR.into(),
            },
            SaveDefaultError::Reserved {
                name: "debug".into(),
            },
            SaveDefaultError::BadName { name: "end".into() },
        ] {
            let message = error.to_string();
            assert!(message.contains(error.name()), "{message}");
            assert!(
                error
                    .at_line(5)
                    .ends_with(&format!("; at [save.default] {} (line 5)", error.name()))
            );
        }
    }
}
