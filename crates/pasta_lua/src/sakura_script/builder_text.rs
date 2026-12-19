//! 組み立ての計算のうち Lua の表を触らない物（単位の読み取り・字の判定・列・改行のタグ・出力の番人）。
//!
//! 位置は Lua の版と同じ 1 始まりのバイト位置で受けて返す。

use super::line_breaker::Column;
use super::tag::{Shows, column_move_of, format_d_num, shows_of, tag_at};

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
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ColumnState {
    /// 改行のトークンが足した小数を残す。整数にするのは台詞の変換が読むときだけ
    pub line: f64,
    pub width: i64,
    pub jump: bool,
    pub joinable: bool,
    pub line_pending: bool,
}

impl Default for ColumnState {
    fn default() -> Self {
        Self {
            line: 1.0,
            width: 0,
            jump: false,
            joinable: false,
            line_pending: false,
        }
    }
}

impl ColumnState {
    /// 台詞の変換が読む形。列は Lua の版が表から整数で読むのと同じに 0 へ向けて切り捨てる。
    /// NaN と 64 ビットの整数に収まらない列は None（Lua の版は読み取りのエラー）
    pub(crate) fn breaker(&self) -> Option<Column> {
        let line = self.line.trunc();
        if !(line >= i64::MIN as f64 && line < i64::MAX as f64) {
            return None;
        }
        Some(Column {
            line: (line as i64).max(1) as usize,
            width: self.width.max(0) as usize,
            jump: self.jump,
        })
    }

    /// 台詞の変換が進めた列の状態を書き戻す
    pub(crate) fn set_breaker(&mut self, c: &Column) {
        self.line = c.line as f64;
        self.width = c.width as i64;
        self.jump = c.jump;
    }
}

/// 次の列へ n 列進め、行の状態を区切れにする（`ColumnMove::Next` と同じ動き）
pub(crate) fn next_column(column: &mut ColumnState, n: f64) {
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
    format!(r"\n[{}]", format_d_num((ratio * 100.0).floor()))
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

/// まとまりの内側トークンの種別（行末の判定と台詞のつなぎが見分ける物だけ）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TokenKind {
    Talk,
    SakuraScript,
    Choice,
    Cue,
    Other,
}

/// 行末の判定と台詞のつなぎに渡すトークン。text は tostring した値、seams は 1 始まり
#[derive(Debug, Clone, Copy)]
pub(crate) struct LineToken<'a> {
    pub kind: TokenKind,
    pub text: Option<&'a [u8]>,
    pub seams: Option<&'a [usize]>,
}

/// 台詞のつなぎの入力（行末の判定と同じ形）
pub(crate) type JoinInput<'a> = LineToken<'a>;

impl LineToken<'_> {
    fn piece(&self) -> TextPiece<'_> {
        TextPiece {
            is_talk: self.kind == TokenKind::Talk,
            text: self.text,
            seams: self.seams.unwrap_or(&[]),
        }
    }
}

/// 台詞のつなぎの結果の 1 つ
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Joined {
    /// 入力の添字のトークンそのまま
    Token(usize),
    /// つないだ台詞の写し。first はアクターを持つ最初の台詞、cues はト書きの入力の添字（置き場の順）
    Talk {
        first: usize,
        text: Vec<u8>,
        seams: Option<Vec<usize>>,
        cues: Vec<usize>,
    },
}

pub(crate) const CUE_SLOT_HEAD: &[u8] = b"\\![\x1fcue,";

fn cue_slot(n: usize) -> Vec<u8> {
    let mut s = CUE_SLOT_HEAD.to_vec();
    s.extend_from_slice(format!("{n}]").as_bytes());
    s
}

/// 台詞 last・ト書き held・台詞 inner を、置き場を挟んだ 1 つの台詞の写しにする
fn join_talk(tokens: &[JoinInput], last: Joined, held: &[usize], inner: &JoinInput) -> Joined {
    let (first, mut text, last_seams, mut cues) = match last {
        Joined::Token(i) => (
            i,
            tokens[i].text.unwrap_or_default().to_vec(),
            tokens[i].seams.map(<[usize]>::to_vec),
            Vec::new(),
        ),
        Joined::Talk {
            first,
            text,
            seams,
            cues,
        } => (first, text, seams, cues),
    };
    let keep_seams = last_seams.is_some() || inner.seams.is_some();
    let mut seams = last_seams.unwrap_or_default();
    for &c in held {
        cues.push(c);
        text.extend_from_slice(&cue_slot(cues.len()));
    }
    seams.extend(inner.seams.unwrap_or(&[]).iter().map(|p| p + text.len()));
    text.extend_from_slice(inner.text.unwrap_or_default());
    Joined::Talk {
        first,
        text,
        seams: keep_seams.then_some(seams),
        cues,
    }
}

