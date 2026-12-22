//! Tokenizer for sakura script wait insertion.
//!
//! Breaks input text into units and grapheme clusters, classified by character type for wait insertion.

use super::tag::{Shows, shows_of};
use crate::loader::TalkConfig;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use unicode_segmentation::UnicodeSegmentation;

/// Token kind for character classification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    /// Sakura script tag (e.g., `\h`, `\s[0]`, `\_w[500]`)
    SakuraScript,
    /// 台詞の間のト書きの置き場（`\![` 0x1F `cue,N]`）。待ちの並びを切らず、行末にもならない
    CueSlot,
    /// Period characters (。．. etc.)
    Period,
    /// Comma characters (、，, etc.)
    Comma,
    /// Strong emphasis characters (！？!? etc.)
    Strong,
    /// Leader characters (・‥… etc.)
    Leader,
    /// Line start prohibited characters (行頭禁則)
    LineStartProhibited,
    /// Line end prohibited characters (行末禁則)
    LineEndProhibited,
    /// General characters (all others)
    General,
}

/// Token representing a piece of text with its kind.
#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub text: String,
}

impl Token {
    /// Create a new token.
    pub fn new(kind: TokenKind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
        }
    }

    /// 見える字を出すトークンか（Lua の `unit_shows_text` の写し）。
    pub fn shows_text(&self) -> bool {
        shows_text(&self.kind, &self.text)
    }
}

impl TokenRef<'_> {
    /// 見える字を出すトークンか（`Token::shows_text` と同じ）。
    pub fn shows_text(&self) -> bool {
        shows_text(&self.kind, self.text)
    }
}

fn shows_text(kind: &TokenKind, t: &str) -> bool {
    if *kind != TokenKind::SakuraScript {
        return *kind != TokenKind::CueSlot;
    }
    shows_of(t.as_bytes()) != Shows::Nothing
}

/// テキストを借りたトークン。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenRef<'a> {
    pub kind: TokenKind,
    pub text: &'a str,
}

/// Character sets for token classification.
///
/// 各集合は `chars_*` の文字列を書記素クラスタに分けた項目と、各コードポイント（1 文字の文字列）の項目の和。
#[derive(Debug, Clone)]
pub struct CharSets {
    pub period: HashSet<String>,
    pub comma: HashSet<String>,
    pub strong: HashSet<String>,
    pub leader: HashSet<String>,
    pub line_start_prohibited: HashSet<String>,
    pub line_end_prohibited: HashSet<String>,
    /// 1 コードポイントの項目。字の順に並べ、二分探索で引く（SipHash は x86 で遅い）
    single: Vec<(char, TokenKind)>,
    /// 2 コードポイント以上の項目
    multi: HashMap<Box<str>, TokenKind>,
}

/// `chars_*` の文字列を、クラスタに分けた項目と各コードポイントの項目の和の集合にする。
fn cluster_items(s: &str) -> HashSet<String> {
    s.graphemes(true)
        .map(str::to_string)
        .chain(s.chars().map(String::from))
        .collect()
}

impl CharSets {
    /// Create CharSets from TalkConfig.
    pub fn from_config(config: &TalkConfig) -> Self {
        let period = cluster_items(&config.chars_period);
        let comma = cluster_items(&config.chars_comma);
        let strong = cluster_items(&config.chars_strong);
        let leader = cluster_items(&config.chars_leader);
        let line_start_prohibited = cluster_items(&config.chars_line_start_prohibited);
        let line_end_prohibited = cluster_items(&config.chars_line_end_prohibited);
        let mut table: HashMap<Box<str>, TokenKind> = HashMap::new();
        for (set, kind) in [
            (&period, TokenKind::Period),
            (&comma, TokenKind::Comma),
            (&strong, TokenKind::Strong),
            (&leader, TokenKind::Leader),
            (&line_start_prohibited, TokenKind::LineStartProhibited),
            (&line_end_prohibited, TokenKind::LineEndProhibited),
        ] {
            for item in set {
                table
                    .entry(item.as_str().into())
                    .or_insert_with(|| kind.clone());
            }
        }
        let (mut single, mut multi) = (Vec::new(), HashMap::new());
        for (item, kind) in table {
            let mut cs = item.chars();
            match (cs.next(), cs.next()) {
                (Some(c), None) => single.push((c, kind)),
                _ => {
                    multi.insert(item, kind);
                }
            }
        }
        single.sort_unstable_by_key(|x| x.0);
        Self {
            period,
            comma,
            strong,
            leader,
            line_start_prohibited,
            line_end_prohibited,
            single,
            multi,
        }
    }

