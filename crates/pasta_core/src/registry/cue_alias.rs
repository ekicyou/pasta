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
#[path = "cue_alias_tests.rs"]
mod tests;
