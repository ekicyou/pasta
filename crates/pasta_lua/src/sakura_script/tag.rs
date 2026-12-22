//! 位置を固定したタグの読み取り、タグの値の書き方、単位の判定。

use super::appearance::classify;
use super::tokenizer::Tokenizer;
use mlua::{IntoLua, Lua, MultiValue, Table, Value};
use regex::bytes::Regex;
use std::sync::LazyLock;

// `\A` は検索の始まりではなく入力の先頭にしか一致しないので、`&s[i..]` に対して一致を取る。
static TAG_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"(?-u)\A(?:{})", Tokenizer::SAKURA_TAG_PATTERN))
        .expect("SAKURA_TAG_PATTERN compiles as a bytes regex")
});

/// 位置 i（0 始まり）の `\` から始まる単位の読み取り結果
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TagUnit<'a> {
    /// `\` を除く名前。エスケープと単位にならない `\` は None
    pub name: Option<&'a [u8]>,
    /// 角括弧の中身（外側の括弧を除く）。無ければ None
    pub arg: Option<&'a [u8]>,
    /// 単位の直後の位置（0 始まり）
    pub next: usize,
    /// 囲みの中身。囲みのときだけ Some（空の囲みは Some(b"")）
    pub literal: Option<&'a [u8]>,
}

/// 位置 i の `\` から始まる単位（タグ・エスケープ・囲み）を読む。
pub(crate) fn tag_at(s: &[u8], i: usize) -> TagUnit<'_> {
    let r = &s[i..];
    split_unit(s, i, wait_tag_len(r).or_else(|| regex_len(r)))
}

fn regex_len(r: &[u8]) -> Option<usize> {
    TAG_REGEX.find(r).map(|m| m.end())
}

/// `\_w[` ＋ 数字 ＋ `]` か `\w` ＋ 1〜9 で始まれば、正規表現と同じ一致の長さ。
fn wait_tag_len(r: &[u8]) -> Option<usize> {
    match r {
        [b'\\', b'w', b'1'..=b'9', ..] => Some(3),
        [b'\\', b'_', b'w', b'[', rest @ ..] => {
            let d = rest.iter().take_while(|b| b.is_ascii_digit()).count();
            (d > 0 && rest.get(d) == Some(&b']')).then_some(d + 5)
        }
        _ => None,
    }
}

/// 位置 i から長さ len の一致を 4 つの値に分ける。len が None なら単位にならない `\`。
fn split_unit(s: &[u8], i: usize, len: Option<usize>) -> TagUnit<'_> {
    let mut unit = TagUnit {
        name: None,
        arg: None,
        next: i + 1,
        literal: None,
    };
    let Some(len) = len else {
        return unit;
    };
    let u = &s[i..i + len];
    unit.next = i + len;
    if u.len() == 2 && matches!(u[1], b'\\' | b'%') {
        return unit;
    }
    if u.len() >= 6 && (u.starts_with(br"\_?") || u.starts_with(br"\_!")) && u.ends_with(&u[..3]) {
        unit.name = Some(&u[1..3]);
        unit.literal = Some(&u[3..u.len() - 3]);
        return unit;
    }
    let body = &u[1..];
    match body.iter().position(|&b| b == b'[') {
        Some(p) => {
            unit.name = Some(&body[..p]);
            unit.arg = Some(&body[p + 1..body.len() - 1]);
        }
        None => unit.name = Some(body),
    }
    unit
}

/// 単位（`SAKURA_TAG_PATTERN` の一致 1 つ）が字を表示するか
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shows {
    /// `\_u`・`\_m`・`\&` と、中身のある囲み
    Text,
    /// `\\`・`\%` と単位にならない `\`。台詞（talk）の中でだけ字に数える
    Escape,
    Nothing,
}

/// 単位のバイト列から、字を表示するかを決める。
pub(crate) fn shows_of(unit: &[u8]) -> Shows {
    match unit {
        [b'\\'] | [b'\\', b'\\' | b'%'] => Shows::Escape,
        [b'\\', b'_', b'?' | b'!', ..] if unit.len() > 6 && unit.ends_with(&unit[..3]) => {
            Shows::Text
        }
        [b'\\', b'_', b'?' | b'!', ..] => Shows::Nothing,
        [b'\\', b'_', b'u' | b'm', ..] | [b'\\', b'&', ..] => Shows::Text,
        _ => Shows::Nothing,
    }
}

/// 列の動き（単位 1 つが列をどう動かすか）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ColumnMove {
    /// `\n` ちょうど・`\n[` で始まる単位。次の列へ。
    Next,
    /// `\c` ちょうどの単位。最初の列へ。
    First,
    /// `\_l[` で始まる単位。飛ぶ。
    Jump,
}

