//! 式の「」なしの文字列の書ける所と書けない所のテスト

use pasta_dsl::parser::*;

fn items(source: &str) -> Vec<LocalSceneItem> {
    parse_str(source, "test.pasta")
        .unwrap()
        .items
        .into_iter()
        .filter_map(|item| match item {
            FileItem::GlobalSceneScope(gs) => Some(gs),
            _ => None,
        })
        .flat_map(|gs| gs.local_scenes)
        .flat_map(|ls| ls.items)
        .collect()
}

fn call_args(line: &str) -> Vec<Arg> {
    let src = format!("＊テスト\n　{line}\n");
    match items(&src).into_iter().next() {
        Some(LocalSceneItem::CallScene(cs)) => cs.args.expect("引数が無い").items,
        other => panic!("シーンの呼び出しでない: {other:?}"),
    }
}

fn set_value(line: &str) -> SetValue {
    let src = format!("＊テスト\n　{line}\n");
    match items(&src).into_iter().next() {
        Some(LocalSceneItem::VarSet(vs)) => vs.value,
        other => panic!("代入でない: {other:?}"),
    }
}

fn s(v: &str) -> Expr {
    Expr::String(v.to_string())
}

fn fails(line: &str) -> bool {
    parse_str(&format!("＊テスト\n　{line}\n"), "test.pasta").is_err()
}

#[test]
fn call_positional_args_read_as_strings() {
    let args = call_args("＞消えて現れる（さくら、いちばん前）");
    assert_eq!(
        args,
        vec![
            Arg::Positional(s("さくら")),
            Arg::Positional(s("いちばん前"))
        ]
    );
}

#[test]
fn call_keyword_arg_reads_as_string() {
    let args = call_args("＞x（場所：屋上）");
    assert_eq!(
        args,
        vec![Arg::Keyword {
            key: "場所".to_string(),
            value: s("屋上"),
        }]
    );
}

#[test]
fn call_args_mix_with_existing_terms() {
    let args = call_args(">x(a, 1, 「b」, $v, k: c & d)");
    assert_eq!(
        args,
        vec![
            Arg::Positional(s("a")),
            Arg::Positional(Expr::Integer(1)),
            Arg::Positional(s("b")),
            Arg::Positional(Expr::VarRef {
                name: "v".to_string(),
                scope: VarScope::Local,
                fields: vec![]
            }),
            Arg::Keyword {
                key: "k".to_string(),
                value: Expr::Binary {
                    op: BinOp::Concat,
                    lhs: Box::new(s("c")),
                    rhs: Box::new(s("d")),
                },
            },
        ]
    );
}

#[test]
fn call_args_bare_string_inside_parens() {
    let args = call_args("＞x（（さくら））");
    assert_eq!(
        args,
        vec![Arg::Positional(Expr::Paren(Box::new(s("さくら"))))]
    );
}

#[test]
fn global_set_reads_bare_string() {
    assert_eq!(
        set_value("＄＊席＝いちばん前"),
        SetValue::Expr(s("いちばん前"))
    );
}

#[test]
fn bare_string_stops_at_comment() {
    assert_eq!(set_value("＄x＝あ＃コメント"), SetValue::Expr(s("あ")));
    assert_eq!(set_value("$x=あ #コメント"), SetValue::Expr(s("あ")));
}

#[test]
fn word_ref_on_rhs_is_unchanged() {
    assert_eq!(
        set_value("＄x＝＠名前"),
        SetValue::WordRef {
            name: "名前".to_string()
        }
    );
}

#[test]
fn double_call_marker_is_error() {
    assert!(fails("＞＞"));
}

#[test]
fn digit_start_is_not_a_string() {
    assert!(fails("＄x＝0１教室"));
    assert!(fails("＞x（１番）"));
}

#[test]
fn fn_call_args_inside_expr_stay_strict() {
    assert!(fails("＄x＝＠f（にっこり）"));
    assert!(fails("＞x（＠f（にっこり））"));
}

#[test]
fn action_line_fn_call_stays_word_and_talk() {
    let item = items("＊テスト\n　さくら：＠笑顔（にっこり）おはよう\n")
        .into_iter()
        .next();
    let Some(LocalSceneItem::ActionLine(line)) = item else {
        panic!("アクション行でない: {item:?}");
    };
    assert!(matches!(&line.actions[0], Action::WordRef { name, .. } if name == "笑顔"));
    assert!(
        matches!(&line.actions[1], Action::Talk { text, .. } if text == "（にっこり）おはよう")
    );
    assert_eq!(line.actions.len(), 2);
}
