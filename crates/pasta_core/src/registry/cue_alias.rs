//! ト書きの別名表（`[cue.alias]`）と、意味を知るト書き 12 個の決まり。

use std::collections::BTreeMap;
use std::fmt;

use thiserror::Error;

use super::scene_types::{ORDER_KEYS, PRIORITY_KEYS, WEIGHT_KEYS};

/// 別名表の 1 行: タグの頭の並びと、残る命令か。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueAlias {
    pub tag: Vec<String>,
    pub remain: bool,
}

/// ト書きの名前 → 別名の表。書いた行だけを持つ（既定の行は無い）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CueAliasTable {
    map: BTreeMap<String, CueAlias>,
}

/// 書いた 1 行（ローダーと pasta_check が toml から作る）。
#[derive(Debug, Clone, PartialEq)]
pub enum WrittenCueAlias {
    Array(Vec<WrittenValue>),
    Table {
        tag: Option<WrittenValue>,
        remain: Option<WrittenValue>,
    },
    /// 配列でも表でもない値の型の名前
    Other(&'static str),
}

/// 書いた値（toml の値を必要な分だけ写したもの）。
#[derive(Debug, Clone, PartialEq)]
pub enum WrittenValue {
    Str(String),
    Bool(bool),
    Array(Vec<WrittenValue>),
    Other(&'static str),
}

/// 別名表の誤り。文言はここだけで作る。
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum CueAliasError {
    #[error(
        "cue alias: '{name}' must be an array of strings or a table with tag and remain (got {found})"
    )]
    NotArrayOrTable { name: String, found: &'static str },

    #[error("cue alias: tag of '{name}' must be an array of strings")]
    TagNotStringArray { name: String },

    #[error("cue alias: tag of '{name}' must not be empty")]
    EmptyTag { name: String },

    #[error("cue alias: tag of '{name}' must not contain an empty string")]
    EmptyHead { name: String },

    #[error("cue alias: empty name is not allowed")]
    EmptyName,

    #[error("cue alias: remain of '{name}' must be true or false")]
    RemainNotBool { name: String },

    #[error("cue alias: table of '{name}' has no tag")]
    MissingTag { name: String },

    #[error("cue alias: '{name}' is a reserved name")]
    Reserved { name: String },

    #[error("cue alias: '{name}' cannot be written as a cue name")]
    BadName { name: String },
}

impl CueAliasError {
    /// 誤りのある行の名前（空の名前の誤りは ""）。
    pub fn name(&self) -> &str {
        match self {
            Self::EmptyName => "",
            Self::NotArrayOrTable { name, .. }
            | Self::TagNotStringArray { name }
            | Self::EmptyTag { name }
            | Self::EmptyHead { name }
            | Self::RemainNotBool { name }
            | Self::MissingTag { name }
            | Self::Reserved { name }
            | Self::BadName { name } => name,
        }
    }

    /// 文言に `[cue.alias]` の行の名前と行番号を足す。
    pub fn at_line(&self, line: usize) -> String {
        format!("{self}; at [cue.alias] {} (line {line})", self.name())
    }
}

impl CueAliasTable {
    pub fn empty() -> Self {
        Self::default()
    }

