//! 見た目の記録の表（サーフェス・着せ替え）を出力した文字列から更新する。

mod dressup;
mod kind;
mod mirror;
mod restore;

use super::tag::{TagUnit, next_named_tag, type_error};
use super::value::truthy;
use mlua::{Lua, LuaString, Table, Value};
use std::rc::Rc;

pub(crate) use kind::classify;
use kind::{TagKind, parse_bind};
use mirror::Tab;
pub(crate) use mirror::{Key, LookMirror, look_keys};
use restore::leading_tags;
pub(crate) use restore::{Leading, scan_leading_text};

fn is_empty_string(v: &Value) -> bool {
    matches!(v, Value::String(s) if s.as_bytes().is_empty())
}

/// 空の記録の表（`pasta/store.lua` と同じ形）を作る。
pub(crate) fn new_state(lua: &Lua) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    for key in ["actors", "spots", "owners", "last_spots"] {
        t.raw_set(key, lua.create_table()?)?;
    }
    Ok(t)
}

/// 出力した文字列を読んで記録の表をその場で更新する。text は変えない。
pub(crate) fn observe(
    lua: &Lua,
    state: &Table,
    has_actor: bool,
    name: &Value,
    spot: &Value,
    text: &[u8],
) -> mlua::Result<()> {
    if !text.contains(&b'\\') {
        return Ok(());
    }
    let mut m = LookMirror::open(state, &look_keys(lua)?);
    let r = m.observe_text(lua, has_actor, name, spot, text);
    // Lua の版はエラーの前に書いた分を表に残す
    r.and(m.flush(lua))
}

/// 殻から呼ぶ `observe`。text が文字列でなければ、state が表でなければエラーにする。
pub(crate) fn lua_observe(
    lua: &Lua,
    (state, has_actor, name, spot, text): (Value, Value, Value, Value, Value),
) -> mlua::Result<()> {
    let Value::String(text) = text else {
        return Err(type_error("index", &text));
    };
    let text = text.as_bytes();
    if !text.contains(&b'\\') {
        return Ok(());
    }
    let Value::Table(state) = state else {
        return Err(type_error("index", &state));
    };
    observe(lua, &state, truthy(&has_actor), &name, &spot, &text)
}

/// 殻がアクターの表から読んで渡す欄
pub(crate) struct ActorLook {
    pub name: Value,
    pub surface: Value,
    pub dressup: Value,
}

/// アクターが替わったときの復旧のタグ列を返し、スポットの記録を更新する。
pub(crate) fn restore(
    lua: &Lua,
    state: &Table,
    actor: &ActorLook,
    spot: &Value,
    tokens: &Table,
) -> mlua::Result<Vec<u8>> {
    let mut m = LookMirror::open(state, &look_keys(lua)?);
    let r = m.restore(lua, actor, spot, || leading_tags(lua, tokens));
    // Lua の版はエラーの前に書いた分を表に残す
    let flushed = m.flush(lua);
    r.and_then(|out| flushed.map(|()| out))
}

/// アクター 1 人の表情と着せ替えを全部書くタグ列を返す。記録の表は変えない。
pub(crate) fn write_all(
    lua: &Lua,
    state: &Table,
    actor: &ActorLook,
    spot: &Value,
    look: &Value,
) -> mlua::Result<Vec<u8>> {
    LookMirror::open(state, &look_keys(lua)?).write_all(lua, actor, spot, look)
}

/// 殻から呼ぶ `restore`。state と tokens が表でなければエラーにする。
pub(crate) fn lua_restore(
    lua: &Lua,
    (state, name, surface, dressup, spot, tokens): (Value, Value, Value, Value, Value, Value),
) -> mlua::Result<LuaString> {
    let Value::Table(state) = state else {
        return Err(type_error("index", &state));
    };
    let Value::Table(tokens) = tokens else {
        return Err(type_error("iterate over", &tokens));
    };
    let actor = ActorLook {
        name,
        surface,
        dressup,
    };
    lua.create_string(restore(lua, &state, &actor, &spot, &tokens)?)
}

