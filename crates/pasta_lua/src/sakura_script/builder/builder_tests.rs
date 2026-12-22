use super::super::tag::tag_at;
use super::convert::{RealTalk, TalkIn};
use super::values::actor_field;
use super::*;
use mlua::Function;

// 凍らせた旧版の組み立てを、凍らせた見た目と装いの上で読む。台詞の変換は素通しから始める
const SETUP: &str = r#"
        local dir = ...
        local SAKURA = require("@pasta_sakura_script")
        local real_talk = SAKURA.talk_to_script
        function USE_REAL_TALK() SAKURA.talk_to_script = real_talk end
        SAKURA.talk_to_script = SAKURA._internal.talk_passthrough
        W = {}
        package.loaded["@pasta_log"] = { warn = function(m) W[#W + 1] = m end }
        package.loaded["pasta.config"] = { get = function(_, _, d) return d end }
        package.loaded["pasta.store"] = { cue_state = {} }
        package.loaded["pasta.save"] = {}
        package.loaded["pasta.baseware"] = {}
        package.loaded["pasta.shiori.appearance"] = dofile(dir .. "/appearance.lua")
        package.loaded["pasta.shiori.actor_style"] = dofile(dir .. "/actor_style.lua")
        LEGACY = dofile(dir .. "/sakura_builder.lua")
        local function key(k) return type(k) .. ":" .. tostring(k) end
        function DUMP(v)
            if type(v) ~= "table" then return key(v) end
            local ks = {}
            for k in pairs(v) do ks[#ks + 1] = k end
            table.sort(ks, function(a, b) return key(a) < key(b) end)
            local out = {}
            for _, k in ipairs(ks) do out[#out + 1] = key(k) .. "=" .. DUMP(v[k]) end
            return "{" .. table.concat(out, ",") .. "}"
        end
        function ENV() return require("pasta.shiori.build_env").refresh(SAKURA) end
        function NEW_LOOK() return SAKURA._internal.appearance_new() end
        function RUN_LEGACY(make)
            W = {}
            local groups, config, spots, look = make()
            config = config or {}
            config.columns_out = {}
            local ok, out = pcall(LEGACY.build, groups, config, spots, look)
            if not ok then return false, tostring(out) end
            return true, out, W, { DUMP(spots), DUMP(look), DUMP(config.columns_out) }
        end
        local BUILD_ENV = require("pasta.shiori.build_env")
        THROWN = { "thrown" }
        -- 旧版か、内部用の組み立てを殻と同じに呼ぶ。戻り値と書き換わった表を 1 つの文字列にする
        function RUN(which, make)
            W, SEEN = {}, {}
            local groups, config, spots, look = make()
            if config then config.columns_out = {} end
            local ok, out = pcall(function()
                if which == "legacy" then return LEGACY.build(groups, config, spots, look) end
                return BUILD_ENV.finish(SAKURA._internal.build(groups, config, spots, look, ENV()))
            end)
            if not ok then out = out == THROWN and "<thrown>" or "<error>" end
            return table.concat({ tostring(ok), out, DUMP(W), DUMP(SEEN), DUMP(spots), DUMP(look),
                DUMP(config and config.columns_out), DUMP(config and config.cue) }, "\n")
        end
    "#;

/// (出力, 警告, スポットの表, 見た目の記録, 列の状態)
type Outcome = (Vec<u8>, Vec<Vec<u8>>, String, String, String);

fn lua() -> Lua {
    let lua = Lua::new();
    let module = crate::sakura_script::register(&lua, None).unwrap();
    let package: Table = lua.globals().get("package").unwrap();
    let loaded: Table = package.get("loaded").unwrap();
    loaded.set("@pasta_sakura_script", module).unwrap();
    let dir = env!("CARGO_MANIFEST_DIR");
    package
        .set(
            "path",
            format!("{dir}/pasta_scripts/?.lua;{dir}/pasta_scripts/?/init.lua"),
        )
        .unwrap();
    lua.load(SETUP)
        .call::<()>(format!("{dir}/tests/fixtures/legacy_shell"))
        .unwrap();
    lua
}

fn state() -> SakuraScriptState {
    let config = crate::loader::TalkConfig::default();
    SakuraScriptState {
        tokenizer: crate::sakura_script::tokenizer::Tokenizer::new(&config).unwrap(),
        default_wait_values: crate::sakura_script::wait_inserter::WaitValues::from_config(&config),
        budoux_parser: budouy::model::load_default_japanese_parser(),
        build_bufs: Default::default(),
    }
}

fn run_rust(lua: &Lua, make: &Function) -> Result<Outcome, String> {
    run_rust_with(lua, make, false)
}

/// reread なら、変換が覚えた単位を捨てて出力を読み直す道だけを通す
fn run_rust_with(lua: &Lua, make: &Function, reread: bool) -> Result<Outcome, String> {
    let (groups, config, spots, look): (Table, Option<Table>, Table, Table) =
        make.call(()).unwrap();
    let config = config.unwrap_or_else(|| lua.create_table().unwrap());
    let cols = lua.create_table().unwrap();
    config.raw_set("columns_out", &cols).unwrap();
    let env = BuildEnv::from_table(&lua.load("return ENV()").eval().unwrap()).unwrap();
    let st = state();
    let mut bufs = BuildBufs::default();
    let mut real = RealTalk::new(lua, &st, &mut bufs).unwrap();
    let mut b = Build::new(lua, Some(&config), spots.clone(), &look, &env, &mut bufs).unwrap();
    let r = b.run(&groups, &mut |lua, t, out| {
        real.convert(lua, t, out).map(|known| known && !reread)
    });
    let stopped = b.finish(r).map_err(|e| e.to_string())?;
    assert!(stopped.is_none());
    let dump: Function = lua.globals().get("DUMP").unwrap();
    let d = |v: Table| dump.call::<String>(v).unwrap();
    Ok((
        b.out.buf.clone(),
        b.warnings.clone(),
        d(spots),
        d(look),
        d(cols),
    ))
}

fn run_legacy(lua: &Lua, make: &Function) -> Result<Outcome, String> {
    let run: Function = lua.globals().get("RUN_LEGACY").unwrap();
    let (ok, out, warnings, dumps): (
        bool,
        mlua::LuaString,
        Option<Vec<mlua::LuaString>>,
        Option<Vec<String>>,
    ) = run.call(make).unwrap();
    if !ok {
        return Err(out.to_string_lossy());
    }
    let [spots, look, cols] = <[String; 3]>::try_from(dumps.unwrap()).unwrap();
    Ok((
        out.as_bytes().to_vec(),
        warnings
            .unwrap_or_default()
            .iter()
            .map(|w| w.as_bytes().to_vec())
            .collect(),
        spots,
        look,
        cols,
    ))
}

/// 同じ入力で旧版と Rust を走らせ、全部が同じことを確かめて出力を返す
fn same_as_legacy(lua: &Lua, src: &str) -> String {
    let make: Function = lua.load(src).eval().unwrap();
    let want = run_legacy(lua, &make).expect("legacy build succeeds");
    let got = run_rust(lua, &make).expect("rust build succeeds");
    let show = |o: &Outcome| {
        (
            String::from_utf8_lossy(&o.0).into_owned(),
            o.1.iter()
                .map(|w| String::from_utf8_lossy(w).into_owned())
                .collect::<Vec<_>>(),
            o.2.clone(),
            o.3.clone(),
            o.4.clone(),
        )
    };
    assert_eq!(show(&got), show(&want));
    String::from_utf8_lossy(&got.0).into_owned()
}

fn both_fail(lua: &Lua, src: &str) {
    let make: Function = lua.load(src).eval().unwrap();
    assert!(run_legacy(lua, &make).is_err(), "legacy should fail: {src}");
    assert!(run_rust(lua, &make).is_err(), "rust should fail: {src}");
}

#[test]
fn speaker_switch_spots_and_plain_tokens_match_legacy() {
    let lua = lua();
    let out = same_as_legacy(
        &lua,
        r#"return function()
                local sakura = { name = "さくら" }
                local kero = setmetatable({ name = "うにゅう" },
                    { __index = setmetatable({}, { __index = { surface = 10, font = "\\f[bold,1]" } }) })
                local stranger = { name = "通行人" }
                local ghost = { name = "幽霊" }
                require("pasta.failure").mark_unregistered_actor(ghost)
                return {
                    { type = "spot", actor = sakura, spot = 0 },
                    { type = "spot", actor = kero, spot = 1 },
                    { type = "actor", actor = sakura, tokens = {
                        { type = "surface", id = 5 }, { type = "wait", ms = 300 }, { type = "newline", n = 2 },
                    } },
                    { type = "actor", actor = kero, tokens = {
                        { type = "surface", id = "11" }, { type = "raw_script", text = "\\s[12]\\" },
                        { type = "wait", ms = 1.5 },
                    } },
                    { type = "raw_script", text = "\\![raise,OnX]\\s[3]" },
                    { type = "actor", actor = sakura, tokens = {
                        { type = "clear" }, { type = "unknown" }, "str", { type = "spot" },
                    } },
                    { type = "actor", actor = kero, tokens = { { type = "clear" }, { type = "surface", id = 2 } } },
                    { type = "actor", actor = stranger, tokens = { { type = "surface", id = 3 } } },
                    { type = "actor", actor = ghost, tokens = { { type = "wait", ms = 10 } } },
                    "loose",
                    { type = "actor", tokens = { { type = "newline", n = 1 } } },
                    { type = "clear_spot" },
                    { type = "actor", actor = kero, tokens = { { type = "newline", n = "1" } } },
                }, nil, {}, NEW_LOOK()
            end"#,
    );
    assert!(
        out.starts_with(r"\p[0]\s[5]\_w[300]\n\n\p[1]\f[bold,1]\s[11]"),
        "{out}"
    );
    assert!(out.contains(r"\p[0]\_w[10]"), "{out}");
    assert!(out.contains(r"\s[12]\\\_w[1]"), "{out}");
    assert!(out.ends_with(r"\e"), "{out}");
}

#[test]
fn choice_and_paragraph_breaks_match_legacy() {
    let lua = lua();
    let tokens = r#"
            local s = { name = "さくら" }
            local groups = {
                { type = "spot", actor = s, spot = 0 },
                { type = "actor", actor = s, tokens = {
                    { type = "choice", display = "はい", target = "Yes", scope = "シーン" },
                    { type = "choice", display = "a,b]c\\", target = "OnTarget", scope = "x" },
                    { type = "choice", display = "d", target = "script:\\e", scope = 5 },
                    { type = "choice_timeout", ms = 1500.7 },
                    { type = "choice_timeout", ms = "12" },
                    { type = "choice_timeout", ms = -2.5 },
                    { type = "talk", text = "こんにちは" },
                    { type = "choice", display = "e", target = "f" },
                    { type = "talk", text = "あ\\cい" },
                    { type = "choice", display = "g", target = "h" },
                    { type = "sakura_script", text = "\\_u[0x41]" },
                    { type = "talk", text = "\\s[1]" },
                    { type = "talk", text = "う\\c" },
                    { type = "choice", display = "i", target = "j" },
                } },
                { type = "actor", actor = { name = "うにゅう" }, tokens = {
                    { type = "talk", text = "やあ" }, { type = "talk", text = 12 },
                } },
                { type = "actor", actor = s, tokens = { { type = "talk" }, { type = "talk", text = "え" } } },
            }"#;
    let out = same_as_legacy(
        &lua,
        &format!(
            r#"return function() {tokens}
                return groups, {{ choice_newlines = 2, after_choice_newlines = 0.8, spot_newlines = "1.2" }},
                    {{}}, NEW_LOOK() end"#
        ),
    );
    assert!(out.contains(r"\![*]\q[はい,Yes,シーン]"), "{out}");
    assert!(out.contains(r"\![*]\q[a\,b\]c\\,OnTarget]"), "{out}");
    assert!(out.contains(r"\![set,choicetimeout,1500]"), "{out}");
    assert!(out.contains(r"\![set,choicetimeout,0]"), "{out}");
    assert!(out.contains(r"\![set,choicetimeout,-2]"), "{out}");
    assert!(out.contains(r"\n[200]\![*]\q[e,f]"), "{out}");
    assert!(out.contains(r"\n[120]え"), "{out}");
    same_as_legacy(
        &lua,
        &format!("return function() {tokens}\nreturn groups, nil, {{}}, NEW_LOOK() end"),
    );
}

#[test]
fn line_newlines_and_columns_match_legacy() {
    let lua = lua();
    same_as_legacy(
        &lua,
        r#"return function()
                local s = { name = "さくら" }
                return {
                    { type = "spot", actor = s, spot = 0 },
                    { type = "actor", actor = s, tokens = {
                        { type = "talk", text = "一行目二行目", seams = { 10 } },
                        { type = "newline", n = 1 },
                        { type = "talk", text = "三行目", seams = { 1 } },
                        { type = "sakura_script", text = "\\_w[100]" },
                        { type = "talk", text = "四", seams = { 1, 4 } },
                    } },
                }, { line_newlines = 1.0 }, {}, NEW_LOOK()
            end"#,
    );
}

#[test]
fn fractional_newline_keeps_column_like_legacy() {
    let lua = lua();
    let dump = |src: &str| {
        let make: Function = lua.load(src).eval().unwrap();
        same_as_legacy(&lua, src);
        run_rust(&lua, &make).unwrap().4
    };
    let cols = dump(
        r#"return function()
                return { { type = "actor", actor = { name = "a" }, tokens = {
                    { type = "newline", n = 1.5 }, { type = "newline", n = 1.5 },
                    { type = "talk", text = "あ" }, { type = "newline", n = "0.5" },
                } } }, nil, { a = 0 }, NEW_LOOK()
            end"#,
    );
    assert!(cols.contains("string:line=number:4.5"), "{cols}");
    let newlines = |ns: &str| {
        format!(
            r#"return function()
                local tokens = {{}}
                for i, n in ipairs({{ {ns} }}) do
                    tokens[i] = {{ type = "newline", n = n }}
                end
                return {{ {{ type = "actor", actor = {{ name = "a" }}, tokens = tokens }} }},
                    nil, {{ a = 0 }}, NEW_LOOK()
            end"#
        )
    };
    // 32 ビットに収まらない正の回数は、x86・x64 の LuaJIT では 0 回、ほかの CPU では飽和して長すぎる
    let huge = ["3e9", "2 ^ 32 + 2", "1e300"];
    if cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
        same_as_legacy(
            &lua,
            &newlines(r#"2.9, -1.5, "2", 3e9, 2 ^ 32 + 2, -2 ^ 32 - 2, 1e300, -1e300, 0 / 0"#),
        );
    } else {
        same_as_legacy(
            &lua,
            &newlines(r#"2.9, -1.5, "2", -2 ^ 32 - 2, -1e300, 0 / 0"#),
        );
        for n in huge {
            both_fail(&lua, &newlines(n));
        }
    }

    lua.load("USE_REAL_TALK()").exec().unwrap();
    // 4 列目からだけ幅が広い。列を 3 と読むと最初の台詞が折れる
    let talks = r#"
            local s = { name = "さくら", budoux = { 4, 4, 4, 40 } }
            local function n(v) return { type = "newline", n = v } end
            local function talk() return { type = "talk", text = "今日はいい天気ですね。" } end
        "#;
    let out = same_as_legacy(
        &lua,
        &format!(
            r#"return function() {talks}
                return {{ {{ type = "actor", actor = s, tokens = {{
                    n(1.5), n(1.5), talk(), {{ type = "talk", text = "" }}, n(-9.5), talk(),
                    {{ type = "clear" }}, n(1.5), n("0.5"), talk(), n(1.5), n(1.5),
                }} }} }}, {{ no_wait = true }}, {{ ["さくら"] = 0 }}, NEW_LOOK() end"#
        ),
    );
    assert!(out.starts_with(r"\p[0]\n\n今日はいい天気ですね。"), "{out}");
    both_fail(
        &lua,
        &format!(
            r#"return function() {talks}
                return {{ {{ type = "actor", actor = s, tokens = {{ n(0 / 0), talk() }} }} }},
                    nil, {{ ["さくら"] = 0 }}, NEW_LOOK() end"#
        ),
    );
}

#[test]
fn huge_newline_count_is_an_error_like_legacy() {
    let lua = lua();
    both_fail(
        &lua,
        r#"return function()
                return { { type = "actor", actor = { name = "a" }, tokens = {
                    { type = "newline", n = 2147483647 },
                } } }, nil, { a = 0 }, NEW_LOOK()
            end"#,
    );
}

#[test]
fn style_and_clear_in_talk_match_legacy() {
    let lua = lua();
    let out = same_as_legacy(
        &lua,
        r#"return function()
                local s = { name = "さくら", font = "\\f[color,red]" }
                local k = { name = "うにゅう" }
                return {
                    { type = "spot", actor = s, spot = 0 },
                    { type = "spot", actor = k, spot = 1 },
                    { type = "actor", actor = s, tokens = { { type = "talk", text = "あ\\cい\\x" }, { type = "clear" } } },
                    { type = "actor", actor = k, tokens = { { type = "talk", text = "う\\c" }, { type = "clear" } } },
                    { type = "actor", actor = s, tokens = { { type = "talk", text = "え" } } },
                    { type = "actor", actor = k, tokens = { { type = "talk", text = "お" } } },
                }, nil, {}, NEW_LOOK()
            end"#,
    );
    assert!(out.contains(r"\c\f[color,red]"), "{out}");
}

#[test]
fn cues_between_talks_match_legacy() {
    let lua = lua();
    let out = same_as_legacy(
        &lua,
        r#"return function()
                local s = { name = "さくら" }
                local function cue(target)
                    return { type = "cue", def = { name = "合図", head = { "raise" }, remain = false },
                        target = target, args = { "x" } }
                end
                return {
                    { type = "spot", actor = s, spot = 0 },
                    { type = "actor", actor = s, tokens = {
                        { type = "talk", text = "あ" }, cue("OnA"), cue("OnB"), { type = "talk", text = "い" },
                        cue("OnC"), { type = "wait", ms = 5 },
                    } },
                }, nil, {}, NEW_LOOK()
            end"#,
    );
    assert!(out.contains("OnA"), "{out}");
    assert!(!out.contains('\x1f'), "{out}");
}

#[test]
fn wrong_types_are_errors_like_legacy() {
    let lua = lua();
    for body in [
        "{ 5 }",
        r#"{ { type = "actor", actor = { name = "a" }, tokens = { { type = "raw_script", text = 5 } } } }"#,
        r#"{ { type = "raw_script", text = 5 } }"#,
        r#"{ { type = "spot", actor = { name = "a" }, spot = "abc" }, { type = "actor", actor = { name = "a" }, tokens = {} } }"#,
        r#"{ { type = "actor", actor = { name = "a" }, tokens = { { type = "choice", display = 1, target = "x" } } } }"#,
        r#"{ { type = "actor", actor = { name = "a" }, tokens = { true } } }"#,
        r#"{ { type = "actor", actor = { name = "a" }, tokens = { { type = "talk", text = {} } } } }"#,
        r#"{ { type = "actor", actor = { name = "a" } } }"#,
        r#"{ { type = "actor", actor = true, tokens = {} } }"#,
        r#"{ { type = "spot", actor = { name = "a" }, spot = true }, { type = "actor", actor = { name = "a" }, tokens = {} } }"#,
    ] {
        both_fail(
            &lua,
            &format!("return function() return {body}, nil, {{}}, NEW_LOOK() end"),
        );
    }
}

#[test]
fn known_units_and_reread_give_same_build_as_legacy() {
    let lua = lua();
    lua.load("USE_REAL_TALK()").exec().unwrap();
    let pieces = [
        "あ",
        "漢",
        "a",
        "。",
        "、",
        "！",
        "…",
        r"\s[5]",
        r"\s[今",
        r"\s[10]",
        r"\![bind,服,上着,1]",
        r"\![bind,服,,0]",
        r"\![bind-noevent,髪,長い]",
        r"\c",
        r"\x",
        r"\",
        r"\\",
        r"\_?\s[3]\_?",
        r"\p[1]",
        r"\0",
        r"\1",
        r"\h",
        r"\u",
        r"\i[2]",
        r"\![raise,OnX]",
        r"\_w[100]",
        "[",
        "]",
        r"\n",
        r"\_l[10,0]",
        r"\![enter,nouserbreakmode]",
        r"\![set,scaling,50]",
    ];
    let make: Function = lua
            .load(
                r#"return function()
                    local s = { name = "さくら", font = FONT, budoux = BUDOUX }
                    local k = { name = "うにゅう" }
                    local tokens = {}
                    for i, t in ipairs(CASE) do
                        tokens[i] = { type = (i % 3 == 0) and "sakura_script" or "talk", text = t }
                    end
                    local config = { line_newlines = LINE_NEWLINES, no_wait = NO_WAIT }
                    return {
                        { type = "spot", actor = s, spot = 0 }, { type = "spot", actor = k, spot = 1 },
                        { type = "actor", actor = s, tokens = tokens },
                        { type = "actor", actor = k, tokens = { { type = "talk", text = CASE[1] } } },
                        { type = "actor", tokens = { { type = "talk", text = CASE[#CASE] } } },
                        { type = "actor", actor = s, tokens = { { type = "talk", text = CASE[#CASE] } } },
                    }, config, {}, NEW_LOOK()
                end"#,
            )
            .eval()
            .unwrap();
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed as usize
    };
    let g = lua.globals();
    let (mut compared, mut failed) = (0, 0);
    for case in 0..240 {
        let texts: Vec<String> = (0..1 + next() % 4)
            .map(|_| {
                (0..next() % 8)
                    .map(|_| pieces[next() % pieces.len()])
                    .collect()
            })
            .collect();
        g.set("CASE", texts.clone()).unwrap();
        g.set("FONT", (case % 2 == 0).then_some(r"\f[color,red]"))
            .unwrap();
        let budoux = (case % 3 == 0).then(|| vec![4, 6, 40]);
        g.set("BUDOUX", budoux).unwrap();
        g.set("LINE_NEWLINES", (case % 5 == 1).then_some(1.0))
            .unwrap();
        g.set("NO_WAIT", case % 7 == 2).unwrap();
        let want = run_legacy(&lua, &make);
        let known = run_rust_with(&lua, &make, false);
        let reread = run_rust_with(&lua, &make, true);
        match want {
            Ok(want) => {
                compared += 1;
                assert_eq!(known, Ok(want.clone()), "known path differs: {texts:?}");
                assert_eq!(reread, Ok(want), "reread path differs: {texts:?}");
            }
            Err(_) => {
                failed += 1;
                assert!(known.is_err() && reread.is_err(), "{texts:?}");
            }
        }
    }
    assert!(compared > 200, "compared {compared}, failed {failed}");
}

#[test]
fn real_talk_remembers_units_and_passthrough_changes_nothing() {
    let lua = lua();
    let st = state();
    let mut real = RealTalk::new(&lua, &st, &mut BuildBufs::default()).unwrap();
    let actor: Value = lua.load(r#"return { name = "a" }"#).eval().unwrap();
    let mut run = |text: &[u8], passthrough: bool| {
        let mut column = ColumnState {
            line: 2.5,
            width: 3,
            ..ColumnState::default()
        };
        let mut concerns = Vec::new();
        let mut out = Vec::new();
        let known = real
            .convert(
                &lua,
                TalkIn {
                    actor: &actor,
                    text: Some(text),
                    column: &mut column,
                    line_ends: &[],
                    no_wait: false,
                    passthrough,
                    concerns: &mut concerns,
                    forget_actors: false,
                },
                &mut out,
            )
            .unwrap();
        (known, concerns, out, column)
    };

    let text = r"あ\s[5]い\c\![bind,服,上,1]".as_bytes();
    let (known, concerns, out, column) = run(text, false);
    assert!(known);
    let units: Vec<(&[u8], Concern)> = concerns
        .iter()
        .map(|(r, c)| (&text[r.clone()], *c))
        .collect();
    let want: [(&[u8], Concern); 3] = [
        (br"\s[5]", Concern::Look),
        (br"\c", Concern::Clear),
        (r"\![bind,服,上,1]".as_bytes(), Concern::Look),
    ];
    assert_eq!(units, want);
    assert!(
        out.starts_with("あ".as_bytes()),
        "{:?}",
        String::from_utf8_lossy(&out)
    );
    assert_eq!(column.line, 1.0);

    // 単独の `\` は足したウェイトとつながるので、覚えた単位を使わせない
    let (known, _, _, column) = run(r"あ\".as_bytes(), false);
    assert!(!known);
    assert_eq!((column.line, column.width), (2.0, 6));

    let raw = b"\xff\\s[1]\\c";
    let (known, concerns, out, column) = run(raw, true);
    assert!(!known);
    assert!(concerns.is_empty());
    assert_eq!(out, raw);
    assert_eq!((column.line, column.width), (2.5, 3));
}

#[test]
fn talk_style_and_cues_with_real_talk_match_legacy() {
    let lua = lua();
    lua.load("USE_REAL_TALK()").exec().unwrap();
    let out = same_as_legacy(
        &lua,
        r#"return function()
                local s = { name = "さくら", font = "\\f[color,red]", script_wait_normal = 80 }
                local k = { name = "うにゅう", budoux = { 6, 6, 40 } }
                local function cue(target)
                    return { type = "cue", def = { name = "合図", head = { "raise" }, remain = false },
                        target = target, args = { "x" } }
                end
                return {
                    { type = "spot", actor = s, spot = 0 },
                    { type = "spot", actor = k, spot = 1 },
                    { type = "actor", actor = s, tokens = {
                        { type = "talk", text = "こんにちは。\\s[5]今日は\\cいい天気。" },
                        cue("OnA"), { type = "talk", text = "\\![bind,服,上,1]あ、い" },
                    } },
                    { type = "actor", actor = k, tokens = {
                        { type = "talk", text = "今日はいい天気ですね。\\s[11]" },
                        { type = "talk", text = "\\x続き" },
                    } },
                    { type = "actor", actor = s, tokens = { { type = "talk", text = "\\c\\s[6]ふう。" } } },
                }, nil, {}, NEW_LOOK()
            end"#,
    );
    assert!(out.contains(r"\c\f[color,red]"), "{out}");
    assert!(out.contains("OnA"), "{out}");
    assert!(out.contains(r"\_w["), "{out}");
}

/// 旧版と内部用の組み立てを Lua から呼び、戻り値と書き換わった表が同じことを確かめる
fn internal_same_as_legacy(lua: &Lua, src: &str) -> String {
    let make: Function = lua.load(src).eval().unwrap();
    let run: Function = lua.globals().get("RUN").unwrap();
    let got = |which: &str| {
        run.call::<mlua::LuaString>((which, &make))
            .unwrap()
            .to_string_lossy()
    };
    let want = got("legacy");
    assert_eq!(got("rust"), want, "{src}");
    want
}

const CUE: &str = r#"
        function CUE(name, known, args, remain)
            return { type = "cue", def = { name = name, head = { name }, remain = remain or false,
                known = known, target_rule = "none" }, args = args }
        end
    "#;

#[test]
fn internal_build_from_lua_rewrites_tables_like_legacy() {
    let lua = lua();
    lua.load(CUE).exec().unwrap();
    let groups = r#"
            local s = { name = "さくら", font = "\\f[bold,1]" }
            local k = { name = "うにゅう" }
            local groups = {
                { type = "spot", actor = s, spot = 0 },
                { type = "spot", actor = k, spot = 1 },
                { type = "actor", actor = s, tokens = {
                    { type = "talk", text = "あ\\s[5]い\\![bind,服,上着,1]" }, CUE("曲", "曲", { "a" }, true),
                    { type = "talk", text = "う" }, { type = "newline", n = 1.5 },
                } },
                { type = "actor", actor = k, tokens = { { type = "surface", id = 11 }, { type = "talk", text = "え" } } },
                { type = "actor", actor = { name = "通行人" }, tokens = { { type = "talk", text = "お" } } },
            }"#;
    for tail in [
        "groups, { cue = require('pasta.shiori.cue_render').new({ instant = false }), line_newlines = 1 }, {}, NEW_LOOK()",
        "groups, { cue = require('pasta.shiori.cue_render').new() }, { ['さくら'] = 1 }, NEW_LOOK()",
        "groups, {}, nil, nil",
        "groups",
        "{ { type = 'spot', actor = { name = 'a' }, spot = 2 }, CUE('合図', nil, { 'x' }) }, { cue = require('pasta.shiori.cue_render').new() }, {}, NEW_LOOK()",
        "{}, { cue = require('pasta.shiori.cue_render').new() }, nil, NEW_LOOK()",
    ] {
        let out = internal_same_as_legacy(
            &lua,
            &format!("return function() {groups}\nreturn {tail} end"),
        );
        assert!(out.starts_with("true\n"), "{out}");
    }
    lua.load("USE_REAL_TALK()").exec().unwrap();
    let out = internal_same_as_legacy(
        &lua,
        &format!(
            "return function() {groups}\nreturn groups, {{ cue = require('pasta.shiori.cue_render').new() }}, {{}}, NEW_LOOK() end"
        ),
    );
    assert!(out.contains("cue_seen=boolean:true"), "{out}");
    assert!(out.contains("cue_only=boolean:false"), "{out}");
    assert!(out.contains("通行人"), "{out}");

    // 途中の Lua のエラーでも、それまでの見た目の記録は書き戻す
    let out = internal_same_as_legacy(
        &lua,
        r#"return function()
                local s = { name = "さくら" }
                return {
                    { type = "spot", actor = s, spot = 0 },
                    { type = "actor", actor = s, tokens = { { type = "talk", text = "\\s[7]あ" } } },
                    { type = "actor", actor = s, tokens = { { type = "raw_script", text = 5 } } },
                }, { cue = require('pasta.shiori.cue_render').new() }, {}, NEW_LOOK()
            end"#,
    );
    assert!(out.starts_with("false\n<error>"), "{out}");
    assert!(out.contains("surface=string:7"), "{out}");
}

#[test]
fn internal_build_returns_three_values_and_warnings() {
    let lua = lua();
    let (out, w, e): (mlua::LuaString, Vec<String>, Value) = lua
            .load(
                r#"return require("@pasta_sakura_script")._internal.build({
                    { type = "actor", actor = { name = "誰" }, tokens = { { type = "talk", text = "あ" } } },
                }, nil, nil, nil, ENV())"#,
            )
            .eval()
            .unwrap();
    assert_eq!(out.to_str().unwrap(), r"\p[0]あ\e");
    assert_eq!(w, ["actor_spots fallback: '誰' -> spot=0"]);
    assert!(e.is_nil());
}

#[test]
fn author_function_sees_written_tables_and_its_changes_are_read_back() {
    let lua = lua();
    lua.load(CUE).exec().unwrap();
    lua.load("USE_REAL_TALK()").exec().unwrap();
    lua.load(
        r#"
            require("pasta.cue").define_format("効果音", function(c)
                SEEN[#SEEN + 1] = DUMP(LOOK)
                SEEN[#SEEN + 1] = DUMP(c.spots)
                if MODE == "throw" then error(THROWN) end
                for key in pairs(LOOK) do LOOK[key] = nil end
                for key, v in pairs(NEW_LOOK()) do LOOK[key] = v end
                K.surface = 77
                K.font = "\\f[italic,1]"
                S.script_wait_normal = 300
                return "\\![sound,play,x]"
            end)
            "#,
    )
    .exec()
    .unwrap();
    let src = r#"return function()
            S = { name = "さくら", script_wait_normal = 80 }
            K = { name = "うにゅう" }
            LOOK = NEW_LOOK()
            return {
                { type = "spot", actor = S, spot = 0 },
                { type = "spot", actor = K, spot = 1 },
                { type = "actor", actor = S, tokens = { { type = "talk", text = "あ\\s[5]いう。" } } },
                { type = "actor", actor = K, tokens = { { type = "talk", text = "え\\s[11]" } } },
                { type = "actor", actor = S, tokens = {
                    { type = "talk", text = "かき。" }, CUE("効果音", "効果音", { "e" }), { type = "talk", text = "くけ。" },
                } },
                { type = "actor", actor = K, tokens = { { type = "talk", text = "こ\\c" } } },
                { type = "actor", actor = S, tokens = { { type = "talk", text = "さし。" } } },
            }, { cue = require('pasta.shiori.cue_render').new() }, {}, LOOK
        end"#;
    lua.load("MODE = nil").exec().unwrap();
    let out = internal_same_as_legacy(&lua, src);
    assert!(out.contains(r"\p[1]\s[77]\f[default]\f[italic,1]"), "{out}");
    assert!(out.contains(r"\![sound,play,x]"), "{out}");
    assert!(out.contains("surface=string:11"), "{out}");

    lua.load("MODE = 'throw'").exec().unwrap();
    let out = internal_same_as_legacy(&lua, src);
    assert!(out.starts_with("false\n<thrown>"), "{out}");
    assert!(out.contains("surface=string:11"), "{out}");
}

#[test]
fn speaks_and_last_choice_timeout_match_legacy() {
    let lua = lua();
    lua.load(
            r#"
            local I = require("@pasta_sakura_script")._internal
            local function talk(t) return { type = "talk", text = t } end
            local tm1, tm2 = { type = "choice_timeout", ms = 1 }, { type = "choice_timeout", ms = 2 }
            local cases = {
                {},
                { "s", { type = "raw_script", text = "あ" } },
                { { type = "actor", tokens = { talk("\\s[5]"), talk(nil), { type = "sakura_script", text = "あ" } } } },
                { { type = "actor", tokens = { talk("\\s[5]い") } } },
                { { type = "actor", tokens = { talk(12) } } },
                { { type = "actor", tokens = { "x", talk({}) } } },
                { { type = "actor" }, { type = "actor", tokens = { tm1, { type = "choice" } } } },
                { { type = "actor", tokens = { tm1 } } },
                { { type = "actor", tokens = { tm1, { type = "choice" }, tm2 } }, { type = "actor", tokens = { talk("あ") } } },
            }
            for i, g in ipairs(cases) do
                assert(I.speaks(g) == LEGACY.speaks(g), "speaks " .. i)
                assert(I.last_choice_timeout(g) == LEGACY.last_choice_timeout(g), "timeout " .. i)
            end
            assert(I.last_choice_timeout(cases[9]) == tm2)
            for _, g in ipairs({ { 5 }, { { type = "actor", tokens = { true } } } }) do
                assert(not pcall(LEGACY.speaks, g) and not pcall(I.speaks, g))
                assert(not pcall(LEGACY.last_choice_timeout, g) and not pcall(I.last_choice_timeout, g))
            end
            "#,
        )
        .exec()
        .unwrap();
}

#[test]
fn buffers_are_reused_across_builds_and_nested_builds_work() {
    let lua = lua();
    lua.load(CUE).exec().unwrap();
    lua.load(
            r#"
            local I = require("@pasta_sakura_script")._internal
            require("pasta.cue").define_format("効果音", function()
                return I.build({ { type = "actor", actor = { name = "内" }, tokens = { { type = "talk", text = "中" } } } },
                    nil, { ["内"] = 3 }, nil, ENV())
            end)
            local groups = { { type = "actor", actor = { name = "外" }, tokens = {
                { type = "talk", text = "前" }, CUE("効果音", "効果音", {}), { type = "talk", text = "後" },
            } } }
            for _ = 1, 3 do
                local out = I.build(groups, nil, { ["外"] = 0 }, nil, ENV())
                assert(out == "\\p[0]前\\p[3]中\\e後\\e", out)
            end
            "#,
        )
        .exec()
        .unwrap();
}

#[test]
fn actor_index_function_is_not_called() {
    let lua = lua();
    let actor: Value = lua
        .load(r#"return setmetatable({}, { __index = function() error("called") end })"#)
        .eval()
        .unwrap();
    let k = build_keys(&lua).unwrap();
    assert_eq!(actor_field(&actor, &k.name, &k.index).unwrap(), Value::Nil);
}

#[test]
fn empty_groups_give_only_e_like_legacy() {
    let lua = lua();
    let out = same_as_legacy(&lua, "return function() return {}, nil, {}, NEW_LOOK() end");
    assert_eq!(out, r"\e");
}

#[test]
fn line_end_waits_and_column_handoff_with_real_talk_match_legacy() {
    let lua = lua();
    lua.load("USE_REAL_TALK()").exec().unwrap();
    let out = same_as_legacy(
        &lua,
        r#"return function()
                local s = { name = "さくら", budoux = { 8 } }
                local k = { name = "うにゅう", budoux = { 8 } }
                return {
                    { type = "spot", actor = s, spot = 0 },
                    { type = "spot", actor = k, spot = 1 },
                    { type = "actor", actor = s, tokens = {
                        { type = "talk", text = "一行目。", seams = { 1 } },
                        { type = "talk", text = "二行目です、", seams = { 1 } },
                        { type = "sakura_script", text = "\\_w[100]" },
                        { type = "talk", text = "三。", seams = { 1 } },
                    } },
                    { type = "actor", actor = k, tokens = { { type = "talk", text = "やあ。", seams = { 1 } } } },
                    { type = "actor", actor = s, tokens = {
                        { type = "talk", text = "戻った。", seams = { 1 } }, { type = "newline", n = 1 },
                        { type = "talk", text = "長い長い台詞ですね。", seams = { 1 } },
                    } },
                }, { line_newlines = 1.8, spot_newlines = 1.5 }, {}, NEW_LOOK()
            end"#,
    );
    assert!(out.starts_with(r"\p[0]一行目。"), "{out}");
    assert!(out.contains(r"\n[180]"), "{out}");
    assert!(out.contains(r"\p[1]やあ。"), "{out}");
    assert!(out.contains(r"\p[0]\n[150]"), "{out}");
    assert!(out.contains(r"一行目。\_w[950]\n[180]"), "{out}");
    assert!(out.ends_with(r"\e"), "{out}");
}

/// Lua の版の `talk_to_script` を `text:gsub("%.", ".\\_w[950]")` に差し替えたのと同じ変換
fn wait_after_dots(_: &Lua, t: TalkIn<'_>, out: &mut Vec<u8>) -> mlua::Result<bool> {
    for &b in t.text.unwrap_or_default() {
        out.push(b);
        if b == b'.' {
            out.extend_from_slice(br"\_w[950]");
        }
    }
    Ok(false)
}

fn build_with(lua: &Lua, src: &str, convert: &mut Convert) -> Vec<u8> {
    let (groups, config, spots, look): (Table, Table, Table, Table) = lua.load(src).eval().unwrap();
    let env = BuildEnv::from_table(&lua.load("return ENV()").eval().unwrap()).unwrap();
    let mut b = Build::new(
        lua,
        Some(&config),
        spots,
        &look,
        &env,
        &mut BuildBufs::default(),
    )
    .unwrap();
    let r = b.run(&groups, convert);
    assert!(b.finish(r).unwrap().is_none());
    b.out.buf.clone()
}

#[test]
fn failure_notation_does_not_go_through_talk_conversion() {
    let lua = lua();
    const NOTE: &str = "Call失敗：var.未代入 が nil";
    lua.globals().set("NOTE", NOTE).unwrap();
    let head = r#"
            local I = require("@pasta_sakura_script")._internal
            local note = { type = "raw_script", text = require("pasta.failure").format(NOTE) }
            local s = { name = "さくら" }
        "#;
    let out = build_with(
        &lua,
        &format!(
            r#"{head}
                return I.group({{ {{ type = "talk", actor = s, text = "あ." }}, note,
                    {{ type = "talk", actor = s, text = "い" }} }}), {{}}, {{ ["さくら"] = 0 }}, NEW_LOOK()"#
        ),
        &mut wait_after_dots,
    );
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(r"\p[0]あ.\_w[950]【{NOTE}】い\e")
    );
    let out = build_with(
        &lua,
        &format!("{head}\nreturn I.group({{ note }}), {{}}, {{}}, NEW_LOOK()"),
        &mut wait_after_dots,
    );
    assert_eq!(String::from_utf8(out).unwrap(), format!(r"【{NOTE}】\e"));
}

fn talk_column(
    lua: &Lua,
    real: &mut RealTalk,
    actor: &Value,
    unit: &str,
    start: ColumnState,
) -> ColumnState {
    let mut column = start;
    real.convert(
        lua,
        TalkIn {
            actor,
            text: Some(unit.as_bytes()),
            column: &mut column,
            line_ends: &[],
            no_wait: false,
            passthrough: false,
            concerns: &mut Vec::new(),
            forget_actors: false,
        },
        &mut Vec::new(),
    )
    .unwrap();
    column
}

#[test]
fn column_move_classification_agrees_with_talk_conversion() {
    use crate::sakura_script::tag::{ColumnMove, column_move_of};
    let lua = lua();
    let st = state();
    let mut real = RealTalk::new(&lua, &st, &mut BuildBufs::default()).unwrap();
    let actor: Value = lua
        .load("return { budoux = { 40 }, budoux_jump = { 6 } }")
        .eval()
        .unwrap();
    let units = [
        r"\n",
        r"\n[180]",
        r"\n[half]",
        r"\c",
        r"\_l[-295,0]",
        r"\c[line,1]",
        r"\x",
        r"\x[noclear]",
        r"\_q",
        r"\_w[50]",
        r"\s[1]",
        r"\0",
        r"\p[1]",
        r"\b[2]",
        r"\\",
        r"\%",
        r"\_?\n\_?",
        r"\_!\c\_!",
    ];
    for start_jump in [false, true] {
        for unit in units {
            let u = unit.as_bytes();
            let m = column_move_of(&u[..tag_at(u, 0).next]);
            let start = ColumnState {
                line: 3.0,
                jump: start_jump,
                ..ColumnState::default()
            };
            let c = talk_column(&lua, &mut real, &actor, unit, start);
            let (line, jump) = match m {
                Some(ColumnMove::Next) => (4.0, start_jump),
                Some(ColumnMove::First) => (1.0, false),
                Some(ColumnMove::Jump) => (1.0, true),
                None => (3.0, start_jump),
            };
            assert_eq!((c.line, c.jump), (line, jump), "{unit} jump={start_jump}");
        }
    }
}

#[test]
fn next_and_first_column_agree_with_talk_conversion() {
    let lua = lua();
    let st = state();
    let mut real = RealTalk::new(&lua, &st, &mut BuildBufs::default()).unwrap();
    let actors: Vec<Value> = [
        "nil",
        "{ budoux = { 4 } }",
        "{ budoux = { 4, 8 }, budoux_jump = { 6 } }",
    ]
    .iter()
    .map(|a| lua.load(format!("return {a}")).eval().unwrap())
    .collect();
    let starts = [(1, 0, false), (2, 7, true), (5, 13, false), (3, 0, true)];
    // None は first_column、数は next_column の n
    let cases = [
        (r"\n", Some(1.0)),
        (r"\n[180]", Some(1.0)),
        (r"\n\n", Some(2.0)),
        (r"\c", None),
    ];
    for actor in &actors {
        for (line, width, jump) in starts {
            let start = ColumnState {
                line: line as f64,
                width,
                jump,
                ..ColumnState::default()
            };
            for (unit, n) in cases {
                let mut by_builder = start;
                match n {
                    Some(n) => bt::next_column(&mut by_builder, n),
                    None => bt::first_column(&mut by_builder),
                }
                let by_talk = talk_column(&lua, &mut real, actor, unit, start);
                assert_eq!(
                    (by_talk.line, by_talk.width, by_talk.jump),
                    (by_builder.line, by_builder.width, by_builder.jump),
                    "{unit} {start:?}"
                );
            }
        }
    }
}

const IDENT: &str = r#"
        -- 呼ぶ前と後で、スポットの表・記録の表・記録の spots・spots[0]・spots[0].binds・cue の pending が同じ表か
        function IDENT(which, make)
            local groups, config, spots, look = make()
            require("pasta.shiori.appearance").observe(look, { name = "さくら" }, 0, "\\s[5]\\![bind,服,上着,1]")
            local function refs()
                local sp = look.spots
                local s0 = sp and sp[0]
                return { spots, look, sp or false, s0 or false, s0 and s0.binds or false, config.cue.pending }
            end
            local before = refs()
            local ok = pcall(function()
                if which == "legacy" then return LEGACY.build(groups, config, spots, look) end
                return require("pasta.shiori.build_env").finish(
                    SAKURA_INTERNAL.build(groups, config, spots, look, ENV()))
            end)
            assert(ok)
            local after = refs()
            local out = {}
            for i = 1, #before do
                out[i] = (not after[i] and "gone") or (before[i] == after[i] and "same") or "new"
            end
            return table.concat(out, ",")
        end
        SAKURA_INTERNAL = require("@pasta_sakura_script")._internal
    "#;

#[test]
fn tables_stay_the_same_or_are_new_like_legacy() {
    let lua = lua();
    lua.load(CUE).exec().unwrap();
    lua.load(IDENT).exec().unwrap();
    let ident: Function = lua.globals().get("IDENT").unwrap();
    for (tokens, want) in [
        (
            r#"{ type = "actor", actor = s, tokens = {
                    { type = "talk", text = "\\s[6]\\![bind,服,上着,0]え" }, CUE("曲", "曲", { "a" }, true),
                    { type = "talk", text = "\\![bind,服,下着,1]" } } }, { type = "clear_spot" }"#,
            "same,same,same,same,same,same",
        ),
        (
            r#"{ type = "actor", actor = s, tokens = { { type = "talk", text = "\\![bind,服,\"x\"]" } } }"#,
            "same,same,same,same,new,same",
        ),
        (
            r#"{ type = "actor", actor = s, tokens = { { type = "talk", text = "あ\\1い" } } }"#,
            "same,same,new,gone,gone,same",
        ),
        (
            r#"{ type = "raw_script", text = "\\s[1]" }"#,
            "same,same,new,gone,gone,same",
        ),
    ] {
        let make: Function = lua
            .load(format!(
                r#"return function()
                        local s = {{ name = "さくら" }}
                        return {{ {{ type = "spot", actor = s, spot = 0 }}, {tokens} }},
                            {{ cue = require('pasta.shiori.cue_render').new() }}, {{}}, NEW_LOOK()
                    end"#
            ))
            .eval()
            .unwrap();
        let legacy: String = ident.call(("legacy", &make)).unwrap();
        let rust: String = ident.call(("rust", &make)).unwrap();
        assert_eq!(rust, legacy, "{tokens}");
        assert_eq!(rust, want, "{tokens}");
    }
}

#[test]
fn link_stays_apart_from_neighbouring_talk_in_output() {
    let lua = lua();
    const LINK: &str = r"\_a[散歩]お散歩\_a";
    for (tokens, want) in [
        (r#"link, talk("[注]")"#, format!(r"{LINK}\_w[0][注]")),
        (
            r#"link, talk(""), talk("[注]")"#,
            format!(r"{LINK}\_w[0][注]"),
        ),
        (
            r#"link, silent, talk("[注]")"#,
            format!(r"{LINK}\_w[0][注]"),
        ),
        (
            r#"link, silent, talk(""), silent, talk("[注]")"#,
            format!(r"{LINK}\_w[0][注]"),
        ),
        (r#"talk("a\\"), link"#, format!(r"a\\{LINK}")),
        (r#"talk("a\\"), silent, link"#, format!(r"a\\{LINK}")),
        (
            r#"talk("a\\"), silent, link, silent, talk("[注]")"#,
            format!(r"a\\{LINK}\_w[0][注]"),
        ),
        (
            r#"talk("a\\"), { type = "surface", id = 1 }, link"#,
            format!(r"a\\\s[1]{LINK}"),
        ),
        (
            r#"link, nobody(talk("[注]"))"#,
            format!(r"{LINK}\_w[0][注]"),
        ),
        (
            r#"link, nobody(talk("")), talk("[注]")"#,
            format!(r"{LINK}\_w[0][注]"),
        ),
        (
            r#"link, { type = "clear_spot" }, nobody(talk("[注]"))"#,
            format!(r"{LINK}\_w[0][注]"),
        ),
        (r#"talk("a\\"), nobody(link)"#, format!(r"a\\{LINK}")),
        (
            r#"talk("a\\"), nobody(talk("")), link"#,
            format!(r"a\\{LINK}"),
        ),
        (
            r#"talk("a\\"), { type = "clear_spot" }, nobody(link)"#,
            format!(r"a\\{LINK}"),
        ),
    ] {
        let make: Function = lua
                .load(format!(
                    r#"return function()
                        local s = {{ name = "さくら" }}
                        local function talk(text) return {{ type = "talk", actor = s, text = text }} end
                        local link = talk("お散歩")
                        link.link = {{ target = "散歩" }}
                        local function nobody(t) t.actor = nil return t end
                        local silent = {{ type = "cue", args = {{ "a" }},
                            def = {{ name = "合図", head = {{ "play" }}, remain = false }} }}
                        local I = require("@pasta_sakura_script")._internal
                        return I.group({{ {tokens} }}), nil, {{ ["さくら"] = 0 }}, NEW_LOOK()
                    end"#
                ))
                .eval()
                .unwrap();
        for reread in [false, true] {
            let out = run_rust_with(&lua, &make, reread).unwrap().0;
            assert_eq!(
                String::from_utf8(out).unwrap(),
                format!(r"\p[0]{want}\e"),
                "{tokens}"
            );
        }
    }
}
