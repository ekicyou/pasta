//! 検査の規則のテスト

use std::collections::BTreeMap;

use pasta_check::validate::{
    FileText, FindingKind, GhostInput, Severity, TomlSource, module_name_of,
    select_dictionary_files, syntax_finding, validate_ghost,
};

const TOML: &str = "[loader]\npasta_patterns = [\"dic/**/*.pasta\", \"*.pasta\"]\n";

/// モジュール名の重なりの問題だけを (パス, 種類, 理由) で返す
fn module_findings(entries: &[&str]) -> Vec<(String, FindingKind, String)> {
    let input = GhostInput {
        pasta_toml: TomlSource::Text { text: TOML.into() },
        entries: entries.iter().map(|s| s.to_string()).collect(),
        dirs: vec![],
    };
    let files: BTreeMap<_, _> = select_dictionary_files(&input)
        .into_iter()
        .enumerate()
        .map(|(i, p)| {
            let text = format!("＊場面{i}\n  さくら：こんにちは。\n");
            (p, FileText::Text { text })
        })
        .collect();
    validate_ghost(&input, &files)
        .findings
        .into_iter()
        .filter(|f| {
            matches!(
                f.code,
                FindingKind::ModulePastaCollision
                    | FindingKind::ModuleLuaCollision
                    | FindingKind::ModuleLuaShadowed
            )
        })
        .map(|f| (f.path, f.code, f.message))
        .collect()
}

#[test]
fn module_name_follows_pasta_dll_rule() {
    assert_eq!(module_name_of("dic/a-b.pasta"), "pasta.scene.a_b");
    assert_eq!(module_name_of("dic/a.b.pasta"), "pasta.scene.a_b");
    assert_eq!(module_name_of("dic/a_b.pasta"), "pasta.scene.a_b");
    assert_eq!(
        module_name_of("dic/dialog/npc/shop-keeper.lua"),
        "pasta.scene.dialog.npc.shop_keeper"
    );
    // 先頭の成分がちょうど dic のときだけ外す
    assert_eq!(module_name_of("talk.pasta"), "pasta.scene.talk");
    assert_eq!(module_name_of("dicx/a.pasta"), "pasta.scene.dicx.a");
    assert_eq!(module_name_of("Dic/a.pasta"), "pasta.scene.Dic.a");
    assert_eq!(module_name_of("x/dic/a.pasta"), "pasta.scene.x.dic.a");
}

#[test]
fn pasta_spellings_collide_three_errors() {
    let found = module_findings(&["dic/a-b.pasta", "dic/a.b.pasta", "dic/a_b.pasta"]);
    assert_eq!(found.len(), 3, "{found:?}");
    for (path, code, message) in &found {
        assert_eq!(*code, FindingKind::ModulePastaCollision);
        assert_eq!(code.severity(), Severity::Error);
        assert!(message.contains("pasta.scene.a_b"), "{message}");
        // 自分以外の全ファイルを示す
        for other in ["dic/a-b.pasta", "dic/a.b.pasta", "dic/a_b.pasta"] {
            assert_eq!(
                message.contains(&format!("ghost/master/{other}")),
                other != path,
                "{path}: {message}"
            );
        }
    }
}

#[test]
fn lua_same_as_pasta_is_warning_on_lua() {
    let found = module_findings(&["dic/talk.pasta", "dic/talk.lua"]);
    assert_eq!(found.len(), 1, "{found:?}");
    let (path, code, message) = &found[0];
    assert_eq!(path, "dic/talk.lua");
    assert_eq!(*code, FindingKind::ModuleLuaShadowed);
    assert_eq!(code.severity(), Severity::Warning);
    assert!(message.contains("ghost/master/dic/talk.pasta"), "{message}");
    assert!(message.contains("pasta.scene.talk"), "{message}");
}

