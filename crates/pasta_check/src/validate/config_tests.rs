use super::*;

fn read(text: &str) -> GhostConfig {
    read_config(&TomlSource::Text { text: text.into() }).0
}

#[test]
fn reads_patterns_and_alias_table() {
    let c = read(
        "[loader]\npasta_patterns = [\"a/*.pasta\", \"b/*.pasta\"]\n[scene.alias]\nOnBoot = [\"起動\"]\n",
    );
    assert_eq!(c.pasta_patterns, vec!["a/*.pasta", "b/*.pasta"]);
    assert_eq!(c.aliases.resolve("起動"), Some("OnBoot"));
    // 書かなかったキーの既定は残る
    assert_eq!(c.aliases.resolve("会話"), Some("OnTalk"));
}

#[test]
fn save_defaults_collects_written_keys_including_errors() {
    let c = read("[save.default]\n\"好感度\" = 1\n\"フラグ\" = true\n\"1abc\" = 1\n");
    assert_eq!(
        c.save_defaults
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        vec!["1abc", "フラグ", "好感度"]
    );
    for text in ["", "[save]\ndefault = 1\n", "save = 1\n", "a = = 1\n"] {
        assert!(read(text).save_defaults.is_empty(), "{text}");
    }
}

#[test]
fn header_only_alias_table_equals_default() {
    let (c, findings) = read_config(&TomlSource::Text {
        text: "[scene.alias]\n".into(),
    });
    assert_eq!(c.aliases, SceneAliasTable::builtin_default());
    assert!(findings.is_empty(), "{findings:?}");
}

fn findings(text: &str) -> Vec<Finding> {
    read_config(&TomlSource::Text { text: text.into() }).1
}

#[test]
fn conflict_with_default_is_reported_on_written_line() {
    let f = findings("[scene.alias]\nOnBoot = [\"起動\",\n  \"会話\"]\n");
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0].code, FindingKind::ConfigSceneAlias);
    assert_eq!(f[0].line, Some(3));
    let m = &f[0].message;
    assert!(m.contains("「会話」") && m.contains("OnBoot"), "{m}");
    assert!(
        m.contains("既定の OnTalk") && m.contains("OnTalk = []"),
        "{m}"
    );
    // 既定を消せば通る
    assert!(findings("[scene.alias]\nOnBoot = [\"会話\"]\nOnTalk = []\n").is_empty());
}

#[test]
fn target_that_is_default_alias_is_reported() {
    let f = findings("[scene.alias]\n\"会話\" = [\"雑談\"]\n");
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0].code, FindingKind::ConfigSceneAlias);
    assert_eq!(f[0].line, Some(2));
    let m = &f[0].message;
    assert!(m.contains("「会話」") && m.contains("既定の OnTalk"), "{m}");
    assert!(m.contains("OnTalk = []"), "{m}");
}

#[test]
fn defaults_when_missing_or_not_written() {
    let d = GhostConfig::default();
    for c in [
        read_config(&TomlSource::Missing).0,
        read_config(&TomlSource::Unreadable { reason: "x".into() }).0,
        read(""),
        read("[loader]\ndebug_mode = false\n"),
    ] {
        assert_eq!(c.pasta_patterns, vec!["dic/**/*.pasta"]);
        assert_eq!(c.aliases, d.aliases);
    }
}

#[test]
fn errors_fall_back_to_defaults() {
    for text in [
        "a = = 1\n[loader]\npasta_patterns = [\"x/*.pasta\"]\n",
        "[loader]\npasta_patterns = [\"x/*.pasta\"]\ndebug_mode = 1\n",
        "[scene.alias]\nOnTalk = [\"会話\"]\nOnBoot = [\"会話\"]\n",
    ] {
        let c = read(text);
        assert_eq!(c.pasta_patterns, vec!["dic/**/*.pasta"], "{text}");
        assert_eq!(c.aliases, SceneAliasTable::builtin_default(), "{text}");
    }
    // 別名表だけが誤りなら、パターンは書いたとおり
    let c = read("[loader]\npasta_patterns = [\"x/*.pasta\"]\n[scene.alias]\nOnTalk = [\"\"]\n");
    assert_eq!(c.pasta_patterns, vec!["x/*.pasta"]);
    assert_eq!(c.aliases, SceneAliasTable::builtin_default());
}
