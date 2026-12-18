//! Sakura Script Module - Wait insertion and budoux line breaking for talk text.
//!
//! This module provides the `@pasta_sakura_script` Lua module for inserting
//! sakura script wait tags (`\_w[ms]`) into conversation text and, when the
//! actor table has a `budoux` width array, line break tags (`\n`) at budoux
//! word boundaries.
//!
//! # Usage from Lua
//!
//! ```lua
//! local SAKURA = require "@pasta_sakura_script"
//!
//! -- Actor table with script_wait_normal = 100 (effective wait = value - 50)
//! local script = SAKURA.talk_to_script(CONFIG.actor.sakura, "こんにちは。")
//! -- → "こ\_w[50]ん\_w[50]に\_w[50]ち\_w[50]は\_w[50]。\_w[950]"
//!
//! -- With nil actor (uses [talk] values or built-in defaults, no line breaking)
//! local script = SAKURA.talk_to_script(nil, "こんにちは。")
//! -- → "こんにちは。\_w[950]" (default script_wait_normal = 50 inserts no per-char wait)
//!
//! -- 3 つ目の引数に列の状態の表 { line, width, jump } を渡すと、始めの状態として読み、
//! -- 成功した後に終わりの状態を書き戻す（無いフィールドは 1・0・偽）。
//! -- budoux の無いアクター・nil でも、列の状態は進める（改行は入れない）。
//! local col = {}
//! SAKURA.talk_to_script(CONFIG.actor.sakura, "こんにちは。", col)
//!
//! -- 4 つ目の引数は行末の並び { { pos = 整数, author_wait = 真偽 }, ... }。
//! -- pos は行末の字の最後のバイトの位置（1 始まり）。空の表は行末なし。
//! -- 省くと最後の見える字が行末（直後に \_w[…] があれば作者の待ち）。
//! -- 行末には script_wait_*_eol（アクター → [talk]）の値が入る。
//! SAKURA.talk_to_script(CONFIG.actor.sakura, "雨？", nil, { { pos = 6 } })
//!
//! -- 5 つ目の引数は省ける設定の表。no_wait が真なら、句読点の後の待ちと行末の待ちを出さない。
//! SAKURA.talk_to_script(CONFIG.actor.sakura, "雨？", nil, nil, { no_wait = true })
//! ```
//!
//! アクターの `budoux` が空でない表のときだけ、`budoux_newlines`（改行の幅の倍率。
//! `\n[N]` の N は 100 倍して切り捨て、100 なら `\n`）と `budoux_jump`（`\_l[…]` の後の幅の並び）を読む。

mod actor_style;
mod appearance;
mod builder;
mod builder_text;
mod cue_render;
mod grouping;
pub mod line_breaker;
mod tag;
mod talk;
pub mod tokenizer;
pub mod wait_inserter;

use crate::loader::TalkConfig;
use mlua::{Lua, Result as LuaResult, Table, Value};
use std::sync::Arc;
use tokenizer::Tokenizer;
use wait_inserter::WaitValues;

/// Module version.
const VERSION: &str = "1.0.0";

/// Module description.
const DESCRIPTION: &str = "Sakura Script wait insertion module for natural conversation tempo";

/// Internal state for the sakura script module.
struct SakuraScriptState {
    tokenizer: Tokenizer,
    default_wait_values: WaitValues,
    budoux_parser: budouy::Parser,
}

