//! アクターの装い（`actor.font`）の切り替えと、`\c`・`\x` の後の出し直し。

use super::appearance::Key;
use super::tag::{Concern, concern_of, tag_at, type_error};
use mlua::{Lua, LuaString, Table, Value};

const RESET: &[u8] = br"\f[default]";

fn truthy(v: &Value) -> bool {
    !matches!(v, Value::Nil | Value::Boolean(false))
}

fn field(t: &Table, key: &str) -> mlua::Result<Table> {
    match t.raw_get::<Value>(key)? {
        Value::Table(x) => Ok(x),
        v => Err(type_error("index", &v)),
    }
}

/// 空でない文字列の `font` だけを装いとして返す。
fn font_of(font: &Value) -> Option<LuaString> {
    match font {
        Value::String(f) if !f.as_bytes().is_empty() => Some(f.clone()),
        _ => None,
    }
}

/// 空の装いの状態の表（`used`・`styled`・`any`）を作る。
pub(crate) fn new_state(lua: &Lua) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.raw_set("used", lua.create_table()?)?;
    t.raw_set("styled", lua.create_table()?)?;
    t.raw_set("any", false)?;
    Ok(t)
}

/// 装いの状態の置き場。`used[spot]`・`styled[spot]`・`any` の読み書き。
pub(crate) trait StyleStore {
    fn used(&self, spot: &Value) -> mlua::Result<bool>;
    fn styled(&self, spot: &Value) -> mlua::Result<bool>;
    fn set_used(&mut self, spot: &Value, v: bool) -> mlua::Result<()>;
    fn set_styled(&mut self, spot: &Value, v: bool) -> mlua::Result<()>;
    fn any(&self) -> mlua::Result<bool>;
    fn set_any(&mut self) -> mlua::Result<()>;
}

/// 殻が渡す Lua の表 `{ used, styled, any }`
impl StyleStore for Table {
    fn used(&self, spot: &Value) -> mlua::Result<bool> {
        Ok(truthy(&field(self, "used")?.raw_get(spot)?))
    }
    fn styled(&self, spot: &Value) -> mlua::Result<bool> {
        Ok(truthy(&field(self, "styled")?.raw_get(spot)?))
    }
    fn set_used(&mut self, spot: &Value, v: bool) -> mlua::Result<()> {
        field(self, "used")?.raw_set(spot, v)
    }
    fn set_styled(&mut self, spot: &Value, v: bool) -> mlua::Result<()> {
        field(self, "styled")?.raw_set(spot, v)
    }
    fn any(&self) -> mlua::Result<bool> {
        Ok(truthy(&self.raw_get::<Value>("any")?))
    }
    fn set_any(&mut self) -> mlua::Result<()> {
        self.raw_set("any", true)
    }
}

/// 組み立てが持つ装いの状態。スポットは Lua の表の鍵と同じ規則で見分ける。
// 組み立て（builder.rs）が使うまでは単体テストだけが使う
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Default)]
pub(crate) struct StyleState {
    /// (スポット, used, styled)
    spots: Vec<(Key, bool, bool)>,
    any: bool,
}

#[cfg_attr(not(test), allow(dead_code))]
impl StyleState {
    fn find(&self, spot: &Value) -> Option<&(Key, bool, bool)> {
        let k = Key::new(spot.clone());
        self.spots.iter().find(|e| e.0.same(&k))
    }

    fn entry(&mut self, spot: &Value) -> mlua::Result<&mut (Key, bool, bool)> {
        let k = Key::new(spot.clone());
        k.check()?;
        let i = match self.spots.iter().position(|e| e.0.same(&k)) {
            Some(i) => i,
            None => {
                self.spots.push((k, false, false));
                self.spots.len() - 1
            }
        };
        Ok(&mut self.spots[i])
    }
}

