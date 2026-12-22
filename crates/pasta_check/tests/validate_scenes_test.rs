//! シーンの登録と名前の重なり・組み込みの名前のテスト

use std::collections::BTreeMap;

use pasta_check::validate::{
    ACT_METHODS, FileText, FindingKind, GLOBAL_NAMES, GhostInput, Report, SHIORI_ACT_METHODS,
    Severity, SkipReason, TomlSource, validate_ghost,
};

const TOML: &str = "[loader]\npasta_patterns = [\"dic/**/*.pasta\"]\n";

/// (パス, 中身) の辞書でゴーストを検査し、シーンの問題だけを (パス, 行, 種類, 理由) で返す
fn scene_findings(toml: &str, dics: &[(&str, &str)]) -> Vec<(String, u32, FindingKind, String)> {
    let input = GhostInput {
        pasta_toml: TomlSource::Text { text: toml.into() },
        entries: dics.iter().map(|(p, _)| p.to_string()).collect(),
        dirs: vec![],
    };
    let files: BTreeMap<_, _> = dics
        .iter()
        .map(|(p, t)| {
            (
                p.to_string(),
                FileText::Text {
                    text: t.to_string(),
                },
            )
        })
        .collect();
    validate_ghost(&input, &files)
        .findings
        .into_iter()
        .filter(|f| {
            matches!(
                f.code,
                FindingKind::GlobalSceneCollision
                    | FindingKind::LocalSceneCollision
                    | FindingKind::SceneShadowedByBuiltin
                    | FindingKind::SceneOrderDuplicate
            )
        })
        .map(|f| (f.path, f.line.unwrap(), f.code, f.message))
        .collect()
}

#[test]
fn global_match_name_collision_is_warning_on_each_declaration() {
    let found = scene_findings(
        TOML,
        &[(
            "dic/talk.pasta",
            "＊会話·A\n  さくら：あ。\n＊会話_A\n  さくら：い。\n",
        )],
    );
    assert_eq!(
        found,
        vec![
            (
                "dic/talk.pasta".into(),
                1,
                FindingKind::GlobalSceneCollision,
                "シーン「会話·A」は照合用の名前「会話_A」が「会話_A」（ghost/master/dic/talk.pasta:3）と同じになり、同じ名前のシーンとして選ばれます".into()
            ),
            (
                "dic/talk.pasta".into(),
                3,
                FindingKind::GlobalSceneCollision,
                "シーン「会話_A」は照合用の名前「会話_A」が「会話·A」（ghost/master/dic/talk.pasta:1）と同じになり、同じ名前のシーンとして選ばれます".into()
            ),
        ]
    );
    assert_eq!(
        FindingKind::GlobalSceneCollision.severity(),
        Severity::Warning
    );
}

#[test]
fn global_collision_across_files_shows_other_file() {
    let found = scene_findings(
        TOML,
        &[
            ("dic/a.pasta", "＊会話·A\n  さくら：あ。\n"),
            ("dic/b.pasta", "\n＊会話_A\n  さくら：い。\n"),
        ],
    );
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!((found[0].0.as_str(), found[0].1), ("dic/a.pasta", 1));
    assert!(
        found[0].3.contains("（ghost/master/dic/b.pasta:2）"),
        "{found:?}"
    );
    assert_eq!((found[1].0.as_str(), found[1].1), ("dic/b.pasta", 2));
    assert!(
        found[1].3.contains("（ghost/master/dic/a.pasta:1）"),
        "{found:?}"
    );
}

#[test]
fn same_name_alias_and_prefix_are_not_reported() {
    // ＊会話 は既定の別名で OnTalk に置き換わる。同名・前方一致も報告しない
    let found = scene_findings(
        TOML,
        &[
            (
                "dic/a.pasta",
                "＊会話\n  さくら：あ。\n＊OnTalk\n  さくら：い。\n＊挨拶\n  さくら：う。\n",
            ),
            (
                "dic/b.pasta",
                "＊挨拶\n  さくら：え。\n＊挨拶朝\n  さくら：お。\n",
            ),
        ],
    );
    assert_eq!(found, vec![]);
}

#[test]
fn local_match_name_collision_is_warning_within_one_global_scene() {
    let found = scene_findings(
        TOML,
        &[(
            "dic/talk.pasta",
            "＊会話\n  ・選択·A\n  さくら：あ。\n  ・選択_A\n  さくら：い。\n  ・選択_A\n  さくら：う。\n＊雑談\n  ・選択·A\n  さくら：え。\n",
        )],
    );
    let lines: Vec<(u32, FindingKind)> = found.iter().map(|f| (f.1, f.2)).collect();
    assert_eq!(
        lines,
        vec![
            (2, FindingKind::LocalSceneCollision),
            (4, FindingKind::LocalSceneCollision),
            (6, FindingKind::LocalSceneCollision),
        ],
        "{found:?}"
    );
    assert!(
        found[0].3.starts_with(
            "シーン「選択·A」は照合用の名前「選択_A」が「選択_A」（ghost/master/dic/talk.pasta:4）"
        ),
        "{found:?}"
    );
    assert!(
        found[1]
            .3
            .contains("「選択·A」（ghost/master/dic/talk.pasta:2）"),
        "{found:?}"
    );
    assert_eq!(
        FindingKind::LocalSceneCollision.severity(),
        Severity::Warning
    );
}

