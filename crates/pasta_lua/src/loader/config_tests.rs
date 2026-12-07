use super::*;
use pasta_core::SceneMatchError;

/// 既定の探索パターンは慣例 dic 配置（直下・一階層・多階層）を網羅する
/// 再帰形 glob を返す。
#[test]
fn default_pasta_patterns_is_recursive() {
    assert_eq!(default_pasta_patterns(), vec!["dic/**/*.pasta".to_string()]);
}

/// `LoaderConfig::default()` の `pasta_patterns` も同じ再帰形既定を採用する。
#[test]
fn loader_config_default_uses_recursive_pasta_patterns() {
    assert_eq!(
        LoaderConfig::default().pasta_patterns,
        vec!["dic/**/*.pasta".to_string()]
    );
}

/// テスト補助: `custom_fields["ghost"]` をテーブルとして取り出す。
fn ghost_table(config: &PastaConfig) -> &toml::Table {
    config
        .custom_fields
        .get("ghost")
        .and_then(|v| v.as_table())
        .expect("ghost section should exist after apply_shiori_defaults")
}

/// `[ghost]` セクションを完全に省略した場合、補完後に全5キーが
/// SSOT 既定値（180/300/30/1.5/1.5）で埋まる。
#[test]
fn apply_shiori_defaults_fills_all_ghost_keys_when_section_omitted() {
    // `from_str` は `apply_shiori_defaults` を適用して `[ghost]` を作ってしまうので、
    // 経由せず `custom_fields` を直接組み、`[ghost]` が無い入力で関数だけを試す。
    let mut config = PastaConfig::default();
    config.custom_fields.insert("actor".to_string(), {
        let mut actor = toml::Table::new();
        actor.insert(
            "name".to_string(),
            toml::Value::String("sakura".to_string()),
        );
        toml::Value::Table(actor)
    });
    assert!(
        config.custom_fields.get("ghost").is_none(),
        "precondition: ghost section absent before apply"
    );

    config.apply_shiori_defaults();

    let ghost = ghost_table(&config);
    assert_eq!(
        ghost.get("talk_interval_min").unwrap().as_integer(),
        Some(180)
    );
    assert_eq!(
        ghost.get("talk_interval_max").unwrap().as_integer(),
        Some(300)
    );
    assert_eq!(ghost.get("hour_margin").unwrap().as_integer(), Some(30));
    assert_eq!(ghost.get("spot_newlines").unwrap().as_float(), Some(1.5));
    assert_eq!(ghost.get("choice_newlines").unwrap().as_float(), Some(1.5));
    assert_eq!(
        ghost.get("after_choice_newlines").unwrap().as_float(),
        Some(1.0)
    );
}

/// 部分的に書かれた `[ghost]`（明示値 `talk_interval_min=120`）は不変で、
/// 欠落キーのみ既定で補完される（明示値を上書きしない）。
#[test]
fn apply_shiori_defaults_preserves_explicit_ghost_values() {
    let mut config = PastaConfig::from_str("[ghost]\ntalk_interval_min = 120\n").unwrap();

    config.apply_shiori_defaults();

    let ghost = ghost_table(&config);
    // 明示値は不変
    assert_eq!(
        ghost.get("talk_interval_min").unwrap().as_integer(),
        Some(120)
    );
    // 欠落キーは既定で補完
    assert_eq!(
        ghost.get("talk_interval_max").unwrap().as_integer(),
        Some(300)
    );
    assert_eq!(ghost.get("hour_margin").unwrap().as_integer(), Some(30));
    assert_eq!(ghost.get("spot_newlines").unwrap().as_float(), Some(1.5));
    assert_eq!(ghost.get("choice_newlines").unwrap().as_float(), Some(1.5));
    assert_eq!(
        ghost.get("after_choice_newlines").unwrap().as_float(),
        Some(1.0)
    );
}

