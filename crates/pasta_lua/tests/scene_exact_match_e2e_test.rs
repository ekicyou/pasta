//! 既定のモードの受け口の英大文字の規則と `＞＞` の完全一致を、辞書から SHIORI の応答まで確かめる結合テスト。
//!
//! 一時ゴーストを `PastaLoader::load_with_config` で読み込み、`SHIORI.request` に GET を渡して応答を見る。
//! 候補の選び方はシャッフルのまま、何度も送って誤った候補が混ざらないことを確かめる。
//! `PASTA_DEBUG` の中和は `common` の `#[ctor]` に従う。

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use pasta_lua::mlua::{Function, Table};
use pasta_lua::{PastaLoader, PastaLuaRuntime, RuntimeConfig};

const REPEAT: usize = 24;

const FIXTURE: &str = "\
＊OnInstallComplete
　さくら：完了の受け口

＊OnInstallCompleteAll
　さくら：全部の受け口

＊OnTalk
　さくら：会話A

＊会話
　さくら：会話B

＊OnTalk朝
　さくら：会話の朝

＊OnTalkMorning
　さくら：会話の英語の朝

＊OnTestPrefixCall
　＞OnInstallComplete

＊インストール完了
　さくら：完了のシーン

＊インストール完了All
　さくら：全部のシーン

＊OnTestExactMiddle
　さくら：前の行
　＞＞インストール完了
　さくら：後の行

＊OnTestExactTail
　さくら：前の行
　＞＞インストール完了

＊OnTestExactDynamic
　＄行き先＝「インストール」
　＞＞＄行き先＆「完了」

＊OnTestExactArgs
　＞＞紹介（「ぱすた」、3）

＊紹介
　さくら：＄０は＄１歳です

＊紹介All
　さくら：全部の紹介

＊OnTestExactAlias
　＞＞会話

＊OnTestExactMissing
　さくら：前の行
　＞＞残り物
　さくら：後の行

＊残り物All
　さくら：全部の残り物

＊OnTestExactUnmet
　さくら：前の行
　＞＞秘密
　さくら：後の行

＊秘密　＆＄＊鍵＝１
　さくら：秘密の話

＊秘密All
　さくら：全部の秘密
";

fn load_ghost(base: &Path, pasta: &str) -> PastaLuaRuntime {
    let pasta_file = base.join("dic/test/scene_exact_match.pasta");
    std::fs::create_dir_all(pasta_file.parent().unwrap()).unwrap();
    std::fs::write(&pasta_file, pasta).unwrap();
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
    req.set("status", "idle").unwrap();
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

fn value_of_200(response: &str) -> String {
    assert_eq!(
        response.lines().next(),
        Some("SHIORI/3.0 200 OK"),
        "200 expected: {response:?}"
    );
    response
        .lines()
        .find_map(|l| l.strip_prefix("Value: "))
        .unwrap_or_else(|| panic!("Value line expected: {response:?}"))
        .to_string()
}

/// `id` を `REPEAT` 回送り、応答に現れた `labels` を集める。どの応答にも 1 つは現れることも確かめる。
fn picked_labels(runtime: &PastaLuaRuntime, id: &str, labels: &[&str]) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    for _ in 0..REPEAT {
        let value = value_of_200(&request(runtime, id));
        let hits: Vec<&str> = labels
            .iter()
            .copied()
            .filter(|l| value.contains(l))
            .collect();
        assert!(!hits.is_empty(), "{id}: no known scene in {value}");
        seen.extend(hits.into_iter().map(String::from));
    }
    seen
}

fn set(labels: &[&str]) -> BTreeSet<String> {
    labels.iter().map(|l| l.to_string()).collect()
}

#[test]
fn event_does_not_pick_uppercase_continuation() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), FIXTURE);
    let labels = ["完了の受け口", "全部の受け口"];

    assert_eq!(
        picked_labels(&runtime, "OnInstallComplete", &labels),
        set(&["完了の受け口"])
    );
    assert_eq!(
        picked_labels(&runtime, "OnInstallCompleteAll", &labels),
        set(&["全部の受け口"])
    );
}