    /// 書いた行から作る。`is_name` は `！` 行の名前として書けるかの判定（呼び出し側の文法）。
    pub fn from_written<'a, I>(
        rows: I,
        is_name: impl Fn(&str) -> bool,
    ) -> Result<Self, CueAliasError>
    where
        I: IntoIterator<Item = (&'a str, WrittenCueAlias)>,
    {
        let mut map = BTreeMap::new();
        for (name, row) in rows {
            let alias = read_row(name, row, &is_name)?;
            map.insert(name.to_string(), alias);
        }
        Ok(Self { map })
    }

    pub fn get(&self, name: &str) -> Option<&CueAlias> {
        self.map.get(name)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.map.contains_key(name)
    }
}

fn read_row(
    name: &str,
    row: WrittenCueAlias,
    is_name: &impl Fn(&str) -> bool,
) -> Result<CueAlias, CueAliasError> {
    let named = || name.to_string();
    if name.is_empty() {
        return Err(CueAliasError::EmptyName);
    }
    if is_reserved(name) {
        return Err(CueAliasError::Reserved { name: named() });
    }
    if !is_name(name) {
        return Err(CueAliasError::BadName { name: named() });
    }
    let (items, remain) = match row {
        WrittenCueAlias::Array(items) => (items, false),
        WrittenCueAlias::Table { tag: None, .. } => {
            return Err(CueAliasError::MissingTag { name: named() });
        }
        WrittenCueAlias::Table {
            tag: Some(WrittenValue::Array(items)),
            remain,
        } => match remain {
            None => (items, false),
            Some(WrittenValue::Bool(b)) => (items, b),
            Some(_) => return Err(CueAliasError::RemainNotBool { name: named() }),
        },
        WrittenCueAlias::Table { .. } => {
            return Err(CueAliasError::TagNotStringArray { name: named() });
        }
        WrittenCueAlias::Other(found) => {
            return Err(CueAliasError::NotArrayOrTable {
                name: named(),
                found,
            });
        }
    };
    let tag = items
        .into_iter()
        .map(|v| match v {
            WrittenValue::Str(s) => Ok(s),
            _ => Err(CueAliasError::TagNotStringArray { name: named() }),
        })
        .collect::<Result<Vec<_>, _>>()?;
    if tag.is_empty() {
        return Err(CueAliasError::EmptyTag { name: named() });
    }
    if tag.iter().any(String::is_empty) {
        return Err(CueAliasError::EmptyHead { name: named() });
    }
    Ok(CueAlias { tag, remain })
}

fn is_reserved(name: &str) -> bool {
    name == "select"
        || name.starts_with('＄')
        || KNOWN_CUES.iter().any(|c| c.name == name)
        || PRIORITY_KEYS
            .iter()
            .chain(&WEIGHT_KEYS)
            .chain(&ORDER_KEYS)
            .any(|k| *k == name)
}

/// pasta が意味を知るト書き 1 個の決まり。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KnownCue {
    pub name: &'static str,
    pub remain: bool,
    pub target: TargetRule,
    pub args: ArgRule,
}

/// 対象の決まり。`None` は書けない、`Actor` は要る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetRule {
    None,
    Actor,
}

/// 引数の決まり。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ArgRule {
    Names {
        min: usize,
        max: Option<usize>,
    },
    /// 区分（曲・効果音・声）と 0〜100 の数
    Volume,
    /// 0 以上の数 1 つ
    Millis,
    /// 0 以上の数 0 個か 1 個
    MillisOpt,
    Numbers {
        counts: &'static [usize],
        range: Option<(f64, f64)>,
    },
    Choice {
        values: &'static [&'static str],
        optional: bool,
    },
    /// ミリ秒と、省ける「待つ」
    Transition,
}

const NON_NEGATIVE: Option<(f64, f64)> = Some((0.0, f64::INFINITY));