/// ト書きを挟んでつなげる台詞か（空や単独の `\` で終わる台詞は、置き場のタグが化けるのでつながない）
fn joinable_talk(tokens: &[JoinInput], token: Option<&Joined>) -> bool {
    let text = match token {
        Some(Joined::Talk { text, .. }) => text.as_slice(),
        Some(&Joined::Token(i)) if tokens[i].kind == TokenKind::Talk => {
            tokens[i].text.unwrap_or_default()
        }
        _ => return false,
    };
    !text.is_empty() && !ends_with_lone_backslash(text)
}

/// 台詞・ト書き…・台詞の並びを、ト書きの置き場を挟んだ 1 つの台詞につなぐ
pub(crate) fn join_cue_talks(tokens: &[JoinInput]) -> Vec<Joined> {
    let mut out: Vec<Joined> = Vec::new();
    let mut held: Vec<usize> = Vec::new();
    for (i, inner) in tokens.iter().enumerate() {
        if inner.kind == TokenKind::Cue && joinable_talk(tokens, out.last()) {
            held.push(i);
        } else if inner.kind == TokenKind::Talk && !held.is_empty() {
            let last = out.pop().expect("held cues follow a talk");
            out.push(join_talk(tokens, last, &held, inner));
            held.clear();
        } else {
            out.extend(held.drain(..).map(Joined::Token));
            out.push(Joined::Token(i));
        }
    }
    out.extend(held.into_iter().map(Joined::Token));
    out
}

/// 行末。pos は元のテキストの行末の字の最後のバイト（1 始まり）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineEndMark {
    pub pos: usize,
    pub author_wait: bool,
}

fn has_seam(seams: &[usize], pos: usize) -> bool {
    seams.contains(&pos)
}

/// 位置 pos の単位が引数のある `\_w[…]` か
fn author_wait_at(text: &[u8], pos: usize) -> bool {
    if text.get(pos - 1) != Some(&b'\\') {
        return false;
    }
    let unit = tag_at(text, pos - 1);
    unit.name == Some(b"_w") && unit.arg.is_some()
}

/// 位置 pos から続くト書きの置き場を飛ばした位置
fn skip_cue_slots(text: &[u8], mut pos: usize) -> usize {
    loop {
        let Some(rest) = text
            .get(pos - 1..)
            .and_then(|r| r.strip_prefix(CUE_SLOT_HEAD))
        else {
            return pos;
        };
        let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 || rest.get(digits) != Some(&b']') {
            return pos;
        }
        pos += CUE_SLOT_HEAD.len() + digits + 1;
    }
}

/// 行末の単位（トークン k の pos で終わる）のすぐ後ろに作者の `\_w[…]` が続くか（ト書きは飛ばして見る）。
/// テキストの終わりなら、次のトークンが継ぎ目の無い sakura_script のときだけその頭を見る
fn author_wait_after(tokens: &[LineToken], k: usize, pos: usize) -> bool {
    let inner = tokens[k].piece();
    let text = inner.text.unwrap_or_default();
    let after = skip_cue_slots(text, pos + 1);
    if has_seam(inner.seams, pos + 1) || has_seam(inner.seams, after) {
        return false;
    }
    if after <= text.len() {
        return author_wait_at(text, after);
    }
    tokens[k + 1..]
        .iter()
        .find(|t| t.kind != TokenKind::Cue)
        .is_some_and(|nxt| {
            nxt.kind == TokenKind::SakuraScript
                && nxt
                    .text
                    .is_some_and(|t| !has_seam(nxt.seams.unwrap_or(&[]), 1) && author_wait_at(t, 1))
        })
}

/// 行を閉じる。最後の見える単位 last があれば、その終わりを行末として ends に記録する
fn close_line(
    ends: &mut [Vec<LineEndMark>],
    tokens: &[LineToken],
    last: Option<(usize, usize)>,
) -> Option<(usize, usize)> {
    if let Some((k, pos)) = last {
        ends[k].push(LineEndMark {
            pos,
            author_wait: author_wait_after(tokens, k, pos),
        });
    }
    None
}

