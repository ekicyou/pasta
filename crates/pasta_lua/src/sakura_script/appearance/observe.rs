//! 出力した文字列を読んで、見た目の記録の写しを更新する。

use super::super::tag::{TagUnit, next_named_tag, type_error};
use super::super::value::truthy;
use super::kind::{TagKind, classify, parse_bind};
use super::mirror::{Key, LookMirror, Tab};
use mlua::{Lua, Value};
use std::rc::Rc;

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

    pub(super) fn record_bind(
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

    pub(super) fn reset_category(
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
