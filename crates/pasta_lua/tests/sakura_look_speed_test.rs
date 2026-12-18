//! 組み立て 1 回のうち、見た目の記録・復旧と装いの関数だけの時間を測って出力する。
//!
//! 走らせ方: `cargo test -p pasta_lua --release --test sakura_look_speed_test -- --nocapture`
//! （x86 は `--target i686-pc-windows-msvc` を足す）。
//! 入力は `sakura_build_speed_test.rs` の `SETUP` をそのまま使う。1 回組み立てて
//! `_internal` の `appearance_*`・`style_*` が受けた引数を録り、同じ順で呼び直す。
//! 今の組み立ては Rust の中で完結して Lua からこれらを呼ばないので、録るのは凍らせた旧版の組み立てで行う。
//! 時間では落とさない。ほかのテストと並んで走らないよう 1 本だけの別のファイルに置く。

use mlua::prelude::*;
use pasta_lua::context::TranspileContext;
use pasta_lua::loader::PersistenceConfig;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const ITERATIONS: u32 = 500;

const BUILD_PROBE: &str = include_str!("sakura_build_speed_test.rs");

const RECORD: &str = r##"
local INTERNAL = require("@pasta_sakura_script")._internal
local unpack = table.unpack or unpack

local function deep_copy(v)
    if type(v) ~= "table" then return v end
    local c = {}
    for k, x in pairs(v) do c[k] = deep_copy(x) end
    return setmetatable(c, getmetatable(v))
end

local calls, state_index, initial_states, counts = {}, {}, {}, {}

for _, name in ipairs({
    "appearance_observe", "appearance_restore", "appearance_write_all",
    "style_switch", "style_through",
}) do
    local f = INTERNAL[name]
    INTERNAL[name] = function(state, ...)
        if state_index[state] == nil then
            initial_states[#initial_states + 1] = deep_copy(state)
            state_index[state] = #initial_states
        end
        local result = f(state, ...)
        calls[#calls + 1] = {
            f = f, si = state_index[state], n = select("#", ...), args = { ... }, result = result,
        }
        counts[name] = (counts[name] or 0) + 1
        return result
    end
end

-- 計る回の外で作る。呼び直しは記録の表をその場で書き換えるので、1 回ごとに新しい組を使う
function look_prepare(iterations)
    local sets = {}
    for k = 1, iterations do
        local s = {}
        for i, st in ipairs(initial_states) do s[i] = deep_copy(st) end
        sets[k] = s
    end
    collectgarbage()
    return sets
end

function look_replay(sets)
    for k = 1, #sets do
        local s = sets[k]
        for i = 1, #calls do
            local c = calls[i]
            c.f(s[c.si], unpack(c.args, 1, c.n))
        end
    end
end

-- 録った戻り値と同じになることで、記録の表を作り直せていることを確かめる
function look_check()
    local s = look_prepare(1)[1]
    for i, c in ipairs(calls) do
        local r = c.f(s[c.si], unpack(c.args, 1, c.n))
        if r ~= c.result then
            error(("%d 回目の呼び直しの戻り値が違う: %s / %s"):format(i, tostring(r), tostring(c.result)))
        end
    end
    local names = {}
    for name, n in pairs(counts) do names[#names + 1] = name .. " " .. n end
    table.sort(names)
    return #calls, table.concat(names, "・")
end
"##;

fn build_probe_setup() -> &'static str {
    let start = BUILD_PROBE
        .find("const SETUP: &str = r#\"")
        .expect("組み立ての計測に SETUP がある")
        + "const SETUP: &str = r#\"".len();
    let len = BUILD_PROBE[start..]
        .find("\"#;")
        .expect("SETUP が閉じている");
    &BUILD_PROBE[start..start + len]
}

fn lua_with_builtins() -> LuaResult<Lua> {
    let lua = Lua::new();
    let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let scripts = crate_dir.join("pasta_scripts");
    let scriptlibs = crate_dir.join("scriptlibs");
    let package_path = format!(
        "{0}/?.lua;{0}/?/init.lua;{1}/?.lua;{1}/?/init.lua",
        scripts.display(),
        scriptlibs.display()
    );
    let package: LuaTable = lua.globals().get("package")?;
    let path: String = package.get("path")?;
    package.set("path", format!("{package_path};{path}"))?;

    let loaded: LuaTable = package.get("loaded")?;
    let persistence = pasta_lua::runtime::persistence::register(
        &lua,
        &PersistenceConfig::default(),
        &std::env::temp_dir(),
    )?;
    loaded.set("@pasta_persistence", persistence)?;
    let ctx = TranspileContext::new();
    let search = pasta_lua::search::SearchContext::new(ctx.scene_registry, ctx.word_registry);
    loaded.set("@pasta_search", lua.create_userdata(search)?)?;
    loaded.set(
        "@pasta_sakura_script",
        pasta_lua::sakura_script::register(&lua, None)?,
    )?;
    loaded.set("@pasta_log", pasta_lua::runtime::log::register(&lua)?)?;
    loaded.set(
        "@pasta_calendar",
        pasta_lua::runtime::calendar::register(&lua, Default::default())?,
    )?;
    Ok(lua)
}

#[test]
fn look_time_per_build() -> LuaResult<()> {
    let lua = lua_with_builtins()?;
    // 殻は読み込みの時に `_internal` の関数を掴むので、録る関数を先に差し込む
    lua.load(RECORD).exec()?;
    lua.load(format!(
        r#"package.loaded["pasta.shiori.sakura_builder"] = dofile("{}/tests/fixtures/legacy_shell/sakura_builder.lua")"#,
        env!("CARGO_MANIFEST_DIR").replace('\\', "/")
    ))
    .exec()?;
    lua.load(build_probe_setup()).exec()?;
    let built: String = lua.globals().get::<LuaFunction>("speed_build")?.call(())?;
    assert!(!built.is_empty());

    let (call_count, by_name): (u32, String) =
        lua.globals().get::<LuaFunction>("look_check")?.call(())?;
    assert!(call_count > 0);

    let prepare: LuaFunction = lua.globals().get("look_prepare")?;
    let replay: LuaFunction = lua.globals().get("look_replay")?;
    let best = (0..3)
        .map(|_| {
            let sets: LuaTable = prepare.call(ITERATIONS).expect("記録の表を作れる");
            let t = Instant::now();
            replay.call::<()>(sets).expect("呼び直しに成功する");
            t.elapsed()
        })
        .min()
        .unwrap_or(Duration::ZERO);
    let per_build = best.as_secs_f64() * 1e6 / f64::from(ITERATIONS);
    println!(
        "見た目と装いだけ（組み立て 1 回分）: {per_build:.1} µs（{ITERATIONS} 回 × 3 の最短）"
    );
    println!("呼び出し {call_count} 回: {by_name}");
    Ok(())
}
