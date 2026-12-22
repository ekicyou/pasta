//! アクターが替わったときに外見を戻すタグ列と、外見を全部書くタグ列。

use super::super::tag::{concat_piece, lua_tostring, tag_at, type_error};
use super::super::value::{index, truthy};
use super::dressup::{
    Ac, dressup_categories, dressup_differs, known_dressup, spot_parts, stripped_differs,
    worn_only_now,
};
use super::kind::{TagKind, classify, parse_bind};
use super::mirror::{Key, LookMirror, Tab};
use super::{ActorLook, is_empty_string};
use mlua::{Lua, Table, Value};
use std::rc::Rc;

fn is_str(v: &Value, s: &[u8]) -> bool {
    matches!(v, Value::String(x) if x.as_bytes() == s)
}

pub(crate) enum Leading {
    Surface,
    Bind(Vec<u8>),
}

/// 台詞の頭のタグ列を読む。字か区切りのタグに着いたら真
pub(crate) fn scan_leading_text(s: &[u8], found: &mut Vec<Leading>) -> bool {
    let mut pos = 0;
    while pos < s.len() {
        if s[pos] != b'\\' {
            return true;
        }
        let u = tag_at(s, pos);
        let Some(name) = u.name else {
            return true;
        };
        if u.literal.is_some_and(|l| !l.is_empty()) {
            return true;
        }
        match classify(name, u.arg) {
            Some(TagKind::Scope) => return true,
            Some(TagKind::Surface(_)) => found.push(Leading::Surface),
            Some(TagKind::Bind(arg)) => found.push(Leading::Bind(arg.to_vec())),
            None => {}
        }
        pos = u.next;
    }
    false
}

pub(super) fn leading_tags(lua: &Lua, tokens: &Table) -> mlua::Result<Vec<Leading>> {
    let mut found = Vec::new();
    for i in 1.. {
        let t: Value = tokens.raw_get(i)?;
        if t.is_nil() {
            break;
        }
        let ty = index(&t, "type")?;
        if is_str(&ty, b"surface") {
            if !lua_tostring(lua, &index(&t, "id")?)?.is_empty() {
                found.push(Leading::Surface);
            }
        } else if is_str(&ty, b"talk") || is_str(&ty, b"sakura_script") {
            let end = match index(&t, "text")? {
                Value::String(s) => scan_leading_text(&s.as_bytes(), &mut found),
                v if !truthy(&v) => false,
                v => return Err(type_error("get length of", &v)),
            };
            if end {
                return Ok(found);
            }
        } else if is_str(&ty, b"raw_script") {
            return Ok(found);
        }
    }
    Ok(found)
}

fn default_surface(lua: &Lua, actor: &ActorLook) -> mlua::Result<Value> {
    Ok(match &actor.surface {
        v @ (Value::Integer(_) | Value::Number(_)) => {
            Value::String(lua.create_string(concat_piece(lua, v)?)?)
        }
        v @ Value::String(s) if !s.as_bytes().is_empty() => v.clone(),
        _ => Value::Nil,
    })
}

fn push_tag(lua: &Lua, out: &mut Vec<u8>, head: &[u8], pieces: &[&Value]) -> mlua::Result<()> {
    out.extend_from_slice(head);
    for (i, p) in pieces.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend(concat_piece(lua, p)?);
    }
    out.push(b']');
    Ok(())
}

fn push_bind(
    lua: &Lua,
    out: &mut Vec<u8>,
    cat: &Key,
    part: &Value,
    value: &Value,
) -> mlua::Result<()> {
    push_tag(lua, out, br"\![bind-noevent,", &[cat.value(), part, value])
}

/// 先頭のタグ列で値まで明示した bind の（カテゴリ, パーツ）
fn leading_explicit_binds(leading: &[Leading]) -> Vec<(Vec<u8>, Vec<u8>)> {
    leading
        .iter()
        .filter_map(|t| match t {
            Leading::Bind(arg) => parse_bind(arg)
                .filter(|b| !b.part.is_empty() && matches!(b.val, b"0" | b"1"))
                .map(|b| (b.cat.to_vec(), b.part.to_vec())),
            Leading::Surface => None,
        })
        .collect()
}

