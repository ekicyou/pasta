use mlua::prelude::*;
use pasta_lua::context::TranspileContext;
use pasta_lua::loader::PersistenceConfig;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

// 2 本のテストは一時フォルダの保存ファイルを共にするので、同時に走らせない
static SERIAL: Mutex<()> = Mutex::new(());

/// Lua のテストを走らせる状態を作り、init.lua の中身と一緒に返す
fn setup() -> LuaResult<(MutexGuard<'static, ()>, Lua, String)> {
    let guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let lua = Lua::new();

    let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();

    let scripts_path = workspace_root.join("crates/pasta_lua/pasta_scripts");
    let scriptlibs_path = workspace_root.join("crates/pasta_lua/scriptlibs");
    let lua_specs_path = workspace_root.join("crates/pasta_lua/tests/lua_specs");

    // package.path を設定（Lua モジュール解決用）
    // lua_specs を追加して、init.lua から各 spec を require できるようにする
    let package_path = format!(
        "{}/?.lua;{}/?/init.lua;{}/?.lua;{}/?/init.lua;{}/?.lua",
        scripts_path.display(),
        scripts_path.display(),
        scriptlibs_path.display(),
        scriptlibs_path.display(),
        lua_specs_path.display()
    );

    lua.load(format!(
        r#"
        package.path = "{};;" .. package.path
        print("Lua package.path configured:")
        print(package.path)
    "#,
        package_path.replace("\\", "\\\\")
    ))
    .exec()?;

    // Register @pasta_persistence module (required by pasta.save)
    let temp_dir = std::env::temp_dir();
    let persistence_config = PersistenceConfig::default();
    let persistence_table =
        pasta_lua::runtime::persistence::register(&lua, &persistence_config, &temp_dir)?;
    let package: LuaTable = lua.globals().get("package")?;
    let loaded: LuaTable = package.get("loaded")?;
    loaded.set("@pasta_persistence", persistence_table)?;

    // Register @pasta_search module with empty registries (required by pasta.scene)
    let ctx = TranspileContext::new();
    let search_context =
        pasta_lua::search::SearchContext::new(ctx.scene_registry, ctx.word_registry);
    loaded.set("@pasta_search", lua.create_userdata(search_context)?)?;

    // Register @pasta_sakura_script module (required by pasta.shiori.sakura_builder)
    let sakura_module = pasta_lua::sakura_script::register(&lua, None)?;
    loaded.set("@pasta_sakura_script", sakura_module)?;

    // Register @pasta_log module (required by pasta.shiori.sakura_builder)
    let log_table = pasta_lua::runtime::log::register(&lua)?;
    loaded.set("@pasta_log", log_table)?;

    // Register @pasta_calendar module with the empty event table (required by pasta.shiori.act)
    let calendar_table = pasta_lua::runtime::calendar::register(&lua, Default::default())?;
    loaded.set("@pasta_calendar", calendar_table)?;

    let test_file = lua_specs_path.join("init.lua");
    println!("Running Lua tests from: {}", test_file.display());

    let test_code = std::fs::read_to_string(&test_file).expect("Failed to read test file");
    Ok((guard, lua, test_code))
}

#[test]
fn run_lua_unit_tests() -> LuaResult<()> {
    let (_serial, lua, test_code) = setup()?;
    match lua.load(&test_code).exec() {
        Ok(_) => {
            println!("✅ All Lua tests passed");
            Ok(())
        }
        Err(e) => {
            eprintln!("❌ Lua test failed: {}", e);
            Err(e)
        }
    }
}

/// 全部の Lua のテストが呼ぶ組み立て・まとめ・cue の描画を、凍らせた旧版と比べる
#[test]
fn lua_unit_tests_match_legacy_builder() -> LuaResult<()> {
    let (_serial, lua, test_code) = setup()?;
    let stats: LuaTable = lua
        .load(r#"return require("legacy_compare").swap_internal()"#)
        .eval()?;
    // 個々のテストの合否は run_lua_unit_tests が見る
    if let Err(e) = lua.load(&test_code).exec() {
        eprintln!("Lua tests under the legacy comparison failed: {e}");
    }
    let count: usize = stats.get("count")?;
    let diffs: Vec<String> = stats.get("diffs")?;
    println!("legacy comparisons: {count}, differences: {}", diffs.len());
    assert!(
        diffs.is_empty(),
        "differences from the legacy builder:\n{}",
        diffs.join("\n")
    );
    assert!(count > 1000, "too few comparisons: {count}");
    Ok(())
}