    /// Classify one grapheme cluster into TokenKind.
    ///
    /// 2 段で引く: クラスタ全体を優先順で全種類 → 先頭のコードポイントを同じ優先順で全種類 → 一般。
    /// 2 つ目以降のコードポイントでは引かない。空の文字列は一般。
    ///
    /// Priority order (first match wins):
    /// 1. Period
    /// 2. Comma
    /// 3. Strong
    /// 4. Leader
    /// 5. LineStartProhibited
    /// 6. LineEndProhibited
    /// 7. General (fallback)
    pub fn classify(&self, cluster: &str) -> TokenKind {
        let Some(c) = cluster.chars().next() else {
            return TokenKind::General;
        };
        let multi = (c.len_utf8() < cluster.len()).then(|| self.multi.get(cluster));
        multi
            .flatten()
            .or_else(|| {
                let i = self.single.binary_search_by_key(&c, |x| x.0).ok()?;
                Some(&self.single[i].1)
            })
            .cloned()
            .unwrap_or(TokenKind::General)
    }
}

/// 書記素の区切りの性質が Other の字（前とも後ろともつながらない）。2 つ並べば必ず間で区切れる。
/// 結合する字（U+302A〜302F・U+3099〜309A・U+FF9E〜FF9F）を範囲から外してある。
fn lone_cluster_char(c: char) -> bool {
    matches!(c,
        ' '..='~'
        | '\u{3000}'..='\u{3029}'
        | '\u{3041}'..='\u{3096}'
        | '\u{309B}'..='\u{30FF}'
        | '\u{4E00}'..='\u{9FFF}'
        | '\u{FF01}'..='\u{FF60}')
}

/// 単位でない所の次のクラスタ。2 つ目以降のコードポイントの `\` の手前で切る（単位を食わせない）。
pub(crate) fn next_cluster(s: &str) -> &str {
    let mut cs = s.chars();
    if let Some(c) = cs.next()
        && lone_cluster_char(c)
        && cs.next().is_none_or(lone_cluster_char)
    {
        return &s[..c.len_utf8()];
    }
    let cluster = s.graphemes(true).next().unwrap_or(s);
    let cut = cluster.char_indices().skip(1).find(|&(_, c)| c == '\\');
    &cluster[..cut.map_or(cluster.len(), |(i, _)| i)]
}

