//! 条件・フラグの評価
//!
//! シーンの条件（`＆＄＊経験値≧500`）とフラグ（`＆＄＊初回待ち`）を、
//! 選ぶ時点の Lua の変数表（`＄＊` は save、`＄` は var）の値で評価する。

use mlua::{Table, Value};
pub use pasta_core::registry::split_cond_key;
use pasta_core::registry::{CmpOp, SceneAttr, SceneAttrValue, SceneInfo};

/// 比べる値。Lua の値と右辺の値を同じ形に揃える
#[derive(Debug, Clone, PartialEq)]
enum Operand {
    Nil,
    Number(f64),
    Text(String),
    /// 表・関数など
    Other,
}

/// 1 つの条件の結果
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CondOutcome {
    Pass,
    Fail,
    /// 数でない値の大小（満たさない＋warn）
    NotNumber,
}

impl Operand {
    #[allow(clippy::useless_conversion)] // mlua::Integer は x64 で i64・x86 で i32
    fn from_lua(value: Value) -> Self {
        match value {
            Value::Nil => Operand::Nil,
            Value::Boolean(b) => Operand::Number(if b { 1.0 } else { 0.0 }),
            Value::Integer(i) => Operand::Number(i64::from(i) as f64),
            Value::Number(n) => Operand::Number(n),
            Value::String(s) => Operand::from_text(s.to_string_lossy()),
            _ => Operand::Other,
        }
    }

    fn from_attr(value: &SceneAttrValue) -> Self {
        match value {
            SceneAttrValue::Integer(i) => Operand::Number(*i as f64),
            SceneAttrValue::Float(f) => Operand::Number(*f),
            SceneAttrValue::String(s) => Operand::from_text(s.clone()),
        }
    }

    fn from_text(s: String) -> Self {
        parse_decimal(&s).map_or(Operand::Text(s), Operand::Number)
    }

    /// 文字列として比べるときの表記。Other はどの文字列とも等しくない
    fn as_text(&self) -> Option<String> {
        match self {
            Operand::Nil => Some(String::new()),
            Operand::Number(n) => Some(SceneAttrValue::Float(*n).to_string()),
            Operand::Text(s) => Some(s.clone()),
            Operand::Other => None,
        }
    }
}

/// ログに出す値の表記
impl std::fmt::Display for Operand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Operand::Nil => f.write_str("nil"),
            Operand::Other => f.write_str("<non-scalar>"),
            other => f.write_str(&other.as_text().unwrap_or_default()),
        }
    }
}

/// 半角の十進の数の形（`-?[0-9]+(\.[0-9]+)?`）だけを数として読む
fn parse_decimal(s: &str) -> Option<f64> {
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    let body = s.strip_prefix('-').unwrap_or(s);
    let ok = match body.split_once('.') {
        Some((int, frac)) => digits(int) && digits(frac),
        None => digits(body),
    };
    if ok { s.parse().ok() } else { None }
}

/// 1 つの条件・フラグの評価。宣言は条件でないので Pass
fn evaluate(attr: &SceneAttr, value: &Operand) -> CondOutcome {
    let pass = |b: bool| {
        if b {
            CondOutcome::Pass
        } else {
            CondOutcome::Fail
        }
    };
    let (op, right) = match attr {
        SceneAttr::Decl { .. } => return CondOutcome::Pass,
        SceneAttr::Flag { .. } => {
            return pass(match value {
                Operand::Nil => false,
                Operand::Number(n) => *n != 0.0,
                Operand::Text(s) => !s.is_empty(),
                Operand::Other => true,
            });
        }
        SceneAttr::Cond { op, value, .. } => (*op, Operand::from_attr(value)),
    };
    let left = match value {
        Operand::Nil if matches!(right, Operand::Number(_)) => Operand::Number(0.0),
        other => other.clone(),
    };
    if let (Operand::Number(l), Operand::Number(r)) = (&left, &right) {
        return pass(match op {
            CmpOp::Ge => l >= r,
            CmpOp::Le => l <= r,
            CmpOp::Gt => l > r,
            CmpOp::Lt => l < r,
            CmpOp::Eq => l == r,
            CmpOp::Ne => l != r,
        });
    }
    let equal = match (left.as_text(), right.as_text()) {
        (Some(l), Some(r)) => l == r,
        _ => false,
    };
    match op {
        CmpOp::Eq => pass(equal),
        CmpOp::Ne => pass(!equal),
        _ => CondOutcome::NotNumber,
    }
}

