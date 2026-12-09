//! 二項連鎖のセマンティックトークン生成テスト
//!
//! 連鎖を平らにして式のテキストを左から 1 回走査し、演算子を正しい位置の
//! `OPERATOR` トークンとして出すことを確かめる。

use pasta_lsp::analysis::{AnalysisEngine, token_type};

/// Decode delta-encoded tokens into (line, start_char, length, token_type).
fn decode_tokens(result: &pasta_lsp::analysis::AnalysisResult) -> Vec<(u32, u32, u32, u32)> {
    let mut decoded = Vec::new();
    let mut line = 0u32;
    let mut char_offset = 0u32;
    for t in &result.tokens {
        if t.delta_line > 0 {
            line += t.delta_line;
            char_offset = t.delta_start;
        } else {
            char_offset += t.delta_start;
        }
        decoded.push((line, char_offset, t.length, t.token_type));
    }
    decoded
}

/// `　＄ｘ＝{rhs}` を解析し、右辺（列 4 以降）のトークンを返す。
fn rhs_tokens(rhs: &str) -> Vec<(u32, u32, u32)> {
    let source = format!("＊挨拶\n　＄ｘ＝{rhs}\n　Alice：や\n");
    let result = AnalysisEngine::analyze(&source);
    assert!(
        result.diagnostics.is_empty(),
        "パースエラーなし: {:?}",
        result.diagnostics
    );
    decode_tokens(&result)
        .into_iter()
        .filter(|t| t.0 == 1 && t.1 >= 4)
        .map(|t| (t.1, t.2, t.3))
        .collect()
}

/// 右辺の OPERATOR トークンの列位置。
fn operator_cols(rhs: &str) -> Vec<u32> {
    rhs_tokens(rhs)
        .into_iter()
        .filter(|t| t.2 == token_type::OPERATOR)
        .map(|t| t.0)
        .collect()
}

#[test]
fn test_same_op_chain() {
    // １＋２＋３: 両方の ＋ が演算子、３ つの数値も各項として出る。
    let vt = rhs_tokens("１＋２＋３");
    assert_eq!(
        vt,
        vec![
            (4, 1, token_type::NUMBER),
            (5, 1, token_type::OPERATOR),
            (6, 1, token_type::NUMBER),
            (7, 1, token_type::OPERATOR),
            (8, 1, token_type::NUMBER),
        ]
    );
}

#[test]
fn test_op_inside_string_literal_is_not_operator() {
    // 「A＋B」＋＄ｙ: 文字列の中の ＋ は演算子でない。
    assert_eq!(operator_cols("「A＋B」＋＄ｙ"), vec![9]);
}

#[test]
fn test_global_marker_is_not_operator() {
    // ＄＊ｇ＊２: ＄ の直後の ＊ はマーカー。
    let vt = rhs_tokens("＄＊ｇ＊２");
    assert_eq!(
        vt,
        vec![
            (4, 3, token_type::VARIABLE),
            (7, 1, token_type::OPERATOR),
            (8, 1, token_type::NUMBER),
        ]
    );
}

#[test]
fn test_unary_minus_belongs_to_term() {
    // １－－２: 2 つ目の － は項の先頭（負号）。
    assert_eq!(operator_cols("１－－２"), vec![5]);
}

#[test]
fn test_multiply_divide_signs() {
    // ２×３÷４: 文法の × ÷ も演算子。
    assert_eq!(operator_cols("２×３÷４"), vec![5, 7]);
}

#[test]
fn test_mixed_ops_with_paren() {
    // （１＋２）＊３－４: 括弧内の ＋ も括弧内の連鎖として出る。
    assert_eq!(operator_cols("（１＋２）＊３－４"), vec![4, 6, 8, 9, 11]);
}

#[test]
fn test_count_mismatch_falls_back_to_single_token() {
    // ＄％a(＋１: プロパティ名の括弧が閉じず ＋ が深さ 1 になり、演算子が
    // 見つからない。落ちずに式全体を 1 トークンで出す。
    assert_eq!(rhs_tokens("＄％a(＋１"), vec![(4, 6, token_type::VARIABLE)]);
}