#[test]
fn lua_with_lua_collide_errors() {
    let found = module_findings(&["dic/main.pasta", "dic/x-y.lua", "dic/x.y.lua"]);
    let codes: Vec<_> = found.iter().map(|(p, c, _)| (p.as_str(), *c)).collect();
    assert_eq!(
        codes,
        vec![
            ("dic/x-y.lua", FindingKind::ModuleLuaCollision),
            ("dic/x.y.lua", FindingKind::ModuleLuaCollision),
        ]
    );
    assert!(found[0].2.contains("ghost/master/dic/x.y.lua"));
    assert!(found[1].2.contains("ghost/master/dic/x-y.lua"));
}

/// dic/ の外の a.pasta と dic/a.pasta は同じ名前。階層が違えば別の名前
#[test]
fn outside_dic_and_hierarchy() {
    let found = module_findings(&["a.pasta", "dic/a.pasta"]);
    let paths: Vec<_> = found.iter().map(|(p, c, _)| (p.as_str(), *c)).collect();
    assert_eq!(
        paths,
        vec![
            ("a.pasta", FindingKind::ModulePastaCollision),
            ("dic/a.pasta", FindingKind::ModulePastaCollision),
        ]
    );

    // dic/x/a.pasta（x.a）と dic/x-a.pasta（x_a）は別、dic/x/a.pasta と dic/x.a.pasta（x_a）も別
    assert!(module_findings(&["dic/x/a.pasta", "dic/x-a.pasta", "dic/y.pasta"]).is_empty());
}

/// pasta.dll が見るパスから作る: 実物 Dic/a.pasta はパターンの綴りで dic/a.pasta → pasta.scene.a
#[test]
fn module_name_uses_pasta_dll_path() {
    let found = module_findings(&["Dic/a.pasta", "Dic/a.lua"]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "Dic/a.lua");
    assert!(found[0].2.contains("pasta.scene.a "), "{}", found[0].2);
    assert!(
        found[0].2.contains("ghost/master/Dic/a.pasta"),
        "{}",
        found[0].2
    );
}

/// 大文字と小文字だけ違う名前も重なりとして比べる。報告には各ファイルの実際のモジュール名を使う
#[test]
fn case_only_difference_collides() {
    let found = module_findings(&["dic/A-b.pasta", "dic/a_b.pasta"]);
    let codes: Vec<_> = found.iter().map(|(p, c, _)| (p.as_str(), *c)).collect();
    assert_eq!(
        codes,
        vec![
            ("dic/A-b.pasta", FindingKind::ModulePastaCollision),
            ("dic/a_b.pasta", FindingKind::ModulePastaCollision),
        ]
    );
    assert!(found[0].2.contains("pasta.scene.A_b "), "{}", found[0].2);
    assert!(found[0].2.contains("ghost/master/dic/a_b.pasta"));
    assert!(found[1].2.contains("pasta.scene.a_b "), "{}", found[1].2);
    assert!(found[1].2.contains("ghost/master/dic/A-b.pasta"));

    let found = module_findings(&["dic/main.pasta", "dic/X-y.lua", "dic/x_y.lua"]);
    let codes: Vec<_> = found.iter().map(|(p, c, _)| (p.as_str(), *c)).collect();
    assert_eq!(
        codes,
        vec![
            ("dic/X-y.lua", FindingKind::ModuleLuaCollision),
            ("dic/x_y.lua", FindingKind::ModuleLuaCollision),
        ]
    );
    assert!(found[0].2.contains("pasta.scene.X_y "), "{}", found[0].2);
    assert!(found[0].2.contains("ghost/master/dic/x_y.lua"));
    assert!(found[1].2.contains("pasta.scene.x_y "), "{}", found[1].2);
    assert!(found[1].2.contains("ghost/master/dic/X-y.lua"));
}

/// 隠す判定も畳んだ名前で引く
#[test]
fn case_only_difference_shadows_lua() {
    let found = module_findings(&["dic/Talk.pasta", "dic/talk.lua"]);
    assert_eq!(found.len(), 1, "{found:?}");
    let (path, code, message) = &found[0];
    assert_eq!(path, "dic/talk.lua");
    assert_eq!(*code, FindingKind::ModuleLuaShadowed);
    assert_eq!(code.severity(), Severity::Warning);
    assert!(message.contains("pasta.scene.talk "), "{message}");
    assert!(message.contains("ghost/master/dic/Talk.pasta"), "{message}");
}

