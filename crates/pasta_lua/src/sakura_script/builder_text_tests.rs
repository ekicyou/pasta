use super::*;
use crate::loader::TalkConfig;
use crate::sakura_script::tag::ColumnMove;
use crate::sakura_script::tokenizer::Tokenizer;

fn classify(unit: &str) -> Option<ColumnMove> {
    let u = unit.as_bytes();
    column_move_of(&u[..tag_at(u, 0).next])
}

#[test]
fn column_move_classifies_moving_units() {
    for (unit, want) in [
        (r"\n", ColumnMove::Next),
        (r"\n[180]", ColumnMove::Next),
        (r"\n[half]", ColumnMove::Next),
        (r"\c", ColumnMove::First),
        (r"\_l[-295,0]", ColumnMove::Jump),
    ] {
        assert_eq!(classify(unit), Some(want), "{unit}");
    }
}

#[test]
fn column_move_is_none_for_still_units() {
    for unit in [
        r"\c[line,1]",
        r"\x",
        r"\x[noclear]",
        r"\_q",
        r"\_w[50]",
        r"\s[1]",
        r"\0",
        r"\p[1]",
        r"\b[2]",
        r"\\",
        r"\%",
        r"\_?\n\_?",
        r"\_!\c\_!",
    ] {
        assert_eq!(classify(unit), None, "{unit}");
    }
}

#[test]
fn next_and_first_column() {
    let mut col = ColumnState {
        line: 2.0,
        width: 7,
        jump: true,
        joinable: true,
        line_pending: true,
    };
    next_column(&mut col, 1.5);
    assert_eq!((col.line, col.width, col.jump), (3.5, 0, true));
    assert_eq!(col.breaker().map(|c| c.line), Some(3));
    col.line = -3.5;
    assert_eq!(col.breaker().map(|c| c.line), Some(1));
    for line in [f64::NAN, f64::INFINITY, -1e300] {
        col.line = line;
        assert_eq!(col.breaker(), None);
    }
    col.line = 3.5;
    assert!(!col.joinable && !col.line_pending);
    col.joinable = true;
    first_column(&mut col);
    assert_eq!(col, ColumnState::default());
}

#[test]
fn line_newline_tag_values() {
    assert_eq!(line_newline_tag(1.8), r"\n[180]");
    assert_eq!(line_newline_tag(0.5), r"\n[50]");
    assert_eq!(line_newline_tag(1.0), r"\n");
    assert_eq!(line_newline_tag(0.009), "");
    assert_eq!(line_newline_tag(-1.0), "");
    // LuaJIT の `(int64_t)n` は x86・x64 で NaN と範囲の外を最小値に、ほかの CPU で飽和と 0 にする
    let (nan, huge) = if cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
        (i64::MIN, i64::MIN)
    } else {
        (0, i64::MAX)
    };
    assert_eq!(line_newline_tag(f64::NAN), format!(r"\n[{nan}]"));
    assert_eq!(newline_tag(1e300), format!(r"\n[{huge}]"));
}

#[test]
fn tracking_buffer_escapes_once_and_put_raw_does_not_guard() {
    let mut b = Out::default();
    b.put("天気\\".as_bytes());
    b.put(br"\n");
    b.put(br"\c");
    assert_eq!(b.buf, "天気\\\\\\n\\c".as_bytes());

    let mut r = Out::default();
    r.put("天気\\".as_bytes());
    r.put_raw(br"\s[1]");
    assert_eq!(r.buf, "天気\\\\s[1]".as_bytes());
}

