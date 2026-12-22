//! 構文としては読めるが pasta_lua のトランスパイルが失敗する書き方を見つける段。
//! 3 つの書き方と、`＆優先` の値の誤り、
//! `＆重み`・`＆順番` の値の誤りと両方書き。
//!
//! 条件は pasta_lua の `code_gen`（`element_gen.rs`・`expr_gen.rs`・`scope_gen.rs`）と同じ。
//! pasta_lua は最初の 1 つで止まるが、ここでは見つけたものを全部報告する（失敗するかどうかは同じ）。

use pasta_core::registry::{
    ORDER_KEYS, PLAY_MODE_KEYS, PLAY_MODE_VALUES, PRIORITY_KEYS, SceneAttrValue, WEIGHT_KEYS,
    priority_value, weight_value,
};
use pasta_dsl::PastaFile;
use pasta_dsl::parser::{
    Action, Args, Attr, AttrBody, AttrValue, CallTarget, Expr, FieldKey, FileItem, LocalSceneItem,
    SetValue, Span, VarScope, VarSet, merge_attrs,
};

use super::scenes::scene_attr_value;
use super::{FileText, Finding, FindingKind, col_after_indent, msg};

/// `texts` は継続行の列を求めるのに使う
pub(crate) fn check(parsed: &[(String, PastaFile)], texts: &[(String, FileText)]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (path, file) in parsed {
        let mut found = |kind: FindingKind, span: Span| {
            let message = match kind {
                FindingKind::TranspileArgAssign => msg::transpile_arg_assign(),
                FindingKind::TranspilePropertyInExpr => msg::transpile_property_in_expr(),
                _ => msg::transpile_continuation_without_actor(),
            };
            findings.push(Finding::new(
                kind,
                path,
                Some(span.start_line as u32),
                Some(span.start_col as u32),
                message,
            ));
        };
        let scenes = file.items.iter().filter_map(|item| match item {
            FileItem::GlobalSceneScope(scene) => Some(scene),
            _ => None,
        });
        for local in scenes.flat_map(|scene| &scene.local_scenes) {
            // アクター行はローカルシーンごとに取り直す（scope_gen.rs の last_actor）
            let mut has_actor = false;
            for item in &local.items {
                match item {
                    LocalSceneItem::VarSet(var_set) => {
                        if let Some(kind) = var_set_error(var_set) {
                            found(kind, var_set.span);
                        }
                    }
                    LocalSceneItem::CallScene(call) => {
                        let key_bad = match &call.target {
                            CallTarget::Static(_) => false,
                            CallTarget::Dynamic(expr) => has_property(expr),
                        };
                        if key_bad || call.args.as_ref().is_some_and(args_have_property) {
                            found(FindingKind::TranspilePropertyInExpr, call.span);
                        }
                    }
                    LocalSceneItem::ActionLine(line) => {
                        has_actor = true;
                        shown_actions(&line.actions)
                            .filter_map(action_error_span)
                            .for_each(|s| found(FindingKind::TranspilePropertyInExpr, s));
                    }
                    LocalSceneItem::ContinueAction(cont) => {
                        if !has_actor {
                            // 継続行の span は字下げから始まるので、`：` の列にする
                            let mut span = cont.span;
                            span.start_col = col_after_indent(texts, path, span);
                            found(FindingKind::TranspileContinuationWithoutActor, span);
                        }
                        shown_actions(&cont.actions)
                            .filter_map(action_error_span)
                            .for_each(|s| found(FindingKind::TranspilePropertyInExpr, s));
                    }
                    LocalSceneItem::Choice(choice) => {
                        choice
                            .label_items
                            .iter()
                            .filter_map(action_error_span)
                            .for_each(|s| found(FindingKind::TranspilePropertyInExpr, s));
                    }
                    LocalSceneItem::CueCommand(_) => {}
                }
            }
        }
        attr_value_errors(path, file, &mut findings);
    }
    findings
}

