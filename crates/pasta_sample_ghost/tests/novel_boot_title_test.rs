//! hello-novel の起動とタイトル・つづきからのテスト

mod novel_common;

use novel_common::*;

fn labels(script: &str) -> Vec<String> {
    choices(script).into_iter().map(|c| c.label).collect()
}

#[test]
fn every_boot_event_returns_title_in_setting_mode() {
    watchdog("起動", 60, || {
        for id in ["OnBoot", "OnFirstBoot", "OnGhostChanged"] {
            let dir = novel_master_copy();
            let rt = load(dir.path());
            let title = value(&rt, id, &[]);
            let l = labels(&title);
            assert!(l.iter().any(|x| x == "はじめから"), "{id}: {l:?}\n{title}");
            assert!(l.iter().any(|x| x == "読み方"), "{id}: {l:?}\n{title}");
            assert_eq!(play_state(&rt).mode, "設定", "{id}");
        }
    });
}

#[test]
fn continue_appears_only_after_autosave_and_opens_load_screen() {
    watchdog("つづきから", 120, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        let title = value(&rt, "OnBoot", &[]);
        assert!(
            !labels(&title).iter().any(|x| x == "つづきから"),
            "保存の無い時に「つづきから」が出た:\n{title}"
        );

        let first = value_of(&choose(&rt, &title, "はじめから"));
        assert!(
            next_id(&first).is_some(),
            "演劇の 1 本に OnPlayNext が無い:\n{first}"
        );
        assert_eq!(play_state(&rt).mode, "演劇");
        drop(rt);

        let rt = load(dir.path());
        let title = value(&rt, "OnBoot", &[]);
        assert!(
            labels(&title).iter().any(|x| x == "つづきから"),
            "自動保存の後に「つづきから」が無い:\n{title}"
        );

        let screen = value_of(&choose(&rt, &title, "つづきから"));
        let l = labels(&screen);
        assert!(
            l.iter().any(|x| x.starts_with("自動　放課後（")),
            "自動保存の項目が無い: {l:?}\n{screen}"
        );
        for empty in ["1", "2", "3", "１", "２", "３"] {
            assert!(
                !l.iter().any(|x| x.starts_with(empty)),
                "空きスロット {empty} が項目に出た: {l:?}"
            );
        }
    });
}