/// 同じ名前の番号の重なりは誤り。2 つ目以降に最初のシーンの位置を示す
#[test]
fn duplicate_order_in_same_name_is_error_on_second_and_later() {
    // グローバル（ファイルをまたぐ）
    let found = scene_findings(
        TOML,
        &[
            (
                "dic/a.pasta",
                "＊会話　＆順番：１
  さくら：あ。
＊会話　＆順番：２
  さくら：い。
",
            ),
            (
                "dic/b.pasta",
                "＊会話　＆index：1
  さくら：う。
",
            ),
        ],
    );
    assert_eq!(
        found,
        vec![(
            "dic/b.pasta".into(),
            1,
            FindingKind::SceneOrderDuplicate,
            "シーン「会話」の ＆順番：1 が同じ名前のシーン（ghost/master/dic/a.pasta:1）と重なっています。番号は同じ名前の中で 1 つずつにしてください".into()
        )]
    );
    assert_eq!(FindingKind::SceneOrderDuplicate.severity(), Severity::Error);

    // ローカル（同じ親の中だけ。別の親の同じ番号は重ならない）
    let found = scene_findings(
        TOML,
        &[(
            "dic/talk.pasta",
            "＊会話
  ・選択　＆順番：１
  さくら：あ。
  ・選択　＆順番：１
  さくら：い。
  ・選択　＆順番：１
  さくら：う。
＊雑談
  ・選択　＆順番：１
  さくら：え。
",
        )],
    );
    let lines: Vec<(u32, FindingKind)> = found.iter().map(|f| (f.1, f.2)).collect();
    assert_eq!(
        lines,
        vec![
            (4, FindingKind::SceneOrderDuplicate),
            (6, FindingKind::SceneOrderDuplicate),
        ],
        "{found:?}"
    );
    assert!(
        found[1].3.contains("（ghost/master/dic/talk.pasta:2）"),
        "{found:?}"
    );

    // ファイル属性の受け継ぎ
    let found = scene_findings(
        TOML,
        &[(
            "dic/talk.pasta",
            "＆順番：５
＊会話
  さくら：あ。
＊会話
  さくら：い。
＊雑談
  さくら：う。
",
        )],
    );
    assert_eq!(
        found,
        vec![(
            "dic/talk.pasta".into(),
            4,
            FindingKind::SceneOrderDuplicate,
            "シーン「会話」の ＆順番：5 が同じ名前のシーン（ghost/master/dic/talk.pasta:2）と重なっています。番号は同じ名前の中で 1 つずつにしてください".into()
        )]
    );
}

#[test]
fn local_collision_within_continuation_scene_is_warning() {
    // 単独の `＊` も 1 つのグローバルシーンで、その中のローカルシーンは重なりを報告する
    let found = scene_findings(
        TOML,
        &[(
            "dic/talk.pasta",
            "＊会話\n  さくら：あ。\n＊\n  ・選択·A\n  さくら：い。\n  ・選択_A\n  さくら：う。\n",
        )],
    );
    let lines: Vec<(u32, FindingKind)> = found.iter().map(|f| (f.1, f.2)).collect();
    assert_eq!(
        lines,
        vec![
            (4, FindingKind::LocalSceneCollision),
            (6, FindingKind::LocalSceneCollision),
        ],
        "{found:?}"
    );
}

#[test]
fn scene_named_as_builtin_is_warning() {
    let found = scene_findings(
        TOML,
        &[(
            "dic/talk.pasta",
            "＊yield\n  さくら：あ。\n＊transfer_req_to_var\n  さくら：い。\n＊yield2\n  さくら：う。\n",
        )],
    );
    assert_eq!(
        found,
        vec![
            (
                "dic/talk.pasta".into(),
                1,
                FindingKind::SceneShadowedByBuiltin,
                "シーン「yield」は組み込みの飛び先と同じ名前のため、＞yield では呼ばれません".into()
            ),
            (
                "dic/talk.pasta".into(),
                3,
                FindingKind::SceneShadowedByBuiltin,
                "シーン「transfer_req_to_var」は組み込みの飛び先と同じ名前のため、＞transfer_req_to_var では呼ばれません".into()
            ),
        ]
    );
    assert_eq!(
        FindingKind::SceneShadowedByBuiltin.severity(),
        Severity::Warning
    );
}

#[test]
fn builtin_check_uses_name_after_alias() {
    let toml =
        "[loader]\npasta_patterns = [\"dic/**/*.pasta\"]\n[scene.alias]\nyield = [\"譲る\"]\n";
    let found = scene_findings(toml, &[("dic/talk.pasta", "＊譲る\n  さくら：あ。\n")]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].2, FindingKind::SceneShadowedByBuiltin);
}

/// シーン数の関数と同じ名前のシーンにも注意が出る
#[test]
fn scene_named_as_scene_count_is_warning() {
    let found = scene_findings(TOML, &[("dic/talk.pasta", "＊シーン数\n  さくら：あ。\n")]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].2, FindingKind::SceneShadowedByBuiltin);
}

/// 組み込みの名前とぶつかるシーンの注意だけを (行, 理由) で返す
fn shadows_builtin(text: &str) -> Vec<(u32, String)> {
    report_of(TOML, &[("dic/talk.pasta", text)])
        .findings
        .into_iter()
        .filter(|f| f.code == FindingKind::SceneShadowsBuiltin)
        .map(|f| (f.line.unwrap(), f.message))
        .collect()
}

#[test]
fn global_scene_starting_with_builtin_is_warning() {
    assert_eq!(
        shadows_builtin("＊演劇再開の前\n  さくら：あ。\n"),
        vec![(
            1,
            "シーン「演劇再開の前」は組み込みの飛び先「演劇再開」で始まるため、＞演劇再開 で組み込みとシーンのどちらかが呼ばれません".into()
        )]
    );
    assert_eq!(
        FindingKind::SceneShadowsBuiltin.severity(),
        Severity::Warning
    );
}

