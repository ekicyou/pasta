//! アクターの装い（`actor.font`）の切り替えと、`\c`・`\x` の後の出し直し。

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

/// 話者の切り替えで出す戻すタグと装いのタグ。何も要らなければ空。
pub(crate) fn switch(state: &Table, font: Option<&[u8]>, spot: &Value) -> mlua::Result<Vec<u8>> {
    let used = field(state, "used")?;
    let mut out = Vec::new();
    if let Some(font) = font {
        if truthy(&used.raw_get(spot)?) {
            out.extend_from_slice(RESET);
        }
        out.extend_from_slice(font);
        field(state, "styled")?.raw_set(spot, true)?;
        state.raw_set("any", true)?;
    } else if truthy(&field(state, "styled")?.raw_get(spot)?) {
        out.extend_from_slice(RESET);
    }
    used.raw_set(spot, true)?;
    Ok(out)
}

/// `state.used[spot], state.styled[spot] = v, v`
fn set_both(state: &Table, spot: &Value, v: bool) -> mlua::Result<()> {
    let (used, styled) = (field(state, "used")?, field(state, "styled")?);
    used.raw_set(spot, v)?;
    styled.raw_set(spot, v)
}

/// 引数の無い `\c`・`\x` の直後に装いを差し込む。差し込みが無ければ None（s をそのまま返す）。
pub(crate) fn through(
    state: &Table,
    has_actor: bool,
    font: Option<&[u8]>,
    spot: &Value,
    s: &Value,
) -> mlua::Result<Option<Vec<u8>>> {
    if !truthy(&state.raw_get::<Value>("any")?) || !has_actor {
        return Ok(None);
    }
    let Value::String(s) = s else {
        return Err(type_error("index", s));
    };
    let s = s.as_bytes();
    let mut out = Vec::new();
    let (mut last, mut pos) = (0, 0);
    while let Some(off) = s[pos..].iter().position(|&b| b == b'\\') {
        let unit = tag_at(&s, pos + off);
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
    let state = state_table(state)?;
    let font = font_of(&font);
    let font = font.as_ref().map(|f| f.as_bytes());
    lua.create_string(switch(&state, font.as_deref(), &spot)?)
}

/// 殻から呼ぶ `through`。state が表でなければエラーにし、差し込みが無ければ s をそのまま返す。
fn lua_through(
    lua: &Lua,
    (state, has_actor, font, spot, s): (Value, Value, Value, Value, Value),
) -> mlua::Result<Value> {
    let state = state_table(state)?;
    let font = font_of(&font);
    let font = font.as_ref().map(|f| f.as_bytes());
    match through(&state, truthy(&has_actor), font.as_deref(), &spot, &s)? {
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

    fn through_text(lua: &Lua, state: &Table, font: Option<&[u8]>, s: &str) -> Option<String> {
        let lua_s = Value::String(lua.create_string(s).unwrap());
        through(state, true, font, &Value::Integer(0), &lua_s)
            .unwrap()
            .map(|v| String::from_utf8(v).unwrap())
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
        let state = new_state(&lua).unwrap();
        let spot = Value::Integer(0);
        assert_eq!(text(switch(&state, Some(F), &spot)), r"\f[bold,1]");
        assert_eq!(
            text(switch(&state, Some(F), &spot)),
            r"\f[default]\f[bold,1]"
        );
        assert_eq!(
            text(switch(&state, Some(F), &Value::Integer(1))),
            r"\f[bold,1]"
        );
    }

    #[test]
    fn switch_to_actor_without_font_resets() {
        let lua = Lua::new();
        let state = new_state(&lua).unwrap();
        let spot = Value::Integer(0);
        assert_eq!(text(switch(&state, None, &spot)), "");
        switch(&state, Some(F), &spot).unwrap();
        assert_eq!(text(switch(&state, None, &spot)), r"\f[default]");
        assert_eq!(text(switch(&state, None, &Value::Integer(1))), "");
    }

    #[test]
    fn through_reinserts_after_bare_c_and_x() {
        let lua = Lua::new();
        let state = new_state(&lua).unwrap();
        switch(&state, Some(F), &Value::Integer(0)).unwrap();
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
        let state = new_state(&lua).unwrap();
        switch(&state, None, &Value::Integer(0)).unwrap();
        assert_eq!(through_text(&lua, &state, Some(F), r"\c\x"), None);
        let th: Function = lua.create_function(lua_through).unwrap();
        // 型を見ずに返す
        let v: Value = th.call((&state, true, r"\f[bold,1]", 0, 5)).unwrap();
        assert_eq!(v, Value::Integer(5));
        switch(&state, Some(F), &Value::Integer(0)).unwrap();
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