/// 構文・読めないファイルの問題だけを返す
fn syntax_findings(files: Vec<(&str, FileText)>) -> Vec<pasta_check::validate::Finding> {
    let input = GhostInput {
        pasta_toml: TomlSource::Text { text: TOML.into() },
        entries: files.iter().map(|(p, _)| p.to_string()).collect(),
        dirs: vec![],
    };
    let files: BTreeMap<_, _> = files.into_iter().map(|(p, t)| (p.to_string(), t)).collect();
    validate_ghost(&input, &files)
        .findings
        .into_iter()
        .filter(|f| {
            matches!(
                f.code,
                FindingKind::Syntax | FindingKind::FileNotUtf8 | FindingKind::FileUnreadable
            )
        })
        .collect()
}

#[test]
fn syntax_errors_in_two_files_both_reported_at_parser_position() {
    let bad_a = "＊挨拶\n  さくら：こんにちは。\n  {{{{壊れた}}}}\n";
    let bad_b = "＊会話\n  さくら：やあ。\n＊\n  ＠＠＠\n";
    let good = "＊場面\n  さくら：こんにちは。\n";
    let found = syntax_findings(vec![
        ("dic/a.pasta", FileText::Text { text: bad_a.into() }),
        ("dic/b.pasta", FileText::Text { text: bad_b.into() }),
        ("dic/c.pasta", FileText::Text { text: good.into() }),
    ]);
    assert_eq!(found.len(), 2, "{found:?}");
    for (f, (path, src)) in found
        .iter()
        .zip([("dic/a.pasta", bad_a), ("dic/b.pasta", bad_b)])
    {
        let Err(pasta_dsl::ParseError::SyntaxError {
            line,
            column,
            message,
            ..
        }) = pasta_dsl::parse_str(src, path)
        else {
            panic!("{path} は構文エラーになるはず");
        };
        assert_eq!(f.code, FindingKind::Syntax);
        assert_eq!(f.severity, Severity::Error);
        assert_eq!(f.path, path);
        assert_eq!(f.line, Some(line as u32));
        assert_eq!(f.column, Some(column as u32));
        // 解析器の文言の位置と枠を外し、末尾の `= …` の説明だけを「構文エラー: 」の後ろに付ける
        let (_, short) = message
            .rsplit_once("\n  = ")
            .expect("pest の説明の行がある");
        assert_eq!(f.message, format!("構文エラー: {short}"));
        assert!(!f.message.contains('\n'), "{}", f.message);
        assert!(!f.message.contains("Parse error in"), "{}", f.message);
    }
}

/// 構文エラーは pest の短い説明だけの 1 行（例: `構文エラー: expected action_line`）
#[test]
fn syntax_error_is_one_line_with_short_pest_description() {
    let found = syntax_findings(vec![(
        "dic/b-x.pasta",
        FileText::Text {
            text: "＊会話\n  ＠＠＠\n".into(),
        },
    )]);
    let lines: Vec<String> = found.iter().map(|f| f.line_text()).collect();
    assert_eq!(
        lines,
        vec!["ghost/master/dic/b-x.pasta:2:4: 誤り: 構文エラー: expected id".to_string()]
    );
}

/// 公開の syntax_finding は、ゴースト全体の検査の syntax の報告と同じ 1 件を作る
#[test]
fn public_syntax_finding_matches_validate_ghost() {
    let src = "＊会話\n  ＠＠＠\n";
    let found = syntax_findings(vec![("dic/b-x.pasta", FileText::Text { text: src.into() })]);
    let e = pasta_dsl::parse_str(src, "dic/b-x.pasta").expect_err("構文エラーになるはず");
    let f = syntax_finding("dic/b-x.pasta", e);
    assert_eq!(found.len(), 1);
    assert_eq!(
        (f.code, f.line, f.column, &f.message),
        (
            found[0].code,
            found[0].line,
            found[0].column,
            &found[0].message
        )
    );
}

