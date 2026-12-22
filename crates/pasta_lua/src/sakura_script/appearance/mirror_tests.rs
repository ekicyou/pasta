use super::super::register_internal;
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
    let (lua, state, mut m) =
        setup(r#"return { actors = { A = { binds = {}, order = { c = { "a", "b", "c" } } } } }"#);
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
