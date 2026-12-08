//! `@pasta_search` の `staged`（演劇か設定のグローバルだけに絞る）と、`@pasta_sakura_script` の `no_wait` の結合テスト。
//!
//! 一時ゴーストを `PastaLoader::load` で起こし、`@pasta_search` の戻り値と `talk_to_script` の出力を確かめる。
//! `PASTA_DEBUG` の中和は `common` の `#[ctor]` に従う。

mod common;

use std::collections::BTreeSet;

use pasta_lua::PastaLuaRuntime;
use pasta_lua::loader::PastaLoader;
use tempfile::TempDir;

const FILE_STAGED: &str = "\
＆再生モード：演劇

＊場面甲
  さくら：甲

＊場面乙　＆再生モード：設定
  さくら：乙

＊場面丙　＆再生モード：トーク
  さくら：丙

  ・小話
    さくら：丙の小話
";

const FILE_PLAIN: &str = "\
＊場面丁
  さくら：丁

＊場面戊　＆再生モード：演劇
  さくら：戊

＊場面己　＆play_mode：設定＆再生モード：トーク
  さくら：己
";

fn load_ghost() -> (TempDir, PastaLuaRuntime) {
    let temp = common::create_temp_with_pasta(FILE_STAGED);
    std::fs::write(temp.path().join("dic/test/plain.pasta"), FILE_PLAIN).unwrap();
    let runtime = PastaLoader::load(temp.path()).expect("ゴーストの読み込みに失敗");
    (temp, runtime)
}

const ROUNDS: usize = 60;

/// `SEARCH:<method>(name, nil, nil, nil, <tail>)` を回して、出たグローバル名の集まりを返す。
fn picked(runtime: &PastaLuaRuntime, method: &str, name: &str, tail: &str) -> BTreeSet<String> {
    let code = format!(
        r#"local SEARCH = require "@pasta_search"
return (SEARCH:{method}(...))"#
    );
    let code = code.replace("(...)", &format!("(..., nil, nil, nil{tail})"));
    (0..ROUNDS)
        .filter_map(|_| {
            runtime
                .lua()
                .load(&code)
                .call::<Option<String>>(name)
                .unwrap()
        })
        .map(|g| g.split('_').next().unwrap().to_string())
        .collect()
}

fn names(labels: &[&str]) -> BTreeSet<String> {
    labels.iter().map(|l| l.to_string()).collect()
}

#[test]
fn staged_fuzzy_picks_only_stage_or_setting_globals() {
    let (_t, rt) = load_ghost();
    let staged = picked(&rt, "search_scene", "場面", ", nil, true");
    assert_eq!(staged, names(&["場面甲", "場面乙", "場面戊"]));
}

#[test]
fn staged_exact_filters_by_play_mode() {
    let (_t, rt) = load_ghost();
    for (name, hit) in [
        ("場面甲", true),
        ("場面乙", true),
        ("場面丙", false),
        ("場面丁", false),
        ("場面戊", true),
        ("場面己", false),
    ] {
        let got = picked(&rt, "search_scene_exact", name, ", true");
        assert_eq!(!got.is_empty(), hit, "{name}: {got:?}");
    }
}

#[test]
fn omitted_staged_keeps_every_candidate() {
    let (_t, rt) = load_ghost();
    let all = names(&["場面甲", "場面乙", "場面丙", "場面丁", "場面戊", "場面己"]);
    assert_eq!(picked(&rt, "search_scene", "場面", ""), all);
    assert_eq!(picked(&rt, "search_scene", "場面", ", nil, false"), all);
    assert_eq!(picked(&rt, "search_scene", "場面", ", nil, nil"), all);
    assert_eq!(picked(&rt, "search_scene_exact", "場面丙", "").len(), 1);
}

#[test]
fn staged_does_not_filter_locals() {
    let (_t, rt) = load_ghost();
    let local: Option<String> = rt
        .lua()
        .load(
            r#"local SEARCH = require "@pasta_search"
local g = SEARCH:search_scene_exact("場面丙")
return (SEARCH:search_scene("小話", g, nil, nil, nil, true))"#,
        )
        .call(())
        .unwrap();
    assert!(local.is_some(), "ローカルは絞らない");
}

fn talk(runtime: &PastaLuaRuntime, actor: &str, opts: &str) -> String {
    runtime
        .lua()
        .load(format!(
            r#"local SAKURA = require "@pasta_sakura_script"
return SAKURA.talk_to_script({actor}, "はい、そう。あいう", nil, nil{opts})"#
        ))
        .call(())
        .unwrap()
}

#[test]
fn no_wait_suppresses_punctuation_and_line_end_waits() {
    let (_t, rt) = load_ghost();
    let actor = "{ script_wait_normal_eol = 800 }";
    let plain = talk(&rt, actor, "");
    assert!(plain.contains(r"\_w["), "{plain}");
    assert!(plain.contains(r"\_w[750]"), "行末の待ち: {plain}");
    assert_eq!(talk(&rt, actor, ", nil"), plain);
    assert_eq!(talk(&rt, actor, ", {}"), plain);
    assert_eq!(talk(&rt, actor, ", { no_wait = false }"), plain);
    assert_eq!(
        talk(&rt, actor, ", { no_wait = true }"),
        "はい、そう。あいう"
    );
}
