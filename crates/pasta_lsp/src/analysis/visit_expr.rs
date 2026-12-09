//! AST visitor methods for semantic token generation: VarSet/expression tokenization.

use pasta_dsl::parser::ast::*;

use super::text_utils::*;
use super::token_types::*;

// ============================================================================
// AST Visitors (split impl on AnalysisEngine): VarSet / expression tokenization
// ============================================================================

impl super::AnalysisEngine {
    pub(super) fn visit_var_set(vs: &VarSet, source: &str, tokens: &mut Vec<RawToken>) {
        if !vs.span.is_valid() {
            return;
        }
        let line = vs.span.start_line;
        let (line_text, span_text, span_start_in_line) = Self::span_line_window(&vs.span, source);

        Self::tokenize_var_set_text(span_text, span_start_in_line, line, vs, tokens, line_text);
        push_trailing_comment(source, line, vs.span.end_byte, tokens);
    }

    /// Tokenize the text content of a VarSet line into fine-grained semantic tokens.
    fn tokenize_var_set_text(
        span_text: &str,
        base_offset: usize,
        line: usize,
        vs: &VarSet,
        tokens: &mut Vec<RawToken>,
        line_text: &str,
    ) {
        let line0 = (line - 1) as u32;
        let mut cursor = 0usize; // byte offset within span_text

        // Marker: ＄＊ or ＄ (variable marker with optional global prefix)
        //
        // 健全な var_set 行は必ずマーカーで始まる。span_text がどのマーカーでも
        // 始まらない場合、span がこの行に整合していない（部分パースのチャンク相対
        // span がフルソースの別行に当たった等）ため、安全に何も出さず打ち切る。
        // これを fallback で `$` 等にしてしまうと cursor が span_text 長を超え、
        // 後続の `span_text[cursor..]` がパニックする。
        let marker = match vs.scope {
            VarScope::Global => {
                if span_text.starts_with("＄＊") {
                    "＄＊"
                } else if span_text.starts_with("$*") {
                    "$*"
                } else if span_text.starts_with("＄") {
                    "＄"
                } else if span_text.starts_with("$") {
                    "$"
                } else {
                    return;
                }
            }
            _ => {
                if span_text.starts_with("＄") {
                    "＄"
                } else if span_text.starts_with("$") {
                    "$"
                } else {
                    return;
                }
            }
        };
        let marker_offset = base_offset + cursor;
        tokens.push(RawToken {
            line: line0,
            start_char: utf8_offset_to_utf16(line_text, marker_offset),
            length: utf8_len_to_utf16(marker),
            token_type: token_type::VARIABLE,
            modifiers: 0,
        });
        cursor += marker.len();

        // Variable name (skipped for var_set_none, where name is None)
        if let Some(name) = &vs.name
            && let Some(name_pos) = span_text[cursor..].find(name.as_str())
        {
            let name_start = cursor + name_pos;
            let name_offset = base_offset + name_start;
            let global_mod = if vs.scope == VarScope::Global {
                1 << 2
            } else {
                0
            };
            tokens.push(RawToken {
                line: line0,
                start_char: utf8_offset_to_utf16(line_text, name_offset),
                length: utf8_len_to_utf16(name),
                token_type: token_type::VARIABLE,
                modifiers: (1 << 1) | global_mod, // definition + optional global
            });
            cursor = name_start + name.len();
        }

        let remaining = &span_text[cursor..];
        let eq_char = if remaining.starts_with('＝') {
            Some(('＝', '＝'.len_utf8()))
        } else if remaining.starts_with('=') {
            Some(('=', 1))
        } else {
            None
        };
        if let Some((_, eq_len)) = eq_char {
            let eq_offset = base_offset + cursor;
            tokens.push(RawToken {
                line: line0,
                start_char: utf8_offset_to_utf16(line_text, eq_offset),
                length: utf8_len_to_utf16(&span_text[cursor..cursor + eq_len]),
                token_type: token_type::OPERATOR,
                modifiers: 0,
            });
            cursor += eq_len;
        }

        let rhs_text = &span_text[cursor..];
        let rhs_base = base_offset + cursor;
        Self::tokenize_expr_text(rhs_text, rhs_base, line0, &vs.value, tokens, line_text);
    }

