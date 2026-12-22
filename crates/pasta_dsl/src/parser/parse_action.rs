//! Action/expression parsing functions.

use super::*;

/// Parse call_scene.
pub(crate) fn parse_call_scene(pair: Pair<Rule>, filename: &str) -> Result<CallScene, ParseError> {
    let span = Span::from_pair(&pair);
    let mut target = None;
    let mut args = None;
    let mut exact = false;

    for inner in pair.into_inner() {
        match inner.as_rule() {
            Rule::call_exact_marker => exact = true,
            Rule::id => {
                target = Some(CallTarget::Static(inner.as_str().to_string()));
            }
            Rule::call_target_expr => {
                if let Some(expr) = parse_expr_from_parts(inner, filename)? {
                    target = Some(CallTarget::Dynamic(expr));
                }
            }
            Rule::call_args => {
                args = Some(parse_args(inner, filename)?);
            }
            _ => {}
        }
    }

    Ok(CallScene {
        target: target.unwrap_or(CallTarget::Static(String::new())),
        args,
        exact,
        span,
    })
}

/// Parse action_line.
pub(crate) fn parse_action_line(
    pair: Pair<Rule>,
    filename: &str,
) -> Result<ActionLine, ParseError> {
    let span = Span::from_pair(&pair);
    let mut actor = String::new();
    let mut actions = Vec::new();

    for inner in pair.into_inner() {
        match inner.as_rule() {
            Rule::id => {
                actor = inner.as_str().to_string();
            }
            Rule::actions => {
                actions = parse_actions(inner, filename)?;
            }
            _ => {}
        }
    }

    Ok(ActionLine {
        actor,
        actions,
        span,
    })
}

/// Parse continue_action_line.
pub(crate) fn parse_continue_action_line(
    pair: Pair<Rule>,
    filename: &str,
) -> Result<ContinueAction, ParseError> {
    let span = Span::from_pair(&pair);
    let mut actions = Vec::new();

    for inner in pair.into_inner() {
        if inner.as_rule() == Rule::actions {
            actions = parse_actions(inner, filename)?;
        }
    }

    Ok(ContinueAction { actions, span })
}

/// `「表示」` を読む。`noun` はエラー文言の頭に使う。
pub(crate) fn parse_label(
    pair: Pair<Rule>,
    filename: &str,
    noun: &str,
) -> Result<Vec<Action>, ParseError> {
    let text = pair.as_str();
    if text["「".len()..text.len() - "」".len()].contains('」') {
        return Err(syntax_error(
            filename,
            pair.line_col(),
            &format!(
                "{noun}の表示の字の中に 」 は書けません（文字列を渡す関数の呼び出しは、先に変数へ入れてください）"
            ),
        ));
    }
    parse_actions(pair, filename)
}

