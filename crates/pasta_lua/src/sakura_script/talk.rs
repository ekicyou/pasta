//! 台詞の変換: アクターの設定の読み取り・ウェイトの挿入・改行を 1 か所にまとめる。

use super::tag::{Concern, concern_of};
use super::{SakuraScriptState, line_breaker, tokenizer, wait_inserter};
use mlua::{FromLua, Lua, Result as LuaResult, Table, Value};
use pasta_core::LINE_END_WAIT_KEYS;
use std::ops::Range;
use tokenizer::TokenRef;
use wait_inserter::{LineEnd, LineEndWaits, WaitValues};

/// 素通しの変換 `_internal.talk_passthrough` を `_internal` の表に登録する。
pub(super) fn register_internal(lua: &mlua::Lua, internal: &Table) -> LuaResult<()> {
    internal.set(
        "talk_passthrough",
        lua.create_function(
            |lua, (_actor, text): (Value, Option<mlua::LuaString>)| match text {
                Some(s) => Ok(s),
                None => lua.create_string(""),
            },
        )?,
    )
}

/// アクターの台詞の設定のキー。並びは `read_actor_talk` が読む順
pub(crate) const ACTOR_TALK_KEYS: [&str; 13] = {
    let [ne, pe, ce, se, le] = LINE_END_WAIT_KEYS;
    [
        "script_wait_normal",
        "script_wait_period",
        "script_wait_comma",
        "script_wait_strong",
        "script_wait_leader",
        ne,
        pe,
        ce,
        se,
        le,
        "budoux",
        "budoux_newlines",
        "budoux_jump",
    ]
};

/// アクターから読んだ台詞の設定
pub(crate) struct ActorTalk {
    pub waits: WaitValues,
    pub widths: Vec<usize>,
    pub jump_widths: Vec<usize>,
    pub newline: String,
}

/// アクターの台詞の設定を読む。`field(i)` は `ACTOR_TALK_KEYS[i]` の値を返す。
///
/// 待ちの値は数に直せなければ既定（アクター → `[talk]` → 組み込み）。`budoux` が空でない表のときだけ
/// `budoux_newlines`・`budoux_jump` を読む。`raw` なら幅の表を `raw_get` で読む
pub(crate) fn read_actor_talk(
    lua: &Lua,
    defaults: &WaitValues,
    mut field: impl FnMut(usize) -> LuaResult<Value>,
    raw: bool,
) -> LuaResult<ActorTalk> {
    let mut int = |i: usize| field(i).ok().and_then(|v| i64::from_lua(v, lua).ok());
    let d = &defaults.line_end;
    let waits = WaitValues {
        normal: int(0).unwrap_or(defaults.normal),
        period: int(1).unwrap_or(defaults.period),
        comma: int(2).unwrap_or(defaults.comma),
        strong: int(3).unwrap_or(defaults.strong),
        leader: int(4).unwrap_or(defaults.leader),
        line_end: LineEndWaits {
            normal: int(5).or(d.normal),
            period: int(6).or(d.period),
            comma: int(7).or(d.comma),
            strong: int(8).or(d.strong),
            leader: int(9).or(d.leader),
        },
    };
    let mut at = ActorTalk {
        waits,
        widths: Vec::new(),
        jump_widths: Vec::new(),
        newline: newline_for_ratio(None),
    };
    if let Value::Table(w) = field(10)? {
        at.widths = widths_of(&w, raw)?;
    }
    if at.widths.is_empty() {
        return Ok(at);
    }
    let ratio = Option::<f64>::from_lua(field(11)?, lua).map_err(|e| {
        mlua::Error::external(format!("budoux_newlines は数値で書いてください: {e}"))
    })?;
    at.newline = newline_for_ratio(ratio);
    if let Value::Table(j) = field(12)? {
        at.jump_widths = widths_of(&j, raw)?;
    }
    Ok(at)
}

/// 幅の並びを読む。整数でない要素は Lua のエラー
pub(super) fn widths_of(t: &Table, raw: bool) -> LuaResult<Vec<usize>> {
    let mut v = Vec::new();
    for i in 1..=t.raw_len() {
        let w: i64 = if raw { t.raw_get(i)? } else { t.get(i)? };
        v.push(w as usize);
    }
    Ok(v)
}

/// 変換の設定
pub(crate) struct TalkOptions<'a> {
    /// None なら最後の見える字を行末とする
    pub line_ends: Option<&'a [LineEnd]>,
    pub no_wait: bool,
}

