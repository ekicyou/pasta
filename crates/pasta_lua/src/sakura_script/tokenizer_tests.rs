use super::*;

fn default_config() -> TalkConfig {
    TalkConfig::default()
}

#[test]
fn test_shows_text() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let shows = |s: &str| tokenizer.tokenize(s)[0].shows_text();
    for t in [
        "あ",
        "、",
        r"\\",
        r"\%",
        r"\_?a\_?",
        r"\_!a\_!",
        r"\_u[0x01]",
        r"\_m[0x01]",
        r"\&[amp]",
    ] {
        assert!(shows(t), "{t}");
    }
    for t in [
        r"\s[5]",
        r"\_w[500]",
        r"\n",
        r"\_?\_?",
        r"\_?abc",
        r"\_?[abc]",
        r"\_![x]",
        r"\h",
    ] {
        assert!(!shows(t), "{t}");
    }
}

#[test]
fn test_tokenize_cue_slot() {
    let slot = "\\![\u{1f}cue,12]";
    let tokens = kinds_texts(&format!("あ{slot}。"));
    assert_eq!(tokens[1], (TokenKind::CueSlot, slot.to_string()));
    assert_eq!(tokens[2].0, TokenKind::Period);
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    assert!(!tokenizer.tokenize(slot)[0].shows_text());
    for t in [
        r"\![cue,1]",
        "\\![\u{1f}cue,]",
        "\\![\u{1f}cue,1a]",
        "\\![\u{1f}cue,1,2]",
    ] {
        assert_eq!(kinds_texts(t)[0].0, TokenKind::SakuraScript, "{t:?}");
    }
}

#[test]
fn lone_cluster_chars_never_join_their_neighbours() {
    let slow = |s: &str| s.graphemes(true).next().unwrap_or(s).len();
    let lone: Vec<char> = ('\0'..=char::MAX)
        .filter(|&c| lone_cluster_char(c))
        .collect();
    assert!(lone.len() > 20000);
    for &c in &lone {
        for next in ['a', 'あ'] {
            let s = format!("{c}{next}");
            assert_eq!(slow(&s), c.len_utf8(), "{s:?}");
        }
        for prev in ['a', '\u{301}', '\u{200D}', '\u{1F1EF}', '\u{1100}'] {
            let s = format!("{prev}{c}");
            assert_eq!(slow(&s), prev.len_utf8(), "{s:?}");
        }
    }
    for s in ["a\u{301}b", "あ\u{3099}", "ｶﾞ", "a\u{200D}b", "e\u{301}"] {
        assert_eq!(next_cluster(s).len(), slow(s), "{s:?}");
    }
}

#[test]
fn test_classify_priority_and_first_code_point() {
    let config = TalkConfig {
        chars_comma: "、x".into(),
        chars_strong: "x".into(),
        chars_leader: "e\u{301}".into(),
        ..default_config()
    };
    let sets = CharSets::from_config(&config);
    assert_eq!(sets.classify("x"), TokenKind::Comma);
    assert_eq!(sets.classify("e\u{301}"), TokenKind::Leader);
    assert_eq!(sets.classify("、\u{301}"), TokenKind::Comma);
    assert_eq!(sets.classify("\u{301}"), TokenKind::Leader);
    assert_eq!(sets.classify(""), TokenKind::General);
    let tokenizer = Tokenizer::new(&config).unwrap();
    let mut out = vec![TokenRef {
        kind: TokenKind::General,
        text: "keep",
    }];
    tokenizer.tokenize_into(r"\hx\あ", &mut out);
    let got: Vec<_> = out.iter().map(|t| (t.kind.clone(), t.text)).collect();
    assert_eq!(
        got,
        [
            (TokenKind::General, "keep"),
            (TokenKind::SakuraScript, r"\h"),
            (TokenKind::Comma, "x"),
            (TokenKind::General, r"\"),
            (TokenKind::General, "あ"),
        ]
    );
}

#[test]
fn test_tokenize_general_text() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize("こんにちは");

    assert_eq!(tokens.len(), 5);
    for token in &tokens {
        assert_eq!(token.kind, TokenKind::General);
    }
}

