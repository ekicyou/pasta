//! 着せ替えの計算: アクターの既知の着せ替えの並びと、スポットの着せ替えとの違い。

use super::super::value::truthy;
use super::is_empty_string;
use super::mirror::{Key, LookKeys, Tab};
use mlua::{LuaString, Value};

/// アクターの既知の着せ替え（記録の `actors[name]` か控え）。Lua の `ac` にあたる。
pub(super) enum Ac<'t> {
    /// `ac` が nil か false（`ac and …` はこの値になる）
    Falsy(Value),
    Known {
        t: &'t mut Tab,
        /// 控えは `binds` が無ければ空の表として読む（`look.binds or {}`）
        binds_or_empty: bool,
    },
}

impl Ac<'_> {
    /// `ac and ac.binds or {}`（空は None）
    fn binds(&mut self, k: &LookKeys) -> mlua::Result<Option<&mut Tab>> {
        match self {
            Ac::Falsy(_) => Ok(None),
            Ac::Known { t, .. } => t.child(&k.binds),
        }
    }

    /// `ac and ac.binds[cat]`
    pub(super) fn rec(&mut self, k: &LookKeys, cat: &Key) -> mlua::Result<Rec<'_>> {
        let binds = match self {
            Ac::Falsy(v) => return Ok(Rec::Falsy(v.clone())),
            Ac::Known {
                t,
                binds_or_empty: true,
            } => match t.child(&k.binds)? {
                Some(b) => b,
                None => return Ok(Rec::Falsy(Value::Nil)),
            },
            Ac::Known { t, .. } => t.table(&k.binds)?,
        };
        let node = binds.get(cat)?;
        if !node.truthy() {
            return Ok(Rec::Falsy(node.plain()));
        }
        binds.table(cat).map(Rec::Tab)
    }

    /// `ac and ac.order and ac.order[cat] or {}` のパーツ
    fn order(&mut self, k: &LookKeys, cat: &Key) -> mlua::Result<Vec<Value>> {
        let Ac::Known { t, .. } = self else {
            return Ok(Vec::new());
        };
        let Some(order) = t.child(&k.order)? else {
            return Ok(Vec::new());
        };
        let Some(order) = order.child(cat)? else {
            return Ok(Vec::new());
        };
        let mut parts = Vec::new();
        for i in 1.. {
            let part = order.get(&Key::int(i))?.plain();
            if part.is_nil() {
                break;
            }
            parts.push(part);
        }
        Ok(parts)
    }
}

/// アクターのカテゴリ 1 つの記録（`ac and ac.binds[cat]`）
pub(super) enum Rec<'t> {
    Falsy(Value),
    Tab(&'t mut Tab),
}

impl Rec<'_> {
    /// `(rec or {})[part]`
    pub(super) fn get(&mut self, part: &Key) -> mlua::Result<Value> {
        match self {
            Rec::Falsy(_) => Ok(Value::Nil),
            Rec::Tab(t) => Ok(t.get(part)?.plain()),
        }
    }

    pub(super) fn is_false(&self) -> bool {
        matches!(self, Rec::Falsy(Value::Boolean(false)))
    }
}

fn default_parts(dressup: &Value, cat: &Key) -> mlua::Result<Vec<(LuaString, Value)>> {
    let mut out = Vec::new();
    let Value::Table(dressup) = dressup else {
        return Ok(out);
    };
    let Value::Table(d) = dressup.raw_get::<Value>(cat.value())? else {
        return Ok(out);
    };
    d.for_each(|part: Value, v: Value| {
        if let Value::String(part) = part
            && !part.as_bytes().is_empty()
        {
            for n in [0, 1] {
                if v == Value::Integer(n) {
                    out.push((part.clone(), Value::Integer(n)));
                }
            }
        }
        Ok(())
    })?;
    Ok(out)
}

pub(super) fn dressup_categories(
    dressup: &Value,
    ac: &mut Ac,
    k: &LookKeys,
    spot_binds: Option<&mut Tab>,
) -> mlua::Result<Vec<Key>> {
    let mut cats: Vec<LuaString> = Vec::new();
    let mut add = |cat: &Value| {
        if let Value::String(cat) = cat
            && !cat.as_bytes().is_empty()
            && !cats.iter().any(|c| c.as_bytes() == cat.as_bytes())
        {
            cats.push(cat.clone());
        }
    };
    if let Value::Table(d) = dressup {
        d.for_each(|cat: Value, _: Value| {
            add(&cat);
            Ok(())
        })?;
    }
    if let Some(b) = ac.binds(k)? {
        b.pairs()?.for_each(|(cat, _)| add(cat));
    }
    if let Some(b) = spot_binds {
        b.pairs()?.for_each(|(cat, _)| add(cat));
    }
    cats.sort_by_key(|a| a.as_bytes());
    Ok(cats
        .into_iter()
        .map(|c| Key::new(Value::String(c)))
        .collect())
}

