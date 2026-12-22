//! 組み立ての入口（`_internal` の `build`・`speaks`・`last_choice_timeout`）。

use super::super::appearance;
use super::super::builder_text as bt;
use super::super::tag::type_error;
use super::super::{SakuraScriptState, build_keys};
use super::convert::RealTalk;
use super::values::{Kind, table_or_none};
use super::{Build, BuildEnv};
use mlua::{Lua, Table, Value};

/// `_internal.build`: (groups, config, actor_spots, appearance, env) -> (script|nil, warnings|nil, error|nil)
pub(super) fn build(
    lua: &Lua,
    state: &SakuraScriptState,
    (groups, config, spots, appearance, env): (Table, Value, Value, Value, Table),
) -> mlua::Result<(Value, Value, Value)> {
    let config = match config {
        // 文字列の添字は nil なので、設定の無いのと同じ
        Value::String(_) => None,
        v => table_or_none(v)?,
    };
    let spots = match table_or_none(spots)? {
        Some(t) => t,
        None => lua.create_table()?,
    };
    let appearance = match table_or_none(appearance)? {
        Some(t) => t,
        None => appearance::new_state(lua)?,
    };
    let env = BuildEnv::from_table(&env)?;

    let mut bufs = std::mem::take(&mut *state.build_bufs.borrow_mut());
    let mut real = RealTalk::new(lua, state, &mut bufs)?;
    let mut b = Build::new(lua, config.as_ref(), spots, &appearance, &env, &mut bufs)?;
    let r = b.run(&groups, &mut |lua, t, out| real.convert(lua, t, out));
    let r = b.finish(r).and_then(|stopped| {
        let warnings = if b.warnings.is_empty() {
            Value::Nil
        } else {
            let t = lua.create_table_with_capacity(b.warnings.len(), 0)?;
            for w in &b.warnings {
                t.raw_push(lua.create_string(w)?)?;
            }
            Value::Table(t)
        };
        Ok(match stopped {
            None => (
                Value::String(lua.create_string(&b.out.buf)?),
                warnings,
                Value::Nil,
            ),
            Some(e) => (
                Value::Nil,
                warnings,
                Value::Table(lua.create_sequence_from([e])?),
            ),
        })
    });
    b.release(&mut bufs);
    real.release(&mut bufs);
    *state.build_bufs.borrow_mut() = bufs;
    r
}

/// まとめた並びのまとまりの中のトークンを順に渡す。`f` が真を返したらやめる
fn each_inner(
    lua: &Lua,
    groups: &Table,
    mut f: impl FnMut(&Table, Kind) -> mlua::Result<bool>,
) -> mlua::Result<()> {
    let k = build_keys(lua)?;
    for i in 1.. {
        let t = match groups.raw_get::<Value>(i)? {
            Value::Nil => break,
            Value::Table(t) => t,
            Value::String(_) => continue,
            v => return Err(type_error("index", &v)),
        };
        if Kind::of(&t.raw_get(&k.ty)?) != Kind::Actor {
            continue;
        }
        let Some(tokens) = table_or_none(t.raw_get(&k.tokens)?)? else {
            continue;
        };
        for j in 1.. {
            let inner = match tokens.raw_get::<Value>(j)? {
                Value::Nil => break,
                Value::Table(x) => x,
                Value::String(_) => continue,
                v => return Err(type_error("index", &v)),
            };
            if f(&inner, Kind::of(&inner.raw_get(&k.ty)?))? {
                return Ok(());
            }
        }
    }
    Ok(())
}

/// `BUILDER.speaks`: 字のある台詞か選択肢があるか
pub(super) fn speaks(lua: &Lua, groups: &Table) -> mlua::Result<bool> {
    let k = build_keys(lua)?;
    let mut found = false;
    each_inner(lua, groups, |inner, kind| {
        found = match kind {
            Kind::Choice => true,
            Kind::Talk => match inner.raw_get(&k.text)? {
                Value::Nil => false,
                Value::String(s) => bt::has_text(&s.as_bytes()),
                // tostring した数や `table: 0x…` には必ず字がある
                _ => true,
            },
            _ => false,
        };
        Ok(found)
    })?;
    Ok(found)
}

/// `BUILDER.last_choice_timeout`: 最後の choice_timeout のトークン。選択肢が無ければ nil
pub(super) fn last_choice_timeout(lua: &Lua, groups: &Table) -> mlua::Result<Option<Table>> {
    let (mut has_choice, mut last) = (false, None);
    each_inner(lua, groups, |inner, kind| {
        match kind {
            Kind::Choice => has_choice = true,
            Kind::ChoiceTimeout => last = Some(inner.clone()),
            _ => {}
        }
        Ok(false)
    })?;
    Ok(last.filter(|_| has_choice))
}