    /// Tokenize the right-hand side of a variable assignment.
    fn tokenize_expr_text(
        text: &str,
        base_offset: usize,
        line: u32,
        value: &SetValue,
        tokens: &mut Vec<RawToken>,
        line_text: &str,
    ) {
        match value {
            SetValue::WordRef { name } => {
                let marker_and_name = format!("＠{}", name);
                let alt_marker = format!("@{}", name);
                if let Some(pos) = text
                    .find(&marker_and_name)
                    .or_else(|| text.find(&alt_marker))
                {
                    let found = if text[pos..].starts_with('＠') {
                        &marker_and_name
                    } else {
                        &alt_marker
                    };
                    let offset = base_offset + pos;
                    tokens.push(RawToken {
                        line,
                        start_char: utf8_offset_to_utf16(line_text, offset),
                        length: utf8_len_to_utf16(found),
                        token_type: token_type::WORD,
                        modifiers: 0,
                    });
                }
            }
            SetValue::Expr(expr) => {
                Self::tokenize_expr_recursive(text, base_offset, line, expr, tokens, line_text);
            }
            SetValue::DynamicWordRef {
                var_name,
                var_scope,
                fields,
            } => {
                if let Some(end) = Self::push_dynamic_ref_token(
                    text,
                    base_offset,
                    line,
                    var_name,
                    var_scope,
                    tokens,
                    line_text,
                ) {
                    Self::push_field_tokens(
                        text,
                        end,
                        base_offset,
                        line,
                        fields,
                        tokens,
                        line_text,
                    );
                }
            }
        }
    }

    /// Find `＠＄name` (full-width/half-width mixes, `＊` for global) in text and
    /// emit it as a WORD token. Returns the byte end of the reference within text.
    fn push_dynamic_ref_token(
        text: &str,
        base_offset: usize,
        line: u32,
        var_name: &str,
        var_scope: &VarScope,
        tokens: &mut Vec<RawToken>,
        line_text: &str,
    ) -> Option<usize> {
        let (start, end) = find_dynamic_ref(text, var_name, *var_scope == VarScope::Global)?;
        tokens.push(RawToken {
            line,
            start_char: utf8_offset_to_utf16(line_text, base_offset + start),
            length: utf8_len_to_utf16(&text[start..end]),
            token_type: token_type::WORD,
            modifiers: 0,
        });
        Some(end)
    }

    /// `from` 以降に続く表の道筋を、キーごとの VARIABLE トークンにして、道筋の終わりを返す。
    fn push_field_tokens(
        text: &str,
        from: usize,
        base_offset: usize,
        line: u32,
        fields: &[FieldKey],
        tokens: &mut Vec<RawToken>,
        line_text: &str,
    ) -> usize {
        let mut end = from;
        for (s, e) in field_path_spans(&text[from..], fields) {
            tokens.push(RawToken {
                line,
                start_char: utf8_offset_to_utf16(line_text, base_offset + from + s),
                length: utf8_len_to_utf16(&text[from + s..from + e]),
                token_type: token_type::VARIABLE,
                modifiers: 0,
            });
            end = from + e;
        }
        end
    }

