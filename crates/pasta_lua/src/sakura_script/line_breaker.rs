//! BudouX-based line breaker for sakura script text.
//!
//! Inserts sakura script line break tags (`\n`) at natural Japanese word
//! boundaries while transparently preserving sakura script tags.

use super::tag::{ColumnMove, column_move_of};
use super::tokenizer::{TokenKind, TokenRef, next_cluster};
use regex::Regex;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// 列の状態。Lua の表 { line, width, jump } と 1 対 1 に対応する。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Column {
    /// 列の番号。最初の列が 1。
    pub line: usize,
    /// その列に積んだ字数（全角 2・半角 1。タグは数えない）。
    pub width: usize,
    /// `budoux_jump` の並びを使っているか。
    pub jump: bool,
}

impl Default for Column {
    /// 最初の列の頭・字数 0・`budoux` の並び。
    fn default() -> Self {
        Self {
            line: 1,
            width: 0,
            jump: false,
        }
    }
}

/// 改行の規則（アクターの設定から作る）。
pub struct BreakRule<'a> {
    /// `budoux` の並び。空なら改行を入れない（状態は進める）。
    pub widths: &'a [usize],
    /// `budoux_jump` の並び。空なら `\_l[…]` は字数だけを 0 にする。
    pub jump_widths: &'a [usize],
    /// budoux が入れる改行の文字列（`\n` または `\n[N]`）。
    pub newline: &'a str,
}

impl Column {
    /// 列の動きを当てる。どの動きも字数を 0 にする。
    /// budoux が入れた改行は `Next` を当ててから、字数に次の語のかけらの幅を入れる。
    fn apply(&mut self, m: ColumnMove, rule: &BreakRule) {
        match m {
            ColumnMove::Next => self.line += 1,
            ColumnMove::First => {
                self.line = 1;
                self.jump = false;
            }
            ColumnMove::Jump if !rule.jump_widths.is_empty() => {
                self.line = 1;
                self.jump = true;
            }
            ColumnMove::Jump => {}
        }
        self.width = 0;
    }

    /// 今の列の幅の上限。並びの最後の値を、それ以降の列で繰り返す。
    /// `rule.widths` が空でないときだけ呼ぶ。
    fn threshold(&self, rule: &BreakRule) -> usize {
        let list = if self.jump && !rule.jump_widths.is_empty() {
            rule.jump_widths
        } else {
            rule.widths
        };
        list[(self.line.max(1) - 1).min(list.len() - 1)]
    }
}

/// クラスタの幅。1 コードポイントは文字の幅（今と同じ）、`\r\n` は 0、それ以外は文字列の東アジアの幅。
fn cluster_width(cluster: &str) -> usize {
    let mut cs = cluster.chars();
    match (cs.next(), cs.next()) {
        (Some(c), None) => UnicodeWidthChar::width_cjk(c).unwrap_or(0),
        _ if cluster == "\r\n" => 0,
        _ => UnicodeWidthStr::width_cjk(cluster),
    }
}

/// A plain text cluster (`next_cluster`) paired with trailing sakura script tags.
struct PlainChar<'a> {
    cluster: &'a str,
    trailing: &'a str,
    /// `trailing` の単位の列の動き（順に）。
    moves: Vec<ColumnMove>,
}

/// Tokenized representation separating plain text from tags.
struct Tokens<'a> {
    leading: &'a str,
    /// `leading` の単位の列の動き（順に）。
    leading_moves: Vec<ColumnMove>,
    chars: Vec<PlainChar<'a>>,
}