/// 補完は冪等: 二重適用しても結果が変わらない。
#[test]
fn apply_shiori_defaults_is_idempotent() {
    let mut once = PastaConfig::from_str("[ghost]\ntalk_interval_min = 120\n").unwrap();
    once.apply_shiori_defaults();

    let mut twice = PastaConfig::from_str("[ghost]\ntalk_interval_min = 120\n").unwrap();
    twice.apply_shiori_defaults();
    twice.apply_shiori_defaults();

    assert_eq!(ghost_table(&once), ghost_table(&twice));
}

/// `[package]`（エンジンプロファイル専用）は補完対象外であり、
/// 補完後も追加・削除・変更されない。
#[test]
fn apply_shiori_defaults_does_not_touch_package_section() {
    let mut config =
        PastaConfig::from_str("[package]\nname = \"demo\"\nversion = \"1.0\"\n").unwrap();
    let before = config.custom_fields.get("package").cloned();

    config.apply_shiori_defaults();

    let after = config.custom_fields.get("package").cloned();
    assert_eq!(
        before, after,
        "[package] section must be untouched by apply_shiori_defaults"
    );
}

/// `[actor]` セクションが存在しない補完時は、起動を妨げない軽量な警告
/// （warn レベルのログ）を1回発し、かつ補完処理は正常終了する
/// （起動継続・判別可能化）。
#[tracing_test::traced_test]
#[test]
fn apply_shiori_defaults_warns_when_actor_section_absent() {
    // `[actor]` を含まない最小構成（[ghost] のみ）。
    let mut config = PastaConfig::from_str("[ghost]\ntalk_interval_min = 120\n").unwrap();
    assert!(
        config.custom_fields.get("actor").is_none(),
        "precondition: actor section absent before apply"
    );

    config.apply_shiori_defaults();

    // actor 不在の警告が発火している（判別可能化）。
    // 注: `tracing-test` の `logs_contain` はスパン名（=テスト関数名）も
    // 走査するため、関数名に含まれない識別フレーズで照合する。
    assert!(
        logs_contain("No [actor] section is defined"),
        "actor-absence warning should be emitted when [actor] is missing"
    );
}

/// `[actor]` セクション（テーブル）が存在する場合は、actor 不在警告を
/// 発しない（誤検知しない）。補完処理は正常終了する。
#[tracing_test::traced_test]
#[test]
fn apply_shiori_defaults_does_not_warn_when_actor_section_present() {
    let mut config = PastaConfig::from_str("[actor]\nname = \"sakura\"\n").unwrap();

    config.apply_shiori_defaults();

    assert!(
        !logs_contain("No [actor] section is defined"),
        "no actor-absence warning should be emitted when [actor] is present"
    );
}

/// `[ghost]` を一切書かない設定を `parse`（`from_str`）するだけで、補完
/// チョークポイント（`apply_shiori_defaults`）が経路上で1回適用され、結果の
/// `custom_fields` に `ghost` セクションが実体化し既定値（180/300/30/1.5/1.5）が
/// 入る。
#[test]
fn parse_materializes_ghost_section_with_defaults() {
    // `[ghost]` を含まない最小構成（`[actor]` のみ）。
    let config = PastaConfig::from_str("[actor]\nname = \"sakura\"\n").unwrap();

    let ghost = ghost_table(&config);
    assert_eq!(
        ghost.get("talk_interval_min").unwrap().as_integer(),
        Some(180)
    );
    assert_eq!(
        ghost.get("talk_interval_max").unwrap().as_integer(),
        Some(300)
    );
    assert_eq!(ghost.get("hour_margin").unwrap().as_integer(), Some(30));
    assert_eq!(ghost.get("spot_newlines").unwrap().as_float(), Some(1.5));
    assert_eq!(ghost.get("choice_newlines").unwrap().as_float(), Some(1.5));
    assert_eq!(
        ghost.get("after_choice_newlines").unwrap().as_float(),
        Some(1.0)
    );
}

// ---------------------------------------------------------------------------
// [cue.alias]
// ---------------------------------------------------------------------------