/// 殻から呼ぶ `write_all`。state が表でなければエラーにする。
pub(crate) fn lua_write_all(
    lua: &Lua,
    (state, surface, dressup, spot, look): (Value, Value, Value, Value, Value),
) -> mlua::Result<LuaString> {
    let Value::Table(state) = state else {
        return Err(type_error("index", &state));
    };
    let actor = ActorLook {
        name: Value::Nil,
        surface,
        dressup,
    };
    lua.create_string(write_all(lua, &state, &actor, &spot, &look)?)
}

/// 見た目の記録の内部用の関数（`appearance_new`・`appearance_observe`・`appearance_restore`・`appearance_write_all`）を表に登録する。
pub(super) fn register_internal(lua: &Lua, internal: &Table) -> mlua::Result<()> {
    look_keys(lua)?;
    internal.set(
        "appearance_new",
        lua.create_function(|lua, ()| new_state(lua))?,
    )?;
    internal.set("appearance_observe", lua.create_function(lua_observe)?)?;
    internal.set("appearance_restore", lua.create_function(lua_restore)?)?;
    internal.set("appearance_write_all", lua.create_function(lua_write_all)?)?;
    Ok(())
}

impl LookMirror {
    /// 出力した文字列を読んで写しを更新する。
    pub(crate) fn observe_text(
        &mut self,
        lua: &Lua,
        has_actor: bool,
        name: &Value,
        spot: &Value,
        text: &[u8],
    ) -> mlua::Result<()> {
        let mut pos = 0;
        let units = std::iter::from_fn(|| {
            let u = next_named_tag(text, pos)?;
            pos = u.next;
            Some(u)
        });
        self.observe_units(lua, has_actor, name, spot, units)
    }