impl LookMirror {
    /// `state.actors[name]`
    fn ac(&mut self, name: &Key) -> mlua::Result<Ac<'_>> {
        let LookMirror { keys, root } = self;
        let actors = root.table(&keys.actors)?;
        let node = actors.get(name)?;
        if !node.truthy() {
            return Ok(Ac::Falsy(node.plain()));
        }
        Ok(Ac::Known {
            t: actors.table(name)?,
            binds_or_empty: false,
        })
    }

    /// アクターが替わったときの復旧のタグ列を返し、写しのスポットの記録を更新する。
    pub(crate) fn restore(
        &mut self,
        lua: &Lua,
        actor: &ActorLook,
        spot: &Value,
        leading: impl FnOnce() -> mlua::Result<Vec<Leading>>,
    ) -> mlua::Result<Vec<u8>> {
        let k = Rc::clone(&self.keys);
        self.root.set(&k.detached, Value::Nil)?;
        let name = Key::new(actor.name.clone());
        let spot = Key::new(spot.clone());
        let continuing = !actor.name.is_nil()
            && self.root.table(&k.owners)?.get(&spot)?.plain() == actor.name
            && self.root.table(&k.last_spots)?.get(&name)?.plain() == *spot.value();
        self.root.table(&k.owners)?.set(&spot, actor.name.clone())?;
        if actor.name.is_nil() || continuing {
            return Ok(Vec::new());
        }
        self.root
            .table(&k.last_spots)?
            .set(&name, spot.value().clone())?;
        let leading = leading()?;
        let mut out = self.restore_surface(lua, actor, &name, &spot, &leading)?;
        out.extend(self.restore_dressup(lua, actor, &name, &spot, &leading)?);
        Ok(out)
    }

    fn restore_surface(
        &mut self,
        lua: &Lua,
        actor: &ActorLook,
        name: &Key,
        spot: &Key,
        leading: &[Leading],
    ) -> mlua::Result<Vec<u8>> {
        let k = Rc::clone(&self.keys);
        let mut known = match self.ac(name)? {
            Ac::Known { t, .. } => t.get(&k.surface)?.plain(),
            Ac::Falsy(_) => Value::Nil,
        };
        if !truthy(&known) {
            known = default_surface(lua, actor)?;
        }
        if known.is_nil() {
            return Ok(Vec::new());
        }
        let shown = match self.root.table(&k.spots)?.child(spot)? {
            Some(cur) => cur.get(&k.surface)?.plain() == known,
            None => false,
        };
        if shown || leading.iter().any(|t| matches!(t, Leading::Surface)) {
            return Ok(Vec::new());
        }
        self.spot_entry(spot)?.set(&k.surface, known.clone())?;
        let mut out = Vec::new();
        push_tag(lua, &mut out, br"\s[", &[&known])?;
        Ok(out)
    }

    fn restore_dressup(
        &mut self,
        lua: &Lua,
        actor: &ActorLook,
        name: &Key,
        spot: &Key,
        leading: &[Leading],
    ) -> mlua::Result<Vec<u8>> {
        let k = Rc::clone(&self.keys);
        let skip = leading_explicit_binds(leading);
        let cats = dressup_categories(&actor.dressup, &mut self.ac(name)?, &k, None)?;
        let mut out = Vec::new();
        for cat in &cats {
            let mut ac = self.ac(name)?;
            let list = known_dressup(&actor.dressup, &mut ac, &k, cat)?;
            let stripped = ac.rec(&k, cat)?.get(&k.empty)? == Value::Integer(0);
            let mut others = Vec::new();
            let mut differs = match self.root.table(&k.spots)?.child(spot)? {
                None => dressup_differs(None, &list, &k.empty)?,
                Some(cur) => {
                    let binds = cur.table(&k.binds)?;
                    // 並びが空なら Lua の版はスポットのカテゴリの中を読まず、表でない値でもエラーにしない
                    let mut spot_cat = if list.is_empty() {
                        None
                    } else {
                        binds.child(cat)?
                    };
                    let d = dressup_differs(spot_cat.as_deref_mut(), &list, &k.empty)?;
                    if let (false, true, Some(sc)) = (d, stripped, spot_cat) {
                        others = spot_parts(sc, &k.empty)?;
                    }
                    d
                }
            };
            if !differs && !others.is_empty() {
                differs = stripped_differs(&mut self.ac(name)?.rec(&k, cat)?, &others, &k.empty)?;
            }
            if differs {
                out.extend(self.emit_dressup(lua, spot, cat, &list, &skip)?);
            }
        }
        Ok(out)
    }

    /// カテゴリを丸ごと bind-noevent で書き、スポットの記録を observe と同じ規則で更新する。
    fn emit_dressup(
        &mut self,
        lua: &Lua,
        spot: &Key,
        cat: &Key,
        list: &[(Value, Value)],
        skip: &[(Vec<u8>, Vec<u8>)],
    ) -> mlua::Result<Vec<u8>> {
        self.spot_entry(spot)?;
        let mut out = Vec::new();
        for (part, value) in list {
            if skip
                .iter()
                .any(|(c, q)| is_str(cat.value(), c) && is_str(part, q))
            {
                continue;
            }
            push_bind(lua, &mut out, cat, part, value)?;
            if is_empty_string(part) {
                self.reset_category(Some(spot), None, cat, true)?;
            } else {
                self.record_bind(Some(spot), None, cat, &Key::new(part.clone()), value)?;
            }
        }
        Ok(out)
    }

    /// アクター 1 人の表情と着せ替えを全部書くタグ列を返す。写しは読むだけで変えない。
    ///
    /// look は控えの表か nil。false は nil と違い、既定の着せ替えも書かない（Lua の版と同じ）。
    pub(crate) fn write_all(
        &mut self,
        lua: &Lua,
        actor: &ActorLook,
        spot: &Value,
        look: &Value,
    ) -> mlua::Result<Vec<u8>> {
        let k = Rc::clone(&self.keys);
        let mut look_tab = match look {
            Value::Table(t) => Some(Tab::of(t.clone())),
            v if !truthy(v) => None,
            v => return Err(type_error("index", v)),
        };
        let mut ac = match &mut look_tab {
            Some(t) => Ac::Known {
                t,
                binds_or_empty: true,
            },
            None => Ac::Falsy(look.clone()),
        };
        let mut surface = match &mut ac {
            Ac::Known { t, .. } => t.get(&k.surface)?.plain(),
            Ac::Falsy(_) => Value::Nil,
        };
        if !truthy(&surface) {
            surface = default_surface(lua, actor)?;
        }
        let mut out = Vec::new();
        if truthy(&surface) {
            push_tag(lua, &mut out, br"\s[", &[&surface])?;
        }
        let mut spot_binds = match self.root.table(&k.spots)?.child(&Key::new(spot.clone()))? {
            Some(cur) => cur.child(&k.binds)?,
            None => None,
        };
        for cat in dressup_categories(&actor.dressup, &mut ac, &k, spot_binds.as_deref_mut())? {
            let list = known_dressup(&actor.dressup, &mut ac, &k, &cat)?;
            for (part, value) in &list {
                push_bind(lua, &mut out, &cat, part, value)?;
            }
            let rec_false = ac.rec(&k, &cat)?.is_false();
            let worn = worn_only_now(spot_binds.as_deref_mut(), &cat, rec_false, &list, &k.empty)?;
            for part in worn {
                push_bind(lua, &mut out, &cat, &part, &Value::Integer(0))?;
            }
        }
        Ok(out)
    }
}