/// トークン k のテキストを単位ごとに読み、継ぎ目で行を閉じる（継ぎ目の扱いは join_lines と同じ）
fn walk_text(
    ends: &mut [Vec<LineEndMark>],
    tokens: &[LineToken],
    k: usize,
    mut last: Option<(usize, usize)>,
) -> Option<(usize, usize)> {
    let piece = tokens[k].piece();
    let text = piece.text.unwrap_or_default();
    let seams = piece.seams;
    let (mut s, mut pos) = (0, 1);
    while pos <= text.len() {
        while seams.get(s).is_some_and(|&p| p <= pos) {
            last = close_line(ends, tokens, last);
            s += 1;
        }
        let stop = seams.get(s).copied().unwrap_or(text.len() + 1);
        let (next, visible, _) = read_unit(text, pos, stop, piece.is_talk);
        if visible {
            last = Some((k, next - 1));
        }
        pos = next;
    }
    if s < seams.len() {
        last = close_line(ends, tokens, last);
    }
    last
}

/// まとまりの内側トークン列から、トークンごとの行末を求める（添字はトークンの添字）
pub(crate) fn find_line_ends(tokens: &[LineToken]) -> Vec<Vec<LineEndMark>> {
    let mut ends = vec![Vec::new(); tokens.len()];
    let mut last = None;
    for (k, inner) in tokens.iter().enumerate() {
        match inner.kind {
            TokenKind::Talk | TokenKind::SakuraScript if inner.text.is_some() => {
                last = walk_text(&mut ends, tokens, k, last);
            }
            TokenKind::Choice => last = close_line(&mut ends, tokens, last),
            _ => {}
        }
    }
    close_line(&mut ends, tokens, last);
    ends
}

/// 継ぎ目に達したときの行の状態。保留のまま来たらその位置に改行を出す。出したら真
fn reach_seam(column: &mut ColumnState, out: &mut Vec<u8>, tag: &[u8]) -> bool {
    if column.line_pending {
        out.extend_from_slice(tag);
        true
    } else {
        column.line_pending = column.joinable;
        false
    }
}

/// 読んだ単位で行の状態を動かす。保留のまま見える字に来たら、その字の直前に改行を出す。出したら真
fn step_unit(
    column: &mut ColumnState,
    out: &mut Vec<u8>,
    tag: &[u8],
    visible: bool,
    moves: bool,
) -> bool {
    let mut put = false;
    if visible {
        if column.line_pending {
            out.extend_from_slice(tag);
            column.line_pending = false;
            put = true;
        }
        column.joinable = true;
    } else if moves {
        column.line_pending = false;
        column.joinable = false;
    }
    put
}

/// 行末の位置を、差し込んだ片（元の位置 pieces の字の前に len バイト）の分だけずらす
fn shift_ends(ends: &[LineEndMark], pieces: &[usize], len: usize) -> Vec<LineEndMark> {
    ends.iter()
        .map(|e| LineEndMark {
            pos: e.pos + len * pieces.iter().filter(|&&p| p <= e.pos).count(),
            author_wait: e.author_wait,
        })
        .collect()
}

/// 台詞に行の改行を差し込んで out に足し、行末の位置を差し込んだ後の位置に写す。
/// 差し込まない（ratio が無いか 0・テキストが無い・変わらない）なら out を変えず None
pub(crate) fn join_lines(
    piece: &TextPiece,
    column: &mut ColumnState,
    ratio: Option<f64>,
    ends: &[LineEndMark],
    out: &mut Vec<u8>,
) -> Option<Vec<LineEndMark>> {
    let ratio = ratio.filter(|&r| r != 0.0)?;
    let text = piece.text?;
    let tag = line_newline_tag(ratio);
    let tag = tag.as_bytes();
    let seams = piece.seams;
    let start = out.len();
    let mut pieces = Vec::new();
    let (mut k, mut pos) = (0, 1);
    while pos <= text.len() {
        // 単位の途中に落ちた継ぎ目は、その単位の後で達したとみなす
        while seams.get(k).is_some_and(|&p| p <= pos) {
            if reach_seam(column, out, tag) {
                pieces.push(pos);
            }
            k += 1;
        }
        let stop = seams.get(k).copied().unwrap_or(text.len() + 1);
        let (next, visible, moves) = read_unit(text, pos, stop, piece.is_talk);
        if step_unit(column, out, tag, visible, moves) {
            pieces.push(pos);
        }
        out.extend_from_slice(&text[pos - 1..next - 1]);
        pos = next;
    }
    for _ in k..seams.len() {
        reach_seam(column, out, tag);
    }
    if &out[start..] == text {
        out.truncate(start);
        return None;
    }
    Some(shift_ends(ends, &pieces, tag.len()))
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
            let (text, mapped) =
                match join_lines(&piece, &mut column, Some(ratio), src_ends, &mut buf) {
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
}
