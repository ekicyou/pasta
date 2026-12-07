//! 選択肢の行の条件とフラグのパーステスト

use pasta_dsl::parser::*;

fn choices(src: &str) -> Vec<ChoiceNode> {
    let file = parse_str(src, "test.pasta").unwrap();
    let mut out = Vec::new();
    for item in &file.items {
        if let FileItem::GlobalSceneScope(scene) = item {
            for local in &scene.local_scenes {
                for li in &local.items {
                    if let LocalSceneItem::Choice(node) = li {
                        out.push(node.clone());
                    }
                }
            }
        }
    }
    out
}

fn one(line: &str) -> ChoiceNode {
    let cs = choices(&format!("＊メニュー\n　{line}\n"));
    assert_eq!(cs.len(), 1, "{line}");
    cs.into_iter().next().unwrap()
}

fn cond(key: &str, op: CmpOp, value: AttrValue) -> (String, AttrBody) {
    (key.to_string(), AttrBody::Cond { op, value })
}

fn bodies(c: &ChoiceNode) -> Vec<(String, AttrBody)> {
    c.conds
        .iter()
        .map(|a| (a.key.clone(), a.body.clone()))
        .collect()
}

#[test]
fn one_condition_after_label() {
    let c = one("＠？手を振る「手を振ってみる」　＆＄＊数≧３");
    assert_eq!(c.target, "手を振る");
    assert_eq!(c.label.as_deref(), Some("手を振ってみる"));
    assert_eq!(
        bodies(&c),
        vec![cond("＄＊数", CmpOp::Ge, AttrValue::Integer(3))]
    );
}

#[test]
fn two_conditions() {
    let c = one("＠？手を振る「手を振る」　＆＄＊数≧３　＆＄気分＝「良い」");
    assert_eq!(
        bodies(&c),
        vec![
            cond("＄＊数", CmpOp::Ge, AttrValue::Integer(3)),
            cond("＄気分", CmpOp::Eq, AttrValue::String("良い".into())),
        ]
    );
}

#[test]
fn flag_without_label() {
    let c = one("＠？帰る　＆＄フラグ");
    assert_eq!(c.target, "帰る");
    assert_eq!(c.label, None);
    assert_eq!(bodies(&c), vec![("＄フラグ".to_string(), AttrBody::Flag)]);
}

#[test]
fn halfwidth_operators_and_markers() {
    let c = one("@?go「行く」 &$*n>=5 &$m!=2");
    assert_eq!(
        bodies(&c),
        vec![
            cond("＄＊n", CmpOp::Ge, AttrValue::Integer(5)),
            cond("＄m", CmpOp::Ne, AttrValue::Integer(2)),
        ]
    );
    let c = one("＠？行く「行く」　＆＄＊ｎ≦５　＆＄ｍ≠２");
    assert_eq!(
        bodies(&c),
        vec![
            cond("＄＊ｎ", CmpOp::Le, AttrValue::Integer(5)),
            cond("＄ｍ", CmpOp::Ne, AttrValue::Integer(2)),
        ]
    );
}

#[test]
fn attr_right_after_label_without_space() {
    let c = one("＠？行く「行く」＆＄フラグ");
    assert_eq!(c.label.as_deref(), Some("行く"));
    assert_eq!(bodies(&c), vec![("＄フラグ".to_string(), AttrBody::Flag)]);
}

#[test]
fn condition_with_trailing_comment() {
    let c = one("＠？行く　＆＄フラグ　＃コメント");
    assert_eq!(bodies(&c), vec![("＄フラグ".to_string(), AttrBody::Flag)]);
}

#[test]
fn line_without_conditions_is_unchanged() {
    let c = one("＠？挨拶「こんにちは」");
    assert_eq!(c.target, "挨拶");
    assert_eq!(c.label.as_deref(), Some("こんにちは"));
    assert!(c.conds.is_empty());
    let c = one("＠？挨拶");
    assert_eq!(c.label, None);
    assert!(c.conds.is_empty());
}

#[test]
fn choice_conds_are_not_inherited_into_scene_attrs() {
    let file = parse_str("＊メニュー\n　＠？帰る　＆＄フラグ\n", "test.pasta").unwrap();
    let scene = file
        .items
        .iter()
        .find_map(|item| match item {
            FileItem::GlobalSceneScope(s) => Some(s),
            _ => None,
        })
        .unwrap();
    assert!(scene.attrs.is_empty());
}