impl StyleStore for StyleState {
    fn used(&self, spot: &Value) -> mlua::Result<bool> {
        Ok(self.find(spot).is_some_and(|e| e.1))
    }
    fn styled(&self, spot: &Value) -> mlua::Result<bool> {
        Ok(self.find(spot).is_some_and(|e| e.2))
    }
    fn set_used(&mut self, spot: &Value, v: bool) -> mlua::Result<()> {
        self.entry(spot)?.1 = v;
        Ok(())
    }
    fn set_styled(&mut self, spot: &Value, v: bool) -> mlua::Result<()> {
        self.entry(spot)?.2 = v;
        Ok(())
    }
    fn any(&self) -> mlua::Result<bool> {
        Ok(self.any)
    }
    fn set_any(&mut self) -> mlua::Result<()> {
        self.any = true;
        Ok(())
    }
}

/// 話者の切り替えで出す戻すタグと装いのタグ。何も要らなければ空。
pub(crate) fn switch(
    state: &mut impl StyleStore,
    font: Option<&[u8]>,
    spot: &Value,
) -> mlua::Result<Vec<u8>> {
    let mut out = Vec::new();
    if let Some(font) = font {
        if state.used(spot)? {
            out.extend_from_slice(RESET);
        }
        out.extend_from_slice(font);
        state.set_styled(spot, true)?;
        state.set_any()?;
    } else if state.styled(spot)? {
        out.extend_from_slice(RESET);
    }
    state.set_used(spot, true)?;
    Ok(out)
}

/// `state.used[spot], state.styled[spot] = v, v`
fn set_both(state: &mut impl StyleStore, spot: &Value, v: bool) -> mlua::Result<()> {
    state.set_used(spot, v)?;
    state.set_styled(spot, v)
}

/// 引数の無い `\c`・`\x` の直後に装いを差し込む。差し込みが無ければ None。
///
/// `any` が偽かアクターが無いときは呼ぶ側が先に返す。
pub(crate) fn through_bytes(
    state: &mut impl StyleStore,
    font: Option<&[u8]>,
    spot: &Value,
    s: &[u8],
) -> mlua::Result<Option<Vec<u8>>> {
    let mut out = Vec::new();
    let (mut last, mut pos) = (0, 0);
    while let Some(off) = s[pos..].iter().position(|&b| b == b'\\') {
        let unit = tag_at(s, pos + off);
        if concern_of(&s[pos + off..unit.next]) == Concern::Clear {
            if let Some(font) = font {
                out.extend_from_slice(&s[last..unit.next]);
                out.extend_from_slice(font);
                last = unit.next;
                if unit.name == Some(b"x") {
                    set_both(state, &Value::Integer(0), true)?;
                }
            } else if unit.name == Some(b"c") && !spot.is_nil() {
                set_both(state, spot, false)?;
            }
        }
        pos = unit.next;
    }
    if last == 0 {
        return Ok(None);
    }
    out.extend_from_slice(&s[last..]);
    Ok(Some(out))
}

fn state_table(state: Value) -> mlua::Result<Table> {
    match state {
        Value::Table(t) => Ok(t),
        v => Err(type_error("index", &v)),
    }
}

/// 殻から呼ぶ `switch`。state が表でなければエラーにする。
fn lua_switch(lua: &Lua, (state, font, spot): (Value, Value, Value)) -> mlua::Result<LuaString> {
    let mut state = state_table(state)?;
    let font = font_of(&font);
    let font = font.as_ref().map(|f| f.as_bytes());
    lua.create_string(switch(&mut state, font.as_deref(), &spot)?)
}