#[test]
fn cue_alias_valid_table_loads_and_stays_in_custom_fields() {
    let config = PastaConfig::from_str(
        "[cue.alias]\n\"鳴らす\" = [\"play\"]\n\"止める\" = { tag = [\"stop\"], remain = true }\n",
    )
    .unwrap();
    let alias = config.custom_fields["cue"]["alias"].as_table().unwrap();
    assert_eq!(alias.len(), 2);
    assert!(PastaConfig::from_str("[cue]\n").is_ok());
    assert!(PastaConfig::from_str("[cue.alias]\n").is_ok());
}

#[test]
fn cue_alias_errors_stop_loading_with_table_name_and_line() {
    let cases = [
        (
            "\"鳴らす\" = 1",
            "鳴らす",
            "must be an array of strings or a table",
        ),
        ("\"鳴らす\" = [1]", "鳴らす", "must be an array of strings"),
        ("\"鳴らす\" = []", "鳴らす", "must not be empty"),
        ("\"鳴らす\" = { remain = true }", "鳴らす", "has no tag"),
        (
            "\"鳴らす\" = { tag = [\"a\"], remain = 1 }",
            "鳴らす",
            "true or false",
        ),
        ("select = [\"a\"]", "select", "reserved"),
        ("\"曲\" = [\"a\"]", "曲", "reserved"),
        ("\"鳴らす 名\" = [\"a\"]", "鳴らす 名", "cannot be written"),
    ];
    for (row, name, msg) in cases {
        let err = PastaConfig::from_str(&format!("[ghost]\n\n[cue.alias]\n{row}\n"))
            .expect_err(row)
            .to_string();
        assert!(err.contains(msg), "{row}: {err}");
        assert!(
            err.contains(&format!("[cue.alias] {name} (line 4)")),
            "{row}: {err}"
        );
    }
}

// ---------------------------------------------------------------------------
// [scene.alias]
// ---------------------------------------------------------------------------

/// テスト補助: 読み込みエラーの文言を取り出す。
fn scene_alias_err(toml: &str) -> String {
    PastaConfig::from_str(toml)
        .expect_err("invalid [scene.alias] must be a config error")
        .to_string()
}

/// `[scene]` が無ければ内蔵の既定表。`default()` と同じ表になる。
#[test]
fn scene_alias_absent_uses_builtin_default() {
    let config = PastaConfig::from_str("[actor]\nname = \"sakura\"\n").unwrap();
    assert_eq!(config.scene_aliases, SceneAliasTable::builtin_default());
    assert_eq!(config.scene_alias_source, SceneAliasSource::BuiltinDefault);

    let default = PastaConfig::default();
    assert_eq!(default.scene_aliases, config.scene_aliases);
    assert_eq!(default.scene_alias_source, config.scene_alias_source);
}

/// `[scene]` に `alias` が無いときも既定表。
#[test]
fn scene_section_without_alias_uses_builtin_default() {
    let config = PastaConfig::from_str("[scene]\nother = 1\n").unwrap();
    assert_eq!(config.scene_aliases, SceneAliasTable::builtin_default());
    assert_eq!(config.scene_alias_source, SceneAliasSource::BuiltinDefault);
}

/// `[scene.alias]` の見出しだけなら既定の表で、出どころは内蔵の既定。
#[test]
fn scene_alias_header_only_is_builtin_default() {
    let config = PastaConfig::from_str("[scene.alias]\n").unwrap();
    assert_eq!(config.scene_aliases, SceneAliasTable::builtin_default());
    assert_eq!(config.scene_alias_source, SceneAliasSource::BuiltinDefault);
}

