use super::*;
use mlua::Function;

const MAKE_CUE: &str = r#"
        local KNOWN = {
            ["曲"] = { true, "none" }, ["環境音"] = { true, "none" }, ["効果音"] = { false, "none" },
            ["音量"] = { true, "none" }, ["待つ"] = { false, "none" }, ["クリック待ち"] = { false, "none" },
            ["位置"] = { true, "actor" }, ["重ね順"] = { true, "actor" }, ["大きさ"] = { true, "actor" },
            ["透明度"] = { true, "actor" }, ["舞台"] = { true, "none" }, ["転換"] = { false, "none" },
        }
        return function(name, target, args, extra)
            extra = extra or {}
            local k = KNOWN[name]
            local def
            if k then
                def = { name = name, head = { name }, remain = k[1], known = name, target_rule = k[2] }
            else
                def = { name = name, head = extra.head or { name }, remain = extra.remain or false }
            end
            return { type = "cue", def = def, target = target, args = args or {},
                force = extra.force, quiet = extra.quiet }
        end
    "#;

struct Fx {
    lua: Lua,
    env: CueEnv,
    make: Function,
    warnings: Vec<Vec<u8>>,
}

fn fx_with(save: &str, balloon: bool) -> Fx {
    let lua = Lua::new();
    let save: Value = lua.load(format!("return {save}")).eval().unwrap();
    let env = CueEnv::new(
        Value::Table(lua.create_table().unwrap()),
        save,
        Value::Table(lua.create_table().unwrap()),
        balloon,
        Value::String(lua.create_string("対象のアクターが割り当てに無い").unwrap()),
        Some(lua.create_table().unwrap()),
        lua.globals().get("pcall").unwrap(),
    );
    let make = lua.load(MAKE_CUE).eval().unwrap();
    Fx {
        lua,
        env,
        make,
        warnings: Vec::new(),
    }
}

fn fx() -> Fx {
    fx_with("{}", true)
}

impl Fx {
    fn token(&self, src: &str) -> Table {
        let f: Function = self
            .lua
            .load(format!("return function(cue) return cue({src}) end"))
            .eval()
            .unwrap();
        f.call(&self.make).unwrap()
    }

    fn value(&self, src: &str) -> Value {
        self.lua.load(format!("return {src}")).eval().unwrap()
    }

    fn try_at(&mut self, ctx: &Table, src: &str, spots: &str, cur: &str) -> mlua::Result<String> {
        let token = self.token(src);
        let (spots, cur) = (self.value(spots), self.value(cur));
        match self.render_token(ctx, &token, &spots, &cur, &mut false)? {
            Rendered::Text(out) => Ok(String::from_utf8(out).unwrap()),
            Rendered::AuthorError(_) => panic!("author error"),
        }
    }

    fn render_token(
        &mut self,
        ctx: &Table,
        token: &Table,
        spots: &Value,
        cur: &Value,
        called_author: &mut bool,
    ) -> mlua::Result<Rendered> {
        render(
            &self.lua,
            &self.env,
            ctx,
            token,
            spots,
            cur,
            &mut self.warnings,
            called_author,
        )
    }

    fn define(&self, name: &str, src: &str) {
        let f: Function = self.lua.load(src).eval().unwrap();
        self.env.formats.as_ref().unwrap().raw_set(name, f).unwrap();
    }

    fn global<T: mlua::FromLua>(&self, name: &str) -> T {
        self.lua.globals().get(name).unwrap()
    }

    fn at(&mut self, ctx: &Table, src: &str, spots: &str, cur: &str) -> String {
        self.try_at(ctx, src, spots, cur).unwrap()
    }

    fn r(&mut self, ctx: &Table, src: &str) -> String {
        self.at(ctx, src, "nil", "nil")
    }

    fn ctx(&self) -> Table {
        new_ctx(&self.lua, true).unwrap()
    }

    fn pending_args(&self, ctx: &Table, key: &str) -> Option<Vec<String>> {
        let p: Table = ctx.raw_get("pending").unwrap();
        let v: Option<Table> = p.raw_get(key).unwrap();
        v.map(|v| {
            let args: Table = v.raw_get("args").unwrap();
            args.sequence_values::<String>()
                .map(Result::unwrap)
                .collect()
        })
    }
}