#[test]
fn test_tokenize_sakura_script_tag() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize(r"\h\s[0]こんにちは");

    assert_eq!(tokens.len(), 7); // \h, \s[0], こ, ん, に, ち, は
    assert_eq!(tokens[0].kind, TokenKind::SakuraScript);
    assert_eq!(tokens[0].text, r"\h");
    assert_eq!(tokens[1].kind, TokenKind::SakuraScript);
    assert_eq!(tokens[1].text, r"\s[0]");
}

#[test]
fn test_tokenize_period() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize("。．.");

    assert_eq!(tokens.len(), 3);
    for token in &tokens {
        assert_eq!(token.kind, TokenKind::Period);
    }
}

#[test]
fn test_tokenize_comma() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize("、，,");

    assert_eq!(tokens.len(), 3);
    for token in &tokens {
        assert_eq!(token.kind, TokenKind::Comma);
    }
}

#[test]
fn test_tokenize_strong() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize("！？!?");

    assert_eq!(tokens.len(), 4);
    for token in &tokens {
        assert_eq!(token.kind, TokenKind::Strong);
    }
}

#[test]
fn test_tokenize_leader() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize("・‥…");

    assert_eq!(tokens.len(), 3);
    for token in &tokens {
        assert_eq!(token.kind, TokenKind::Leader);
    }
}

#[test]
fn test_tokenize_line_prohibited() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();

    // Line start prohibited
    let tokens = tokenizer.tokenize("」』");
    assert_eq!(tokens[0].kind, TokenKind::LineStartProhibited);
    assert_eq!(tokens[1].kind, TokenKind::LineStartProhibited);

    // Line end prohibited
    let tokens = tokenizer.tokenize("「『");
    assert_eq!(tokens[0].kind, TokenKind::LineEndProhibited);
    assert_eq!(tokens[1].kind, TokenKind::LineEndProhibited);
}

#[test]
fn test_tokenize_mixed() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize(r"\hこんにちは。");

    assert_eq!(tokens.len(), 7); // \h, こ, ん, に, ち, は, 。
    assert_eq!(tokens[0].kind, TokenKind::SakuraScript);
    assert_eq!(tokens[6].kind, TokenKind::Period);
}

#[test]
fn test_tokenize_complex_tag() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize(r"\_w[500]テスト");

    assert_eq!(tokens[0].kind, TokenKind::SakuraScript);
    assert_eq!(tokens[0].text, r"\_w[500]");
}

#[test]
fn test_tokenize_unicode_preservation() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize("が"); // Single hiragana with dakuten

    // Note: 'が' is a single char in NFC form
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].text, "が");
}

#[test]
fn test_tokenize_empty_string() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize("");

    assert!(tokens.is_empty());
}

#[test]
fn test_tokenize_consecutive_punctuation() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize("」」」！？。、");

    assert_eq!(tokens.len(), 7);
    assert_eq!(tokens[0].kind, TokenKind::LineStartProhibited);
    assert_eq!(tokens[1].kind, TokenKind::LineStartProhibited);
    assert_eq!(tokens[2].kind, TokenKind::LineStartProhibited);
    assert_eq!(tokens[3].kind, TokenKind::Strong);
    assert_eq!(tokens[4].kind, TokenKind::Strong);
    assert_eq!(tokens[5].kind, TokenKind::Period);
    assert_eq!(tokens[6].kind, TokenKind::Comma);
}

// ====================================================================
// 5文字記号タグ（-+*?&）のトークナイズテスト
// ====================================================================

#[test]
fn test_tokenize_symbol_tag_hyphen() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize(r"\-");

    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].kind, TokenKind::SakuraScript);
    assert_eq!(tokens[0].text, r"\-");
}

#[test]
fn test_tokenize_symbol_tag_plus() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize(r"\+");

    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].kind, TokenKind::SakuraScript);
    assert_eq!(tokens[0].text, r"\+");
}

