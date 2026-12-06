// 検索関連の統合テストをグルーピングするエントリーポイント。
// common ヘルパーは #[path] で tests/common/ を参照する。

#[path = "../common/mod.rs"]
mod common;
#[path = "../common/traced.rs"]
mod traced;

mod module_test;
mod scene_cond_search_test;
mod scene_match_search_test;
mod scene_pick_search_test;
mod scene_search_test;
