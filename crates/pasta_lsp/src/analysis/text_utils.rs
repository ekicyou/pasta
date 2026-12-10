//! Source text utility functions for line/offset calculations.

use pasta_dsl::parser::ast::{FieldKey, VarScope};

use super::token_types::{RawToken, token_type, utf8_len_to_utf16, utf8_offset_to_utf16};

// ============================================================================
// Public Utilities
// ============================================================================

/// Get the text of a specific line (1-based line number).
/// Returns the line content without trailing \r or \n.
pub fn get_line_text(source: &str, line: usize) -> &str {
    let (text, _) = get_line_text_and_offset(source, line);
    text
}

/// Get the byte offset where a line starts (1-based line number).
pub fn line_byte_offset(source: &str, line: usize) -> usize {
    let (_, offset) = get_line_text_and_offset(source, line);
    offset
}

/// Internal helper: split source into lines manually, handling both \n and \r\n.
/// Returns (line_text_without_eol, line_start_byte_offset) for the given 1-based line.
fn get_line_text_and_offset(source: &str, line: usize) -> (&str, usize) {
    let bytes = source.as_bytes();
    let mut current_line = 1usize;

    if line == 1 {
        // Fast path for first line
        let end = memchr_newline(bytes, 0);
        let text = strip_cr(&source[0..end]);
        return (text, 0);
    }

    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            current_line += 1;
            i += 1;
            if current_line == line {
                let end = memchr_newline(bytes, i);
                let text = strip_cr(&source[i..end]);
                return (text, i);
            }
        } else {
            i += 1;
        }
    }

    // Requested line not found — return empty
    ("", source.len())
}

/// 行の頭から `chars` 文字の UTF-16 の長さ。行より長ければ行の長さ
pub(crate) fn char_column_to_utf16(line_text: &str, chars: usize) -> u32 {
    line_text
        .chars()
        .take(chars)
        .map(char::len_utf16)
        .sum::<usize>() as u32
}

/// Find the next \n (or end of slice) starting from `start`.
#[inline]
fn memchr_newline(bytes: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < bytes.len() && bytes[i] != b'\n' {
        i += 1;
    }
    i
}

/// Strip a trailing \r if present (for CRLF handling).
#[inline]
fn strip_cr(s: &str) -> &str {
    s.strip_suffix('\r').unwrap_or(s)
}

// ============================================================================
// Expression Text Scanning Helpers
// ============================================================================

/// Find a number literal (full-width or half-width digits, with optional decimal point)
/// at the start of the text (after skipping whitespace).
/// Returns (start_byte, end_byte) within text.
pub(super) fn find_number_literal(text: &str) -> Option<(usize, usize)> {
    let trimmed_start = text.len() - text.trim_start().len();
    let mut chars = text[trimmed_start..].char_indices().peekable();
    let mut started = false;
    let mut end = trimmed_start;

    while let Some(&(i, c)) = chars.peek() {
        if is_digit_char(c) || (started && (c == '.' || c == '．')) {
            started = true;
            end = trimmed_start + i + c.len_utf8();
            chars.next();
        } else {
            break;
        }
    }

    if started {
        Some((trimmed_start, end))
    } else {
        None
    }
}

/// Check if a character is a digit (half-width or full-width).
#[inline]
fn is_digit_char(c: char) -> bool {
    c.is_ascii_digit() || ('０'..='９').contains(&c)
}

/// Find an opening parenthesis (half-width or full-width) in text.
/// Returns byte position.
pub(super) fn find_open_paren(text: &str) -> Option<usize> {
    for (i, c) in text.char_indices() {
        if c == '(' || c == '（' {
            return Some(i);
        }
    }
    None
}