/// 今ある組み込みも見る。いくつも頭に合えば、いちばん長い名前で 1 件
#[test]
fn existing_builtins_are_checked_with_longest_prefix() {
    let found =
        shadows_builtin("＊yield2\n  さくら：あ。\n＊シーン数完全一致の表\n  さくら：い。\n");
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].1.contains("「yield」"), "{found:?}");
    assert!(found[1].1.contains("「シーン数完全一致」"), "{found:?}");
}

/// ローカルシーンは前方一致で組み込みより先に選ばれるので、同じ名前も頭に持つ名前も知らせる
#[test]
fn local_scene_same_as_or_starting_with_builtin_is_warning() {
    let found = shadows_builtin(
        "＊会話\n  ＞演劇再開\n  ・演劇再開\n    さくら：あ。\n  ・クリック待ちモードの話\n    さくら：い。\n",
    );
    assert_eq!(
        found.iter().map(|f| f.0).collect::<Vec<_>>(),
        vec![3, 5],
        "{found:?}"
    );
    assert!(found[0].1.contains("「演劇再開」"), "{found:?}");
}

/// 同じ名前のグローバルシーンは scene-shadowed-by-builtin だけで、二重に知らせない
#[test]
fn global_scene_same_as_builtin_is_reported_once() {
    let report = report_of(TOML, &[("dic/talk.pasta", "＊演劇再開\n  さくら：あ。\n")]);
    let codes: Vec<_> = report
        .findings
        .iter()
        .filter(|f| {
            matches!(
                f.code,
                FindingKind::SceneShadowsBuiltin | FindingKind::SceneShadowedByBuiltin
            )
        })
        .map(|f| f.code)
        .collect();
    assert_eq!(codes, vec![FindingKind::SceneShadowedByBuiltin]);
}

#[test]
fn scene_not_starting_with_builtin_is_not_reported() {
    assert_eq!(
        shadows_builtin("＊前の演劇再開\n  さくら：あ。\n  ・再開\n    さくら：い。\n"),
        vec![]
    );
}

#[test]
fn file_with_syntax_error_registers_no_scenes() {
    let dics = [
        ("dic/a.pasta", "＊会話·A\n  さくら：あ。\n"),
        ("dic/b.pasta", "＊会話_A\n  さくら：い。\n＄＄＄\n"),
    ];
    let input = GhostInput {
        pasta_toml: TomlSource::Text { text: TOML.into() },
        entries: dics.iter().map(|(p, _)| p.to_string()).collect(),
        dirs: vec![],
    };
    let files: BTreeMap<_, _> = dics
        .iter()
        .map(|(p, t)| {
            (
                p.to_string(),
                FileText::Text {
                    text: t.to_string(),
                },
            )
        })
        .collect();
    let report = validate_ghost(&input, &files);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == FindingKind::Syntax && f.path == "dic/b.pasta"),
        "{:?}",
        report.lines()
    );
    assert_eq!(scene_findings(TOML, &dics), vec![]);
}

#[test]
fn builtin_names_are_listed() {
    assert_eq!(
        GLOBAL_NAMES,
        [
            "yield",
            "チェイントーク",
            "scene_count",
            "シーン数",
            "scene_count_exact",
            "シーン数完全一致",
            "close_ghost",
            "ゴースト終了",
            "pause_auto_talk",
            "自動トーク停止",
            "resume_auto_talk",
            "自動トーク再開",
            "recommend_item",
            "おすすめ項目",
            "recommend_separator",
            "おすすめ区切り",
            "演劇再開",
            "stage_resume",
            "中断中の演劇",
            "held_stage",
            "クリック待ちモード",
            "click_wait_mode",
            "既読スキップモード",
            "read_skip_mode",
            "スロット保存",
            "slot_save",
            "スロット読込",
            "slot_load",
            "スロット消去",
            "slot_clear",
            "スロット情報",
            "slot_info",
            "保存数",
            "save_count"
        ]
    );
    assert_eq!(ACT_METHODS.len(), 30);
    assert!(ACT_METHODS.contains(&"call_restore"));
    assert!(!ACT_METHODS.contains(&"__index"));
    assert_eq!(
        SHIORI_ACT_METHODS,
        [
            "build",
            "transfer_date_to_var",
            "transfer_req_to_var",
            "set_property",
            "get_property"
        ]
    );
}

// ---- 飛び先 ----

fn report_of(toml: &str, dics: &[(&str, &str)]) -> pasta_check::validate::Report {
    let input = GhostInput {
        pasta_toml: TomlSource::Text { text: toml.into() },
        entries: dics.iter().map(|(p, _)| p.to_string()).collect(),
        dirs: vec![],
    };
    let files: BTreeMap<_, _> = dics
        .iter()
        .map(|(p, t)| {
            (
                p.to_string(),
                FileText::Text {
                    text: t.to_string(),
                },
            )
        })
        .collect();
    validate_ghost(&input, &files)
}

/// 飛び先の注意だけを (行, 種類, 理由) で返す
fn reference_findings(toml: &str, text: &str) -> Vec<(u32, FindingKind, String)> {
    report_of(toml, &[("dic/talk.pasta", text)])
        .findings
        .into_iter()
        .filter(|f| {
            matches!(
                f.code,
                FindingKind::CallTargetMissing | FindingKind::ChoiceTargetMissing
            )
        })
        .map(|f| (f.line.unwrap(), f.code, f.message))
        .collect()
}