/// 書いたキーだけ既定を置き換え、書かなかったキーの既定は残る。
#[test]
fn scene_alias_written_rows_overlay_default() {
    let config = PastaConfig::from_str(
        "[scene.alias]\nOnTalk = [\"会話\", \"雑談\"]\nOnBoot = [\"起動\"]\n",
    )
    .unwrap();
    assert_eq!(config.scene_alias_source, SceneAliasSource::PastaToml);
    assert_eq!(config.scene_aliases.resolve("会話"), Some("OnTalk"));
    assert_eq!(config.scene_aliases.resolve("雑談"), Some("OnTalk"));
    assert_eq!(config.scene_aliases.resolve("起動"), Some("OnBoot"));

    // OnBoot だけを書いても、書かなかった OnTalk の既定「会話」は残る。
    let only_boot = PastaConfig::from_str("[scene.alias]\nOnBoot = [\"起動\"]\n").unwrap();
    assert_eq!(only_boot.scene_alias_source, SceneAliasSource::PastaToml);
    assert_eq!(only_boot.scene_aliases.resolve("会話"), Some("OnTalk"));
    assert_eq!(only_boot.scene_aliases.resolve("起動"), Some("OnBoot"));
    assert_eq!(
        only_boot.scene_aliases.resolve("おすすめメニュー"),
        Some("sakura.recommendsites")
    );

    // 空の配列は、そのキーの既定を消すだけ。
    let no_talk = PastaConfig::from_str("[scene.alias]\nOnTalk = []\n").unwrap();
    assert_eq!(no_talk.scene_alias_source, SceneAliasSource::PastaToml);
    assert_eq!(no_talk.scene_aliases.resolve("会話"), None);
    assert_eq!(
        no_talk.scene_aliases.resolve("おすすめメニュー"),
        Some("sakura.recommendsites")
    );
}

/// 既定の別名とぶつかると読み込みエラー。相手（既定の OnTalk）・直し方・書いた行の行番号を含む。
#[test]
fn scene_alias_conflict_with_default_is_error_with_line() {
    let msg = scene_alias_err("[scene.alias]\nOnBoot = [\"起動\", \"会話\"]\n");
    assert!(msg.contains("default alias of 'OnTalk'"), "{msg}");
    assert!(msg.contains("OnTalk = []"), "{msg}");
    assert!(msg.contains("OnBoot = \"会話\" (line 2)"), "{msg}");
    assert!(!msg.contains("起動"), "{msg}");

    // 直し方どおり既定を消せば通る。
    let config =
        PastaConfig::from_str("[scene.alias]\nOnTalk = []\nOnBoot = [\"会話\"]\n").unwrap();
    assert_eq!(config.scene_aliases.resolve("会話"), Some("OnBoot"));
}

/// 置き換え先が既定の別名なら読み込みエラー。相手・直し方・書いた行の行番号を含む。
#[test]
fn scene_alias_target_is_default_alias_is_error_with_line() {
    let msg = scene_alias_err("[scene.alias]\nOnBoot = [\"起動\"]\n\"会話\" = [\"雑談\"]\n");
    assert!(msg.contains("default alias of 'OnTalk'"), "{msg}");
    assert!(msg.contains("OnTalk = []"), "{msg}");
    assert!(msg.contains("会話 = \"雑談\" (line 3)"), "{msg}");
}

/// 残った既定の置き換え先を別名に書くと、今の連鎖のエラーと行番号のまま。
#[test]
fn scene_alias_alias_equal_to_default_target_is_chain_with_line() {
    let msg = scene_alias_err("[scene.alias]\nOnBoot = [\"OnTalk\"]\n");
    assert!(msg.contains("chained"), "{msg}");
    assert!(msg.contains("line 2"), "{msg}");
}

/// 配列でない値は型不一致の読み込みエラー（toml の行・列つき）。
#[test]
fn scene_alias_non_array_value_is_error_with_line() {
    let msg = scene_alias_err("[actor]\nname = \"a\"\n\n[scene.alias]\nOnTalk = \"会話\"\n");
    assert!(msg.contains("line 5"), "{msg}");
}

/// 配列の中の文字列でない要素は読み込みエラー。
#[test]
fn scene_alias_non_string_element_is_error_with_line() {
    let msg = scene_alias_err("[scene.alias]\nOnTalk = [\"会話\", 1]\n");
    assert!(msg.contains("line 2"), "{msg}");
}