    /// 出力した単位の並びを読んで写しを更新する。名前の無い単位は読み飛ばす。
    pub(crate) fn observe_units<'a>(
        &mut self,
        lua: &Lua,
        has_actor: bool,
        name: &Value,
        spot: &Value,
        units: impl IntoIterator<Item = TagUnit<'a>>,
    ) -> mlua::Result<()> {
        let k = Rc::clone(&self.keys);
        let mut looks = units
            .into_iter()
            .filter_map(|u| u.name.and_then(|n| classify(n, u.arg)));
        if !has_actor || self.root.get(&k.detached)?.truthy() {
            if looks.next().is_some() {
                self.root.put(&k.spots, Tab::new())?;
            }
            return Ok(());
        }
        let name = (!name.is_nil()).then(|| Key::new(name.clone()));
        let spot = (!spot.is_nil()).then(|| Key::new(spot.clone()));
        for kind in looks {
            match kind {
                TagKind::Scope => {
                    self.root.put(&k.spots, Tab::new())?;
                    return self.root.set(&k.detached, Value::Boolean(true));
                }
                TagKind::Surface(id) => {
                    let id = Value::String(lua.create_string(id)?);
                    if let Some(n) = &name {
                        self.actor_entry(n)?.set(&k.surface, id.clone())?;
                    }
                    if let Some(s) = &spot {
                        self.spot_entry(s)?.set(&k.surface, id)?;
                    }
                }
                TagKind::Bind(arg) => self.observe_bind(lua, name.as_ref(), spot.as_ref(), arg)?,
            }
        }
        Ok(())
    }

    fn observe_bind(
        &mut self,
        lua: &Lua,
        name: Option<&Key>,
        spot: Option<&Key>,
        arg: &[u8],
    ) -> mlua::Result<()> {
        let k = Rc::clone(&self.keys);
        if let Some(s) = spot {
            self.spot_entry(s)?;
        }
        let Some(spec) = parse_bind(arg) else {
            if let Some(s) = spot {
                self.spot_entry(s)?.put(&k.binds, Tab::new())?;
            }
            return Ok(());
        };
        if let Some(n) = name {
            let ac = self.actor_entry(n)?;
            if !ac.get(&k.order)?.truthy() {
                ac.put(&k.order, Tab::new())?;
            }
        }
        let cat = Key::new(Value::String(lua.create_string(spec.cat)?));
        let part = Key::new(Value::String(lua.create_string(spec.part)?));
        let whole = spec.part.is_empty();
        let v = self.bind_value(lua, spot, &cat, &part, whole, spec.val)?;
        if v.is_nil() || (whole && v != Value::Integer(0)) {
            self.reset_category(spot, name, &cat, false)
        } else if whole {
            self.reset_category(spot, name, &cat, true)
        } else {
            self.record_bind(spot, name, &cat, &part, &v)
        }
    }

    fn bind_value(
        &mut self,
        lua: &Lua,
        spot: Option<&Key>,
        cat: &Key,
        part: &Key,
        whole: bool,
        val: &[u8],
    ) -> mlua::Result<Value> {
        if !whole && val.is_empty() {
            let k = Rc::clone(&self.keys);
            let cur = match spot {
                Some(s) => match self.spot_entry(s)?.table(&k.binds)?.child(cat)? {
                    Some(t) => t.spot_effective(part, &k.empty)?,
                    None => Value::Nil,
                },
                None => Value::Nil,
            };
            if !truthy(&cur) {
                return Ok(cur);
            }
            let n = lua
                .coerce_number(cur.clone())?
                .ok_or_else(|| type_error("perform arithmetic on", &cur))?;
            return Ok(Value::Number(1.0 - n));
        }
        Ok(match val {
            b"0" => Value::Integer(0),
            b"1" => Value::Integer(1),
            _ => Value::Nil,
        })
    }

    fn record_bind(
        &mut self,
        spot: Option<&Key>,
        name: Option<&Key>,
        cat: &Key,
        part: &Key,
        v: &Value,
    ) -> mlua::Result<()> {
        let k = Rc::clone(&self.keys);
        if let Some(s) = spot {
            let binds = self.spot_entry(s)?.table(&k.binds)?;
            if *v == Value::Integer(1) {
                let worn = match binds.child(cat)? {
                    Some(t) => t.spot_after_wear(&k.empty)?,
                    None => Tab::new(),
                };
                binds.put(cat, worn)?.set(part, v.clone())?;
            } else {
                binds.or_new(cat)?.set(part, v.clone())?;
            }
        }
        if let Some(n) = name {
            let ac = self.actor_entry(n)?;
            ac.table(&k.binds)?.or_new(cat)?.set(part, v.clone())?;
            let order = ac.table(&k.order)?.or_new(cat)?;
            for i in (1..=order.seq_len()).rev() {
                if order.get(&Key::int(i))?.plain() == *part.value() {
                    order.seq_remove(i)?;
                }
            }
            order.seq_push(part.value().clone())?;
        }
        Ok(())
    }

    fn reset_category(
        &mut self,
        spot: Option<&Key>,
        name: Option<&Key>,
        cat: &Key,
        strip: bool,
    ) -> mlua::Result<()> {
        let k = Rc::clone(&self.keys);
        let stripped = |t: &mut Tab| t.put(cat, Tab::new())?.set(&k.empty, Value::Integer(0));
        if let Some(s) = spot {
            let binds = self.spot_entry(s)?.table(&k.binds)?;
            if strip {
                stripped(binds)?;
            } else {
                binds.set(cat, Value::Nil)?;
            }
        }
        if let Some(n) = name {
            let ac = self.actor_entry(n)?;
            let binds = ac.table(&k.binds)?;
            if strip {
                stripped(binds)?;
            } else {
                binds.set(cat, Value::Boolean(false))?;
            }
            let order = ac.table(&k.order)?;
            if strip {
                order.put(cat, Tab::new())?;
            } else {
                order.set(cat, Value::Nil)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "appearance_tests.rs"]
mod tests;
