//! `＆再生モード` の値の読み込みエラー
//!
//! - 3 つ（トーク・演劇・設定）以外の値は、ファイル属性・グローバル・ローカルのどの段でも位置と書いた値つきで止まる。
//! - 正しい値・同じ名前の 2 回書き（後勝ち）は通る。
//!
//! `PASTA_DEBUG` の中和は `common` の `#[ctor]` に従う。

mod common;

use pasta_lua::loader::{LoaderError, PastaLoader};

fn load_failure_of(content: &str) -> Option<String> {
    let temp = common::create_temp_with_pasta(content);
    match PastaLoader::load(temp.path()) {
        Ok(_) => None,
        Err(LoaderError::PartialTranspileError { failures, .. }) => {
            assert_eq!(failures.len(), 1, "{failures:?}");
            Some(failures[0].error.clone())
        }
        Err(other) => panic!("expected PartialTranspileError, got {other:?}"),
    }
}

#[test]
fn invalid_play_mode_stops_loading_at_every_stage() {
    for (content, line) in [
        ("＊挨拶\n  ＆再生モード：劇\n  さくら：こんにちは\n", "[L2:"),
        ("＆再生モード：劇\n＊挨拶\n  さくら：こんにちは\n", "[L1:"),
        (
            "＊挨拶\n  さくら：こんにちは\n  ・次　＆play_mode：劇\n  さくら：うん\n",
            "[L3:",
        ),
        (
            "＊挨拶\n  ＆再生モード：「劇」\n  さくら：こんにちは\n",
            "[L2:",
        ),
        ("＊挨拶\n  ＆再生モード：1\n  さくら：こんにちは\n", "[L2:"),
    ] {
        let error = load_failure_of(content)
            .unwrap_or_else(|| panic!("{content:?} は読み込みエラーになるべし"));
        assert!(error.contains("`＆再生モード` の値は"), "{error}");
        assert!(error.contains(line), "{error}");
    }
}

#[test]
fn invalid_play_mode_reports_written_value() {
    let error = load_failure_of("＊挨拶\n  ＆再生モード：劇\n  さくら：こんにちは\n").unwrap();
    assert!(error.contains("`劇`"), "{error}");
}

#[test]
fn valid_play_modes_load() {
    for line in [
        "＆再生モード：トーク",
        "＆再生モード：演劇",
        "＆再生モード：設定",
        "＆play_mode：演劇",
        "＆再生モード：「演劇」",
        "＆再生モード：演劇＆play_mode：設定",
    ] {
        let content = format!("＊挨拶\n  {line}\n  さくら：こんにちは\n");
        assert_eq!(load_failure_of(&content), None, "{line} は通るべし");
    }
    assert_eq!(
        load_failure_of("＆再生モード：演劇\n＊挨拶\n  さくら：こんにちは\n"),
        None
    );
}
