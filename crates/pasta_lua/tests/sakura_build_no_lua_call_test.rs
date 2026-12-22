//! さくらスクリプトの組み立ての間に Lua の関数が呼ばれないことを確かめる。
//!
//! 入力は `sakura_build_speed_test.rs` の `SETUP` をそのまま使い、`_internal.build` を
//! Rust から直接呼ぶ。数えるのは C でない関数だけなので、Rust が Lua の組み込み関数を
//! 呼ぶ書き方はソースを読んで確かめる。

use mlua::prelude::*;
use mlua::{HookTriggers, VmState};
use pasta_lua::context::TranspileContext;
use pasta_lua::loader::PersistenceConfig;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const BUILD_PROBE: &str = include_str!("sakura_build_speed_test.rs");

const ARGS: &str = r#"
local SAKURA = require("@pasta_sakura_script")
local APPEARANCE = require("pasta.shiori.appearance")
local env = require("pasta.shiori.build_env").refresh(SAKURA)
return SAKURA._internal.build, tokens, {}, { ["さくら"] = 0, ["うにゅう"] = 1 }, APPEARANCE.new(), env
"#;

fn build_probe_setup() -> String {
    let start = BUILD_PROBE
        .find("const SETUP: &str = r#\"")
        .expect("組み立ての計測に SETUP がある")
        + "const SETUP: &str = r#\"".len();
    let len = BUILD_PROBE[start..]
        .find("\"#;")
        .expect("SETUP が閉じている");
    let setup = &BUILD_PROBE[start..start + len];
    assert!(
        setup.contains("local tokens = {"),
        "計測の入力に local tokens が無い"
    );
    // 計測の入力の `tokens` を、ここから読めるよう大域に出す
    setup.replacen("local tokens = {", "tokens = {", 1)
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

/// 計測の入力を 1 回組み立て、その間に呼ばれた C でない関数の数と出力を返す。`before` は入力を読む前に走らせる
fn count_lua_calls(before: &str) -> LuaResult<(u32, String)> {
    let lua = lua_with_builtins()?;
    // JIT で走る所は引き金が飛ばされる
    lua.load("jit.off() jit.flush()").exec()?;
    lua.load(build_probe_setup()).exec()?;
    lua.load(before).exec()?;
    let (build, tokens, config, spots, look, env): (
        LuaFunction,
        LuaTable,
        LuaTable,
        LuaTable,
        LuaTable,
        LuaTable,
    ) = lua.load(ARGS).eval()?;

    let calls = Rc::new(Cell::new(0u32));
    let seen = Rc::clone(&calls);
    lua.set_hook(HookTriggers::ON_CALLS, move |_, debug| {
        if debug.source().what != "C" {
            seen.set(seen.get() + 1);
        }
        Ok(VmState::Continue)
    })?;
    let r = build.call::<(LuaValue, LuaValue, LuaValue)>((tokens, config, spots, look, env));
    lua.remove_hook();
    let (out, _warnings, err) = r?;
    assert!(err.is_nil(), "作者の関数のエラーが無い: {err:?}");
    let out = match out {
        LuaValue::String(s) => s.to_string_lossy(),
        v => panic!("組み立ての出力が文字列: {v:?}"),
    };
    assert!(!out.is_empty());
    Ok((calls.get(), out))
}

#[test]
fn build_calls_no_lua_function_without_author_format() -> LuaResult<()> {
    let (calls, _) = count_lua_calls("")?;
    assert_eq!(calls, 0);
    Ok(())
}

#[test]
fn author_format_is_the_only_lua_call() -> LuaResult<()> {
    let (calls, out) = count_lua_calls(
        r#"require("pasta.cue").define_format("重ね順", function() return "<重ね順>" end)"#,
    )?;
    let cues = build_probe_setup().matches(r#"cue("重ね順""#).count();
    assert_eq!(cues, 2);
    assert_eq!(calls, cues as u32);
    assert_eq!(out.matches("<重ね順>").count(), cues);
    Ok(())
}

/// `#[cfg(test)]` の付いたテストの mod より前の部分
fn before_tests(src: &str) -> &str {
    let mut from = 0;
    while let Some(i) = src[from..].find("#[cfg(test)]") {
        let at = from + i;
        let rest = src[at + "#[cfg(test)]".len()..].trim_start();
        if rest.starts_with("mod ") {
            return &src[..at];
        }
        from = at + 1;
    }
    src
}

/// `dir` の下にある本体の `.rs`（テスト専用のファイルを除く。下のディレクトリも読む）
fn source_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(source_files(&path));
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy();
        if name.ends_with(".rs")
            && !name.ends_with("_tests.rs")
            && !name.ends_with("_test_support.rs")
        {
            files.push(path);
        }
    }
    files
}

#[test]
fn only_cue_render_calls_back_into_lua() {
    // 表の `get`・`set` がたどるメタメソッドは、上の数え方が見る
    const CALLS: &[&str] = &[
        ".call(",
        ".call::<",
        "call_function",
        "call_method",
        "call_async",
        ".load(",
        ".exec(",
        ".eval(",
    ];
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/sakura_script");
    let mut found = Vec::new();
    let mut files = 0;
    for path in source_files(&dir) {
        files += 1;
        let src = std::fs::read_to_string(&path).unwrap();
        let name = path.strip_prefix(&dir).unwrap().display().to_string();
        for (n, line) in before_tests(&src).lines().enumerate() {
            if CALLS.iter().any(|p| line.contains(p)) {
                found.push(format!("{name}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(files >= 8, "組み立てのファイルを読めた: {files}");
    assert_eq!(found.len(), 1, "Lua の関数を呼ぶ所: {found:#?}");
    assert!(
        found[0].starts_with("cue_render.rs:") && found[0].contains("call.call::<MultiValue>"),
        "{found:#?}"
    );
}
