//! 速くする前のトークナイザの写しと今の `Tokenizer::tokenize` のトークンの並びを比べる。
//!
//! 台詞の写しで違いが出たとき、トークナイザか後ろの段かを見分けるために置く。

use super::talk_reference_test::{Rng, gen_text};
use pasta_lua::loader::TalkConfig;
use pasta_lua::sakura_script::tokenizer::{TokenKind, Tokenizer};
use regex::Regex;
use std::collections::HashSet;
use unicode_segmentation::UnicodeSegmentation;

const SEED: u64 = 0x70c0_2026_1218_0002;
const COUNT: usize = 3000;
/// 速くする前の `Tokenizer::SAKURA_TAG_PATTERN` の値。今の定数を引かず、写しとして固める。
const FROZEN_TAG_PATTERN: &str = r#"(?s)\\_\?.*?\\_\?|\\_!.*?\\_!|\\[\\%]|\\(?:[spb][0-9]|w[1-9]|_{0,2}[0-9A-Za-z!+*?&-](?:\[(?:"(?:[^"]|"")*")?(?:(?:\\.|[^\]\\,"])(?:\\.|[^\]\\,])*)?(?:,(?:"(?:[^"]|"")*")?(?:(?:\\.|[^\]\\,"])(?:\\.|[^\]\\,])*)?)*\])?)"#;

struct ReferenceTokenizer {
    tag: Regex,
    sets: [(HashSet<String>, TokenKind); 6],
}

fn cluster_items(s: &str) -> HashSet<String> {
    s.graphemes(true)
        .map(str::to_string)
        .chain(s.chars().map(String::from))
        .collect()
}

fn next_cluster(s: &str) -> &str {
    let cluster = s.graphemes(true).next().unwrap_or(s);
    let cut = cluster.char_indices().skip(1).find(|&(_, c)| c == '\\');
    &cluster[..cut.map_or(cluster.len(), |(i, _)| i)]
}

fn is_cue_slot(tag: &str) -> bool {
    tag.strip_prefix("\\![\u{1f}cue,")
        .and_then(|rest| rest.strip_suffix(']'))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

impl ReferenceTokenizer {
    fn new(c: &TalkConfig) -> Self {
        Self {
            tag: Regex::new(FROZEN_TAG_PATTERN).unwrap(),
            sets: [
                (cluster_items(&c.chars_period), TokenKind::Period),
                (cluster_items(&c.chars_comma), TokenKind::Comma),
                (cluster_items(&c.chars_strong), TokenKind::Strong),
                (cluster_items(&c.chars_leader), TokenKind::Leader),
                (
                    cluster_items(&c.chars_line_start_prohibited),
                    TokenKind::LineStartProhibited,
                ),
                (
                    cluster_items(&c.chars_line_end_prohibited),
                    TokenKind::LineEndProhibited,
                ),
            ],
        }
    }

    fn classify(&self, cluster: &str) -> TokenKind {
        let first = cluster.chars().next().map(String::from);
        std::iter::once(cluster)
            .chain(first.as_deref())
            .find_map(|key| {
                self.sets
                    .iter()
                    .find_map(|(set, kind)| set.contains(key).then(|| kind.clone()))
            })
            .unwrap_or(TokenKind::General)
    }

    fn tokenize(&self, input: &str) -> Vec<(TokenKind, String)> {
        let mut tokens = Vec::new();
        let mut pos = 0;
        let bytes = input.as_bytes();
        while pos < input.len() {
            if bytes[pos] == b'\\'
                && let Some(mat) = self.tag.find(&input[pos..])
                && mat.start() == 0
            {
                let kind = if is_cue_slot(mat.as_str()) {
                    TokenKind::CueSlot
                } else {
                    TokenKind::SakuraScript
                };
                tokens.push((kind, mat.as_str().to_string()));
                pos += mat.len();
                continue;
            }
            let cluster = next_cluster(&input[pos..]);
            tokens.push((self.classify(cluster), cluster.to_string()));
            pos += cluster.len();
        }
        tokens
    }
}

#[test]
fn 今のトークナイザは速くする前の写しと同じトークンの並びを返す() {
    let config = TalkConfig::default();
    let reference = ReferenceTokenizer::new(&config);
    let live = Tokenizer::new(&config).unwrap();
    let mut rng = Rng::new(SEED);
    let mut kinds_seen = HashSet::new();
    for _ in 0..COUNT {
        let text = gen_text(&mut rng);
        let want = reference.tokenize(&text);
        let got: Vec<(TokenKind, String)> = live
            .tokenize(&text)
            .into_iter()
            .map(|t| (t.kind, t.text))
            .collect();
        assert_eq!(got, want, "text={text:?}");
        kinds_seen.extend(want.into_iter().map(|(k, _)| format!("{k:?}")));
    }
    for kind in [
        "SakuraScript",
        "CueSlot",
        "Period",
        "Comma",
        "Strong",
        "Leader",
        "LineStartProhibited",
        "LineEndProhibited",
        "General",
    ] {
        assert!(kinds_seen.contains(kind), "{kind} が出ていない");
    }
}
