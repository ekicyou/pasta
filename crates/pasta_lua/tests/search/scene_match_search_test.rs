//! `@pasta_search` の比べ方: `[scene] match` のモードと呼び方の種類（`how`）。

use pasta_core::registry::{
    CmpOp, SceneAliasTable, SceneAttr, SceneAttrValue, SceneMatchMode, SceneRegistry,
    WordDefRegistry,
};
use pasta_lua::search::SearchContext;

fn registry(names: &[&str]) -> SceneRegistry {
    let mut scenes = SceneRegistry::new();
    for name in names {
        scenes.register_global(name, Vec::new());
    }
    scenes
}

fn context(scenes: SceneRegistry, mode: SceneMatchMode) -> SearchContext {
    let mut ctx = SearchContext::with_aliases(
        scenes,
        WordDefRegistry::new(),
        SceneAliasTable::builtin_default(),
    )
    .with_match_mode(mode);
    ctx.set_scene_selector(Some(vec![0])).unwrap();
    ctx
}

/// `SEARCH` に文脈を置いた Lua
fn lua_with(ctx: SearchContext) -> mlua::Lua {
    let lua = mlua::Lua::new();
    lua.globals()
        .set("SEARCH", lua.create_userdata(ctx).unwrap())
        .unwrap();
    lua
}

/// `SEARCH:search_scene(name, nil, nil, nil, how)` を `n` 回呼び、当たった大域の登録名を
/// 重ねずに並べる
fn hits(lua: &mlua::Lua, name: &str, how: Option<&str>, n: usize) -> Vec<String> {
    let mut got: Vec<String> = (0..n)
        .filter_map(|_| {
            lua.load("return SEARCH:search_scene(...)")
                .call::<Option<String>>((
                    name,
                    mlua::Value::Nil,
                    mlua::Value::Nil,
                    mlua::Value::Nil,
                    how,
                ))
                .unwrap()
        })
        .collect();
    got.sort();
    got.dedup();
    got
}

fn rust_hits(ctx: &mut SearchContext, name: &str, exact: bool, n: usize) -> Vec<String> {
    let mut got: Vec<String> = (0..n)
        .filter_map(|_| {
            let r = if exact {
                ctx.search_scene_exact(name, None)
            } else {
                ctx.search_scene(name, None)
            };
            r.unwrap().map(|(g, _)| g)
        })
        .collect();
    got.sort();
    got.dedup();
    got
}

#[test]
fn exact_mode_search_scene_does_not_pick_longer_name() {
    let mut ctx = context(registry(&["第1章", "第1章後半"]), SceneMatchMode::Exact);
    assert_eq!(rust_hits(&mut ctx, "第1章", false, 4), ["第1章_1"]);

    let lua = lua_with(context(
        registry(&["第1章", "第1章後半"]),
        SceneMatchMode::Exact,
    ));
    assert_eq!(hits(&lua, "第1章", None, 4), ["第1章_1"]);

    // 前方一致のモードは今のまま両方
    let mut ctx = context(registry(&["第1章", "第1章後半"]), SceneMatchMode::Prefix);
    assert_eq!(
        rust_hits(&mut ctx, "第1章", false, 4),
        ["第1章_1", "第1章後半_1"]
    );
}

