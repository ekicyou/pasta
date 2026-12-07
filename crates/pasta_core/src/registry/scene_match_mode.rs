//! `[scene] match` のモードと、その誤りの文言。

use thiserror::Error;

use super::{SceneMatch, WrittenValue};

/// シーン名の比べ方のモード（`[scene] match`）
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SceneMatchMode {
    #[default]
    Prefix,
    Exact,
}

impl SceneMatchMode {
    /// 書かれた値からモードを作る（"prefix" と "exact" だけ、大文字・小文字を区別する）
    pub fn from_written(value: &WrittenValue) -> Result<Self, SceneMatchError> {
        match value {
            WrittenValue::Str(s) if s == "prefix" => Ok(Self::Prefix),
            WrittenValue::Str(s) if s == "exact" => Ok(Self::Exact),
            other => Err(SceneMatchError {
                found: found_label(other),
            }),
        }
    }

    /// Call・選択肢の比べ方（`exact` は `＞＞`）
    pub fn for_call(self, exact: bool) -> SceneMatch {
        match (self, exact) {
            (_, true) | (Self::Exact, _) => SceneMatch::Exact,
            (Self::Prefix, false) => SceneMatch::Prefix,
        }
    }

    /// 受け口の比べ方
    pub fn for_event(self) -> SceneMatch {
        match self {
            Self::Prefix => SceneMatch::PrefixNoUpper,
            Self::Exact => SceneMatch::Exact,
        }
    }
}

/// `[scene] match` の誤り（文言の唯一の出所）
#[derive(Error, Debug, Clone, PartialEq, Eq)]
#[error("[scene] match は \"prefix\" か \"exact\" で書いてください: {found}が書かれています")]
pub struct SceneMatchError {
    pub found: String,
}

fn found_label(value: &WrittenValue) -> String {
    match value {
        WrittenValue::Str(s) => format!("\"{s}\""),
        WrittenValue::Bool(_) => "真偽値".into(),
        WrittenValue::Array(_) => "配列".into(),
        WrittenValue::Other(type_name) => match *type_name {
            "integer" => "整数",
            "float" => "浮動小数点数",
            "table" => "表",
            "datetime" => "日時",
            _ => "ほかの型",
        }
        .into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn str(s: &str) -> WrittenValue {
        WrittenValue::Str(s.into())
    }

    #[test]
    fn accepts_lowercase_values() {
        assert_eq!(
            SceneMatchMode::from_written(&str("prefix")),
            Ok(SceneMatchMode::Prefix)
        );
        assert_eq!(
            SceneMatchMode::from_written(&str("exact")),
            Ok(SceneMatchMode::Exact)
        );
        assert_eq!(SceneMatchMode::default(), SceneMatchMode::Prefix);
    }

    #[test]
    fn rejects_other_values_with_message() {
        let cases = [
            (str("Exact"), "\"Exact\""),
            (str("EXACT"), "\"EXACT\""),
            (WrittenValue::Other("integer"), "整数"),
            (WrittenValue::Other("float"), "浮動小数点数"),
            (WrittenValue::Bool(true), "真偽値"),
            (WrittenValue::Array(vec![str("exact")]), "配列"),
            (WrittenValue::Other("table"), "表"),
            (WrittenValue::Other("datetime"), "日時"),
        ];
        for (value, found) in cases {
            let err = SceneMatchMode::from_written(&value).unwrap_err();
            assert_eq!(err.found, found);
            assert_eq!(
                err.to_string(),
                format!(
                    "[scene] match は \"prefix\" か \"exact\" で書いてください: {found}が書かれています"
                )
            );
        }
    }

    #[test]
    fn for_call_and_for_event() {
        use SceneMatchMode::*;
        assert_eq!(Prefix.for_call(false), SceneMatch::Prefix);
        assert_eq!(Prefix.for_call(true), SceneMatch::Exact);
        assert_eq!(Exact.for_call(false), SceneMatch::Exact);
        assert_eq!(Exact.for_call(true), SceneMatch::Exact);
        assert_eq!(Prefix.for_event(), SceneMatch::PrefixNoUpper);
        assert_eq!(Exact.for_event(), SceneMatch::Exact);
    }
}