/// Tokenize input into plain characters with their trailing tags.
///
/// Uses `tag_regex` to identify sakura script tags and separates them
/// from plain text characters. Each plain character carries any tags
/// that immediately follow it.
fn tokenize_plain_chars<'a>(input: &'a str, tag_regex: &Regex) -> Tokens<'a> {
    let mut chars = Vec::new();
    let mut pos = 0;
    let mut leading_end = 0;
    let mut leading_set = false;
    let mut leading_moves = Vec::new();

    let tag_ranges: Vec<(usize, usize)> = tag_regex
        .find_iter(input)
        .map(|m| (m.start(), m.end()))
        .collect();
    let mut tag_idx = 0;

    while pos < input.len() {
        if tag_idx < tag_ranges.len() && pos == tag_ranges[tag_idx].0 {
            leading_moves.extend(column_move_of(
                &input.as_bytes()[pos..tag_ranges[tag_idx].1],
            ));
            pos = tag_ranges[tag_idx].1;
            tag_idx += 1;
            continue;
        }

        let c = next_cluster(&input[pos..]);
        if !c.is_empty() {
            if !leading_set {
                // Everything before the first plain char is "leading"
                leading_end = pos;
                leading_set = true;
            }

            let char_end = pos + c.len();

            let mut trailing_end = char_end;
            let mut moves = Vec::new();
            loop {
                if tag_idx < tag_ranges.len() && trailing_end == tag_ranges[tag_idx].0 {
                    moves.extend(column_move_of(
                        &input.as_bytes()[trailing_end..tag_ranges[tag_idx].1],
                    ));
                    trailing_end = tag_ranges[tag_idx].1;
                    tag_idx += 1;
                } else {
                    break;
                }
            }

            chars.push(PlainChar {
                cluster: c,
                trailing: &input[char_end..trailing_end],
                moves,
            });

            pos = trailing_end;
        } else {
            break;
        }
    }

    let leading = if leading_set {
        &input[..leading_end]
    } else {
        // No plain chars at all — entire input is tags
        input
    };

    Tokens {
        leading,
        leading_moves,
        chars,
    }
}

/// 改行を入れずに、トークンの並びから列の状態だけを進める（`rule.widths` が空の `break_lines_impl` と同じ状態）。
pub fn advance_column(tokens: &[TokenRef], rule: &BreakRule, column: &mut Column) {
    column.line = column.line.max(1);
    for t in tokens {
        match t.kind {
            TokenKind::SakuraScript | TokenKind::CueSlot => {
                if let Some(m) = column_move_of(t.text.as_bytes()) {
                    column.apply(m, rule);
                }
            }
            _ => column.width += cluster_width(t.text),
        }
    }
}

/// budoux の改行を入れる。`column` を始めの状態として読み、終わりの状態に書き換える。
///
/// 先頭の単位の列の動きを当て、語を列の動きのある所でかけらに割って先頭から見る。
/// 語の頭のかけらで、列に字があり上限を超えるなら `rule.newline` を入れて次の列へ進み、
/// かけらの最後の字の後ろの単位の列の動きを順に当てる。タグの後ろのかけらは字数に足すだけ。
/// タグは字数に数えない。`rule.widths` が空なら語に分けず、入力をそのまま返して
/// 列の状態だけ進める。
pub fn break_lines_impl(
    input: &str,
    rule: &BreakRule,
    column: &mut Column,
    tag_regex: &Regex,
    parser: &budouy::Parser,
) -> String {
    break_plain_chars(
        input,
        tokenize_plain_chars(input, tag_regex),
        rule,
        column,
        parser,
    )
}

/// `break_lines_impl` と同じ。出力を読み直さず、出力を作ったトークンの並びと各トークンの出力の中の位置から字を拾う。
///
/// 出力はトークンを順に並べ、間に列を動かさないタグだけを足した物であること
/// （足したタグが前のトークンとつながるときは `break_lines_impl` を使う）。
pub(crate) fn break_lines_from_tokens(
    output: &str,
    tokens: &[TokenRef],
    starts: &[usize],
    rule: &BreakRule,
    column: &mut Column,
    parser: &budouy::Parser,
) -> String {
    let mut leading_moves = Vec::new();
    let mut chars: Vec<PlainChar> = Vec::with_capacity(tokens.len());
    let mut last_end = 0;
    let mut first_start = None;
    for (t, &start) in tokens.iter().zip(starts) {
        if matches!(t.kind, TokenKind::SakuraScript | TokenKind::CueSlot) {
            let moves = match chars.last_mut() {
                Some(pc) => &mut pc.moves,
                None => &mut leading_moves,
            };
            moves.extend(column_move_of(t.text.as_bytes()));
            continue;
        }
        match chars.last_mut() {
            Some(pc) => pc.trailing = &output[last_end..start],
            None => first_start = Some(start),
        }
        last_end = start + t.text.len();
        chars.push(PlainChar {
            cluster: &output[start..last_end],
            trailing: "",
            moves: Vec::new(),
        });
    }
    if let Some(pc) = chars.last_mut() {
        pc.trailing = &output[last_end..];
    }
    let leading = first_start.map_or(output, |s| &output[..s]);
    let tokens = Tokens {
        leading,
        leading_moves,
        chars,
    };
    break_plain_chars(output, tokens, rule, column, parser)
}

