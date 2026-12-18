//! さくらスクリプトの組み立て 1 回の時間を測って出力する。
//!
//! 走らせ方: `cargo test -p pasta_lua --release --test sakura_build_speed_test -- --nocapture`
//! （x86 は `--target i686-pc-windows-msvc` を足す）。
//! 時間では落とさない。ほかのテストと並んで走らないよう 1 本だけの別のファイルに置く。

use mlua::prelude::*;
use pasta_lua::context::TranspileContext;
use pasta_lua::loader::PersistenceConfig;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const ITERATIONS: u32 = 500;

const SETUP: &str = r#"
local BUILDER = require("pasta.shiori.sakura_builder")
local APPEARANCE = require("pasta.shiori.appearance")
local CUE = require("pasta.cue")

local A = {
    name = "さくら", surface = 0,
    dressup = { ["帽子"] = { ["リボン"] = 1 }, ["服"] = { ["シャツ"] = 1 } },
    font = "\\f[color,255,0,128]",
}
local B = { name = "うにゅう", surface = 10 }

local function group(actor, inner) return { type = "actor", actor = actor, tokens = inner } end
local function talk(actor, text) return { type = "talk", actor = actor, text = text } end
local function sakura(actor, text) return { type = "sakura_script", actor = actor, text = text } end
local function cue(name, target, args)
    return { type = "cue", def = CUE.def(name), target = target, args = args }
end

local tokens = {
    { type = "spot", actor = A, spot = 0 },
    { type = "spot", actor = B, spot = 1 },
    group(A, {
        { type = "surface", id = 5 },
        talk(A, "こんにちは。きょうはとてもいいてんきですね。"),
        sakura(A, "\\![bind,帽子,麦わら,1]"),
        talk(A, "帽子をかえてみました。"),
    }),
    group(B, {
        { type = "surface", id = 11 },
        talk(B, "似合っとるな。\\cところで、きょうは何するんや？"),
        cue("重ね順", "うにゅう", { "2" }),
    }),
    group(A, {
        sakura(A, "\\![bind,服,シャツ,0]\\![bind,服,上着,1]"),
        talk(A, "おでかけしようかと思って。"),
        cue("演出", nil, { "a,b", "c]d" }),
        { type = "surface", id = 6 },
    }),
    group(B, {
        talk(B, "ほな、気ぃつけてな。"),
        cue("重ね順", "さくら", { "3" }),
    }),
    group(A, {
        talk(A, "いってきます！"),
    }),
}

function speed_build()
    return BUILDER.build(tokens, {}, { ["さくら"] = 0, ["うにゅう"] = 1 }, APPEARANCE.new())
end
"#;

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
fn sakura_build_time_per_call() -> LuaResult<()> {
    let lua = lua_with_builtins()?;
    lua.load(SETUP).exec()?;
    let build: LuaFunction = lua.globals().get("speed_build")?;

    let first: String = build.call(())?;
    assert!(!first.is_empty());

    let best = (0..3)
        .map(|_| {
            let t = Instant::now();
            for _ in 0..ITERATIONS {
                let out: LuaString = build.call(()).expect("組み立てに成功する");
                assert!(!out.as_bytes().is_empty());
            }
            t.elapsed()
        })
        .min()
        .unwrap_or(Duration::ZERO);
    // トークン列を使い回すので、組み立てが入力を書き換えて回ごとの仕事が変わっていないことを見る
    let last: String = build.call(())?;
    assert_eq!(last, first);
    let per_call = best.as_secs_f64() * 1e6 / f64::from(ITERATIONS);
    println!("組み立て 1 回: {per_call:.1} µs（{ITERATIONS} 回 × 3 の最短）");
    println!("出力: {first}");
    Ok(())
}
