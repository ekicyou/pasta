use super::*;

fn is_name(name: &str) -> bool {
    !name.contains(['（', '）', ' ', '、'])
}

fn strs(items: &[&str]) -> Vec<WrittenValue> {
    items
        .iter()
        .map(|s| WrittenValue::Str(s.to_string()))
        .collect()
}

fn read(rows: Vec<(&str, WrittenCueAlias)>) -> Result<CueAliasTable, CueAliasError> {
    CueAliasTable::from_written(rows, is_name)
}

fn one(name: &str, row: WrittenCueAlias) -> Result<CueAliasTable, CueAliasError> {
    read(vec![(name, row)])
}

#[test]
fn test_error_at_line() {
    let e = CueAliasError::Reserved { name: "a".into() };
    assert_eq!(e.name(), "a");
    assert_eq!(
        e.at_line(3),
        "cue alias: 'a' is a reserved name; at [cue.alias] a (line 3)"
    );
    assert_eq!(CueAliasError::EmptyName.name(), "");
}

#[test]
fn test_array_form_is_momentary() {
    let t = one("着せ替え", WrittenCueAlias::Array(strs(&["bind"]))).unwrap();
    assert_eq!(
        t.get("着せ替え"),
        Some(&CueAlias {
            tag: vec!["bind".into()],
            remain: false
        })
    );
    assert!(t.contains("着せ替え"));
}

#[test]
fn test_table_form_with_and_without_remain() {
    let t = read(vec![
        (
            "色調",
            WrittenCueAlias::Table {
                tag: Some(WrittenValue::Array(strs(&["play", "tone"]))),
                remain: Some(WrittenValue::Bool(true)),
            },
        ),
        (
            "揺れ",
            WrittenCueAlias::Table {
                tag: Some(WrittenValue::Array(strs(&["shake"]))),
                remain: None,
            },
        ),
        (
            "明暗",
            WrittenCueAlias::Table {
                tag: Some(WrittenValue::Array(strs(&["dim"]))),
                remain: Some(WrittenValue::Bool(false)),
            },
        ),
    ])
    .unwrap();
    assert_eq!(
        t.get("色調"),
        Some(&CueAlias {
            tag: vec!["play".into(), "tone".into()],
            remain: true
        })
    );
    assert!(!t.get("揺れ").unwrap().remain);
    assert!(!t.get("明暗").unwrap().remain);
}

#[test]
fn test_no_default_rows() {
    let t = read(vec![]).unwrap();
    assert_eq!(t, CueAliasTable::empty());
    for c in &KNOWN_CUES {
        assert!(!t.contains(c.name), "{}", c.name);
    }
    let t = one("着せ替え", WrittenCueAlias::Array(strs(&["bind"]))).unwrap();
    assert!(!t.contains("曲"));
    assert!(t.get("bind").is_none());
}