/// text を変換して out の後ろに足す。column があれば始めの状態として読み、終わりの状態に書き換える。
///
/// concerns があれば、見た目と装いに関わる単位（text の中の範囲）を順に足す。戻り値が偽のときは、
/// 足したウェイトが前の単位とつながって出力の単位が入力と違いうるので、呼び手は出力を読み直す
pub(crate) fn convert(
    state: &SakuraScriptState,
    actor: &ActorTalk,
    text: &str,
    column: Option<&mut line_breaker::Column>,
    opts: &TalkOptions,
    concerns: Option<&mut Vec<(Range<usize>, Concern)>>,
    out: &mut String,
) -> bool {
    // トークンは多くても 1 バイトに 1 つなので、伸ばし直しが起きない
    let mut tokens = Vec::with_capacity(text.len());
    state.tokenizer.tokenize_into(text, &mut tokens);
    let joins = waits_may_join(&tokens);
    if let Some(concerns) = concerns {
        let mut pos = 0;
        for t in &tokens {
            let end = pos + t.text.len();
            if t.kind == tokenizer::TokenKind::SakuraScript {
                let c = concern_of(t.text.as_bytes());
                if c != Concern::Nothing {
                    concerns.push((pos..end, c));
                }
            }
            pos = end;
        }
    }

    let mut waits = actor.waits.clone();
    let defaults;
    let line_ends: &[LineEnd] = if opts.no_wait {
        waits.period = 0;
        waits.comma = 0;
        waits.strong = 0;
        &[]
    } else {
        match opts.line_ends {
            Some(e) => e,
            None => {
                defaults = default_line_ends(&tokens);
                &defaults
            }
        }
    };
    let start = out.len();
    let mut starts = Vec::new();
    let from_tokens = !actor.widths.is_empty() && !joins;
    wait_inserter::insert_waits_at(
        out,
        &tokens,
        &waits,
        line_ends,
        from_tokens.then_some(&mut starts),
    );

    // budoux の改行（列の状態を受け取ったら、budoux が無くても状態は進める）
    if actor.widths.is_empty() && column.is_none() {
        return !joins;
    }
    let mut col = column.as_deref().copied().unwrap_or_default();
    let rule = line_breaker::BreakRule {
        widths: &actor.widths,
        jump_widths: &actor.jump_widths,
        newline: &actor.newline,
    };
    if actor.widths.is_empty() && !joins {
        line_breaker::advance_column(&tokens, &rule, &mut col);
    } else if from_tokens {
        let broken = line_breaker::break_lines_from_tokens(
            &out[start..],
            &tokens,
            &starts,
            &rule,
            &mut col,
            &state.budoux_parser,
        );
        out.truncate(start);
        out.push_str(&broken);
    } else {
        let broken = line_breaker::break_lines_impl(
            &out[start..],
            &rule,
            &mut col,
            state.tokenizer.tag_regex(),
            &state.budoux_parser,
        );
        out.truncate(start);
        out.push_str(&broken);
    }
    if let Some(c) = column {
        *c = col;
    }
    !joins
}

/// `talk_to_script` の本体。引数を読んで `convert` を呼ぶ。空の台詞はアクターを読む前に返す
pub(super) fn talk_to_script(
    state: &SakuraScriptState,
    lua: &Lua,
    actor: Value,
    talk: Option<String>,
    column: Option<Table>,
    line_ends: Value,
    opts: Option<Table>,
) -> LuaResult<String> {
    let talk = match talk {
        Some(s) if !s.is_empty() => s,
        _ => return Ok(String::new()),
    };
    let no_wait = match &opts {
        Some(t) => t.get::<bool>("no_wait")?,
        None => false,
    };
    let line_ends = match &line_ends {
        Value::Nil => None,
        Value::Table(t) => Some(read_line_ends(t, talk.len())?),
        _ => return Err(mlua::Error::external(LINE_ENDS_SHAPE_ERROR)),
    };
    let actor = read_actor_talk(
        lua,
        &state.default_wait_values,
        |i| match &actor {
            Value::Table(t) => t.get::<Value>(ACTOR_TALK_KEYS[i]),
            _ => Ok(Value::Nil),
        },
        false,
    )?;
    let mut col = match &column {
        Some(t) => Some(read_column(t)?),
        None => None,
    };
    let mut result = String::with_capacity(talk.len() * 2);
    let opts = TalkOptions {
        line_ends: line_ends.as_deref(),
        no_wait,
    };
    convert(state, &actor, &talk, col.as_mut(), &opts, None, &mut result);
    // 成功した後にだけ書き戻す
    if let (Some(t), Some(c)) = (&column, &col) {
        write_column(t, c)?;
    }
    Ok(result)
}