fn emitted(ctx: &Table) -> bool {
    ctx.raw_get("emitted").unwrap()
}

#[test]
fn new_ctx_has_lua_shape() {
    let f = fx();
    let ctx = new_ctx(&f.lua, false).unwrap();
    assert!(!ctx.raw_get::<bool>("instant").unwrap());
    assert!(!emitted(&ctx));
    assert!(ctx.raw_get::<bool>("cue_only").unwrap());
    assert!(!ctx.raw_get::<bool>("cue_seen").unwrap());
    assert_eq!(ctx.raw_get::<Table>("pending").unwrap().raw_len(), 0);
    assert!(f.ctx().raw_get::<bool>("instant").unwrap());
}

#[test]
fn generic_form_lists_head_target_args() {
    let mut f = fx();
    let ctx = f.ctx();
    assert_eq!(
        f.r(&ctx, r#""合図", "さくら", { "a" }"#),
        r"\![合図,さくら,a]"
    );
    assert!(emitted(&ctx));
    assert_eq!(f.r(&ctx, r#""合図""#), r"\![合図]");
    assert_eq!(
        f.r(&ctx, r#""揺れ", nil, { "3" }, { head = { "shake", "x" } }"#),
        r"\![shake,x,3]"
    );
    assert_eq!(
        f.r(&ctx, r#""x", "a,b", { "x]y", '"q"' }"#),
        r#"\![x,"a,b",x\]y,"""q"""]"#
    );
    assert_eq!(
        f.r(&ctx, r#""クリック待ち", nil, { "5" }"#),
        r"\![クリック待ち,5]"
    );
    assert!(f.try_at(&ctx, r#""x", nil, { 5 }"#, "nil", "nil").is_err());
}

#[test]
fn instant_cues_are_dropped_when_ctx_is_not_instant() {
    let mut f = fx();
    let ctx = new_ctx(&f.lua, false).unwrap();
    assert_eq!(f.r(&ctx, r#""合図""#), "");
    assert_eq!(f.r(&ctx, r#""待つ", nil, { "500" }"#), "");
    assert_eq!(f.r(&ctx, r#""効果音", nil, { "a.wav" }"#), "");
    assert!(!emitted(&ctx));
    assert_eq!(
        f.r(
            &ctx,
            r#""bind", nil, { "1" }, { head = { "bind" }, remain = true }"#
        ),
        r"\![bind,1]"
    );
    assert!(emitted(&ctx));
}

#[test]
fn same_value_is_skipped_and_pending_updated() {
    let mut f = fx();
    let ctx = f.ctx();
    let bind = |t: &str, a: &str, extra: &str| {
        format!(r#""bind", {t}, {a}, {{ head = {{ "bind" }}, remain = true{extra} }}"#)
    };
    assert_eq!(
        f.r(&ctx, &bind(r#""さくら""#, r#"{ "1" }"#, "")),
        r"\![bind,さくら,1]"
    );
    assert_eq!(f.r(&ctx, &bind(r#""さくら""#, r#"{ "1" }"#, "")), "");
    assert_eq!(
        f.r(&ctx, &bind(r#""さくら""#, r#"{ "2" }"#, "")),
        r"\![bind,さくら,2]"
    );
    assert_eq!(f.pending_args(&ctx, "bind@さくら"), Some(vec!["2".into()]));
    let p: Table = ctx
        .raw_get::<Table>("pending")
        .unwrap()
        .raw_get("bind@さくら")
        .unwrap();
    assert_eq!(p.raw_get::<String>("target").unwrap(), "さくら");
    assert_eq!(
        p.raw_get::<Table>("head")
            .unwrap()
            .raw_get::<String>(1)
            .unwrap(),
        "bind"
    );
    assert!(p.raw_get::<Value>("actor").unwrap().is_nil());
    assert_eq!(
        f.r(&ctx, &bind(r#""さくら""#, r#"{ "2" }"#, ", force = true")),
        r"\![bind,さくら,2]"
    );
    assert_eq!(f.r(&ctx, &bind("nil", "{}", "")), r"\![bind]");
    assert_eq!(f.pending_args(&ctx, "bind@"), Some(vec![]));
    assert_eq!(f.r(&ctx, &bind("nil", "{}", "")), "");

    let committed: Table = f.lua.load(r#"return { ["bind@うにゅう"] = { head = { "bind" }, target = "うにゅう", args = { "1" } } }"#).eval().unwrap();
    f.env.cue_state = Value::Table(committed.clone());
    let ctx = f.ctx();
    assert_eq!(f.r(&ctx, &bind(r#""うにゅう""#, r#"{ "1" }"#, "")), "");
    assert_eq!(
        f.r(&ctx, &bind(r#""うにゅう""#, r#"{ "3" }"#, "")),
        r"\![bind,うにゅう,3]"
    );
    let kept: Table = committed.raw_get("bind@うにゅう").unwrap();
    assert_eq!(
        kept.raw_get::<Table>("args")
            .unwrap()
            .raw_get::<String>(1)
            .unwrap(),
        "1"
    );

    let ctx = f.ctx();
    assert_eq!(f.r(&ctx, r#""合図", nil, { "1" }"#), r"\![合図,1]");
    assert_eq!(f.r(&ctx, r#""合図", nil, { "1" }"#), r"\![合図,1]");
    assert!(
        ctx.raw_get::<Table>("pending")
            .unwrap()
            .pairs::<Value, Value>()
            .next()
            .is_none()
    );
}

#[test]
fn quiet_only_sets_pending() {
    let mut f = fx();
    let ctx = f.ctx();
    assert_eq!(f.r(&ctx, r#""曲", nil, { "a" }, { quiet = true }"#), "");
    assert!(!emitted(&ctx));
    assert_eq!(f.pending_args(&ctx, "曲@"), Some(vec!["a".into()]));
    assert_eq!(f.r(&ctx, r#""曲", nil, { "a" }"#), "");
    assert_eq!(
        f.r(&ctx, r#""位置", "さくら", { "1", "2" }, { quiet = true }"#),
        ""
    );
    let p: Table = ctx
        .raw_get::<Table>("pending")
        .unwrap()
        .raw_get("位置@さくら")
        .unwrap();
    assert!(p.raw_get::<bool>("actor").unwrap());
}

#[test]
fn music_and_ambient_forms() {
    let mut f = fx();
    let ctx = f.ctx();
    assert_eq!(
        f.r(&ctx, r#""曲", nil, { "a.ogg" }"#),
        r"\![sound,loop,a.ogg]"
    );
    assert_eq!(
        f.r(&ctx, r#""曲", nil, { "b,c.ogg" }"#),
        r#"\![sound,stop,a.ogg]\![sound,loop,"b,c.ogg"]"#
    );
    assert_eq!(f.r(&ctx, r#""曲""#), r#"\![sound,stop,"b,c.ogg"]"#);
    assert_eq!(f.r(&ctx, r#""曲""#), "");

    assert_eq!(
        f.r(&ctx, r#""環境音", nil, { "雨", "風" }"#),
        r"\![sound,loop,雨]\![sound,loop,風]"
    );
    assert_eq!(f.r(&ctx, r#""環境音", nil, { "風", "雨" }"#), "");
    assert_eq!(
        f.pending_args(&ctx, "環境音@"),
        Some(vec!["雨".into(), "風".into()])
    );
    assert_eq!(
        f.r(&ctx, r#""環境音", nil, { "風", "虫" }"#),
        r"\![sound,stop,雨]\![sound,loop,虫]"
    );
    assert_eq!(
        f.r(&ctx, r#""環境音""#),
        r"\![sound,stop,風]\![sound,stop,虫]"
    );

    assert_eq!(
        f.r(&ctx, r#""効果音", nil, { "雷.wav" }"#),
        r"\![sound,play,雷.wav]"
    );
    assert_eq!(
        f.r(&ctx, r#""効果音", nil, { "雷.wav" }"#),
        r"\![sound,play,雷.wav]"
    );
}

#[test]
fn volumes_from_save_and_pending() {
    let mut f = fx_with(
        "{ pasta_volume_music = 50, pasta_volume_effect = 30 }",
        true,
    );
    let ctx = f.ctx();
    assert_eq!(
        f.r(&ctx, r#""曲", nil, { "a" }"#),
        r"\![sound,loop,a]\![sound,option,a,--volume=50]"
    );
    assert_eq!(
        f.r(&ctx, r#""効果音", nil, { "e" }"#),
        r"\![sound,play,e]\![sound,option,e,--volume=30]"
    );
    assert_eq!(
        f.r(&ctx, r#""環境音", nil, { "x" }"#),
        r"\![sound,loop,x]\![sound,option,x,--volume=30]"
    );
    assert_eq!(
        f.r(&ctx, r#""音量", nil, { "曲", "40" }"#),
        r"\![sound,option,a,--volume=40]"
    );
    assert_eq!(
        f.pending_args(&ctx, "音量@曲"),
        Some(vec!["曲".into(), "40".into()])
    );
    assert_eq!(
        f.r(&ctx, r#""曲", nil, { "b" }"#),
        r"\![sound,stop,a]\![sound,loop,b]\![sound,option,b,--volume=40]"
    );
    assert_eq!(
        f.r(&ctx, r#""音量", nil, { "効果音", "0x14" }"#),
        r"\![sound,option,x,--volume=20]"
    );
    assert_eq!(
        f.r(&ctx, r#""音量", nil, { "曲", "100" }"#),
        r"\![sound,option,b,--volume=100]"
    );
    assert_eq!(
        f.r(&ctx, r#""曲", nil, { "c" }"#),
        r"\![sound,stop,b]\![sound,loop,c]"
    );
    assert_eq!(f.r(&ctx, r#""音量", nil, { "声", "10" }"#), "");
    assert_eq!(
        f.r(&ctx, r#""音量", nil, { "曲", "2.5" }"#),
        r"\![sound,option,c,--volume=2.5]"
    );
    assert!(
        f.try_at(&ctx, r#""音量", nil, { "効果音", "abc" }"#, "nil", "nil")
            .is_err()
    );

    for save in [
        "{ pasta_volume_music = 150 }",
        "{ pasta_volume_music = '50' }",
        "{ pasta_volume_music = 0/0 }",
    ] {
        let mut f = fx_with(save, true);
        let ctx = f.ctx();
        assert_eq!(
            f.r(&ctx, r#""曲", nil, { "a" }"#),
            r"\![sound,loop,a]",
            "{save}"
        );
    }
    let mut f = fx_with("{ pasta_volume_music = 0 }", true);
    let ctx = f.ctx();
    assert_eq!(
        f.r(&ctx, r#""曲", nil, { "a" }"#),
        r"\![sound,loop,a]\![sound,option,a,--volume=0]"
    );
}

#[test]
fn wait_matches_lua_number_reading() {
    let mut f = fx();
    let ctx = f.ctx();
    for arg in [
        "'500'", "'1.5'", "'-3'", "'0x10'", "' 7 '", "'abc'", "nil", "12.9", "-0.5", "'1e3'",
        "'inf'", "'-inf'", "'nan'", "2^40", "2^63", "{}",
    ] {
        let got = f.r(&ctx, &format!(r#""待つ", nil, {{ {arg} }}"#));
        let want: String = f
                .lua
                .load(format!(
                    r#"local a = {arg}; return string.format("\\_w[%d]", math.max(0, math.floor(tonumber(a) or 0)))"#
                ))
                .eval()
                .unwrap();
        assert_eq!(got, want, "{arg}");
    }
}

const SPOTS: &str = r#"{ ["さくら"] = 0, ["うにゅう"] = 1 }"#;
const TAIL: &str = ",--base=screen,--base-offset=left.top,--move-offset=left.top]";

#[test]
fn spot_forms_and_scope_moves() {
    let mut f = fx();
    let ctx = f.ctx();
    assert_eq!(
        f.at(&ctx, r#""位置", "さくら", { "1200", "-8" }"#, SPOTS, "0"),
        format!(r"\![move,--X=1200,--Y=-8{TAIL}")
    );
    assert_eq!(
        f.at(&ctx, r#""位置", "さくら", { 1.5, 2 }"#, SPOTS, "0"),
        format!(r"\![move,--X=1.5,--Y=2{TAIL}")
    );
    assert_eq!(f.at(&ctx, r#""位置", "さくら""#, SPOTS, "0"), "");
    assert_eq!(f.pending_args(&ctx, "位置@さくら"), Some(vec![]));
    assert!(
        f.try_at(&ctx, r#""位置", "さくら", { "1" }"#, SPOTS, "0")
            .is_err()
    );
    assert_eq!(
        f.at(&ctx, r#""大きさ", "さくら", { "150" }"#, SPOTS, "0"),
        r"\![set,scaling,150]"
    );
    assert_eq!(
        f.at(&ctx, r#""大きさ", "さくら""#, SPOTS, "0"),
        r"\![set,scaling,100]"
    );
    assert_eq!(
        f.at(&ctx, r#""透明度", "さくら""#, SPOTS, "0"),
        r"\![set,alpha,100]"
    );
    assert_eq!(
        f.at(&ctx, r#""透明度", "うにゅう", { "50" }"#, SPOTS, "0"),
        r"\p[1]\![set,alpha,50]\p[0]"
    );
    assert_eq!(
        f.at(&ctx, r#""大きさ", "うにゅう", { "80" }"#, SPOTS, "nil"),
        r"\p[1]\![set,scaling,80]"
    );
    assert_eq!(
        f.at(&ctx, r#""透明度", "うにゅう", { "60" }"#, SPOTS, "1.0"),
        r"\![set,alpha,60]"
    );
    assert_eq!(
        f.at(&ctx, r#""位置", "さくら", { "0", "0" }"#, SPOTS, "1"),
        format!(r"\p[0]\![move,--X=0,--Y=0{TAIL}\p[1]")
    );
}

#[test]
fn zorder_sorts_by_number_then_spot() {
    let mut f = fx();
    let spots = r#"{ ["a"] = 0, ["b"] = 1, ["c"] = 2, ["d"] = 3 }"#;
    f.env.cue_state =
        f.value(r#"{ ["重ね順@b"] = { args = { "5" } }, ["重ね順@c"] = { args = { "x" } } }"#);
    let ctx = f.ctx();
    f.r(&ctx, r#""重ね順", "d", { "7" }, { quiet = true }"#);
    assert_eq!(
        f.at(&ctx, r#""重ね順", "a", { "-0" }"#, spots, "0"),
        r"\![reset,zorder]\![set,zorder,3,1,0,2]"
    );
    assert_eq!(
        f.at(&ctx, r#""重ね順", "c", { "9" }"#, spots, "0"),
        r"\![reset,zorder]\![set,zorder,2,3,1,0]"
    );
}

#[test]
fn missing_spot_writes_failure_notation_and_warning() {
    let mut f = fx();
    let ctx = f.ctx();
    assert_eq!(
        f.at(&ctx, r#""位置", "ちび", { "1", "2" }"#, SPOTS, "0"),
        "【対象のアクターが割り当てに無い：ちび】"
    );
    assert_eq!(
        f.warnings
            .last()
            .map(|w| String::from_utf8_lossy(w).into_owned()),
        Some("act:cue - actor has no spot: cue='位置', actor='ちび'".into())
    );
    assert_eq!(f.pending_args(&ctx, "位置@ちび"), None);
    assert!(emitted(&ctx));
    assert_eq!(
        f.at(&ctx, "\"重ね順\", \"a\\\\b%\\r\\n\"", "nil", "0"),
        r"【対象のアクターが割り当てに無い：a\\b\%  】"
    );
    assert_eq!(
        f.at(&ctx, r#""大きさ""#, SPOTS, "0"),
        "【対象のアクターが割り当てに無い】"
    );
    assert_eq!(
        String::from_utf8_lossy(f.warnings.last().unwrap()),
        "act:cue - actor has no spot: cue='大きさ', actor='nil'"
    );

    let before = f.warnings.len();
    let ctx = f.ctx();
    assert_eq!(
        f.at(
            &ctx,
            r#""透明度", "ちび", { "5" }, { force = true }"#,
            SPOTS,
            "0"
        ),
        ""
    );
    assert_eq!(f.warnings.len(), before);
    assert!(!emitted(&ctx));

    let mut f = fx_with("{}", false);
    let ctx = f.ctx();
    assert_eq!(f.at(&ctx, r#""透明度", "ちび", { "5" }"#, SPOTS, "0"), "");
    assert_eq!(f.warnings.len(), 1);
    assert!(!emitted(&ctx));
}

#[test]
fn play_and_parallel_need_areka() {
    let play = r#""流す", nil, { "1" }, { head = { "play", "x" } }"#;
    let parallel = r#""並べる", nil, { "a" }, { head = { "parallel" }, remain = true }"#;
    for name in ["'areka'", "'AReka'"] {
        let mut f = fx_with(&format!("{{ pasta_baseware_name = {name} }}"), true);
        let ctx = f.ctx();
        assert_eq!(f.r(&ctx, play), r"\![play,x,1]");
        assert_eq!(f.r(&ctx, parallel), r"\![parallel,a]");
    }
    for save in [
        "{ pasta_baseware_name = 'SSP' }",
        "{}",
        "{ pasta_baseware_name = 1 }",
    ] {
        let mut f = fx_with(save, true);
        let ctx = f.ctx();
        assert_eq!(f.r(&ctx, play), "");
        assert_eq!(f.r(&ctx, parallel), "");
        assert_eq!(f.pending_args(&ctx, "parallel@"), Some(vec!["a".into()]));
        assert!(!emitted(&ctx));
    }
}

#[test]
fn stage_and_transition_render_nothing() {
    let mut f = fx();
    let ctx = f.ctx();
    assert_eq!(f.r(&ctx, r#""舞台", nil, { "開く" }"#), "");
    assert_eq!(f.r(&ctx, r#""転換", nil, { "500" }"#), "");
    assert!(!emitted(&ctx));
    assert_eq!(f.pending_args(&ctx, "舞台@"), Some(vec!["開く".into()]));
}

#[test]
fn keys_follow_cue_state_key_of() {
    let f = fx();
    let s = |v: &str| f.value(v);
    let key = |known: &str, head: &str, target: &str, args: &str| {
        let head = list(&s(head)).unwrap();
        let args = list(&s(args)).unwrap();
        String::from_utf8(key_of(&f.lua, &s(known), &head, &s(target), &args).unwrap()).unwrap()
    };
    assert_eq!(
        key("'音量'", "{ '音量' }", "nil", "{ '曲', '5' }"),
        "音量@曲"
    );
    assert_eq!(key("'音量'", "{ '音量' }", "nil", "{ 12 }"), "音量@12");
    assert_eq!(key("'音量'", "{ '音量' }", "nil", "{}"), "音量@");
    assert_eq!(key("nil", "{ 'a', 'b' }", "'x'", "{}"), "a,b@x");
    assert_eq!(key("nil", "{ 'a', 2 }", "1.5", "{}"), "a,2@1.5");
    assert_eq!(key("nil", "{ 'a' }", "false", "{}"), "a@");
}

fn text(r: Rendered) -> String {
    match r {
        Rendered::Text(t) => String::from_utf8(t).unwrap(),
        Rendered::AuthorError(_) => panic!("author error"),
    }
}

#[test]
fn author_format_gets_lua_argument_table() {
    let mut f = fx();
    f.define(
        "曲",
        r#"function(c) SEEN = c; return "<" .. c.default() .. ">" end"#,
    );
    let ctx = f.ctx();
    f.r(&ctx, r#""曲", nil, { "a" }, { quiet = true }"#);
    let old: Table = ctx
        .raw_get::<Table>("pending")
        .unwrap()
        .raw_get("曲@")
        .unwrap();
    let token = f.token(r#""曲", nil, { "b" }"#);
    let (spots, cur) = (f.value(SPOTS), f.value("1"));
    let mut called = false;
    let out = f
        .render_token(&ctx, &token, &spots, &cur, &mut called)
        .unwrap();
    assert_eq!(text(out), r"<\![sound,stop,a]\![sound,loop,b]>");
    assert!(called);
    assert!(emitted(&ctx));

    let seen: Table = f.global("SEEN");
    assert_eq!(seen.raw_get::<Table>("token").unwrap(), token);
    assert_eq!(seen.raw_get::<Table>("prev").unwrap(), old);
    assert_eq!(Value::Table(seen.raw_get::<Table>("spots").unwrap()), spots);
    assert_eq!(seen.raw_get::<Value>("baseware").unwrap(), f.env.baseware);
    assert_eq!(seen.raw_get::<i64>("cur_spot").unwrap(), 1);
    assert_eq!(f.pending_args(&ctx, "曲@"), Some(vec!["b".into()]));
    let new: Table = ctx
        .raw_get::<Table>("pending")
        .unwrap()
        .raw_get("曲@")
        .unwrap();
    assert_ne!(new, old);

    f.define("効果音", r#"function(c) SEEN = c; return c.default() end"#);
    let ctx = f.ctx();
    assert_eq!(f.r(&ctx, r#""効果音", nil, { "e" }"#), r"\![sound,play,e]");
    let seen: Table = f.global("SEEN");
    assert!(seen.raw_get::<Value>("prev").unwrap().is_nil());
    assert!(seen.raw_get::<Value>("cur_spot").unwrap().is_nil());
    let empty: Table = seen.raw_get("spots").unwrap();
    assert!(empty.pairs::<Value, Value>().next().is_none());
}

#[test]
fn author_default_reads_token_when_called() {
    let mut f = fx();
    f.define(
        "効果音",
        r#"function(c) c.token.args[1] = "z"; return c.default() end"#,
    );
    let ctx = f.ctx();
    assert_eq!(f.r(&ctx, r#""効果音", nil, { "e" }"#), r"\![sound,play,z]");
    f.define("曲", r#"function(c) c.token.args[1] = "y"; return "" end"#);
    let ctx = f.ctx();
    assert_eq!(f.r(&ctx, r#""曲", nil, { "x" }"#), "");
    assert!(!emitted(&ctx));
    assert_eq!(f.pending_args(&ctx, "曲@"), Some(vec!["y".into()]));
}

#[test]
fn author_return_values() {
    let mut f = fx();
    let ctx = f.ctx();
    for (ret, want) in [("12", "12"), ("nil", ""), ("false", ""), ("'x'", "x")] {
        f.define("効果音", &format!("function() return {ret} end"));
        assert_eq!(f.r(&ctx, r#""効果音", nil, { "e" }"#), want, "{ret}");
    }
    f.define("効果音", "function() return {} end");
    assert!(
        f.try_at(&ctx, r#""効果音", nil, { "e" }"#, "nil", "nil")
            .is_err()
    );
}

#[test]
fn author_error_value_passes_unchanged() {
    let mut f = fx();
    f.define("曲", r#"function() ERR = { code = 1 }; error(ERR) end"#);
    let ctx = f.ctx();
    let token = f.token(r#""曲", nil, { "a" }"#);
    let mut called = false;
    let out = f
        .render_token(&ctx, &token, &Value::Nil, &Value::Nil, &mut called)
        .unwrap();
    let Rendered::AuthorError(Value::Table(err)) = out else {
        panic!("table error expected");
    };
    assert_eq!(err, f.global::<Table>("ERR"));
    assert!(called);
    assert!(!emitted(&ctx));
    assert_eq!(f.pending_args(&ctx, "曲@"), None);

    f.define("曲", r#"function() error("boom", 0) end"#);
    let out = f
        .render_token(&ctx, &token, &Value::Nil, &Value::Nil, &mut called)
        .unwrap();
    assert!(matches!(out, Rendered::AuthorError(Value::String(s)) if s == "boom"));
}

#[test]
fn no_lua_call_without_author_format() {
    let mut f = fx();
    f.env.call = f.value("function() CALLS = (CALLS or 0) + 1 end");
    f.define("位置", "function() CALLS = (CALLS or 0) + 100 end");
    let ctx = f.ctx();
    let mut called = false;
    for (src, spots) in [
        (r#""効果音", nil, { "e" }"#, "nil"),
        (r#""合図", nil, { "1" }"#, "nil"),
        (r#""曲", nil, { "a" }"#, "nil"),
        (r#""大きさ", "さくら", { "5" }"#, SPOTS),
        (r#""位置", "ちび", { "1", "2" }"#, SPOTS),
    ] {
        let token = f.token(src);
        let spots = f.value(spots);
        f.render_token(&ctx, &token, &spots, &Value::Integer(0), &mut called)
            .unwrap();
    }
    assert!(!called);
    assert!(f.global::<Value>("CALLS").is_nil());
}

#[test]
fn yield_in_author_format_is_an_error() {
    let Fx { lua, env, make, .. } = fx();
    let formats = env.formats.clone().unwrap();
    let yielder: Function = lua
        .load("function() coroutine.yield(1) return 'x' end")
        .eval()
        .unwrap();
    formats.raw_set("効果音", yielder).unwrap();
    let ctx = new_ctx(&lua, true).unwrap();
    let f = lua
        .create_function(move |lua, token: Table| {
            let (mut w, mut called) = (Vec::new(), false);
            let r = render(
                lua,
                &env,
                &ctx,
                &token,
                &Value::Nil,
                &Value::Nil,
                &mut w,
                &mut called,
            )?;
            Ok(match r {
                Rendered::AuthorError(v) => (false, v),
                Rendered::Text(t) => (true, Value::String(lua.create_string(t)?)),
            })
        })
        .unwrap();
    let run: Function = lua
        .load(
            r#"return function(f, cue)
                    return coroutine.wrap(function() return f(cue("効果音", nil, { "e" })) end)()
                end"#,
        )
        .eval()
        .unwrap();
    let (ok, err): (bool, String) = run.call((f, make)).unwrap();
    assert!(!ok);
    assert!(err.contains("yield"), "{err}");
}

#[test]
fn internal_functions_take_env_table_and_return_three_values() {
    let lua = Lua::new();
    let internal = lua.create_table().unwrap();
    register_internal(&lua, &internal).unwrap();
    lua.globals().set("I", internal).unwrap();
    let make: Function = lua.load(MAKE_CUE).eval().unwrap();
    lua.globals().set("cue", make).unwrap();
    lua.load(
            r#"
            local function env(formats, balloon)
                return { cue_state = {}, save = {}, baseware = {}, balloon_warning = balloon,
                    no_spot_label = "対象のアクターが割り当てに無い", formats = formats, call = pcall,
                    unregistered = nil, passthrough = false }
            end
            assert(I.cue_new({ instant = false }).instant == false)
            local ctx = I.cue_new()
            assert(ctx.instant == true and ctx.emitted == false and ctx.cue_only == true
                and ctx.cue_seen == false and next(ctx.pending) == nil)

            local out, w, e = I.cue_render(ctx, cue("曲", nil, { "a" }), nil, nil, env({}, true))
            assert(out == "\\![sound,loop,a]" and w == nil and e == nil, out)
            assert(ctx.emitted == true and ctx.pending["曲@"].args[1] == "a")

            out, w, e = I.cue_render(ctx, cue("位置", "ち\\び", { "1", "2" }), {}, 0, env({}, true))
            assert(out == "【対象のアクターが割り当てに無い：ち\\\\び】", out)
            assert(#w == 1 and w[1] == "act:cue - actor has no spot: cue='位置', actor='ち\\び'", w[1])
            assert(e == nil)
            out, w = I.cue_render(ctx, cue("位置", "ちび", { "1", "2" }), {}, 0, env({}, false))
            assert(out == "" and #w == 1)

            local ERR = { code = 1 }
            out, w, e = I.cue_render(ctx, cue("効果音", nil, { "e" }), nil, nil,
                env({ ["効果音"] = function() error(ERR) end }, true))
            assert(out == nil and w == nil and e[1] == ERR)
            "#,
        )
        .exec()
        .unwrap();
}