/// カテゴリの既知の着せ替えを出力の順に並べる（全部脱ぐ → 既定のパーツ → 記録の順のパーツ）。
pub(super) fn known_dressup(
    dressup: &Value,
    ac: &mut Ac,
    k: &LookKeys,
    cat: &Key,
) -> mlua::Result<Vec<(Value, Value)>> {
    let mut rec = ac.rec(k, cat)?;
    if rec.is_false() {
        return Ok(Vec::new());
    }
    let mut list = Vec::new();
    if rec.get(&k.empty)? == Value::Integer(0) {
        list.push((k.empty.value().clone(), Value::Integer(0)));
    } else {
        let mut names = Vec::new();
        for (part, v) in default_parts(dressup, cat)? {
            if rec.get(&Key::new(Value::String(part.clone())))?.is_nil() {
                names.push((part, v));
            }
        }
        names.sort_by_key(|a| a.0.as_bytes());
        list.extend(names.into_iter().map(|(p, v)| (Value::String(p), v)));
    }
    let parts = ac.order(k, cat)?;
    let mut rec = ac.rec(k, cat)?;
    for part in parts {
        let v = rec.get(&Key::new(part.clone()))?;
        list.push((part, v));
    }
    Ok(list)
}

/// 既知の着せ替えのどれかがスポットの実効値と違うか（spot_cat が None はスポットの記録が無い）
pub(super) fn dressup_differs(
    spot_cat: Option<&mut Tab>,
    list: &[(Value, Value)],
    empty: &Key,
) -> mlua::Result<bool> {
    let Some(t) = spot_cat else {
        return Ok(list.iter().any(|(_, v)| !v.is_nil()));
    };
    for (part, value) in list {
        if t.spot_effective(&Key::new(part.clone()), empty)? != *value {
            return Ok(true);
        }
    }
    Ok(false)
}

/// スポットの `""` 以外のパーツと、その実効値
pub(super) fn spot_parts(spot_cat: &mut Tab, empty: &Key) -> mlua::Result<Vec<(Key, Value)>> {
    let parts: Vec<Key> = spot_cat
        .pairs()?
        .filter(|(q, _)| !is_empty_string(q))
        .map(|(q, _)| Key::new(q.clone()))
        .collect();
    parts
        .into_iter()
        .map(|q| {
            let v = spot_cat.spot_effective(&q, empty)?;
            Ok((q, v))
        })
        .collect()
}

/// 全部脱いだアクターでは、スポットのほかのパーツもアクターの実効値と比べる。
pub(super) fn stripped_differs(
    rec: &mut Rec,
    others: &[(Key, Value)],
    empty: &Key,
) -> mlua::Result<bool> {
    let whole = rec.get(empty)?;
    for (q, effective) in others {
        let mut want = rec.get(q)?;
        if !truthy(&want) {
            want = whole.clone();
        }
        if *effective != want {
            return Ok(true);
        }
    }
    Ok(false)
}

/// 戻り先の並びに無く、スポットで付いているパーツ（昇順）
pub(super) fn worn_only_now(
    spot_binds: Option<&mut Tab>,
    cat: &Key,
    rec_false: bool,
    list: &[(Value, Value)],
    empty: &Key,
) -> mlua::Result<Vec<Value>> {
    let stripped = list.first().is_some_and(|(p, _)| is_empty_string(p));
    let Some(binds) = spot_binds else {
        return Ok(Vec::new());
    };
    if !binds.get(cat)?.truthy() || rec_false || stripped {
        return Ok(Vec::new());
    }
    let t = binds.table(cat)?;
    let unlisted: Vec<Value> = t
        .pairs()?
        .map(|(q, _)| q.clone())
        .filter(|q| !is_empty_string(q) && !list.iter().any(|(p, _)| p == q))
        .collect();
    let mut parts = Vec::new();
    for q in unlisted {
        if t.spot_effective(&Key::new(q.clone()), empty)? == Value::Integer(1) {
            parts.push(q);
        }
    }
    sort_like_lua(&mut parts)?;
    Ok(parts)
}

/// `table.sort` と同じく、文字列どうしはバイト列、数どうしは値で並べ、混ざればエラーにする。
fn sort_like_lua(v: &mut [Value]) -> mlua::Result<()> {
    let num = |x: &Value| match x {
        Value::Integer(i) => Some(*i as f64),
        Value::Number(n) => Some(*n),
        _ => None,
    };
    if v.len() < 2 {
        Ok(())
    } else if v.iter().all(Value::is_string) {
        v.sort_by(|a, b| match (a, b) {
            (Value::String(a), Value::String(b)) => a.as_bytes().cmp(&b.as_bytes()),
            _ => unreachable!(),
        });
        Ok(())
    } else if v.iter().all(|x| num(x).is_some()) {
        v.sort_by(|a, b| num(a).unwrap().total_cmp(&num(b).unwrap()));
        Ok(())
    } else {
        Err(mlua::Error::RuntimeError(
            "attempt to compare mixed values".into(),
        ))
    }
}