#[test]
fn test_tokenize_symbol_tag_asterisk() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize(r"\*");

    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].kind, TokenKind::SakuraScript);
    assert_eq!(tokens[0].text, r"\*");
}

#[test]
fn test_tokenize_symbol_tag_underscore_question() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize(r"\_?");

    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].kind, TokenKind::SakuraScript);
    assert_eq!(tokens[0].text, r"\_?");
}

#[test]
fn test_tokenize_symbol_tag_ampersand() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize(r"\&[ID]");

    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].kind, TokenKind::SakuraScript);
    assert_eq!(tokens[0].text, r"\&[ID]");
}

#[test]
fn test_tokenize_symbol_tag_mixed_text() {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    let tokens = tokenizer.tokenize(r"こんにちは\-。");

    // こ, ん, に, ち, は, \-, 。 = 7 tokens
    assert_eq!(tokens.len(), 7);
    assert_eq!(tokens[0].kind, TokenKind::General); // こ
    assert_eq!(tokens[1].kind, TokenKind::General); // ん
    assert_eq!(tokens[2].kind, TokenKind::General); // に
    assert_eq!(tokens[3].kind, TokenKind::General); // ち
    assert_eq!(tokens[4].kind, TokenKind::General); // は
    assert_eq!(tokens[5].kind, TokenKind::SakuraScript); // \-
    assert_eq!(tokens[5].text, r"\-");
    assert_eq!(tokens[6].kind, TokenKind::Period); // 。
}

// ====================================================================
// `\\`（エスケープされた `\`）を 1 単位として読む
// ====================================================================

fn kinds_texts(input: &str) -> Vec<(TokenKind, String)> {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    tokenizer
        .tokenize(input)
        .into_iter()
        .map(|t| (t.kind, t.text))
        .collect()
}

fn sakura(text: &str) -> (TokenKind, String) {
    (TokenKind::SakuraScript, text.to_string())
}

fn general(text: &str) -> (TokenKind, String) {
    (TokenKind::General, text.to_string())
}

#[test]
fn test_tokenize_escaped_backslash_before_tag_chars() {
    // `C:\\new` は `\\` ＋ `new`（`\new` のタグにならない）
    assert_eq!(
        kinds_texts(r"C:\\new"),
        vec![
            general("C"),
            (TokenKind::LineStartProhibited, ":".to_string()),
            sakura(r"\\"),
            general("n"),
            general("e"),
            general("w"),
        ]
    );
}

#[test]
fn test_tokenize_escaped_backslash_at_line_end() {
    assert_eq!(kinds_texts(r"あ\\"), vec![general("あ"), sakura(r"\\")]);
    // 終端の `\e` と並んでも壊れない
    assert_eq!(
        kinds_texts(r"あ\\\e"),
        vec![general("あ"), sakura(r"\\"), sakura(r"\e")]
    );
}

#[test]
fn test_tokenize_double_escaped_backslash() {
    assert_eq!(kinds_texts(r"\\\\"), vec![sakura(r"\\"), sakura(r"\\")]);
}

#[test]
fn test_tokenize_escaped_backslash_then_newline_tag() {
    assert_eq!(kinds_texts(r"\\\n"), vec![sakura(r"\\"), sakura(r"\n")]);
}

#[test]
fn test_tokenize_escaped_backslash_then_surface_text() {
    // `\\s[0]` は `\\` ＋ 平文 `s[0]`（表情タグではない）
    assert_eq!(
        kinds_texts(r"\\s[0]"),
        vec![
            sakura(r"\\"),
            general("s"),
            (TokenKind::LineEndProhibited, "[".to_string()),
            general("0"),
            (TokenKind::LineStartProhibited, "]".to_string()),
        ]
    );
    // エスケープの後の本物のタグはタグのまま
    assert_eq!(
        kinds_texts(r"\\\s[0]"),
        vec![sakura(r"\\"), sakura(r"\s[0]")]
    );
}

