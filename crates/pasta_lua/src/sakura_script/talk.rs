//! 台詞の変換: アクターの設定の読み取り・ウェイトの挿入・改行を 1 か所にまとめる。

use super::{SakuraScriptState, line_breaker, table_to_widths, tokenizer, wait_inserter};
use mlua::{Result as LuaResult, Table, Value};
use pasta_core::LINE_END_WAIT_KEYS;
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

/// 台詞 1 つをウェイトと budoux の改行つきの文字列にする。`passthrough` が真なら変換せず、列の状態も変えない。
pub(super) fn convert(
    state: &SakuraScriptState,
    actor: Value,
    talk: Option<String>,
    column: Option<Table>,
    line_ends: Value,
    opts: Option<Table>,
    passthrough_marker: bool,
) -> LuaResult<String> {
    if passthrough_marker {
        return Ok(talk.unwrap_or_default());
    }
    // Return empty string for nil or empty input
    let talk = match talk {
        Some(s) if !s.is_empty() => s,
        _ => return Ok(String::new()),
    };

    let mut wait_values = resolve_wait_values(&actor, &state.default_wait_values)?;
    let no_wait = match &opts {
        Some(t) => t.get::<bool>("no_wait")?,
        None => false,
    };

    let mut tokens = Vec::new();
    state.tokenizer.tokenize_into(&talk, &mut tokens);

    let mut line_ends = match &line_ends {
        Value::Nil => default_line_ends(&tokens),
        Value::Table(t) => read_line_ends(t, talk.len())?,
        _ => return Err(mlua::Error::external(LINE_ENDS_SHAPE_ERROR)),
    };
    if no_wait {
        wait_values.period = 0;
        wait_values.comma = 0;
        wait_values.strong = 0;
        line_ends.clear();
    }

    let mut result = String::with_capacity(talk.len() * 2);
    wait_inserter::insert_waits_into(&mut result, &tokens, &wait_values, &line_ends);

    // budoux の改行（列の状態を受け取ったら、budoux が無くても状態は進める）
    let ab = read_actor_break(&actor)?;
    if ab.widths.is_empty() && column.is_none() {
        return Ok(result);
    }
    let mut col = match &column {
        Some(t) => read_column(t)?,
        None => line_breaker::Column::default(),
    };
    let rule = line_breaker::BreakRule {
        widths: &ab.widths,
        jump_widths: &ab.jump_widths,
        newline: &ab.newline,
    };
    let result = if ab.widths.is_empty() && !waits_may_join(&tokens) {
        line_breaker::advance_column(&tokens, &rule, &mut col);
        result
    } else {
        line_breaker::break_lines_impl(
            &result,
            &rule,
            &mut col,
            state.tokenizer.tag_regex(),
            &state.budoux_parser,
        )
    };
    // 成功した後にだけ書き戻す
    if let Some(t) = &column {
        write_column(t, &col)?;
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

/// アクターの表から読んだ改行の規則（`budoux`・`budoux_jump`・`budoux_newlines`）。
struct ActorBreak {
    widths: Vec<usize>,
    jump_widths: Vec<usize>,
    newline: String,
}

/// アクターの表から ActorBreak を作る。
///
/// `budoux` が空でない表のときだけ `budoux_newlines`・`budoux_jump` を読む。
/// 表でない actor・`budoux` の無いアクターは、空の並び・`\n`。
fn read_actor_break(actor: &Value) -> LuaResult<ActorBreak> {
    let mut ab = ActorBreak {
        widths: Vec::new(),
        jump_widths: Vec::new(),
        newline: newline_for_ratio(None),
    };
    let Value::Table(t) = actor else {
        return Ok(ab);
    };
    if let Value::Table(w) = t.get::<Value>("budoux")? {
        ab.widths = table_to_widths(&w)?;
    }
    if ab.widths.is_empty() {
        return Ok(ab);
    }
    let ratio = t.get::<Option<f64>>("budoux_newlines").map_err(|e| {
        mlua::Error::external(format!("budoux_newlines は数値で書いてください: {e}"))
    })?;
    ab.newline = newline_for_ratio(ratio);
    if let Value::Table(j) = t.get::<Value>("budoux_jump")? {
        ab.jump_widths = table_to_widths(&j)?;
    }
    Ok(ab)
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

/// Resolve wait values from actor table with fallback to defaults.
///
/// 3-level fallback: actor -> config -> hardcoded
fn resolve_wait_values(actor: &Value, defaults: &WaitValues) -> LuaResult<WaitValues> {
    let actor_table = match actor {
        Value::Table(t) => t,
        _ => return Ok(defaults.clone()),
    };

    let get_wait =
        |key: &str, default: i64| -> i64 { actor_table.get::<i64>(key).ok().unwrap_or(default) };
    let get_eol = |key: &str, default: Option<i64>| -> Option<i64> {
        actor_table.get::<i64>(key).ok().or(default)
    };
    let [normal_eol, period_eol, comma_eol, strong_eol, leader_eol] = LINE_END_WAIT_KEYS;
    let d = &defaults.line_end;

    Ok(WaitValues {
        normal: get_wait("script_wait_normal", defaults.normal),
        period: get_wait("script_wait_period", defaults.period),
        comma: get_wait("script_wait_comma", defaults.comma),
        strong: get_wait("script_wait_strong", defaults.strong),
        leader: get_wait("script_wait_leader", defaults.leader),
        line_end: LineEndWaits {
            normal: get_eol(normal_eol, d.normal),
            period: get_eol(period_eol, d.period),
            comma: get_eol(comma_eol, d.comma),
            strong: get_eol(strong_eol, d.strong),
            leader: get_eol(leader_eol, d.leader),
        },
    })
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
