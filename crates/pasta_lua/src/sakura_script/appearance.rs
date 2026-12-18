//! 見た目の記録の表（サーフェス・着せ替え）を出力した文字列から更新する。

use super::tag::{concat_piece, next_named_tag, tag_at, type_error};
use mlua::{IntoLua, Lua, LuaString, Table, Value};

/// 見た目に関わるタグの種類
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TagKind<'a> {
    Surface(&'a [u8]),
    Scope,
    Bind(&'a [u8]),
}

/// bind の引数の 2〜4 番目（省いた欄は空）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BindSpec<'a> {
    pub cat: &'a [u8],
    pub part: &'a [u8],
    pub val: &'a [u8],
}

fn surface_id<'a>(name: &'a [u8], arg: Option<&'a [u8]>) -> Option<&'a [u8]> {
    let id = match (name, arg) {
        (b"s", Some(a)) => a,
        ([b's', d], _) if d.is_ascii_digit() => &name[1..],
        _ => return None,
    };
    (!id.is_empty()).then_some(id)
}

fn is_scope(name: &[u8], arg: Option<&[u8]>) -> bool {
    matches!(name, b"0" | b"1" | b"h" | b"u")
        || (name == b"p" && arg.is_some())
        || matches!(name, [b'p', d] if d.is_ascii_digit())
}

fn is_bind(name: &[u8], arg: Option<&[u8]>) -> bool {
    name == b"!" && arg.is_some_and(|a| a.starts_with(b"bind,") || a.starts_with(b"bind-noevent,"))
}

/// タグを名前の正確な一致で分類する。見た目に関わらなければ None。
pub(crate) fn classify<'a>(name: &'a [u8], arg: Option<&'a [u8]>) -> Option<TagKind<'a>> {
    if let Some(id) = surface_id(name, arg) {
        Some(TagKind::Surface(id))
    } else if is_scope(name, arg) {
        Some(TagKind::Scope)
    } else if is_bind(name, arg) {
        arg.map(TagKind::Bind)
    } else {
        None
    }
}

/// bind の引数を `,` の単純な分割で読む。`"`・`\` を含むかカテゴリが空なら None。
pub(crate) fn parse_bind(arg: &[u8]) -> Option<BindSpec<'_>> {
    if arg.iter().any(|&b| b == b'"' || b == b'\\') {
        return None;
    }
    let mut f = arg.split(|&b| b == b',').skip(1);
    let cat = f.next().filter(|c| !c.is_empty())?;
    Some(BindSpec {
        cat,
        part: f.next().unwrap_or_default(),
        val: f.next().unwrap_or_default(),
    })
}

fn truthy(v: &Value) -> bool {
    !matches!(v, Value::Nil | Value::Boolean(false))
}

fn is_empty_string(v: &Value) -> bool {
    matches!(v, Value::String(s) if s.as_bytes().is_empty())
}

fn is_str(v: &Value, s: &[u8]) -> bool {
    matches!(v, Value::String(x) if x.as_bytes() == s)
}

fn index(v: &Value, key: impl IntoLua) -> mlua::Result<Value> {
    match v {
        Value::Table(t) => t.raw_get(key),
        _ => Err(type_error("index", v)),
    }
}

fn table_field(t: &Table, key: impl IntoLua) -> mlua::Result<Table> {
    match t.raw_get::<Value>(key)? {
        Value::Table(x) => Ok(x),
        v => Err(type_error("index", &v)),
    }
}

/// `t[key] or {}` の表。偽なら None。
fn opt_table_field(t: &Table, key: impl IntoLua) -> mlua::Result<Option<Table>> {
    match t.raw_get::<Value>(key)? {
        Value::Table(x) => Ok(Some(x)),
        v if !truthy(&v) => Ok(None),
        v => Err(type_error("index", &v)),
    }
}

fn table_field_or_new(lua: &Lua, t: &Table, key: impl IntoLua) -> mlua::Result<Table> {
    opt_table_field(t, key)?.map_or_else(|| lua.create_table(), Ok)
}

/// 空の記録の表（`pasta/store.lua` と同じ形）を作る。
pub(crate) fn new_state(lua: &Lua) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    for key in ["actors", "spots", "owners", "last_spots"] {
        t.raw_set(key, lua.create_table()?)?;
    }
    Ok(t)
}

fn entry(lua: &Lua, t: &Table, key: &Value) -> mlua::Result<Table> {
    match t.raw_get::<Value>(key)? {
        Value::Table(e) => Ok(e),
        v if !truthy(&v) => {
            let e = lua.create_table()?;
            e.raw_set("binds", lua.create_table()?)?;
            t.raw_set(key, &e)?;
            Ok(e)
        }
        v => Err(type_error("index", &v)),
    }
}

fn spot_effective(t: &Value, part: &Value) -> mlua::Result<Value> {
    if !truthy(t) {
        return Ok(Value::Nil);
    }
    Ok(match index(t, part)? {
        Value::Nil => index(t, "")?,
        Value::Boolean(false) => Value::Nil,
        v => v,
    })
}