/// Parse actions.
pub(crate) fn parse_actions(pair: Pair<Rule>, filename: &str) -> Result<Vec<Action>, ParseError> {
    let mut actions = Vec::new();

    for inner in pair.into_inner() {
        let action_span = Span::from_pair(&inner);
        match inner.as_rule() {
            Rule::talk | Rule::choice_talk => {
                actions.push(Action::Talk {
                    text: inner.as_str().to_string(),
                    span: action_span,
                });
            }
            Rule::word_ref => {
                for id_inner in inner.into_inner() {
                    if id_inner.as_rule() == Rule::id {
                        actions.push(Action::WordRef {
                            name: id_inner.as_str().to_string(),
                            span: action_span,
                        });
                    }
                }
            }
            Rule::var_ref_local | Rule::var_ref_global => {
                if let Some((name, scope, fields)) = parse_var_ref(inner, filename)? {
                    actions.push(Action::VarRef {
                        name,
                        scope,
                        fields,
                        span: action_span,
                    });
                }
            }
            Rule::var_ref_property => {
                for id_inner in inner.into_inner() {
                    if id_inner.as_rule() == Rule::property_id {
                        actions.push(Action::VarRef {
                            name: id_inner.as_str().to_string(),
                            scope: VarScope::Property,
                            fields: Vec::new(),
                            span: action_span,
                        });
                    }
                }
            }
            Rule::fn_call_local | Rule::fn_call_global => {
                let scope = if inner.as_rule() == Rule::fn_call_global {
                    FnScope::Global
                } else {
                    FnScope::Local
                };
                let (name, args, fields) = parse_fn_call_inner(inner, filename)?;
                actions.push(Action::FnCall {
                    name,
                    args,
                    scope,
                    fields,
                    span: action_span,
                });
            }
            Rule::word_ref_dynamic => {
                if let Some((var_name, var_scope, fields)) = parse_dyn_name(inner, filename)? {
                    actions.push(Action::DynamicWordRef {
                        var_name,
                        var_scope,
                        fields,
                        span: action_span,
                    });
                }
            }
            Rule::fn_call_dynamic => {
                let call = parse_dyn_fn_call_inner(inner, filename)?;
                actions.push(Action::DynamicFnCall {
                    var_name: call.var_name,
                    var_scope: call.var_scope,
                    var_fields: call.var_fields,
                    args: call.args,
                    fields: call.fields,
                    span: action_span,
                });
            }
            Rule::link => {
                let mut target = String::new();
                let mut label = Vec::new();
                for part in inner.into_inner() {
                    match part.as_rule() {
                        Rule::id => target = part.as_str().to_string(),
                        Rule::choice_label => label = parse_label(part, filename, "リンク")?,
                        _ => {}
                    }
                }
                actions.push(Action::Link {
                    target,
                    label,
                    span: action_span,
                });
            }
            Rule::sakura_script => {
                actions.push(Action::SakuraScript {
                    script: inner.as_str().to_string(),
                    span: action_span,
                });
            }
            Rule::at_escape | Rule::dollar_escape | Rule::sakura_escape => {
                actions.push(Action::Escape {
                    sequence: inner.as_str().to_string(),
                    span: action_span,
                });
            }
            _ => {}
        }
    }

    Ok(actions)
}

/// Parse function call inner parts.
pub(crate) fn parse_fn_call_inner(
    pair: Pair<Rule>,
    filename: &str,
) -> Result<(String, Args, Vec<FieldKey>), ParseError> {
    let mut name = String::new();
    let mut args = Args::empty();
    let mut fields = Vec::new();

    for inner in pair.into_inner() {
        match inner.as_rule() {
            Rule::id => {
                name = inner.as_str().to_string();
            }
            Rule::args => {
                args = parse_args(inner, filename)?;
            }
            Rule::fields => {
                fields = parse_fields(inner, filename)?;
            }
            _ => {}
        }
    }

    Ok((name, args, fields))
}

/// 変数の名前・スコープ・欄の道筋。
pub(crate) type VarPath = (String, VarScope, Vec<FieldKey>);

/// `var_ref_local`・`var_ref_global`・`dyn_name_local`・`dyn_name_global` を読む。
///
/// 局所の名前は `var_ref_local` と同じ決まりで Local / Args(n) に分ける。
pub(crate) fn parse_var_ref(
    pair: Pair<Rule>,
    filename: &str,
) -> Result<Option<VarPath>, ParseError> {
    let fields = direct_fields(&pair, filename)?;
    let found = match pair.as_rule() {
        Rule::var_ref_global | Rule::dyn_name_global => pair
            .into_inner()
            .find(|id| id.as_rule() == Rule::id)
            .map(|id| (id.as_str().to_string(), VarScope::Global)),
        _ => parse_var_ref_local_inner(pair, filename)?,
    };
    Ok(found.map(|(name, scope)| (name, scope, fields)))
}

