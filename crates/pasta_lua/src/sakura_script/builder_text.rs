//! 組み立ての計算のうち Lua の表を触らない物（単位の読み取り・字の判定・列・改行のタグ・出力の番人）。
//!
//! 位置は Lua の版と同じ 1 始まりのバイト位置で受けて返す。
#![allow(dead_code)] // shortcut: 組み立て本体がまだ呼ばない。builder.rs から使い始めたら外す

use super::tag::{Shows, column_move_of, shows_of, tag_at};

/// 台詞か sakura_script のトークンの、計算に要る部分
pub(crate) struct TextPiece<'a> {
    pub is_talk: bool,
    pub text: Option<&'a [u8]>,
    pub seams: &'a [usize],
}

/// テキストに字が 1 文字以上あるか（`\` 以外の文字・エスケープ・単位にならない `\`・字を表示する単位）
pub(crate) fn has_text(s: &[u8]) -> bool {
    let mut pos = 0;
    while pos < s.len() {
        if s[pos] != b'\\' {
            return true;
        }
        let next = tag_at(s, pos).next;
        if shows_of(&s[pos..next]) != Shows::Nothing {
            return true;
        }
        pos = next;
    }
    false
}

/// テキスト中のタグと囲みに字を表示するものがあるか（タグ以外の文字とエスケープは数えない）
pub(crate) fn script_shows_text(s: &[u8]) -> bool {
    let mut pos = 0;
    while let Some(off) = s[pos..].iter().position(|&b| b == b'\\') {
        let i = pos + off;
        let next = tag_at(s, i).next;
        if shows_of(&s[i..next]) == Shows::Text {
            return true;
        }
        pos = next;
    }
    false
}

/// 台詞なら `has_text`、sakura_script なら `script_shows_text`
pub(crate) fn emits_text(is_talk: bool, s: &[u8]) -> bool {
    if is_talk {
        has_text(s)
    } else {
        script_shows_text(s)
    }
}

/// 引数の無い `\c` の場所。最初の `\c` の位置と最後の `\c` の直後の位置（1 始まり）
pub(crate) fn clear_span(s: &[u8]) -> Option<(usize, usize)> {
    let mut span: Option<(usize, usize)> = None;
    let mut pos = 0;
    while let Some(off) = s[pos..].iter().position(|&b| b == b'\\') {
        let i = pos + off;
        let unit = tag_at(s, i);
        if unit.name == Some(b"c") && unit.arg.is_none() {
            span = Some((span.map_or(i + 1, |(first, _)| first), unit.next + 1));
        }
        pos = unit.next;
    }
    span
}

/// 字と `\c` を読む。(最初の `\c` より前に字があるか, `\c` があるか, 最後の `\c` より後ろに字があるか)
pub(crate) fn text_parts(piece: &TextPiece) -> (bool, bool, bool) {
    let Some(text) = piece.text else {
        return (false, false, false);
    };
    match clear_span(text) {
        None => (emits_text(piece.is_talk, text), false, false),
        Some((first, after)) => (
            emits_text(piece.is_talk, &text[..first - 1]),
            true,
            emits_text(piece.is_talk, &text[after - 1..]),
        ),
    }
}

/// 列の状態。`line_breaker::Column` に、組み立てだけが持つ行の状態を足した物
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ColumnState {
    pub line: i64,
    pub width: i64,
    pub jump: bool,
    pub joinable: bool,
    pub line_pending: bool,
}

impl Default for ColumnState {
    fn default() -> Self {
        Self {
            line: 1,
            width: 0,
            jump: false,
            joinable: false,
            line_pending: false,
        }
    }
}

/// 次の列へ n 列進め、行の状態を区切れにする（`ColumnMove::Next` と同じ動き）
pub(crate) fn next_column(column: &mut ColumnState, n: i64) {
    column.line += n;
    column.width = 0;
    column.joinable = false;
    column.line_pending = false;
}

/// 最初の列へ戻す（`ColumnMove::First` と同じ動き）
pub(crate) fn first_column(column: &mut ColumnState) {
    *column = ColumnState::default();
}