fn bind_value(
    lua: &Lua,
    sp: Option<&Table>,
    cat: &LuaString,
    part: &Value,
    val: &[u8],
) -> mlua::Result<Value> {
    if !is_empty_string(part) && val.is_empty() {
        let spot_cat = match sp {
            Some(sp) => table_field(sp, "binds")?.raw_get(cat)?,
            None => Value::Nil,
        };
        let cur = spot_effective(&spot_cat, part)?;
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

fn spot_after_wear(lua: &Lua, t: &Table) -> mlua::Result<Table> {
    let out = lua.create_table()?;
    let whole: Value = t.raw_get("")?;
    out.raw_set("", &whole)?;
    if !whole.is_nil() {
        t.for_each(|q: Value, v: Value| {
            if !is_empty_string(&q) && v != Value::Integer(0) {
                out.raw_set(q, false)?;
            }
            Ok(())
        })?;
    }
    Ok(out)
}

fn record_bind(
    lua: &Lua,
    sp: Option<&Table>,
    ac: Option<&Table>,
    cat: &LuaString,
    part: &Value,
    v: &Value,
) -> mlua::Result<()> {
    if let Some(sp) = sp {
        let binds = table_field(sp, "binds")?;
        let mut t = table_field_or_new(lua, &binds, cat)?;
        if *v == Value::Integer(1) {
            t = spot_after_wear(lua, &t)?;
        }
        t.raw_set(part, v)?;
        binds.raw_set(cat, t)?;
    }
    if let Some(ac) = ac {
        let binds = table_field(ac, "binds")?;
        let t = table_field_or_new(lua, &binds, cat)?;
        t.raw_set(part, v)?;
        binds.raw_set(cat, t)?;
        let orders = table_field(ac, "order")?;
        let order = table_field_or_new(lua, &orders, cat)?;
        for i in (1..=order.raw_len()).rev() {
            if order.raw_get::<Value>(i)? == *part {
                order.raw_remove(i)?;
            }
        }
        order.raw_set(order.raw_len() + 1, part)?;
        orders.raw_set(cat, order)?;
    }
    Ok(())
}

fn reset_category(
    lua: &Lua,
    sp: Option<&Table>,
    ac: Option<&Table>,
    cat: &LuaString,
    strip: bool,
) -> mlua::Result<()> {
    let stripped = || -> mlua::Result<Value> {
        let t = lua.create_table()?;
        t.raw_set("", 0)?;
        Ok(Value::Table(t))
    };
    if let Some(sp) = sp {
        let v = if strip { stripped()? } else { Value::Nil };
        table_field(sp, "binds")?.raw_set(cat, v)?;
    }
    if let Some(ac) = ac {
        let v = if strip {
            stripped()?
        } else {
            Value::Boolean(false)
        };
        table_field(ac, "binds")?.raw_set(cat, v)?;
        let order = if strip {
            Value::Table(lua.create_table()?)
        } else {
            Value::Nil
        };
        table_field(ac, "order")?.raw_set(cat, order)?;
    }
    Ok(())
}

fn observe_bind(
    lua: &Lua,
    state: &Table,
    name: &Value,
    spot: &Value,
    arg: &[u8],
) -> mlua::Result<()> {
    let sp = if spot.is_nil() {
        None
    } else {
        Some(entry(lua, &table_field(state, "spots")?, spot)?)
    };
    let Some(spec) = parse_bind(arg) else {
        if let Some(sp) = &sp {
            sp.raw_set("binds", lua.create_table()?)?;
        }
        return Ok(());
    };
    let ac = if name.is_nil() {
        None
    } else {
        let ac = entry(lua, &table_field(state, "actors")?, name)?;
        if !truthy(&ac.raw_get::<Value>("order")?) {
            ac.raw_set("order", lua.create_table()?)?;
        }
        Some(ac)
    };
    let cat = lua.create_string(spec.cat)?;
    let part = Value::String(lua.create_string(spec.part)?);
    let whole = spec.part.is_empty();
    let v = bind_value(lua, sp.as_ref(), &cat, &part, spec.val)?;
    if v.is_nil() || (whole && v != Value::Integer(0)) {
        reset_category(lua, sp.as_ref(), ac.as_ref(), &cat, false)
    } else if whole {
        reset_category(lua, sp.as_ref(), ac.as_ref(), &cat, true)
    } else {
        record_bind(lua, sp.as_ref(), ac.as_ref(), &cat, &part, &v)
    }
}

fn observe_raw(lua: &Lua, state: &Table, text: &[u8]) -> mlua::Result<()> {
    let mut pos = 0;
    while let Some(u) = next_named_tag(text, pos) {
        if u.name.and_then(|n| classify(n, u.arg)).is_some() {
            return state.raw_set("spots", lua.create_table()?);
        }
        pos = u.next;
    }
    Ok(())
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
    if !has_actor || truthy(&state.raw_get::<Value>("detached")?) {
        return observe_raw(lua, state, text);
    }
    let mut pos = 0;
    while let Some(u) = next_named_tag(text, pos) {
        pos = u.next;
        match u.name.and_then(|n| classify(n, u.arg)) {
            Some(TagKind::Scope) => {
                state.raw_set("spots", lua.create_table()?)?;
                return state.raw_set("detached", true);
            }
            Some(TagKind::Surface(id)) => {
                let id = lua.create_string(id)?;
                if !name.is_nil() {
                    entry(lua, &table_field(state, "actors")?, name)?.raw_set("surface", &id)?;
                }
                if !spot.is_nil() {
                    entry(lua, &table_field(state, "spots")?, spot)?.raw_set("surface", &id)?;
                }
            }
            Some(TagKind::Bind(arg)) => observe_bind(lua, state, name, spot, arg)?,
            None => {}
        }
    }
    Ok(())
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

enum Leading {
    Surface,
    Bind(Vec<u8>),
}

/// アクターの既知の着せ替え（記録の `actors[name]` か控え）。Lua の `ac` にあたる。
enum Ac {
    /// `ac` が nil か false（`ac and …` はこの値になる）
    Falsy(Value),
    Known {
        /// None は控えの `binds` が無い（空の表として読む）
        binds: Option<Value>,
        order: Value,
    },
}

impl Ac {
    /// `ac and ac.binds or {}`（空は Nil）
    fn binds_or_empty(&self) -> Value {
        match self {
            Ac::Known { binds: Some(b), .. } => b.clone(),
            _ => Value::Nil,
        }
    }

    /// `ac and ac.binds[cat]`
    fn cat(&self, cat: &LuaString) -> mlua::Result<Value> {
        match self {
            Ac::Falsy(v) => Ok(v.clone()),
            Ac::Known { binds: None, .. } => Ok(Value::Nil),
            Ac::Known { binds: Some(b), .. } => index(b, cat),
        }
    }

    /// `ac and ac.order and ac.order[cat]`
    fn order(&self, cat: &LuaString) -> mlua::Result<Value> {
        match self {
            Ac::Known { order, .. } if truthy(order) => index(order, cat),
            _ => Ok(Value::Nil),
        }
    }
}

fn rec_get(rec: &Value, key: impl IntoLua) -> mlua::Result<Value> {
    if rec.is_nil() {
        Ok(Value::Nil)
    } else {
        index(rec, key)
    }
}

fn lua_tostring(lua: &Lua, v: &Value) -> mlua::Result<Vec<u8>> {
    match v {
        Value::Nil => Ok(b"nil".to_vec()),
        Value::Boolean(b) => Ok(b.to_string().into_bytes()),
        _ => concat_piece(lua, v),
    }
}

fn scan_leading_text(s: &[u8], found: &mut Vec<Leading>) -> bool {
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

fn leading_tags(lua: &Lua, tokens: &Table) -> mlua::Result<Vec<Leading>> {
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
    cat: &LuaString,
    part: &Value,
    value: &Value,
) -> mlua::Result<()> {
    let cat = Value::String(cat.clone());
    push_tag(lua, out, br"\![bind-noevent,", &[&cat, part, value])
}

fn restore_surface(
    lua: &Lua,
    state: &Table,
    actor: &ActorLook,
    spot: &Value,
    leading: &[Leading],
) -> mlua::Result<Vec<u8>> {
    let rec: Value = table_field(state, "actors")?.raw_get(&actor.name)?;
    let mut known = if truthy(&rec) {
        index(&rec, "surface")?
    } else {
        Value::Nil
    };
    if !truthy(&known) {
        known = default_surface(lua, actor)?;
    }
    if known.is_nil() {
        return Ok(Vec::new());
    }
    let spots = table_field(state, "spots")?;
    let cur: Value = spots.raw_get(spot)?;
    if truthy(&cur) && index(&cur, "surface")? == known {
        return Ok(Vec::new());
    }
    if leading.iter().any(|t| matches!(t, Leading::Surface)) {
        return Ok(Vec::new());
    }
    entry(lua, &spots, spot)?.raw_set("surface", &known)?;
    let mut out = Vec::new();
    push_tag(lua, &mut out, br"\s[", &[&known])?;
    Ok(out)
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

fn default_parts(dressup: &Value, cat: &LuaString) -> mlua::Result<Vec<(LuaString, Value)>> {
    let mut out = Vec::new();
    let Value::Table(dressup) = dressup else {
        return Ok(out);
    };
    let Value::Table(d) = dressup.raw_get::<Value>(cat)? else {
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

fn dressup_categories(
    dressup: &Value,
    ac_binds: &Value,
    spot_binds: &Value,
) -> mlua::Result<Vec<LuaString>> {
    let mut cats: Vec<LuaString> = Vec::new();
    let mut add = |cat: Value| {
        if let Value::String(cat) = cat
            && !cat.as_bytes().is_empty()
            && !cats.iter().any(|c| c.as_bytes() == cat.as_bytes())
        {
            cats.push(cat);
        }
        Ok(())
    };
    if let Value::Table(d) = dressup {
        d.for_each(|cat: Value, _: Value| add(cat))?;
    }
    for binds in [ac_binds, spot_binds] {
        match binds {
            Value::Table(t) => t.for_each(|cat: Value, _: Value| add(cat))?,
            v if !truthy(v) => {}
            v => return Err(type_error("iterate over", v)),
        }
    }
    cats.sort_by_key(|a| a.as_bytes());
    Ok(cats)
}

/// カテゴリの既知の着せ替えを出力の順に並べる（全部脱ぐ → 既定のパーツ → 記録の順のパーツ）。
fn known_dressup(
    lua: &Lua,
    dressup: &Value,
    ac: &Ac,
    cat: &LuaString,
) -> mlua::Result<Vec<(Value, Value)>> {
    let rec = ac.cat(cat)?;
    if rec == Value::Boolean(false) {
        return Ok(Vec::new());
    }
    let mut list = Vec::new();
    if rec_get(&rec, "")? == Value::Integer(0) {
        list.push((Value::String(lua.create_string("")?), Value::Integer(0)));
    } else {
        let mut names = Vec::new();
        for (part, v) in default_parts(dressup, cat)? {
            if rec_get(&rec, &part)?.is_nil() {
                names.push((part, v));
            }
        }
        names.sort_by_key(|a| a.0.as_bytes());
        list.extend(names.into_iter().map(|(p, v)| (Value::String(p), v)));
    }
    match ac.order(cat)? {
        Value::Table(order) => {
            for i in 1.. {
                let part: Value = order.raw_get(i)?;
                if part.is_nil() {
                    break;
                }
                let v = rec_get(&rec, &part)?;
                list.push((part, v));
            }
        }
        v if !truthy(&v) => {}
        v => return Err(type_error("iterate over", &v)),
    }
    Ok(list)
}

fn dressup_differs(spot_cat: &Value, list: &[(Value, Value)]) -> mlua::Result<bool> {
    for (part, value) in list {
        if spot_effective(spot_cat, part)? != *value {
            return Ok(true);
        }
    }
    Ok(false)
}

/// 全部脱いだアクターでは、スポットのほかのパーツもアクターの実効値と比べる。
fn stripped_differs(rec: &Value, spot_cat: &Value) -> mlua::Result<bool> {
    if !truthy(rec) || index(rec, "")? != Value::Integer(0) || !truthy(spot_cat) {
        return Ok(false);
    }
    let Value::Table(t) = spot_cat else {
        return Err(type_error("iterate over", spot_cat));
    };
    for pair in t.pairs::<Value, Value>() {
        let (q, _) = pair?;
        if is_empty_string(&q) {
            continue;
        }
        let mut want = index(rec, &q)?;
        if !truthy(&want) {
            want = index(rec, "")?;
        }
        if spot_effective(spot_cat, &q)? != want {
            return Ok(true);
        }
    }
    Ok(false)
}

/// カテゴリを丸ごと bind-noevent で書き、スポットの記録を observe と同じ規則で更新する。
fn emit_dressup(
    lua: &Lua,
    sp: &Table,
    cat: &LuaString,
    list: &[(Value, Value)],
    skip: &[(Vec<u8>, Vec<u8>)],
) -> mlua::Result<Vec<u8>> {
    let mut out = Vec::new();
    for (part, value) in list {
        let whole = is_empty_string(part);
        let skipped = matches!(part, Value::String(p)
            if skip.iter().any(|(c, q)| cat.as_bytes() == c && p.as_bytes() == q));
        if !whole && skipped {
            continue;
        }
        push_bind(lua, &mut out, cat, part, value)?;
        if whole {
            reset_category(lua, Some(sp), None, cat, true)?;
        } else {
            record_bind(lua, Some(sp), None, cat, part, value)?;
        }
    }
    Ok(out)
}

fn restore_dressup(
    lua: &Lua,
    state: &Table,
    actor: &ActorLook,
    spot: &Value,
    leading: &[Leading],
) -> mlua::Result<Vec<u8>> {
    let ac: Value = table_field(state, "actors")?.raw_get(&actor.name)?;
    let ac = if truthy(&ac) {
        Ac::Known {
            binds: Some(index(&ac, "binds")?),
            order: index(&ac, "order")?,
        }
    } else {
        Ac::Falsy(ac)
    };
    let skip = leading_explicit_binds(leading);
    let spots = table_field(state, "spots")?;
    let mut out = Vec::new();
    for cat in dressup_categories(&actor.dressup, &ac.binds_or_empty(), &Value::Nil)? {
        let list = known_dressup(lua, &actor.dressup, &ac, &cat)?;
        let cur: Value = spots.raw_get(spot)?;
        let spot_cat = if truthy(&cur) {
            index(&index(&cur, "binds")?, &cat)?
        } else {
            Value::Nil
        };
        let differs =
            dressup_differs(&spot_cat, &list)? || stripped_differs(&ac.cat(&cat)?, &spot_cat)?;
        if differs {
            out.extend(emit_dressup(
                lua,
                &entry(lua, &spots, spot)?,
                &cat,
                &list,
                &skip,
            )?);
        }
    }
    Ok(out)
}

/// アクターが替わったときの復旧のタグ列を返し、スポットの記録を更新する。
pub(crate) fn restore(
    lua: &Lua,
    state: &Table,
    actor: &ActorLook,
    spot: &Value,
    tokens: &Table,
) -> mlua::Result<Vec<u8>> {
    state.raw_set("detached", Value::Nil)?;
    let name = &actor.name;
    let owners = table_field(state, "owners")?;
    let continuing = !name.is_nil()
        && owners.raw_get::<Value>(spot)? == *name
        && table_field(state, "last_spots")?.raw_get::<Value>(name)? == *spot;
    owners.raw_set(spot, name)?;
    if name.is_nil() || continuing {
        return Ok(Vec::new());
    }
    table_field(state, "last_spots")?.raw_set(name, spot)?;
    let leading = leading_tags(lua, tokens)?;
    let mut out = restore_surface(lua, state, actor, spot, &leading)?;
    out.extend(restore_dressup(lua, state, actor, spot, &leading)?);
    Ok(out)
}

/// 戻り先の並びに無く、スポットで付いているパーツ（昇順）
fn worn_only_now(
    spot_cat: &Value,
    rec: &Value,
    list: &[(Value, Value)],
) -> mlua::Result<Vec<Value>> {
    let stripped = list.first().is_some_and(|(p, _)| is_empty_string(p));
    if !truthy(spot_cat) || *rec == Value::Boolean(false) || stripped {
        return Ok(Vec::new());
    }
    let Value::Table(t) = spot_cat else {
        return Err(type_error("iterate over", spot_cat));
    };
    let mut parts = Vec::new();
    for pair in t.pairs::<Value, Value>() {
        let (q, _) = pair?;
        if !is_empty_string(&q)
            && !list.iter().any(|(p, _)| *p == q)
            && spot_effective(spot_cat, &q)? == Value::Integer(1)
        {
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

/// アクター 1 人の表情と着せ替えを全部書くタグ列を返す。記録の表は変えない。
///
/// look は控えの表か nil。false は nil と違い、既定の着せ替えも書かない（Lua の版と同じ）。
pub(crate) fn write_all(
    lua: &Lua,
    state: &Table,
    actor: &ActorLook,
    spot: &Value,
    look: &Value,
) -> mlua::Result<Vec<u8>> {
    let ac = if truthy(look) {
        let binds = index(look, "binds")?;
        Ac::Known {
            binds: truthy(&binds).then_some(binds),
            order: index(look, "order")?,
        }
    } else {
        Ac::Falsy(look.clone())
    };
    let mut out = Vec::new();
    let mut surface = if truthy(look) {
        index(look, "surface")?
    } else {
        Value::Nil
    };
    if !truthy(&surface) {
        surface = default_surface(lua, actor)?;
    }
    if truthy(&surface) {
        push_tag(lua, &mut out, br"\s[", &[&surface])?;
    }
    let cur: Value = table_field(state, "spots")?.raw_get(spot)?;
    let spot_binds = if truthy(&cur) {
        index(&cur, "binds")?
    } else {
        Value::Nil
    };
    for cat in dressup_categories(&actor.dressup, &ac.binds_or_empty(), &spot_binds)? {
        let list = known_dressup(lua, &actor.dressup, &ac, &cat)?;
        for (part, value) in &list {
            push_bind(lua, &mut out, &cat, part, value)?;
        }
        let spot_cat = if truthy(&spot_binds) {
            index(&spot_binds, &cat)?
        } else {
            Value::Nil
        };
        for part in worn_only_now(&spot_cat, &ac.cat(&cat)?, &list)? {
            push_bind(lua, &mut out, &cat, &part, &Value::Integer(0))?;
        }
    }
    Ok(out)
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
    internal.set(
        "appearance_new",
        lua.create_function(|lua, ()| new_state(lua))?,
    )?;
    internal.set("appearance_observe", lua.create_function(lua_observe)?)?;
    internal.set("appearance_restore", lua.create_function(lua_restore)?)?;
    internal.set("appearance_write_all", lua.create_function(lua_write_all)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::rc::Rc;

    #[test]
    fn classify_matches_names_exactly() {
        let c = |name: &'static [u8], arg: Option<&'static [u8]>| classify(name, arg);
        assert_eq!(c(b"s", Some(b"5")), Some(TagKind::Surface(b"5")));
        assert_eq!(c(b"s3", None), Some(TagKind::Surface(b"3")));
        assert_eq!(c(b"s", Some(b"")), None);
        assert_eq!(c(b"s", None), None);
        assert_eq!(c(b"sa", None), None);
        assert_eq!(c(b"s12", None), None);
        for name in [&b"0"[..], b"1", b"h", b"u", b"p3"] {
            assert_eq!(c(name, None), Some(TagKind::Scope), "{name:?}");
        }
        assert_eq!(c(b"p", Some(b"2")), Some(TagKind::Scope));
        assert_eq!(c(b"p", None), None);
        assert_eq!(c(b"_u", Some(b"0x3042")), None);
        assert_eq!(c(b"2", None), None);
        assert_eq!(
            c(b"!", Some(b"bind,a,b,1")),
            Some(TagKind::Bind(b"bind,a,b,1"))
        );
        assert_eq!(
            c(b"!", Some(b"bind-noevent,a")),
            Some(TagKind::Bind(b"bind-noevent,a"))
        );
        assert_eq!(c(b"!", Some(b"bind")), None);
        assert_eq!(c(b"!", Some(b"binder,a")), None);
        assert_eq!(c(b"!", None), None);
    }

    #[test]
    fn parse_bind_reads_fields_two_to_four() {
        let p = |a: &'static [u8]| parse_bind(a).map(|b| (b.cat, b.part, b.val));
        assert_eq!(p(b"bind,c,p,1"), Some((&b"c"[..], &b"p"[..], &b"1"[..])));
        assert_eq!(p(b"bind,c,p,1,x"), Some((&b"c"[..], &b"p"[..], &b"1"[..])));
        assert_eq!(p(b"bind,c"), Some((&b"c"[..], &b""[..], &b""[..])));
        assert_eq!(p(b"bind,c,,"), Some((&b"c"[..], &b""[..], &b""[..])));
        assert_eq!(p(b"bind,,p,1"), None);
        assert_eq!(p(br#"bind,"c",p,1"#), None);
        assert_eq!(p(br"bind,c,p\q,1"), None);
    }

    fn lua_observe_fn(lua: &Lua) -> mlua::Function {
        lua.create_function(lua_observe).unwrap()
    }

    #[test]
    fn records_surface_per_speaker_and_spot_and_keeps_actors_table() {
        let lua = Lua::new();
        let state = new_state(&lua).unwrap();
        let actors: Table = state.raw_get("actors").unwrap();
        let a = Value::String(lua.create_string("A").unwrap());
        observe(&lua, &state, true, &a, &Value::Integer(2), br"\s[5]x\s3").unwrap();
        observe(
            &lua,
            &state,
            true,
            &Value::Nil,
            &Value::Integer(0),
            br"\s[smile]",
        )
        .unwrap();
        let get = |path: &str| -> Value { lua.load(path).call(&state).unwrap() };
        assert_eq!(
            get("return (...).actors.A.surface").as_string().unwrap(),
            "3"
        );
        assert_eq!(
            get("return (...).spots[2].surface").as_string().unwrap(),
            "3"
        );
        assert_eq!(
            get("return (...).spots[0].surface").as_string().unwrap(),
            "smile"
        );
        assert!(get("return (...).spots['2']").is_nil());

        observe(&lua, &state, true, &a, &Value::Integer(0), br"\1").unwrap();
        let after: Table = state.raw_get("actors").unwrap();
        assert_eq!(actors.to_pointer(), after.to_pointer());
        assert!(get("return next((...).spots)").is_nil());
        assert_eq!(get("return (...).detached"), Value::Boolean(true));
    }

    #[test]
    fn lua_observe_rejects_non_string_text_and_non_table_state() {
        let lua = Lua::new();
        let f = lua_observe_fn(&lua);
        let state = new_state(&lua).unwrap();
        assert!(f.call::<()>((&state, true, "A", 0, 5)).is_err());
        assert!(f.call::<()>((&state, true, "A", 0, Value::Nil)).is_err());
        assert!(f.call::<()>(("state", true, "A", 0, r"\s[1]")).is_err());
        f.call::<()>(("state", true, "A", 0, "no tags")).unwrap();
        f.call::<()>((&state, true, "A", 0, r"\s[1]")).unwrap();
    }

    fn dump(v: &Value) -> String {
        match v {
            Value::Integer(i) => format!("n:{}", *i as f64),
            Value::Number(n) => format!("n:{n}"),
            Value::String(s) => format!("s:\"{}\"", s.as_bytes().escape_ascii()),
            Value::Table(t) => {
                let mut entries = Vec::new();
                t.for_each(|k: Value, v: Value| {
                    entries.push(format!("{}={}", dump(&k), dump(&v)));
                    Ok(())
                })
                .unwrap();
                entries.sort();
                format!("{{{}}}", entries.join(","))
            }
            other => format!("{other:?}"),
        }
    }

    fn tables_by_path(v: &Value, path: String, out: &mut BTreeMap<String, usize>) {
        if let Value::Table(t) = v {
            out.insert(path.clone(), t.to_pointer() as usize);
            t.for_each(|k: Value, v: Value| {
                tables_by_path(&v, format!("{path}/{}", dump(&k)), out);
                Ok(())
            })
            .unwrap();
        }
    }

    /// 関数を包み、呼ぶ前にあった表のうち同じ表のまま残った道筋を記録する。
    fn tracking(lua: &Lua, inner: mlua::Function, log: Rc<RefCell<Vec<String>>>) -> mlua::Function {
        lua.create_function(move |_, args: mlua::MultiValue| {
            let state = args.front().cloned().unwrap_or(Value::Nil);
            let mut before = BTreeMap::new();
            tables_by_path(&state, String::new(), &mut before);
            let ret = inner.call::<mlua::MultiValue>(args)?;
            let mut after = BTreeMap::new();
            tables_by_path(&state, String::new(), &mut after);
            let kept: Vec<_> = before
                .iter()
                .map(|(p, ptr)| format!("{p}:{}", after.get(p) == Some(ptr)))
                .collect();
            log.borrow_mut().push(kept.join(" "));
            Ok(ret)
        })
        .unwrap()
    }

    const PRELUDE: &str = r#"
local OBS, NEW, REST, WALL = ...
local A, X, Y = { name = "A" }, { name = "X" }, { name = "Y" }
local D = { name = "D", surface = 0, dressup = { ["帽子"] = { ["リボン"] = 1, ["麦わら"] = 0 }, ["服"] = { ["上着"] = 0 } } }
local function talk(text)
    return { { type = "talk", text = text } }
end
local function known()
    local s = NEW()
    OBS(s, X, 0, "\\s[7]")
    OBS(s, Y, 1, "\\s[8]")
    return s
end
local function dressed()
    local s = NEW()
    OBS(s, X, 0, "\\![bind,帽子,花,1]\\![bind,腕,時計,1]")
    OBS(s, Y, 1, "\\![bind,帽子,花,0]")
    s.actors.A = { binds = { ["帽子"] = { ["麦わら"] = 1 }, ["腕"] = { ["時計"] = 0 } },
        order = { ["帽子"] = { "麦わら" }, ["腕"] = { "時計" } } }
    return s
end
local function stripped_then_two()
    local s = NEW()
    OBS(s, A, 0, "\\![bind,帽子,,0]\\![bind,帽子,X,1]\\![bind,帽子,Y,1]")
    return s
end
local function each(list, f)
    local out = {}
    for i, v in ipairs(list) do
        out[i] = f(v)
    end
    return out
end
"#;

    /// 凍らせた Lua の版の `APPEARANCE.observe` と同じ結果になるかを確かめる台本（最後に表を返す）
    const SCENARIOS: &[&str] = &[
        r#"local s = NEW() OBS(s, A, 0, "\\s[5]こんにちは") OBS(s, A, 2, "\\s3やあ") return s"#,
        r#"local s = NEW() OBS(s, A, 0, "\\s[smile]") OBS(s, A, 0, "\\s[-1]") return s"#,
        r#"local s = NEW() OBS(s, A, 0, "\\s[0]あ\\_w[100]\\s[10]い\\s4う") return s"#,
        r#"local s = known() OBS(s, A, 0, "\\\\s[5]") OBS(s, A, 0, "C:\\\\s[0]\\_w[50]と\\\\\\\\s[0]") return s"#,
        r#"local s = known() OBS(s, A, 0, "\\\\\\s[5]") OBS(s, A, 1, "\\%s[6]") return s"#,
        r#"local s = known() OBS(s, A, 0, "\\_?\\s[1]\\1\\_?") return s"#,
        r#"local s = known() OBS(s, A, 0, "\\_?\\s[1]") OBS(s, A, 1, "\\s3x") return s"#,
        r#"local s = known() OBS(s, A, 0, "\\![raise,OnX,\\s[0]]あ\\_a[\\s[3]]い") OBS(s, A, 0, "あ\\n\\_w[300]\\![set,balloontimeout,0]\\w9") OBS(s, A, 0, "こんにちは s[5]") return s"#,
        r#"local s = known() OBS(s, A, 0, "\\s[]あ") OBS(s, nil, nil, "\\s[]") return s"#,
        r#"return each({ "あ\\", "\\s[", "\\s[5", "\\s[5あ\\", "\\p[", "\\![bind,a,b,1", "\\p\\s[1]" }, function(t)
            local s = known() OBS(s, A, 0, t) OBS(s, nil, nil, t) return s end)"#,
        r#"local s = NEW() OBS(s, {}, 0, "\\s[5]") OBS(s, {}, 0, "\\![bind,帽子,リボン,1]\\![bind,腕,,1]") return s"#,
        r#"return each({ "\\0", "\\1", "\\h", "\\u", "\\p[2]", "\\p3", "\\hello", "\\p3x" }, function(tag)
            local s = known() OBS(s, A, 0, "\\s[1]あ" .. tag .. "\\s[10]い") return s end)"#,
        r#"local s = NEW() s.owners[0] = "A" s.last_spots.A = 0
            OBS(s, A, 0, "\\1\\s[10]") OBS(s, A, 0, "\\s[5]") OBS(s, A, 0, "\\![bind,c,p,1]")
            s.detached = nil OBS(s, A, 0, "\\s[6]") return s"#,
        r#"local s = NEW() s.detached = false OBS(s, A, 0, "\\s[6]") return s"#,
        r#"return each({ "\\_u[0x3042]\\s[3]", "\\_?\\1\\_?\\s[3]", "\\_u[0x3042]\\_q\\![open,inputbox]" }, function(t)
            local s = known() OBS(s, A, 0, t) return s end)"#,
        r#"return each({ "\\s[3]", "\\s3", "\\![bind,頭,帽子,1]", "\\![bind-noevent,頭,帽子,0]", "\\1", "\\p[1]",
                "\\![set,property,a,b]\\_w[100]\\n", "\\\\s[1]\\![raise,OnX,\\s[0]]" }, function(t)
            local s = known() s.owners[0] = "X" s.last_spots.X = 0 OBS(s, nil, nil, "あ" .. t .. "い") return s end)"#,
        r#"local s = NEW() OBS(s, A, 0, "\\![bind,帽子,リボン,1]あ\\![bind,腕,時計,0]") OBS(s, A, 0, "\\![bind-noevent,帽子,麦わら,0]") return s"#,
        r#"local s = NEW() OBS(s, A, 0, "\\![bind,帽子,麦わら,1]") OBS(s, A, 0, "\\![bind,帽子,リボン,1]") OBS(s, A, 0, "\\![bind,帽子,麦わら,0]") return s"#,
        r#"local s = NEW() OBS(s, A, 0, "\\![bind,帽子,麦わら,1]\\![bind,帽子,花,0]\\![bind,腕,時計,1]") OBS(s, A, 0, "\\![bind,帽子,リボン,1]") return s"#,
        r#"local s = NEW() OBS(s, A, 0, "\\![bind,帽子,麦わら,1]\\![bind,帽子,リボン,0]") return s"#,
        r#"local s = NEW() OBS(s, A, 0, "\\![bind,帽子,麦わら,1]\\![bind,腕,時計,1]") OBS(s, A, 0, "\\![bind,帽子,,0]") return s"#,
        r#"local s = NEW() OBS(s, A, 0, "\\![bind,帽子,,0]\\![bind,帽子,花,0]\\![bind,帽子,リボン,1]") return s"#,
        r#"return stripped_then_two()"#,
        r#"local s = stripped_then_two() OBS(s, A, 0, "\\![bind,帽子,X]") return s"#,
        r#"local s = stripped_then_two() OBS(s, A, 0, "\\![bind,帽子,X,0]") return s"#,
        r#"local s = stripped_then_two() OBS(s, A, 0, "\\![bind,帽子,,0]") return s"#,
        r#"local s = NEW() OBS(s, A, 0, "\\![bind,帽子,麦わら,1]") OBS(s, A, 0, "\\![bind,帽子,麦わら]") OBS(s, A, 0, "\\![bind,帽子,麦わら,]") return s"#,
        r#"local s = NEW() OBS(s, A, 0, "\\![bind,帽子,,0]\\![bind,帽子,リボン]") return s"#,
        r#"return each({ "\\![bind,帽子,リボン]", "\\![bind,帽子,,1]", "\\![bind,帽子,,]", "\\![bind,帽子]" }, function(t)
            local s = dressed() OBS(s, A, 0, t) return s end)"#,
        r#"local s = dressed() OBS(s, A, 0, "\\![bind,帽子,,1]\\![bind,帽子,リボン,1]") return s"#,
        r#"return each({ '\\![bind,"帽,子",リボン,1]', "\\![bind,帽子,リ\\ボン,1]", "\\![bind,,リボン,1]" }, function(t)
            local s = dressed() OBS(s, X, 0, "\\s[3]") OBS(s, A, 0, t) return s end)"#,
        r#"local s = dressed() OBS(s, A, 0, "\\![bind,腕,時計,1]\\1\\![bind,帽子,リボン,1]") OBS(s, A, 0, "\\![bind,帽子,花,1]") return s"#,
        r#"local s = dressed() OBS(s, nil, nil, "\\![bind,帽子,リボン,1]") return s"#,
        r#"return each({ "\\![bind,c,p,1]", "\\![bind,c,p]", "\\![bind,c,,0]", "\\![bind,c,,1]", "\\![bind,c,p,2]", "\\![bind,c,p,1,x]", '\\![bind,"c",p,1]' }, function(t)
            local s = dressed() OBS(s, A, nil, t) OBS(s, {}, nil, t) return s end)"#,
        r#"local s = NEW() OBS(s, { name = false }, 2^33, "\\s[1]\\![bind,a,b,1]") OBS(s, { name = 1 }, "0", "\\s[2]\\![bind,a,b]")
            OBS(s, { name = 2^40 }, false, "\\s[3]\\![bind,a,,0]") OBS(s, A, -0.5, "\\s[4]") return s"#,
        r#"local s = NEW() s.spots[0] = false s.actors.A = false OBS(s, A, 0, "\\s[1]")
            s.spots[1] = false s.actors.B = false OBS(s, { name = "B" }, 1, "\\![bind,c,p,1]") return s"#,
        r#"local s = NEW() s.spots[0] = { binds = { c = { [""] = false, p = false }, d = false } }
            OBS(s, A, 0, "\\![bind,c,q]") OBS(s, A, 0, "\\![bind,c,p]") OBS(s, A, 0, "\\![bind,d,p]") return s"#,
        r#"local s = NEW() s.spots[0] = { binds = { c = { p = "1", q = 1.5 } } }
            OBS(s, A, 0, "\\![bind,c,p]") OBS(s, A, 0, "\\![bind,c,q]") return s"#,
        r#"local s = NEW() s.actors.A = { binds = { c = false }, order = { c = { "p", "q", "p" }, d = { "p" } } }
            OBS(s, A, nil, "\\![bind,c,p,1]") OBS(s, A, nil, "\\![bind,d,p,0]") return s"#,
        r#"local s = NEW() s.actors.A = { binds = {} } OBS(s, A, nil, "\\![bind,c,p,1]") return s"#,
        r#"local s = NEW() s.spots[0] = { binds = { c = { [""] = 0, [1] = 1, p = 0, q = false, r = 1, s = 0.0 } } }
            OBS(s, {}, 0, "\\![bind,c,z,1]") return s"#,
        r#"local s = NEW() s.spots[0] = { binds = { c = { p = 1, q = 0 } } } OBS(s, {}, 0, "\\![bind,c,z,1]") return s"#,
        r#"local s = NEW() s.detached = true OBS(s, A, 0, "\\_w[5]") OBS(s, A, 0, "\\s[1]") return s"#,
    ];

    /// 凍らせた Lua の版でもエラーになる台本
    const ERROR_SCENARIOS: &[&str] = &[
        r#"local s = NEW() s.spots = 5 OBS(s, A, 0, "\\s[1]")"#,
        r#"local s = NEW() s.actors.A = 5 OBS(s, A, nil, "\\s[1]")"#,
        r#"local s = NEW() s.spots[0] = { binds = 3 } OBS(s, A, 0, "\\![bind,c,p,1]")"#,
        r#"local s = NEW() s.spots[0] = { binds = { c = { p = {} } } } OBS(s, A, 0, "\\![bind,c,p]")"#,
        r#"local s = NEW() OBS(s, A, 0/0, "\\s[1]")"#,
    ];

    /// 凍らせた Lua の版の `APPEARANCE.restore`・`write_all` と同じ結果になるかを確かめる台本
    const RESTORE_SCENARIOS: &[&str] = &[
        r#"local s = NEW() return { REST(s, D, 0, {}), REST(s, D, 0, {}), s }"#,
        r#"local s = NEW() local B = { name = "B" }
            return { REST(s, D, 0, {}), REST(s, B, 0, {}), REST(s, D, 0, {}), REST(s, D, 1, {}), REST(s, D, 1, {}), REST(s, D, 0, {}), s }"#,
        r#"local s = NEW() OBS(s, D, 0, "\\s[7]\\![bind,帽子,リボン,0]\\![bind,帽子,花,1]") local Z = { name = "Z", surface = 3 }
            local a = REST(s, Z, 0, {}) OBS(s, Z, 0, "\\![bind,帽子,花,0]\\![bind,服,上着,1]") return { a, REST(s, D, 0, {}), s }"#,
        r#"return each({ {}, talk("\\![bind,帽子,リボン,0]あ"), talk("\\![bind,帽子,リボン]"), talk("\\![bind,帽子,,0]"),
                talk("\\![bind,服,上着,1]\\s[4]"), talk("\\![bind-noevent,帽子,麦わら,1]\\![bind,帽子,リボン,2]"),
                talk("\\![bind,帽子,リボン,1]\\![bind,服,上着,0]"), talk('\\![bind,"帽子",リボン,1]') }, function(tokens)
            local s = NEW() s.spots[0] = { binds = { ["帽子"] = { [""] = 0 } } } return { REST(s, D, 0, tokens), s } end)"#,
        r#"local s = stripped_then_two() s.owners[0] = "X" s.spots[0].binds["帽子"].Z = 1 return { REST(s, A, 0, {}), s }"#,
        r#"local s = stripped_then_two() s.owners[0] = "X" s.spots[0].binds["帽子"] = { [""] = 0, X = 1, Y = 1 }
            local a = REST(s, A, 0, {}) s.owners[0] = "X" s.spots[0].binds["帽子"].Z = 1
            local b = REST(s, A, 0, {}) s.owners[0] = "X" s.spots[0].binds["帽子"].Z = 0 return { a, b, REST(s, A, 0, {}), s }"#,
        r#"local s = NEW() s.actors.D = { binds = { ["帽子"] = false }, surface = "9" } return { REST(s, D, 2, {}), s }"#,
        r#"return each({ { { type = "surface", id = 5 } }, { { type = "surface", id = "" } }, { { type = "surface" } },
                { { type = "surface", id = false } }, talk("\\s[3]"), talk("あ\\s[3]"), talk("\\\\s[3]"), talk("\\_?x\\_?\\s[3]"),
                talk("\\_?\\_?\\s[3]"), talk("\\_w[5]\\s3"), talk("\\1\\s[3]"), talk("\\p[1]\\s[3]"), talk("\\s[]\\s[3]"), talk("\\"),
                { { type = "talk", text = "" }, { type = "sakura_script", text = "\\s[3]" } },
                { { type = "talk" }, { type = "talk", text = false }, { type = "x", text = "\\s[1]" }, { type = "talk", text = "\\s[3]" } },
                { { type = "raw_script", text = "" }, { type = "talk", text = "\\s[3]" } },
                { { type = "talk", text = "" }, nil, { type = "talk", text = "\\s[3]" } } }, function(tokens)
            local s = NEW() return { REST(s, D, 0, tokens), s } end)"#,
        r#"return each({ 0, 1.5, -1, "", "smile", {}, true, 2^40 }, function(v)
            local s = NEW() return { REST(s, { name = "E", surface = v }, 0, {}), s } end)"#,
        r#"return each({ "x", { ["帽子"] = "x" }, { ["帽子"] = { [""] = 1, [1] = 1, a = 2, b = "1", c = 1.0, d = 0, e = true } },
                { [""] = { a = 1 }, [5] = { a = 1 }, ["服"] = {} } }, function(d)
            local s = NEW() return { REST(s, { name = "E", dressup = d }, 0, {}), s } end)"#,
        r#"local s = NEW() OBS(s, D, 0, "\\s[0]") s.owners[0] = "X" return { REST(s, D, 0, {}), s }"#,
        r#"local s = NEW() s.actors.D = { binds = {}, surface = 12 } s.spots[0] = { binds = {}, surface = "12" }
            local a = REST(s, D, 0, {}) s.owners[0] = "X" return { a, REST(s, D, 0, {}), s }"#,
        r#"local s = NEW() s.detached = true s.owners[0] = "D" s.last_spots.D = 0 local a = REST(s, D, 0, {})
            s.detached = true local b = REST(s, {}, 0, {}) return { a, b, s }"#,
        r#"local s = NEW() return { REST(s, D, 2^33, {}), REST(s, D, 2^33, {}), REST(s, D, -0.5, {}), s }"#,
        r#"local s = NEW() s.actors.D = { binds = { ["帽子"] = { [1] = 1, ["リボン"] = 0 } }, order = { ["帽子"] = { 1, "リボン" } } }
            return { REST(s, D, 0, {}), s }"#,
        r#"local s = NEW() s.actors.D = { binds = { c = { p = 1 } }, order = { c = { "q" } } } return { REST(s, D, 0, {}), s }"#,
        r#"local s = NEW() s.actors.D = false s.spots[0] = false return { REST(s, D, 0, {}), s }"#,
        r#"local s = dressed() return { REST(s, A, 0, {}), REST(s, X, 1, {}), REST(s, A, 1, {}), s }"#,
        r#"local s = NEW() OBS(s, X, 0, "\\![bind,帽子,花,1]\\![bind,帽子,リボン,1]\\![bind,腕,時計,1]\\![bind,腕,指輪,0]")
            return { WALL(s, D, 0, nil), WALL(s, D, 1, nil), WALL(s, { name = "E" }, 0, nil), s }"#,
        r#"local look = { surface = "5", binds = { ["帽子"] = { ["リボン"] = 1, ["麦わら"] = 0 }, ["服"] = false }, order = {} }
            local s = NEW() OBS(s, X, 0, "\\![bind,服,上着,1]\\![bind,服,靴,1]\\![bind,帽子,花,1]")
            return { WALL(s, D, 0, look),
                WALL(s, D, 0, { surface = "5", binds = look.binds, order = { ["帽子"] = { "リボン", "麦わら" } } }),
                WALL(s, D, 0, { binds = { ["帽子"] = { [""] = 0, ["花"] = 1 } }, order = { ["帽子"] = { "花" } } }),
                WALL(s, D, 0, { surface = false }), WALL(s, D, 0, {}), WALL(s, D, 0, false),
                WALL(NEW(), D, 0, { surface = 0, binds = { c = { p = 1.0 } }, order = { c = { "p" } } }), s }"#,
        r#"local s = NEW() s.spots[0] = { binds = { c = { [2] = 1, [1] = 1, z = 0, [""] = 1 }, d = { [""] = 1, q = false, r = 1 } } }
            s.spots[1] = { binds = false } s.spots[2] = false
            return { WALL(s, {}, 0, nil), WALL(s, {}, 1, nil), WALL(s, {}, 2, nil), WALL(s, {}, 3, { binds = { c = false } }), s }"#,
        r#"local s = stripped_then_two() s.spots[0].binds["帽子"].Z = 1
            return { WALL(s, A, 0, s.actors.A), WALL(s, A, 0, { binds = { ["帽子"] = { Q = 1 } }, order = { ["帽子"] = { "Q" } } }), s }"#,
    ];

    /// 凍らせた Lua の版でもエラーになる restore・write_all の台本
    const RESTORE_ERROR_SCENARIOS: &[&str] = &[
        r#"REST("state", D, 0, {})"#,
        r#"local s = NEW() REST(s, D, 0, talk(5))"#,
        r#"local s = NEW() REST(s, D, nil, {})"#,
        r#"local s = NEW() s.actors.D = { binds = 5 } REST(s, D, 0, {})"#,
        r#"local s = NEW() s.actors.D = { binds = { c = { p = 1 } }, order = { c = { "q" } } } WALL(s, D, 0, s.actors.D)"#,
        r#"local s = NEW() s.spots[0] = { binds = { c = { a = 1, [1] = 1 } } } WALL(s, {}, 0, nil)"#,
        r#"local s = NEW() WALL(s, D, 0, 5)"#,
        r#"WALL("state", D, 0, nil)"#,
    ];

    /// 凍らせた Lua の版の `appearance.lua` を本物の `@pasta_sakura_script` で読み込む。
    fn lua_with_old_appearance() -> (Lua, Table) {
        let lua = Lua::new();
        let module = crate::sakura_script::register(&lua, None).unwrap();
        let package: Table = lua.globals().get("package").unwrap();
        let loaded: Table = package.get("loaded").unwrap();
        loaded.set("@pasta_sakura_script", module).unwrap();
        let path = format!(
            "{}/tests/fixtures/legacy_shell/appearance.lua",
            env!("CARGO_MANIFEST_DIR")
        );
        let old: Table = lua.load("return dofile(...)").call(path).unwrap();
        (lua, old)
    }

    /// 凍らせた Lua の版の observe・new・restore・write_all
    fn old_fns(old: &Table) -> [mlua::Function; 4] {
        ["observe", "new", "restore", "write_all"].map(|k| old.get(k).unwrap())
    }

    /// 殻と同じ形で Rust を呼ぶ observe・new・restore・write_all
    fn rust_fns(lua: &Lua) -> [mlua::Function; 4] {
        let (observe, restore, write_all): (mlua::Function, mlua::Function, mlua::Function) = lua
            .load(
                r#"local observe, restore, write_all = ...
                return function(state, actor, spot, text)
                    if not text:find("\\", 1, true) then
                        return
                    end
                    local name
                    if actor ~= nil then
                        name = actor.name
                    end
                    observe(state, actor ~= nil, name, spot, text)
                end, function(state, actor, spot, tokens)
                    return restore(state, actor.name, actor.surface, actor.dressup, spot, tokens)
                end, function(state, actor, spot, look)
                    return write_all(state, actor.surface, actor.dressup, spot, look)
                end"#,
            )
            .call((
                lua_observe_fn(lua),
                lua.create_function(lua_restore).unwrap(),
                lua.create_function(lua_write_all).unwrap(),
            ))
            .unwrap();
        let new = lua.create_function(|lua, ()| new_state(lua)).unwrap();
        [observe, new, restore, write_all]
    }

    fn run(
        lua: &Lua,
        body: &str,
        fns: &[mlua::Function; 4],
    ) -> (mlua::Result<String>, Vec<String>) {
        let log = Rc::new(RefCell::new(Vec::new()));
        let track = |f: &mlua::Function| tracking(lua, f.clone(), Rc::clone(&log));
        let result = lua
            .load(format!("{PRELUDE}\n{body}"))
            .call::<Value>((
                track(&fns[0]),
                fns[1].clone(),
                track(&fns[2]),
                track(&fns[3]),
            ))
            .map(|v| dump(&v));
        let log = log.borrow().clone();
        (result, log)
    }

    fn agree_with_lua_version(scenarios: &[&str], error_scenarios: &[&str]) {
        let (lua, old) = lua_with_old_appearance();
        let old = old_fns(&old);
        let new = rust_fns(&lua);
        let mut failures = Vec::new();
        for body in scenarios {
            let (want, want_log) = run(&lua, body, &old);
            let want = want.unwrap_or_else(|e| panic!("{body}\n{e}"));
            let (got, got_log) = run(&lua, body, &new);
            match got {
                Ok(got) if got == want && got_log == want_log => {}
                Ok(got) => failures.push(format!(
                    "{body}\n  want {want}\n  got  {got}\n  want log {want_log:?}\n  got log  {got_log:?}"
                )),
                Err(e) => failures.push(format!("{body}\n  error {e}")),
            }
        }
        for body in error_scenarios {
            let (want, _) = run(&lua, body, &old);
            assert!(want.is_err(), "Lua version accepted: {body}");
            let (got, _) = run(&lua, body, &new);
            if got.is_ok() {
                failures.push(format!("{body}\n  no error"));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn observe_agrees_with_lua_version() {
        agree_with_lua_version(SCENARIOS, ERROR_SCENARIOS);
    }

    #[test]
    fn restore_and_write_all_agree_with_lua_version() {
        agree_with_lua_version(RESTORE_SCENARIOS, RESTORE_ERROR_SCENARIOS);
    }

    #[test]
    fn spot_key_two_pow_33_is_one_number_key() {
        let lua = Lua::new();
        let state = new_state(&lua).unwrap();
        let spot: Value = lua.load("return 2^33").eval().unwrap();
        #[cfg(target_pointer_width = "32")]
        assert!(matches!(spot, Value::Number(_)), "{spot:?}");
        #[cfg(target_pointer_width = "64")]
        assert!(matches!(spot, Value::Integer(_)), "{spot:?}");
        observe(&lua, &state, true, &Value::Nil, &spot, br"\s[1]").unwrap();
        observe(
            &lua,
            &state,
            true,
            &Value::Nil,
            &Value::Number(2f64.powi(33)),
            br"\s[2]",
        )
        .unwrap();
        let n: i64 = lua
            .load("local n = 0 for _ in pairs((...).spots) do n = n + 1 end return n")
            .call(&state)
            .unwrap();
        assert_eq!(n, 1);
        let surface: String = lua
            .load("return (...).spots[2^33].surface")
            .call(&state)
            .unwrap();
        assert_eq!(surface, "2");
    }

    fn actor_d(lua: &Lua) -> ActorLook {
        ActorLook {
            name: Value::String(lua.create_string("D").unwrap()),
            surface: Value::Integer(0),
            dressup: lua
                .load(r#"return { ["帽子"] = { ["リボン"] = 1, ["麦わら"] = 0 }, ["服"] = { ["上着"] = 0 } }"#)
                .eval()
                .unwrap(),
        }
    }

    fn text(bytes: mlua::Result<Vec<u8>>) -> String {
        String::from_utf8(bytes.unwrap()).unwrap()
    }

    #[test]
    fn restore_skips_continuing_actor_and_yields_to_leading_tags() {
        let lua = Lua::new();
        let d = actor_d(&lua);
        let tokens = |code: &str| -> Table { lua.load(code).eval().unwrap() };
        let spot = Value::Integer(0);
        let state = new_state(&lua).unwrap();
        let all = r"\s[0]\![bind-noevent,帽子,リボン,1]\![bind-noevent,帽子,麦わら,0]\![bind-noevent,服,上着,0]";
        assert_eq!(
            text(restore(&lua, &state, &d, &spot, &tokens("return {}"))),
            all
        );
        assert_eq!(
            text(restore(&lua, &state, &d, &spot, &tokens("return {}"))),
            ""
        );

        let state = new_state(&lua).unwrap();
        let leading =
            tokens(r#"return { { type = "talk", text = "\\![bind,帽子,リボン,0]\\s[3]あ" } }"#);
        assert_eq!(
            text(restore(&lua, &state, &d, &spot, &leading)),
            r"\![bind-noevent,帽子,麦わら,0]\![bind-noevent,服,上着,0]"
        );
    }

    #[test]
    fn write_all_leaves_state_unchanged() {
        let lua = Lua::new();
        let state: Table = lua
            .load(
                r#"local new, observe, restore = ...
                local s = new()
                local D = { ["帽子"] = { ["リボン"] = 1 } }
                restore(s, "D", 0, D, 0, {})
                observe(s, true, "D", 0, "\\s[3]\\![bind,帽子,花,1]\\![bind,腕,,0]")
                observe(s, true, "E", 1, "\\![bind,帽子,麦わら,1]")
                s.spots[0].binds["服"] = { [""] = 0, ["上着"] = 1, ["靴"] = false }
                return s"#,
            )
            .call((
                lua.create_function(|lua, ()| new_state(lua)).unwrap(),
                lua_observe_fn(&lua),
                lua.create_function(lua_restore).unwrap(),
            ))
            .unwrap();
        let d = actor_d(&lua);
        let looks: Vec<Value> = lua
            .load(
                r#"return nil, false, {}, { surface = "9", binds = { ["帽子"] = { [""] = 0 } }, order = { ["帽子"] = {} } },
                    { binds = { ["服"] = false, ["腕"] = { ["時計"] = 1 } }, order = { ["腕"] = { "時計" } } }"#,
            )
            .eval::<mlua::MultiValue>()
            .unwrap()
            .into_vec();
        let state_value = Value::Table(state.clone());
        let mut before = BTreeMap::new();
        tables_by_path(&state_value, String::new(), &mut before);
        let dumped = dump(&state_value);
        for look in &looks {
            for spot in [0, 1, 2] {
                write_all(&lua, &state, &d, &Value::Integer(spot), look).unwrap();
            }
        }
        let mut after = BTreeMap::new();
        tables_by_path(&state_value, String::new(), &mut after);
        assert_eq!(dump(&state_value), dumped);
        assert_eq!(after, before);
    }

    #[test]
    fn write_all_writes_pinned_looks() {
        let lua = Lua::new();
        let state: Table = lua
            .load(
                r#"return { actors = {}, owners = {}, last_spots = {},
                    spots = { [0] = { surface = "\255", binds = { ["帽子"] = { ["リボン"] = 0, ["\255"] = 1 } } } } }"#,
            )
            .eval()
            .unwrap();
        let a = ActorLook {
            name: Value::Nil,
            surface: Value::Integer(0),
            dressup: lua
                .load(r#"return { ["帽子"] = { ["リボン"] = 0 } }"#)
                .eval()
                .unwrap(),
        };
        let look: Table = lua
            .load(r#"return { surface = "\255", binds = { ["帽子"] = { ["\255"] = 1 } }, order = { ["帽子"] = { "\255" } } }"#)
            .eval()
            .unwrap();
        let want = [
            &br"\s["[..],
            b"\xff",
            r"]\![bind-noevent,帽子,リボン,0]\![bind-noevent,帽子,".as_bytes(),
            b"\xff",
            b",1]",
        ]
        .concat();
        let spot = Value::Integer(0);
        assert_eq!(
            write_all(&lua, &state, &a, &spot, &Value::Table(look)).unwrap(),
            want
        );

        let d = ActorLook {
            name: Value::Nil,
            surface: Value::Integer(0),
            dressup: lua
                .load(r#"return { ["帽子"] = { ["リボン"] = 1 }, ["服"] = { ["上着"] = 0 } }"#)
                .eval()
                .unwrap(),
        };
        let s = |x: &str| Value::String(lua.create_string(x).unwrap());
        let read_back = |order: Table| -> Table {
            let hat = lua.create_table().unwrap();
            hat.raw_set(s("リボン"), Value::Integer(1)).unwrap();
            hat.raw_set(s("麦わら"), Value::Integer(0)).unwrap();
            let binds = lua.create_table().unwrap();
            binds.raw_set(s("帽子"), hat).unwrap();
            binds.raw_set(s("服"), false).unwrap();
            let look = lua.create_table().unwrap();
            look.raw_set("surface", s("5")).unwrap();
            look.raw_set("binds", binds).unwrap();
            look.raw_set("order", order).unwrap();
            look
        };
        let empty = new_state(&lua).unwrap();
        let no_order = read_back(lua.create_table().unwrap());
        assert_eq!(
            text(write_all(&lua, &empty, &d, &spot, &Value::Table(no_order))),
            r"\s[5]"
        );
        let order = lua.create_table().unwrap();
        order
            .raw_set(
                s("帽子"),
                lua.create_sequence_from([s("リボン"), s("麦わら")])
                    .unwrap(),
            )
            .unwrap();
        assert_eq!(
            text(write_all(
                &lua,
                &empty,
                &d,
                &spot,
                &Value::Table(read_back(order))
            )),
            r"\s[5]\![bind-noevent,帽子,リボン,1]\![bind-noevent,帽子,麦わら,0]"
        );
    }

    #[test]
    fn restore_and_write_all_read_spot_two_pow_33_as_one_key() {
        let lua = Lua::new();
        let state = new_state(&lua).unwrap();
        let spot: Value = lua.load("return 2^33").eval().unwrap();
        #[cfg(target_pointer_width = "32")]
        assert!(matches!(spot, Value::Number(_)), "{spot:?}");
        #[cfg(target_pointer_width = "64")]
        assert!(matches!(spot, Value::Integer(_)), "{spot:?}");
        let float = Value::Number(2f64.powi(33));
        let d = actor_d(&lua);
        let none = lua.create_table().unwrap();
        assert_ne!(text(restore(&lua, &state, &d, &spot, &none)), "");
        assert_eq!(text(restore(&lua, &state, &d, &float, &none)), "");
        observe(&lua, &state, true, &d.name, &spot, br"\![bind,c,p,1]").unwrap();
        let bare = ActorLook {
            name: Value::Nil,
            surface: Value::Nil,
            dressup: Value::Nil,
        };
        assert!(
            text(write_all(&lua, &state, &bare, &float, &Value::Nil))
                .contains(r"\![bind-noevent,c,p,0]")
        );
        let keys: String = lua
            .load(
                r#"local s, out = ..., {}
                for i, k in ipairs({ "actors", "spots", "owners", "last_spots" }) do
                    out[i] = 0
                    for _ in pairs(s[k]) do
                        out[i] = out[i] + 1
                    end
                end
                return table.concat(out, ",")"#,
            )
            .call(&state)
            .unwrap();
        assert_eq!(keys, "1,1,1,1");
    }

    #[test]
    fn restore_and_write_all_read_tables_raw() {
        let lua = Lua::new();
        let count: i64 = lua
            .load(
                r#"local new, observe, restore, write_all = ...
                local s = new()
                observe(s, true, "D", 0, "\\s[3]\\![bind,帽子,花,1]")
                local n = 0
                local mt = { __index = function() n = n + 1 end }
                local function watch(t)
                    setmetatable(t, mt)
                    for _, v in pairs(t) do
                        if type(v) == "table" then
                            watch(v)
                        end
                    end
                    return t
                end
                watch(s)
                local tokens = watch({ { type = "talk" }, { type = "surface" }, { type = "sakura_script", text = "\\![bind,c,p,1]" } })
                local dressup = watch({ ["帽子"] = { ["リボン"] = 1 }, c = { q = 1 } })
                local look = watch({ binds = { c = { p = 1 } }, order = { c = { "p" } } })
                restore(s, "D", nil, dressup, 0, tokens)
                restore(s, "E", 1, dressup, 0, tokens)
                restore(s, "F", nil, dressup, 2, tokens)
                write_all(s, nil, dressup, 0, look)
                write_all(s, 1, dressup, 3, look)
                write_all(s, nil, dressup, 0, nil)
                local before = n
                local _ = s.missing
                assert(n == before + 1, "the counter works")
                return before"#,
            )
            .call((
                lua.create_function(|lua, ()| new_state(lua)).unwrap(),
                lua_observe_fn(&lua),
                lua.create_function(lua_restore).unwrap(),
                lua.create_function(lua_write_all).unwrap(),
            ))
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn lua_restore_rejects_string_state() {
        let lua = Lua::new();
        let f = lua.create_function(lua_restore).unwrap();
        let tokens = lua.create_table().unwrap();
        assert!(
            f.call::<LuaString>(("state", "D", 0, Value::Nil, 0, &tokens))
                .is_err()
        );
        let state = new_state(&lua).unwrap();
        f.call::<LuaString>((&state, "D", 0, Value::Nil, 0, &tokens))
            .unwrap();
    }
}