// 足したウェイトのタグは列を動かさないので、ふつうはトークンから進めても出力を読み直したのと同じ状態になる。
// 違うのは足したタグが前とつながるときだけ: 閉じない `[` の引数を足したタグの `]` が閉じるときと、
// 単独の `\` と足したタグの `\` が `\\` になるとき（作者が `\` を句読点の字に入れると起きる）。
fn waits_may_join(tokens: &[TokenRef]) -> bool {
    tokens.iter().any(|t| t.text == "\\")
        || tokens
            .windows(2)
            .any(|w| w[0].kind == tokenizer::TokenKind::SakuraScript && w[1].text.starts_with('['))
}

/// 倍率から改行の文字列を作る。None・N が 100 なら `\n`、それ以外は `\n[N]`。
/// N は Lua の `math.floor(ratio * 100)` と同じ値。
fn newline_for_ratio(ratio: Option<f64>) -> String {
    match ratio.map(|r| (r * 100.0).floor() as i64) {
        None | Some(100) => r"\n".to_string(),
        Some(n) => format!(r"\n[{n}]"),
    }
}

/// Lua の表から列の状態を読む。無いフィールドは line = 1・width = 0・jump = false。
fn read_column(t: &Table) -> LuaResult<line_breaker::Column> {
    Ok(line_breaker::Column {
        line: t.get::<Option<i64>>("line")?.unwrap_or(1).max(1) as usize,
        width: t.get::<Option<i64>>("width")?.unwrap_or(0).max(0) as usize,
        jump: t.get::<bool>("jump")?,
    })
}

/// 列の状態を Lua の表に書く。
fn write_column(t: &Table, c: &line_breaker::Column) -> LuaResult<()> {
    t.set("line", c.line)?;
    t.set("width", c.width)?;
    t.set("jump", c.jump)
}

const LINE_ENDS_SHAPE_ERROR: &str =
    "talk_to_script の line_ends は { pos = 整数, author_wait = 真偽 } の並びで渡してください";

/// `line_ends` の表を読む。範囲の外の位置は捨てる（境目に当たらない位置は待ちの規則が捨てる）。
fn read_line_ends(t: &Table, text_len: usize) -> LuaResult<Vec<LineEnd>> {
    let shape = || mlua::Error::external(LINE_ENDS_SHAPE_ERROR);
    if t.raw_len() == 0 && t.contains_key("pos")? {
        return Err(shape());
    }
    let mut v = Vec::new();
    for i in 1..=t.raw_len() {
        let Value::Table(item) = t.get::<Value>(i)? else {
            return Err(shape());
        };
        let pos = item.get::<i64>("pos").map_err(|_| shape())?;
        // usize に直す前に見る（x86 では i64 が usize に収まらない）
        if pos <= 0 || pos > text_len as i64 {
            continue;
        }
        v.push(LineEnd {
            end: pos as usize,
            author_wait: item.get::<bool>("author_wait")?,
        });
    }
    Ok(v)
}

