// ローダー関連の統合テストをグルーピングするエントリーポイント。
// common ヘルパーは #[path] で tests/common/ を参照する。

#[path = "../common/mod.rs"]
mod common;
#[path = "../common/traced.rs"]
mod traced;

mod cache_test;
mod calendar_test;
mod config_actors_initialization_test;
mod config_defaults_test;
mod config_sections_test;
mod config_test;
mod lifecycle_test;
mod lua_passthrough_test;
mod path_robustness_test;
mod sakura_script_identity_test;
mod scene_alias_cache_test;
mod scene_alias_wiring_test;
mod startup_fatal_test;
mod startup_test;
