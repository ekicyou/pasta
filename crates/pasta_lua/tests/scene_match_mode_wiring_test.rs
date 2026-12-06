//! `pasta.toml` の `[scene] match` が、読み込んだゴーストの `@pasta_search`（`finalize_scene` 後）へ届く結合テスト。
//! `mod common` の宣言により `PASTA_DEBUG` 中和ガード（`#[ctor]`）が適用される。

mod common;

use common::create_temp_with_pasta;
use pasta_lua::PastaLuaRuntime;
use pasta_lua::loader::PastaLoader;
use tempfile::TempDir;

const PASTA: &str = "＊ご挨拶\n  さくら：こんにちは\n";

fn load_ghost(scene_toml: &str) -> (TempDir, PastaLuaRuntime) {
    let temp = create_temp_with_pasta(PASTA);
    let toml = temp.path().join("pasta.toml");
    let base = std::fs::read_to_string(&toml).unwrap();
    std::fs::write(
        &toml,
        format!("{base}[actor.\"さくら\"]\nspot = 0\n{scene_toml}"),
    )
    .unwrap();
    let runtime = PastaLoader::load(temp.path()).expect("ghost must load");
    (temp, runtime)
}

fn search_global(runtime: &PastaLuaRuntime, name: &str) -> Option<String> {
    runtime
        .lua()
        .load(
            r#"
            local g = require("@pasta_search"):search_scene(...)
            return g
        "#,
        )
        .call(name)
        .expect("search_scene must not error")
}

#[test]
fn exact_mode_in_pasta_toml_reaches_search_after_finalize() {
    let (_t, runtime) = load_ghost("[scene]\nmatch = \"exact\"\n");
    assert_eq!(
        search_global(&runtime, "ご挨拶").as_deref(),
        Some("ご挨拶_1")
    );
    assert_eq!(search_global(&runtime, "ご"), None);
}

#[test]
fn default_mode_stays_prefix() {
    for scene_toml in ["", "[scene]\nmatch = \"prefix\"\n"] {
        let (_t, runtime) = load_ghost(scene_toml);
        assert_eq!(
            search_global(&runtime, "ご").as_deref(),
            Some("ご挨拶_1"),
            "{scene_toml:?}"
        );
    }
}
