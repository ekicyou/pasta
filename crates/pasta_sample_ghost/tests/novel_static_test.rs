//! hello-novel の静的な検査と、見本のテストの手助けの自己テスト

mod novel_common;

use novel_common::*;

#[test]
fn helper_loads_novel_and_answers_boot() {
    let dir = novel_master_copy();
    let rt = load(dir.path());
    let title = value(&rt, "OnBoot", &[]);
    let labels: Vec<String> = choices(&title).into_iter().map(|c| c.label).collect();
    assert!(
        labels.iter().any(|l| l == "はじめから"),
        "タイトルの選択肢: {labels:?}\n{title}"
    );
    assert_eq!(play_state(&rt).mode, "設定");

    let first = value_of(&choose(&rt, &title, "はじめから"));
    assert!(
        next_id(&first).is_some(),
        "演劇の 1 本に OnPlayNext が無い:\n{first}"
    );
    assert_eq!(play_state(&rt).mode, "演劇");
}

#[test]
#[should_panic(expected = "止まらない筋書き")]
fn watchdog_names_the_scenario_on_timeout() {
    watchdog("止まらない筋書き", 1, || {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    });
}

#[test]
#[should_panic(expected = "筋書きの中の panic")]
fn watchdog_passes_scenario_panic_through() {
    watchdog("落ちる筋書き", 5, || panic!("筋書きの中の panic"));
}

#[test]
fn scan_dic_finds_local_named_like_a_call() {
    let dir = tempfile::TempDir::new().expect("tempdir");
    std::fs::write(
        dir.path().join("a.pasta"),
        "＃ 注釈\n＊放課後　＆表題：x\n　＞廊下\n　＞＞スロット保存（１）\n```lua\n＊外\n　＞外\n```\n　・廊下\n　　＞結末\n＊結末\n",
    )
    .expect("write a.pasta");

    let entries = scan_dic(dir.path());
    let shape: Vec<(&str, Option<&str>, Vec<&str>)> = entries
        .iter()
        .map(|e| {
            (
                e.global.as_str(),
                e.local.as_deref(),
                e.calls.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        shape,
        [
            ("放課後", None, vec!["廊下", "スロット保存"]),
            ("放課後", Some("廊下"), vec!["結末"]),
            ("結末", None, vec![]),
        ]
    );

    let clash = entries.iter().any(|l| {
        l.local.as_ref().is_some_and(|name| {
            entries
                .iter()
                .filter(|g| g.global == l.global)
                .any(|g| g.calls.contains(name))
        })
    });
    assert!(clash, "ローカルと同名の飛び先を拾えていない: {entries:?}");
}
