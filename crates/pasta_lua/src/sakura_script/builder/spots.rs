//! 話者の切り替えと、スポットごとの状態。

use super::super::actor_style;
use super::super::appearance::{self, ActorLook, Key, Leading};
use super::super::builder_text::ColumnState;
use super::super::tag::{concat_piece, format_d, lua_tostring, type_error};
use super::super::value::truthy;
use super::Build;
use super::values::{Bytes, Inner, Kind, actor_field};
use mlua::{BorrowedBytes, Lua, LuaString, Table, Value};
use std::rc::Rc;

/// アクターごとに 1 回読んだ欄
pub(super) struct ActorInfo {
    pub(super) name: Value,
    surface: Value,
    dressup: Value,
    /// 空でない文字列の `font` だけ
    pub(super) font: Option<BorrowedBytes>,
}

/// まとまりの頭のタグ列（`appearance` の復旧が譲る物）を、読んだトークンの値から拾う
fn leading_of(
    lua: &Lua,
    tokens: &Table,
    inners: &[Inner],
    id: &LuaString,
) -> mlua::Result<Vec<Leading>> {
    let mut found = Vec::new();
    for (i, inner) in inners.iter().enumerate() {
        let Some(t) = &inner.t else {
            return Err(type_error("index", &tokens.raw_get::<Value>(i + 1)?));
        };
        match (inner.kind, &inner.text) {
            (Kind::Surface, _) => {
                if !lua_tostring(lua, &t.raw_get(id)?)?.is_empty() {
                    found.push(Leading::Surface);
                }
            }
            (Kind::Talk | Kind::SakuraScript, Some(Bytes::Lua(s))) => {
                if appearance::scan_leading_text(s, &mut found) {
                    break;
                }
            }
            (Kind::Talk | Kind::SakuraScript, Some(Bytes::Own(_))) => {
                return Err(type_error("get length of", &t.raw_get::<Value>("text")?));
            }
            (Kind::RawScript, _) => break,
            _ => {}
        }
    }
    Ok(found)
}

/// 吹き出しに最後に表示した物
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tail {
    Text,
    Choice,
}

/// スポットごとの状態。clear_spot で全部を消す
pub(super) struct SpotState {
    pub(super) key: Key,
    pub(super) has_text: bool,
    pub(super) tail: Option<Tail>,
    pub(super) column: Option<ColumnState>,
}

impl<'a> Build<'a> {
    pub(super) fn assign_spot(&mut self, t: &Table) -> mlua::Result<()> {
        let actor: Value = t.raw_get(&self.k.actor)?;
        if !truthy(&actor) {
            return Ok(());
        }
        let name = actor_field(&actor, &self.k.name, &self.k.index)?;
        if truthy(&name) {
            self.spots_tab
                .raw_set(name, t.raw_get::<Value>(&self.k.spot)?)?;
        }
        Ok(())
    }

    pub(super) fn clear_spots(&mut self) -> mlua::Result<()> {
        let names = self
            .spots_tab
            .pairs::<Value, Value>()
            .map(|r| r.map(|(k, _)| k))
            .collect::<mlua::Result<Vec<_>>>()?;
        for name in names {
            self.spots_tab.raw_set(name, Value::Nil)?;
        }
        self.last_actor = Value::Nil;
        self.last_spot = Value::Nil;
        self.spots.clear();
        self.pending_break = false;
        Ok(())
    }

    pub(super) fn actor_info(&mut self, actor: &Value) -> mlua::Result<Rc<ActorInfo>> {
        if let Value::Table(t) = actor
            && let Some((_, info)) = self.actors.iter().find(|(a, _)| a == t)
        {
            return Ok(Rc::clone(info));
        }
        let k = &self.k;
        let field = |key: &LuaString| actor_field(actor, key, &k.index);
        let info = Rc::new(ActorInfo {
            name: field(&k.name)?,
            surface: field(&k.surface)?,
            dressup: field(&k.dressup)?,
            font: match field(&k.font)? {
                Value::String(f) if !f.as_bytes().is_empty() => Some(f.as_bytes()),
                _ => None,
            },
        });
        if let Value::Table(t) = actor {
            self.actors.push((t.clone(), Rc::clone(&info)));
        }
        Ok(info)
    }

    pub(super) fn find_spot(&self, spot: &Value) -> Option<usize> {
        let key = Key::new(spot.clone());
        self.spots.iter().position(|s| s.key.same(&key))
    }

    pub(super) fn spot_entry(&mut self, spot: &Value) -> mlua::Result<usize> {
        if let Some(i) = self.find_spot(spot) {
            return Ok(i);
        }
        let key = Key::new(spot.clone());
        key.check()?;
        self.spots.push(SpotState {
            key,
            has_text: false,
            tail: None,
            column: None,
        });
        Ok(self.spots.len() - 1)
    }

    pub(super) fn column(&mut self, si: usize) -> &mut ColumnState {
        self.spots[si]
            .column
            .get_or_insert_with(ColumnState::default)
    }

    /// 話者の切り替え: スポットを決め、`\p[N]`・見た目の復旧・装いを出す
    pub(super) fn switch(
        &mut self,
        actor: &Value,
        tokens: &Table,
        inners: &[Inner],
    ) -> mlua::Result<Value> {
        let lua = self.lua;
        let info = self.actor_info(actor)?;
        let mut spot: Value = self.spots_tab.raw_get(&info.name)?;
        if spot.is_nil() {
            spot = Value::Integer(0);
            if truthy(&info.name) && !self.env.is_unregistered(actor)? {
                let mut w = b"actor_spots fallback: '".to_vec();
                w.extend(concat_piece(lua, &info.name)?);
                w.extend_from_slice(b"' -> spot=0");
                self.warnings.push(w);
            }
        }
        let tag = format!(r"\p[{}]", format_d(lua, &spot)?);
        self.out.put(tag.as_bytes());
        let look = ActorLook {
            name: info.name.clone(),
            surface: info.surface.clone(),
            dressup: info.dressup.clone(),
        };
        let id = &self.k.id;
        let restored = self
            .look
            .restore(lua, &look, &spot, || leading_of(lua, tokens, inners, id))?;
        self.out.put(&restored);
        let styled = actor_style::switch(&mut self.style, info.font.as_deref(), &spot)?;
        self.out.put(&styled);
        Ok(spot)
    }
}
