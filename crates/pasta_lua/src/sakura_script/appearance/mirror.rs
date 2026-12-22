//! 見た目の記録の表の写し。触った欄だけを読み、変えた欄だけを書き戻す。

use super::super::tag::type_error;
use super::super::value::truthy;
use super::is_empty_string;
use mlua::{Lua, Table, Value};
use std::ffi::c_void;
use std::rc::Rc;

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
    pub(super) fn plain(&self) -> Value {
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

    pub(super) fn of(t: Table) -> Self {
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
    pub(super) fn or_new(&mut self, k: &Key) -> mlua::Result<&mut Tab> {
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
    pub(super) fn spot_effective(&mut self, part: &Key, empty: &Key) -> mlua::Result<Value> {
        Ok(match self.get(part)?.plain() {
            Value::Nil => self.get(empty)?.plain(),
            Value::Boolean(false) => Value::Nil,
            v => v,
        })
    }

    /// `spot_after_wear(t)`（t はこの表）
    pub(super) fn spot_after_wear(&mut self, empty: &Key) -> mlua::Result<Tab> {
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
    pub(super) keys: Rc<LookKeys>,
    pub(super) root: Tab,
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

    pub(super) fn spot_entry(&mut self, spot: &Key) -> mlua::Result<&mut Tab> {
        let LookMirror { keys, root } = self;
        root.table(&keys.spots)?.entry(spot, &keys.binds)
    }

    pub(super) fn actor_entry(&mut self, name: &Key) -> mlua::Result<&mut Tab> {
        let LookMirror { keys, root } = self;
        root.table(&keys.actors)?.entry(name, &keys.binds)
    }
}

#[cfg(test)]
#[path = "mirror_tests.rs"]
mod tests;
