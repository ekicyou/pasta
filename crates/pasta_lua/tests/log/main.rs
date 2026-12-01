// ログ関連の統合テストをグルーピングするエントリーポイント。

#[path = "../common/traced.rs"]
mod traced;

mod integration_test;
mod module_test;
mod stack_level_test;