/// Extract the variable path from a pair containing `dyn_name_local` / `dyn_name_global`.
pub(crate) fn parse_dyn_name(
    pair: Pair<Rule>,
    filename: &str,
) -> Result<Option<VarPath>, ParseError> {
    match pair
        .into_inner()
        .find(|p| matches!(p.as_rule(), Rule::dyn_name_local | Rule::dyn_name_global))
    {
        Some(dyn_name) => parse_var_ref(dyn_name, filename),
        None => Ok(None),
    }
}

/// `pair` の直の子の `fields` を読む。無ければ空。
fn direct_fields(pair: &Pair<Rule>, filename: &str) -> Result<Vec<FieldKey>, ParseError> {
    match pair
        .clone()
        .into_inner()
        .find(|p| p.as_rule() == Rule::fields)
    {
        Some(fields) => parse_fields(fields, filename),
        None => Ok(Vec::new()),
    }
}

/// `fields` の欄の道筋。
pub(crate) fn parse_fields(pair: Pair<Rule>, filename: &str) -> Result<Vec<FieldKey>, ParseError> {
    pair.into_inner()
        .map(|key| {
            Ok(match key.as_rule() {
                Rule::field_num => FieldKey::Number(normalize_number_str(key.as_str())),
                Rule::field_var => {
                    // `global_marker` は黙る規則なので、`＄` の直後の字で見分ける
                    let global = key
                        .as_str()
                        .chars()
                        .nth(1)
                        .is_some_and(|c| c == '＊' || c == '*');
                    let (name, scope) = if global {
                        let name = key.into_inner().next().map_or("", |id| id.as_str());
                        (name.to_string(), VarScope::Global)
                    } else {
                        parse_var_ref_local_inner(key, filename)?
                            .unwrap_or((String::new(), VarScope::Local))
                    };
                    FieldKey::Var { name, scope }
                }
                _ => FieldKey::Name(key.as_str().to_string()),
            })
        })
        .collect()
}

/// `fn_call_dynamic` の中身。
pub(crate) struct DynFnCall {
    pub var_name: String,
    pub var_scope: VarScope,
    pub var_fields: Vec<FieldKey>,
    pub args: Args,
    pub fields: Vec<FieldKey>,
}

/// Parse `fn_call_dynamic`.
pub(crate) fn parse_dyn_fn_call_inner(
    pair: Pair<Rule>,
    filename: &str,
) -> Result<DynFnCall, ParseError> {
    // The grammar requires a dyn_name; the fallback mirrors parse_fn_call_inner's empty name.
    let (var_name, var_scope, var_fields) = parse_dyn_name(pair.clone(), filename)?.unwrap_or((
        String::new(),
        VarScope::Local,
        Vec::new(),
    ));
    let fields = direct_fields(&pair, filename)?;
    let args = match pair.into_inner().find(|p| p.as_rule() == Rule::args) {
        Some(args) => parse_args(args, filename)?,
        None => Args::empty(),
    };
    Ok(DynFnCall {
        var_name,
        var_scope,
        var_fields,
        args,
        fields,
    })
}

/// Parse args.
pub(crate) fn parse_args(pair: Pair<Rule>, filename: &str) -> Result<Args, ParseError> {
    let span = Span::from_pair(&pair);
    let mut items = Vec::new();

    for inner in pair.into_inner() {
        match inner.as_rule() {
            Rule::positional_arg | Rule::positional_arg_bare => {
                // Grammar: expr = term ~ bin*, where bin = bin_op ~ term
                // Since expr and bin are silent rules, we get term, op, term, op, term...
                if let Some(expr) = parse_expr_from_parts(inner, filename)? {
                    items.push(Arg::Positional(expr));
                }
            }
            Rule::key_arg | Rule::key_arg_bare => {
                let (key, value) = parse_key_arg(inner, filename)?;
                items.push(Arg::Keyword { key, value });
            }
            _ => {}
        }
    }

    Ok(Args { items, span })
}

