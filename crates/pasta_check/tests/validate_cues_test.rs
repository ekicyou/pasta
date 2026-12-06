//! ト書きの名前の注意と字面の引数の誤りのテスト

use std::collections::BTreeMap;

use pasta_check::validate::{
    ACT_METHODS, FileText, FindingKind, GhostInput, Report, Severity, TomlSource, validate_ghost,
};

const TOML: &str = "[loader]\npasta_patterns = [\"dic/**/*.pasta\"]\n";

fn report(toml: &str, body: &str) -> Report {
    let text = format!("＊場面\n  さくら：はい。\n{body}\n");
    let input = GhostInput {
        pasta_toml: TomlSource::Text { text: toml.into() },
        entries: vec!["dic/a.pasta".into()],
        dirs: vec![],
    };
    let files = BTreeMap::from([("dic/a.pasta".to_string(), FileText::Text { text })]);
    validate_ghost(&input, &files)
}

/// ト書きの報告だけを (行, 種類) で
fn cue_findings(toml: &str, body: &str) -> Vec<(u32, FindingKind)> {
    report(toml, body)
        .findings
        .into_iter()
        .filter(|f| {
            matches!(
                f.code,
                FindingKind::CueUnknownName | FindingKind::CueBadArgs
            )
        })
        .map(|f| (f.line.unwrap(), f.code))
        .collect()
}

#[test]
fn unknown_japanese_name_is_warning() {
    let r = report(TOML, "  ！揺れる\n  ！shake（1）");
    let found: Vec<_> = r
        .findings
        .iter()
        .filter(|f| f.code == FindingKind::CueUnknownName)
        .collect();
    assert_eq!(found.len(), 1, "{:?}", r.findings);
    let f = found[0];
    assert_eq!(f.severity, Severity::Warning);
    assert_eq!((f.line, f.column), (Some(3), Some(3)));
    assert!(f.message.contains("！揺れる"), "{}", f.message);
}

#[test]
fn ascii_known_and_alias_names_are_not_reported() {
    let toml = format!("{TOML}[cue.alias]\n\"揺れ\" = [\"shake\"]\n");
    let body =
        "  ！shake\n  ！emote＠普通（normal）\n  ！揺れ\n  ！効果音（a.wav）\n  ！select（10）";
    assert_eq!(cue_findings(&toml, body), vec![]);
}

#[test]
fn alias_table_error_suppresses_name_warning() {
    let toml = format!("{TOML}[cue.alias]\n\"揺れ\" = \"shake\"\n");
    let r = report(&toml, "  ！揺れ\n  ！知らない");
    assert!(
        r.findings
            .iter()
            .any(|f| f.code == FindingKind::ConfigCueAlias),
        "{:?}",
        r.findings
    );
    assert!(
        !r.findings
            .iter()
            .any(|f| f.code == FindingKind::CueUnknownName),
        "{:?}",
        r.findings
    );
}

#[test]
fn literal_args_breaking_the_rules_are_errors() {
    let body = [
        "  ！音量（曲、101）",
        "  ！音量",
        "  ！位置（1、2）",
        "  ！曲＠さくら（a.ogg）",
        "  ！位置＠さくら（1）",
        "  ！透明度＠さくら（濃い）",
        "  ！舞台（半分）",
        "  ！転換（500、急ぐ）",
        "  ！待つ（-1）",
        "  ！効果音",
    ]
    .join("\n");
    let found = cue_findings(TOML, &body);
    let expected: Vec<_> = (3..=12).map(|l| (l, FindingKind::CueBadArgs)).collect();
    assert_eq!(found, expected);
    let r = report(TOML, "  ！音量（曲、101）");
    let f = r
        .findings
        .iter()
        .find(|f| f.code == FindingKind::CueBadArgs)
        .unwrap();
    assert_eq!(f.severity, Severity::Error);
    assert!(f.message.contains("！音量"), "{}", f.message);
}

#[test]
fn literal_args_that_fit_are_not_reported() {
    let body = [
        "  ！音量（効果音、「50」）",
        "  ！待つ（1500）",
        "  ！転換（500、待つ）",
        "  ！位置＠さくら（「10」、20）",
        "  ！大きさ＠さくら",
        "  ！環境音",
        "  ！舞台（開く）",
    ]
    .join("\n");
    assert_eq!(cue_findings(TOML, &body), vec![]);
}

#[test]
fn args_with_variables_or_words_are_not_checked() {
    let body = "  ！音量（＄x、101）\n  ！透明度＠さくら（＠薄さ）\n  ！位置＠さくら（＄＊x）";
    assert_eq!(cue_findings(TOML, body), vec![]);
}

#[test]
fn calls_from_cues_are_not_undefined_calls() {
    assert!(ACT_METHODS.contains(&"cue"));
    let r = report(TOML, "  ！効果音（a.wav）\n  ！shake\n  ！揺れる");
    assert!(!r.stats.references_skipped(), "{:?}", r.findings);
    assert!(
        !r.findings
            .iter()
            .any(|f| f.code == FindingKind::CallTargetMissing),
        "{:?}",
        r.findings
    );
}
