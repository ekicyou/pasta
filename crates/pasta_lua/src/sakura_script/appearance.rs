//! 見た目の記録の表（サーフェス・着せ替え）を出力した文字列から更新する。

use super::tag::{TagUnit, concat_piece, next_named_tag, tag_at, type_error};
use mlua::{IntoLua, Lua, LuaString, Table, Value};
use std::ffi::c_void;
use std::rc::Rc;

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

enum Leading {
    Surface,
    Bind(Vec<u8>),
}

/// アクターの既知の着せ替え（記録の `actors[name]` か控え）。Lua の `ac` にあたる。
enum Ac<'t> {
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
    fn rec(&mut self, k: &LookKeys, cat: &Key) -> mlua::Result<Rec<'_>> {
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
enum Rec<'t> {
    Falsy(Value),
    Tab(&'t mut Tab),
}

impl Rec<'_> {
    /// `(rec or {})[part]`
    fn get(&mut self, part: &Key) -> mlua::Result<Value> {
        match self {
            Rec::Falsy(_) => Ok(Value::Nil),
            Rec::Tab(t) => Ok(t.get(part)?.plain()),
        }
    }

    fn is_false(&self) -> bool {
        matches!(self, Rec::Falsy(Value::Boolean(false)))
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

fn dressup_categories(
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
fn known_dressup(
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
fn dressup_differs(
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
fn spot_parts(spot_cat: &mut Tab, empty: &Key) -> mlua::Result<Vec<(Key, Value)>> {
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
fn stripped_differs(rec: &mut Rec, others: &[(Key, Value)], empty: &Key) -> mlua::Result<bool> {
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
fn worn_only_now(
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

/// アクターが替わったときの復旧のタグ列を返し、スポットの記録を更新する。
pub(crate) fn restore(
    lua: &Lua,
    state: &Table,
    actor: &ActorLook,
    spot: &Value,
    tokens: &Table,
) -> mlua::Result<Vec<u8>> {
    let mut m = LookMirror::open(state, &look_keys(lua)?);
    let r = m.restore(lua, actor, spot, tokens);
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

/// Lua の表が鍵を見分ける規則での、値の同一性
#[derive(Clone, Copy, PartialEq)]
enum KeyId {
    Nil,
    Bool(bool),
    Num(f64),
    Light(*mut c_void),
    /// LuaJIT は文字列をすべて 1 つにまとめるので、同じバイト列は同じ番地になる
    Ptr(*const c_void),
}

impl KeyId {
    fn of(v: &Value) -> Self {
        match v {
            Value::Nil => KeyId::Nil,
            Value::Boolean(b) => KeyId::Bool(*b),
            Value::Integer(i) => KeyId::Num(*i as f64),
            Value::Number(n) => KeyId::Num(*n),
            Value::LightUserData(p) => KeyId::Light(p.0),
            v => KeyId::Ptr(v.to_pointer()),
        }
    }
}

/// 表の鍵にする Lua の値（同一性を先に求めて持つ）
#[derive(Clone)]
pub(crate) struct Key {
    v: Value,
    id: KeyId,
}

impl Key {
    pub(crate) fn new(v: Value) -> Self {
        let id = KeyId::of(&v);
        Key { v, id }
    }

    /// 並びの番号（1 始まり）の鍵
    pub(crate) fn int(i: usize) -> Self {
        Key {
            v: Value::Integer(i as mlua::Integer),
            id: KeyId::Num(i as f64),
        }
    }

    pub(crate) fn value(&self) -> &Value {
        &self.v
    }

    /// Lua の表で同じ欄を指す鍵か
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn same(&self, other: &Key) -> bool {
        self.id == other.id
    }

    /// 表へ書けない鍵（nil・NaN）なら Lua と同じくエラーにする。
    pub(crate) fn check(&self) -> mlua::Result<()> {
        match self.id {
            KeyId::Nil => Err(mlua::Error::RuntimeError("table index is nil".into())),
            KeyId::Num(n) if n.is_nan() => {
                Err(mlua::Error::RuntimeError("table index is NaN".into()))
            }
            _ => Ok(()),
        }
    }
}

/// 見た目の記録の表でよく引く鍵（Lua の文字列として 1 回だけ作る）
pub(crate) struct LookKeys {
    pub actors: Key,
    pub spots: Key,
    pub owners: Key,
    pub last_spots: Key,
    pub detached: Key,
    pub surface: Key,
    pub binds: Key,
    pub order: Key,
    pub empty: Key,
}

impl LookKeys {
    fn new(lua: &Lua) -> mlua::Result<Self> {
        let key = |s: &str| lua.create_string(s).map(|s| Key::new(Value::String(s)));
        Ok(LookKeys {
            actors: key("actors")?,
            spots: key("spots")?,
            owners: key("owners")?,
            last_spots: key("last_spots")?,
            detached: key("detached")?,
            surface: key("surface")?,
            binds: key("binds")?,
            order: key("order")?,
            empty: key("")?,
        })
    }
}

/// この Lua の作り置きの鍵を返す（無ければ作って持たせる）。
pub(crate) fn look_keys(lua: &Lua) -> mlua::Result<Rc<LookKeys>> {
    if let Some(keys) = lua.app_data_ref::<Rc<LookKeys>>() {
        return Ok(Rc::clone(&keys));
    }
    let keys = Rc::new(LookKeys::new(lua)?);
    lua.set_app_data(Rc::clone(&keys));
    Ok(keys)
}

/// 写しの欄の値（表でない値か、中まで読んだ表）
pub(crate) enum Node {
    Value(Value),
    Tab(Tab),
}

impl Node {
    pub(crate) fn truthy(&self) -> bool {
        match self {
            Node::Value(v) => truthy(v),
            Node::Tab(_) => true,
        }
    }

    /// 中まで読んでいない値。中まで読んだ表なら None。
    #[cfg(test)]
    pub(crate) fn value(&self) -> Option<&Value> {
        match self {
            Node::Value(v) => Some(v),
            Node::Tab(_) => None,
        }
    }

    /// 欄の Lua の値。パーツの欄は開かないので、ここへ来る中まで読んだ表には元の表がある。
    fn plain(&self) -> Value {
        match self {
            Node::Value(v) => v.clone(),
            Node::Tab(t) => t.orig.clone().map_or(Value::Nil, Value::Table),
        }
    }
}

struct Item {
    key: Key,
    node: Node,
    changed: bool,
}

/// Lua の表 1 つの写し。触った欄だけを読み、変えた欄だけを書き戻す。
pub(crate) struct Tab {
    /// None は作り直した表（書き戻しで新しい表になる）
    orig: Option<Table>,
    /// 元の表の鍵をすべて `items` に読んだ
    full: bool,
    len: Option<usize>,
    items: Vec<Item>,
}

impl Tab {
    /// 作り直した空の表
    pub(crate) fn new() -> Self {
        Tab {
            orig: None,
            full: true,
            len: None,
            items: Vec::new(),
        }
    }

    fn of(t: Table) -> Self {
        Tab {
            orig: Some(t),
            full: false,
            len: None,
            items: Vec::new(),
        }
    }

    fn find(&self, k: &Key) -> Option<usize> {
        self.items.iter().position(|it| it.key.id == k.id)
    }

    fn slot(&mut self, k: &Key) -> mlua::Result<usize> {
        if let Some(i) = self.find(k) {
            return Ok(i);
        }
        let v = match &self.orig {
            Some(t) if !self.full => t.raw_get(&k.v)?,
            _ => Value::Nil,
        };
        Ok(self.push(k, Node::Value(v), false))
    }

    fn push(&mut self, k: &Key, node: Node, changed: bool) -> usize {
        self.items.push(Item {
            key: k.clone(),
            node,
            changed,
        });
        self.items.len() - 1
    }

    fn store(&mut self, k: &Key, node: Node) -> mlua::Result<usize> {
        k.check()?;
        Ok(match self.find(k) {
            Some(i) => {
                self.items[i].node = node;
                self.items[i].changed = true;
                i
            }
            None => self.push(k, node, true),
        })
    }

    /// `t[k]`
    pub(crate) fn get(&mut self, k: &Key) -> mlua::Result<&Node> {
        let i = self.slot(k)?;
        Ok(&self.items[i].node)
    }

    /// `t[k]` の表の写し。偽なら None、表でも偽でもなければエラー。
    pub(crate) fn child(&mut self, k: &Key) -> mlua::Result<Option<&mut Tab>> {
        let i = self.slot(k)?;
        let node = &mut self.items[i].node;
        if let Node::Value(v) = node {
            match std::mem::replace(v, Value::Nil) {
                Value::Table(t) => *node = Node::Tab(Tab::of(t)),
                other => {
                    let falsy = !truthy(&other);
                    *v = other;
                    return if falsy {
                        Ok(None)
                    } else {
                        Err(type_error("index", v))
                    };
                }
            }
        }
        match node {
            Node::Tab(t) => Ok(Some(t)),
            Node::Value(_) => unreachable!(),
        }
    }

    /// `t[k]` の表の写し。表でなければエラー。
    pub(crate) fn table(&mut self, k: &Key) -> mlua::Result<&mut Tab> {
        let i = self.slot(k)?;
        if let Node::Value(v @ (Value::Nil | Value::Boolean(false))) = &self.items[i].node {
            return Err(type_error("index", v));
        }
        Ok(self.child(k)?.expect("truthy"))
    }

    /// `t[k] = v`。読んである値と同じなら書き戻さない。
    pub(crate) fn set(&mut self, k: &Key, v: Value) -> mlua::Result<()> {
        k.check()?;
        if let Some(i) = self.find(k)
            && let Node::Value(old) = &self.items[i].node
            && KeyId::of(old) == KeyId::of(&v)
        {
            return Ok(());
        }
        self.store(k, Node::Value(v)).map(drop)
    }

    /// `t[k] = tab`。`Tab::new()` を渡すと、書き戻しでその欄が新しい表になる。
    pub(crate) fn put(&mut self, k: &Key, tab: Tab) -> mlua::Result<&mut Tab> {
        let i = self.store(k, Node::Tab(tab))?;
        match &mut self.items[i].node {
            Node::Tab(t) => Ok(t),
            Node::Value(_) => unreachable!(),
        }
    }

    /// `pairs(t)`。変えた欄は変えた後の値で、順は決まっていない。
    pub(crate) fn pairs(&mut self) -> mlua::Result<impl Iterator<Item = (&Value, &Node)>> {
        if !self.full {
            let Tab { orig, items, .. } = self;
            if let Some(t) = orig {
                t.for_each(|k: Value, v: Value| {
                    let key = Key::new(k);
                    if !items.iter().any(|it| it.key.id == key.id) {
                        items.push(Item {
                            key,
                            node: Node::Value(v),
                            changed: false,
                        });
                    }
                    Ok(())
                })?;
            }
            self.full = true;
        }
        Ok(self
            .items
            .iter()
            .filter(|it| !matches!(it.node, Node::Value(Value::Nil)))
            .map(|it| (&it.key.v, &it.node)))
    }

    /// `#t`
    pub(crate) fn seq_len(&mut self) -> usize {
        let orig = &self.orig;
        *self
            .len
            .get_or_insert_with(|| orig.as_ref().map_or(0, Table::raw_len))
    }

    /// `table.remove(t, i)`
    pub(crate) fn seq_remove(&mut self, i: usize) -> mlua::Result<()> {
        let n = self.seq_len();
        if i == 0 || i > n {
            return Ok(());
        }
        let mut at = self.slot(&Key::int(i))?;
        for j in i + 1..=n {
            let next = self.slot(&Key::int(j))?;
            let moved = std::mem::replace(&mut self.items[next].node, Node::Value(Value::Nil));
            self.items[at].node = moved;
            self.items[at].changed = true;
            at = next;
        }
        self.items[at].node = Node::Value(Value::Nil);
        self.items[at].changed = true;
        self.len = Some(n - 1);
        Ok(())
    }

    /// `t[#t + 1] = v`
    pub(crate) fn seq_push(&mut self, v: Value) -> mlua::Result<()> {
        let n = self.seq_len() + 1;
        self.store(&Key::int(n), Node::Value(v))?;
        self.len = Some(n);
        Ok(())
    }

    /// `t[k] or {}` を `t[k]` に入れた表
    fn or_new(&mut self, k: &Key) -> mlua::Result<&mut Tab> {
        if self.child(k)?.is_none() {
            self.put(k, Tab::new())?;
        }
        self.table(k)
    }

    /// `entry(t, k)`
    fn entry(&mut self, k: &Key, binds: &Key) -> mlua::Result<&mut Tab> {
        if self.child(k)?.is_none() {
            self.put(k, Tab::new())?.put(binds, Tab::new())?;
        }
        self.table(k)
    }

    /// `spot_effective(t, part)`（t はこの表）
    fn spot_effective(&mut self, part: &Key, empty: &Key) -> mlua::Result<Value> {
        Ok(match self.get(part)?.plain() {
            Value::Nil => self.get(empty)?.plain(),
            Value::Boolean(false) => Value::Nil,
            v => v,
        })
    }

    /// `spot_after_wear(t)`（t はこの表）
    fn spot_after_wear(&mut self, empty: &Key) -> mlua::Result<Tab> {
        let mut out = Tab::new();
        let whole = self.get(empty)?.plain();
        if !whole.is_nil() {
            let worn: Vec<Key> = self
                .pairs()?
                .filter(|(q, n)| !is_empty_string(q) && n.plain() != Value::Integer(0))
                .map(|(q, _)| Key::new(q.clone()))
                .collect();
            for q in &worn {
                out.set(q, Value::Boolean(false))?;
            }
        }
        out.set(empty, whole)?;
        Ok(out)
    }

    fn flush(&mut self, lua: &Lua) -> mlua::Result<()> {
        let fresh = self.orig.is_none();
        let table = match &self.orig {
            Some(t) => t,
            None => self.orig.insert(lua.create_table()?),
        };
        for it in &mut self.items {
            if let Node::Tab(child) = &mut it.node {
                child.flush(lua)?;
            }
            if !(it.changed || fresh) {
                continue;
            }
            it.changed = false;
            match &it.node {
                Node::Value(Value::Nil) if fresh => {}
                Node::Value(v) => table.raw_set(&it.key.v, v)?,
                Node::Tab(child) => table.raw_set(&it.key.v, child.orig.as_ref())?,
            }
        }
        Ok(())
    }
}

/// 記録の表の写し。1 回の組み立て（殻は 1 回の呼び出し）の間だけ持つ。
pub(crate) struct LookMirror {
    keys: Rc<LookKeys>,
    root: Tab,
}

impl LookMirror {
    /// 記録の表を開く。中は触った時に読む。
    pub(crate) fn open(state: &Table, keys: &Rc<LookKeys>) -> Self {
        LookMirror {
            keys: Rc::clone(keys),
            root: Tab::of(state.clone()),
        }
    }

    /// 変えた欄だけを記録の表へ書き戻す。作り直した表だけが新しい表になる。
    pub(crate) fn flush(&mut self, lua: &Lua) -> mlua::Result<()> {
        self.root.flush(lua)
    }

    fn spot_entry(&mut self, spot: &Key) -> mlua::Result<&mut Tab> {
        let LookMirror { keys, root } = self;
        root.table(&keys.spots)?.entry(spot, &keys.binds)
    }

    fn actor_entry(&mut self, name: &Key) -> mlua::Result<&mut Tab> {
        let LookMirror { keys, root } = self;
        root.table(&keys.actors)?.entry(name, &keys.binds)
    }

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
        tokens: &Table,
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
        let leading = leading_tags(lua, tokens)?;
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
    fn observe_units_records_like_observe_text() {
        let lua = Lua::new();
        let keys = look_keys(&lua).unwrap();
        let start = r#"return { actors = { A = { binds = { c = { p = 1 } }, order = { c = { "p" } } } }, owners = {}, last_spots = {},
            spots = { [0] = { surface = "1", binds = { c = { [""] = 0, q = 1 } } } } }"#;
        let texts: [&[u8]; 8] = [
            br"\s[5]\\s[6]\_w[100]\s3",
            br"\![bind,c,p]\![bind,c,q,1]\![bind,d,,0]",
            br"\_?\s[1]\_?\![bind,c,,1]\![bind,c,r]",
            br#"\![bind,"c",p,1]\s[2]"#,
            br"\s[1]\1\s[2]",
            br"\![raise,OnX,\s[0]]\%s[7]\",
            br"\![bind,c,p,0]\![bind,c,p,1]",
            br"no tags",
        ];
        let a = Value::String(lua.create_string("A").unwrap());
        for text in texts {
            for (has_actor, name, spot) in [
                (true, a.clone(), Value::Integer(0)),
                (true, Value::Nil, Value::Integer(1)),
                (true, a.clone(), Value::Nil),
                (false, Value::Nil, Value::Nil),
            ] {
                let by_text: Table = lua.load(start).eval().unwrap();
                let by_units: Table = lua.load(start).eval().unwrap();
                let mut m = LookMirror::open(&by_text, &keys);
                m.observe_text(&lua, has_actor, &name, &spot, text).unwrap();
                m.flush(&lua).unwrap();
                let mut units = Vec::new();
                let mut pos = 0;
                while let Some(off) = text[pos..].iter().position(|&b| b == b'\\') {
                    let u = tag_at(text, pos + off);
                    pos = u.next;
                    units.push(u);
                }
                let mut m = LookMirror::open(&by_units, &keys);
                m.observe_units(&lua, has_actor, &name, &spot, units)
                    .unwrap();
                m.flush(&lua).unwrap();
                assert_eq!(
                    dump(&Value::Table(by_units)),
                    dump(&Value::Table(by_text)),
                    "{} {has_actor} {name:?} {spot:?}",
                    text.escape_ascii()
                );
            }
        }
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

#[cfg(test)]
mod mirror_tests {
    use super::*;

    fn setup(src: &str) -> (Lua, Table, LookMirror) {
        let lua = Lua::new();
        let state: Table = lua.load(src).eval().unwrap();
        let mirror = LookMirror::open(&state, &look_keys(&lua).unwrap());
        (lua, state, mirror)
    }

    fn key(lua: &Lua, s: &str) -> Key {
        Key::new(Value::String(lua.create_string(s).unwrap()))
    }

    fn num(n: mlua::Integer) -> Key {
        Key::new(Value::Integer(n))
    }

    fn string(lua: &Lua, s: &str) -> Value {
        Value::String(lua.create_string(s).unwrap())
    }

    fn check(lua: &Lua, state: &Table, asserts: &str) {
        lua.load(format!("local s = ...\n{asserts}"))
            .call::<()>(state)
            .unwrap();
    }

    fn ptr(lua: &Lua, state: &Table, path: &str) -> usize {
        let t: Table = lua.load(format!("return (...){path}")).call(state).unwrap();
        t.to_pointer() as usize
    }

    #[test]
    fn look_keys_are_made_once_per_lua() {
        let lua = Lua::new();
        let internal = lua.create_table().unwrap();
        register_internal(&lua, &internal).unwrap();
        let made: Rc<LookKeys> = Rc::clone(&lua.app_data_ref::<Rc<LookKeys>>().unwrap());
        assert!(Rc::ptr_eq(&made, &look_keys(&lua).unwrap()));
    }

    #[test]
    fn flush_does_not_write_fields_it_only_read() {
        let (lua, state, mut m) = setup(
            r#"return {
                actors = { A = { surface = "1", binds = {} } },
                spots = { [1] = { surface = "1", binds = {} } },
                owners = {}, last_spots = {},
            }"#,
        );
        let k = Rc::clone(&m.keys);
        let a = m
            .root
            .table(&k.actors)
            .unwrap()
            .table(&key(&lua, "A"))
            .unwrap();
        assert_eq!(a.get(&k.surface).unwrap().value(), Some(&string(&lua, "1")));
        assert!(a.child(&k.binds).unwrap().is_some());
        let owners = m.root.table(&k.owners).unwrap();
        assert_eq!(owners.get(&num(0)).unwrap().value(), Some(&Value::Nil));
        let sp = m.root.table(&k.spots).unwrap().table(&num(1)).unwrap();
        sp.set(&k.surface, string(&lua, "5")).unwrap();

        check(
            &lua,
            &state,
            r#"s.actors.A.surface = "9"; s.actors.A.binds = nil; s.owners[0] = "X""#,
        );
        m.flush(&lua).unwrap();
        check(
            &lua,
            &state,
            r#"assert(s.actors.A.surface == "9" and s.actors.A.binds == nil)
               assert(s.owners[0] == "X")
               assert(s.spots[1].surface == "5")"#,
        );
    }

    #[test]
    fn only_recreated_tables_become_new_tables() {
        let (lua, state, mut m) = setup(
            r#"return {
                actors = { A = { binds = { c = { p = 1 } } } },
                spots = { [1] = { surface = "1", binds = { c = { p = 1 } } } },
                owners = {}, last_spots = {},
            }"#,
        );
        let paths = [
            ".actors",
            ".actors.A",
            ".actors.A.binds",
            ".actors.A.binds.c",
            ".spots",
            ".spots[1]",
            ".spots[1].binds",
            ".owners",
            ".last_spots",
        ];
        let before = paths.map(|p| ptr(&lua, &state, p));
        let k = Rc::clone(&m.keys);
        let (c, p, q) = (key(&lua, "c"), key(&lua, "p"), key(&lua, "q"));

        let sp = m.root.table(&k.spots).unwrap().table(&num(1)).unwrap();
        sp.put(&k.binds, Tab::new()).unwrap();
        let ac = m
            .root
            .table(&k.actors)
            .unwrap()
            .table(&key(&lua, "A"))
            .unwrap();
        ac.put(&k.order, Tab::new())
            .unwrap()
            .put(&c, Tab::new())
            .unwrap()
            .seq_push(p.value().clone())
            .unwrap();
        let cat = ac.table(&k.binds).unwrap().table(&c).unwrap();
        cat.set(&q, Value::Integer(0)).unwrap();
        m.flush(&lua).unwrap();

        let after = paths.map(|p| ptr(&lua, &state, p));
        for (i, path) in paths.iter().enumerate() {
            assert_eq!(before[i] == after[i], *path != ".spots[1].binds", "{path}");
        }
        check(
            &lua,
            &state,
            r#"assert(next(s.spots[1].binds) == nil and s.spots[1].surface == "1")
               assert(s.actors.A.binds.c.p == 1 and s.actors.A.binds.c.q == 0)
               assert(#s.actors.A.order.c == 1 and s.actors.A.order.c[1] == "p")"#,
        );

        let order = ptr(&lua, &state, ".actors.A.order");
        m.flush(&lua).unwrap();
        assert_eq!(order, ptr(&lua, &state, ".actors.A.order"));
        assert_eq!(after[6], ptr(&lua, &state, ".spots[1].binds"));

        m.root.put(&k.spots, Tab::new()).unwrap();
        m.root.set(&k.detached, Value::Boolean(true)).unwrap();
        m.flush(&lua).unwrap();
        assert_ne!(after[4], ptr(&lua, &state, ".spots"));
        assert_eq!(after[0], ptr(&lua, &state, ".actors"));
        check(
            &lua,
            &state,
            "assert(next(s.spots) == nil and s.detached == true)",
        );
    }

    #[test]
    fn keys_added_by_the_author_survive() {
        let (lua, state, mut m) = setup(
            r#"return {
                actors = {}, owners = {}, last_spots = {}, custom = { 1, 2 },
                spots = { [1] = { surface = "1", memo = "x",
                                  binds = { c = { p = 1, memo = "m" }, note = "n" } } },
            }"#,
        );
        let k = Rc::clone(&m.keys);
        let sp = m.root.table(&k.spots).unwrap().table(&num(1)).unwrap();
        sp.set(&k.surface, string(&lua, "2")).unwrap();
        let cat = sp.table(&k.binds).unwrap().table(&key(&lua, "c")).unwrap();
        cat.set(&key(&lua, "p"), Value::Integer(0)).unwrap();
        let n = cat.pairs().unwrap().count();
        assert_eq!(n, 2);
        m.flush(&lua).unwrap();
        check(
            &lua,
            &state,
            r#"local sp = s.spots[1]
               assert(sp.surface == "2" and sp.memo == "x")
               assert(sp.binds.note == "n" and sp.binds.c.memo == "m" and sp.binds.c.p == 0)
               assert(#s.custom == 2 and s.detached == nil)"#,
        );
    }

    #[test]
    fn false_and_absent_and_key_types_round_trip() {
        let (lua, state, mut m) = setup(
            r#"return {
                actors = { A = false, B = { binds = { c = false, d = { p = false, q = 0 } } } },
                spots = { [2] = { binds = {} }, ["2"] = { binds = {}, surface = "str" } },
                owners = {}, last_spots = {},
            }"#,
        );
        let k = Rc::clone(&m.keys);
        let (c, d, e, p, q) = (
            key(&lua, "c"),
            key(&lua, "d"),
            key(&lua, "e"),
            key(&lua, "p"),
            key(&lua, "q"),
        );
        let actors = m.root.table(&k.actors).unwrap();
        assert_eq!(
            actors.get(&key(&lua, "A")).unwrap().value(),
            Some(&Value::Boolean(false))
        );
        assert_eq!(
            actors.get(&key(&lua, "Z")).unwrap().value(),
            Some(&Value::Nil)
        );
        assert!(actors.child(&key(&lua, "A")).unwrap().is_none());
        assert!(actors.child(&key(&lua, "Z")).unwrap().is_none());

        let binds = actors
            .table(&key(&lua, "B"))
            .unwrap()
            .table(&k.binds)
            .unwrap();
        assert_eq!(binds.get(&c).unwrap().value(), Some(&Value::Boolean(false)));
        assert!(!binds.get(&c).unwrap().truthy());
        let cat = binds.table(&d).unwrap();
        assert_eq!(cat.get(&p).unwrap().value(), Some(&Value::Boolean(false)));
        assert_eq!(cat.get(&e).unwrap().value(), Some(&Value::Nil));
        cat.set(&p, Value::Nil).unwrap();
        cat.set(&q, Value::Boolean(false)).unwrap();
        binds.set(&c, Value::Nil).unwrap();
        binds.set(&e, Value::Boolean(false)).unwrap();
        assert!(binds.get(&d).unwrap().truthy() && binds.get(&d).unwrap().value().is_none());

        let spots = m.root.table(&k.spots).unwrap();
        spots
            .table(&Key::new(Value::Number(2.0)))
            .unwrap()
            .set(&k.surface, string(&lua, "5"))
            .unwrap();
        spots
            .table(&num(2))
            .unwrap()
            .set(&k.empty, Value::Integer(5))
            .unwrap();
        m.flush(&lua).unwrap();
        check(
            &lua,
            &state,
            r#"local b = s.actors.B.binds
               assert(s.actors.A == false and rawget(s.actors, "Z") == nil)
               assert(rawget(b, "c") == nil and b.e == false)
               assert(rawget(b.d, "p") == nil and b.d.q == false)
               assert(s.spots[2].surface == "5" and s.spots[2][""] == 5)
               assert(s.spots["2"].surface == "str" and s.spots["2"][""] == nil)
               local n = 0
               for _ in pairs(s.spots) do n = n + 1 end
               assert(n == 2)"#,
        );
    }

    #[test]
    fn pairs_sees_the_table_with_the_pending_changes() {
        let (lua, _state, mut m) = setup("return { owners = { a = 1, b = 2, c = false } }");
        let k = Rc::clone(&m.keys);
        let t = m.root.table(&k.owners).unwrap();
        t.set(&key(&lua, "b"), Value::Nil).unwrap();
        t.set(&key(&lua, "d"), Value::Integer(4)).unwrap();
        let mut seen: Vec<String> = t
            .pairs()
            .unwrap()
            .map(|(k, n)| format!("{}={:?}", k.to_string().unwrap(), n.value().unwrap()))
            .collect();
        seen.sort();
        assert_eq!(seen, ["a=Integer(1)", "c=Boolean(false)", "d=Integer(4)"]);
    }

    #[test]
    fn sequence_remove_and_push_keep_the_table() {
        let (lua, state, mut m) = setup(
            r#"return { actors = { A = { binds = {}, order = { c = { "a", "b", "c" } } } } }"#,
        );
        let before = ptr(&lua, &state, ".actors.A.order.c");
        let k = Rc::clone(&m.keys);
        let ac = m
            .root
            .table(&k.actors)
            .unwrap()
            .table(&key(&lua, "A"))
            .unwrap();
        let order = ac.table(&k.order).unwrap().table(&key(&lua, "c")).unwrap();
        assert_eq!(order.seq_len(), 3);
        assert_eq!(
            order.get(&Key::int(2)).unwrap().value(),
            Some(&string(&lua, "b"))
        );
        order.seq_remove(1).unwrap();
        order.seq_push(string(&lua, "a")).unwrap();
        order.seq_remove(3).unwrap();
        assert_eq!(order.seq_len(), 2);
        order.seq_push(string(&lua, "z")).unwrap();
        m.flush(&lua).unwrap();
        assert_eq!(before, ptr(&lua, &state, ".actors.A.order.c"));
        check(
            &lua,
            &state,
            r#"assert(table.concat(s.actors.A.order.c, ",") == "b,c,z")"#,
        );

        let order = m
            .root
            .table(&k.actors)
            .unwrap()
            .table(&key(&lua, "A"))
            .unwrap();
        let order = order
            .table(&k.order)
            .unwrap()
            .table(&key(&lua, "c"))
            .unwrap();
        order.seq_remove(3).unwrap();
        order.seq_remove(1).unwrap();
        m.flush(&lua).unwrap();
        check(
            &lua,
            &state,
            r#"local o = s.actors.A.order.c
               assert(#o == 1 and o[1] == "c" and o[2] == nil and o[3] == nil)"#,
        );
    }

    #[test]
    fn wrong_shapes_fail_like_the_lua_version() {
        let (lua, state, mut m) = setup(r#"return { spots = "x", owners = {} }"#);
        let k = Rc::clone(&m.keys);
        let err = |r: mlua::Result<&mut Tab>| r.err().unwrap().to_string();
        assert!(err(m.root.table(&k.spots)).contains("attempt to index a string value"));
        assert!(err(m.root.table(&k.actors)).contains("attempt to index a nil value"));
        let owners = m.root.table(&k.owners).unwrap();
        let e = owners.set(&Key::new(Value::Nil), string(&lua, "A"));
        assert!(e.unwrap_err().to_string().contains("table index is nil"));
        let e = owners.set(&Key::new(Value::Number(f64::NAN)), Value::Nil);
        assert!(e.unwrap_err().to_string().contains("table index is NaN"));
        m.flush(&lua).unwrap();
        check(&lua, &state, "assert(next(s.owners) == nil)");
    }

    #[test]
    fn set_rejects_a_nil_key_even_with_the_value_already_read() {
        let (_lua, _state, mut m) = setup("return { owners = {} }");
        let k = Rc::clone(&m.keys);
        let owners = m.root.table(&k.owners).unwrap();
        let nil = Key::new(Value::Nil);
        assert_eq!(owners.get(&nil).unwrap().value(), Some(&Value::Nil));
        let e = owners.set(&nil, Value::Nil);
        assert!(e.unwrap_err().to_string().contains("table index is nil"));
    }
}