/// 台詞の位置 pos（1 始まり）から単位を 1 つ読む。(直後の位置, 見える字か, 列を動かすか)
///
/// タグ以外の字の並びは stop で止める。talk ならタグ以外の字・エスケープ・単位にならない `\` も見える字。
pub(crate) fn read_unit(
    text: &[u8],
    pos: usize,
    stop: usize,
    is_talk: bool,
) -> (usize, bool, bool) {
    let i = pos - 1;
    if text.get(i) != Some(&b'\\') {
        let found = text
            .get(i..)
            .and_then(|r| r.iter().position(|&b| b == b'\\'))
            .map_or(text.len() + 1, |off| pos + off);
        return (found.min(stop), is_talk, false);
    }
    let unit = &text[i..tag_at(text, i).next];
    let visible = match shows_of(unit) {
        Shows::Text => true,
        Shows::Escape => is_talk,
        Shows::Nothing => false,
    };
    (i + unit.len() + 1, visible, column_move_of(unit).is_some())
}

/// 幅つきの改行のタグ `\n[N]`（N は ratio を 100 倍して切り捨てた整数）
pub(crate) fn newline_tag(ratio: f64) -> String {
    format!(r"\n[{}]", (ratio * 100.0).floor() as i64)
}

/// N が 100 なら `\n`、それ以外は `newline_tag` と同じ
pub(crate) fn plain_newline_tag(ratio: f64) -> String {
    let tag = newline_tag(ratio);
    if tag == r"\n[100]" {
        r"\n".to_string()
    } else {
        tag
    }
}

/// 行の改行のタグ。N が 0 以下なら空、それ以外は `plain_newline_tag` と同じ
pub(crate) fn line_newline_tag(ratio: f64) -> String {
    // NaN は Lua の `<= 0` と同じく偽として通す。
    if (ratio * 100.0).floor() <= 0.0 {
        return String::new();
    }
    plain_newline_tag(ratio)
}

/// `\q[display,target]` の中の `\`・`]`・`,` をエスケープする
pub(crate) fn escape_choice(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for &b in s {
        if matches!(b, b'\\' | b']' | b',') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out
}

/// 選択肢の制限時間のミリ秒を 0 へ向けて切り捨てた整数にする（数でない・NaN・無限は 0）
pub(crate) fn timeout_ms(ms: Option<f64>) -> i64 {
    match ms {
        Some(m) if m.is_finite() => m.trunc() as i64,
        _ => 0,
    }
}

/// 文字列が単位にならない `\` で終わるか（エスケープ・囲みの一部は除く）
pub(crate) fn ends_with_lone_backslash(s: &[u8]) -> bool {
    if s.last() != Some(&b'\\') {
        return false;
    }
    let mut pos = 0;
    while let Some(off) = s[pos..].iter().position(|&b| b == b'\\') {
        let i = pos + off;
        let unit = tag_at(s, i);
        if unit.name.is_none() && unit.next == i + 1 && i == s.len() - 1 {
            return true;
        }
        pos = unit.next;
    }
    false
}

/// 出力の番人。最後に足した片が単位にならない `\` で終わるかを覚える
#[derive(Debug, Default)]
pub(crate) struct Out {
    pub buf: Vec<u8>,
    lone: bool,
}

impl Out {
    /// pasta が出す片を足す。片が `\` で始まり直前が単独の `\` なら、`\` を 1 つ足してエスケープにする
    pub(crate) fn put(&mut self, s: &[u8]) {
        if self.lone && s.first() == Some(&b'\\') {
            self.buf.push(b'\\');
            self.lone = false;
        }
        self.put_raw(s);
    }

    /// 作者が書いた片を、守らずにそのまま足す
    pub(crate) fn put_raw(&mut self, s: &[u8]) {
        if !s.is_empty() {
            self.buf.extend_from_slice(s);
            self.lone = ends_with_lone_backslash(s);
        }
    }
}

#[cfg(test)]
mod tests {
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
            line: 2,
            width: 7,
            jump: true,
            joinable: true,
            line_pending: true,
        };
        next_column(&mut col, 2);
        assert_eq!((col.line, col.width, col.jump), (4, 0, true));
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
}