/// 組み立てが台詞の中に置くト書きの置き場か（`\![` 0x1F `cue,` 数字 `]`）。
fn is_cue_slot(tag: &str) -> bool {
    tag.strip_prefix("\\![\u{1f}cue,")
        .and_then(|rest| rest.strip_suffix(']'))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Tokenizer for sakura script text.
///
/// Tokenizes input text by detecting sakura script tags first (priority),
/// then classifying each extended grapheme cluster (`next_cluster`) by its type.
pub struct Tokenizer {
    sakura_tag_regex: Regex,
    anchored_tag_regex: Regex,
    char_sets: CharSets,
}

/// タグの引数 1 つ分（ARG）。`SAKURA_TAG_PATTERN` の中に 2 回現れる（先頭の引数と `,` の後ろの引数）。
/// 先頭の任意の引用 `"…"`（中の `""` は 1 文字）と、「`\` ＋ 1 文字の組・`]` `\` `,` 以外の 1 文字」の並び。
/// 引用の直後と、引用の無い ARG の先頭は `"` で始まれない（引用は引数の先頭でだけ開く）。
macro_rules! sakura_tag_arg {
    () => {
        r#"(?:"(?:[^"]|"")*")?(?:(?:\\.|[^\]\\,"])(?:\\.|[^\]\\,])*)?"#
    };
}

impl Tokenizer {
    /// 単位（タグ・エスケープ・囲み）に一致する正規表現。タグの読み取りの正。
    /// 選択肢は左から優先する。
    ///   1. 囲み       `\_?` … 次の `\_?`（最短一致）／ `\_!` … 次の `\_!`
    ///   2. エスケープ `\\` `\%`
    ///   3. タグ       `\` ＋（`[spb]` ＋ 数字 | `w` ＋ 1〜9 | `_` 0〜2 個 ＋ 名前の 1 文字 ＋ 任意の引数）
    ///
    /// 引数は `[` ARG (`,` ARG)* `]`（ARG は `sakura_tag_arg!`）。閉じなければ名前までがタグになる。
    /// 名前の後ろの文字は一致に入らず、クラスタとして分類される（`\nHello` は `\n` ＋ `Hello`）。
    /// 一致はすべて `TokenKind::SakuraScript`（ト書きの置き場は `TokenKind::CueSlot`）になるので、ウェイトは付かず、
    /// 改行推定では幅 0 として前の文字に付いて運ばれる。
    /// `(?s)` は `.` を改行にも一致させる（テキストに改行文字があっても囲みの読みが変わらない）。
    ///
    /// # ReDoS Safety
    /// - 先読みも後方参照も使わない。Rust の `regex` クレートは線形時間で一致を求めるため、
    ///   入力がどうであれ ReDoS は起きない。
    /// - 後戻りの有無で結果が変わらない形にしてある。引用の無い ARG は `"` で始まれず、
    ///   引用の直後も `"` で始まれないので、引数の先頭の `"` は引用として読むしかない。
    ///   引用の中の `""` は「中の 1 文字」と読んでも「閉じて開き直す」と読んでも同じ状態になる。
    ///   そのため左から 1 回読むだけの読み取り（`tag_at`・pest の文法）と結果が一致する。
    pub const SAKURA_TAG_PATTERN: &'static str = concat!(
        r"(?s)\\_\?.*?\\_\?|\\_!.*?\\_!",
        r"|\\[\\%]",
        r"|\\(?:[spb][0-9]|w[1-9]|_{0,2}[0-9A-Za-z!+*?&-](?:\[",
        sakura_tag_arg!(),
        r"(?:,",
        sakura_tag_arg!(),
        r")*\])?)",
    );
    /// Create a new Tokenizer from TalkConfig.
    ///
    /// # Arguments
    /// * `config` - TalkConfig for character sets
    ///
    /// # Returns
    /// * `Ok(Tokenizer)` - Successfully created tokenizer
    /// * `Err(regex::Error)` - Failed to compile regex
    pub fn new(config: &TalkConfig) -> Result<Self, regex::Error> {
        let sakura_tag_regex = Regex::new(Self::SAKURA_TAG_PATTERN)?;
        // 先頭で一致しない `\` のときに、後ろまで探しに行かせない。
        let anchored_tag_regex = Regex::new(&format!(r"\A(?:{})", Self::SAKURA_TAG_PATTERN))?;
        let char_sets = CharSets::from_config(config);

        Ok(Self {
            sakura_tag_regex,
            anchored_tag_regex,
            char_sets,
        })
    }

    /// Get a reference to the sakura tag regex.
    pub fn tag_regex(&self) -> &Regex {
        &self.sakura_tag_regex
    }

    /// Tokenize input text.
    ///
    /// Sakura script tags are matched first (highest priority).
    /// Other text is split into grapheme clusters (`next_cluster`), one token per cluster.
    ///
    /// # Arguments
    /// * `input` - Input text to tokenize
    ///
    /// # Returns
    /// Vector of tokens in input order
    pub fn tokenize(&self, input: &str) -> Vec<Token> {
        let mut tokens = Vec::new();
        self.tokenize_into(input, &mut tokens);
        tokens
            .into_iter()
            .map(|t| Token::new(t.kind, t.text))
            .collect()
    }

    /// 入力を借りたトークンに分け、`out` の後ろに足す（`tokenize` と同じ並び）。
    pub fn tokenize_into<'a>(&self, input: &'a str, out: &mut Vec<TokenRef<'a>>) {
        let mut pos = 0;
        let bytes = input.as_bytes();

        while pos < input.len() {
            let rest = &input[pos..];
            if bytes[pos] == b'\\'
                && let Some(mat) = self.anchored_tag_regex.find(rest)
            {
                let text = mat.as_str();
                let kind = if is_cue_slot(text) {
                    TokenKind::CueSlot
                } else {
                    TokenKind::SakuraScript
                };
                out.push(TokenRef { kind, text });
                pos += text.len();
                continue;
            }

            let text = next_cluster(rest);
            out.push(TokenRef {
                kind: self.char_sets.classify(text),
                text,
            });
            pos += text.len();
        }
    }
}

#[cfg(test)]
#[path = "tokenizer_tests.rs"]
mod tests;