#[test]
fn search_scene_exact_ignores_mode() {
    for mode in [SceneMatchMode::Prefix, SceneMatchMode::Exact] {
        let mut ctx = context(registry(&["第1章", "第1章後半"]), mode);
        assert_eq!(
            rust_hits(&mut ctx, "第1章", true, 4),
            ["第1章_1"],
            "{mode:?}"
        );

        // Lua の search_scene_exact は 4 つの引数のまま
        let lua = lua_with(context(registry(&["第1章", "第1章後半"]), mode));
        let got: Option<String> = lua
            .load(r#"return SEARCH:search_scene_exact("第1章", nil, nil, nil)"#)
            .eval()
            .unwrap();
        assert_eq!(got.as_deref(), Some("第1章_1"), "{mode:?}");
    }
}

#[test]
fn how_exact_is_exact_in_both_modes() {
    for mode in [SceneMatchMode::Prefix, SceneMatchMode::Exact] {
        let lua = lua_with(context(registry(&["第1章", "第1章後半"]), mode));
        assert_eq!(
            hits(&lua, "第1章", Some("exact"), 4),
            ["第1章_1"],
            "{mode:?}"
        );
    }
}

#[test]
fn how_event_drops_upper_continuation_in_prefix_mode() {
    let names = ["OnTalk", "OnTalkMorning", "OnTalk朝", "OnTalk_Morning"];
    let lua = lua_with(context(registry(&names), SceneMatchMode::Prefix));
    assert_eq!(
        hits(&lua, "OnTalk", Some("event"), 8),
        ["OnTalk_1", "OnTalk_Morning_1", "OnTalk朝_1"]
    );
    // nil は受け口の規則を当てない
    assert_eq!(
        hits(&lua, "OnTalk", None, 8),
        [
            "OnTalkMorning_1",
            "OnTalk_1",
            "OnTalk_Morning_1",
            "OnTalk朝_1"
        ]
    );

    let lua = lua_with(context(registry(&names), SceneMatchMode::Exact));
    assert_eq!(hits(&lua, "OnTalk", Some("event"), 8), ["OnTalk_1"]);
}

#[test]
fn unknown_how_is_error() {
    let lua = lua_with(context(registry(&["OnTalk"]), SceneMatchMode::Prefix));
    for how in [r#""Exact""#, r#""prefix""#, r#""""#, "1", "true"] {
        let err = lua
            .load(format!(
                r#"return SEARCH:search_scene("OnTalk", nil, nil, nil, {how})"#
            ))
            .exec()
            .unwrap_err();
        assert!(
            err.to_string().contains("invalid scene match kind"),
            "{how}: {err}"
        );
    }
}

#[test]
fn alias_then_exact_picks_only_target() {
    // `＞＞会話` 相当: 別名で OnTalk に置き換えてから完全一致
    let lua = lua_with(context(
        registry(&["OnTalk", "OnTalk朝"]),
        SceneMatchMode::Prefix,
    ));
    assert_eq!(hits(&lua, "会話", Some("exact"), 4), ["OnTalk_1"]);
    assert_eq!(hits(&lua, "OnTalk", Some("exact"), 4), ["OnTalk_1"]);
    // 前方一致のモードの `＞会話` は今のまま
    assert_eq!(hits(&lua, "会話", None, 4), ["OnTalk_1", "OnTalk朝_1"]);
}

#[test]
fn unmet_condition_is_reported_for_every_how() {
    for mode in [SceneMatchMode::Prefix, SceneMatchMode::Exact] {
        let mut scenes = SceneRegistry::new();
        scenes.register_global(
            "告白",
            vec![SceneAttr::Cond {
                key: "＄＊経験値".to_string(),
                op: CmpOp::Ge,
                value: SceneAttrValue::Integer(500),
            }],
        );
        let lua = lua_with(context(scenes, mode));
        for how in ["nil", r#""exact""#, r#""event""#] {
            let got: String = lua
                .load(format!(
                    r#"local a, b = SEARCH:search_scene("告白", nil, {{}}, {{}}, {how})
                    return tostring(a) .. "|" .. tostring(b)"#
                ))
                .eval()
                .unwrap();
            assert_eq!(got, "nil|unmet", "{mode:?} {how}");
        }
    }
}

#[test]
fn count_scene_follows_mode_and_count_scene_exact_does_not() {
    let names = ["第1章", "第1章後半", "第1章"];
    let prefix = context(registry(&names), SceneMatchMode::Prefix);
    assert_eq!(prefix.count_scene("第1章").unwrap(), 3);
    assert_eq!(prefix.count_scene_exact("第1章").unwrap(), 2);

    let exact = context(registry(&names), SceneMatchMode::Exact);
    assert_eq!(exact.count_scene("第1章").unwrap(), 2);
    assert_eq!(exact.count_scene_exact("第1章").unwrap(), 2);

    let lua = lua_with(context(registry(&names), SceneMatchMode::Exact));
    let got: (usize, usize) = lua
        .load(r#"return SEARCH:count_scene("第1章"), SEARCH:count_scene_exact("第1章")"#)
        .eval()
        .unwrap();
    assert_eq!(got, (2, 2));
    // 別名を当ててから数える
    let ctx = context(registry(&["OnTalk", "OnTalk朝"]), SceneMatchMode::Exact);
    assert_eq!(ctx.count_scene("会話").unwrap(), 1);
}