#[test]
fn test_half_width_digit_chain() {
    // 1＋2＋3: 半角数字でも両方の ＋ が演算子。
    assert_eq!(operator_cols("1＋2＋3"), vec![5, 7]);
}

#[test]
fn test_concat_chain() {
    // 「合計」＆＄ｎ＆「個」: 両方の ＆ が演算子。
    let vt = rhs_tokens("「合計」＆＄ｎ＆「個」");
    assert_eq!(
        vt.iter()
            .filter(|t| t.2 == token_type::OPERATOR)
            .map(|t| (t.0, t.1))
            .collect::<Vec<_>>(),
        vec![(8, 1), (11, 1)]
    );
    assert!(vt.contains(&(9, 2, token_type::VARIABLE)), "{vt:?}");
}

#[test]
fn test_concat_half_width() {
    // 「a」&＄ｘ: 半角 & も演算子。
    assert_eq!(operator_cols("「a」&＄ｘ"), vec![7]);
}

#[test]
fn test_concat_inside_string_literal_is_not_operator() {
    // 「A＆B」＆＄ｘ: 文字列の中の ＆ は演算子でない。
    assert_eq!(operator_cols("「A＆B」＆＄ｘ"), vec![9]);
}

#[test]
fn test_concat_after_paren() {
    // （1＋2）＆「x」: 括弧内の ＋ と括弧の後の ＆ が演算子。
    assert_eq!(operator_cols("（1＋2）＆「x」"), vec![4, 6, 8, 9]);
}

#[test]
fn test_attribute_marker_stays_decorator() {
    // 行頭の属性 ＆ は AST 由来の DECORATOR のまま、式の ＆ だけが OPERATOR。
    let source = "＆author：Test\n＊挨拶\n　＄ｘ＝「a」＆「b」\n　Alice：や\n";
    let result = AnalysisEngine::analyze(source);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    let tokens = decode_tokens(&result);
    assert!(
        tokens.contains(&(0, 0, 12, token_type::DECORATOR)),
        "{tokens:?}"
    );
    assert!(
        !tokens
            .iter()
            .any(|t| t.0 == 0 && t.3 == token_type::OPERATOR),
        "{tokens:?}"
    );
    assert!(
        tokens.contains(&(2, 7, 1, token_type::OPERATOR)),
        "{tokens:?}"
    );
}

// ============================================================================
// 表の記法（＾）
// ============================================================================

fn variables(rhs: &str) -> Vec<(u32, u32)> {
    rhs_tokens(rhs)
        .into_iter()
        .filter(|t| t.2 == token_type::VARIABLE)
        .map(|t| (t.0, t.1))
        .collect()
}

#[test]
fn test_table_path_name_and_number_continue_variable() {
    assert_eq!(variables("＄一覧＾１＾表題"), vec![(4, 3), (7, 2), (9, 3)]);
    assert_eq!(variables("＄＊一覧^1^表題"), vec![(4, 4), (8, 2), (10, 3)]);
}

#[test]
fn test_table_path_key_variable_is_variable() {
    assert_eq!(
        variables("＄一覧＾＄番号＾表題"),
        vec![(4, 3), (7, 4), (11, 3)]
    );
    assert_eq!(variables("＄一覧＾＄＊番号"), vec![(4, 3), (7, 5)]);
}

#[test]
fn test_table_path_after_fn_call_and_dynamic_call() {
    let vt = rhs_tokens("＠スロット情報（１）＾表題");
    assert_eq!(
        vt.last().copied(),
        Some((14, 3, token_type::VARIABLE)),
        "{vt:?}"
    );
    let vt = rhs_tokens("＠＄ｆ＾名（１）＾表題");
    assert!(vt.contains(&(7, 2, token_type::VARIABLE)), "{vt:?}");
    assert!(vt.contains(&(12, 3, token_type::VARIABLE)), "{vt:?}");
}

#[test]
fn test_table_path_after_dynamic_word_ref() {
    assert_eq!(
        rhs_tokens("＠＄ｘ＾表題")
            .into_iter()
            .filter(|t| t.2 == token_type::VARIABLE)
            .map(|t| (t.0, t.1))
            .collect::<Vec<_>>(),
        vec![(7, 3)]
    );
}