#[test]
fn test_shape_errors_and_messages() {
    let cases: Vec<(&str, WrittenCueAlias, CueAliasError, &str)> = vec![
        (
            "a",
            WrittenCueAlias::Other("string"),
            CueAliasError::NotArrayOrTable {
                name: "a".into(),
                found: "string",
            },
            "cue alias: 'a' must be an array of strings or a table with tag and remain (got string)",
        ),
        (
            "a",
            WrittenCueAlias::Array(vec![WrittenValue::Bool(true)]),
            CueAliasError::TagNotStringArray { name: "a".into() },
            "cue alias: tag of 'a' must be an array of strings",
        ),
        (
            "a",
            WrittenCueAlias::Table {
                tag: Some(WrittenValue::Str("bind".into())),
                remain: None,
            },
            CueAliasError::TagNotStringArray { name: "a".into() },
            "cue alias: tag of 'a' must be an array of strings",
        ),
        (
            "a",
            WrittenCueAlias::Table {
                tag: Some(WrittenValue::Array(vec![WrittenValue::Array(vec![])])),
                remain: None,
            },
            CueAliasError::TagNotStringArray { name: "a".into() },
            "cue alias: tag of 'a' must be an array of strings",
        ),
        (
            "a",
            WrittenCueAlias::Array(vec![]),
            CueAliasError::EmptyTag { name: "a".into() },
            "cue alias: tag of 'a' must not be empty",
        ),
        (
            "a",
            WrittenCueAlias::Array(strs(&["play", ""])),
            CueAliasError::EmptyHead { name: "a".into() },
            "cue alias: tag of 'a' must not contain an empty string",
        ),
        (
            "",
            WrittenCueAlias::Array(strs(&["bind"])),
            CueAliasError::EmptyName,
            "cue alias: empty name is not allowed",
        ),
        (
            "a",
            WrittenCueAlias::Table {
                tag: Some(WrittenValue::Array(strs(&["bind"]))),
                remain: Some(WrittenValue::Str("true".into())),
            },
            CueAliasError::RemainNotBool { name: "a".into() },
            "cue alias: remain of 'a' must be true or false",
        ),
        (
            "a",
            WrittenCueAlias::Table {
                tag: None,
                remain: Some(WrittenValue::Bool(true)),
            },
            CueAliasError::MissingTag { name: "a".into() },
            "cue alias: table of 'a' has no tag",
        ),
        (
            "a（b）",
            WrittenCueAlias::Array(strs(&["bind"])),
            CueAliasError::BadName {
                name: "a（b）".into(),
            },
            "cue alias: 'a（b）' cannot be written as a cue name",
        ),
    ];
    for (name, row, expected, msg) in cases {
        let e = one(name, row).unwrap_err();
        assert_eq!(e, expected);
        assert_eq!(e.to_string(), msg);
    }
}

#[test]
fn test_reserved_names() {
    let mut names: Vec<&str> = KNOWN_CUES.iter().map(|c| c.name).collect();
    names.extend([
        "select", "＄x", "＄", "優先", "priority", "重み", "weight", "順番", "index",
    ]);
    for name in names {
        let e = one(name, WrittenCueAlias::Array(strs(&["bind"]))).unwrap_err();
        assert_eq!(e, CueAliasError::Reserved { name: name.into() });
        assert_eq!(
            e.to_string(),
            format!("cue alias: '{name}' is a reserved name")
        );
    }
    // 予約に似ているだけの名前は通る
    for name in ["Select", "selects", "x＄", "曲2"] {
        assert!(
            one(name, WrittenCueAlias::Array(strs(&["bind"]))).is_ok(),
            "{name}"
        );
    }
}

#[test]
fn test_first_bad_row_stops_reading() {
    let e = read(vec![
        ("良い", WrittenCueAlias::Array(strs(&["bind"]))),
        ("悪い", WrittenCueAlias::Other("integer")),
    ])
    .unwrap_err();
    assert!(matches!(e, CueAliasError::NotArrayOrTable { ref name, .. } if name == "悪い"));
}

fn known(name: &str) -> &'static KnownCue {
    KNOWN_CUES.iter().find(|c| c.name == name).unwrap()
}

fn s(v: &str) -> LiteralArg {
    LiteralArg::Str(v.into())
}

fn n(v: f64) -> LiteralArg {
    LiteralArg::Num(v)
}

fn ok(name: &str, has_target: bool, args: &[LiteralArg]) {
    assert_eq!(
        check_literal(known(name), has_target, args),
        None,
        "{name} {args:?}"
    );
}

fn bad(name: &str, has_target: bool, args: &[LiteralArg]) -> CueArgError {
    check_literal(known(name), has_target, args)
        .unwrap_or_else(|| panic!("{name} {args:?} should be an error"))
}