/// Map a binary operator rule to its `BinOp`, or `None` for non-operator rules.
pub(crate) fn bin_op_from_rule(rule: Rule) -> Option<BinOp> {
    match rule {
        Rule::add_op => Some(BinOp::Add),
        Rule::sub_op => Some(BinOp::Sub),
        Rule::mul_op => Some(BinOp::Mul),
        Rule::div_op => Some(BinOp::Div),
        Rule::modulo_op => Some(BinOp::Mod),
        Rule::concat_op => Some(BinOp::Concat),
        _ => None,
    }
}

/// `pair` の子孫の二項演算子が MAX_EXPR_OPS を超えたら、
/// 超えた演算子の位置の SyntaxError を返す。
///
/// 式の鎖を組む前に呼び、深い木を作らせない。括弧と関数呼び出しの引数の中も同じ式として数える。
pub(crate) fn check_op_count(pair: &Pair<Rule>, filename: &str) -> Result<(), ParseError> {
    let mut ops = pair
        .clone()
        .into_inner()
        .flatten()
        .filter(|p| bin_op_from_rule(p.as_rule()).is_some());
    match ops.nth(MAX_EXPR_OPS) {
        Some(op) => Err(syntax_error(
            filename,
            op.line_col(),
            &format!("1 つの式の演算子が {MAX_EXPR_OPS} 個を超えています"),
        )),
        None => Ok(()),
    }
}

/// Parse an expression from parts (terms and binary operators).
/// Handles the case where expr = term ~ (bin_op ~ term)* expands into multiple pairs.
pub(crate) fn parse_expr_from_parts(
    pair: Pair<Rule>,
    filename: &str,
) -> Result<Option<Expr>, ParseError> {
    check_op_count(&pair, filename)?;
    let mut terms: Vec<Expr> = Vec::new();
    let mut operators: Vec<BinOp> = Vec::new();

    for expr_inner in pair.into_inner() {
        if let Some(op) = bin_op_from_rule(expr_inner.as_rule()) {
            operators.push(op);
        } else if let Some(term) = try_parse_expr(expr_inner, filename)? {
            terms.push(term);
        }
    }

    if terms.is_empty() {
        return Ok(None);
    }

    Ok(Some(build_left_assoc_expr(terms, operators)))
}

/// Parse key_arg.
pub(crate) fn parse_key_arg(
    pair: Pair<Rule>,
    filename: &str,
) -> Result<(String, Expr), ParseError> {
    check_op_count(&pair, filename)?;
    let mut key = String::new();
    let mut terms: Vec<Expr> = Vec::new();
    let mut operators: Vec<BinOp> = Vec::new();

    // key_arg は key_expr で包み、key_arg_bare は名前と項を直に持つ
    let kv_pairs: Vec<Pair<Rule>> = if pair.as_rule() == Rule::key_arg_bare {
        pair.into_inner().collect()
    } else {
        pair.into_inner()
            .filter(|inner| inner.as_rule() == Rule::key_expr)
            .flat_map(|inner| inner.into_inner())
            .collect()
    };
    for kv_inner in kv_pairs {
        match kv_inner.as_rule() {
            Rule::id => {
                if key.is_empty() {
                    key = kv_inner.as_str().to_string();
                }
            }
            rule => {
                if let Some(op) = bin_op_from_rule(rule) {
                    operators.push(op);
                } else if let Some(expr) = try_parse_expr(kv_inner, filename)? {
                    terms.push(expr);
                }
            }
        }
    }

    let value = if terms.is_empty() {
        Expr::BlankString
    } else {
        build_left_assoc_expr(terms, operators)
    };

    Ok((key, value))
}

/// Build a left-associative binary expression from terms and operators.
///
/// Callers guarantee `terms` is non-empty. Surplus operators or terms
/// (beyond the pairwise zip) are ignored, matching the grammar's
/// `term ~ (bin_op ~ term)*` shape.
pub(crate) fn build_left_assoc_expr(terms: Vec<Expr>, operators: Vec<BinOp>) -> Expr {
    let mut terms = terms.into_iter();
    let mut result = terms
        .next()
        .expect("build_left_assoc_expr requires at least one term");
    for (op, rhs) in operators.into_iter().zip(terms) {
        result = Expr::Binary {
            op,
            lhs: Box::new(result),
            rhs: Box::new(rhs),
        };
    }
    result
}

