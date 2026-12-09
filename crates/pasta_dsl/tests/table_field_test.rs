//! 表の記法（`＾` で欄を読む）のパーサーテスト

use pasta_dsl::parser::*;

fn scene_items(body: &str) -> Vec<LocalSceneItem> {
    let src = format!("＊テスト\n{body}\n");
    let file = parse_str(&src, "test.pasta").unwrap_or_else(|e| panic!("{body:?}: {e}"));
    file.items
        .iter()
        .filter_map(|item| match item {
            FileItem::GlobalSceneScope(gs) => Some(gs),
            _ => None,
        })
        .flat_map(|gs| gs.local_scenes.clone())
        .flat_map(|ls| ls.items)
        .collect()
}

fn actions(talk: &str) -> Vec<Action> {
    scene_items(&format!("　さくら：{talk}"))
        .into_iter()
        .find_map(|item| match item {
            LocalSceneItem::ActionLine(al) => Some(al.actions),
            _ => None,
        })
        .expect("action line")
}

fn name(s: &str) -> FieldKey {
    FieldKey::Name(s.into())
}

fn num(s: &str) -> FieldKey {
    FieldKey::Number(s.into())
}

fn var(s: &str, scope: VarScope) -> FieldKey {
    FieldKey::Var {
        name: s.into(),
        scope,
    }
}

fn var_ref(a: &Action) -> (&str, VarScope, &[FieldKey]) {
    match a {
        Action::VarRef {
            name,
            scope,
            fields,
            ..
        } => (name, *scope, fields),
        other => panic!("not VarRef: {other:?}"),
    }
}

fn talk(a: &Action) -> &str {
    match a {
        Action::Talk { text, .. } => text,
        other => panic!("not Talk: {other:?}"),
    }
}

#[test]
fn number_and_name_keys() {
    let a = actions("＄一覧＾１＾表題");
    assert_eq!(a.len(), 1);
    assert_eq!(
        var_ref(&a[0]),
        ("一覧", VarScope::Local, &[num("1"), name("表題")][..])
    );
}

#[test]
fn halfwidth_caret_and_digits() {
    let a = actions("$一覧^1^表題");
    assert_eq!(
        var_ref(&a[0]),
        ("一覧", VarScope::Local, &[num("1"), name("表題")][..])
    );
}

#[test]
fn variable_key() {
    let a = actions("＄一覧＾＄番号＾表題");
    assert_eq!(
        var_ref(&a[0]),
        (
            "一覧",
            VarScope::Local,
            &[var("番号", VarScope::Local), name("表題")][..]
        )
    );
    let a = actions("＄＊一覧＾＄＊番号");
    assert_eq!(
        var_ref(&a[0]),
        (
            "一覧",
            VarScope::Global,
            &[var("番号", VarScope::Global)][..]
        )
    );
}

#[test]
fn function_result() {
    let a = actions("＠スロット情報（１）＾表題");
    match &a[0] {
        Action::FnCall {
            name: n, fields, ..
        } => {
            assert_eq!(n, "スロット情報");
            assert_eq!(fields, &[name("表題")]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn name_ends_like_variable_names() {
    let a = actions("＄一覧＾１＾表題　です");
    assert_eq!(var_ref(&a[0]).2, &[num("1"), name("表題")]);
    assert_eq!(talk(&a[1]), "です");
}

#[test]
fn caret_without_key_stays_text() {
    let a = actions("＄ユーザー＾＾");
    assert_eq!(var_ref(&a[0]), ("ユーザー", VarScope::Local, &[][..]));
    assert_eq!(talk(&a[1]), "＾＾");
}

#[test]
fn space_before_caret_stays_text() {
    let a = actions("＄一覧　＾１");
    assert_eq!(var_ref(&a[0]).2, &[] as &[FieldKey]);
    assert_eq!(talk(&a[1]), "＾１");
}

#[test]
fn letters_after_number_key_stay_text() {
    let a = actions("＄一覧＾１番");
    assert_eq!(var_ref(&a[0]).2, &[num("1")]);
    assert_eq!(talk(&a[1]), "番");
}

#[test]
fn property_variable_takes_no_fields() {
    let a = actions("＄％hour＾１");
    assert_eq!(var_ref(&a[0]), ("hour", VarScope::Property, &[][..]));
    assert_eq!(talk(&a[1]), "＾１");
}

#[test]
fn dynamic_word_ref() {
    let a = actions("＠＄一覧＾１");
    match &a[0] {
        Action::DynamicWordRef {
            var_name, fields, ..
        } => {
            assert_eq!(var_name, "一覧");
            assert_eq!(fields, &[num("1")]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn expression_on_right_hand_side() {
    let items = scene_items("　＄題＝＄一覧＾２＾表題　＆　「です」");
    let LocalSceneItem::VarSet(vs) = &items[0] else {
        panic!("{:?}", items[0]);
    };
    let SetValue::Expr(Expr::Binary { lhs, .. }) = &vs.value else {
        panic!("{:?}", vs.value);
    };
    assert_eq!(
        **lhs,
        Expr::VarRef {
            name: "一覧".into(),
            scope: VarScope::Local,
            fields: vec![num("2"), name("表題")],
        }
    );
}

#[test]
fn assignment_target_takes_no_fields() {
    assert!(parse_str("＊テスト\n　＄一覧＾１＝３\n", "test.pasta").is_err());
}

fn choice_keys(line: &str) -> Vec<String> {
    scene_items(&format!("　{line}"))
        .into_iter()
        .find_map(|item| match item {
            LocalSceneItem::Choice(c) => Some(c.conds.iter().map(|a| a.key.clone()).collect()),
            _ => None,
        })
        .expect("choice")
}

#[test]
fn condition_keys_carry_the_path() {
    assert_eq!(
        choice_keys("＠？続き　＆＄＊一覧＾自動保存"),
        vec!["＄＊一覧＾自動保存"]
    );
    assert_eq!(
        choice_keys("＠？続き　＆＄＊一覧＾１＾表題＝第二章"),
        vec!["＄＊一覧＾1＾表題"]
    );
    assert_eq!(
        choice_keys("@?go &$一覧^$番号^$*n"),
        vec!["＄一覧＾＄番号＾＄＊n"]
    );
}

#[test]
fn cue_scope_and_argument_variables() {
    let items = scene_items("　!emote@＄顔＾１（＄一覧＾表題）");
    let LocalSceneItem::CueCommand(c) = &items[0] else {
        panic!("{:?}", items[0]);
    };
    let scope = c.scope.as_ref().unwrap();
    assert_eq!(scope.name, "顔");
    assert_eq!(scope.fields, vec![num("1")]);
    assert_eq!(
        c.args,
        vec![CueArgToken::Var {
            name: "一覧".into(),
            scope: VarScope::Local,
            fields: vec![name("表題")],
        }]
    );
}

#[test]
fn dynamic_call_paths() {
    let a = actions("＠＄表＾関数（）＾表題");
    match &a[0] {
        Action::DynamicFnCall {
            var_name,
            var_fields,
            fields,
            ..
        } => {
            assert_eq!(var_name, "表");
            assert_eq!(var_fields, &[name("関数")]);
            assert_eq!(fields, &[name("表題")]);
        }
        other => panic!("{other:?}"),
    }
}
