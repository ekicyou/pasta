//! 見た目の記録の表（サーフェス・着せ替え）を出力した文字列から更新する。

use super::tag::{TagUnit, concat_piece, lua_tostring, next_named_tag, tag_at, type_error};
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

pub(crate) enum Leading {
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

#[cfg(test)]
#[path = "appearance_mirror_tests.rs"]
mod mirror_tests;