#[test]
fn not_utf8_and_unreadable_are_errors_and_others_continue() {
    let found = syntax_findings(vec![
        ("dic/a.pasta", FileText::NotUtf8),
        (
            "dic/b.pasta",
            FileText::Unreadable {
                reason: "アクセスが拒否されました".into(),
            },
        ),
        (
            "dic/c.pasta",
            FileText::Text {
                text: "＊会話\n  {{{{壊れた}}}}\n".into(),
            },
        ),
    ]);
    let got: Vec<_> = found
        .iter()
        .map(|f| (f.path.as_str(), f.code, f.severity, f.message.as_str()))
        .collect();
    assert_eq!(got.len(), 3, "{got:?}");
    assert_eq!(
        got[0],
        (
            "dic/a.pasta",
            FindingKind::FileNotUtf8,
            Severity::Error,
            "UTF-8 として読めません"
        )
    );
    assert_eq!(
        got[1],
        (
            "dic/b.pasta",
            FindingKind::FileUnreadable,
            Severity::Error,
            "ファイルを読めません: アクセスが拒否されました"
        )
    );
    assert_eq!((got[2].0, got[2].1), ("dic/c.pasta", FindingKind::Syntax));
    assert!(found[0].line.is_none() && found[1].line.is_none());
}

/// 1 つの辞書ファイルを検査し、トランスパイルの 3 つの問題だけを (種類, 行, 列, 理由) で返す。
/// あわせて pasta_lua のトランスパイルの成否と食い違わないことを確かめる
fn transpile_findings(text: &str) -> Vec<(FindingKind, Option<u32>, Option<u32>, String)> {
    let path = "dic/a.pasta";
    let input = GhostInput {
        pasta_toml: TomlSource::Text { text: TOML.into() },
        entries: vec![path.into()],
        dirs: vec![],
    };
    let files = BTreeMap::from([(path.to_string(), FileText::Text { text: text.into() })]);
    let found: Vec<_> = validate_ghost(&input, &files)
        .findings
        .into_iter()
        .filter(|f| {
            matches!(
                f.code,
                FindingKind::TranspileArgAssign
                    | FindingKind::TranspilePropertyInExpr
                    | FindingKind::TranspileContinuationWithoutActor
                    | FindingKind::TranspileInvalidPriority
                    | FindingKind::TranspileInvalidWeight
                    | FindingKind::TranspileInvalidOrder
                    | FindingKind::TranspileInvalidPlayMode
                    | FindingKind::TranspileWeightWithOrder
            )
        })
        .inspect(|f| {
            assert_eq!(f.severity, Severity::Error);
            assert_eq!(f.path, path);
        })
        .map(|f| (f.code, f.line, f.column, f.message))
        .collect();

    let ast = pasta_dsl::parse_str(text, path).expect("構文としては読める");
    let lua_failed = pasta_lua::LuaTranspiler::default()
        .transpile(&ast, &mut Vec::new())
        .is_err();
    assert_eq!(
        !found.is_empty(),
        lua_failed,
        "pasta_lua と食い違う: {text}"
    );
    found
}

#[test]
fn property_reference_inside_expressions_is_error() {
    let msg = "プロパティ参照（＄％名前）は式の中で使えません。先に変数へ代入してください";
    // (書き方, 誤りの列)。どれも 3 行目
    for (line, col) in [
        ("  ＄x＝＄％p＋1", 3),                     // 式の一部
        ("  ＄x＝（＄％p）", 3),                    // 括弧で包むとそのままではない
        ("  ＄＝＄％p", 3),                         // 代入先の無い式
        ("  ＄％a＝＄％b", 3),                      // プロパティへの代入の右辺
        ("  さくら：＠f（＄％p）", 7), // 台詞の中でも関数の引数は式（位置はアクション）
        ("  ＞場面（＄％p）", 3),      // Call の引数
        ("  ＞＄％p", 3),              // 動的な Call のキー
        ("  ＠？場面「＠f（＄％p）」", 8), // 選択肢の表示の字の中の関数の引数
        ("  さくら：＠？場面「＠f（＄％p）」", 12), // リンクの表示の中の関数の引数
        ("  ：前＠？場面「値＠f（＄％p）」", 11), // 継続行のリンクの表示の中
    ] {
        let text = format!("＊場面\n  さくら：はい。\n{line}\n");
        let found = transpile_findings(&text);
        assert_eq!(
            found,
            vec![(
                FindingKind::TranspilePropertyInExpr,
                Some(3),
                Some(col),
                msg.to_string()
            )],
            "{line}"
        );
    }
}