/// `＄＊名前` は save、`＄名前` は var から素の表として引く（メタメソッドを呼ばない）
fn lookup_var(name: &str, var: Option<&Table>, save: Option<&Table>) -> Value {
    let (table, name) = match name.strip_prefix("＄＊") {
        Some(name) => (save, name),
        None => (var, name.strip_prefix("＄").unwrap_or(name)),
    };
    table
        .and_then(|t| t.raw_get::<Value>(name).ok())
        .unwrap_or(Value::Nil)
}

/// 欄を 1 段引く（`PASTA.field` と同じ決まり）。数は数 → 文字列、半角数字だけの文字列は数 → 書いたまま。
/// ほかの型のキーは nil
fn field_step(table: &Table, key: Value) -> Value {
    let get = |k: Value| table.raw_get::<Value>(k).unwrap_or(Value::Nil);
    match key {
        Value::Integer(_) | Value::Number(_) => match get(key.clone()) {
            Value::Nil => get_text(table, &number_text(&key)),
            found => found,
        },
        Value::String(s) => match s.to_str() {
            Ok(text) => field_step_text(table, &text),
            Err(_) => get(Value::String(s)),
        },
        _ => Value::Nil,
    }
}

/// 数を Lua の `tostring`（`%.14g`）と同じ字にする。mlua の `to_string` は小数を Rust の書き方にする
fn number_text(key: &Value) -> String {
    let n = match key {
        Value::Integer(i) => return i.to_string(),
        Value::Number(n) => *n,
        _ => return String::new(),
    };
    if !n.is_finite() {
        return if n.is_nan() {
            "nan".into()
        } else if n > 0.0 {
            "inf".into()
        } else {
            "-inf".into()
        };
    }
    if n == 0.0 {
        return if n.is_sign_negative() { "-0" } else { "0" }.into();
    }
    let sci = format!("{n:.13e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let trim = |s: &str| -> String {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s.to_string()
        }
    };
    if !(-4..14).contains(&exp) {
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim(mantissa), exp.abs())
    } else {
        trim(&format!("{n:.*}", (13 - exp) as usize))
    }
}

fn field_step_text(table: &Table, text: &str) -> Value {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let by_number = match text.parse::<f64>() {
        Ok(n) if digits => table.raw_get::<Value>(n).unwrap_or(Value::Nil),
        _ => Value::Nil,
    };
    match by_number {
        Value::Nil => get_text(table, text),
        found => found,
    }
}

fn get_text(table: &Table, text: &str) -> Value {
    table.raw_get::<Value>(text).unwrap_or(Value::Nil)
}

/// キーの頭の変数を引き、残りの段を辿る。途中が表でなければ nil
fn lookup_value(key: &str, var: Option<&Table>, save: Option<&Table>) -> Value {
    let (head, steps) = split_cond_key(key);
    steps
        .into_iter()
        .fold(lookup_var(head, var, save), |value, step| match value {
            Value::Table(table) if step.starts_with('＄') => {
                field_step(&table, lookup_var(step, var, save))
            }
            Value::Table(table) => field_step_text(&table, step),
            _ => Value::Nil,
        })
}

fn lookup(key: &str, var: Option<&Table>, save: Option<&Table>) -> Operand {
    Operand::from_lua(lookup_value(key, var, save))
}

/// 条件の表記（`＄＊経験値 >= 500`・フラグは `＄＊初回待ち`）
fn cond_text(attr: &SceneAttr) -> String {
    match attr {
        SceneAttr::Cond { key, op, value } => format!("{key} {} {value}", op.as_str()),
        other => other.key().to_string(),
    }
}

/// ログの主語
pub(crate) enum CondSubject<'a> {
    /// 候補のシーン（name は探した名前、scene は fn_name）
    Scene { name: &'a str, scene: &'a str },
    /// 選択肢の行（target は飛び先）
    Choice { target: &'a str },
}

