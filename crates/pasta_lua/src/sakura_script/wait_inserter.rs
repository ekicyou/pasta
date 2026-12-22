//! Wait insertion logic for sakura script.
//!
//! Inserts `\_w[ms]` wait tags based on token types and wait values.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::loader::TalkConfig;

use super::tokenizer::{Token, TokenKind, TokenRef};

/// ウェイトの挿入が読むトークンの形（所有・借用の両方）。
pub trait WaitToken {
    fn kind(&self) -> &TokenKind;
    fn text(&self) -> &str;
}

impl WaitToken for Token {
    fn kind(&self) -> &TokenKind {
        &self.kind
    }
    fn text(&self) -> &str {
        &self.text
    }
}

impl WaitToken for TokenRef<'_> {
    fn kind(&self) -> &TokenKind {
        &self.kind
    }
    fn text(&self) -> &str {
        self.text
    }
}

/// Wait values in milliseconds.
#[derive(Debug, Clone, Default)]
pub struct WaitValues {
    /// Wait for general characters (default: 50ms)
    pub normal: i64,
    /// Wait for period characters (default: 1000ms)
    pub period: i64,
    /// Wait for comma characters (default: 500ms)
    pub comma: i64,
    /// Wait for strong emphasis characters (default: 500ms)
    pub strong: i64,
    /// Wait for leader characters (default: 200ms)
    pub leader: i64,
    /// 行末の待ち（アクター → [talk] で決めたもの）
    pub line_end: LineEndWaits,
}

/// 行末の待ちの値（書かれていなければ None）
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineEndWaits {
    pub normal: Option<i64>,
    pub period: Option<i64>,
    pub comma: Option<i64>,
    pub strong: Option<i64>,
    pub leader: Option<i64>,
}

impl LineEndWaits {
    /// どれか 1 つでも書かれているか
    pub fn any(&self) -> bool {
        [
            self.normal,
            self.period,
            self.comma,
            self.strong,
            self.leader,
        ]
        .iter()
        .any(Option::is_some)
    }

    fn get(&self, kind: &TokenKind) -> Option<i64> {
        match kind {
            TokenKind::General => self.normal,
            TokenKind::Period => self.period,
            TokenKind::Comma => self.comma,
            TokenKind::Strong => self.strong,
            TokenKind::Leader => self.leader,
            _ => None,
        }
    }
}

/// テキストの中の 1 つの行末
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineEnd {
    /// 行末の字の終わりのバイト位置（テキストの頭からのバイト数）
    pub end: usize,
    /// 行末の並びのすぐ後ろに作者の `\_w[…]` が続くか
    pub author_wait: bool,
}

impl WaitValues {
    /// Create WaitValues from TalkConfig.
    pub fn from_config(config: &TalkConfig) -> Self {
        Self {
            normal: config.script_wait_normal,
            period: config.script_wait_period,
            comma: config.script_wait_comma,
            strong: config.script_wait_strong,
            leader: config.script_wait_leader,
            line_end: LineEndWaits {
                normal: config.script_wait_normal_eol,
                period: config.script_wait_period_eol,
                comma: config.script_wait_comma_eol,
                strong: config.script_wait_strong_eol,
                leader: config.script_wait_leader_eol,
            },
        }
    }

    /// 字の種類の行末の値（行末のキーが無ければ行の途中の値）。待ちを持たない種類は None
    pub fn line_end_value(&self, kind: &TokenKind) -> Option<i64> {
        self.line_end.get(kind).or(self.get_wait(kind))
    }

    /// Get wait value for a token kind.
    ///
    /// Returns None for SakuraScript and LineEndProhibited (no wait).
    pub fn get_wait(&self, kind: &TokenKind) -> Option<i64> {
        match kind {
            TokenKind::SakuraScript | TokenKind::CueSlot => None,
            TokenKind::LineEndProhibited => None,
            TokenKind::General => Some(self.normal),
            TokenKind::Period => Some(self.period),
            TokenKind::Comma => Some(self.comma),
            TokenKind::Strong => Some(self.strong),
            TokenKind::Leader => Some(self.leader),
            TokenKind::LineStartProhibited => None, // Handled specially in consecutive processing
        }
    }
}