    /// Recursively tokenize an Expr by scanning the source text.
    /// Since Expr variants don't carry span info, we scan the text to find each sub-expression.
    fn tokenize_expr_recursive(
        text: &str,
        base_offset: usize,
        line: u32,
        expr: &Expr,
        tokens: &mut Vec<RawToken>,
        line_text: &str,
    ) {
        match expr {
            Expr::Integer(_) | Expr::Float(_) => {
                if let Some((start, end)) = find_number_literal(text) {
                    let offset = base_offset + start;
                    let num_text = &text[start..end];
                    tokens.push(RawToken {
                        line,
                        start_char: utf8_offset_to_utf16(line_text, offset),
                        length: utf8_len_to_utf16(num_text),
                        token_type: token_type::NUMBER,
                        modifiers: 0,
                    });
                }
            }
            Expr::String(s) => {
                if let Some(pos) = text.find(s.as_str()) {
                    let offset = base_offset + pos;
                    tokens.push(RawToken {
                        line,
                        start_char: utf8_offset_to_utf16(line_text, offset),
                        length: utf8_len_to_utf16(s),
                        token_type: token_type::TALK,
                        modifiers: 0,
                    });
                }
            }
            Expr::BlankString => {}
            Expr::VarRef {
                name,
                scope,
                fields,
            } => {
                let patterns = match scope {
                    VarScope::Global => vec![format!("＄＊{}", name), format!("$*{}", name)],
                    VarScope::Args(_) => vec![format!("＄{}", name), format!("${}", name)],
                    VarScope::Local => vec![format!("＄{}", name), format!("${}", name)],
                    VarScope::Property => vec![format!("＄％{}", name), format!("$%{}", name)],
                };
                for pat in &patterns {
                    if let Some(pos) = text.find(pat.as_str()) {
                        let offset = base_offset + pos;
                        tokens.push(RawToken {
                            line,
                            start_char: utf8_offset_to_utf16(line_text, offset),
                            length: utf8_len_to_utf16(pat),
                            token_type: token_type::VARIABLE,
                            modifiers: 0,
                        });
                        let after = pos + pat.len();
                        Self::push_field_tokens(
                            text,
                            after,
                            base_offset,
                            line,
                            fields,
                            tokens,
                            line_text,
                        );
                        break;
                    }
                }
            }
            Expr::FnCall {
                name,
                scope,
                fields,
                ..
            } => {
                let patterns = match scope {
                    FnScope::Global => vec![format!("＠＊{}", name), format!("@*{}", name)],
                    FnScope::Local => vec![format!("＠{}", name), format!("@{}", name)],
                };
                for pat in &patterns {
                    if let Some(pos) = text.find(pat.as_str()) {
                        let fn_offset = base_offset + pos;
                        tokens.push(RawToken {
                            line,
                            start_char: utf8_offset_to_utf16(line_text, fn_offset),
                            length: utf8_len_to_utf16(pat),
                            token_type: token_type::WORD,
                            modifiers: 0,
                        });
                        let after_name = pos + pat.len();
                        let after_args = Self::tokenize_args_text(
                            &text[after_name..],
                            base_offset + after_name,
                            line,
                            expr,
                            tokens,
                            line_text,
                        )
                        .map_or(after_name, |e| after_name + e);
                        Self::push_field_tokens(
                            text,
                            after_args,
                            base_offset,
                            line,
                            fields,
                            tokens,
                            line_text,
                        );
                        break;
                    }
                }
            }
            Expr::Paren(inner) => {
                if let Some(paren_pos) = find_open_paren(text) {
                    let paren_len = Self::push_char_op_token(
                        text,
                        paren_pos,
                        base_offset,
                        line,
                        tokens,
                        line_text,
                    );
                    let inner_start = paren_pos + paren_len;
                    let close_pos = find_close_paren(text, inner_start);
                    let inner_text = if let Some(cp) = close_pos {
                        &text[inner_start..cp]
                    } else {
                        &text[inner_start..]
                    };
                    Self::tokenize_expr_recursive(
                        inner_text,
                        base_offset + inner_start,
                        line,
                        inner,
                        tokens,
                        line_text,
                    );
                    if let Some(cp) = close_pos {
                        Self::push_char_op_token(text, cp, base_offset, line, tokens, line_text);
                    }
                }
            }
            Expr::Binary { .. } => {
                Self::tokenize_chain(text, base_offset, line, expr, tokens, line_text);
            }
            Expr::DynamicFnCall {
                var_name,
                var_scope,
                var_fields,
                fields,
                ..
            } => {
                if let Some(end) = Self::push_dynamic_ref_token(
                    text,
                    base_offset,
                    line,
                    var_name,
                    var_scope,
                    tokens,
                    line_text,
                ) {
                    let end = Self::push_field_tokens(
                        text,
                        end,
                        base_offset,
                        line,
                        var_fields,
                        tokens,
                        line_text,
                    );
                    if let Some(e) = Self::tokenize_args_text(
                        &text[end..],
                        base_offset + end,
                        line,
                        expr,
                        tokens,
                        line_text,
                    ) {
                        Self::push_field_tokens(
                            text,
                            end + e,
                            base_offset,
                            line,
                            fields,
                            tokens,
                            line_text,
                        );
                    }
                }
            }
        }
    }