#[test]
fn call_finds_local_scene_of_own_global_scene_only() {
    let text = "＊会話\n  ＞選\n  ・選択\n    さくら：あ。\n＊別\n  ＞選\n";
    assert_eq!(
        reference_findings(TOML, text),
        vec![(
            6,
            FindingKind::CallTargetMissing,
            "Call の飛び先「選」が辞書のシーンにありません（Lua で定義していれば問題ありません）"
                .into()
        )]
    );
}

#[test]
fn call_finds_global_scene_by_prefix_after_alias() {
    let toml = "[loader]\npasta_patterns = [\"dic/**/*.pasta\"]\n[scene.alias]\n\"挨拶\" =[\"こんにちは\"]\n";
    let text = "＊挨拶\n  さくら：あ。\n＊会話\n  ＞こんにちは\n  ＞挨\n  ＞「挨拶」\n";
    assert_eq!(reference_findings(toml, text), vec![]);
    // 別名が無ければ「こんにちは」は見つからない
    let found = reference_findings(TOML, text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, 4);
}

#[test]
fn call_to_builtin_name_is_found() {
    let text = "＊会話\n  ＞transfer_req_to_var\n  ＞yield\n  ＞ゴースト終了\n  ＞自動トーク停止\n  ＞resume_auto_talk\n";
    assert_eq!(reference_findings(TOML, text), vec![]);
}

/// 再生の組み込みは飛び先として見つかる
#[test]
fn call_to_play_builtin_is_found() {
    let text = "＊会話\n  ＞演劇再開\n  ＞stage_resume\n  ＞中断中の演劇\n  ＞held_stage\n  ＞クリック待ちモード（「オート」）\n  ＞click_wait_mode（「クリック」）\n  ＞既読スキップモード（「オン」）\n  ＞read_skip_mode（「オフ」）\n";
    assert_eq!(reference_findings(TOML, text), vec![]);
}

/// 中断中の演劇と保存数を式で読む辞書は、報告が無い
#[test]
fn state_reads_in_expressions_have_no_findings() {
    let text = "＊タイトル\n　＄保存数＝＠保存数（）\n　女の子：＠笑顔　ようこそ。どうする？\n　＠？はじめから\n　＠？つづきから　＆＄保存数\n  ・はじめから\n    女の子：あ。\n  ・つづきから\n    女の子：い。\n\n＊OnMouseClick　＆＄ｒ４＝Menu　＆＄ｒ５＝０\n　＄演劇＝＠中断中の演劇（）\n　＞入口\n\n＊入口　＆優先：１　＆＄演劇\n　＞メニュー\n\n＊入口\n　＞タイトル\n\n＊メニュー\n  女の子：う。\n＠笑顔：\\s[1]\n";
    let findings = report_of(TOML, &[("dic/talk.pasta", text)]).findings;
    assert!(findings.is_empty(), "{findings:?}");
}

/// おすすめメニューの項目・区切りは組み込みの飛び先として見つかる
#[test]
fn call_to_recommend_builtin_is_found() {
    let text = "＊メニュー\n  ＞おすすめ項目（「a」、「https://a/」）\n  ＞おすすめ区切り\n  ＞recommend_item（「b」、「https://b/」）\n  ＞recommend_separator\n";
    assert_eq!(reference_findings(TOML, text), vec![]);
}

/// シーン数の 4 つの名前は組み込みの飛び先として見つかる
#[test]
fn call_to_scene_count_builtin_is_found() {
    let text = "＊会話\n  ＞シーン数（「a」）\n  ＞scene_count（「a」）\n  ＞シーン数完全一致（「a」）\n  ＞scene_count_exact（「a」）\n";
    assert_eq!(reference_findings(TOML, text), vec![]);
}

/// スロットの 5 つの関数は日本語名も英字名も組み込みの飛び先として見つかる
#[test]
fn call_to_slot_builtin_is_found() {
    let text = "＊会話\n  ＞スロット保存（１）\n  ＞slot_save（１）\n  ＞スロット読込（１）\n  ＞slot_load（１）\n  ＞スロット消去\n  ＞slot_clear\n  ＞スロット情報（１）\n  ＞slot_info（１）\n  ＞保存数\n  ＞save_count\n";
    assert_eq!(reference_findings(TOML, text), vec![]);
}

/// 自動トークの停止・再開も組み込みは完全一致だけ。途中まで・全角英字は見つからない
#[test]
fn call_to_partial_or_fullwidth_builtin_name_is_missing() {
    let text = "＊会話\n  ＞自動トーク\n  ＞ｐａｕｓｅ＿ａｕｔｏ＿ｔａｌｋ\n";
    let missing = |line, name: &str| {
        (
            line,
            FindingKind::CallTargetMissing,
            format!(
                "Call の飛び先「{name}」が辞書のシーンにありません（Lua で定義していれば問題ありません）"
            ),
        )
    };
    assert_eq!(
        reference_findings(TOML, text),
        vec![
            missing(2, "自動トーク"),
            missing(3, "ｐａｕｓｅ＿ａｕｔｏ＿ｔａｌｋ")
        ]
    );
}

#[test]
fn string_literal_dynamic_call_is_checked_as_static() {
    let text = "＊会話\n  ＞「無いシーン」\n";
    assert_eq!(
        reference_findings(TOML, text),
        vec![(
            2,
            FindingKind::CallTargetMissing,
            "Call の飛び先「無いシーン」が辞書のシーンにありません（Lua で定義していれば問題ありません）"
                .into()
        )]
    );
}