pub const KNOWN_CUES: [KnownCue; 12] = [
    KnownCue {
        name: "曲",
        remain: true,
        target: TargetRule::None,
        args: ArgRule::Names {
            min: 0,
            max: Some(1),
        },
    },
    KnownCue {
        name: "環境音",
        remain: true,
        target: TargetRule::None,
        args: ArgRule::Names { min: 0, max: None },
    },
    KnownCue {
        name: "効果音",
        remain: false,
        target: TargetRule::None,
        args: ArgRule::Names {
            min: 1,
            max: Some(1),
        },
    },
    KnownCue {
        name: "音量",
        remain: true,
        target: TargetRule::None,
        args: ArgRule::Volume,
    },
    KnownCue {
        name: "待つ",
        remain: false,
        target: TargetRule::None,
        args: ArgRule::Millis,
    },
    KnownCue {
        name: "クリック待ち",
        remain: false,
        target: TargetRule::None,
        args: ArgRule::MillisOpt,
    },
    KnownCue {
        name: "位置",
        remain: true,
        target: TargetRule::Actor,
        args: ArgRule::Numbers {
            counts: &[0, 2],
            range: None,
        },
    },
    KnownCue {
        name: "重ね順",
        remain: true,
        target: TargetRule::Actor,
        args: ArgRule::Numbers {
            counts: &[0, 1],
            range: None,
        },
    },
    KnownCue {
        name: "大きさ",
        remain: true,
        target: TargetRule::Actor,
        args: ArgRule::Numbers {
            counts: &[0, 1],
            range: NON_NEGATIVE,
        },
    },
    KnownCue {
        name: "透明度",
        remain: true,
        target: TargetRule::Actor,
        args: ArgRule::Numbers {
            counts: &[0, 1],
            range: Some((0.0, 100.0)),
        },
    },
    KnownCue {
        name: "舞台",
        remain: true,
        target: TargetRule::None,
        args: ArgRule::Choice {
            values: &["開く", "閉じる"],
            optional: true,
        },
    },
    KnownCue {
        name: "転換",
        remain: false,
        target: TargetRule::None,
        args: ArgRule::Transition,
    },
];

const VOLUME_KINDS: &[&str] = &["曲", "効果音", "声"];
const TRANSITION_WAIT: &[&str] = &["待つ"];

/// 変数・単語を含まない字面の引数。
#[derive(Debug, Clone, PartialEq)]
pub enum LiteralArg {
    Str(String),
    Num(f64),
}

impl LiteralArg {
    /// 数の値か、Lua の `tonumber` が読める半角の表記なら数。
    fn as_number(&self) -> Option<f64> {
        match self {
            LiteralArg::Num(n) => Some(*n),
            LiteralArg::Str(s) => lua_number(s),
        }
    }
}

impl fmt::Display for LiteralArg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LiteralArg::Str(s) => f.write_str(s),
            LiteralArg::Num(n) => write!(f, "{n}"),
        }
    }
}

/// LuaJIT の `tonumber`（lj_strscan）と同じ表記を読む: 10 進・16 進（小数と `p` の指数）・
/// 2 進の整数（`0b`）・`inf`・`infinity`・`nan`（大文字小文字を問わない）。前後の空白は飛ばす。
fn lua_number(s: &str) -> Option<f64> {
    let t = s.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r'));
    let (neg, body) = match t.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let lower = body.to_ascii_lowercase();
    let v = if let Some(hex) = lower.strip_prefix("0x") {
        hex_number(hex)?
    } else if let Some(bin) = lower.strip_prefix("0b") {
        if bin.is_empty() || !bin.bytes().all(|b| b == b'0' || b == b'1') {
            return None;
        }
        bin.bytes().fold(0.0, |v, b| v * 2.0 + f64::from(b - b'0'))
    } else if lower.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
        if !lower
            .bytes()
            .all(|b| b.is_ascii_digit() || b"+-.e".contains(&b))
        {
            return None;
        }
        lower.parse().ok()?
    } else {
        match lower.as_str() {
            "inf" | "infinity" => f64::INFINITY,
            "nan" => return Some(f64::NAN),
            _ => return None,
        }
    };
    Some(if neg { -v } else { v })
}

