//! pasta.dll が組み込みで持つ Call の飛び先の名前。
//!
//! 実物は pasta_lua の pasta_scripts。一致テストが実行時の `GLOBAL` と act の関数の名前を列挙して照らす。

/// `GLOBAL` の関数（`yield`・`チェイントーク`・シーン数・シーン数完全一致は `pasta/global.lua`、
/// ゴースト終了と自動トークの停止・再開は `pasta/shiori/entry.lua`、
/// おすすめメニューの項目・区切りは `pasta/shiori/event/recommend.lua`、
/// 演劇再開とクリック待ち・既読スキップのモードは再生の受け口、
/// スロットの保存・読込・消去・情報は `pasta/shiori/event/slot.lua`）
pub const GLOBAL_NAMES: [&str; 30] = [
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
];

/// act のメソッド（`pasta/act.lua` の `ACT_IMPL` の関数。メタメソッドの `__index` は除く）
pub const ACT_METHODS: [&str; 29] = [
    "init_scene",
    "talk",
    "sakura_script",
    "raw_script",
    "surface",
    "wait",
    "newline",
    "clear",
    "choice",
    "choice_timeout",
    "find_act_handler",
    "find_handler",
    "word",
    "expr_fn",
    "expr_fn_var",
    "actor_proxy",
    "global_fn",
    "build",
    "yield",
    "find_scene",
    "call",
    "call_key",
    "restore_scene",
    "call_restore",
    "failure",
    "set_spot",
    "clear_spot",
    "line",
    "cue",
];

/// SHIORI 用の act のメソッド（`pasta/shiori/act.lua` の `SHIORI_ACT_IMPL` の関数。`__index` は除く）
pub const SHIORI_ACT_METHODS: [&str; 5] = [
    "build",
    "transfer_date_to_var",
    "transfer_req_to_var",
    "set_property",
    "get_property",
];

/// 名前が組み込みの飛び先のいずれかと完全に同じか
pub(crate) fn is_builtin(name: &str) -> bool {
    [&GLOBAL_NAMES[..], &ACT_METHODS, &SHIORI_ACT_METHODS]
        .iter()
        .any(|names| names.contains(&name))
}

/// 名前が頭に持つ `GLOBAL_NAMES` の名前のうち、いちばん長いもの（同じ名前も含む）
pub(crate) fn global_prefix_of(name: &str) -> Option<&'static str> {
    GLOBAL_NAMES
        .iter()
        .copied()
        .filter(|b| name.starts_with(b))
        .max_by_key(|b| b.len())
}

/// 読み込みで pasta.dll が必ず値を入れる保存変数（`pasta/save.lua`）。条件に直に書いても未代入の注意を出さない
pub const ENGINE_SAVE_VARS: [&str; 6] = [
    "既読スキップモード",
    "クリック待ちモード",
    "クリック待ち時間",
    "pasta_volume_music",
    "pasta_volume_effect",
    "pasta_volume_voice",
];