/// 括弧で囲んだ文字列リテラルも実行時は `act:call_key("…")` になるので静的に探し、動的に数えない
#[test]
fn parenthesized_string_literal_call_is_checked_as_static() {
    let text = "＊会話\n  ＞（「無い」）\n  ＞（（「会話」））\n";
    let report = report_of(TOML, &[("dic/talk.pasta", text)]);
    assert_eq!(
        reference_findings(TOML, text),
        vec![(
            2,
            FindingKind::CallTargetMissing,
            "Call の飛び先「無い」が辞書のシーンにありません（Lua で定義していれば問題ありません）"
                .into()
        )]
    );
    assert_eq!(report.stats.unchecked_dynamic_calls, 0);
}

#[test]
fn choice_finds_local_then_global_and_skips_on() {
    // `＠？script:…` は DSL の id に `:` が書けず構文エラーになるので、references.rs の単体テストで確かめる
    let text = "＊会話\n  ＠？選択\n  ＠？挨\n  ＠？OnBoot\n  ＠？無い\n  ・選択\n    さくら：あ。\n＊挨拶\n  さくら：い。\n";
    assert_eq!(
        reference_findings(TOML, text),
        vec![(
            5,
            FindingKind::ChoiceTargetMissing,
            "選択肢のジャンプ先「無い」が辞書のシーンにありません（Lua で定義・振り分けていれば問題ありません）"
                .into()
        )]
    );
}

/// 選択肢の列は字下げの後ろの `＠？` の位置。Call と同じく行の頭ではない
#[test]
fn choice_column_is_at_choice_marker_like_call() {
    let text = "＊会話\n  ＞無いシーン\n  ＠？無い選択\n\u{3000}＠？無い選択２\n";
    let got: Vec<_> = report_of(TOML, &[("dic/talk.pasta", text)])
        .findings
        .into_iter()
        .filter(|f| {
            matches!(
                f.code,
                FindingKind::CallTargetMissing | FindingKind::ChoiceTargetMissing
            )
        })
        .map(|f| (f.line, f.column, f.code))
        .collect();
    assert_eq!(
        got,
        vec![
            (Some(2), Some(3), FindingKind::CallTargetMissing),
            (Some(3), Some(3), FindingKind::ChoiceTargetMissing),
            (Some(4), Some(2), FindingKind::ChoiceTargetMissing),
        ]
    );
}

#[test]
fn choice_does_not_use_builtin_names() {
    let text = "＊会話\n  ＠？yield\n";
    let found = reference_findings(TOML, text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].1, FindingKind::ChoiceTargetMissing);
}

/// 順番の混ざりだけを (行, 列, 理由) で返す
fn order_mixed_findings(text: &str) -> Vec<(u32, u32, String)> {
    report_of(TOML, &[("dic/talk.pasta", text)])
        .findings
        .into_iter()
        .filter(|f| f.code == FindingKind::CallOrderMixed)
        .map(|f| (f.line.unwrap(), f.column.unwrap(), f.message))
        .collect()
}

/// 名前が決まった Call の候補の同じ ＆優先 の組に順番の有る・無いが混ざれば誤り。Call の位置に順番の無い候補を示す
#[test]
fn call_candidates_mixing_order_is_error_at_call() {
    // グローバル（文字列リテラルの Call も名前が決まっている）
    let text = "＊会話
  ＞挨拶
  ＞（「挨拶」）
＊挨拶　＆順番：１
  さくら：あ。
＊挨拶
  さくら：い。
＊挨拶　＆順番：２
  さくら：う。
";
    let mixed = "Call の飛び先「挨拶」の候補に ＆順番 の有るものと無いもの（ghost/master/dic/talk.pasta:6）が混ざっているため、順番どおりに選ばれずシャッフルで選ばれます";
    assert_eq!(
        order_mixed_findings(text),
        vec![(2, 3, mixed.into()), (3, 3, mixed.into())]
    );
    assert_eq!(FindingKind::CallOrderMixed.severity(), Severity::Error);

    // ローカル（自分のグローバルシーンの配下）。順番の無い候補を全部並べる
    let text = "＊会話
  ＞選択
  ・選択　＆順番：１
    さくら：あ。
  ・選択
    さくら：い。
  ・選択
    さくら：う。
";
    let found = order_mixed_findings(text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, 2);
    assert!(
        found[0]
            .2
            .contains("（ghost/master/dic/talk.pasta:5、ghost/master/dic/talk.pasta:7）"),
        "{found:?}"
    );
}

/// ＆優先 の値が違う候補は別の組なので混ざらない。名前が文字でない Call は見ない
#[test]
fn call_order_mixed_is_per_priority_and_static_only() {
    let text = "＊会話
  ＞挨拶
＊挨拶　＆優先：１　＆順番：１
  さくら：あ。
＊挨拶　＆優先：１　＆順番：２
  さくら：い。
＊挨拶
  さくら：う。
";
    assert_eq!(order_mixed_findings(text), vec![]);

    let text = "＊会話
  ＄変数＝「挨拶」
  ＞＄変数
＊挨拶　＆順番：１
  さくら：あ。
＊挨拶
  さくら：い。
";
    assert_eq!(order_mixed_findings(text), vec![]);
}

