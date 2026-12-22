// トランスパイラ関連の統合テストをグルーピングするエントリーポイント。
// common ヘルパーは #[path] で tests/common/ を参照する。

#[path = "../common/mod.rs"]
mod common;

mod actor_word_dictionary_test;
mod basic_test;
mod choice_timeout_transpile_test;
mod choice_transpile_test;
mod code_generator_test;
mod comparison_test;
mod cue_command_codegen_test;
mod cue_command_passthrough_test;
mod dynamic_call_test;
mod dynamic_word_ref_test;
mod failure_output_test;
mod fallback_search_integration_test;
mod final_regression_test;
mod link_run_test;
mod record_wiring_element_test;
mod record_wiring_scope_test;
mod runtime_safety_test;
mod scene_alias_declared_name_test;
mod scene_test;
mod snapshot_test;
mod source_map_seam_test;
mod table_field_test;
mod transpile_sink_port_test;
mod zero_cost_regression_test;
