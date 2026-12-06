//! ト書きの行（`！select` 以外）を `act:cue(...)` の 1 行に生成するテスト。

use pasta_dsl::parse_str;
use pasta_lua::LuaTranspiler;

fn transpile(source: &str) -> String {
    let file = parse_str(source, "test.pasta").unwrap();
    let mut output = Vec::new();
    LuaTranspiler::default()
        .transpile(&file, &mut output)
        .unwrap();
    String::from_utf8(output).unwrap()
}

/// `＊テスト` の頭に置いた 1 行の生成を、前後の空白を除いて返す。
fn gen_cue_line(line: &str) -> String {
    let lua = transpile(&format!("＊テスト\n    {line}\n"));
    let found: Vec<&str> = lua
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("act:cue(") || l.starts_with("act:choice_timeout("))
        .collect();
    assert_eq!(found.len(), 1, "{line}: {lua}");
    found[0].to_string()
}

#[test]
fn cue_lines_follow_the_design_table() {
    for (line, expected) in [
        (
            "！効果音（雷）",
            r#"act:cue("効果音", nil, { n = 1, "雷" })"#,
        ),
        (
            "！bind（閉じる、赤、1）",
            r#"act:cue("bind", nil, { n = 3, "閉じる", "赤", 1 })"#,
        ),
        ("！合図", r#"act:cue("合図", nil, { n = 0 })"#),
        (
            "！位置＠さくら（１２００、８００）",
            r#"act:cue("位置", "さくら", { n = 2, 1200, 800 })"#,
        ),
        (
            "！揺れ＠さくら:強",
            r#"act:cue("揺れ", "さくら:強", { n = 0 })"#,
        ),
        (
            "！位置＠＄０（＄１、１００）",
            r#"act:cue("位置", args[1], { n = 2, args[2], 100 }, { [0] = "args[1]", [1] = "args[2]" })"#,
        ),
        (
            "！曲（＄＊今の曲）",
            r#"act:cue("曲", nil, { n = 1, save.今の曲 }, { [1] = "save.今の曲" })"#,
        ),
        (
            "！合図（＠名前）",
            r#"act:cue("合図", nil, { n = 1, { cue_word = "名前" } }, { [1] = false })"#,
        ),
        (
            "！透明度＠うにゅう（＠薄さ）",
            r#"act:cue("透明度", "うにゅう", { n = 1, { cue_word = "薄さ" } }, { [1] = false })"#,
        ),
        ("！select（１０）", "act:choice_timeout(10)"),
        ("！select", "act:choice_timeout(nil)"),
    ] {
        assert_eq!(gen_cue_line(line), expected, "{line}");
    }
}

#[test]
fn cue_args_cover_strings_local_vars_and_numbers() {
    for (line, expected) in [
        (
            "！効果音（「se_bell.wav」）",
            r#"act:cue("効果音", nil, { n = 1, "se_bell.wav" })"#,
        ),
        (
            "！曲（＄今の曲）",
            r#"act:cue("曲", nil, { n = 1, var.今の曲 }, { [1] = "var.今の曲" })"#,
        ),
        (
            "！待つ（-0.0、２．５、10.0、-3）",
            r#"act:cue("待つ", nil, { n = 4, 0, 2.5, 10, -3 })"#,
        ),
        (
            "！位置＠＄＊相手（1）",
            r#"act:cue("位置", save.相手, { n = 1, 1 }, { [0] = "save.相手" })"#,
        ),
    ] {
        assert_eq!(gen_cue_line(line), expected, "{line}");
    }
}

#[test]
fn global_head_and_local_scene_generate_the_same_cue_line() {
    let lua = transpile("＊テスト\n    ！効果音（雷）\n  ・続き\n    ！効果音（雷）\n");
    let lines: Vec<&str> = lua
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("act:cue("))
        .collect();
    assert_eq!(
        lines,
        [
            r#"act:cue("効果音", nil, { n = 1, "雷" })"#,
            r#"act:cue("効果音", nil, { n = 1, "雷" })"#,
        ],
        "{lua}"
    );
    assert!(lua.contains("続き"), "{lua}");
}

#[test]
fn cue_line_takes_no_line_head_marker() {
    let lua = transpile("＊テスト\n    さくら：はい\n    ！効果音（雷）\n");
    let lines: Vec<&str> = lua.lines().map(str::trim).collect();
    let cue = lines
        .iter()
        .position(|l| l.starts_with("act:cue("))
        .expect(&lua);
    assert_ne!(lines[cue - 1], "act:line()", "{lua}");
}