#[test]
fn test_tokenize_existing_tags_unchanged() {
    assert_eq!(
        kinds_texts(r"\h\s[0]\_w[500]\![open,inputbox]\-\+\*\_?\&[ID]\n\w8\e"),
        vec![
            sakura(r"\h"),
            sakura(r"\s[0]"),
            sakura(r"\_w[500]"),
            sakura(r"\![open,inputbox]"),
            sakura(r"\-"),
            sakura(r"\+"),
            sakura(r"\*"),
            sakura(r"\_?"),
            sakura(r"\&[ID]"),
            sakura(r"\n"),
            sakura(r"\w8"),
            sakura(r"\e"),
        ]
    );
}

// ====================================================================
// SSP にそろえたタグの読み取り
// ====================================================================

/// 一致（`SakuraScript`）を `〔〕` で囲み、それ以外の文字はそのまま並べる
fn read(input: &str) -> String {
    let tokenizer = Tokenizer::new(&default_config()).unwrap();
    tokenizer
        .tokenize(input)
        .into_iter()
        .map(|t| match t.kind {
            TokenKind::SakuraScript => format!("〔{}〕", t.text),
            _ => t.text,
        })
        .collect()
}

#[test]
fn test_tag_pattern_table() {
    #[rustfmt::skip]
        let cases: &[(&str, &str)] = &[
            // 名前は `_` 0〜2 個 ＋ 1 文字、数字付きの形は引数を取らない
            (r"\nHello", r"〔\n〕Hello"),
            (r"\n!?", r"〔\n〕!?"),
            (r"\w9OK", r"〔\w9〕OK"),
            (r"\w0", r"〔\w〕0"),
            (r"\s12", r"〔\s1〕2"),
            (r"\s3[x]", r"〔\s3〕[x]"),
            (r"\_w[100]", r"〔\_w[100]〕"),
            (r"\__w[1]", r"〔\__w[1]〕"),
            (r"\-\+\*", r"〔\-〕〔\+〕〔\*〕"),
            (r"\&[amp]", r"〔\&[amp]〕"),
            // 単位にならない `\`
            (r"\_", r"\_"),
            (r"\___a", r"\___a"),
            (r"\あ", r"\あ"),
            (r"あ\", r"あ\"),
            // 引数のエスケープと先頭の引用
            (r#"\![raise,X,"a]b"]"#, r#"〔\![raise,X,"a]b"]〕"#),
            (r"\q[a\]b,X]", r"〔\q[a\]b,X]〕"),
            (r#"\![a,"b""c]d"]e"#, r#"〔\![a,"b""c]d"]〕e"#),
            (r#"\![call,ghost,"the ""Name"""]"#, r#"〔\![call,ghost,"the ""Name"""]〕"#),
            (r#"\q[5"x,OnX]"#, r#"〔\q[5"x,OnX]〕"#),
            (r#"\![raise,X,a"]b]"#, r#"〔\![raise,X,a"]〕b]"#),
            (r#"\q["a]b"c,X]z"#, r#"〔\q["a]b"c,X]〕z"#),
            (r#"\q[a\,"b]c"]"#, r#"〔\q[a\,"b]〕c"]"#),
            // 閉じない引数・引用は名前までがタグ
            (r"\s[0", r"〔\s〕[0"),
            (r#"\q["abc,OnX]y"#, r#"〔\q〕["abc,OnX]y"#),
            (r#"\![a,"b""]"#, r#"〔\!〕[a,"b""]"#),
            // エスケープ
            (r"\\", r"〔\\〕"),
            (r"100\%です", r"100〔\%〕です"),
            // 囲み
            (r"\_?\s[1]\_?", r"〔\_?\s[1]\_?〕"),
            (r"\_?\_?", r"〔\_?\_?〕"),
            (r"\_?abc", r"〔\_?〕abc"),
            (r"\_!a\_?b\_!c", r"〔\_!a\_?b\_!〕c"),
        ];
    for (input, want) in cases {
        assert_eq!(read(input), *want, "input: {input:?}");
    }
}
