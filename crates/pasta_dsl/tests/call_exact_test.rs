//! 完全一致の Call（＞＞名前）のパーサーテスト

use pasta_dsl::parser::*;

fn calls(source: &str) -> Vec<CallScene> {
    let file = parse_str(source, "test.pasta").unwrap();
    file.items
        .into_iter()
        .filter_map(|item| match item {
            FileItem::GlobalSceneScope(gs) => Some(gs),
            _ => None,
        })
        .flat_map(|gs| gs.local_scenes)
        .flat_map(|ls| ls.items)
        .filter_map(|item| match item {
            LocalSceneItem::CallScene(cs) => Some(cs),
            _ => None,
        })
        .collect()
}

fn one(line: &str) -> CallScene {
    let mut v = calls(&format!("＊テスト\n　{line}\n"));
    assert_eq!(v.len(), 1, "{line}");
    v.remove(0)
}

#[test]
fn exact_marker_combinations_are_exact_static() {
    for marker in ["＞＞", ">>", "＞>", ">＞"] {
        let cs = one(&format!("{marker}名前"));
        assert!(cs.exact, "{marker}");
        assert!(
            matches!(&cs.target, CallTarget::Static(n) if n == "名前"),
            "{marker}"
        );
    }
}

#[test]
fn single_marker_is_not_exact() {
    assert!(!one("＞名前").exact);
    assert!(!one(">名前").exact);
}

#[test]
fn exact_with_dynamic_and_args() {
    assert!(one("＞＞「季節」＆＄月").exact);
    assert!(one("＞＞＄次の場面").exact);
    let cs = one("＞＞紹介（「ぱすた」、3）");
    assert!(cs.exact);
    assert!(cs.args.is_some());
}

#[test]
fn bare_exact_marker_is_error() {
    assert!(parse_str("＊テスト\n　＞＞\n", "test.pasta").is_err());
}

#[test]
fn triple_marker_is_error() {
    assert!(parse_str("＊テスト\n　＞＞＞名前\n", "test.pasta").is_err());
}