/// Insert wait tags into token sequence.
///
/// # Rules
/// 1. SakuraScript and LineEndProhibited tokens: no wait
/// 2. General tokens: insert (normal - 50)ms after each cluster
/// 3. Leader tokens: insert (leader - 50)ms after each cluster
/// 4. Period/Comma/Strong/LineStartProhibited: accumulate until end of consecutive run
/// 5. At end of consecutive punctuation: insert (max_wait - 50)ms
/// 6. If calculated wait <= 0, skip insertion
/// 7. At a line end a line-end key applies to, its run gets one line-end wait
///    instead (none when the author's `\_w[…]` follows)
///
/// # Arguments
/// * `tokens` - Token sequence
/// * `wait_values` - Wait values in milliseconds
/// * `line_ends` - Line ends in the text (empty keeps the mid-line output)
///
/// # Returns
/// String with wait tags inserted
pub fn insert_waits(tokens: &[Token], wait_values: &WaitValues, line_ends: &[LineEnd]) -> String {
    let mut result = String::new();
    insert_waits_into(&mut result, tokens, wait_values, line_ends);
    result
}

/// ウェイトを挿入した結果を `result` の後ろに書く（`insert_waits` と同じ計算）。
pub fn insert_waits_into<T: WaitToken>(
    result: &mut String,
    tokens: &[T],
    wait_values: &WaitValues,
    line_ends: &[LineEnd],
) {
    insert_waits_at(result, tokens, wait_values, line_ends, None);
}

/// `insert_waits_into` と同じ。`starts` があれば、各トークンを書いた位置（書き始めからのバイト数）を順に足す。
/// 足すウェイトのタグはトークンの間にだけ入る
pub(crate) fn insert_waits_at<T: WaitToken>(
    result: &mut String,
    tokens: &[T],
    wait_values: &WaitValues,
    line_ends: &[LineEnd],
    mut starts: Option<&mut Vec<usize>>,
) {
    let plans = plan_line_ends(tokens, wait_values, line_ends);
    let mut plans = plans.iter().peekable();
    let mut pending_max_wait: Option<i64> = None;
    let mut pending_text = String::new();
    let base = result.len();
    macro_rules! mark {
        () => {
            if let Some(s) = starts.as_deref_mut() {
                s.push(result.len() + pending_text.len() - base);
            }
        };
    }

    for (i, token) in tokens.iter().enumerate() {
        if let Some(&&plan) = plans.peek()
            && plan.start <= i
        {
            if i == plan.start {
                flush_pending(result, &mut pending_text, &mut pending_max_wait);
            }
            mark!();
            pending_text.push_str(token.text());
            if i == plan.end {
                pending_max_wait = plan.wait;
                flush_pending(result, &mut pending_text, &mut pending_max_wait);
                plans.next();
            }
            continue;
        }

        match token.kind() {
            // Rule 1: SakuraScript - output as-is, flush pending if any
            TokenKind::SakuraScript => {
                flush_pending(result, &mut pending_text, &mut pending_max_wait);
                mark!();
                result.push_str(token.text());
            }

            // 句読点の並びの途中なら並びに入れ、並びの待ちを置き場の後ろへ送る
            TokenKind::CueSlot if !pending_text.is_empty() => {
                mark!();
                pending_text.push_str(token.text());
            }
            TokenKind::CueSlot => {
                mark!();
                result.push_str(token.text());
            }

            // Rule 1: LineEndProhibited - output as-is, flush pending if any
            TokenKind::LineEndProhibited => {
                flush_pending(result, &mut pending_text, &mut pending_max_wait);
                mark!();
                result.push_str(token.text());
            }

            // Rule 2: General - output with one wait per token (cluster)
            TokenKind::General => {
                flush_pending(result, &mut pending_text, &mut pending_max_wait);
                mark!();
                append_with_wait(result, token.text(), wait_values.normal);
            }

            // Rule 3: Leader - output with one wait per token (cluster)
            TokenKind::Leader => {
                flush_pending(result, &mut pending_text, &mut pending_max_wait);
                mark!();
                append_with_wait(result, token.text(), wait_values.leader);
            }

            // Rules 4-5: Punctuation - accumulate and track max
            TokenKind::Period
            | TokenKind::Comma
            | TokenKind::Strong
            | TokenKind::LineStartProhibited => {
                let wait = match token.kind() {
                    TokenKind::Period => wait_values.period,
                    TokenKind::Comma => wait_values.comma,
                    TokenKind::Strong => wait_values.strong,
                    TokenKind::LineStartProhibited => {
                        // LineStartProhibited doesn't add its own wait, but extends the pending run
                        pending_max_wait.unwrap_or(0)
                    }
                    // SAFETY: The outer match arm constrains token.kind to exactly
                    // Period | Comma | Strong | LineStartProhibited. All four
                    // variants are exhaustively handled above, so this branch
                    // is provably unreachable.
                    _ => unreachable!(),
                };

                mark!();
                pending_text.push_str(token.text());
                pending_max_wait = Some(pending_max_wait.map_or(wait, |m| m.max(wait)));
            }
        }
    }

    flush_pending(result, &mut pending_text, &mut pending_max_wait);
}