/// Try to parse an expression from a pair.
///
/// `Ok(None)` は「項にならない」。中の誤りは飲まずに `Err` で返す。
pub(crate) fn try_parse_expr(pair: Pair<Rule>, filename: &str) -> Result<Option<Expr>, ParseError> {
    let expr = match pair.as_rule() {
        Rule::number_literal => Some(match number_value(&pair, filename)? {
            Number::Integer(i) => Expr::Integer(i),
            Number::Float(f) => Expr::Float(f),
        }),
        Rule::string_contents => Some(Expr::String(pair.as_str().to_string())),
        Rule::string_blank => Some(Expr::BlankString),
        Rule::string_bare => Some(Expr::String(pair.as_str().to_string())),
        Rule::var_ref_local | Rule::var_ref_global => {
            parse_var_ref(pair, filename)?.map(|(name, scope, fields)| Expr::VarRef {
                name,
                scope,
                fields,
            })
        }
        Rule::var_ref_property => pair
            .into_inner()
            .find(|inner| inner.as_rule() == Rule::property_id)
            .map(|inner| Expr::VarRef {
                name: inner.as_str().to_string(),
                scope: VarScope::Property,
                fields: Vec::new(),
            }),
        Rule::fn_call_local | Rule::fn_call_global => {
            let scope = if pair.as_rule() == Rule::fn_call_global {
                FnScope::Global
            } else {
                FnScope::Local
            };
            let (name, args, fields) = parse_fn_call_inner(pair, filename)?;
            Some(Expr::FnCall {
                name,
                args,
                scope,
                fields,
            })
        }
        Rule::fn_call_dynamic => {
            // Explicit arm: the default arm would recurse into args and return the first argument
            let call = parse_dyn_fn_call_inner(pair, filename)?;
            Some(Expr::DynamicFnCall {
                var_name: call.var_name,
                var_scope: call.var_scope,
                var_fields: call.var_fields,
                args: call.args,
                fields: call.fields,
            })
        }
        Rule::paren_expr | Rule::paren_expr_bare => {
            parse_expr_from_parts(pair, filename)?.map(|e| Expr::Paren(Box::new(e)))
        }
        // 演算子は呼び出し元が bin_op_from_rule で先に分ける。項の位置に来る規則はすべて上で扱う
        rule => {
            return Err(syntax_error(
                filename,
                pair.line_col(),
                &format!("内部の誤り：式の項として扱えない規則 {rule:?}"),
            ));
        }
    };
    Ok(expr)
}

/// Extract variable name and scope from a `var_ref_local` pair.
///
/// Handles both named variables (`$var` → Local) and positional args (`$0` → Args(0)).
/// 0〜255 に収まらない番号は、番号の位置の構文の誤り。
fn parse_var_ref_local_inner(
    pair: Pair<Rule>,
    filename: &str,
) -> Result<Option<(String, VarScope)>, ParseError> {
    for var_id_pair in pair.into_inner() {
        if var_id_pair.as_rule() == Rule::var_id {
            for id_inner in var_id_pair.into_inner() {
                match id_inner.as_rule() {
                    Rule::id => {
                        return Ok(Some((id_inner.as_str().to_string(), VarScope::Local)));
                    }
                    Rule::digit_id => {
                        // 文法が数字だけを通すので、失敗は範囲の外だけ
                        let index = normalize_number_str(id_inner.as_str())
                            .parse::<u8>()
                            .map_err(|_| {
                                syntax_error(
                                    filename,
                                    id_inner.line_col(),
                                    &format!(
                                        "シーン引数の番号 {} は 0〜255 の範囲を超えています",
                                        id_inner.as_str()
                                    ),
                                )
                            })?;
                        return Ok(Some((id_inner.as_str().to_string(), VarScope::Args(index))));
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(None)
}