#[test]
fn dynamic_calls_are_counted_not_reported() {
    let text = "＊会話\n  ＄変数＝「会話」\n  ＞＄変数\n  ＞＄変数\n  ＞会話\n";
    let report = report_of(TOML, &[("dic/talk.pasta", text)]);
    assert_eq!(reference_findings(TOML, text), vec![]);
    assert_eq!(report.stats.unchecked_dynamic_calls, 2);
    assert!(report.stats.skip_reasons.is_empty());
    assert_eq!(
        report.lines().last().unwrap(),
        "検査した辞書ファイル 1 個: 誤り 0 件、注意 0 件、飛び先を検査しなかった Call 2 件"
    );
}

#[test]
fn syntax_error_skips_references_with_notice() {
    let dics = [
        ("dic/a.pasta", "＊会話\n  ＞無いシーン\n  ＞＄変数\n"),
        ("dic/b.pasta", "＊別\n  さくら：い。\n＄＄＄\n"),
    ];
    let report = report_of(TOML, &dics);
    assert_eq!(report.stats.skip_reasons, [SkipReason::Syntax]);
    assert_eq!(report.stats.unchecked_dynamic_calls, 0);
    assert!(
        !report.findings.iter().any(|f| matches!(
            f.code,
            FindingKind::CallTargetMissing | FindingKind::ChoiceTargetMissing
        )),
        "{:?}",
        report.lines()
    );
    let lines = report.lines();
    assert!(
        lines.contains(&"構文エラーがあるため、飛び先の検査をしていません。".to_string()),
        "{lines:?}"
    );
    assert!(!lines.last().unwrap().contains("飛び先を検査しなかった"));
}

/// 無い飛び先への Call・選択肢を持つ辞書
const MISSING_TARGETS: &str = "＊会話\n  ＞無いシーン\n  ＠？無い選択\n";

/// (パス, 中身) の辞書
type Dics = Vec<(&'static str, FileText)>;

/// pasta.toml の中身と (パス, 中身) の辞書でゴーストを検査する
fn report_with(toml: TomlSource, dics: Dics) -> Report {
    let input = GhostInput {
        pasta_toml: toml,
        entries: dics.iter().map(|(p, _)| p.to_string()).collect(),
        dirs: vec![],
    };
    let files = dics.into_iter().map(|(p, t)| (p.to_string(), t)).collect();
    validate_ghost(&input, &files)
}

fn text(t: &str) -> FileText {
    FileText::Text { text: t.into() }
}

fn toml(t: &str) -> TomlSource {
    TomlSource::Text { text: t.into() }
}

fn missing_targets(report: &Report) -> usize {
    report
        .findings
        .iter()
        .filter(|f| {
            matches!(
                f.code,
                FindingKind::CallTargetMissing | FindingKind::ChoiceTargetMissing
            )
        })
        .count()
}

/// 辞書の中身・集め方・別名表が分からないときは飛び先の検査を丸ごと省き、理由は当たるものだけ
#[test]
fn unknown_dictionary_contents_skip_references_with_matching_reasons() {
    use SkipReason::*;
    let a = || ("dic/a.pasta", text(MISSING_TARGETS));
    let bad_syntax = || ("dic/b.pasta", text("＊別\n＄＄＄\n"));
    let unreadable = FileText::Unreadable {
        reason: "denied".into(),
    };
    let cases: Vec<(&str, TomlSource, Dics, Vec<SkipReason>)> = vec![
        (
            "読めない辞書",
            toml(TOML),
            vec![a(), ("dic/b.pasta", unreadable.clone())],
            vec![UnreadableFile],
        ),
        (
            "UTF-8 で読めない辞書",
            toml(TOML),
            vec![a(), ("dic/b.pasta", FileText::NotUtf8)],
            vec![UnreadableFile],
        ),
        (
            "pasta.toml を読めない",
            TomlSource::Unreadable {
                reason: "denied".into(),
            },
            vec![a()],
            vec![Config],
        ),
        ("TOML の誤り", toml("[loader\n"), vec![a()], vec![Config]),
        (
            "[loader] の型",
            toml("[loader]\npasta_patterns = \"x\"\n"),
            vec![a()],
            vec![Config],
        ),
        (
            "読めないパターン",
            toml("[loader]\npasta_patterns = [\"dic/[*.pasta\", \"dic/*.pasta\"]\n"),
            vec![a()],
            vec![Config],
        ),
        (
            "[scene.alias] の誤り",
            toml("[scene.alias]\nOnTalk = [\"会話\", \"\"]\n"),
            vec![a()],
            vec![Config],
        ),
        (
            "[cue.alias] の誤り",
            toml("[cue.alias]\nselect = [\"bind\"]\n"),
            vec![a()],
            vec![Config],
        ),
        (
            "構文エラー",
            toml(TOML),
            vec![a(), bad_syntax()],
            vec![Syntax],
        ),
        (
            "構文エラーと pasta.toml の誤り",
            toml("[scene.alias]\nOnTalk = [\"\"]\n"),
            vec![a(), bad_syntax()],
            vec![Syntax, Config],
        ),
        (
            "3 つとも",
            toml("[loader\n"),
            vec![a(), bad_syntax(), ("dic/c.pasta", FileText::NotUtf8)],
            vec![Syntax, UnreadableFile, Config],
        ),
    ];
    for (name, toml, dics, reasons) in cases {
        let report = report_with(toml, dics);
        let lines = report.lines();
        assert_eq!(report.stats.skip_reasons, reasons, "{name}: {lines:?}");
        assert_eq!(missing_targets(&report), 0, "{name}: {lines:?}");
        assert_eq!(report.stats.unchecked_dynamic_calls, 0, "{name}");
        // 原因そのものは今までどおり誤りとして報告する
        assert!(report.has_errors(), "{name}");
        assert!(
            !lines.last().unwrap().contains("飛び先を検査しなかった"),
            "{name}: {lines:?}"
        );
    }
}

/// 省く条件に当たらない誤りだけなら飛び先を検査する
#[test]
fn other_errors_still_check_references() {
    let a = || ("dic/a.pasta", text(MISSING_TARGETS));
    let cases: Vec<(&str, TomlSource, Dics, FindingKind)> = vec![
        (
            "pasta.toml が無い",
            TomlSource::Missing,
            vec![a()],
            FindingKind::ConfigMissing,
        ),
        (
            "init.pasta",
            toml(TOML),
            vec![a(), ("dic/init.pasta", text("＊別\n  さくら：あ。\n"))],
            FindingKind::InitFileName,
        ),
        (
            "モジュール名の重なり",
            toml(TOML),
            vec![
                ("dic/a-b.pasta", text(MISSING_TARGETS)),
                ("dic/a_b.pasta", text("＊別\n  さくら：あ。\n")),
            ],
            FindingKind::ModulePastaCollision,
        ),
        (
            "トランスパイルの誤り",
            toml(TOML),
            vec![
                a(),
                (
                    "dic/b.pasta",
                    text("＊別\n  さくら：あ。\n  ＄x＝＄％p＋1\n"),
                ),
            ],
            FindingKind::TranspilePropertyInExpr,
        ),
    ];
    for (name, toml, dics, kind) in cases {
        let report = report_with(toml, dics);
        let lines = report.lines();
        assert!(
            report.findings.iter().any(|f| f.code == kind),
            "{name}: {lines:?}"
        );
        assert!(report.stats.skip_reasons.is_empty(), "{name}: {lines:?}");
        assert_eq!(missing_targets(&report), 2, "{name}: {lines:?}");
    }
}

/// フォルダの誤りだけなら飛び先を検査する
#[test]
fn folder_error_alone_still_checks_references() {
    let input = GhostInput {
        pasta_toml: toml(TOML),
        entries: vec!["dic/a.pasta".into()],
        dirs: vec!["dic".into(), "dic/x.pasta".into()],
    };
    let files = BTreeMap::from([("dic/a.pasta".to_string(), text(MISSING_TARGETS))]);
    let report = validate_ghost(&input, &files);
    let lines = report.lines();
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == FindingKind::FolderMatchesPattern && f.path == "dic/x.pasta"),
        "{lines:?}"
    );
    assert!(report.stats.skip_reasons.is_empty(), "{lines:?}");
    assert_eq!(missing_targets(&report), 2, "{lines:?}");
}