#[test]
fn declaration_is_a_dedicated_syntax_error() {
    let src = "＊メニュー\n　＠？帰る「帰る」　＆優先：1\n";
    match parse_str(src, "test.pasta") {
        Err(pasta_dsl::ParseError::SyntaxError {
            line,
            column,
            message,
            ..
        }) => {
            assert_eq!((line, column), (2, 11));
            assert!(
                message.contains(
                    "選択肢の行には条件とフラグだけを書けます（宣言 ＆名前：値 は書けません）"
                ),
                "{message}"
            );
        }
        other => panic!("expected SyntaxError, got {other:?}"),
    }
}

#[test]
fn declaration_after_condition_points_at_the_declaration() {
    let src = "＊メニュー\n　＠？帰る　＆＄フラグ　＆優先：1\n";
    match parse_str(src, "test.pasta") {
        Err(pasta_dsl::ParseError::SyntaxError { line, column, .. }) => {
            assert_eq!((line, column), (2, 13));
        }
        other => panic!("expected SyntaxError, got {other:?}"),
    }
}

#[test]
fn malformed_condition_is_a_syntax_error() {
    assert!(matches!(
        parse_str("＊メニュー\n　＠？帰る　＆＄x≧＄y\n", "test.pasta"),
        Err(pasta_dsl::ParseError::SyntaxError { .. })
    ));
}

fn select_args(line: &str) -> Vec<CueArgToken> {
    let file = parse_str(&format!("＊メニュー\n　{line}\n"), "test.pasta").unwrap();
    for item in &file.items {
        if let FileItem::GlobalSceneScope(scene) = item {
            for local in &scene.local_scenes {
                for li in &local.items {
                    if let LocalSceneItem::CueCommand(node) = li {
                        return node.args.clone();
                    }
                }
            }
        }
    }
    panic!("no cue command in {line}");
}

#[test]
fn select_accepts_a_scene_name_as_second_argument() {
    assert_eq!(
        select_args("！select（２００００、時間切れ）"),
        vec![
            CueArgToken::Integer(20000),
            CueArgToken::Ident("時間切れ".into())
        ]
    );
    assert_eq!(
        select_args("！select（２００００、「時間切れ」）"),
        vec![
            CueArgToken::Integer(20000),
            CueArgToken::StringLiteral("時間切れ".into())
        ]
    );
    assert_eq!(
        select_args("!select(20000, 時間切れ)"),
        vec![
            CueArgToken::Integer(20000),
            CueArgToken::Ident("時間切れ".into())
        ]
    );
    assert_eq!(
        select_args("!select(20000,「時間切れ」)"),
        vec![
            CueArgToken::Integer(20000),
            CueArgToken::StringLiteral("時間切れ".into())
        ]
    );
    assert_eq!(select_args("！select（２００００）").len(), 1);
    assert_eq!(select_args("！select（＄x、時間切れ、＄y）").len(), 3);
}

#[test]
fn second_argument_of_other_commands_is_not_checked() {
    assert_eq!(select_args("！wait（１、２）").len(), 2);
}

#[test]
fn select_second_argument_that_is_not_a_name_is_a_syntax_error() {
    for arg in ["２", "＄x", "＄＊x", "＠名前", "「」"] {
        let src = format!("＊メニュー\n　！select（２００００、{arg}）\n");
        match parse_str(&src, "test.pasta") {
            Err(pasta_dsl::ParseError::SyntaxError {
                line,
                column,
                message,
                ..
            }) => {
                assert_eq!((line, column), (2, 16), "{arg}");
                assert!(
                    message.contains(
                        "`！select` の 2 つ目の引数には時間切れの飛び先のシーンの名前を書きます"
                    ),
                    "{message}"
                );
            }
            other => panic!("{arg}: expected SyntaxError, got {other:?}"),
        }
    }
    match parse_str("＊メニュー\n　!select(1, 2)\n", "test.pasta") {
        Err(pasta_dsl::ParseError::SyntaxError { line, column, .. }) => {
            assert_eq!((line, column), (2, 13));
        }
        other => panic!("expected SyntaxError, got {other:?}"),
    }
}