#[test]
fn test_known_cues_table() {
    let rows: Vec<(&str, bool, TargetRule)> = KNOWN_CUES
        .iter()
        .map(|c| (c.name, c.remain, c.target))
        .collect();
    use TargetRule::{Actor, None as No};
    assert_eq!(
        rows,
        vec![
            ("曲", true, No),
            ("環境音", true, No),
            ("効果音", false, No),
            ("音量", true, No),
            ("待つ", false, No),
            ("クリック待ち", false, No),
            ("位置", true, Actor),
            ("重ね順", true, Actor),
            ("大きさ", true, Actor),
            ("透明度", true, Actor),
            ("舞台", true, No),
            ("転換", false, No),
        ]
    );
}

#[test]
fn test_target_rules() {
    assert_eq!(
        bad("曲", true, &[s("bgm")]),
        CueArgError::TargetNotAllowed { name: "曲" }
    );
    assert_eq!(
        bad("位置", false, &[n(1.0), n(2.0)]),
        CueArgError::TargetRequired { name: "位置" }
    );
    ok("位置", true, &[n(1.0), n(2.0)]);
}

#[test]
fn test_sound_names() {
    ok("曲", false, &[]);
    ok("曲", false, &[s("bgm/main.ogg")]);
    assert_eq!(
        bad("曲", false, &[s("a"), s("b")]),
        CueArgError::Count {
            name: "曲", got: 2
        }
    );
    ok("環境音", false, &[]);
    ok("環境音", false, &[s("a"), s("b"), s("c")]);
    ok("効果音", false, &[s("se.wav")]);
    assert!(matches!(
        bad("効果音", false, &[]),
        CueArgError::Count { got: 0, .. }
    ));
    assert!(matches!(
        bad("効果音", false, &[s("a"), s("b")]),
        CueArgError::Count { got: 2, .. }
    ));
}

#[test]
fn test_volume() {
    ok("音量", false, &[s("曲"), n(0.0)]);
    ok("音量", false, &[s("効果音"), s("100")]);
    ok("音量", false, &[s("声"), n(50.5)]);
    // 引数なしは区分が無いので誤り
    assert_eq!(
        bad("音量", false, &[]),
        CueArgError::Count {
            name: "音量",
            got: 0
        }
    );
    assert!(matches!(
        bad("音量", false, &[s("曲")]),
        CueArgError::Count { got: 1, .. }
    ));
    let e = bad("音量", false, &[s("ボイス"), n(10.0)]);
    assert!(
        matches!(e, CueArgError::NotChoice { index: 1, .. }),
        "{e:?}"
    );
    assert_eq!(
        e.to_string(),
        "cue '音量': argument 1 must be one of [\"曲\", \"効果音\", \"声\"] (got 'ボイス')"
    );
    assert!(matches!(
        bad("音量", false, &[s("曲"), n(100.5)]),
        CueArgError::OutOfRange { index: 2, .. }
    ));
    assert!(matches!(
        bad("音量", false, &[s("曲"), n(-1.0)]),
        CueArgError::OutOfRange { index: 2, .. }
    ));
    let e = bad("音量", false, &[s("曲"), s("大")]);
    assert_eq!(
        e.to_string(),
        "cue '音量': argument 2 must be a number (got '大')"
    );
}

#[test]
fn test_millis() {
    for name in ["待つ", "クリック待ち"] {
        ok(name, false, &[n(0.0)]);
        ok(name, false, &[s("1500")]);
        if name == "待つ" {
            assert!(matches!(
                bad(name, false, &[]),
                CueArgError::Count { got: 0, .. }
            ));
        } else {
            ok(name, false, &[]);
        }
        assert!(matches!(
            bad(name, false, &[n(1.0), n(2.0)]),
            CueArgError::Count { got: 2, .. }
        ));
        assert!(matches!(
            bad(name, false, &[n(-1.0)]),
            CueArgError::OutOfRange { index: 1, .. }
        ));
        assert!(matches!(
            bad(name, false, &[s("１０００")]),
            CueArgError::NotNumber { index: 1, .. }
        ));
    }
}

