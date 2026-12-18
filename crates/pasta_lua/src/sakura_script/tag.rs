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
    // LuaJIT は `(int64_t)n` で変換する。x86・x64 の変換は NaN と範囲の外を i64::MIN にする。
    let limit = 2f64.powi(63);
    let k = if n.is_nan() || !(-limit..limit).contains(&n) {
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
mod tests {
    use super::*;

    type Row = (
        usize,
        Option<&'static [u8]>,
        Option<&'static [u8]>,
        usize,
        Option<&'static [u8]>,
    );

    /// 入力と、左から読んだときに現れる `\` ごとの (位置, 名前, 引数, 次の位置, 囲みの中身)。
    #[rustfmt::skip]
    const CASES: &[(&[u8], &[Row])] = &[
    (br#"\nHello"#, &[(0, Some(br#"n"#), None, 2, None)]),
    (br#"\w9OK"#, &[(0, Some(br#"w9"#), None, 3, None)]),
    (br#"\w0"#, &[(0, Some(br#"w"#), None, 2, None)]),
    (br#"\s12"#, &[(0, Some(br#"s1"#), None, 3, None)]),
    (br#"\_w[100]"#, &[(0, Some(br#"_w"#), Some(br#"100"#), 8, None)]),
    (br#"\__w[1]"#, &[(0, Some(br#"__w"#), Some(br#"1"#), 7, None)]),
    (br#"\![raise,X,"a]b"]"#, &[(0, Some(br#"!"#), Some(br#"raise,X,"a]b""#), 17, None)]),
    (br#"\q[a\]b,X]"#, &[(0, Some(br#"q"#), Some(br#"a\]b,X"#), 10, None)]),
    (br#"\s[0"#, &[(0, Some(br#"s"#), None, 2, None)]),
    (br#"\\"#, &[(0, None, None, 2, None)]),
    (br#"\%"#, &[(0, None, None, 2, None)]),
    (b"\\\xe3\x81\x82", &[(0, None, None, 1, None)]),
    (b"\xe3\x81\x82\\", &[(3, None, None, 4, None)]),
    (br#"\_?\s[1]\_?"#, &[(0, Some(br#"_?"#), None, 11, Some(br#"\s[1]"#))]),
    (br#"\_?abc"#, &[(0, Some(br#"_?"#), None, 3, None)]),
    (br#"\-"#, &[(0, Some(br#"-"#), None, 2, None)]),
    (br#"\+"#, &[(0, Some(br#"+"#), None, 2, None)]),
    (br#"\*"#, &[(0, Some(br#"*"#), None, 2, None)]),
    (br#"\&[amp]"#, &[(0, Some(br#"&"#), Some(br#"amp"#), 7, None)]),
    (br#"\s3[x]"#, &[(0, Some(br#"s3"#), None, 3, None)]),
    (br#"\_"#, &[(0, None, None, 1, None)]),
    (br#"\n!?"#, &[(0, Some(br#"n"#), None, 2, None)]),
    (br#"\_?\_?"#, &[(0, Some(br#"_?"#), None, 6, Some(br#""#))]),
    (br#"\q[5"x,OnX]"#, &[(0, Some(br#"q"#), Some(br#"5"x,OnX"#), 11, None)]),
    (br#"\![raise,X,a"]b]"#, &[(0, Some(br#"!"#), Some(br#"raise,X,a""#), 14, None)]),
    (br#"\q["a]b"c,X]z"#, &[(0, Some(br#"q"#), Some(br#""a]b"c,X"#), 12, None)]),
    (br#"\q[a\,"b]c"]"#, &[(0, Some(br#"q"#), Some(br#"a\,"b"#), 9, None)]),
    (br#"\![a,"b""c]d"]e"#, &[(0, Some(br#"!"#), Some(br#"a,"b""c]d""#), 14, None)]),
    (br#"\![call,ghost,"the ""Name"""]"#, &[(0, Some(br#"!"#), Some(br#"call,ghost,"the ""Name""""#), 29, None)]),
    (br#"\q["abc,OnX]y"#, &[(0, Some(br#"q"#), None, 2, None)]),
    (br#"\![a,"b""]"#, &[(0, Some(br#"!"#), None, 2, None)]),
    (br#"\_?a\_!b\_?"#, &[(0, Some(br#"_?"#), None, 11, Some(br#"a\_!b"#))]),
    (br#"\_!a\_?b\_!c"#, &[(0, Some(br#"_!"#), None, 11, Some(br#"a\_?b"#))]),
    (br#"C:\\new"#, &[(2, None, None, 4, None)]),
    (b"100\\%\xe3\x81\xa7\xe3\x81\x99", &[(3, None, None, 5, None)]),
    (br#"\\s[0]"#, &[(0, None, None, 2, None)]),
    (br#"\\\s[0]"#, &[(0, None, None, 2, None), (2, Some(br#"s"#), Some(br#"0"#), 7, None)]),
    (br#"\h\s[0]\_w[500]\![open,inputbox]\-\+\*\_?\&[ID]\n\w8\e"#, &[(0, Some(br#"h"#), None, 2, None), (2, Some(br#"s"#), Some(br#"0"#), 7, None), (7, Some(br#"_w"#), Some(br#"500"#), 15, None), (15, Some(br#"!"#), Some(br#"open,inputbox"#), 32, None), (32, Some(br#"-"#), None, 34, None), (34, Some(br#"+"#), None, 36, None), (36, Some(br#"*"#), None, 38, None), (38, Some(br#"_?"#), None, 41, None), (41, Some(br#"&"#), Some(br#"ID"#), 47, None), (47, Some(br#"n"#), None, 49, None), (49, Some(br#"w8"#), None, 52, None), (52, Some(br#"e"#), None, 54, None)]),
    (br#"\q[abc"#, &[(0, Some(br#"q"#), None, 2, None)]),
    (br#"\![a,"b"#, &[(0, Some(br#"!"#), None, 2, None)]),
    (br#"\_!abc"#, &[(0, Some(br#"_!"#), None, 3, None)]),
    (br#"\_?[x]"#, &[(0, Some(br#"_?"#), Some(br#"x"#), 6, None)]),
    (br#"\_?[x]\_?"#, &[(0, Some(br#"_?"#), None, 9, Some(br#"[x]"#))]),
    (br#"a\"#, &[(1, None, None, 2, None)]),
    (br#"\q[a\"#, &[(0, Some(br#"q"#), None, 2, None), (4, None, None, 5, None)]),
    (br#"\__?\_?"#, &[(0, Some(br#"__?"#), None, 4, None), (4, Some(br#"_?"#), None, 7, None)]),
    (b"\\q[\xff\xfe]", &[(0, Some(br#"q"#), Some(b"\xff\xfe"), 6, None)]),
    (b"\\_?\xff\x80\\_?", &[(0, Some(br#"_?"#), None, 8, Some(b"\xff\x80"))]),
    (b"\\![a,\"\xff,\"]", &[(0, Some(br#"!"#), Some(b"a,\"\xff,\""), 10, None)]),
    (b"\\\xff", &[(0, None, None, 1, None)]),
    (b"\\_?\xe3\x81\\_?x", &[(0, Some(br#"_?"#), None, 8, Some(b"\xe3\x81"))]),
    (b"\\q[\xe3\x81]\\_!\xff", &[(0, Some(br#"q"#), Some(b"\xe3\x81"), 6, None), (6, Some(br#"_!"#), None, 9, None)]),
    ];

    #[test]
    fn tag_at_reads_each_unit() {
        let mut failures = Vec::new();
        for &(input, rows) in CASES {
            let mut got = Vec::new();
            let mut pos = 0;
            while let Some(off) = input[pos..].iter().position(|&b| b == b'\\') {
                let t = tag_at(input, pos + off);
                got.push((pos + off, t.name, t.arg, t.next, t.literal));
                pos = t.next;
            }
            if got != rows {
                failures.push(format!(
                    "{:?}\n  want {rows:?}\n  got  {got:?}",
                    String::from_utf8_lossy(input)
                ));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn wait_fast_path_matches_regex() {
        let fast: &[&[u8]] = &[
            br"\w1",
            br"\w9OK",
            br"\w5[x]",
            br"\w8\e",
            br"\_w[0]",
            br"\_w[500]",
            br"\_w[0123]x",
            br"\_w[12]]",
        ];
        let slow: &[&[u8]] = &[
            br"\w0",
            br"\w",
            br"\wa",
            br"\_w",
            br"\_w[]",
            br"\_w[12",
            br"\_w[1a]",
            br"\_w[-1]",
            br"\_w[1,2]",
            br"\__w[1]",
            br"\_w12]",
        ];
        for (inputs, taken) in [(fast, true), (slow, false)] {
            for &s in inputs {
                let name = String::from_utf8_lossy(s);
                assert_eq!(wait_tag_len(s).is_some(), taken, "{name}");
                assert_eq!(tag_at(s, 0), split_unit(s, 0, regex_len(s)), "{name}");
            }
        }
    }

    #[test]
    fn column_move_of_classifies_units() {
        let moving: &[(&[u8], ColumnMove)] = &[
            (br"\n", ColumnMove::Next),
            (br"\n[180]", ColumnMove::Next),
            (br"\n[half]", ColumnMove::Next),
            (br"\c", ColumnMove::First),
            (br"\_l[-295,0]", ColumnMove::Jump),
        ];
        for &(unit, want) in moving {
            assert_eq!(column_move_of(unit), Some(want), "{unit:?}");
        }
        let still: &[&[u8]] = &[
            br"\c[line,1]",
            br"\x",
            br"\x[noclear]",
            br"\_q",
            br"\_w[50]",
            br"\s[1]",
            br"\0",
            br"\p[1]",
            br"\b[2]",
            br"\\",
            br"\%",
            br"\_?\n\_?",
            br"\_!\c\_!",
        ];
        for &unit in still {
            assert_eq!(column_move_of(unit), None, "{unit:?}");
        }
    }

    #[test]
    fn concern_of_classifies_units() {
        for unit in [
            &br"\s[5]"[..],
            br"\s3",
            br"\0",
            br"\h",
            br"\p[2]",
            br"\![bind,a,b,1]",
        ] {
            assert_eq!(concern_of(unit), Concern::Look, "{unit:?}");
        }
        for unit in [&br"\c"[..], br"\x"] {
            assert_eq!(concern_of(unit), Concern::Clear, "{unit:?}");
        }
        for unit in [
            &br"\c[char,1]"[..],
            br"\x[noclear]",
            br"\n",
            br"\_w[5]",
            br"\\",
            br"\",
            br"\_?\s[1]\_?",
            br"\![raise,X]",
        ] {
            assert_eq!(concern_of(unit), Concern::Nothing, "{unit:?}");
        }
    }

    /// 単位の判定を、移す前と今の `sakura_builder.lua` の `read_unit`・`column_move` と比べる。
    #[test]
    fn judgements_match_lua_builder() {
        let lua = Lua::new();
        let module = crate::sakura_script::register(&lua, None).unwrap();
        let package: Table = lua.globals().get("package").unwrap();
        let loaded: Table = package.get("loaded").unwrap();
        loaded.set("@pasta_sakura_script", module).unwrap();
        loaded
            .set("@pasta_log", lua.create_table().unwrap())
            .unwrap();
        let dir = env!("CARGO_MANIFEST_DIR");
        package
            .set(
                "path",
                format!("{dir}/pasta_scripts/?.lua;{dir}/pasta_scripts/?/init.lua"),
            )
            .unwrap();
        let extra: &[&[u8]] = &[
            br"\n[180]",
            br"\c",
            br"\c[char,1]",
            br"\x",
            br"\_l[1,2]",
            br"\_l",
            br"\_u[0x01]",
            br"\_m[0x01]",
            br"\_![x]",
            br"\_?[abc]",
            br"\_!a\_!",
        ];
        let inputs: Vec<&[u8]> = CASES
            .iter()
            .map(|c| c.0)
            .chain(extra.iter().copied())
            .collect();
        let builders = [
            format!("{dir}/pasta_scripts/pasta/shiori/sakura_builder.lua"),
            format!("{dir}/tests/fixtures/legacy_shell/sakura_builder.lua"),
        ];
        for path in builders {
            let units: mlua::Function = lua
                .load(
                    r#"
                    local B = dofile(...)
                    local read_unit, column_move = B._internal.read_unit, B._internal.column_move
                    local tag_at = require("@pasta_sakura_script")._internal.tag_at
                    return function(s, is_talk)
                        local out, i = {}, 1
                        while true do
                            i = s:find("\\", i, true)
                            if not i then return out end
                            local next_pos, visible = read_unit(s, i, #s + 1, is_talk)
                            local name, arg = tag_at(s, i)
                            out[#out + 1] = { i, next_pos, visible, column_move(name, arg) or false }
                            i = next_pos
                        end
                    end
                    "#,
                )
                .call(path.as_str())
                .unwrap();
            for &s in &inputs {
                for is_talk in [true, false] {
                    let got: Vec<(usize, usize, bool, Value)> = units
                        .call::<Vec<Table>>((lua.create_string(s).unwrap(), is_talk))
                        .unwrap()
                        .into_iter()
                        .map(|t| {
                            (
                                t.get(1).unwrap(),
                                t.get(2).unwrap(),
                                t.get(3).unwrap(),
                                t.get(4).unwrap(),
                            )
                        })
                        .collect();
                    let mut want = Vec::new();
                    let mut pos = 0;
                    while let Some(off) = s[pos..].iter().position(|&b| b == b'\\') {
                        let i = pos + off;
                        let unit = &s[i..tag_at(s, i).next];
                        let visible = match shows_of(unit) {
                            Shows::Text => true,
                            Shows::Escape => is_talk,
                            Shows::Nothing => false,
                        };
                        let column = match column_move_of(unit) {
                            Some(ColumnMove::Next) => "next",
                            Some(ColumnMove::First) => "first",
                            Some(ColumnMove::Jump) => "jump",
                            None => "",
                        };
                        want.push((i + 1, i + unit.len() + 1, visible, column));
                        pos = i + unit.len();
                    }
                    let got: Vec<_> = got
                        .iter()
                        .map(|(i, n, v, c)| {
                            let c = c
                                .as_string()
                                .map(|c| c.to_string_lossy())
                                .unwrap_or_default();
                            (*i, *n, *v, c)
                        })
                        .collect();
                    let want: Vec<_> = want
                        .into_iter()
                        .map(|(i, n, v, c)| (i, n, v, c.to_string()))
                        .collect();
                    assert_eq!(
                        got,
                        want,
                        "{path} {:?} talk={is_talk}",
                        String::from_utf8_lossy(s)
                    );
                }
            }
        }
    }

    #[test]
    fn next_named_tag_skips_unnamed_units() {
        let s = br"a\\b\%\@\s[1]d";
        let t = next_named_tag(s, 0).unwrap();
        assert_eq!(
            (t.name, t.arg, t.next),
            (Some(&b"s"[..]), Some(&b"1"[..]), 13)
        );
        assert_eq!(next_named_tag(s, 13), None);
        assert_eq!(next_named_tag(s, s.len() + 1), None);

        let t = next_named_tag(br"x\_?\s[0]\_?", 0).unwrap();
        assert_eq!(
            (t.name, t.literal),
            (Some(&b"_?"[..]), Some(&br"\s[0]"[..]))
        );
    }

    #[test]
    fn escape_arg_matches_tag_arg() {
        let cases: &[(&[u8], &[u8])] = &[
            (br"a\b", br"a\\b"),
            (b"a%b", br"a\%b"),
            (b"a]b", br"a\]b"),
            (b"a,b", br#""a,b""#),
            (br#"a"b"#, br#""a""b""#),
            (br"\,", br#""\\,""#),
            (br#"%""#, br#""\%""""#),
            (br#"],""#, br#""\],""""#),
            (br#"\%]\,""#, br#""\\\%\]\\,""""#),
            (b"", b""),
            (b"\xff,", b"\"\xff,\""),
        ];
        for &(input, want) in cases {
            assert_eq!(
                escape_arg(input),
                want,
                "{:?}",
                String::from_utf8_lossy(input)
            );
        }
    }

    #[test]
    fn integer_decimal_only_for_safe_integers() {
        let two53 = 2f64.powi(53);
        assert_eq!(integer_decimal(0.0).as_deref(), Some("0"));
        assert_eq!(integer_decimal(-0.0).as_deref(), Some("0"));
        assert_eq!(integer_decimal(-7.0).as_deref(), Some("-7"));
        assert_eq!(integer_decimal(1e15).as_deref(), Some("1000000000000000"));
        assert_eq!(
            integer_decimal(two53 - 1.0).as_deref(),
            Some("9007199254740991")
        );
        assert_eq!(integer_decimal(1.5), None);
        assert_eq!(integer_decimal(two53), None);
        assert_eq!(integer_decimal(-two53), None);
        assert_eq!(integer_decimal(f64::INFINITY), None);
        assert_eq!(integer_decimal(f64::NEG_INFINITY), None);
        assert_eq!(integer_decimal(f64::NAN), None);
    }

    fn internal() -> (Lua, Table) {
        let lua = Lua::new();
        let t = lua.create_table().unwrap();
        register_internal(&lua, &t).unwrap();
        (lua, t)
    }

    fn call<R: mlua::FromLuaMulti>(
        t: &Table,
        name: &str,
        args: impl mlua::IntoLuaMulti,
    ) -> mlua::Result<R> {
        t.get::<mlua::Function>(name).unwrap().call(args)
    }

    #[test]
    fn tag_num_matches_lua_tag_num() {
        let (lua, t) = internal();
        let cases: &[(&str, &str)] = &[
            ("0", "0"),
            ("-0", "0"),
            ("1.5", "1.5"),
            ("1e15", "1000000000000000"),
            ("2^53 - 1", "9007199254740991"),
            ("2^53", "9.007199254741e+15"),
            ("-2^53", "-9.007199254741e+15"),
            ("1e16", "1e+16"),
            ("math.huge", "inf"),
            ("-math.huge", "-inf"),
            ("0/0", "nan"),
            ("'3.0'", "3.0"),
            ("' 5 '", " 5 "),
            ("'0x10'", "0x10"),
        ];
        for &(expr, want) in cases {
            let v: Value = lua.load(format!("return {expr}")).eval().unwrap();
            let got: String = call(&t, "tag_num", v).unwrap();
            assert_eq!(got, want, "{expr}");
        }
        assert!(call::<String>(&t, "tag_num", "abc").is_err());
        assert!(call::<String>(&t, "tag_num", Value::Nil).is_err());
        assert!(call::<String>(&t, "tag_num", true).is_err());
    }

    #[test]
    fn format_d_matches_string_format() {
        let lua = Lua::new();
        let exprs = [
            "0",
            "-0",
            "1.5",
            "-1.5",
            "0.999",
            "-0.999",
            "2^31",
            "-2^31 - 1",
            "2^40",
            "2^53 + 2",
            "2^63",
            "-2^63",
            "2^64",
            "-2^64",
            "1e300",
            "math.huge",
            "-math.huge",
            "0/0",
            "'12'",
            "' 7 '",
            "'0x10'",
            "'1.9'",
            "'-2.5e1'",
            "'inf'",
            "'nan'",
        ];
        for expr in exprs {
            let v: Value = lua.load(format!("return {expr}")).eval().unwrap();
            let want: mlua::Result<String> = lua
                .load(format!(r#"return string.format("%d", {expr})"#))
                .eval();
            match want {
                Ok(want) => assert_eq!(format_d(&lua, &v).unwrap(), want, "{expr}"),
                Err(_) => assert!(format_d(&lua, &v).is_err(), "{expr}"),
            }
        }
        for expr in ["nil", "true", "{}", "'abc'", "''"] {
            let v: Value = lua.load(format!("return {expr}")).eval().unwrap();
            assert!(
                lua.load(format!(r#"return string.format("%d", {expr})"#))
                    .eval::<String>()
                    .is_err()
            );
            assert!(format_d(&lua, &v).is_err(), "{expr}");
        }
        let big: Value = lua.load("return 2^40").eval().unwrap();
        #[cfg(target_pointer_width = "32")]
        assert!(matches!(big, Value::Number(_)), "{big:?}");
        #[cfg(target_pointer_width = "64")]
        assert!(matches!(big, Value::Integer(_)), "{big:?}");
        assert_eq!(format_d(&lua, &big).unwrap(), "1099511627776");
    }

    #[test]
    fn tag_num_same_for_integer_and_number_values() {
        let (lua, t) = internal();
        let v: Value = lua.load("return 2^40").eval().unwrap();
        #[cfg(target_pointer_width = "32")]
        assert!(matches!(v, Value::Number(_)), "{v:?}");
        #[cfg(target_pointer_width = "64")]
        assert!(matches!(v, Value::Integer(_)), "{v:?}");
        let want = "1099511627776";
        assert_eq!(call::<String>(&t, "tag_num", v).unwrap(), want);
        assert_eq!(
            call::<String>(&t, "tag_num", Value::Number(2f64.powi(40))).unwrap(),
            want
        );
    }

    #[test]
    fn tag_arg_matches_lua_tag_arg_and_rejects_numbers() {
        let (_lua, t) = internal();
        for (input, want) in [("a\\b", "a\\\\b"), ("a,b", "\"a,b\""), ("", "")] {
            assert_eq!(call::<String>(&t, "tag_arg", input).unwrap(), want);
        }
        assert!(call::<String>(&t, "tag_arg", 5).is_err());
        assert!(call::<String>(&t, "tag_arg", Value::Nil).is_err());
    }

    #[test]
    fn tag_bang_matches_lua_tag_bang() {
        let (lua, t) = internal();
        let parts: Table = lua
            .load(r#"return { "set", "x", "a\\,b", 'q"r', "]" }"#)
            .eval()
            .unwrap();
        assert_eq!(
            call::<String>(&t, "tag_bang", parts).unwrap(),
            r#"\![set,x,"a\\,b","q""r",\]]"#
        );
        assert_eq!(
            call::<String>(&t, "tag_bang", lua.create_table().unwrap()).unwrap(),
            r"\![]"
        );
        let with_num: Table = lua.load("return { 'a', 1 }").eval().unwrap();
        assert!(call::<String>(&t, "tag_bang", with_num).is_err());
    }

    #[test]
    fn lua_tag_at_returns_one_based_positions_and_value_counts() {
        let (lua, t) = internal();
        let f: mlua::Function = t.get("tag_at").unwrap();
        let run = |s: &[u8], i: Value| -> Vec<Value> {
            f.call::<MultiValue>((lua.create_string(s).unwrap(), i))
                .unwrap()
                .into_vec()
        };
        let str_of = |v: &Value| v.as_string().map(|s| s.as_bytes().to_vec());
        let num_of = |v: &Value| number_of(v);

        let got = run(br"x\s[1]y", Value::Integer(2));
        assert_eq!(got.len(), 3);
        assert_eq!(str_of(&got[0]), Some(b"s".to_vec()));
        assert_eq!(str_of(&got[1]), Some(b"1".to_vec()));
        assert_eq!(num_of(&got[2]), Some(7.0));

        let got = run(br"\_?\s[1]\_?", Value::Number(1.0));
        assert_eq!(got.len(), 4);
        assert_eq!(str_of(&got[0]), Some(b"_?".to_vec()));
        assert!(got[1].is_nil());
        assert_eq!(num_of(&got[2]), Some(12.0));
        assert_eq!(str_of(&got[3]), Some(br"\s[1]".to_vec()));

        let got = run(br"\_?\_?", Value::Integer(1));
        assert_eq!(got.len(), 4);
        assert_eq!(str_of(&got[3]), Some(Vec::new()));

        let got = run(br"\\", Value::Integer(1));
        assert_eq!(got.len(), 3);
        assert!(got[0].is_nil() && got[1].is_nil());
        assert_eq!(num_of(&got[2]), Some(3.0));

        for (s, i, next) in [
            (&b"xs1"[..], 1.0, 2.0),
            (br"\n", 0.0, 1.0),
            (br"\n", 3.0, 4.0),
            (br"\n", -5.0, -4.0),
        ] {
            let got = run(s, Value::Number(i));
            assert_eq!(got.len(), 3);
            assert!(got[0].is_nil() && got[1].is_nil());
            assert_eq!(num_of(&got[2]), Some(next), "{i}");
        }

        let s = lua.create_string(br"\n").unwrap();
        assert!(f.call::<MultiValue>((s.clone(), 1.5)).is_err());
        assert!(f.call::<MultiValue>((s, "1")).is_err());
        assert!(f.call::<MultiValue>((5, 1)).is_err());
    }
}