const EXACT_TOML: &str =
    "[loader]\npasta_patterns = [\"dic/**/*.pasta\"]\n[scene]\nmatch = \"exact\"\n";

fn call_missing(line: u32, shown: &str) -> (u32, FindingKind, String) {
    (
        line,
        FindingKind::CallTargetMissing,
        format!(
            "Call の飛び先「{shown}」が辞書のシーンにありません（Lua で定義していれば問題ありません）"
        ),
    )
}

#[test]
fn exact_call_needs_scene_of_exact_name() {
    let text = "＊会話\n  ＞＞名前\n  ＞名前\n  ・選択肢A\n    さくら：あ。\n  ＞＞選択肢\n＊名前All\n  さくら：い。\n";
    let report = report_of(TOML, &[("dic/talk.pasta", text)]);
    assert!(report.stats.skip_reasons.is_empty());
    assert_eq!(
        reference_findings(TOML, text),
        vec![call_missing(2, "＞＞名前"), call_missing(6, "＞＞選択肢")]
    );
}

#[test]
fn exact_call_found_in_local_global_and_builtin() {
    let text = "＊会話\n  ＞＞名前\n  ＞＞選択肢\n  ＞＞yield\n  ＞＞「名前」\n  ・選択肢\n    さくら：あ。\n＊名前\n  さくら：い。\n＊名前All\n  さくら：う。\n";
    assert_eq!(reference_findings(TOML, text), vec![]);
}

#[test]
fn exact_mode_checks_call_and_choice_by_exact_name() {
    let text = "＊会話\n  ＞挨\n  ＞挨拶\n  ＠？挨\n  ＠？挨拶\n  ＠？選\n  ・選択\n    さくら：あ。\n＊挨拶\n  さくら：い。\n";
    assert_eq!(
        reference_findings(EXACT_TOML, text),
        vec![
            call_missing(2, "挨"),
            (
                4,
                FindingKind::ChoiceTargetMissing,
                "選択肢のジャンプ先「挨」が辞書のシーンにありません（Lua で定義・振り分けていれば問題ありません）".into()
            ),
            (
                6,
                FindingKind::ChoiceTargetMissing,
                "選択肢のジャンプ先「選」が辞書のシーンにありません（Lua で定義・振り分けていれば問題ありません）".into()
            ),
        ]
    );
    assert_eq!(reference_findings(TOML, text), vec![]);
}

#[test]
fn dynamic_exact_calls_are_counted_not_reported() {
    let text = "＊会話\n  ＄変数＝「無い」\n  ＞＞＄変数\n  ＞＄変数\n";
    let report = report_of(TOML, &[("dic/talk.pasta", text)]);
    assert_eq!(reference_findings(TOML, text), vec![]);
    assert_eq!(report.stats.unchecked_dynamic_calls, 2);
}