#[test]
fn test_actor_numbers() {
    ok("位置", true, &[]);
    ok("位置", true, &[n(-10.0), s("20")]);
    assert!(matches!(
        bad("位置", true, &[n(1.0)]),
        CueArgError::Count { got: 1, .. }
    ));
    assert!(matches!(
        bad("位置", true, &[n(1.0), s("x")]),
        CueArgError::NotNumber { index: 2, .. }
    ));
    ok("重ね順", true, &[]);
    ok("重ね順", true, &[n(-3.0)]);
    assert!(matches!(
        bad("重ね順", true, &[n(1.0), n(2.0)]),
        CueArgError::Count { got: 2, .. }
    ));
    ok("大きさ", true, &[]);
    ok("大きさ", true, &[n(0.0)]);
    ok("大きさ", true, &[s("250")]);
    assert!(matches!(
        bad("大きさ", true, &[n(-0.5)]),
        CueArgError::OutOfRange { .. }
    ));
    ok("透明度", true, &[n(0.0)]);
    ok("透明度", true, &[n(100.0)]);
    assert!(matches!(
        bad("透明度", true, &[n(101.0)]),
        CueArgError::OutOfRange { .. }
    ));
}

#[test]
fn test_stage_and_transition() {
    ok("舞台", false, &[]);
    ok("舞台", false, &[s("開く")]);
    ok("舞台", false, &[s("閉じる")]);
    assert!(matches!(
        bad("舞台", false, &[s("開ける")]),
        CueArgError::NotChoice { index: 1, .. }
    ));
    assert!(matches!(
        bad("舞台", false, &[s("開く"), s("閉じる")]),
        CueArgError::Count { got: 2, .. }
    ));
    ok("転換", false, &[n(500.0)]);
    ok("転換", false, &[n(500.0), s("待つ")]);
    assert!(matches!(
        bad("転換", false, &[]),
        CueArgError::Count { got: 0, .. }
    ));
    assert!(matches!(
        bad("転換", false, &[n(500.0), s("待たない")]),
        CueArgError::NotChoice { index: 2, .. }
    ));
    assert!(matches!(
        bad("転換", false, &[s("待つ")]),
        CueArgError::NotNumber { index: 1, .. }
    ));
}

#[test]
fn test_number_notation() {
    for (text, expected) in [
        ("10", Some(10.0)),
        ("-2.5", Some(-2.5)),
        ("+3", Some(3.0)),
        (".5", Some(0.5)),
        ("5.", Some(5.0)),
        ("1e3", Some(1000.0)),
        ("1e400", Some(f64::INFINITY)),
        ("0x10", Some(16.0)),
        ("-0X1f", Some(-31.0)),
        ("0x1p4", Some(16.0)),
        ("0xA.8P0", Some(10.5)),
        ("0x1P-1", Some(0.5)),
        ("0x.8", Some(0.5)),
        ("0x10000000000000000", Some(18446744073709551616.0)),
        ("0b101", Some(5.0)),
        (" 7 ", Some(7.0)),
        ("\x0B7", Some(7.0)),
        ("inf", Some(f64::INFINITY)),
        ("-Infinity", Some(f64::NEG_INFINITY)),
        ("１０", None),
        ("", None),
        ("abc", None),
        ("1e", None),
        ("0x", None),
        ("0x.", None),
        ("0x1p", None),
        ("0x1p2.5", None),
        ("0b102", None),
        ("0b1.1", None),
        ("0o7", None),
        ("1p2", None),
        ("infinit", None),
        ("nan(1)", None),
        ("- 5", None),
        ("-+5", None),
    ] {
        assert_eq!(lua_number(text), expected, "{text:?}");
    }
    for text in ["nan", "-NaN", " nan "] {
        assert!(lua_number(text).is_some_and(f64::is_nan), "{text:?}");
    }
}