#[test]
fn event_with_only_uppercase_continuation_matches_no_scene_response() {
    let only_all = "＊OnInstallCompleteAll\n　さくら：全部の受け口\n";
    let none = "＊OnSomethingElse\n　さくら：別の受け口\n";

    let t1 = tempfile::TempDir::new().unwrap();
    let with_all = request(&load_ghost(t1.path(), only_all), "OnInstallComplete");
    let t2 = tempfile::TempDir::new().unwrap();
    let without = request(&load_ghost(t2.path(), none), "OnInstallComplete");

    assert_eq!(with_all, without);
    assert!(!with_all.contains("全部の受け口"), "{with_all:?}");
}

#[test]
fn ontalk_skips_uppercase_continuation_but_keeps_others() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), FIXTURE);
    let labels = ["会話A", "会話B", "会話の朝", "会話の英語の朝"];

    assert_eq!(
        picked_labels(&runtime, "OnTalk", &labels),
        set(&["会話A", "会話B", "会話の朝"])
    );
}

#[test]
fn prefix_call_keeps_both_candidates() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), FIXTURE);

    assert_eq!(
        picked_labels(
            &runtime,
            "OnTestPrefixCall",
            &["完了の受け口", "全部の受け口"]
        ),
        set(&["完了の受け口", "全部の受け口"])
    );
}

#[test]
fn exact_call_does_not_pick_longer_name() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), FIXTURE);
    let labels = ["完了のシーン", "全部のシーン"];

    for id in ["OnTestExactMiddle", "OnTestExactTail", "OnTestExactDynamic"] {
        assert_eq!(
            picked_labels(&runtime, id, &labels),
            set(&["完了のシーン"]),
            "{id}"
        );
    }
    for _ in 0..REPEAT {
        let value = value_of_200(&request(&runtime, "OnTestExactMiddle"));
        assert!(value.contains("後の行"), "middle call returns: {value}");
    }
}

#[test]
fn exact_call_with_args() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), FIXTURE);

    for _ in 0..REPEAT {
        let value = value_of_200(&request(&runtime, "OnTestExactArgs"));
        assert!(value.contains("ぱすたは3歳です"), "args passed: {value}");
        assert!(!value.contains("全部の紹介"), "longer name: {value}");
    }
}

#[test]
fn exact_call_through_alias() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), FIXTURE);

    assert_eq!(
        picked_labels(
            &runtime,
            "OnTestExactAlias",
            &["会話A", "会話B", "会話の朝", "会話の英語の朝"]
        ),
        set(&["会話A", "会話B"])
    );
}

#[test]
fn exact_call_not_found_shows_double_marker() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), FIXTURE);

    let value = value_of_200(&request(&runtime, "OnTestExactMissing"));
    assert!(
        value.contains("【シーンが見つからない：＞＞残り物】"),
        "not found notice: {value}"
    );
    assert!(value.contains("後の行"), "not found continues: {value}");
    assert!(!value.contains("全部の残り物"), "longer name: {value}");
}

#[test]
fn exact_call_unmet_stops() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), FIXTURE);

    let value = value_of_200(&request(&runtime, "OnTestExactUnmet"));
    assert!(
        value.contains("【条件に合うシーンが無い：＞＞秘密（＊OnTestExactUnmet）】"),
        "unmet stop notice: {value}"
    );
    assert!(!value.contains("後の行"), "must stop at the call: {value}");
    assert!(!value.contains("全部の秘密"), "longer name: {value}");

    runtime.exec(r#"require("pasta.save")["鍵"] = 1"#).unwrap();
    let value = value_of_200(&request(&runtime, "OnTestExactUnmet"));
    assert!(
        value.contains("秘密の話") && value.contains("後の行"),
        "met call: {value}"
    );
}