/// 単位のバイト列から列の動きを決める。列を動かさない単位は None。
pub(crate) fn column_move_of(unit: &[u8]) -> Option<ColumnMove> {
    if unit == br"\n" || unit.starts_with(br"\n[") {
        Some(ColumnMove::Next)
    } else if unit == br"\c" {
        Some(ColumnMove::First)
    } else if unit.starts_with(br"\_l[") {
        Some(ColumnMove::Jump)
    } else {
        None
    }
}

/// 単位が見た目の記録か装いに関わるか
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Concern {
    /// `appearance::classify` が Some を返すタグ
    Look,
    /// 引数の無い `\c`・`\x`（装いを出し直す所）
    Clear,
    Nothing,
}

/// 単位のバイト列から、見た目か装いに関わるかを決める。
pub(crate) fn concern_of(unit: &[u8]) -> Concern {
    if unit == br"\c" || unit == br"\x" {
        return Concern::Clear;
    }
    let u = split_unit(unit, 0, (unit.len() > 1).then_some(unit.len()));
    match u.name {
        Some(n) if classify(n, u.arg).is_some() => Concern::Look,
        _ => Concern::Nothing,
    }
}

/// 位置 from 以降で、名前のある次の単位（囲みを含む）を返す。
pub(crate) fn next_named_tag(s: &[u8], mut from: usize) -> Option<TagUnit<'_>> {
    while let Some(off) = s.get(from..)?.iter().position(|&b| b == b'\\') {
        let unit = tag_at(s, from + off);
        if unit.name.is_some() {
            return Some(unit);
        }
        from = unit.next;
    }
    None
}

/// タグの値をエスケープし、`,` か `"` があれば引用で囲む。
pub(crate) fn escape_arg(s: &[u8]) -> Vec<u8> {
    let quote = s.iter().any(|&b| b == b',' || b == b'"');
    let mut out = Vec::with_capacity(s.len() + 2);
    if quote {
        out.push(b'"');
    }
    for &b in s {
        match b {
            b'\\' | b'%' | b']' => out.push(b'\\'),
            b'"' => out.push(b'"'),
            _ => {}
        }
        out.push(b);
    }
    if quote {
        out.push(b'"');
    }
    out
}

/// 整数の値で絶対値が 2^53 より小さければ十進の整数で書く。
pub(crate) fn integer_decimal(n: f64) -> Option<String> {
    (n == n.floor() && n.abs() < 2f64.powi(53)).then(|| (n as i64).to_string())
}

/// 値を Lua の `..` と同じ規則で文字列にする。
pub(crate) fn concat_piece(lua: &Lua, v: &Value) -> mlua::Result<Vec<u8>> {
    match v {
        Value::String(s) => Ok(s.as_bytes().to_vec()),
        // LuaJIT の `%.14g` は 32 ビットに収まる整数を十進のまま書く。Lua に文字列を作らせずに済ませる
        Value::Integer(i) if i.unsigned_abs() < 1 << 31 => Ok(i.to_string().into_bytes()),
        Value::Integer(_) | Value::Number(_) => match lua.coerce_string(v.clone())? {
            Some(s) => Ok(s.as_bytes().to_vec()),
            None => Err(type_error("concatenate", v)),
        },
        _ => Err(type_error("concatenate", v)),
    }
}

/// 値を Lua の `tostring` と同じ規則で文字列にする（表・関数などは受けない）。
pub(crate) fn lua_tostring(lua: &Lua, v: &Value) -> mlua::Result<Vec<u8>> {
    match v {
        Value::Nil => Ok(b"nil".to_vec()),
        Value::Boolean(b) => Ok(b.to_string().into_bytes()),
        _ => concat_piece(lua, v),
    }
}

/// LuaJIT の `string.format("%d", n)` と同じ十進の文字列（数の値）
pub(crate) fn format_d_num(n: f64) -> String {
    // LuaJIT は `(int64_t)n` で変換する。x86・x64 は NaN と範囲の外を i64::MIN にし、
    // ほかの CPU（aarch64 など）は Rust の `as` と同じに飽和させ NaN を 0 にする。
    let limit = 2f64.powi(63);
    let k = if cfg!(any(target_arch = "x86", target_arch = "x86_64"))
        && (n.is_nan() || !(-limit..limit).contains(&n))
    {
        i64::MIN
    } else {
        n as i64
    };
    k.to_string()
}

/// LuaJIT の `string.format("%d", v)` と同じ文字列（数と、数に直せる文字列を受ける）
pub(crate) fn format_d(lua: &Lua, v: &Value) -> mlua::Result<String> {
    match v {
        Value::Integer(i) => Ok(i.to_string()),
        Value::Number(n) => Ok(format_d_num(*n)),
        Value::String(_) => match lua.coerce_number(v.clone())? {
            Some(n) => Ok(format_d_num(n)),
            None => Err(type_error("format", v)),
        },
        _ => Err(type_error("format", v)),
    }
}