/// 書いた順に見て最初の外れで止める（かつ）。宣言は飛ばす
fn conds_met(
    attrs: &[SceneAttr],
    var: Option<&Table>,
    save: Option<&Table>,
    subject: CondSubject,
) -> bool {
    attrs.iter().all(|attr| {
        if matches!(attr, SceneAttr::Decl { .. }) {
            return true;
        }
        let value = lookup(attr.key(), var, save);
        let outcome = evaluate(attr, &value);
        if outcome == CondOutcome::Pass {
            return true;
        }
        let warn = outcome == CondOutcome::NotNumber;
        let cond = cond_text(attr);
        match subject {
            CondSubject::Scene { name, scene } if warn => tracing::warn!(
                target: "pasta_lua::search",
                name,
                scene = %scene,
                cond = %cond,
                value = %value,
                "Condition compares a non-number with an ordering operator; treated as unmet"
            ),
            CondSubject::Scene { name, scene } => tracing::trace!(
                target: "pasta_lua::search",
                name,
                scene = %scene,
                cond = %cond,
                value = %value,
                "Scene candidate excluded by condition"
            ),
            CondSubject::Choice { target } if warn => tracing::warn!(
                target: "pasta_lua::search",
                choice = %target,
                cond = %cond,
                value = %value,
                "Condition compares a non-number with an ordering operator; treated as unmet"
            ),
            CondSubject::Choice { target } => tracing::trace!(
                target: "pasta_lua::search",
                choice = %target,
                cond = %cond,
                value = %value,
                "Choice excluded by condition"
            ),
        }
        false
    })
}

/// 変数表から述語を作る。`name` はログに出す探した名前。
/// 宣言だけのシーンは表を読まずに真。
pub(crate) fn cond_predicate<'a>(
    name: &'a str,
    var: Option<Table>,
    save: Option<Table>,
) -> impl FnMut(&SceneInfo) -> bool + 'a {
    move |scene| {
        conds_met(
            &scene.attributes,
            var.as_ref(),
            save.as_ref(),
            CondSubject::Scene {
                name,
                scene: &scene.fn_name,
            },
        )
    }
}

/// 選択肢の行の条件を評価する。`conds` は生成の項目の並び、`target` はログに出す飛び先
pub(crate) fn choice_conds_met(
    conds: &Table,
    target: &str,
    var: Option<&Table>,
    save: Option<&Table>,
) -> mlua::Result<bool> {
    let attrs = conds
        .sequence_values::<Value>()
        .map(|item| {
            match item? {
                Value::Table(t) => scene_attr_from_item(&t),
                _ => None,
            }
            .ok_or_else(|| mlua::Error::RuntimeError("invalid choice condition item".into()))
        })
        .collect::<mlua::Result<Vec<_>>>()?;
    Ok(conds_met(&attrs, var, save, CondSubject::Choice { target }))
}

/// 生成の項目 1 つを 3 種へ写す。`op` があれば条件、`＄` で始まり `op` が無ければフラグ、
/// それ以外は宣言。値が数・文字列でない、`op` が正規形でないなどは `None`。
#[allow(clippy::useless_conversion)] // x86 では mlua::Integer が i32
pub(crate) fn scene_attr_from_item(item: &Table) -> Option<SceneAttr> {
    let key = match item.get::<Value>("key").ok()? {
        Value::String(s) => s.to_str().ok()?.to_string(),
        _ => return None,
    };
    let value = match item.get::<Value>("value").ok()? {
        Value::Nil => None,
        Value::Integer(i) => Some(SceneAttrValue::Integer(i64::from(i))),
        Value::Number(n) => Some(SceneAttrValue::from_f64(n)),
        Value::String(s) => Some(SceneAttrValue::String(s.to_str().ok()?.to_string())),
        _ => return None,
    };
    match item.get::<Value>("op").ok()? {
        Value::Nil if key.starts_with('＄') => Some(SceneAttr::Flag { key }),
        Value::Nil => Some(SceneAttr::Decl { key, value: value? }),
        Value::String(op) => Some(SceneAttr::Cond {
            key,
            op: CmpOp::from_normalized(&op.to_str().ok()?)?,
            value: value?,
        }),
        _ => None,
    }
}

#[cfg(test)]
#[path = "scene_cond_tests.rs"]
mod tests;