#[test]
fn property_reference_allowed_forms_are_not_errors() {
    for line in [
        "  ＄x＝＄％p",                    // ローカル変数への代入の右辺がそのまま
        "  ＄＊g＝＄％p",                  // グローバル変数への代入の右辺がそのまま
        "  さくら：値は＄％pです",         // 台詞の中
        "  ＠？場面「値は＄％p」",         // 選択肢の表示の字の中
        "  さくら：＠？場面「値は＄％p」", // リンクの表示の字の中
        "  ＄％a＝1",                      // プロパティへの代入の左辺
        "  ＄％a＝＄x＋1",                 // 左辺がプロパティで右辺に参照が無い
    ] {
        let text = format!("＊場面\n  さくら：はい。\n{line}\n");
        assert!(transpile_findings(&text).is_empty(), "{line}");
    }
}

#[test]
fn continuation_without_actor_is_error_per_local_scene() {
    let msg = "アクターの無い継続行です。前の行にアクター行が必要です";
    // 開始のブロックの最初の行が継続行。列は字下げの後ろの `：` の位置（Call・選択肢と同じ）
    assert_eq!(
        transpile_findings("＊場面\n  ：続き\n"),
        vec![(
            FindingKind::TranspileContinuationWithoutActor,
            Some(2),
            Some(3),
            msg.to_string()
        )]
    );
    // 全角空白 1 つの字下げなら列 2
    assert_eq!(
        transpile_findings("＊場面\n\u{3000}：続き\n"),
        vec![(
            FindingKind::TranspileContinuationWithoutActor,
            Some(2),
            Some(2),
            msg.to_string()
        )]
    );
    // 前のローカルシーンのアクター行は引き継がない
    assert_eq!(
        transpile_findings("＊場面\n  さくら：はい。\n  ・次\n  ＄x＝1\n  ：続き\n"),
        vec![(
            FindingKind::TranspileContinuationWithoutActor,
            Some(5),
            Some(3),
            msg.to_string()
        )]
    );
    // 間に代入や Call があっても、同じローカルシーンの前のアクター行を引き継ぐ
    assert!(transpile_findings("＊場面\n  さくら：はい。\n  ＄x＝1\n  ：続き\n").is_empty());
}

#[test]
fn transpile_errors_found_in_every_file_and_occurrence() {
    let text = "＊一\n  ：続き\n  ＄x＝＄％p＋1\n＊二\n  ：また\n";
    let codes: Vec<_> = transpile_findings(text)
        .into_iter()
        .map(|(c, l, _, _)| (c, l))
        .collect();
    assert_eq!(
        codes,
        vec![
            (FindingKind::TranspileContinuationWithoutActor, Some(2)),
            (FindingKind::TranspilePropertyInExpr, Some(3)),
            (FindingKind::TranspileContinuationWithoutActor, Some(5)),
        ]
    );
}

/// `＆再生モード` の値が 3 つ以外なら、pasta.dll と同じく誤り。位置は属性の位置
#[test]
fn invalid_play_mode_is_error_at_attribute() {
    let err = |line, col, msg: &str| {
        vec![(
            FindingKind::TranspileInvalidPlayMode,
            Some(line),
            Some(col),
            msg.to_string(),
        )]
    };
    assert_eq!(
        transpile_findings("＊場面　＆再生モード：劇\n  さくら：はい。\n"),
        err(
            1,
            5,
            "＆再生モード の値は トーク・演劇・設定 のどれかで書きます: 劇"
        )
    );
    assert_eq!(
        transpile_findings("＆play_mode：「劇」\n＊場面\n  さくら：はい。\n"),
        err(
            1,
            1,
            "＆play_mode の値は トーク・演劇・設定 のどれかで書きます: 「劇」"
        )
    );
    assert!(transpile_findings("＊場面　＆再生モード：演劇\n  さくら：はい。\n").is_empty());
}

