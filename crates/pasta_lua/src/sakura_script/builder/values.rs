//! トークン・設定・アクターの表からの値の読み取り。

use super::super::builder_text::{LineToken, TokenKind};
use super::super::tag::{concat_piece, type_error};
use super::super::value::truthy;
use mlua::{BorrowedBytes, Lua, LuaString, Table, Value};
use std::ops::Deref;

/// アクターの表から `raw_get` で読み、無ければ表の `__index` だけをたどる（関数の `__index` は呼ばない）
pub(super) fn actor_field(
    actor: &Value,
    key: &LuaString,
    index: &LuaString,
) -> mlua::Result<Value> {
    let mut t = match actor {
        Value::Table(t) => t.clone(),
        // 文字列の添字は string の表を引く。組み立てが読む名前はそこに無い
        Value::String(_) => return Ok(Value::Nil),
        v => return Err(type_error("index", v)),
    };
    for _ in 0..=8 {
        let v: Value = t.raw_get(key)?;
        if !v.is_nil() {
            return Ok(v);
        }
        match t
            .metatable()
            .map(|mt| mt.raw_get::<Value>(index))
            .transpose()?
        {
            Some(Value::Table(next)) => t = next,
            _ => break,
        }
    }
    Ok(Value::Nil)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Talk,
    SakuraScript,
    Surface,
    Wait,
    Newline,
    Clear,
    RawScript,
    Choice,
    ChoiceTimeout,
    Cue,
    Spot,
    ClearSpot,
    Actor,
    Other,
}

impl Kind {
    pub(super) fn of(v: &Value) -> Kind {
        let Value::String(s) = v else {
            return Kind::Other;
        };
        match &*s.as_bytes() {
            b"talk" => Kind::Talk,
            b"sakura_script" => Kind::SakuraScript,
            b"surface" => Kind::Surface,
            b"wait" => Kind::Wait,
            b"newline" => Kind::Newline,
            b"clear" => Kind::Clear,
            b"raw_script" => Kind::RawScript,
            b"choice" => Kind::Choice,
            b"choice_timeout" => Kind::ChoiceTimeout,
            b"cue" => Kind::Cue,
            b"spot" => Kind::Spot,
            b"clear_spot" => Kind::ClearSpot,
            b"actor" => Kind::Actor,
            _ => Kind::Other,
        }
    }

    fn line(self) -> TokenKind {
        match self {
            Kind::Talk => TokenKind::Talk,
            Kind::SakuraScript => TokenKind::SakuraScript,
            Kind::Choice => TokenKind::Choice,
            Kind::Cue => TokenKind::Cue,
            _ => TokenKind::Other,
        }
    }

    pub(super) fn is_text(self) -> bool {
        matches!(self, Kind::Talk | Kind::SakuraScript)
    }
}

/// Lua の文字列を借りた物か、数を文字列にした物
pub(super) enum Bytes {
    Lua(BorrowedBytes),
    Own(Vec<u8>),
}

impl Deref for Bytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Bytes::Lua(b) => b,
            Bytes::Own(v) => v,
        }
    }
}

/// 台詞と sakura_script の `text`。`nil` は None、数は Lua の文字列化。ほかの型はエラー
pub(super) fn text_of(lua: &Lua, v: Value) -> mlua::Result<Option<Bytes>> {
    match v {
        Value::Nil => Ok(None),
        Value::String(s) => Ok(Some(Bytes::Lua(s.as_bytes()))),
        Value::Integer(_) | Value::Number(_) => Ok(Some(Bytes::Own(concat_piece(lua, &v)?))),
        v => Err(type_error("convert to string", &v)),
    }
}

/// 継ぎ目の並び（1 始まりのバイト位置）。`nil`・`false` は None
pub(super) fn seams_of(v: Value) -> mlua::Result<Option<Vec<usize>>> {
    let t = match v {
        Value::Table(t) => t,
        v if !truthy(&v) => return Ok(None),
        v => return Err(type_error("iterate over", &v)),
    };
    let mut out = Vec::new();
    for i in 1.. {
        let p = match t.raw_get::<Value>(i)? {
            Value::Nil => break,
            Value::Integer(p) if p >= 0 => p as usize,
            Value::Number(p) if p >= 0.0 && p.fract() == 0.0 => p as usize,
            v => return Err(type_error("compare", &v)),
        };
        out.push(p);
    }
    Ok(Some(out))
}

/// まとまりの中のトークン 1 つ
pub(super) struct Inner {
    pub(super) t: Option<Table>,
    pub(super) kind: Kind,
    pub(super) text: Option<Bytes>,
    pub(super) seams: Option<Vec<usize>>,
}

impl Inner {
    pub(super) fn line(&self) -> LineToken<'_> {
        LineToken {
            kind: self.kind.line(),
            text: self.text.as_deref(),
            seams: self.seams.as_deref(),
        }
    }
}

/// 数の設定。`nil`・`false` は既定（Lua の `config.x or 既定`）
pub(super) fn ratio(lua: &Lua, v: &Value, default: f64) -> mlua::Result<f64> {
    if truthy(v) {
        number(lua, v)
    } else {
        Ok(default)
    }
}

/// 算術に使う数。数に直せる文字列は Lua の算術と同じに数にする
pub(super) fn number(lua: &Lua, v: &Value) -> mlua::Result<f64> {
    match v {
        Value::Integer(i) => Ok(*i as f64),
        Value::Number(n) => Ok(*n),
        Value::String(_) => lua
            .coerce_number(v.clone())?
            .ok_or_else(|| type_error("perform arithmetic on", v)),
        v => Err(type_error("perform arithmetic on", v)),
    }
}

pub(super) fn string_of(v: &Value) -> mlua::Result<BorrowedBytes> {
    match v {
        Value::String(s) => Ok(s.as_bytes()),
        v => Err(type_error("index", v)),
    }
}

/// 表か、偽なら None。ほかの型は添字のエラー
pub(super) fn table_or_none(v: Value) -> mlua::Result<Option<Table>> {
    match v {
        Value::Table(t) => Ok(Some(t)),
        v if !truthy(&v) => Ok(None),
        v => Err(type_error("index", &v)),
    }
}
