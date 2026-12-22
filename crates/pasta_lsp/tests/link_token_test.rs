//! 台詞の中のリンク（`＠？飛び先「表示」`）のセマンティックトークンテスト

use pasta_lsp::analysis::{AnalysisEngine, AnalysisResult, token_type::*};

/// 行 `line`（0 始まり）のトークンを (start_char, length, token_type) で返す
fn line_tokens(result: &AnalysisResult, line: u32) -> Vec<(u32, u32, u32)> {
    let (mut at, mut start) = (0, 0);
    let mut found = Vec::new();
    for t in &result.tokens {
        if t.delta_line > 0 {
            at += t.delta_line;
            start = 0;
        }
        start += t.delta_start;
        if at == line && t.token_type != SCENE {
            found.push((start, t.length, t.token_type));
        }
    }
    found
}

/// `　さくら：` の後ろに `body` を書いた行の、本文のトークン（本文は 5 桁目から）
fn body_tokens(body: &str) -> Vec<(u32, u32, u32)> {
    let result = AnalysisEngine::analyze(&format!("＊挨拶\n　さくら：{body}\n"));
    assert!(
        result.diagnostics.is_empty(),
        "{body}: {:?}",
        result.diagnostics
    );
    let tokens = line_tokens(&result, 1);
    assert_eq!(tokens[..2], [(1, 3, ACTOR_NAME), (4, 1, OPERATOR)]);
    tokens[2..].to_vec()
}

#[test]
fn link_with_label_is_one_call_token() {
    assert_eq!(
        body_tokens("今日は＠？晴れ「天気」だね"),
        [(5, 3, TALK), (8, 8, CALL), (16, 2, TALK)]
    );
    assert_eq!(
        body_tokens("今日は@?晴れ「天気」だね"),
        [(5, 3, TALK), (8, 8, CALL), (16, 2, TALK)]
    );
}

#[test]
fn link_without_label_ends_before_separator() {
    assert_eq!(
        body_tokens("＠？晴れ　 だね"),
        [(5, 4, CALL), (11, 2, TALK)]
    );
    assert_eq!(body_tokens("＠？晴れ　"), [(5, 4, CALL)]);
    assert_eq!(body_tokens("＠？晴れ。だね"), [(5, 4, CALL), (9, 3, TALK)]);
}

#[test]
fn unclosed_or_empty_label_is_talk() {
    assert_eq!(body_tokens("＠？晴れ「天気"), [(5, 4, CALL), (9, 3, TALK)]);
    assert_eq!(body_tokens("＠？晴れ「」後"), [(5, 4, CALL), (9, 3, TALK)]);
}

#[test]
fn label_elements_keep_their_kinds() {
    assert_eq!(
        body_tokens("＠？次「あ＄x　い＠語 う＠f（１）＠＠＄＄え＠＄y」後"),
        [
            (5, 5, CALL),
            (10, 3, VARIABLE),
            (13, 1, CALL),
            (14, 3, WORD),
            (17, 1, CALL),
            (18, 5, WORD),
            (23, 2, ESCAPE),
            (25, 2, ESCAPE),
            (27, 1, CALL),
            (28, 3, WORD),
            (31, 1, CALL),
            (32, 1, TALK),
        ]
    );
    assert_eq!(
        body_tokens("＠？次「＄x」"),
        [(5, 4, CALL), (9, 2, VARIABLE), (11, 1, CALL)]
    );
}

#[test]
fn links_in_a_row_and_in_continuation_line() {
    assert_eq!(
        body_tokens("＠？晴れ「天」＠？雨　＠語"),
        [(5, 7, CALL), (12, 3, CALL), (16, 2, WORD)]
    );
    let result = AnalysisEngine::analyze("＊挨拶\n　さくら：前\n　　：＠？晴れ「天気」だね\n");
    let tokens = line_tokens(&result, 2);
    assert_eq!(tokens[tokens.len() - 2..], [(3, 8, CALL), (11, 2, TALK)]);
}

#[test]
fn surrogate_pairs_count_as_two_utf16_units() {
    assert_eq!(
        body_tokens("𠮷＠？𠮷野「𠮷＄𠮷」𠮷"),
        [
            (5, 2, TALK),
            (7, 8, CALL),
            (15, 3, VARIABLE),
            (18, 1, CALL),
            (19, 2, TALK),
        ]
    );
}

#[test]
fn positions_hold_after_a_broken_line() {
    for eol in ["\n", "\r\n"] {
        let source = [
            "壊れた行ですわ",
            "＊挨拶",
            "　さくら：前＠？次「あ＄x」後＠？雨　",
            "",
        ]
        .join(eol);
        let result = AnalysisEngine::analyze(&source);
        assert!(!result.diagnostics.is_empty());
        assert_eq!(
            line_tokens(&result, 2)[2..],
            [
                (5, 1, TALK),
                (6, 5, CALL),
                (11, 2, VARIABLE),
                (13, 1, CALL),
                (14, 1, TALK),
                (15, 3, CALL),
            ]
        );
    }
}
