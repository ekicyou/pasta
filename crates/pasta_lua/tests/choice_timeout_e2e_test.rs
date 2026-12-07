//! 選択肢の時間切れの飛び先の端から端のテスト。
//!
//! 選択肢と `！select（ミリ秒、飛び先）` を返した後の `OnChoiceTimeout` が飛び先を走らせ、
//! 飛び先の記憶が無ければ作者の `＊OnChoiceTimeout` が走ることを、
//! `PastaLoader` で読み込んだ一時ゴーストに `SHIORI.request` を渡して確かめる。

mod common;

use std::path::{Path, PathBuf};

use pasta_lua::mlua::{Function, Table};
use pasta_lua::{PastaLoader, PastaLuaRuntime, RuntimeConfig};

const FIXTURE: &str = "\
＊OnTestChoice
　さくら：どうする？
　＠？手を振る
　＠？帰る
　！select（２００００、時間切れ）

＊時間切れ
　さくら：時間切れの飛び先

＊OnChoiceTimeout
　さくら：作者の時間切れ
";

fn load_ghost(base: &Path) -> PastaLuaRuntime {
    let pasta_file = base.join("dic/test/choice_timeout.pasta");
    std::fs::create_dir_all(pasta_file.parent().unwrap()).unwrap();
    std::fs::write(&pasta_file, FIXTURE).unwrap();
    std::fs::write(base.join("pasta.toml"), "[loader]\ndebug_mode = true\n").unwrap();

    let crate_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for sub in ["pasta_scripts", "scriptlibs"] {
        let dst = base.join(sub);
        std::fs::create_dir_all(&dst).unwrap();
        common::copy_dir_recursive(&crate_root.join(sub), &dst).unwrap();
    }
    PastaLoader::load_with_config(base, RuntimeConfig::new()).expect("ghost must load")
}

fn request(runtime: &PastaLuaRuntime, id: &str) -> String {
    let lua = runtime.lua();
    let req = lua.create_table().unwrap();
    req.set("id", id).unwrap();
    req.set("method", "get").unwrap();
    req.set("version", 30).unwrap();
    req.set("security_level", "local").unwrap();
    req.set("reference", lua.create_table().unwrap()).unwrap();
    req.set("dic", lua.create_table().unwrap()).unwrap();
    let shiori: Table = lua
        .load(r#"return require("pasta.shiori.entry")"#)
        .eval()
        .unwrap();
    shiori
        .get::<Function>("request")
        .unwrap()
        .call::<String>(req)
        .expect("SHIORI.request must return a response string")
}

/// 選択肢を返した後の時間切れは飛び先を走らせ、記憶は 1 回で消える。
#[test]
fn timeout_after_choices_runs_target_then_author_scene() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path());

    let response = request(&runtime, "OnTestChoice");
    assert!(
        response.starts_with("SHIORI/3.0 200") && response.contains("\\q["),
        "choices: {response:?}"
    );

    let response = request(&runtime, "OnChoiceTimeout");
    assert!(
        response.contains("時間切れの飛び先") && !response.contains("作者の時間切れ"),
        "timeout target: {response:?}"
    );

    let response = request(&runtime, "OnChoiceTimeout");
    assert!(
        response.contains("作者の時間切れ"),
        "memo taken once: {response:?}"
    );
}

/// 飛び先の記憶が無ければ、作者の `＊OnChoiceTimeout` が走る。
#[test]
fn timeout_without_memo_runs_author_scene() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path());

    let response = request(&runtime, "OnChoiceTimeout");
    assert!(
        response.starts_with("SHIORI/3.0 200") && response.contains("作者の時間切れ"),
        "author scene: {response:?}"
    );
}