/// Register the `@pasta_sakura_script` module to Lua.
///
/// # Arguments
/// * `lua` - Lua state
/// * `config` - TalkConfig (uses hardcoded defaults if None)
///
/// # Returns
/// Module table containing `talk_to_script` and `break_lines` functions
pub fn register(lua: &Lua, config: Option<&TalkConfig>) -> LuaResult<Table> {
    let config = config.cloned().unwrap_or_default();

    let tokenizer = Tokenizer::new(&config).map_err(|e| {
        mlua::Error::external(format!("Failed to compile sakura script regex: {}", e))
    })?;

    let default_wait_values = WaitValues::from_config(&config);

    let state = Arc::new(SakuraScriptState {
        tokenizer,
        default_wait_values,
        budoux_parser: budouy::model::load_default_japanese_parser(),
    });

    let module = lua.create_table()?;

    module.set("_VERSION", VERSION)?;
    module.set("_DESCRIPTION", DESCRIPTION)?;

    let state_clone = Arc::clone(&state);
    let talk_to_script = lua.create_function(
        move |_lua, args: (Value, Option<String>, Option<Table>, Value, Option<Table>)| {
            let (actor, talk, column, line_ends, opts) = args;
            talk::convert(&state_clone, actor, talk, column, line_ends, opts, false)
        },
    )?;

    module.set("talk_to_script", talk_to_script)?;

    let state_clone = Arc::clone(&state);
    let break_lines =
        lua.create_function(move |_lua, (text, widths): (Option<String>, Value)| {
            break_lines_lua_impl(&state_clone, text, widths)
        })?;

    module.set("break_lines", break_lines)?;

    let internal = lua.create_table()?;
    tag::register_internal(lua, &internal)?;
    appearance::register_internal(lua, &internal)?;
    actor_style::register_internal(lua, &internal)?;
    grouping::register_internal(lua, &internal)?;
    cue_render::register_internal(lua, &internal)?;
    talk::register_internal(lua, &internal)?;
    module.set("_internal", internal)?;

    Ok(module)
}

/// 新しい列の状態・`\n`・飛んだ後の並び無しで budoux の改行を入れる（`break_lines`）。
fn break_fresh(state: &SakuraScriptState, text: &str, widths: &[usize]) -> String {
    let rule = line_breaker::BreakRule {
        widths,
        jump_widths: &[],
        newline: r"\n",
    };
    line_breaker::break_lines_impl(
        text,
        &rule,
        &mut line_breaker::Column::default(),
        state.tokenizer.tag_regex(),
        &state.budoux_parser,
    )
}

/// Convert a Lua array table of widths to `Vec<usize>`.
///
/// Non-integer entries propagate as a Lua error.
pub(super) fn table_to_widths(t: &Table) -> LuaResult<Vec<usize>> {
    let mut v = Vec::new();
    for i in 1..=t.raw_len() {
        let w: i64 = t.get(i)?;
        v.push(w as usize);
    }
    Ok(v)
}

/// Implementation of break_lines Lua function.
fn break_lines_lua_impl(
    state: &SakuraScriptState,
    text: Option<String>,
    widths: Value,
) -> LuaResult<String> {
    let text = match text {
        Some(s) if !s.is_empty() => s,
        _ => return Ok(String::new()),
    };

    let widths_vec: Vec<usize> = match widths {
        Value::Table(t) => table_to_widths(&t)?,
        _ => return Ok(text),
    };

    if widths_vec.is_empty() {
        return Ok(text);
    }

    Ok(break_fresh(state, &text, &widths_vec))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_talk_passthrough_returns_text_as_is() {
        let lua = Lua::new();
        let module = register(&lua, None).unwrap();
        lua.globals().set("M", module).unwrap();
        let out: (mlua::LuaString, mlua::LuaString, mlua::LuaString, mlua::LuaString) = lua
            .load(r#"local p = M._internal.talk_passthrough; return p(nil, "あ。"), p(nil, nil), p(nil, 12), p(nil, "\xff\\h")"#)
            .eval()
            .unwrap();
        assert_eq!(out.0.as_bytes().as_ref(), "あ。".as_bytes());
        assert_eq!(out.1.as_bytes().as_ref(), b"");
        assert_eq!(out.2.as_bytes().as_ref(), b"12");
        assert_eq!(out.3.as_bytes().as_ref(), b"\xff\\h");
    }

    #[test]
    fn test_register_creates_module_table() {
        let lua = Lua::new();
        let config = TalkConfig::default();
        let module = register(&lua, Some(&config)).unwrap();

        assert!(module.contains_key("_VERSION").unwrap());
        assert!(module.contains_key("_DESCRIPTION").unwrap());
        assert!(module.contains_key("talk_to_script").unwrap());
        assert!(module.contains_key("break_lines").unwrap());
    }

    #[test]
    fn test_version_and_description() {
        let lua = Lua::new();
        let config = TalkConfig::default();
        let module = register(&lua, Some(&config)).unwrap();

        let version: String = module.get("_VERSION").unwrap();
        assert_eq!(version, "1.0.0");

        let desc: String = module.get("_DESCRIPTION").unwrap();
        assert!(!desc.is_empty());
    }
}
