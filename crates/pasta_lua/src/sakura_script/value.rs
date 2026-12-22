//! Lua の値の読み取りのうち、組み立ての複数のファイルが使うもの。

use mlua::Value;

pub(super) fn truthy(v: &Value) -> bool {
    !matches!(v, Value::Nil | Value::Boolean(false))
}