#[test]
fn tracking_buffer_empty_piece_keeps_lone() {
    let mut b = Out::default();
    b.put(br"a\");
    b.put(b"");
    b.put(br"\e");
    assert_eq!(b.buf, br"a\\\e");
    let mut e = Out::default();
    e.put(br"a\\");
    e.put(br"\e");
    assert_eq!(e.buf, br"a\\\e");
}

/// 見える字の判定: `read_unit` と `Token::shows_text` が同じ単位の並びで一致する
#[test]
fn read_unit_agrees_with_tokenizer_shows_text() {
    let tokenizer = Tokenizer::new(&TalkConfig::default()).unwrap();
    let inputs = [
        "こんにちは",
        r"\\",
        r"\%",
        r"\_?\s[1]\_?",
        r"\_!a\_!",
        r"\_?\_?",
        r"\_?abc",
        r"\_?[abc]",
        r"\_![x]",
        r"\_u[0x01]",
        r"\_m[0x01]",
        r"\&[amp]",
        r"\s[5]",
        r"\_w[500]",
        r"\n",
        r"\h\s[0]あ",
        r"あ\",
        r"\あ",
    ];
    for input in inputs {
        let want: Vec<bool> = tokenizer
            .tokenize(input)
            .iter()
            .map(|t| t.shows_text())
            .collect();
        let s = input.as_bytes();
        let mut got = Vec::new();
        let mut i = 1;
        while i <= s.len() {
            let (next, visible, _) = read_unit(s, i, s.len() + 1, true);
            let unit = std::str::from_utf8(&s[i - 1..next - 1]).unwrap();
            got.extend(tokenizer.tokenize(unit).iter().map(|_| visible));
            i = next;
        }
        assert_eq!(want, got, "{input:?}");
    }
}

#[test]
fn read_unit_stops_at_seam_and_reports_moves() {
    let s = r"あい\n\_w[5]う".as_bytes();
    assert_eq!(read_unit(s, 1, 4, true), (4, true, false));
    assert_eq!(read_unit(s, 1, 99, false), (7, false, false));
    assert_eq!(read_unit(s, 7, 99, true), (9, false, true));
    assert_eq!(read_unit(s, 9, 99, true), (15, false, false));
    assert_eq!(read_unit(br"\\", 1, 3, true), (3, true, false));
    assert_eq!(read_unit(br"\\", 1, 3, false), (3, false, false));
    assert_eq!(read_unit(br"\_l[1,2]", 1, 9, true), (9, false, true));
}

#[test]
fn text_judgements_and_clear_span() {
    assert!(has_text(br"\\"));
    assert!(has_text(br"\"));
    assert!(!has_text(br"\s[1]\n"));
    assert!(!script_shows_text(br"abc\\"));
    assert!(script_shows_text(br"\_u[0x41]"));
    assert_eq!(clear_span(br"a\c\c[x]b\cz"), Some((2, 12)));
    assert_eq!(clear_span(br"\\c\_?\c\_?"), None);
    let piece = |text: &'static [u8]| TextPiece {
        is_talk: true,
        text: Some(text),
        seams: &[],
    };
    assert_eq!(text_parts(&piece(br"\cb")), (false, true, true));
    assert_eq!(text_parts(&piece(br"a\c")), (true, true, false));
    assert_eq!(text_parts(&piece(br"a")), (true, false, false));
    let none = TextPiece {
        is_talk: true,
        text: None,
        seams: &[],
    };
    assert_eq!(text_parts(&none), (false, false, false));
}

#[test]
fn escape_choice_and_timeout() {
    assert_eq!(escape_choice(br"a\b]c,d"), br"a\\b\]c\,d");
    assert_eq!(timeout_ms(Some(1500.9)), 1500);
    assert_eq!(timeout_ms(Some(-2.5)), -2);
    assert_eq!(timeout_ms(Some(f64::NAN)), 0);
    assert_eq!(timeout_ms(Some(f64::INFINITY)), 0);
    assert_eq!(timeout_ms(None), 0);
}

#[test]
fn lone_backslash_detection() {
    assert!(ends_with_lone_backslash(br"a\"));
    assert!(!ends_with_lone_backslash(br"a\\"));
    assert!(ends_with_lone_backslash(br"a\\\"));
    assert!(!ends_with_lone_backslash(br"\_?\_?"));
    assert!(!ends_with_lone_backslash(b"abc"));
}

const L: bool = true;
const N: bool = false;

/// テスト用のトークン。name は render が型の無いトークンに出す名前
struct Tok {
    kind: TokenKind,
    name: &'static str,
    text: Option<String>,
    seams: Option<Vec<usize>>,
}

/// 続いた台詞をつないだ 1 つの台詞。真の片は行の頭（継ぎ目）
fn talk(parts: &[(bool, &str)]) -> Tok {
    let mut text = String::new();
    let mut seams = None::<Vec<usize>>;
    for &(line, part) in parts {
        if line {
            seams.get_or_insert_with(Vec::new).push(text.len() + 1);
        }
        text.push_str(part);
    }
    Tok {
        kind: TokenKind::Talk,
        name: "talk",
        text: Some(text),
        seams,
    }
}

fn ss(line: bool, text: &str) -> Tok {
    Tok {
        kind: TokenKind::SakuraScript,
        name: "sakura_script",
        text: Some(text.to_string()),
        seams: line.then(|| vec![1]),
    }
}

fn other(name: &'static str) -> Tok {
    let kind = match name {
        "choice" => TokenKind::Choice,
        "cue" => TokenKind::Cue,
        _ => TokenKind::Other,
    };
    Tok {
        kind,
        name,
        text: None,
        seams: None,
    }
}

fn line_tokens(toks: &[Tok]) -> Vec<LineToken<'_>> {
    toks.iter()
        .map(|t| LineToken {
            kind: t.kind,
            text: t.text.as_deref().map(str::as_bytes),
            seams: t.seams.as_deref(),
        })
        .collect()
}

/// 台詞・タグのテキストに行末の印を差し込んで並べる（作者の待ちが続けば [EW]、続かなければ [E]）
fn render(toks: &[Tok], ends: &[Vec<LineEndMark>]) -> String {
    let parts: Vec<String> = toks
        .iter()
        .zip(ends)
        .map(|(t, ends)| match (&t.text, t.kind) {
            (Some(text), TokenKind::Talk | TokenKind::SakuraScript) => {
                let text = text.as_bytes();
                let mut out = Vec::new();
                let mut from = 0;
                for e in ends {
                    out.extend_from_slice(&text[from..e.pos]);
                    out.extend_from_slice(if e.author_wait { b"[EW]" } else { b"[E]" });
                    from = e.pos;
                }
                out.extend_from_slice(&text[from..]);
                String::from_utf8(out).unwrap()
            }
            _ => format!("<{}>", t.name),
        })
        .collect();
    parts.join(" ")
}

fn lines(groups: &[Vec<Tok>]) -> Vec<String> {
    groups
        .iter()
        .map(|g| render(g, &find_line_ends(&line_tokens(g))))
        .collect()
}

fn ends_of(marks: &[(usize, bool)]) -> Vec<LineEndMark> {
    marks
        .iter()
        .map(|&(pos, author_wait)| LineEndMark { pos, author_wait })
        .collect()
}

#[test]
fn find_line_ends_shape() {
    let toks = [
        Tok {
            seams: Some(vec![1, 13]),
            ..talk(&[(N, "一行目。二行目")])
        },
        ss(N, r"\_w[500]"),
    ];
    assert_eq!(
        find_line_ends(&line_tokens(&toks)),
        vec![ends_of(&[(12, false), (21, true)]), vec![]]
    );
    assert!(find_line_ends(&[]).is_empty());
}

#[test]
fn find_line_ends_line_ends() {
    assert_eq!(
        lines(&[vec![talk(&[(L, "一行目。"), (L, "二行目")])]]),
        ["一行目。[E]二行目[E]"]
    );
    assert_eq!(
        lines(&[
            vec![talk(&[(L, "A。"), (L, "B")])],
            vec![talk(&[(L, "C？")])],
            vec![talk(&[(L, "D")])],
        ]),
        ["A。[E]B[E]", "C？[E]", "D[E]"]
    );
    assert_eq!(
        lines(&[vec![talk(&[(N, "ab。"), (N, "cd")])]]),
        ["ab。cd[E]"]
    );
    assert_eq!(
        lines(&[vec![
            talk(&[
                (L, "なら。"),
                (N, r"\s[5]"),
                (L, r"\_l[-283,0]"),
                (N, "続き")
            ]),
            ss(N, r"\_w[500]"),
        ]]),
        [r"なら。[E]\s[5]\_l[-283,0]続き[EW] \_w[500]"]
    );
}

#[test]
fn find_line_ends_skips_units_without_text() {
    assert_eq!(
        lines(&[vec![
            talk(&[(L, "行ってきます。"), (N, r"\s[5]"), (L, "次")]),
            ss(N, r"\s[5]\n"),
        ]]),
        [r"行ってきます。[E]\s[5]次[E] \s[5]\n"]
    );
    assert_eq!(
        lines(&[vec![talk(&[
            (L, "じゃあね。"),
            (L, r"\_l[-283,0]"),
            (N, "続き")
        ])]]),
        [r"じゃあね。[E]\_l[-283,0]続き[E]"]
    );
    assert_eq!(
        lines(&[vec![talk(&[(L, "A。"), (L, r"\s[5]"), (L, "B")])]]),
        [r"A。[E]\s[5]B[E]"]
    );
    assert_eq!(
        lines(&[vec![talk(&[(L, "A。")]), ss(L, r"\s[5]")]]),
        [r"A。[E] \s[5]"]
    );
    assert_eq!(
        lines(&[vec![talk(&[(L, "雨"), (N, "だよ？")])]]),
        ["雨だよ？[E]"]
    );
    assert_eq!(
        lines(&[vec![
            talk(&[(L, "A")]),
            ss(N, r"\_u[0x3042]"),
            talk(&[(L, "B")]),
            ss(N, r"\_?x\_?\s[5]"),
        ]]),
        [r"A \_u[0x3042][E] B \_?x\_?[E]\s[5]"]
    );
    assert_eq!(
        lines(&[vec![
            talk(&[(L, "A。")]),
            other("surface"),
            other("wait"),
            Tok {
                text: Some("字".to_string()),
                ..other("raw_script")
            },
            other("newline"),
            other("clear"),
            other("choice_timeout"),
        ]]),
        ["A。[E] <surface> <wait> <raw_script> <newline> <clear> <choice_timeout>"]
    );
}

#[test]
fn find_line_ends_call_and_choice() {
    assert_eq!(
        lines(&[vec![talk(&[
            (L, "窓の下の公園、"),
            (L, "春"),
            (L, "戻った")
        ])]]),
        ["窓の下の公園、[E]春[E]戻った[E]"]
    );
    assert_eq!(
        lines(&[vec![talk(&[(L, "窓の下の公園、"), (N, "春だね")])]]),
        ["窓の下の公園、春だね[E]"]
    );
    assert_eq!(
        lines(&[vec![
            talk(&[(L, "どうする？")]),
            other("choice"),
            talk(&[(N, "B")]),
            other("choice"),
        ]]),
        ["どうする？[E] <choice> B[E] <choice>"]
    );
}

#[test]
fn find_line_ends_author_wait() {
    assert_eq!(
        lines(&[vec![talk(&[(L, "雨？")]), ss(N, r"\_w[500]")]]),
        [r"雨？[EW] \_w[500]"]
    );
    assert_eq!(
        lines(&[vec![talk(&[(L, "雨？"), (N, r"\_w[500]")])]]),
        [r"雨？[EW]\_w[500]"]
    );
    assert_eq!(
        lines(&[vec![
            talk(&[(L, "雨？")]),
            ss(N, r"\_w[500]\_w[300]"),
            talk(&[(L, "晴れ？"), (N, r"\_w[500]"), (N, r"\_w[500]")]),
        ]]),
        [r"雨？[EW] \_w[500]\_w[300] 晴れ？[EW]\_w[500]\_w[500]"]
    );
    assert_eq!(
        lines(&[vec![
            talk(&[(L, "雨？")]),
            ss(L, r"\_w[500]"),
            talk(&[(N, "次")])
        ]]),
        [r"雨？[E] \_w[500] 次[E]"]
    );
    assert_eq!(
        lines(&[vec![talk(&[(L, "雨？"), (L, r"\_w[500]"), (N, "次")])]]),
        [r"雨？[E]\_w[500]次[E]"]
    );
    assert_eq!(
        lines(&[vec![
            talk(&[(L, "A？")]),
            ss(N, r"\w5"),
            talk(&[(L, "B？")]),
            ss(N, r"\__w[500]"),
            talk(&[(L, "C？")]),
            other("wait"),
            talk(&[(L, "D？")]),
            Tok {
                text: Some(r"\_w[500]".to_string()),
                ..other("raw_script")
            },
            talk(&[(L, r"E？\w5\_w[500]")]),
        ]]),
        [r"A？[E] \w5 B？[E] \__w[500] C？[E] <wait> D？[E] <raw_script> E？[E]\w5\_w[500]"]
    );
    assert_eq!(
        lines(&[vec![
            talk(&[(L, "雨？")]),
            ss(N, r"\s[5]\_w[500]"),
            talk(&[(L, "晴れ？"), (N, r"\s[5]"), (N, r"\_w[500]")]),
        ]]),
        [r"雨？[E] \s[5]\_w[500] 晴れ？[E]\s[5]\_w[500]"]
    );
    assert_eq!(
        lines(&[vec![talk(&[(L, "雨？")]), ss(N, r"\_w")]]),
        [r"雨？[E] \_w"]
    );
}

/// 行末を求め、1 つの列の状態で join_lines を順に通し、写した位置の字を確かめて並べる
fn joined(group: Vec<Tok>, ratio: f64) -> String {
    let tokens = line_tokens(&group);
    let src = find_line_ends(&tokens);
    let mut column = ColumnState::default();
    let mut out_toks = Vec::new();
    let mut out_ends = Vec::new();
    for ((tok, token), src_ends) in group.iter().zip(&tokens).zip(&src) {
        let piece = token.piece();
        let orig = piece.text.unwrap_or_default();
        let mut buf = Vec::new();
        let (text, mapped) = match join_lines(&piece, &mut column, Some(ratio), src_ends, &mut buf)
        {
            Some(mapped) => (buf, mapped),
            None => (orig.to_vec(), src_ends.clone()),
        };
        for (e, s) in mapped.iter().zip(src_ends) {
            let mut a = s.pos;
            while (0x80..0xC0).contains(&orig[a - 1]) {
                a -= 1;
            }
            let ch = &orig[a - 1..s.pos];
            assert_eq!(&text[e.pos - ch.len()..e.pos], ch);
            assert_eq!(e.author_wait, s.author_wait);
        }
        out_toks.push(Tok {
            kind: tok.kind,
            name: tok.name,
            text: tok.text.as_ref().map(|_| String::from_utf8(text).unwrap()),
            seams: None,
        });
        out_ends.push(mapped);
    }
    render(&out_toks, &out_ends)
}

#[test]
fn join_lines_maps_line_ends() {
    assert_eq!(
        joined(
            vec![talk(&[(L, "一行目。"), (L, "二行目。"), (L, "三行目")])],
            1.8
        ),
        r"一行目。[E]\n[180]二行目。[E]\n[180]三行目[E]"
    );
    assert_eq!(
        joined(
            vec![
                talk(&[
                    (L, "なら。"),
                    (N, r"\s[5]"),
                    (L, r"\_l[-283,0]"),
                    (N, "続き")
                ]),
                ss(N, r"\_w[500]"),
                talk(&[(L, "雨？"), (N, r"\_w[500]")]),
            ],
            1.8
        ),
        r"なら。[E]\s[5]\_l[-283,0]続き[EW] \_w[500] \n[180]雨？[EW]\_w[500]"
    );
    assert_eq!(
        joined(vec![talk(&[(N, "ab。"), (N, "cd")])], 1.8),
        "ab。cd[E]"
    );
}

#[test]
fn join_lines_without_ratio_returns_input() {
    let piece = TextPiece {
        is_talk: true,
        text: Some("一行目。二行目".as_bytes()),
        seams: &[1, 13],
    };
    let ends = ends_of(&[(12, false)]);
    for ratio in [None, Some(0.0)] {
        let mut out = b"x".to_vec();
        let mut column = ColumnState::default();
        assert_eq!(
            join_lines(&piece, &mut column, ratio, &ends, &mut out),
            None
        );
        assert_eq!(out, b"x");
    }
}

#[test]
fn join_lines_inserts_and_shifts() {
    let piece = TextPiece {
        is_talk: true,
        text: Some("一行目。二行目".as_bytes()),
        seams: &[1, 13],
    };
    let ends = ends_of(&[(12, false), (21, true)]);
    let mut column = ColumnState {
        joinable: true,
        ..ColumnState::default()
    };
    let mut out = Vec::new();
    let mapped = join_lines(&piece, &mut column, Some(1.8), &ends, &mut out);
    assert_eq!(out, r"\n[180]一行目。\n[180]二行目".as_bytes());
    assert_eq!(ends, ends_of(&[(12, false), (21, true)]));
    assert_eq!(mapped, Some(ends_of(&[(19, false), (35, true)])));
}

#[test]
fn join_cue_talks_joins_with_slots() {
    let toks = [
        Tok {
            seams: Some(vec![1]),
            ..talk(&[(N, "あ")])
        },
        other("cue"),
        other("cue"),
        Tok {
            seams: Some(vec![1]),
            ..talk(&[(N, "い")])
        },
    ];
    let out = join_cue_talks(&line_tokens(&toks));
    let slots = "\\![\x1fcue,1]\\![\x1fcue,2]";
    assert_eq!(
        out,
        [Joined::Talk {
            first: 0,
            text: format!("あ{slots}い").into_bytes(),
            seams: Some(vec![1, 4 + slots.len()]),
            cues: vec![1, 2],
        }]
    );
}

#[test]
fn join_cue_talks_leaves_unjoinable() {
    for toks in [
        [talk(&[(N, "")]), other("cue"), talk(&[(N, "い")])],
        [talk(&[(N, "あ\\")]), other("cue"), talk(&[(N, "い")])],
        [talk(&[(N, "あ")]), other("cue"), other("wait")],
    ] {
        let out = join_cue_talks(&line_tokens(&toks));
        assert_eq!(out.len(), 3);
        assert_eq!(out[1], Joined::Token(1));
    }
}