/// `append_set_scene_attrs`（scope_gen.rs）: 受け継ぎと畳みの後の宣言で、`＆優先`・`＆順番` の値が整数でない、
/// `＆重み` の値が 1 以上の整数でない、`＆重み` と `＆順番` が両方ある（順番の位置）なら誤り。
/// 名前の無い開始のブロックの属性は書き出されないので見ない。受け継いだファイル属性は位置ごとに 1 つ
fn attr_value_errors(path: &str, file: &PastaFile, findings: &mut Vec<Finding>) {
    let scenes = file.items.iter().filter_map(|item| match item {
        FileItem::GlobalSceneScope(scene) => Some(scene),
        _ => None,
    });
    let mut reported: Vec<(FindingKind, Span)> = Vec::new();
    let mut found = |kind: FindingKind, span: Span, message: String| {
        if reported.contains(&(kind, span)) {
            return;
        }
        reported.push((kind, span));
        findings.push(Finding::new(
            kind,
            path,
            Some(span.start_line as u32),
            Some(span.start_col as u32),
            message,
        ));
    };
    for (scene, attrs) in scenes.zip(file.global_scene_attrs()) {
        let locals = scene
            .local_scenes
            .iter()
            .filter(|local| local.name.is_some())
            .map(|local| merge_attrs(&[], &local.attrs));
        for attrs in std::iter::once(attrs).chain(locals) {
            let decls: Vec<(&Attr, &AttrValue)> = attrs
                .iter()
                .filter_map(|attr| match &attr.body {
                    AttrBody::Decl(value) => Some((attr, value)),
                    _ => None,
                })
                .collect();
            for &(attr, value) in &decls {
                let key = attr.key.as_str();
                let v = scene_attr_value(value);
                let written = attr_value_text(value);
                if PRIORITY_KEYS.contains(&key) && priority_value(&v).is_none() {
                    let message = msg::transpile_invalid_priority(key, &written);
                    found(FindingKind::TranspileInvalidPriority, attr.span, message);
                } else if WEIGHT_KEYS.contains(&key) && weight_value(&v).is_none() {
                    let message = msg::transpile_invalid_weight(key, &written);
                    found(FindingKind::TranspileInvalidWeight, attr.span, message);
                } else if ORDER_KEYS.contains(&key) && priority_value(&v).is_none() {
                    let message = msg::transpile_invalid_order(key, &written);
                    found(FindingKind::TranspileInvalidOrder, attr.span, message);
                } else if PLAY_MODE_KEYS.contains(&key)
                    && !matches!(&v, SceneAttrValue::String(s) if PLAY_MODE_VALUES.contains(&s.as_str()))
                {
                    let message = msg::transpile_invalid_play_mode(key, &written);
                    found(FindingKind::TranspileInvalidPlayMode, attr.span, message);
                }
            }
            let first_of =
                |keys: &[&str]| decls.iter().find(|(a, _)| keys.contains(&a.key.as_str()));
            if let (Some((w, wv)), Some((o, ov))) = (first_of(&WEIGHT_KEYS), first_of(&ORDER_KEYS))
            {
                let message = msg::transpile_weight_with_order(
                    &w.key,
                    &attr_value_text(wv),
                    &o.key,
                    &attr_value_text(ov),
                );
                found(FindingKind::TranspileWeightWithOrder, o.span, message);
            }
        }
    }
}

/// scope_gen.rs の attr_value_text と同じ: 書いたままの値（引用した文字列は `「」` ごと）
fn attr_value_text(v: &AttrValue) -> String {
    match v {
        AttrValue::Integer(n) => n.to_string(),
        AttrValue::Float(f) => f.to_string(),
        AttrValue::String(s) => format!("「{s}」"),
        AttrValue::AttrString(s) => s.clone(),
    }
}

/// `generate_var_set`: 引数への代入は誤り。プロパティの参照は、ローカル・グローバル変数への
/// 代入の右辺がそのままのときだけ許す。プロパティへの代入は左辺だけが許され、右辺は式として読む
fn var_set_error(var_set: &VarSet) -> Option<FindingKind> {
    if var_set.name.is_some() {
        match var_set.scope {
            VarScope::Args(_) => return Some(FindingKind::TranspileArgAssign),
            VarScope::Local | VarScope::Global
                if matches!(
                    var_set.value,
                    SetValue::Expr(Expr::VarRef {
                        scope: VarScope::Property,
                        ..
                    })
                ) =>
            {
                return None;
            }
            _ => {}
        }
    }
    let bad = match &var_set.value {
        SetValue::Expr(expr) => has_property(expr),
        SetValue::WordRef { .. } => false,
        SetValue::DynamicWordRef {
            var_scope, fields, ..
        } => *var_scope == VarScope::Property || fields_have_property(fields),
    };
    bad.then_some(FindingKind::TranspilePropertyInExpr)
}

/// リンクは表示の要素に開く（選択肢の表示と同じ規則にかける）
fn shown_actions(actions: &[Action]) -> impl Iterator<Item = &Action> {
    actions.iter().flat_map(|action| match action {
        Action::Link { label, .. } => label.as_slice(),
        _ => std::slice::from_ref(action),
    })
}

/// `generate_action`: 台詞の中の `＄％名前` は許す。動的な参照の名前と関数の引数は式として読む
fn action_error_span(action: &Action) -> Option<Span> {
    let bad = match action {
        Action::FnCall { args, fields, .. } => {
            args_have_property(args) || fields_have_property(fields)
        }
        Action::VarRef { fields, .. } => fields_have_property(fields),
        Action::DynamicWordRef {
            var_scope, fields, ..
        } => *var_scope == VarScope::Property || fields_have_property(fields),
        Action::DynamicFnCall {
            var_scope,
            var_fields,
            args,
            fields,
            ..
        } => {
            *var_scope == VarScope::Property
                || fields_have_property(var_fields)
                || args_have_property(args)
                || fields_have_property(fields)
        }
        Action::Talk { .. }
        | Action::WordRef { .. }
        | Action::SakuraScript { .. }
        | Action::Escape { .. }
        | Action::Link { .. } => false,
    };
    let span = match action {
        Action::Talk { span, .. }
        | Action::WordRef { span, .. }
        | Action::VarRef { span, .. }
        | Action::FnCall { span, .. }
        | Action::SakuraScript { span, .. }
        | Action::Escape { span, .. }
        | Action::Link { span, .. }
        | Action::DynamicWordRef { span, .. }
        | Action::DynamicFnCall { span, .. } => *span,
    };
    bad.then_some(span)
}