fn break_plain_chars(
    input: &str,
    tokens: Tokens,
    rule: &BreakRule,
    column: &mut Column,
    parser: &budouy::Parser,
) -> String {
    column.line = column.line.max(1);
    for &m in &tokens.leading_moves {
        column.apply(m, rule);
    }

    let width_of = |pc: &PlainChar| cluster_width(pc.cluster);

    if rule.widths.is_empty() || tokens.chars.is_empty() {
        for pc in &tokens.chars {
            column.width += width_of(pc);
            for &m in &pc.moves {
                column.apply(m, rule);
            }
        }
        return input.to_string();
    }

    // 本文のクラスタをつないで budoux で区切り、クラスタの先頭に当たる区切りだけを語の境界にする
    // （途中の区切りは捨てて前後を 1 語にする）。語の終わりは tokens.chars の添字
    let plaintext: String = tokens.chars.iter().map(|pc| pc.cluster).collect();
    // 各クラスタの先頭の char の位置
    let starts: Vec<usize> = (tokens.chars.iter())
        .scan(0, |cp, pc| {
            let start = *cp;
            *cp += pc.cluster.chars().count();
            Some(start)
        })
        .collect();
    let word_ends = (parser.parse_boundaries(&plaintext).into_iter())
        .filter_map(|b| starts.binary_search(&b).ok())
        .chain(std::iter::once(tokens.chars.len()));

    // break_positions は、その字の前に改行を入れる tokens.chars の添字
    let mut break_positions: Vec<usize> = Vec::new();
    let mut char_idx: usize = 0;

    for word_end in word_ends {
        // 語を、字の後ろに列の動きがある所で「かけら」に割る
        let mut head = true;
        for frag in tokens.chars[char_idx..word_end].split_inclusive(|pc| !pc.moves.is_empty()) {
            let frag_width: usize = frag.iter().map(width_of).sum();
            // 語の頭のかけらだけ: 列に字があり、足すと上限を超えるなら前で割る（1 語で超えても割らない）。
            // タグの後ろのかけらは字数 0 の列の頭なので、足すだけ
            if head && column.width > 0 && column.width + frag_width > column.threshold(rule) {
                // 単独の `\` の直後に入れると `\\` に化けるので、`\` と語を 1 語として
                // `\` の前で割る。`\` は今の列に数えてあるので新しい列へ移す。
                // `\` が列の頭（その前に字が無い）なら、割ると字の無い列ができるので割らない
                let lone = char_idx
                    .checked_sub(1)
                    .map(|i| &tokens.chars[i])
                    .filter(|prev| prev.cluster == "\\" && prev.trailing.is_empty());
                match lone {
                    Some(prev) if column.width > width_of(prev) => {
                        break_positions.push(char_idx - 1);
                        column.apply(ColumnMove::Next, rule);
                        column.width = width_of(prev);
                    }
                    Some(_) => {}
                    None => {
                        break_positions.push(char_idx);
                        column.apply(ColumnMove::Next, rule);
                    }
                }
            }
            head = false;
            column.width += frag_width;
            for &m in &frag[frag.len() - 1].moves {
                column.apply(m, rule);
            }
        }
        char_idx = word_end;
    }

    let mut result =
        String::with_capacity(input.len() + break_positions.len() * rule.newline.len());
    result.push_str(tokens.leading);

    let mut bp_idx = 0;
    for (i, pc) in tokens.chars.iter().enumerate() {
        if bp_idx < break_positions.len() && i == break_positions[bp_idx] {
            result.push_str(rule.newline);
            bp_idx += 1;
        }

        result.push_str(pc.cluster);
        result.push_str(pc.trailing);
    }

    result
}

#[cfg(test)]
#[path = "line_breaker_tests.rs"]
mod tests;