/// `0x` の後ろ: 16 進の桁（`.` は 1 つまで、桁は 1 つ以上）と、省ける `p` の 10 進の指数
fn hex_number(s: &str) -> Option<f64> {
    let (mantissa, exp) = match s.split_once('p') {
        Some((m, e)) => {
            let digits = e.strip_prefix(['+', '-']).unwrap_or(e);
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            (
                m,
                e.parse::<i32>().unwrap_or(if e.starts_with('-') {
                    i32::MIN
                } else {
                    i32::MAX
                }),
            )
        }
        None => (s, 0),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if int.len() + frac.len() == 0 {
        return None;
    }
    let digit = |b: u8| (b as char).to_digit(16).map(f64::from);
    let mut v = 0.0;
    for b in int.bytes() {
        v = v * 16.0 + digit(b)?;
    }
    let mut scale = 1.0 / 16.0;
    for b in frac.bytes() {
        v += digit(b)? * scale;
        scale /= 16.0;
    }
    Some(if v == 0.0 { 0.0 } else { v * 2f64.powi(exp) })
}

/// ト書きの引数が決まりに合わない（番号は 1 から）。
#[derive(Error, Debug, Clone, PartialEq)]
pub enum CueArgError {
    #[error("cue '{name}' does not take a target")]
    TargetNotAllowed { name: &'static str },

    #[error("cue '{name}' needs an actor as its target")]
    TargetRequired { name: &'static str },

    #[error("cue '{name}': wrong number of arguments ({got})")]
    Count { name: &'static str, got: usize },

    #[error("cue '{name}': argument {index} must be a number (got '{arg}')")]
    NotNumber {
        name: &'static str,
        index: usize,
        arg: String,
    },

    #[error("cue '{name}': argument {index} is out of range (got '{arg}')")]
    OutOfRange {
        name: &'static str,
        index: usize,
        arg: String,
    },

    #[error("cue '{name}': argument {index} must be one of {expected:?} (got '{arg}')")]
    NotChoice {
        name: &'static str,
        index: usize,
        arg: String,
        expected: &'static [&'static str],
    },
}

/// 字面だけの引数（変数・単語を含まない時）を決まりと照らす。合えば None。
pub fn check_literal(cue: &KnownCue, has_target: bool, args: &[LiteralArg]) -> Option<CueArgError> {
    let name = cue.name;
    match (cue.target, has_target) {
        (TargetRule::None, true) => return Some(CueArgError::TargetNotAllowed { name }),
        (TargetRule::Actor, false) => return Some(CueArgError::TargetRequired { name }),
        _ => {}
    }
    let len = args.len();
    let count = |ok: bool| (!ok).then_some(CueArgError::Count { name, got: len });
    let number = |i: usize, range: Option<(f64, f64)>| {
        let arg = &args[i];
        let index = i + 1;
        match arg.as_number() {
            None => Some(CueArgError::NotNumber {
                name,
                index,
                arg: arg.to_string(),
            }),
            Some(n) if range.is_some_and(|(lo, hi)| !(lo..=hi).contains(&n)) => {
                Some(CueArgError::OutOfRange {
                    name,
                    index,
                    arg: arg.to_string(),
                })
            }
            Some(_) => None,
        }
    };
    let choice = |i: usize, expected: &'static [&'static str]| {
        let arg = &args[i];
        match arg {
            LiteralArg::Str(s) if expected.contains(&s.as_str()) => None,
            _ => Some(CueArgError::NotChoice {
                name,
                index: i + 1,
                arg: arg.to_string(),
                expected,
            }),
        }
    };
    match cue.args {
        ArgRule::Names { min, max } => count(len >= min && max.is_none_or(|m| len <= m)),
        ArgRule::Volume => count(len == 2)
            .or_else(|| choice(0, VOLUME_KINDS))
            .or_else(|| number(1, Some((0.0, 100.0)))),
        ArgRule::Millis => count(len == 1).or_else(|| number(0, NON_NEGATIVE)),
        ArgRule::MillisOpt => {
            count(len <= 1).or_else(|| (0..len).find_map(|i| number(i, NON_NEGATIVE)))
        }
        ArgRule::Numbers { counts, range } => {
            count(counts.contains(&len)).or_else(|| (0..len).find_map(|i| number(i, range)))
        }
        ArgRule::Choice { values, optional } => count(len == 1 || (optional && len == 0))
            .or_else(|| (0..len).find_map(|i| choice(i, values))),
        ArgRule::Transition => count(len == 1 || len == 2)
            .or_else(|| number(0, NON_NEGATIVE))
            .or_else(|| (len == 2).then(|| choice(1, TRANSITION_WAIT)).flatten()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_name(name: &str) -> bool {
        !name.contains(['（', '）', ' ', '、'])
    }

    fn strs(items: &[&str]) -> Vec<WrittenValue> {
        items
            .iter()
            .map(|s| WrittenValue::Str(s.to_string()))
            .collect()
    }

    fn read(rows: Vec<(&str, WrittenCueAlias)>) -> Result<CueAliasTable, CueAliasError> {
        CueAliasTable::from_written(rows, is_name)
    }

    fn one(name: &str, row: WrittenCueAlias) -> Result<CueAliasTable, CueAliasError> {
        read(vec![(name, row)])
    }

    #[test]
    fn test_error_at_line() {
        let e = CueAliasError::Reserved { name: "a".into() };
        assert_eq!(e.name(), "a");
        assert_eq!(
            e.at_line(3),
            "cue alias: 'a' is a reserved name; at [cue.alias] a (line 3)"
        );
        assert_eq!(CueAliasError::EmptyName.name(), "");
    }

    #[test]
    fn test_array_form_is_momentary() {
        let t = one("着せ替え", WrittenCueAlias::Array(strs(&["bind"]))).unwrap();
        assert_eq!(
            t.get("着せ替え"),
            Some(&CueAlias {
                tag: vec!["bind".into()],
                remain: false
            })
        );
        assert!(t.contains("着せ替え"));
    }

    #[test]
    fn test_table_form_with_and_without_remain() {
        let t = read(vec![
            (
                "色調",
                WrittenCueAlias::Table {
                    tag: Some(WrittenValue::Array(strs(&["play", "tone"]))),
                    remain: Some(WrittenValue::Bool(true)),
                },
            ),
            (
                "揺れ",
                WrittenCueAlias::Table {
                    tag: Some(WrittenValue::Array(strs(&["shake"]))),
                    remain: None,
                },
            ),
            (
                "明暗",
                WrittenCueAlias::Table {
                    tag: Some(WrittenValue::Array(strs(&["dim"]))),
                    remain: Some(WrittenValue::Bool(false)),
                },
            ),
        ])
        .unwrap();
        assert_eq!(
            t.get("色調"),
            Some(&CueAlias {
                tag: vec!["play".into(), "tone".into()],
                remain: true
            })
        );
        assert!(!t.get("揺れ").unwrap().remain);
        assert!(!t.get("明暗").unwrap().remain);
    }

    #[test]
    fn test_no_default_rows() {
        let t = read(vec![]).unwrap();
        assert_eq!(t, CueAliasTable::empty());
        for c in &KNOWN_CUES {
            assert!(!t.contains(c.name), "{}", c.name);
        }
        let t = one("着せ替え", WrittenCueAlias::Array(strs(&["bind"]))).unwrap();
        assert!(!t.contains("曲"));
        assert!(t.get("bind").is_none());
    }

    #[test]
    fn test_shape_errors_and_messages() {
        let cases: Vec<(&str, WrittenCueAlias, CueAliasError, &str)> = vec![
            (
                "a",
                WrittenCueAlias::Other("string"),
                CueAliasError::NotArrayOrTable {
                    name: "a".into(),
                    found: "string",
                },
                "cue alias: 'a' must be an array of strings or a table with tag and remain (got string)",
            ),
            (
                "a",
                WrittenCueAlias::Array(vec![WrittenValue::Bool(true)]),
                CueAliasError::TagNotStringArray { name: "a".into() },
                "cue alias: tag of 'a' must be an array of strings",
            ),
            (
                "a",
                WrittenCueAlias::Table {
                    tag: Some(WrittenValue::Str("bind".into())),
                    remain: None,
                },
                CueAliasError::TagNotStringArray { name: "a".into() },
                "cue alias: tag of 'a' must be an array of strings",
            ),
            (
                "a",
                WrittenCueAlias::Table {
                    tag: Some(WrittenValue::Array(vec![WrittenValue::Array(vec![])])),
                    remain: None,
                },
                CueAliasError::TagNotStringArray { name: "a".into() },
                "cue alias: tag of 'a' must be an array of strings",
            ),
            (
                "a",
                WrittenCueAlias::Array(vec![]),
                CueAliasError::EmptyTag { name: "a".into() },
                "cue alias: tag of 'a' must not be empty",
            ),
            (
                "a",
                WrittenCueAlias::Array(strs(&["play", ""])),
                CueAliasError::EmptyHead { name: "a".into() },
                "cue alias: tag of 'a' must not contain an empty string",
            ),
            (
                "",
                WrittenCueAlias::Array(strs(&["bind"])),
                CueAliasError::EmptyName,
                "cue alias: empty name is not allowed",
            ),
            (
                "a",
                WrittenCueAlias::Table {
                    tag: Some(WrittenValue::Array(strs(&["bind"]))),
                    remain: Some(WrittenValue::Str("true".into())),
                },
                CueAliasError::RemainNotBool { name: "a".into() },
                "cue alias: remain of 'a' must be true or false",
            ),
            (
                "a",
                WrittenCueAlias::Table {
                    tag: None,
                    remain: Some(WrittenValue::Bool(true)),
                },
                CueAliasError::MissingTag { name: "a".into() },
                "cue alias: table of 'a' has no tag",
            ),
            (
                "a（b）",
                WrittenCueAlias::Array(strs(&["bind"])),
                CueAliasError::BadName {
                    name: "a（b）".into(),
                },
                "cue alias: 'a（b）' cannot be written as a cue name",
            ),
        ];
        for (name, row, expected, msg) in cases {
            let e = one(name, row).unwrap_err();
            assert_eq!(e, expected);
            assert_eq!(e.to_string(), msg);
        }
    }

    #[test]
    fn test_reserved_names() {
        let mut names: Vec<&str> = KNOWN_CUES.iter().map(|c| c.name).collect();
        names.extend([
            "select", "＄x", "＄", "優先", "priority", "重み", "weight", "順番", "index",
        ]);
        for name in names {
            let e = one(name, WrittenCueAlias::Array(strs(&["bind"]))).unwrap_err();
            assert_eq!(e, CueAliasError::Reserved { name: name.into() });
            assert_eq!(
                e.to_string(),
                format!("cue alias: '{name}' is a reserved name")
            );
        }
        // 予約に似ているだけの名前は通る
        for name in ["Select", "selects", "x＄", "曲2"] {
            assert!(
                one(name, WrittenCueAlias::Array(strs(&["bind"]))).is_ok(),
                "{name}"
            );
        }
    }

    #[test]
    fn test_first_bad_row_stops_reading() {
        let e = read(vec![
            ("良い", WrittenCueAlias::Array(strs(&["bind"]))),
            ("悪い", WrittenCueAlias::Other("integer")),
        ])
        .unwrap_err();
        assert!(matches!(e, CueAliasError::NotArrayOrTable { ref name, .. } if name == "悪い"));
    }

    fn known(name: &str) -> &'static KnownCue {
        KNOWN_CUES.iter().find(|c| c.name == name).unwrap()
    }

    fn s(v: &str) -> LiteralArg {
        LiteralArg::Str(v.into())
    }

    fn n(v: f64) -> LiteralArg {
        LiteralArg::Num(v)
    }

    fn ok(name: &str, has_target: bool, args: &[LiteralArg]) {
        assert_eq!(
            check_literal(known(name), has_target, args),
            None,
            "{name} {args:?}"
        );
    }

    fn bad(name: &str, has_target: bool, args: &[LiteralArg]) -> CueArgError {
        check_literal(known(name), has_target, args)
            .unwrap_or_else(|| panic!("{name} {args:?} should be an error"))
    }

    #[test]
    fn test_known_cues_table() {
        let rows: Vec<(&str, bool, TargetRule)> = KNOWN_CUES
            .iter()
            .map(|c| (c.name, c.remain, c.target))
            .collect();
        use TargetRule::{Actor, None as No};
        assert_eq!(
            rows,
            vec![
                ("曲", true, No),
                ("環境音", true, No),
                ("効果音", false, No),
                ("音量", true, No),
                ("待つ", false, No),
                ("クリック待ち", false, No),
                ("位置", true, Actor),
                ("重ね順", true, Actor),
                ("大きさ", true, Actor),
                ("透明度", true, Actor),
                ("舞台", true, No),
                ("転換", false, No),
            ]
        );
    }

    #[test]
    fn test_target_rules() {
        assert_eq!(
            bad("曲", true, &[s("bgm")]),
            CueArgError::TargetNotAllowed { name: "曲" }
        );
        assert_eq!(
            bad("位置", false, &[n(1.0), n(2.0)]),
            CueArgError::TargetRequired { name: "位置" }
        );
        ok("位置", true, &[n(1.0), n(2.0)]);
    }

    #[test]
    fn test_sound_names() {
        ok("曲", false, &[]);
        ok("曲", false, &[s("bgm/main.ogg")]);
        assert_eq!(
            bad("曲", false, &[s("a"), s("b")]),
            CueArgError::Count {
                name: "曲", got: 2
            }
        );
        ok("環境音", false, &[]);
        ok("環境音", false, &[s("a"), s("b"), s("c")]);
        ok("効果音", false, &[s("se.wav")]);
        assert!(matches!(
            bad("効果音", false, &[]),
            CueArgError::Count { got: 0, .. }
        ));
        assert!(matches!(
            bad("効果音", false, &[s("a"), s("b")]),
            CueArgError::Count { got: 2, .. }
        ));
    }

    #[test]
    fn test_volume() {
        ok("音量", false, &[s("曲"), n(0.0)]);
        ok("音量", false, &[s("効果音"), s("100")]);
        ok("音量", false, &[s("声"), n(50.5)]);
        // 引数なしは区分が無いので誤り
        assert_eq!(
            bad("音量", false, &[]),
            CueArgError::Count {
                name: "音量",
                got: 0
            }
        );
        assert!(matches!(
            bad("音量", false, &[s("曲")]),
            CueArgError::Count { got: 1, .. }
        ));
        let e = bad("音量", false, &[s("ボイス"), n(10.0)]);
        assert!(
            matches!(e, CueArgError::NotChoice { index: 1, .. }),
            "{e:?}"
        );
        assert_eq!(
            e.to_string(),
            "cue '音量': argument 1 must be one of [\"曲\", \"効果音\", \"声\"] (got 'ボイス')"
        );
        assert!(matches!(
            bad("音量", false, &[s("曲"), n(100.5)]),
            CueArgError::OutOfRange { index: 2, .. }
        ));
        assert!(matches!(
            bad("音量", false, &[s("曲"), n(-1.0)]),
            CueArgError::OutOfRange { index: 2, .. }
        ));
        let e = bad("音量", false, &[s("曲"), s("大")]);
        assert_eq!(
            e.to_string(),
            "cue '音量': argument 2 must be a number (got '大')"
        );
    }

    #[test]
    fn test_millis() {
        for name in ["待つ", "クリック待ち"] {
            ok(name, false, &[n(0.0)]);
            ok(name, false, &[s("1500")]);
            if name == "待つ" {
                assert!(matches!(
                    bad(name, false, &[]),
                    CueArgError::Count { got: 0, .. }
                ));
            } else {
                ok(name, false, &[]);
            }
            assert!(matches!(
                bad(name, false, &[n(1.0), n(2.0)]),
                CueArgError::Count { got: 2, .. }
            ));
            assert!(matches!(
                bad(name, false, &[n(-1.0)]),
                CueArgError::OutOfRange { index: 1, .. }
            ));
            assert!(matches!(
                bad(name, false, &[s("１０００")]),
                CueArgError::NotNumber { index: 1, .. }
            ));
        }
    }

    #[test]
    fn test_actor_numbers() {
        ok("位置", true, &[]);
        ok("位置", true, &[n(-10.0), s("20")]);
        assert!(matches!(
            bad("位置", true, &[n(1.0)]),
            CueArgError::Count { got: 1, .. }
        ));
        assert!(matches!(
            bad("位置", true, &[n(1.0), s("x")]),
            CueArgError::NotNumber { index: 2, .. }
        ));
        ok("重ね順", true, &[]);
        ok("重ね順", true, &[n(-3.0)]);
        assert!(matches!(
            bad("重ね順", true, &[n(1.0), n(2.0)]),
            CueArgError::Count { got: 2, .. }
        ));
        ok("大きさ", true, &[]);
        ok("大きさ", true, &[n(0.0)]);
        ok("大きさ", true, &[s("250")]);
        assert!(matches!(
            bad("大きさ", true, &[n(-0.5)]),
            CueArgError::OutOfRange { .. }
        ));
        ok("透明度", true, &[n(0.0)]);
        ok("透明度", true, &[n(100.0)]);
        assert!(matches!(
            bad("透明度", true, &[n(101.0)]),
            CueArgError::OutOfRange { .. }
        ));
    }

    #[test]
    fn test_stage_and_transition() {
        ok("舞台", false, &[]);
        ok("舞台", false, &[s("開く")]);
        ok("舞台", false, &[s("閉じる")]);
        assert!(matches!(
            bad("舞台", false, &[s("開ける")]),
            CueArgError::NotChoice { index: 1, .. }
        ));
        assert!(matches!(
            bad("舞台", false, &[s("開く"), s("閉じる")]),
            CueArgError::Count { got: 2, .. }
        ));
        ok("転換", false, &[n(500.0)]);
        ok("転換", false, &[n(500.0), s("待つ")]);
        assert!(matches!(
            bad("転換", false, &[]),
            CueArgError::Count { got: 0, .. }
        ));
        assert!(matches!(
            bad("転換", false, &[n(500.0), s("待たない")]),
            CueArgError::NotChoice { index: 2, .. }
        ));
        assert!(matches!(
            bad("転換", false, &[s("待つ")]),
            CueArgError::NotNumber { index: 1, .. }
        ));
    }

    #[test]
    fn test_number_notation() {
        for (text, expected) in [
            ("10", Some(10.0)),
            ("-2.5", Some(-2.5)),
            ("+3", Some(3.0)),
            (".5", Some(0.5)),
            ("5.", Some(5.0)),
            ("1e3", Some(1000.0)),
            ("1e400", Some(f64::INFINITY)),
            ("0x10", Some(16.0)),
            ("-0X1f", Some(-31.0)),
            ("0x1p4", Some(16.0)),
            ("0xA.8P0", Some(10.5)),
            ("0x1P-1", Some(0.5)),
            ("0x.8", Some(0.5)),
            ("0x10000000000000000", Some(18446744073709551616.0)),
            ("0b101", Some(5.0)),
            (" 7 ", Some(7.0)),
            ("\x0B7", Some(7.0)),
            ("inf", Some(f64::INFINITY)),
            ("-Infinity", Some(f64::NEG_INFINITY)),
            ("１０", None),
            ("", None),
            ("abc", None),
            ("1e", None),
            ("0x", None),
            ("0x.", None),
            ("0x1p", None),
            ("0x1p2.5", None),
            ("0b102", None),
            ("0b1.1", None),
            ("0o7", None),
            ("1p2", None),
            ("infinit", None),
            ("nan(1)", None),
            ("- 5", None),
            ("-+5", None),
        ] {
            assert_eq!(lua_number(text), expected, "{text:?}");
        }
        for text in ["nan", "-NaN", " nan "] {
            assert!(lua_number(text).is_some_and(f64::is_nan), "{text:?}");
        }
    }
}
