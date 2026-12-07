//! 比べ方ごとの候補と順送りの鍵のテスト

use super::*;
use crate::registry::SceneRegistry;
use crate::registry::random::MockRandomSelector;

/// 大域シーンを名前の順に登録する（並びは候補の ID の順のまま）
fn table(globals: &[&str]) -> SceneTable {
    let mut registry = SceneRegistry::new();
    for name in globals {
        registry.register_global(name, Vec::new());
    }
    SceneTable::from_scene_registry(registry, Box::new(MockRandomSelector::new(vec![])))
}

fn name(table: &SceneTable, id: SceneId) -> String {
    table.get_scene(id).unwrap().name.clone()
}

fn collect(table: &SceneTable, module: &str, key: &str, how: SceneMatch) -> Vec<String> {
    let mut names: Vec<String> = table
        .collect_candidates_by(module, key, how)
        .unwrap()
        .into_iter()
        .map(|id| name(table, id))
        .collect();
    names.sort();
    names
}

fn pick(table: &mut SceneTable, key: &str, how: SceneMatch) -> String {
    let id = table.resolve_scene_id_by("", key, how, None).unwrap();
    name(table, id)
}

#[test]
fn test_no_upper_drops_upper_continuation() {
    let mut t = table(&["OnInstallComplete", "OnInstallCompleteAll"]);
    assert_eq!(
        collect(&t, "", "OnInstallComplete", SceneMatch::PrefixNoUpper),
        vec!["OnInstallComplete"]
    );
    assert_eq!(
        collect(&t, "", "OnInstallComplete", SceneMatch::Prefix),
        vec!["OnInstallComplete", "OnInstallCompleteAll"]
    );
    for _ in 0..4 {
        assert_eq!(
            pick(&mut t, "OnInstallComplete", SceneMatch::PrefixNoUpper),
            "OnInstallComplete"
        );
    }
    // 続きのシーン自身は自分の名前で見つかる（等しいキーは続きが空）
    assert_eq!(
        pick(&mut t, "OnInstallCompleteAll", SceneMatch::PrefixNoUpper),
        "OnInstallCompleteAll"
    );
}

#[test]
fn test_no_upper_keeps_non_ascii_upper_continuation() {
    let t = table(&["OnBoot", "OnBoot朝"]);
    assert_eq!(
        collect(&t, "", "OnBoot", SceneMatch::PrefixNoUpper),
        vec!["OnBoot", "OnBoot朝"]
    );

    let t = table(&["OnTalk_Morning", "OnTalkＭｏｒｎｉｎｇ", "OnTalkMorning"]);
    assert_eq!(
        collect(&t, "", "OnTalk", SceneMatch::PrefixNoUpper),
        vec!["OnTalk_Morning", "OnTalkＭｏｒｎｉｎｇ"]
    );
}

#[test]
fn test_no_upper_applies_to_japanese_names() {
    let t = table(&["時報12", "時報12Morning"]);
    assert_eq!(
        collect(&t, "", "時報12", SceneMatch::PrefixNoUpper),
        vec!["時報12"]
    );
}

#[test]
fn test_no_upper_in_local_scope() {
    let mut registry = SceneRegistry::new();
    let (_, counter) = registry.register_global("親", Vec::new());
    registry.register_local("OnInstallComplete", "親", counter, 1, Vec::new());
    registry.register_local("OnInstallCompleteAll", "親", counter, 1, Vec::new());
    registry.register_local("OnInstallComplete朝", "親", counter, 1, Vec::new());
    let t = SceneTable::from_scene_registry(registry, Box::new(MockRandomSelector::new(vec![])));
    assert_eq!(
        collect(&t, "親_1", "OnInstallComplete", SceneMatch::PrefixNoUpper),
        vec!["OnInstallComplete", "OnInstallComplete朝"]
    );
    assert_eq!(
        collect(
            &t,
            "親_1",
            "OnInstallCompleteAll",
            SceneMatch::PrefixNoUpper
        ),
        vec!["OnInstallCompleteAll"]
    );
}

/// 外して 0 件は条件漏れでなく「見つからない」
#[test]
fn test_no_upper_all_dropped_is_not_found() {
    let mut t = table(&["OnInstallCompleteAll"]);
    assert!(matches!(
        t.collect_candidates_by("", "OnInstallComplete", SceneMatch::PrefixNoUpper),
        Err(SceneTableError::SceneNotFound { .. })
    ));
    let mut never = |_: &SceneInfo| false;
    assert!(matches!(
        t.resolve_scene_id_by(
            "",
            "OnInstallComplete",
            SceneMatch::PrefixNoUpper,
            Some(&mut never)
        ),
        Err(SceneTableError::SceneNotFound { .. })
    ));
}

/// 外すものが無い名前は前方一致と同じ鍵で、交互に呼んでも 1 つの並びを進める
#[test]
fn test_no_upper_without_drop_shares_prefix_round() {
    let mut t = table(&["OnBoot", "OnBoot朝"]);
    let picks: Vec<String> = (0..4)
        .map(|i| {
            let how = if i % 2 == 0 {
                SceneMatch::Prefix
            } else {
                SceneMatch::PrefixNoUpper
            };
            pick(&mut t, "OnBoot", how)
        })
        .collect();
    assert_eq!(picks, vec!["OnBoot", "OnBoot朝", "OnBoot", "OnBoot朝"]);
    assert_eq!(t.cache.len(), 1);
}

/// 外した名前は別の鍵: 前方一致と交互に呼んでも外したシーンを返さない
#[test]
fn test_no_upper_with_drop_never_returns_dropped() {
    let mut t = table(&["OnTalk", "OnTalkMorning"]);
    let mut prefix_picks = Vec::new();
    for _ in 0..6 {
        prefix_picks.push(pick(&mut t, "OnTalk", SceneMatch::Prefix));
        assert_eq!(pick(&mut t, "OnTalk", SceneMatch::PrefixNoUpper), "OnTalk");
    }
    assert_eq!(
        prefix_picks,
        vec![
            "OnTalk",
            "OnTalkMorning",
            "OnTalk",
            "OnTalkMorning",
            "OnTalk",
            "OnTalkMorning"
        ]
    );
    assert_eq!(t.cache.len(), 2);
}

#[test]
fn test_exact_collects_equal_key_only() {
    let t = table(&["OnTalk", "OnTalk朝", "OnTalkMorning"]);
    assert_eq!(collect(&t, "", "OnTalk", SceneMatch::Exact), vec!["OnTalk"]);
}