/// `＆優先` の値が整数でなければ、pasta.dll と同じく誤り。位置は属性の位置
#[test]
fn invalid_priority_is_error_at_attribute() {
    let err = |line, col, msg: &str| {
        vec![(
            FindingKind::TranspileInvalidPriority,
            Some(line),
            Some(col),
            msg.to_string(),
        )]
    };
    assert_eq!(
        transpile_findings("＊場面　＆優先：高い\n  さくら：はい。\n"),
        err(1, 5, "＆優先 の値は整数で書きます: 高い")
    );
    assert_eq!(
        transpile_findings("＊場面　＆priority：「高い」\n  さくら：はい。\n"),
        err(1, 5, "＆priority の値は整数で書きます: 「高い」")
    );
    assert_eq!(
        transpile_findings("＊場面　＆優先：1.5\n  さくら：はい。\n"),
        err(1, 5, "＆優先 の値は整数で書きます: 1.5")
    );
    // ローカルシーンの属性
    assert_eq!(
        transpile_findings("＊場面\n  さくら：はい。\n  ・次　＆優先：高い\n  さくら：うん。\n"),
        err(3, 6, "＆優先 の値は整数で書きます: 高い")
    );
    // ファイル属性は、受け継ぐシーンがいくつあっても属性の位置に 1 つ
    assert_eq!(
        transpile_findings("＆優先：高い\n＊一\n  さくら：はい。\n＊二\n  さくら：うん。\n"),
        err(1, 1, "＆優先 の値は整数で書きます: 高い")
    );
    // 整数・負の数・全角の数字・整数の値になる小数・後勝ちで整数になる宣言・ほかの名前は誤りでない
    for header in [
        "＊場面　＆優先：-1",
        "＊場面　＆優先：１",
        "＊場面　＆優先：1.0",
        "＊場面　＆優先：高い　＆優先：2",
        "＊場面　＆率：高い",
    ] {
        let text = format!("{header}\n  さくら：はい。\n");
        assert!(transpile_findings(&text).is_empty(), "{header}");
    }
}

/// `＆重み`・`＆順番` の値の誤りと両方書きも、pasta.dll と同じく誤り。ファイル・行・値つき
#[test]
fn invalid_weight_order_and_weight_with_order_are_errors() {
    let one = |kind, line, col, msg: &str| vec![(kind, Some(line), Some(col), msg.to_string())];
    use FindingKind::{TranspileInvalidOrder, TranspileInvalidWeight, TranspileWeightWithOrder};
    for (value, shown) in [
        ("0", "0"),
        ("-1", "-1"),
        ("1.5", "1.5"),
        ("多め", "多め"),
        ("「3」", "「3」"),
    ] {
        assert_eq!(
            transpile_findings(&format!(
                "＊場面　＆重み：{value}
  さくら：はい。
"
            )),
            one(
                TranspileInvalidWeight,
                1,
                5,
                &format!("＆重み の値は 1 以上の整数で書きます: {shown}")
            ),
            "{value}"
        );
    }
    assert_eq!(
        transpile_findings(
            "＊場面　＆index：最初
  さくら：はい。
"
        ),
        one(
            TranspileInvalidOrder,
            1,
            5,
            "＆index の値は整数で書きます: 最初"
        )
    );
    // ローカルシーンの属性
    assert_eq!(
        transpile_findings(
            "＊場面
  さくら：はい。
  ・次　＆順番：1.5
  さくら：うん。
"
        ),
        one(
            TranspileInvalidOrder,
            3,
            6,
            "＆順番 の値は整数で書きます: 1.5"
        )
    );
    // 両方書きは順番の属性の位置。受け継いだ重みとシーンの順番も同じ
    assert_eq!(
        transpile_findings(
            "＊場面　＆weight：2　＆順番：1
  さくら：はい。
"
        ),
        one(
            TranspileWeightWithOrder,
            1,
            15,
            "＆weight：2 と ＆順番：1 は同じシーンに書けません。どちらか一方にしてください"
        )
    );
    assert_eq!(
        transpile_findings(
            "＆重み：3
＊場面　＆順番：1
  さくら：はい。
"
        ),
        one(
            TranspileWeightWithOrder,
            2,
            5,
            "＆重み：3 と ＆順番：1 は同じシーンに書けません。どちらか一方にしてください"
        )
    );
    // ファイル属性の誤りは、受け継ぐシーンがいくつあっても属性の位置に 1 つ
    assert_eq!(
        transpile_findings(
            "＆順番：最初
＊一
  さくら：はい。
＊二
  さくら：うん。
"
        ),
        one(
            TranspileInvalidOrder,
            1,
            1,
            "＆順番 の値は整数で書きます: 最初"
        )
    );
    assert_eq!(
        transpile_findings(
            "＆順番：1
＊一　＆重み：2
  さくら：はい。
＊二　＆重み：2
  さくら：うん。
"
        ),
        one(
            TranspileWeightWithOrder,
            1,
            1,
            "＆重み：2 と ＆順番：1 は同じシーンに書けません。どちらか一方にしてください"
        )
    );
    // 受け付ける値と、後勝ちで 1 つになる宣言は誤りでない
    for header in [
        "＊場面　＆重み：５",
        "＊場面　＆重み：5.0",
        "＊場面　＆順番：0",
        "＊場面　＆順番：-3",
        "＊場面　＆重み：0　＆重み：2",
    ] {
        let text = format!(
            "{header}
  さくら：はい。
"
        );
        assert!(transpile_findings(&text).is_empty(), "{header}");
    }
}