/// 英大文字の規則で受け口から外れるシーンも、検査は名前から見分けないので何も言わない
#[test]
fn scenes_dropped_by_uppercase_rule_are_not_reported() {
    let text = "＊OnMouseClick\n  さくら：あ。\n＊OnMouseClickEx\n  さくら：い。\n＊OnTalkMorning\n  さくら：う。\n";
    for toml in [TOML, EXACT_TOML] {
        let report = report_of(toml, &[("dic/talk.pasta", text)]);
        assert!(report.findings.is_empty(), "{:?}", report.findings);
    }
}

/// 時間切れの飛び先の注意だけを (行, 列, 分類, 理由) で返す
fn timeout_findings(text: &str) -> Vec<(u32, u32, Severity, String)> {
    report_of(TOML, &[("dic/talk.pasta", text)])
        .findings
        .into_iter()
        .filter(|f| f.code == FindingKind::ChoiceTimeoutTargetMissing)
        .map(|f| (f.line.unwrap(), f.column.unwrap(), f.severity, f.message))
        .collect()
}

#[test]
fn select_timeout_target_missing_is_warning_at_cue_marker() {
    let text = "＊会話\n  ＠？はい\n  ！select（２００００、無い先）\n\u{3000}！select（１０、「無い先２」）\n  ・はい\n    さくら：あ。\n";
    let missing = |name: &str| {
        format!(
            "`！select` の時間切れの飛び先「{name}」が辞書のシーンにありません（Lua で定義・振り分けていれば問題ありません）"
        )
    };
    assert_eq!(
        timeout_findings(text),
        vec![
            (3, 3, Severity::Warning, missing("無い先")),
            (4, 2, Severity::Warning, missing("無い先２")),
        ]
    );
}

#[test]
fn select_timeout_target_found_in_local_global_and_on_scene() {
    let text = "＊会話\n  ！select（２００００、時間切れ）\n  ！select（２００００、「挨拶」）\n  ！select（２００００、OnTimeout）\n  ！select（１０）\n  ・時間切れ\n    さくら：あ。\n＊挨拶\n  さくら：い。\n＊OnTimeout\n  さくら：う。\n";
    assert_eq!(timeout_findings(text), vec![]);
}

#[test]
fn select_timeout_target_starting_with_on_is_still_looked_up() {
    let text = "＊会話\n  ！select（２００００、OnNothing）\n";
    let found = timeout_findings(text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].3.contains("「OnNothing」"));
}

/// リンクの飛び先の注意だけを (行, 列, 分類, 理由) で返す
fn link_findings(toml: &str, text: &str) -> Vec<(u32, u32, Severity, String)> {
    report_of(toml, &[("dic/talk.pasta", text)])
        .findings
        .into_iter()
        .filter(|f| f.code == FindingKind::LinkTargetMissing)
        .map(|f| (f.line.unwrap(), f.column.unwrap(), f.severity, f.message))
        .collect()
}

fn link_missing(line: u32, column: u32, target: &str) -> (u32, u32, Severity, String) {
    (
        line,
        column,
        Severity::Warning,
        format!(
            "リンクの飛び先「{target}」が辞書のシーンにありません（Lua で定義・振り分けていれば問題ありません）"
        ),
    )
}

#[test]
fn link_target_missing_is_the_only_finding_at_link_marker() {
    let text = "＊会話\n  さくら：ねえ、＠？どこか へ行く？\n";
    assert_eq!(
        report_of(TOML, &[("dic/talk.pasta", text)]).findings.len(),
        1
    );
    assert_eq!(
        link_findings(TOML, text),
        vec![link_missing(2, 10, "どこか")]
    );
}

#[test]
fn each_missing_link_is_reported_in_action_and_continuation_lines() {
    let text = "＊会話\n  さくら：＠？山「やま」か＠？海「うみ」\n  ：＠？空「そら」\n";
    assert_eq!(
        link_findings(TOML, text),
        vec![
            link_missing(2, 7, "山"),
            link_missing(2, 15, "海"),
            link_missing(3, 4, "空"),
        ]
    );
}

#[test]
fn link_finds_local_then_global_by_match_mode_and_skips_on() {
    let text = "＊会話\n  さくら：＠？選 ＠？挨 ＠？こんにちは ＠？OnNothing ＠？yield\n  ・選択\n    さくら：あ。\n＊挨拶\n  さくら：い。\n＊別\n  さくら：＠？選\n";
    let alias = "[scene.alias]\n\"挨拶\" = [\"こんにちは\"]\n";
    let yield_missing = link_missing(2, 35, "yield");
    let other_scene = link_missing(8, 7, "選");
    assert_eq!(
        link_findings(&format!("{TOML}{alias}"), text),
        vec![yield_missing.clone(), other_scene.clone()]
    );
    assert_eq!(
        link_findings(&format!("{EXACT_TOML}{alias}"), text),
        vec![
            link_missing(2, 7, "選"),
            link_missing(2, 11, "挨"),
            yield_missing,
            other_scene,
        ]
    );
}

#[test]
fn syntax_error_skips_link_targets_with_notice() {
    let report = report_of(
        TOML,
        &[
            ("dic/a.pasta", "＊会話\n  さくら：＠？どこか\n"),
            ("dic/b.pasta", "＊別\n＄＄＄\n"),
        ],
    );
    assert_eq!(report.stats.skip_reasons, [SkipReason::Syntax]);
    assert!(
        report
            .findings
            .iter()
            .all(|f| f.code == FindingKind::Syntax),
        "{:?}",
        report.findings
    );
    assert!(
        report
            .lines()
            .contains(&"構文エラーがあるため、飛び先の検査をしていません。".to_string())
    );
}