    /// Tokenize a binary chain: flatten the left spine into n+1 terms and n
    /// operators, then match them to the operator positions found by one
    /// left-to-right scan of the text. On a count mismatch the whole text is
    /// emitted as a single token.
    fn tokenize_chain(
        text: &str,
        base_offset: usize,
        line: u32,
        expr: &Expr,
        tokens: &mut Vec<RawToken>,
        line_text: &str,
    ) {
        // Left spine: rhs terms are collected right to left.
        let mut terms = Vec::new();
        let mut head = expr;
        while let Expr::Binary { lhs, rhs, .. } = head {
            terms.push(rhs.as_ref());
            head = lhs;
        }
        terms.push(head);
        terms.reverse();

        let ops = find_chain_ops(text);
        if ops.len() + 1 != terms.len() {
            if !text.trim().is_empty() {
                tokens.push(RawToken {
                    line,
                    start_char: utf8_offset_to_utf16(line_text, base_offset),
                    length: utf8_len_to_utf16(text),
                    token_type: token_type::VARIABLE,
                    modifiers: 0,
                });
            }
            return;
        }

        let mut term_start = 0;
        for (term, &(op_pos, op_len)) in terms.iter().zip(&ops) {
            Self::tokenize_expr_recursive(
                &text[term_start..op_pos],
                base_offset + term_start,
                line,
                term,
                tokens,
                line_text,
            );
            tokens.push(RawToken {
                line,
                start_char: utf8_offset_to_utf16(line_text, base_offset + op_pos),
                length: utf8_len_to_utf16(&text[op_pos..op_pos + op_len]),
                token_type: token_type::OPERATOR,
                modifiers: 0,
            });
            term_start = op_pos + op_len;
        }
        Self::tokenize_expr_recursive(
            &text[term_start..],
            base_offset + term_start,
            line,
            terms[ops.len()],
            tokens,
            line_text,
        );
    }

    /// Tokenize arguments inside parentheses of a function call; returns the byte end of the closing paren.
    fn tokenize_args_text(
        text: &str,
        base_offset: usize,
        line: u32,
        fn_expr: &Expr,
        tokens: &mut Vec<RawToken>,
        line_text: &str,
    ) -> Option<usize> {
        if let Expr::FnCall { args, .. } | Expr::DynamicFnCall { args, .. } = fn_expr {
            // Find opening paren
            if let Some(paren_pos) = find_open_paren(text) {
                let paren_len =
                    Self::push_char_op_token(text, paren_pos, base_offset, line, tokens, line_text);

                let inner_start = paren_pos + paren_len;
                let close_pos = find_close_paren(text, inner_start);
                let args_text = if let Some(cp) = close_pos {
                    &text[inner_start..cp]
                } else {
                    &text[inner_start..]
                };

                let mut arg_cursor = 0usize;
                for arg in &args.items {
                    let arg_expr = match arg {
                        Arg::Positional(e) => e,
                        Arg::Keyword { value, .. } => value,
                    };
                    let remaining = &args_text[arg_cursor..];
                    let skip = remaining
                        .find(|c: char| !c.is_whitespace() && c != '、' && c != ',')
                        .unwrap_or(0);
                    let arg_text_start = arg_cursor + skip;
                    let arg_remaining = &args_text[arg_text_start..];
                    let arg_end = find_arg_end(arg_remaining);
                    let arg_slice = &args_text[arg_text_start..arg_text_start + arg_end];
                    Self::tokenize_expr_recursive(
                        arg_slice,
                        base_offset + inner_start + arg_text_start,
                        line,
                        arg_expr,
                        tokens,
                        line_text,
                    );
                    arg_cursor = arg_text_start + arg_end;
                }

                if let Some(cp) = close_pos {
                    let len =
                        Self::push_char_op_token(text, cp, base_offset, line, tokens, line_text);
                    return Some(cp + len);
                }
            }
        }
        None
    }
}