/// Find matching closing parenthesis, respecting nesting.
/// `start` is the byte offset after the opening paren.
pub(super) fn find_close_paren(text: &str, start: usize) -> Option<usize> {
    let mut depth = 1i32;
    let mut i = start;
    // 文字列が始まれるのは項の頭だけ（`a「` の 「 はただの文字）
    let mut at_term_head = true;
    while let Some(c) = text[i..].chars().next() {
        match c {
            // 文字列の中の括弧は数えない
            '「' | '"' if at_term_head => {
                i = string_literal_end(text, i);
                at_term_head = false;
                continue;
            }
            '(' | '（' => depth += 1,
            ')' | '）' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        if !c.is_whitespace() {
            at_term_head = matches!(c, '(' | '（' | ',' | '、' | '，' | '=' | '＝' | ':' | '：')
                || is_chain_op_char(c);
        }
        i += c.len_utf8();
    }
    None
}

/// Get the byte length of the char at the given byte position.
#[inline]
pub(super) fn char_len_at(text: &str, byte_pos: usize) -> usize {
    text[byte_pos..].chars().next().map_or(1, |c| c.len_utf8())
}

/// Binary operator characters of the grammar
/// (`add`/`sub`/`mul`/`div`/`modulo`/`concat_op`).
#[inline]
fn is_chain_op_char(c: char) -> bool {
    matches!(
        c,
        '+' | '＋' | '-' | '－' | '*' | '＊' | '×' | '/' | '／' | '÷' | '%' | '％' | '&' | '＆'
    )
}

/// Scan an expression left to right once and return the (byte_pos, byte_len)
/// of each operator of its top-level binary chain.
///
/// An operator character counts only when it is at paren depth 0, outside a
/// string literal (`「…」` / `"…"`, any fence length), not at the start of a
/// term (so the sign of `－1` belongs to the term) and not right after
/// `＄`/`＠` (so `＄＊`, `＠＊`, `＄％` are markers).
pub(super) fn find_chain_ops(text: &str) -> Vec<(usize, usize)> {
    let mut ops = Vec::new();
    let mut depth = 0i32;
    let mut expect_term = true;
    let mut prev = ' ';
    let mut i = 0;
    while let Some(c) = text[i..].chars().next() {
        let mut next = i + c.len_utf8();
        match c {
            _ if c.is_whitespace() => {}
            '「' | '"' => next = string_literal_end(text, i),
            '(' | '（' => depth += 1,
            ')' | '）' => depth -= 1,
            _ if depth == 0
                && !expect_term
                && !matches!(prev, '＄' | '$' | '＠' | '@')
                && is_chain_op_char(c) =>
            {
                ops.push((i, c.len_utf8()));
                expect_term = true;
                prev = c;
                i = next;
                continue;
            }
            _ => {}
        }
        if !c.is_whitespace() {
            expect_term = false;
        }
        prev = c;
        i = next;
    }
    ops
}

/// The byte position just after the string literal (`「…」` / `"…"`, any fence
/// length) that opens at `i`: the fence is the run of opening chars, closed by
/// the same number of closing chars. Unclosed: just after the opening fence.
pub(super) fn string_literal_end(text: &str, i: usize) -> usize {
    let c = text[i..].chars().next().unwrap_or('"');
    let close = if c == '「' { '」' } else { '"' };
    let fence = text[i..].chars().take_while(|&x| x == c).count();
    let after_open = i + fence * c.len_utf8();
    let closing = close.to_string().repeat(fence);
    text[after_open..]
        .find(&closing)
        .map_or(after_open, |p| after_open + p + closing.len())
}

/// 行末のコメント: `from_byte`（ファイルの頭からのバイト・その行の本体の終わり）から
/// 空白を飛ばし、次が `＃`・`#` なら行末までを 1 つの COMMENT にする。それ以外は何もしない
pub(crate) fn push_trailing_comment(
    source: &str,
    line: usize,
    from_byte: usize,
    tokens: &mut Vec<RawToken>,
) {
    let line_text = get_line_text(source, line);
    let from = from_byte
        .saturating_sub(line_byte_offset(source, line))
        .min(line_text.len());
    let rest = line_text[from..].trim_start();
    if rest.starts_with(['＃', '#']) {
        let start = line_text.len() - rest.len();
        tokens.push(RawToken {
            line: (line - 1) as u32,
            start_char: utf8_offset_to_utf16(line_text, start),
            length: utf8_len_to_utf16(rest),
            token_type: token_type::COMMENT,
            modifiers: 0,
        });
    }
}

/// Find a dynamic reference `[＠@][＄$]` (plus `[＊*]` when `global`) followed by
/// `var_name` in text. Full-width/half-width markers may be mixed.
/// Returns (start_byte, end_byte) within text.
pub(super) fn find_dynamic_ref(text: &str, var_name: &str, global: bool) -> Option<(usize, usize)> {
    text.char_indices().find_map(|(i, _)| {
        let rest = text[i..]
            .strip_prefix(['＠', '@'])?
            .strip_prefix(['＄', '$'])?;
        let rest = if global {
            rest.strip_prefix(['＊', '*'])?
        } else {
            rest
        };
        let rest = rest.strip_prefix(var_name)?;
        Some((i, text.len() - rest.len()))
    })
}

/// `text` の先頭から続く表の道筋 `＾キー…` を、キーごとの (開始, 終了) バイト位置で返す。
/// 読めなくなった所で止める。
pub(super) fn field_path_spans(text: &str, fields: &[FieldKey]) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut pos = 0;
    for field in fields {
        let Some(rest) = text[pos..].strip_prefix(['＾', '^']) else {
            break;
        };
        let rest = match field {
            FieldKey::Name(name) => rest.strip_prefix(name.as_str()),
            FieldKey::Number(_) => {
                let n = rest
                    .find(|c: char| !(c.is_ascii_digit() || ('０'..='９').contains(&c)))
                    .unwrap_or(rest.len());
                (n > 0).then(|| &rest[n..])
            }
            FieldKey::Var { name, scope } => rest.strip_prefix(['＄', '$']).and_then(|r| {
                let r = match scope {
                    VarScope::Global => r.strip_prefix(['＊', '*'])?,
                    VarScope::Property => r.strip_prefix(['％', '%'])?,
                    _ => r,
                };
                r.strip_prefix(name.as_str())
            }),
        };
        let Some(rest) = rest else { break };
        let end = text.len() - rest.len();
        spans.push((pos, end));
        pos = end;
    }
    spans
}

/// Find the end of an argument in a comma/、-separated list.
/// Returns byte offset within the text where the argument ends.
pub(super) fn find_arg_end(text: &str) -> usize {
    let mut depth = 0i32;
    for (i, c) in text.char_indices() {
        match c {
            '(' | '（' => depth += 1,
            ')' | '）' => depth -= 1,
            '、' | ',' if depth == 0 => return i,
            _ => {}
        }
    }
    text.len()
}