/// 数・番号・括弧・演算子の新しい誤りも、pasta.dll と同じ parse_str の位置と文で 1 つずつ出る
#[test]
fn number_and_limit_errors_match_parse_str() {
    let huge = format!("1{}", "0".repeat(399));
    // (辞書, 文の頭)。文の頭で、狙った検査に当たったことを確かめる
    let cases = [
        (format!("＊s\n  ＄x＝{huge}\n"), "数が大きすぎます"),
        ("＊s\n  ％a、b＝4294967296\n".to_string(), "アクターの番号"),
        ("＊s\n  さくら：＄２５６\n".to_string(), "シーン引数の番号"),
        (
            format!("＊s\n  ＄x＝{}１{}\n", "（".repeat(65), "）".repeat(65)),
            "括弧の重なり",
        ),
        (
            format!("＊s\n  ＄x＝1{}\n", "＋1".repeat(257)),
            "1 つの式の演算子",
        ),
    ];
    for (src, head) in &cases {
        let found = syntax_findings(vec![("dic/a.pasta", FileText::Text { text: src.clone() })]);
        let Err(pasta_dsl::ParseError::SyntaxError {
            file,
            line,
            column,
            message,
        }) = pasta_dsl::parse_str(src, "dic/a.pasta")
        else {
            panic!("構文エラーになるはず: {src}");
        };
        // 自前の誤りは pest の枠を持たないので、位置の前置きを外した文がそのまま付く
        let what = message
            .strip_prefix(&format!("Parse error in {file} at {line}:{column}: "))
            .expect("位置の前置きがある");
        assert!(what.starts_with(head), "{what}");
        let got: Vec<_> = found
            .iter()
            .map(|f| (f.code, f.line, f.column, f.message.clone()))
            .collect();
        assert_eq!(
            got,
            vec![(
                FindingKind::Syntax,
                Some(line as u32),
                Some(column as u32),
                format!("構文エラー: {what}")
            )],
            "{src}"
        );
    }

    // 20 桁の整数は小数として読めるので、誤り無し
    let src = "＊s\n  ＄x＝10000000000000000000\n";
    let input = GhostInput {
        pasta_toml: TomlSource::Text { text: TOML.into() },
        entries: vec!["dic/a.pasta".into()],
        dirs: vec![],
    };
    let files = BTreeMap::from([(
        "dic/a.pasta".to_string(),
        FileText::Text { text: src.into() },
    )]);
    let report = validate_ghost(&input, &files);
    assert!(report.findings.is_empty(), "{:?}", report.findings);
}