/// `line_ends` を省いたときの行末: 最後の見える字。直後が `\_w[…]` なら作者の待ち。
fn default_line_ends(tokens: &[TokenRef]) -> Vec<LineEnd> {
    let Some(k) = tokens.iter().rposition(TokenRef::shows_text) else {
        return Vec::new();
    };
    let end = tokens[..=k].iter().map(|t| t.text.len()).sum();
    let author_wait = tokens.get(k + 1).is_some_and(|t| {
        t.kind == tokenizer::TokenKind::SakuraScript && t.text.starts_with(r"\_w[")
    });
    vec![LineEnd { end, author_wait }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loader::TalkConfig;
    use line_breaker::{BreakRule, Column};
    use tokenizer::Tokenizer;

    fn char_sets(c: &mut TalkConfig) -> [&mut String; 6] {
        [
            &mut c.chars_period,
            &mut c.chars_comma,
            &mut c.chars_strong,
            &mut c.chars_leader,
            &mut c.chars_line_start_prohibited,
            &mut c.chars_line_end_prohibited,
        ]
    }

    #[test]
    fn raw_actor_read_matches_table_get() {
        let lua = Lua::new();
        let defaults = WaitValues::from_config(&TalkConfig::default());
        let actor: Table = lua.create_table().unwrap();
        let values: Vec<Value> = lua
            .load(r#"return 1.5, "12", "1.5", "x", true, 2 ^ 53, -0.0, 0 / 0, 1e300, -7, " 8 ", "0x10""#)
            .eval::<mlua::MultiValue>()
            .unwrap()
            .into_iter()
            .collect();
        for v in values {
            for key in &ACTOR_TALK_KEYS[..10] {
                actor.raw_set(*key, v.clone()).unwrap();
                let raw =
                    read_actor_talk(&lua, &defaults, |j| actor.raw_get(ACTOR_TALK_KEYS[j]), true);
                let get =
                    read_actor_talk(&lua, &defaults, |j| actor.get(ACTOR_TALK_KEYS[j]), false);
                assert_eq!(
                    format!("{:?}", raw.unwrap().waits),
                    format!("{:?}", get.unwrap().waits),
                    "{key} = {v:?}"
                );
                actor.raw_set(*key, Value::Nil).unwrap();
            }
        }
    }

    #[test]
    fn test_column_path_matches_reread_of_waited_output() {
        let pieces = [
            "あ",
            "漢",
            "a",
            " ",
            "、",
            "。",
            "！",
            "…",
            "・",
            "」",
            "「",
            "e\u{301}",
            "\\\u{301}",
            "\r\n",
            r"\",
            r"\",
            r"\%",
            r"\\",
            r"\h",
            r"\s",
            r"\s[5]",
            r"\s[今",
            r"\n",
            r"\c",
            r"\_w[500]",
            r"\_?\n\_?",
            r"\_?",
            "[",
            "]",
            "_",
            "w",
            "0",
            "5",
            ",",
            "\\![\u{1f}cue,3]",
        ];
        let mut configs = vec![TalkConfig::default()];
        for i in 0..6 {
            let mut c = TalkConfig::default();
            char_sets(&mut c)[i].push('\\');
            configs.push(c);
        }
        let mut c = TalkConfig::default();
        for (set, extra) in char_sets(&mut c)
            .into_iter()
            .zip(["[w", "]_", "0\\", "5", "\\[", "]"])
        {
            set.push_str(extra);
        }
        configs.push(c);

        let rule = BreakRule {
            widths: &[],
            jump_widths: &[],
            newline: r"\n",
        };
        let parser = budouy::model::load_default_japanese_parser();
        let starts = [
            Column::default(),
            Column {
                line: 2,
                width: 4,
                jump: true,
            },
        ];
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as usize
        };
        let (mut fast, mut reread) = (0, 0);
        for config in &configs {
            let tokenizer = Tokenizer::new(config).unwrap();
            let default_waits = WaitValues::from_config(config);
            let heavy_waits = WaitValues {
                normal: 120,
                leader: 300,
                line_end: LineEndWaits {
                    normal: Some(800),
                    period: Some(1500),
                    comma: Some(900),
                    strong: Some(1200),
                    leader: Some(700),
                },
                ..default_waits.clone()
            };
            for waits in [&default_waits, &heavy_waits] {
                for _ in 0..3000 {
                    let len = next() % 16;
                    let input: String = (0..len).map(|_| pieces[next() % pieces.len()]).collect();
                    let mut tokens = Vec::new();
                    tokenizer.tokenize_into(&input, &mut tokens);
                    let mut line_ends = default_line_ends(&tokens);
                    let mut end = 0;
                    for t in &tokens {
                        end += t.text.len();
                        if next() % 4 == 0 {
                            line_ends.push(LineEnd {
                                end,
                                author_wait: next() % 2 == 0,
                            });
                        }
                    }
                    line_ends.sort_by_key(|e| e.end);
                    line_ends.dedup_by_key(|e| e.end);
                    let mut out = String::new();
                    wait_inserter::insert_waits_into(&mut out, &tokens, waits, &line_ends);
                    if waits_may_join(&tokens) {
                        reread += 1;
                        continue;
                    }
                    fast += 1;
                    for start in starts {
                        let mut want = start;
                        line_breaker::break_lines_impl(
                            &out,
                            &rule,
                            &mut want,
                            tokenizer.tag_regex(),
                            &parser,
                        );
                        let mut got = start;
                        line_breaker::advance_column(&tokens, &rule, &mut got);
                        assert_eq!(got, want, "{input:?} -> {out:?} from {start:?}");
                    }
                }
            }
        }
        assert!(fast > reread && reread > 0, "fast {fast}, reread {reread}");
    }
}