fn args_have_property(args: &Args) -> bool {
    args.items.iter().any(|arg| match arg {
        pasta_dsl::parser::Arg::Positional(expr)
        | pasta_dsl::parser::Arg::Keyword { value: expr, .. } => has_property(expr),
    })
}

/// `generate_expr_to_buffer`: 式のどこかにプロパティの参照があれば `resolve_var_path` が失敗する
fn has_property(expr: &Expr) -> bool {
    match expr {
        Expr::VarRef { scope, fields, .. } => {
            *scope == VarScope::Property || fields_have_property(fields)
        }
        Expr::FnCall { args, fields, .. } => {
            args_have_property(args) || fields_have_property(fields)
        }
        Expr::DynamicFnCall {
            var_scope,
            var_fields,
            args,
            fields,
            ..
        } => {
            *var_scope == VarScope::Property
                || fields_have_property(var_fields)
                || args_have_property(args)
                || fields_have_property(fields)
        }
        Expr::Paren(inner) => has_property(inner),
        Expr::Binary { lhs, rhs, .. } => has_property(lhs) || has_property(rhs),
        Expr::Integer(_) | Expr::Float(_) | Expr::String(_) | Expr::BlankString => false,
    }
}

/// 道筋のキーの変数も変数の参照として `resolve_var_path` を通る
fn fields_have_property(fields: &[FieldKey]) -> bool {
    fields.iter().any(|key| {
        matches!(
            key,
            FieldKey::Var {
                scope: VarScope::Property,
                ..
            }
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 引数への代入は今の文法では書けない（`＄０＝…` は構文エラー）が、AST に来れば
    /// pasta_lua と同じく誤りにする
    #[test]
    fn assignment_to_scene_argument_is_error() {
        let span = Span::new(4, 3, 4, 8, 0, 0);
        let var_set = VarSet {
            name: Some("0".into()),
            scope: VarScope::Args(0),
            value: SetValue::Expr(Expr::Integer(1)),
            span,
        };
        assert_eq!(
            var_set_error(&var_set),
            Some(FindingKind::TranspileArgAssign)
        );

        let mut file = pasta_dsl::parse_str("＊場面\n  ＄x＝1\n", "dic/a.pasta").unwrap();
        let FileItem::GlobalSceneScope(scene) = &mut file.items[0] else {
            panic!("グローバルシーン");
        };
        scene.local_scenes[0].items = vec![LocalSceneItem::VarSet(var_set)];
        let found = check(&[("dic/a.pasta".into(), file)], &[]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, FindingKind::TranspileArgAssign);
        assert_eq!((found[0].line, found[0].column), (Some(4), Some(3)));
        assert_eq!(found[0].message, msg::transpile_arg_assign());
    }

    /// 道筋のキーの変数も変数として辿る。`＄％名前` は今の文法では道筋に書けないが、AST に来れば
    /// pasta_lua と同じく誤りにする
    #[test]
    fn property_key_variable_in_field_path_is_error() {
        let src = "＊場面
  ＄x＝＄y＾＄k
  ＄x＝（＄y＾＄k）
  Alice：＄y＾＄k
";
        let mut file = pasta_dsl::parse_str(src, "dic/a.pasta").unwrap();
        assert!(check(&[("dic/a.pasta".into(), file.clone())], &[]).is_empty());

        let FileItem::GlobalSceneScope(scene) = &mut file.items[0] else {
            panic!("グローバルシーン");
        };
        let to_property = |fields: &mut Vec<FieldKey>| {
            let Some(FieldKey::Var { scope, .. }) = fields.last_mut() else {
                panic!("キーの変数");
            };
            *scope = VarScope::Property;
        };
        for item in &mut scene.local_scenes[0].items {
            match item {
                LocalSceneItem::VarSet(VarSet {
                    value: SetValue::Expr(Expr::VarRef { fields, .. }),
                    ..
                }) => to_property(fields),
                LocalSceneItem::VarSet(VarSet {
                    value: SetValue::Expr(Expr::Paren(inner)),
                    ..
                }) => {
                    let Expr::VarRef { fields, .. } = inner.as_mut() else {
                        panic!("括弧の中の変数");
                    };
                    to_property(fields)
                }
                LocalSceneItem::ActionLine(line) => {
                    let Action::VarRef { fields, .. } = &mut line.actions[0] else {
                        panic!("台詞の変数");
                    };
                    to_property(fields)
                }
                _ => {}
            }
        }
        let found = check(&[("dic/a.pasta".into(), file)], &[]);
        let lines: Vec<_> = found.iter().map(|f| (f.code, f.line)).collect();
        assert_eq!(
            lines,
            vec![
                (FindingKind::TranspilePropertyInExpr, Some(2)),
                (FindingKind::TranspilePropertyInExpr, Some(3)),
                (FindingKind::TranspilePropertyInExpr, Some(4)),
            ]
        );
    }
}
