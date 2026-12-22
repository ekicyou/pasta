//! Lua の値の読み取りのうち、組み立ての複数のファイルが使うもの。

use super::tag::type_error;
use mlua::{IntoLua, Value};

pub(super) fn truthy(v: &Value) -> bool {
    !matches!(v, Value::Nil | Value::Boolean(false))
}

pub(super) fn index(v: &Value, key: impl IntoLua) -> mlua::Result<Value> {
    match v {
        Value::Table(t) => t.raw_get(key),
        _ => Err(type_error("index", v)),
    }
}

pub(super) fn number_of(v: &Value) -> Option<f64> {
    match *v {
        Value::Integer(i) => Some(i as f64),
        Value::Number(n) => Some(n),
        _ => None,
    }
}

pub(super) fn is_str(v: &Value, s: &str) -> bool {
    matches!(v, Value::String(x) if x.as_bytes() == s.as_bytes())
}