/// 1 つの効く行末の計画
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LineEndPlan {
    /// 並びの頭のトークンの添字（`す」` の `す`、句読点の並びの頭、または行末のトークン自身）
    start: usize,
    /// 行末のトークンの添字
    end: usize,
    /// 入れる値（50 を引く前）。直後に作者の待ちがあれば None
    wait: Option<i64>,
}

/// 効く行末ごとの計画を、添字の順に決める
fn plan_line_ends<T: WaitToken>(
    tokens: &[T],
    wait_values: &WaitValues,
    line_ends: &[LineEnd],
) -> Vec<LineEndPlan> {
    if line_ends.is_empty() || !wait_values.line_end.any() {
        return Vec::new();
    }

    let token_ends: Vec<usize> = tokens
        .iter()
        .scan(0, |pos, t| {
            *pos += t.text().len();
            Some(*pos)
        })
        .collect();

    // 行末のトークンの添字 → 作者の待ちが続くか
    let mut targets: BTreeMap<usize, bool> = BTreeMap::new();
    for line_end in line_ends {
        let k = token_ends.partition_point(|&e| e < line_end.end);
        if token_ends.get(k) != Some(&line_end.end) {
            continue;
        }
        let token = &tokens[k];
        // 単独の `\` の後ろの待ちは `\\` になるので、行の途中と同じく入れない
        if matches!(
            token.kind(),
            TokenKind::SakuraScript | TokenKind::CueSlot | TokenKind::LineEndProhibited
        ) || token.text() == "\\"
        {
            continue;
        }
        *targets.entry(k).or_default() |= line_end.author_wait;
    }

    let mut plans = Vec::new();
    // 効く行末の次から並びが始まる
    let mut floor = 0;
    for (&k, &author_wait) in &targets {
        let (start, kinds): (usize, Vec<&TokenKind>) = match tokens[k].kind() {
            kind @ (TokenKind::General | TokenKind::Leader) => (k, vec![kind]),
            _ => {
                let mut start = k;
                while start > floor && in_run(tokens[start - 1].kind()) {
                    start -= 1;
                }
                let puncts: Vec<&TokenKind> = tokens[start..=k]
                    .iter()
                    .map(|t| t.kind())
                    .filter(|kind| {
                        !matches!(kind, TokenKind::LineStartProhibited | TokenKind::CueSlot)
                    })
                    .collect();
                if !puncts.is_empty() {
                    (start, puncts)
                } else {
                    // 行頭禁則の字だけの並びは、直前のふつうの字・リーダーにつく
                    match start.checked_sub(1).map(|j| (j, tokens[j].kind())) {
                        Some((j, kind @ (TokenKind::General | TokenKind::Leader)))
                            if !targets.contains_key(&j) =>
                        {
                            (j, vec![kind])
                        }
                        _ => continue,
                    }
                }
            }
        };

        if !kinds
            .iter()
            .any(|kind| wait_values.line_end.get(kind).is_some())
        {
            continue;
        }
        let value = kinds
            .iter()
            .filter_map(|kind| wait_values.line_end_value(kind))
            .max();
        plans.push(LineEndPlan {
            start,
            end: k,
            wait: if author_wait { None } else { value },
        });
        floor = k + 1;
    }
    plans
}

fn in_run(kind: &TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Period
            | TokenKind::Comma
            | TokenKind::Strong
            | TokenKind::LineStartProhibited
            | TokenKind::CueSlot
    )
}

/// Flush pending punctuation with wait tag.
fn flush_pending(
    result: &mut String,
    pending_text: &mut String,
    pending_max_wait: &mut Option<i64>,
) {
    if !pending_text.is_empty() {
        result.push_str(pending_text);

        // A cluster that ends in `\` is a lone `\`; a wait right after it would form `\\`.
        if let Some(max_wait) = pending_max_wait.take() {
            let effective_wait = max_wait - 50;
            if effective_wait > 0 && !pending_text.ends_with('\\') {
                let _ = write!(result, r"\_w[{effective_wait}]");
            }
        }

        pending_text.clear();
    }
    *pending_max_wait = None;
}

/// Append one token (one cluster) followed by one wait.
fn append_with_wait(result: &mut String, text: &str, wait_ms: i64) {
    let effective_wait = wait_ms - 50;
    result.push_str(text);
    // Units never reach here, so a lone `\` starts no unit. A wait right after it
    // would form `\\` (an escape), so its wait goes after the next cluster.
    if effective_wait > 0 && text != "\\" {
        let _ = write!(result, r"\_w[{effective_wait}]");
    }
}

#[cfg(test)]
#[path = "wait_inserter_tests.rs"]
mod tests;