/// 空文字列の別名・キーは読み込みエラー。キー名と行番号を含む。
#[test]
fn scene_alias_empty_name_is_error() {
    let msg = scene_alias_err("[scene.alias]\nOnBoot = [\"起動\"]\nOnTalk = [\"\"]\n");
    assert!(msg.contains("empty name"), "{msg}");
    assert!(msg.contains("OnTalk"), "{msg}");
    assert!(msg.contains("line 3"), "{msg}");

    let msg = scene_alias_err("[scene.alias]\n\"\" = [\"x\"]\n");
    assert!(msg.contains("empty name"), "{msg}");
    assert!(msg.contains("line 2"), "{msg}");
}

/// 重複（配列間・配列内）は読み込みエラー。別名・両方の置き換え先・行番号を含む。
#[test]
fn scene_alias_duplicate_is_error() {
    let msg = scene_alias_err("[scene.alias]\nOnTalk = [\"会話\"]\nOnBoot = [\"会話\"]\n");
    assert!(msg.contains("more than once"), "{msg}");
    assert!(msg.contains("会話"), "{msg}");
    assert!(msg.contains("OnTalk"), "{msg}");
    assert!(msg.contains("OnBoot"), "{msg}");
    assert!(msg.contains("line 2"), "{msg}");
    assert!(msg.contains("line 3"), "{msg}");

    let msg = scene_alias_err("[scene.alias]\nOnTalk = [\n  \"会話\",\n  \"会話\",\n]\n");
    assert!(msg.contains("more than once"), "{msg}");
    assert!(msg.contains("会話"), "{msg}");
    assert!(msg.contains("line 3"), "{msg}");
    assert!(msg.contains("line 4"), "{msg}");
}

/// 連鎖（自己参照を含む）は読み込みエラー。連鎖した名前と行番号を含む。
#[test]
fn scene_alias_chain_is_error() {
    // 日本語のキーは toml の裸のキーにできないため引用符で書く。
    let msg = scene_alias_err("[scene.alias]\nOnTalk = [\"会話\"]\n\"会話\" = [\"雑談\"]\n");
    assert!(msg.contains("chained"), "{msg}");
    assert!(msg.contains("会話"), "{msg}");
    assert!(msg.contains("OnTalk"), "{msg}");
    assert!(msg.contains("line 2"), "{msg}");

    let msg = scene_alias_err("[scene.alias]\nOnTalk = [\"OnTalk\"]\n");
    assert!(msg.contains("chained"), "{msg}");
    assert!(msg.contains("OnTalk"), "{msg}");
    assert!(msg.contains("line 2"), "{msg}");
}

/// `[scene]` の `alias` 以外のキーは読まずに `custom_fields` に残り、
/// `[scene]` は書いたとおり出る（既定の表は補完しない）。
#[test]
fn scene_section_other_keys_are_preserved_in_custom_fields() {
    let config = PastaConfig::from_str("[scene]\nother = 1\n").unwrap();
    let scene = config
        .custom_fields
        .get("scene")
        .and_then(|v| v.as_table())
        .unwrap();
    assert_eq!(scene.get("other").and_then(|v| v.as_integer()), Some(1));
    assert!(
        scene.get("alias").is_none(),
        "builtin default must not be filled in"
    );

    let config = PastaConfig::from_str("[scene.alias]\nOnBoot = [\"起動\"]\n").unwrap();
    let scene = config
        .custom_fields
        .get("scene")
        .and_then(|v| v.as_table())
        .unwrap();
    let alias = scene.get("alias").and_then(|v| v.as_table()).unwrap();
    assert!(alias.contains_key("OnBoot"));
    assert!(!alias.contains_key("OnTalk"));
}

/// `alias` がテーブルでない・`scene` がテーブルでないと読み込みエラー（予約キー）。
#[test]
fn scene_alias_or_scene_not_table_is_error() {
    let msg = scene_alias_err("[scene]\nalias = \"x\"\n");
    assert!(msg.contains("line 2"), "{msg}");
    let msg = scene_alias_err("scene = 1\n");
    assert!(msg.contains("line 1"), "{msg}");
}

