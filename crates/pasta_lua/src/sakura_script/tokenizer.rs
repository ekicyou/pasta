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
mod tests {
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
}