/// 殻から呼ぶ `through`。state が表でなければエラーにし、差し込みが無ければ s をそのまま返す。
fn lua_through(
    lua: &Lua,
    (state, has_actor, font, spot, s): (Value, Value, Value, Value, Value),
) -> mlua::Result<Value> {
    let mut state = state_table(state)?;
    if !state.any()? || !truthy(&has_actor) {
        return Ok(s);
    }
    let Value::String(text) = &s else {
        return Err(type_error("index", &s));
    };
    let font = font_of(&font);
    let font = font.as_ref().map(|f| f.as_bytes());
    match through_bytes(&mut state, font.as_deref(), &spot, &text.as_bytes())? {
        Some(out) => Ok(Value::String(lua.create_string(out)?)),
        None => Ok(s),
    }
}

/// 装いの内部用の関数（`style_new`・`style_switch`・`style_through`）を表に登録する。
pub(super) fn register_internal(lua: &Lua, internal: &Table) -> mlua::Result<()> {
    internal.set("style_new", lua.create_function(|lua, ()| new_state(lua))?)?;
    internal.set("style_switch", lua.create_function(lua_switch)?)?;
    internal.set("style_through", lua.create_function(lua_through)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mlua::{Function, MultiValue};

    const F: &[u8] = br"\f[bold,1]";

    fn text(v: mlua::Result<Vec<u8>>) -> String {
        String::from_utf8(v.unwrap()).unwrap()
    }

    /// 殻の `through` を通す。s をそのまま返したら None。
    fn through_text(lua: &Lua, state: &Table, font: Option<&[u8]>, s: &str) -> Option<String> {
        let font = match font {
            Some(f) => Value::String(lua.create_string(f).unwrap()),
            None => Value::Nil,
        };
        let v = lua_through(
            lua,
            (
                Value::Table(state.clone()),
                Value::Boolean(true),
                font,
                Value::Integer(0),
                Value::String(lua.create_string(s).unwrap()),
            ),
        )
        .unwrap();
        let out = v.as_string().unwrap().to_str().unwrap().to_string();
        (out != s).then_some(out)
    }

    #[test]
    fn font_is_only_a_non_empty_string() {
        let lua = Lua::new();
        let state = new_state(&lua).unwrap();
        let sw: Function = lua.create_function(lua_switch).unwrap();
        for font in [Value::Nil, Value::Integer(5), Value::Boolean(true)] {
            assert_eq!(sw.call::<String>((&state, font, 0)).unwrap(), "");
        }
        assert_eq!(sw.call::<String>((&state, "", 0)).unwrap(), "");
        assert!(!state.raw_get::<bool>("any").unwrap());
        assert_eq!(
            sw.call::<String>((&state, r"\f[bold,1]", 0)).unwrap(),
            r"\f[default]\f[bold,1]"
        );
        assert!(state.raw_get::<bool>("any").unwrap());
    }

    #[test]
    fn second_switch_on_same_spot_resets_first() {
        let lua = Lua::new();
        let mut state = new_state(&lua).unwrap();
        let spot = Value::Integer(0);
        assert_eq!(text(switch(&mut state, Some(F), &spot)), r"\f[bold,1]");
        assert_eq!(
            text(switch(&mut state, Some(F), &spot)),
            r"\f[default]\f[bold,1]"
        );
        assert_eq!(
            text(switch(&mut state, Some(F), &Value::Integer(1))),
            r"\f[bold,1]"
        );
    }

    #[test]
    fn switch_to_actor_without_font_resets() {
        let lua = Lua::new();
        let mut state = new_state(&lua).unwrap();
        let spot = Value::Integer(0);
        assert_eq!(text(switch(&mut state, None, &spot)), "");
        switch(&mut state, Some(F), &spot).unwrap();
        assert_eq!(text(switch(&mut state, None, &spot)), r"\f[default]");
        assert_eq!(text(switch(&mut state, None, &Value::Integer(1))), "");
    }

    #[test]
    fn through_reinserts_after_bare_c_and_x() {
        let lua = Lua::new();
        let mut state = new_state(&lua).unwrap();
        switch(&mut state, Some(F), &Value::Integer(0)).unwrap();
        assert_eq!(
            through_text(
                &lua,
                &state,
                Some(F),
                r"a\cb\x\c[char,1]\_?\c\_?\x[noclear]"
            )
            .as_deref(),
            Some(r"a\c\f[bold,1]b\x\f[bold,1]\c[char,1]\_?\c\_?\x[noclear]")
        );
        assert_eq!(through_text(&lua, &state, Some(F), r"\\c\c[1]"), None);
        assert_eq!(through_text(&lua, &state, None, r"\c\x"), None);
    }

    #[test]
    fn through_returns_s_unchanged_until_a_font_was_shown() {
        let lua = Lua::new();
        let mut state = new_state(&lua).unwrap();
        switch(&mut state, None, &Value::Integer(0)).unwrap();
        assert_eq!(through_text(&lua, &state, Some(F), r"\c\x"), None);
        let th: Function = lua.create_function(lua_through).unwrap();
        // 型を見ずに返す
        let v: Value = th.call((&state, true, r"\f[bold,1]", 0, 5)).unwrap();
        assert_eq!(v, Value::Integer(5));
        switch(&mut state, Some(F), &Value::Integer(0)).unwrap();
        let v: Value = th.call((&state, false, r"\f[bold,1]", 0, 5)).unwrap();
        assert_eq!(v, Value::Integer(5));
        assert!(
            th.call::<Value>((&state, true, r"\f[bold,1]", 0, 5))
                .is_err()
        );
        assert!(
            th.call::<Value>(("state", false, Value::Nil, 0, "s"))
                .is_err()
        );
    }

    enum Op {
        Switch(Option<&'static [u8]>, Value),
        Through(Option<&'static [u8]>, Value, &'static [u8]),
    }

    fn apply(store: &mut impl StyleStore, ops: &[Op]) -> Vec<Result<Option<Vec<u8>>, ()>> {
        ops.iter()
            .map(|op| match op {
                Op::Switch(font, spot) => switch(store, *font, spot).map(Some),
                Op::Through(font, spot, s) => through_bytes(store, *font, spot, s),
            })
            .map(|r| r.map_err(|_| ()))
            .collect()
    }

    fn snapshot(store: &impl StyleStore, spots: &[Value]) -> Vec<(bool, bool)> {
        spots
            .iter()
            .map(|s| (store.used(s).unwrap(), store.styled(s).unwrap()))
            .collect()
    }

    #[test]
    fn lua_table_and_rust_value_stores_agree() {
        let lua = Lua::new();
        let s = |x: &str| Value::String(lua.create_string(x).unwrap());
        let g: &'static [u8] = br"\f[color,200,0,0]";
        let spots = [
            Value::Integer(0),
            Value::Integer(1),
            Value::Number(1.0),
            Value::Number(0.5),
            Value::Number(2f64.powi(40)),
            s("0"),
            s("x"),
            Value::Nil,
            Value::Number(f64::NAN),
        ];
        let ops = [
            Op::Through(Some(F), Value::Integer(0), br"\c\x"),
            Op::Switch(None, Value::Integer(0)),
            Op::Switch(Some(F), Value::Integer(0)),
            Op::Switch(Some(F), Value::Integer(0)),
            Op::Switch(Some(F), Value::Number(1.0)),
            Op::Switch(Some(g), Value::Integer(1)),
            Op::Switch(Some(F), s("0")),
            Op::Switch(None, Value::Number(0.5)),
            Op::Switch(Some(F), Value::Number(2f64.powi(40))),
            Op::Through(Some(F), Value::Integer(0), br"a\cb\x\c[char,1]\_?\c\\c\%c"),
            Op::Through(Some(F), Value::Integer(1), br"\x\x"),
            Op::Through(None, Value::Integer(1), br"\c\x\c"),
            Op::Through(None, Value::Nil, br"\c"),
            Op::Through(None, s("x"), br"\c"),
            Op::Through(Some(F), Value::Integer(0), b"\xff\\c\xfe a\\"),
            Op::Through(Some(F), Value::Integer(0), b"no tags"),
            Op::Switch(None, Value::Integer(1)),
            Op::Switch(Some(F), s("x")),
            Op::Switch(None, s("x")),
            Op::Switch(Some(F), Value::Nil),
            Op::Switch(None, Value::Number(f64::NAN)),
            Op::Through(None, Value::Number(f64::NAN), br"\c"),
        ];
        let table = new_state(&lua).unwrap();
        let mut table_store = table.clone();
        let mut value_store = StyleState::default();
        let from_table = apply(&mut table_store, &ops);
        let from_value = apply(&mut value_store, &ops);
        assert_eq!(from_table, from_value);
        assert!(from_table.iter().any(|r| r.is_err()));
        assert_eq!(
            snapshot(&table_store, &spots),
            snapshot(&value_store, &spots)
        );
        assert_eq!(table_store.any().unwrap(), value_store.any().unwrap());
        assert!(value_store.any().unwrap());
    }

    fn dump(v: &Value) -> String {
        match v {
            Value::Integer(i) => format!("n:{}", *i as f64),
            Value::Number(n) => format!("n:{n}"),
            Value::String(s) => format!("s:\"{}\"", s.as_bytes().escape_ascii()),
            Value::Table(t) => {
                let mut entries = Vec::new();
                t.for_each(|k: Value, v: Value| {
                    entries.push(format!("{}={}", dump(&k), dump(&v)));
                    Ok(())
                })
                .unwrap();
                entries.sort();
                format!("{{{}}}", entries.join(","))
            }
            other => format!("{other:?}"),
        }
    }

    /// 凍らせた移す前の `actor_style.lua` と、殻にした今の `actor_style.lua` を読み込む。
    fn old_and_new() -> (Lua, Table, Table) {
        let lua = Lua::new();
        let module = crate::sakura_script::register(&lua, None).unwrap();
        let package: Table = lua.globals().get("package").unwrap();
        let loaded: Table = package.get("loaded").unwrap();
        loaded.set("@pasta_sakura_script", module).unwrap();
        let dir = env!("CARGO_MANIFEST_DIR");
        package
            .set("path", format!("{dir}/pasta_scripts/?.lua"))
            .unwrap();
        let load = |p: String| -> Table { lua.load("return dofile(...)").call(p).unwrap() };
        let old = load(format!("{dir}/tests/fixtures/legacy_shell/actor_style.lua"));
        let new = load(format!("{dir}/pasta_scripts/pasta/shiori/actor_style.lua"));
        (lua, old, new)
    }

    const PRELUDE: &str = r#"
local STYLE = ...
local NEW, SW, TH = STYLE.new, STYLE.switch, STYLE.through
local F = { name = "F", font = "\\f[bold,1]" }
local G = { name = "G", font = "\\f[color,200,0,0]" }
local P = { name = "P" }
local E = { name = "E", font = "" }
local N = { name = "N", font = 5 }
local B = { name = "B", font = true }
"#;

    const SCENARIOS: &[&str] = &[
        "local s = NEW() return s",
        "local s = NEW() return s, SW(s, F, 0), SW(s, F, 0), SW(s, F, 1)",
        "local s = NEW() return s, SW(s, P, 0), SW(s, F, 0), SW(s, P, 0), SW(s, P, 0), SW(s, G, 0)",
        "local s = NEW() return s, SW(s, E, 0), SW(s, N, 1), SW(s, B, 2), SW(s, nil, 3), SW(s, false, 4)",
        "local s = NEW() return s, SW(s, F, 0), SW(s, F, '0'), SW(s, P, 0.5), SW(s, F, 2^40)",
        "local s = NEW() return s, TH(s, F, 0, '\\\\c\\\\x')",
        "local s = NEW() SW(s, P, 0) return s, TH(s, F, 0, '\\\\c\\\\x'), TH(s, F, 0, 5)",
        "local s = NEW() SW(s, F, 0) return s, TH(s, nil, 0, '\\\\c'), TH(s, false, 0, 5)",
        "local s = NEW() SW(s, F, 0) return s, TH(s, F, 0, 'a\\\\cb\\\\x\\\\c[char,1]\\\\x[noclear]\\\\_?\\\\c\\\\_?\\\\\\\\c\\\\%c')",
        "local s = NEW() SW(s, F, 1) return s, TH(s, F, 1, '\\\\x\\\\x')",
        "local s = NEW() SW(s, F, 0) return s, TH(s, P, 1, '\\\\c\\\\x\\\\c'), TH(s, P, nil, '\\\\c'), TH(s, E, 2, '\\\\c')",
        "local s = NEW() SW(s, F, 0) TH(s, P, 0, '\\\\c') return s, SW(s, F, 0), SW(s, P, 0), TH(s, F, 0, 'no tags')",
        "local s = NEW() SW(s, F, 0) return s, TH(s, F, 0, 'a\\\\'), TH(s, F, 0, '\\\\'), TH(s, F, 0, '\\\\c'), TH(s, F, 0, '\\255\\\\c\\254')",
        "local s = NEW() local u, st = s.used, s.styled SW(s, F, 0) TH(s, F, 0, '\\\\x') TH(s, P, 0, '\\\\c') return s, u == s.used, st == s.styled",
        "local s = NEW() s.used[0] = false s.styled[0] = false return s, SW(s, P, 0), SW(s, F, 0)",
        "local s = NEW() s.any = 1 s.used.x = 1 return s, SW(s, F, 'x'), TH(s, F, 'x', '\\\\c'), TH(s, P, 'x', '\\\\c')",
        "return TH('state', F, 0, 'x')",
        "local s = NEW() SW(s, F, 0) return s, TH(s, 'actor', 0, '\\\\c'), TH(s, F, 0, '')",
    ];

    const ERROR_SCENARIOS: &[&str] = &[
        "SW('state', F, 0)",
        "SW(NEW(), F, nil)",
        "SW(NEW(), P, nil)",
        "SW(NEW(), F, 0/0)",
        "local s = NEW() s.used = 5 SW(s, F, 0)",
        "local s = NEW() s.styled = 5 SW(s, F, 0)",
        "local s = NEW() SW(s, F, 0) TH(s, F, 0, 5)",
        "local s = NEW() SW(s, F, 0) TH(s, F, 0, nil)",
        "local s = NEW() SW(s, F, 0) TH(s, 5, 0, '\\\\c')",
        "local s = NEW() SW(s, F, 0) s.used = 5 TH(s, F, 0, '\\\\x')",
        "local s = NEW() SW(s, F, 0) TH(s, P, 0/0, '\\\\c')",
    ];

    fn run(lua: &Lua, body: &str, style: &Table) -> mlua::Result<String> {
        lua.load(format!("{PRELUDE}\n{body}"))
            .call::<MultiValue>(style)
            .map(|vs| vs.iter().map(dump).collect::<Vec<_>>().join(" | "))
    }

    #[test]
    fn agrees_with_lua_version() {
        let (lua, old, new) = old_and_new();
        let mut failures = Vec::new();
        for body in SCENARIOS {
            let want = run(&lua, body, &old).unwrap_or_else(|e| panic!("{body}\n{e}"));
            match run(&lua, body, &new) {
                Ok(got) if got == want => {}
                Ok(got) => failures.push(format!("{body}\n  want {want}\n  got  {got}")),
                Err(e) => failures.push(format!("{body}\n  error {e}")),
            }
        }
        for body in ERROR_SCENARIOS {
            assert!(
                run(&lua, body, &old).is_err(),
                "Lua version accepted: {body}"
            );
            if run(&lua, body, &new).is_ok() {
                failures.push(format!("{body}\n  no error"));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}