pub(super) fn type_error(what: &str, v: &Value) -> mlua::Error {
    mlua::Error::RuntimeError(format!("attempt to {what} a {} value", v.type_name()))
}

fn number_of(v: &Value) -> Option<f64> {
    match *v {
        Value::Integer(i) => Some(i as f64),
        Value::Number(n) => Some(n),
        _ => None,
    }
}

fn lua_tag_at(lua: &Lua, (s, i): (Value, Value)) -> mlua::Result<MultiValue> {
    let Value::String(s) = s else {
        return Err(type_error("read tags from", &s));
    };
    let pos = number_of(&i)
        .filter(|n| n.fract() == 0.0)
        .ok_or_else(|| mlua::Error::RuntimeError("tag_at: position must be an integer".into()))?;
    let bytes = s.as_bytes();
    if pos < 1.0 || pos > bytes.len() as f64 || bytes[pos as usize - 1] != b'\\' {
        return Ok(MultiValue::from_vec(vec![
            Value::Nil,
            Value::Nil,
            Value::Number(pos + 1.0),
        ]));
    }
    let unit = tag_at(&bytes, pos as usize - 1);
    let bytes_or_nil = |b: Option<&[u8]>| match b {
        Some(b) => lua.create_string(b).map(Value::String),
        None => Ok(Value::Nil),
    };
    let mut out = vec![
        bytes_or_nil(unit.name)?,
        bytes_or_nil(unit.arg)?,
        (unit.next as i64 + 1).into_lua(lua)?,
    ];
    if unit.literal.is_some() {
        out.push(bytes_or_nil(unit.literal)?);
    }
    Ok(MultiValue::from_vec(out))
}

/// タグの値にする文字列のバイト列。文字列でなければ `TAG.arg` と同じエラー
pub(crate) fn arg_str(v: &Value) -> mlua::Result<Vec<u8>> {
    match v {
        Value::String(s) => Ok(s.as_bytes().to_vec()),
        _ => Err(type_error("escape", v)),
    }
}

fn arg_bytes(v: &Value) -> mlua::Result<Vec<u8>> {
    arg_str(v).map(|s| escape_arg(&s))
}

/// `\![` ＋ 引用とエスケープをした値を `,` でつないだ物 ＋ `]` を out に足す
pub(crate) fn push_bang(out: &mut Vec<u8>, parts: &[&[u8]]) {
    out.extend_from_slice(b"\\![");
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend(escape_arg(part));
    }
    out.push(b']');
}

/// `TAG.num` と同じ文字列
pub(crate) fn num_text(lua: &Lua, n: &Value) -> mlua::Result<Vec<u8>> {
    if let Value::String(s) = n {
        // Lua の版は数に直せる文字列を `n == math.floor(n)` で数と比べて偽になり、そのまま返す。
        return match lua.coerce_number(n.clone())? {
            Some(_) => Ok(s.as_bytes().to_vec()),
            None => Err(type_error("convert to number", n)),
        };
    }
    let Some(f) = number_of(n) else {
        return Err(type_error("convert to number", n));
    };
    match integer_decimal(f) {
        Some(d) => Ok(d.into_bytes()),
        None => concat_piece(lua, n),
    }
}

fn lua_tag_num(lua: &Lua, n: Value) -> mlua::Result<mlua::LuaString> {
    lua.create_string(num_text(lua, &n)?)
}

fn lua_tag_bang(lua: &Lua, parts: Value) -> mlua::Result<mlua::LuaString> {
    let Value::Table(parts) = parts else {
        return Err(type_error("index", &parts));
    };
    let parts = (1..=parts.raw_len())
        .map(|i| arg_str(&parts.raw_get::<Value>(i)?))
        .collect::<mlua::Result<Vec<_>>>()?;
    let mut out = Vec::new();
    push_bang(
        &mut out,
        &parts.iter().map(Vec::as_slice).collect::<Vec<_>>(),
    );
    lua.create_string(out)
}

/// タグの内部用の関数（`tag_at`・`tag_arg`・`tag_num`・`tag_bang`）を表に登録する。
pub(super) fn register_internal(lua: &Lua, internal: &Table) -> mlua::Result<()> {
    internal.set("tag_at", lua.create_function(lua_tag_at)?)?;
    internal.set(
        "tag_arg",
        lua.create_function(|lua, s: Value| lua.create_string(arg_bytes(&s)?))?,
    )?;
    internal.set("tag_num", lua.create_function(lua_tag_num)?)?;
    internal.set("tag_bang", lua.create_function(lua_tag_bang)?)?;
    Ok(())
}

#[cfg(test)]
#[path = "tag_tests.rs"]
mod tests;
