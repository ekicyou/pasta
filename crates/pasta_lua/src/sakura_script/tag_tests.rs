use super::*;

type Row = (
    usize,
    Option<&'static [u8]>,
    Option<&'static [u8]>,
    usize,
    Option<&'static [u8]>,
);

/// 入力と、左から読んだときに現れる `\` ごとの (位置, 名前, 引数, 次の位置, 囲みの中身)。
    #[rustfmt::skip]
    const CASES: &[(&[u8], &[Row])] = &[
    (br#"\nHello"#, &[(0, Some(br#"n"#), None, 2, None)]),
    (br#"\w9OK"#, &[(0, Some(br#"w9"#), None, 3, None)]),
    (br#"\w0"#, &[(0, Some(br#"w"#), None, 2, None)]),
    (br#"\s12"#, &[(0, Some(br#"s1"#), None, 3, None)]),
    (br#"\_w[100]"#, &[(0, Some(br#"_w"#), Some(br#"100"#), 8, None)]),
    (br#"\__w[1]"#, &[(0, Some(br#"__w"#), Some(br#"1"#), 7, None)]),
    (br#"\![raise,X,"a]b"]"#, &[(0, Some(br#"!"#), Some(br#"raise,X,"a]b""#), 17, None)]),
    (br#"\q[a\]b,X]"#, &[(0, Some(br#"q"#), Some(br#"a\]b,X"#), 10, None)]),
    (br#"\s[0"#, &[(0, Some(br#"s"#), None, 2, None)]),
    (br#"\\"#, &[(0, None, None, 2, None)]),
    (br#"\%"#, &[(0, None, None, 2, None)]),
    (b"\\\xe3\x81\x82", &[(0, None, None, 1, None)]),
    (b"\xe3\x81\x82\\", &[(3, None, None, 4, None)]),
    (br#"\_?\s[1]\_?"#, &[(0, Some(br#"_?"#), None, 11, Some(br#"\s[1]"#))]),
    (br#"\_?abc"#, &[(0, Some(br#"_?"#), None, 3, None)]),
    (br#"\-"#, &[(0, Some(br#"-"#), None, 2, None)]),
    (br#"\+"#, &[(0, Some(br#"+"#), None, 2, None)]),
    (br#"\*"#, &[(0, Some(br#"*"#), None, 2, None)]),
    (br#"\&[amp]"#, &[(0, Some(br#"&"#), Some(br#"amp"#), 7, None)]),
    (br#"\s3[x]"#, &[(0, Some(br#"s3"#), None, 3, None)]),
    (br#"\_"#, &[(0, None, None, 1, None)]),
    (br#"\n!?"#, &[(0, Some(br#"n"#), None, 2, None)]),
    (br#"\_?\_?"#, &[(0, Some(br#"_?"#), None, 6, Some(br#""#))]),
    (br#"\q[5"x,OnX]"#, &[(0, Some(br#"q"#), Some(br#"5"x,OnX"#), 11, None)]),
    (br#"\![raise,X,a"]b]"#, &[(0, Some(br#"!"#), Some(br#"raise,X,a""#), 14, None)]),
    (br#"\q["a]b"c,X]z"#, &[(0, Some(br#"q"#), Some(br#""a]b"c,X"#), 12, None)]),
    (br#"\q[a\,"b]c"]"#, &[(0, Some(br#"q"#), Some(br#"a\,"b"#), 9, None)]),
    (br#"\![a,"b""c]d"]e"#, &[(0, Some(br#"!"#), Some(br#"a,"b""c]d""#), 14, None)]),
    (br#"\![call,ghost,"the ""Name"""]"#, &[(0, Some(br#"!"#), Some(br#"call,ghost,"the ""Name""""#), 29, None)]),
    (br#"\q["abc,OnX]y"#, &[(0, Some(br#"q"#), None, 2, None)]),
    (br#"\![a,"b""]"#, &[(0, Some(br#"!"#), None, 2, None)]),
    (br#"\_?a\_!b\_?"#, &[(0, Some(br#"_?"#), None, 11, Some(br#"a\_!b"#))]),
    (br#"\_!a\_?b\_!c"#, &[(0, Some(br#"_!"#), None, 11, Some(br#"a\_?b"#))]),
    (br#"C:\\new"#, &[(2, None, None, 4, None)]),
    (b"100\\%\xe3\x81\xa7\xe3\x81\x99", &[(3, None, None, 5, None)]),
    (br#"\\s[0]"#, &[(0, None, None, 2, None)]),
    (br#"\\\s[0]"#, &[(0, None, None, 2, None), (2, Some(br#"s"#), Some(br#"0"#), 7, None)]),
    (br#"\h\s[0]\_w[500]\![open,inputbox]\-\+\*\_?\&[ID]\n\w8\e"#, &[(0, Some(br#"h"#), None, 2, None), (2, Some(br#"s"#), Some(br#"0"#), 7, None), (7, Some(br#"_w"#), Some(br#"500"#), 15, None), (15, Some(br#"!"#), Some(br#"open,inputbox"#), 32, None), (32, Some(br#"-"#), None, 34, None), (34, Some(br#"+"#), None, 36, None), (36, Some(br#"*"#), None, 38, None), (38, Some(br#"_?"#), None, 41, None), (41, Some(br#"&"#), Some(br#"ID"#), 47, None), (47, Some(br#"n"#), None, 49, None), (49, Some(br#"w8"#), None, 52, None), (52, Some(br#"e"#), None, 54, None)]),
    (br#"\q[abc"#, &[(0, Some(br#"q"#), None, 2, None)]),
    (br#"\![a,"b"#, &[(0, Some(br#"!"#), None, 2, None)]),
    (br#"\_!abc"#, &[(0, Some(br#"_!"#), None, 3, None)]),
    (br#"\_?[x]"#, &[(0, Some(br#"_?"#), Some(br#"x"#), 6, None)]),
    (br#"\_?[x]\_?"#, &[(0, Some(br#"_?"#), None, 9, Some(br#"[x]"#))]),
    (br#"a\"#, &[(1, None, None, 2, None)]),
    (br#"\q[a\"#, &[(0, Some(br#"q"#), None, 2, None), (4, None, None, 5, None)]),
    (br#"\__?\_?"#, &[(0, Some(br#"__?"#), None, 4, None), (4, Some(br#"_?"#), None, 7, None)]),
    (b"\\q[\xff\xfe]", &[(0, Some(br#"q"#), Some(b"\xff\xfe"), 6, None)]),
    (b"\\_?\xff\x80\\_?", &[(0, Some(br#"_?"#), None, 8, Some(b"\xff\x80"))]),
    (b"\\![a,\"\xff,\"]", &[(0, Some(br#"!"#), Some(b"a,\"\xff,\""), 10, None)]),
    (b"\\\xff", &[(0, None, None, 1, None)]),
    (b"\\_?\xe3\x81\\_?x", &[(0, Some(br#"_?"#), None, 8, Some(b"\xe3\x81"))]),
    (b"\\q[\xe3\x81]\\_!\xff", &[(0, Some(br#"q"#), Some(b"\xe3\x81"), 6, None), (6, Some(br#"_!"#), None, 9, None)]),
    ];

#[test]
fn tag_at_reads_each_unit() {
    let mut failures = Vec::new();
    for &(input, rows) in CASES {
        let mut got = Vec::new();
        let mut pos = 0;
        while let Some(off) = input[pos..].iter().position(|&b| b == b'\\') {
            let t = tag_at(input, pos + off);
            got.push((pos + off, t.name, t.arg, t.next, t.literal));
            pos = t.next;
        }
        if got != rows {
            failures.push(format!(
                "{:?}\n  want {rows:?}\n  got  {got:?}",
                String::from_utf8_lossy(input)
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn wait_fast_path_matches_regex() {
    let fast: &[&[u8]] = &[
        br"\w1",
        br"\w9OK",
        br"\w5[x]",
        br"\w8\e",
        br"\_w[0]",
        br"\_w[500]",
        br"\_w[0123]x",
        br"\_w[12]]",
    ];
    let slow: &[&[u8]] = &[
        br"\w0",
        br"\w",
        br"\wa",
        br"\_w",
        br"\_w[]",
        br"\_w[12",
        br"\_w[1a]",
        br"\_w[-1]",
        br"\_w[1,2]",
        br"\__w[1]",
        br"\_w12]",
    ];
    for (inputs, taken) in [(fast, true), (slow, false)] {
        for &s in inputs {
            let name = String::from_utf8_lossy(s);
            assert_eq!(wait_tag_len(s).is_some(), taken, "{name}");
            assert_eq!(tag_at(s, 0), split_unit(s, 0, regex_len(s)), "{name}");
        }
    }
}

#[test]
fn column_move_of_classifies_units() {
    let moving: &[(&[u8], ColumnMove)] = &[
        (br"\n", ColumnMove::Next),
        (br"\n[180]", ColumnMove::Next),
        (br"\n[half]", ColumnMove::Next),
        (br"\c", ColumnMove::First),
        (br"\_l[-295,0]", ColumnMove::Jump),
    ];
    for &(unit, want) in moving {
        assert_eq!(column_move_of(unit), Some(want), "{unit:?}");
    }
    let still: &[&[u8]] = &[
        br"\c[line,1]",
        br"\x",
        br"\x[noclear]",
        br"\_q",
        br"\_w[50]",
        br"\s[1]",
        br"\0",
        br"\p[1]",
        br"\b[2]",
        br"\\",
        br"\%",
        br"\_?\n\_?",
        br"\_!\c\_!",
    ];
    for &unit in still {
        assert_eq!(column_move_of(unit), None, "{unit:?}");
    }
}

#[test]
fn concern_of_classifies_units() {
    for unit in [
        &br"\s[5]"[..],
        br"\s3",
        br"\0",
        br"\h",
        br"\p[2]",
        br"\![bind,a,b,1]",
    ] {
        assert_eq!(concern_of(unit), Concern::Look, "{unit:?}");
    }
    for unit in [&br"\c"[..], br"\x"] {
        assert_eq!(concern_of(unit), Concern::Clear, "{unit:?}");
    }
    for unit in [
        &br"\c[char,1]"[..],
        br"\x[noclear]",
        br"\n",
        br"\_w[5]",
        br"\\",
        br"\",
        br"\_?\s[1]\_?",
        br"\![raise,X]",
    ] {
        assert_eq!(concern_of(unit), Concern::Nothing, "{unit:?}");
    }
}

/// 単位の判定を、移す前の `sakura_builder.lua` の `read_unit`・`column_move` と比べる。
#[test]
fn judgements_match_lua_builder() {
    let lua = Lua::new();
    let module = crate::sakura_script::register(&lua, None).unwrap();
    let package: Table = lua.globals().get("package").unwrap();
    let loaded: Table = package.get("loaded").unwrap();
    loaded.set("@pasta_sakura_script", module).unwrap();
    loaded
        .set("@pasta_log", lua.create_table().unwrap())
        .unwrap();
    let dir = env!("CARGO_MANIFEST_DIR");
    package
        .set(
            "path",
            format!("{dir}/pasta_scripts/?.lua;{dir}/pasta_scripts/?/init.lua"),
        )
        .unwrap();
    let extra: &[&[u8]] = &[
        br"\n[180]",
        br"\c",
        br"\c[char,1]",
        br"\x",
        br"\_l[1,2]",
        br"\_l",
        br"\_u[0x01]",
        br"\_m[0x01]",
        br"\_![x]",
        br"\_?[abc]",
        br"\_!a\_!",
    ];
    let inputs: Vec<&[u8]> = CASES
        .iter()
        .map(|c| c.0)
        .chain(extra.iter().copied())
        .collect();
    let path = format!("{dir}/tests/fixtures/legacy_shell/sakura_builder.lua");
    let units: mlua::Function = lua
        .load(
            r#"
                local B = dofile(...)
                local read_unit, column_move = B._internal.read_unit, B._internal.column_move
                local tag_at = require("@pasta_sakura_script")._internal.tag_at
                return function(s, is_talk)
                    local out, i = {}, 1
                    while true do
                        i = s:find("\\", i, true)
                        if not i then return out end
                        local next_pos, visible = read_unit(s, i, #s + 1, is_talk)
                        local name, arg = tag_at(s, i)
                        out[#out + 1] = { i, next_pos, visible, column_move(name, arg) or false }
                        i = next_pos
                    end
                end
                "#,
        )
        .call(path.as_str())
        .unwrap();
    for &s in &inputs {
        for is_talk in [true, false] {
            let got: Vec<(usize, usize, bool, Value)> = units
                .call::<Vec<Table>>((lua.create_string(s).unwrap(), is_talk))
                .unwrap()
                .into_iter()
                .map(|t| {
                    (
                        t.get(1).unwrap(),
                        t.get(2).unwrap(),
                        t.get(3).unwrap(),
                        t.get(4).unwrap(),
                    )
                })
                .collect();
            let mut want = Vec::new();
            let mut pos = 0;
            while let Some(off) = s[pos..].iter().position(|&b| b == b'\\') {
                let i = pos + off;
                let unit = &s[i..tag_at(s, i).next];
                let visible = match shows_of(unit) {
                    Shows::Text => true,
                    Shows::Escape => is_talk,
                    Shows::Nothing => false,
                };
                let column = match column_move_of(unit) {
                    Some(ColumnMove::Next) => "next",
                    Some(ColumnMove::First) => "first",
                    Some(ColumnMove::Jump) => "jump",
                    None => "",
                };
                want.push((i + 1, i + unit.len() + 1, visible, column));
                pos = i + unit.len();
            }
            let got: Vec<_> = got
                .iter()
                .map(|(i, n, v, c)| {
                    let c = c
                        .as_string()
                        .map(|c| c.to_string_lossy())
                        .unwrap_or_default();
                    (*i, *n, *v, c)
                })
                .collect();
            let want: Vec<_> = want
                .into_iter()
                .map(|(i, n, v, c)| (i, n, v, c.to_string()))
                .collect();
            assert_eq!(
                got,
                want,
                "{path} {:?} talk={is_talk}",
                String::from_utf8_lossy(s)
            );
        }
    }
}

#[test]
fn next_named_tag_skips_unnamed_units() {
    let s = br"a\\b\%\@\s[1]d";
    let t = next_named_tag(s, 0).unwrap();
    assert_eq!(
        (t.name, t.arg, t.next),
        (Some(&b"s"[..]), Some(&b"1"[..]), 13)
    );
    assert_eq!(next_named_tag(s, 13), None);
    assert_eq!(next_named_tag(s, s.len() + 1), None);

    let t = next_named_tag(br"x\_?\s[0]\_?", 0).unwrap();
    assert_eq!(
        (t.name, t.literal),
        (Some(&b"_?"[..]), Some(&br"\s[0]"[..]))
    );
}

#[test]
fn escape_arg_matches_tag_arg() {
    let cases: &[(&[u8], &[u8])] = &[
        (br"a\b", br"a\\b"),
        (b"a%b", br"a\%b"),
        (b"a]b", br"a\]b"),
        (b"a,b", br#""a,b""#),
        (br#"a"b"#, br#""a""b""#),
        (br"\,", br#""\\,""#),
        (br#"%""#, br#""\%""""#),
        (br#"],""#, br#""\],""""#),
        (br#"\%]\,""#, br#""\\\%\]\\,""""#),
        (b"", b""),
        (b"\xff,", b"\"\xff,\""),
    ];
    for &(input, want) in cases {
        assert_eq!(
            escape_arg(input),
            want,
            "{:?}",
            String::from_utf8_lossy(input)
        );
    }
}

#[test]
fn integer_decimal_only_for_safe_integers() {
    let two53 = 2f64.powi(53);
    assert_eq!(integer_decimal(0.0).as_deref(), Some("0"));
    assert_eq!(integer_decimal(-0.0).as_deref(), Some("0"));
    assert_eq!(integer_decimal(-7.0).as_deref(), Some("-7"));
    assert_eq!(integer_decimal(1e15).as_deref(), Some("1000000000000000"));
    assert_eq!(
        integer_decimal(two53 - 1.0).as_deref(),
        Some("9007199254740991")
    );
    assert_eq!(integer_decimal(1.5), None);
    assert_eq!(integer_decimal(two53), None);
    assert_eq!(integer_decimal(-two53), None);
    assert_eq!(integer_decimal(f64::INFINITY), None);
    assert_eq!(integer_decimal(f64::NEG_INFINITY), None);
    assert_eq!(integer_decimal(f64::NAN), None);
}

fn internal() -> (Lua, Table) {
    let lua = Lua::new();
    let t = lua.create_table().unwrap();
    register_internal(&lua, &t).unwrap();
    (lua, t)
}

fn call<R: mlua::FromLuaMulti>(
    t: &Table,
    name: &str,
    args: impl mlua::IntoLuaMulti,
) -> mlua::Result<R> {
    t.get::<mlua::Function>(name).unwrap().call(args)
}

#[test]
fn tag_num_matches_lua_tag_num() {
    let (lua, t) = internal();
    let cases: &[(&str, &str)] = &[
        ("0", "0"),
        ("-0", "0"),
        ("1.5", "1.5"),
        ("1e15", "1000000000000000"),
        ("2^53 - 1", "9007199254740991"),
        ("2^53", "9.007199254741e+15"),
        ("-2^53", "-9.007199254741e+15"),
        ("1e16", "1e+16"),
        ("math.huge", "inf"),
        ("-math.huge", "-inf"),
        ("0/0", "nan"),
        ("'3.0'", "3.0"),
        ("' 5 '", " 5 "),
        ("'0x10'", "0x10"),
    ];
    for &(expr, want) in cases {
        let v: Value = lua.load(format!("return {expr}")).eval().unwrap();
        let got: String = call(&t, "tag_num", v).unwrap();
        assert_eq!(got, want, "{expr}");
    }
    assert!(call::<String>(&t, "tag_num", "abc").is_err());
    assert!(call::<String>(&t, "tag_num", Value::Nil).is_err());
    assert!(call::<String>(&t, "tag_num", true).is_err());
}

#[test]
fn format_d_matches_string_format() {
    let lua = Lua::new();
    let exprs = [
        "0",
        "-0",
        "1.5",
        "-1.5",
        "0.999",
        "-0.999",
        "2^31",
        "-2^31 - 1",
        "2^40",
        "2^53 + 2",
        "2^63",
        "-2^63",
        "2^64",
        "-2^64",
        "1e300",
        "math.huge",
        "-math.huge",
        "0/0",
        "'12'",
        "' 7 '",
        "'0x10'",
        "'1.9'",
        "'-2.5e1'",
        "'inf'",
        "'nan'",
    ];
    for expr in exprs {
        let v: Value = lua.load(format!("return {expr}")).eval().unwrap();
        let want: mlua::Result<String> = lua
            .load(format!(r#"return string.format("%d", {expr})"#))
            .eval();
        match want {
            Ok(want) => assert_eq!(format_d(&lua, &v).unwrap(), want, "{expr}"),
            Err(_) => assert!(format_d(&lua, &v).is_err(), "{expr}"),
        }
    }
    for expr in ["nil", "true", "{}", "'abc'", "''"] {
        let v: Value = lua.load(format!("return {expr}")).eval().unwrap();
        assert!(
            lua.load(format!(r#"return string.format("%d", {expr})"#))
                .eval::<String>()
                .is_err()
        );
        assert!(format_d(&lua, &v).is_err(), "{expr}");
    }
    let big: Value = lua.load("return 2^40").eval().unwrap();
    #[cfg(target_pointer_width = "32")]
    assert!(matches!(big, Value::Number(_)), "{big:?}");
    #[cfg(target_pointer_width = "64")]
    assert!(matches!(big, Value::Integer(_)), "{big:?}");
    assert_eq!(format_d(&lua, &big).unwrap(), "1099511627776");
}

#[test]
fn tag_num_same_for_integer_and_number_values() {
    let (lua, t) = internal();
    let v: Value = lua.load("return 2^40").eval().unwrap();
    #[cfg(target_pointer_width = "32")]
    assert!(matches!(v, Value::Number(_)), "{v:?}");
    #[cfg(target_pointer_width = "64")]
    assert!(matches!(v, Value::Integer(_)), "{v:?}");
    let want = "1099511627776";
    assert_eq!(call::<String>(&t, "tag_num", v).unwrap(), want);
    assert_eq!(
        call::<String>(&t, "tag_num", Value::Number(2f64.powi(40))).unwrap(),
        want
    );
}

#[test]
fn tag_arg_matches_lua_tag_arg_and_rejects_numbers() {
    let (_lua, t) = internal();
    for (input, want) in [("a\\b", "a\\\\b"), ("a,b", "\"a,b\""), ("", "")] {
        assert_eq!(call::<String>(&t, "tag_arg", input).unwrap(), want);
    }
    assert!(call::<String>(&t, "tag_arg", 5).is_err());
    assert!(call::<String>(&t, "tag_arg", Value::Nil).is_err());
}

#[test]
fn tag_bang_matches_lua_tag_bang() {
    let (lua, t) = internal();
    let parts: Table = lua
        .load(r#"return { "set", "x", "a\\,b", 'q"r', "]" }"#)
        .eval()
        .unwrap();
    assert_eq!(
        call::<String>(&t, "tag_bang", parts).unwrap(),
        r#"\![set,x,"a\\,b","q""r",\]]"#
    );
    assert_eq!(
        call::<String>(&t, "tag_bang", lua.create_table().unwrap()).unwrap(),
        r"\![]"
    );
    let with_num: Table = lua.load("return { 'a', 1 }").eval().unwrap();
    assert!(call::<String>(&t, "tag_bang", with_num).is_err());
}

#[test]
fn lua_tag_at_returns_one_based_positions_and_value_counts() {
    let (lua, t) = internal();
    let f: mlua::Function = t.get("tag_at").unwrap();
    let run = |s: &[u8], i: Value| -> Vec<Value> {
        f.call::<MultiValue>((lua.create_string(s).unwrap(), i))
            .unwrap()
            .into_vec()
    };
    let str_of = |v: &Value| v.as_string().map(|s| s.as_bytes().to_vec());
    let num_of = |v: &Value| number_of(v);

    let got = run(br"x\s[1]y", Value::Integer(2));
    assert_eq!(got.len(), 3);
    assert_eq!(str_of(&got[0]), Some(b"s".to_vec()));
    assert_eq!(str_of(&got[1]), Some(b"1".to_vec()));
    assert_eq!(num_of(&got[2]), Some(7.0));

    let got = run(br"\_?\s[1]\_?", Value::Number(1.0));
    assert_eq!(got.len(), 4);
    assert_eq!(str_of(&got[0]), Some(b"_?".to_vec()));
    assert!(got[1].is_nil());
    assert_eq!(num_of(&got[2]), Some(12.0));
    assert_eq!(str_of(&got[3]), Some(br"\s[1]".to_vec()));

    let got = run(br"\_?\_?", Value::Integer(1));
    assert_eq!(got.len(), 4);
    assert_eq!(str_of(&got[3]), Some(Vec::new()));

    let got = run(br"\\", Value::Integer(1));
    assert_eq!(got.len(), 3);
    assert!(got[0].is_nil() && got[1].is_nil());
    assert_eq!(num_of(&got[2]), Some(3.0));

    for (s, i, next) in [
        (&b"xs1"[..], 1.0, 2.0),
        (br"\n", 0.0, 1.0),
        (br"\n", 3.0, 4.0),
        (br"\n", -5.0, -4.0),
    ] {
        let got = run(s, Value::Number(i));
        assert_eq!(got.len(), 3);
        assert!(got[0].is_nil() && got[1].is_nil());
        assert_eq!(num_of(&got[2]), Some(next), "{i}");
    }

    let s = lua.create_string(br"\n").unwrap();
    assert!(f.call::<MultiValue>((s.clone(), 1.5)).is_err());
    assert!(f.call::<MultiValue>((s, "1")).is_err());
    assert!(f.call::<MultiValue>((5, 1)).is_err());
}