/// `[loader] ffi` は書かなければ `false`。`[loader]` が無くても、
/// ほかのキーだけを書いた `[loader]` でも同じ。
#[test]
fn loader_ffi_defaults_to_false() {
    assert!(!LoaderConfig::default().ffi);
    assert!(!PastaConfig::from_str("").unwrap().loader.ffi);
    assert!(
        !PastaConfig::from_str("[loader]\ndebug_mode = false\n")
            .unwrap()
            .loader
            .ffi
    );
}

/// `ffi = true` を読む。`@pasta_config` には載らない。
#[test]
fn loader_ffi_true_is_read_and_not_in_custom_fields() {
    let config = PastaConfig::from_str("[loader]\nffi = true\n").unwrap();
    assert!(config.loader.ffi);
    assert!(!config.custom_fields.contains_key("loader"));
}

/// 真偽値でない値は、ほかの `[loader]` のキーと同じく読み込みの失敗。
#[test]
fn loader_ffi_non_bool_is_error() {
    for toml in ["[loader]\nffi = \"yes\"\n", "[loader]\nffi = 1\n"] {
        let err = PastaConfig::from_str(toml)
            .expect_err("non-bool [loader] ffi must be a config error")
            .to_string();
        assert!(err.contains("ffi"), "error should name the key: {err}");
    }
}

// ---------------------------------------------------------------------------
// [scene] match
// ---------------------------------------------------------------------------

/// 書かない・`[scene]` が無い・見出しだけ・`alias` だけは前方一致。
#[test]
fn scene_match_unwritten_is_prefix() {
    for toml in [
        "[actor]\nname = \"sakura\"\n",
        "[scene]\n",
        "[scene]\nother = 1\n",
        "[scene.alias]\n",
        "[scene.alias]\nOnBoot = [\"起動\"]\n",
    ] {
        let config = PastaConfig::from_str(toml).unwrap();
        assert_eq!(config.scene_match_mode, SceneMatchMode::Prefix, "{toml:?}");
    }
    assert_eq!(
        PastaConfig::default().scene_match_mode,
        SceneMatchMode::Prefix
    );
}

#[test]
fn scene_match_reads_prefix_and_exact() {
    let prefix = PastaConfig::from_str("[scene]\nmatch = \"prefix\"\n").unwrap();
    assert_eq!(prefix.scene_match_mode, SceneMatchMode::Prefix);
    let exact = PastaConfig::from_str("[scene]\nmatch = \"exact\"\n").unwrap();
    assert_eq!(exact.scene_match_mode, SceneMatchMode::Exact);
}

/// 誤った値は読み込みのエラーで、共有の文言に行番号が付く。
#[test]
fn scene_match_invalid_value_is_error_with_line() {
    let msg = scene_alias_err("[actor]\nname = \"a\"\n[scene]\nmatch = \"Exact\"\n");
    let shared = SceneMatchError {
        found: "\"Exact\"".into(),
    };
    assert!(msg.contains(&shared.to_string()), "{msg}");
    assert!(msg.contains("; at [scene] match (line 4)"), "{msg}");

    let msg = scene_alias_err("[scene]\nmatch = 1\n");
    assert!(msg.contains("整数"), "{msg}");
    assert!(msg.contains("(line 2)"), "{msg}");
}

/// `alias` と同居しても別名表は変わらない。
#[test]
fn scene_match_with_alias_keeps_alias_table() {
    let alias_only = PastaConfig::from_str("[scene.alias]\nOnBoot = [\"起動\"]\n").unwrap();
    let both =
        PastaConfig::from_str("[scene]\nmatch = \"exact\"\n[scene.alias]\nOnBoot = [\"起動\"]\n")
            .unwrap();
    assert_eq!(both.scene_aliases, alias_only.scene_aliases);
    assert_eq!(both.scene_alias_source, alias_only.scene_alias_source);
}
