use super::*;

/// Build a SearchContext with a small fixed dataset:
/// - Global scenes: 挨拶 (×2), メイン (with local 選択肢)
/// - Global words: 場所 = [東京, 大阪]
/// - Local words (メイン_1): 挨拶 = [やあ]
fn create_test_search_context() -> SearchContext {
    let mut scene_registry = SceneRegistry::new();
    scene_registry.register_global("挨拶", Vec::new());
    scene_registry.register_global("挨拶", Vec::new());
    let (_, counter) = scene_registry.register_global("メイン", Vec::new());
    scene_registry.register_local("選択肢", "メイン", counter, 1, Vec::new());

    let mut word_registry = WordDefRegistry::new();
    word_registry.register_global("場所", vec!["東京".to_string(), "大阪".to_string()]);
    word_registry.register_local("メイン_1", "挨拶", vec!["やあ".to_string()]);

    SearchContext::new(scene_registry, word_registry)
}

#[test]
fn test_search_scene_global_found() {
    let mut ctx = create_test_search_context();
    // Deterministic order: mock selector [0] keeps candidate order.
    ctx.set_scene_selector(Some(vec![0])).unwrap();

    let result = ctx.search_scene("メイン", None).unwrap();
    assert_eq!(
        result,
        Some(("メイン_1".to_string(), "__start__".to_string()))
    );
}

#[test]
fn test_search_scene_not_found_returns_none() {
    let mut ctx = create_test_search_context();
    let result = ctx.search_scene("存在しない", None).unwrap();
    assert_eq!(result, None);
}

#[test]
fn test_search_scene_local_found() {
    let mut ctx = create_test_search_context();
    let result = ctx.search_scene("選択肢", Some("メイン_1")).unwrap();
    assert_eq!(
        result,
        Some(("メイン_1".to_string(), "選択肢_1".to_string()))
    );
}

#[test]
fn test_search_scene_with_parent_is_local_only() {
    // Documents actual behavior: when a parent scope is given, the
    // search is local-only — a name that exists only globally is NOT
    // found via fallback (collect_scene_candidates has no fallback).
    let mut ctx = create_test_search_context();
    let result = ctx.search_scene("挨拶", Some("メイン_1")).unwrap();
    assert_eq!(result, None);
}

#[test]
fn test_search_scene_global_excludes_local_keys() {
    // A global search for a ':'-prefixed name must not hit the local
    // scene registered under ":メイン_1:選択肢_1".
    let mut ctx = create_test_search_context();
    let result = ctx.search_scene(":メイン_1:選択肢", None).unwrap();
    assert_eq!(result, None);
}

#[test]
fn test_search_scene_empty_name_is_error() {
    // Empty search key is InvalidScene in pasta_core, which is not a
    // not-found variant and must surface as Err.
    let mut ctx = create_test_search_context();
    let result = ctx.search_scene("", None);
    assert!(matches!(result, Err(SearchError::SceneTableError(_))));
}

#[test]
fn test_search_scene_sequential_no_repeat_with_mock_selector() {
    // With mock selector [0] (candidate order), candidates with the same prefix
    // are consumed sequentially without repetition until exhausted.
    let mut ctx = create_test_search_context();
    ctx.set_scene_selector(Some(vec![0])).unwrap();

    let first = ctx.search_scene("挨拶", None).unwrap().unwrap();
    let second = ctx.search_scene("挨拶", None).unwrap().unwrap();
    assert_eq!(first.0, "挨拶_1");
    assert_eq!(second.0, "挨拶_2");

    // Third call wraps around after the cache is exhausted.
    let third = ctx.search_scene("挨拶", None).unwrap().unwrap();
    assert_eq!(third.0, "挨拶_1");
}

/// Registered name of the global scene `会話・朝` (same form before and
/// after finalize).
const SYMBOL_GLOBAL: &str = "会話_朝_1";

/// Build contexts holding a global scene `会話・朝` with a local scene
/// `選択・A`, in both registry shapes: transpile-time (`register_global` /
/// `register_local`) and finalized (`register_global_raw`). Both shapes
/// yield the registered name [`SYMBOL_GLOBAL`].
fn create_symbol_name_contexts() -> Vec<SearchContext> {
    let mut transpiled = SceneRegistry::new();
    let (_, counter) = transpiled.register_global("会話・朝", Vec::new());
    transpiled.register_local("選択・A", "会話・朝", counter, 1, Vec::new());

    let mut finalized = SceneRegistry::new();
    finalized.register_global_raw(
        SYMBOL_GLOBAL,
        &[
            ("__start__".to_string(), Vec::new()),
            ("選択_A_1".to_string(), Vec::new()),
        ],
        Vec::new(),
    );

    [transpiled, finalized]
        .into_iter()
        .map(|r| SearchContext::new(r, WordDefRegistry::new()))
        .collect()
}

#[test]
fn test_search_scene_symbol_global_name_and_prefix() {
    let expected = Some((SYMBOL_GLOBAL.to_string(), "__start__".to_string()));
    for mut ctx in create_symbol_name_contexts() {
        assert_eq!(ctx.search_scene("会話・朝", None).unwrap(), expected);
        assert_eq!(ctx.search_scene("会話・", None).unwrap(), expected);
    }
}

#[test]
fn test_search_scene_symbol_local_name_and_prefix() {
    // The parent (registered name) is passed through unchanged.
    let expected = Some((SYMBOL_GLOBAL.to_string(), "選択_A_1".to_string()));
    for mut ctx in create_symbol_name_contexts() {
        let parent = Some(SYMBOL_GLOBAL);
        assert_eq!(ctx.search_scene("選択・A", parent).unwrap(), expected);
        assert_eq!(ctx.search_scene("選択・", parent).unwrap(), expected);
    }
}

#[test]
fn test_search_scene_registered_name_is_treated_as_name() {
    // 第 1 引数の登録名は作者が書いた名前として扱う。
    // 検索キーは通し番号を除いた名前なので、登録名ではそのシーンに当たらない。
    for mut ctx in create_symbol_name_contexts() {
        assert_eq!(ctx.search_scene(SYMBOL_GLOBAL, None).unwrap(), None);
        assert_eq!(
            ctx.search_scene("選択_A_1", Some(SYMBOL_GLOBAL)).unwrap(),
            None
        );
    }
}

#[test]
fn test_search_scene_overlapping_sanitized_names_share_candidates() {
    // `会話・朝` and `会話_朝` sanitize to the same name, so either name
    // yields both scenes, each once, in sequential consumption. Both
    // registry shapes give the same registered names.
    let build = |finalized: bool| {
        let mut registry = SceneRegistry::new();
        if finalized {
            registry.register_global_raw("会話_朝_1", &[], Vec::new());
            registry.register_global_raw("会話_朝_2", &[], Vec::new());
        } else {
            registry.register_global("会話・朝", Vec::new());
            registry.register_global("会話_朝", Vec::new());
        }
        let mut ctx = SearchContext::new(registry, WordDefRegistry::new());
        ctx.set_scene_selector(Some(vec![0])).unwrap();
        ctx
    };

    let expected = ["会話_朝_1", "会話_朝_2"];
    for finalized in [false, true] {
        for name in ["会話・朝", "会話_朝"] {
            let mut ctx = build(finalized);
            let mut got: Vec<String> = (0..2)
                .map(|_| ctx.search_scene(name, None).unwrap().unwrap().0)
                .collect();
            got.sort();
            assert_eq!(got, expected, "name={name} finalized={finalized}");
        }
    }
}

#[test]
fn test_search_word_deterministic_with_mock_selector() {
    // Mock selector [0] keeps candidate order: words come back in registration
    // order, sequentially, without repetition until exhausted.
    let mut ctx = create_test_search_context();
    ctx.set_word_selector(Some(vec![0])).unwrap();

    let first = ctx.search_word("場所", None).unwrap();
    let second = ctx.search_word("場所", None).unwrap();
    assert_eq!(first, Some("東京".to_string()));
    assert_eq!(second, Some("大阪".to_string()));
}

#[test]
fn test_search_word_local_scope() {
    let mut ctx = create_test_search_context();
    let result = ctx.search_word("挨拶", Some("メイン_1")).unwrap();
    assert_eq!(result, Some("やあ".to_string()));
}

#[test]
fn test_search_word_with_parent_is_local_only() {
    // Documents actual behavior: a global-only word is not visible when
    // a parent scope is specified (no local→global fallback).
    let mut ctx = create_test_search_context();
    let result = ctx.search_word("場所", Some("メイン_1")).unwrap();
    assert_eq!(result, None);
}

#[test]
fn test_search_word_not_found_returns_none() {
    let mut ctx = create_test_search_context();
    let result = ctx.search_word("存在しない単語", None).unwrap();
    assert_eq!(result, None);
}

/// Build a SearchContext holding only the given actor words
/// `(actor_name, word_name, value)`, with a mock word selector.
fn create_actor_word_context(words: &[(&str, &str, &str)]) -> SearchContext {
    let mut word_registry = WordDefRegistry::new();
    for (actor, name, value) in words {
        word_registry.register_actor(actor, name, vec![value.to_string()]);
    }
    let mut ctx = SearchContext::new(SceneRegistry::new(), word_registry);
    ctx.set_word_selector(Some(vec![0])).unwrap();
    ctx
}

#[test]
fn test_search_word_actor_scope_with_symbol() {
    // The scope is built by actor.lua from the raw actor name.
    let mut ctx = create_actor_word_context(&[("さくら・改", "通常", "\\s[0]")]);
    let scope = Some("__actor_さくら・改__");
    assert_eq!(
        ctx.search_word("通常", scope).unwrap(),
        Some("\\s[0]".to_string())
    );
    assert_eq!(ctx.search_word("存在しない", scope).unwrap(), None);
}

#[test]
fn test_search_word_actor_scope_colon_not_confused() {
    // Actor `a__:b` word `x` vs actor `a` word `b__:x`: the scope's `:`
    // becomes `_`, the word key is not sanitized.
    let mut ctx = create_actor_word_context(&[("a__:b", "x", "AB_X"), ("a", "b__:x", "A_BX")]);
    assert_eq!(
        ctx.search_word("x", Some("__actor_a__:b__")).unwrap(),
        Some("AB_X".to_string())
    );
    assert_eq!(
        ctx.search_word("b__:x", Some("__actor_a__")).unwrap(),
        Some("A_BX".to_string())
    );
}

#[test]
fn test_search_word_overlapping_actor_names_share_dictionary() {
    // `さくら・改` and `さくら_改` sanitize to the same name, so either
    // actor's scope yields both words, each once, in sequential consumption.
    for actor in ["さくら・改", "さくら_改"] {
        let mut ctx =
            create_actor_word_context(&[("さくら・改", "通常", "A"), ("さくら_改", "通常", "B")]);
        let scope = format!("__actor_{actor}__");
        let mut got: Vec<String> = (0..2)
            .map(|_| ctx.search_word("通常", Some(&scope)).unwrap().unwrap())
            .collect();
        got.sort();
        assert_eq!(got, ["A", "B"], "actor={actor}");
    }
}

#[test]
fn test_register_then_search_by_raw_name_round_trip() {
    // Registration and search must share one matching rule: whatever
    // the raw name, registering it and searching by the same raw name
    // finds it. Fails if either side alone changes the rule.
    for sym in ["・", "·", "＿", "-", ":", " ", "！"] {
        let global = format!("会話{sym}朝");
        let local = format!("選択{sym}A");
        let actor = format!("さくら{sym}改");

        let mut scenes = SceneRegistry::new();
        let (_, counter) = scenes.register_global(&global, Vec::new());
        scenes.register_local(&local, &global, counter, 1, Vec::new());
        let mut words = WordDefRegistry::new();
        words.register_actor(&actor, "通常", vec!["\\s[0]".to_string()]);
        let mut ctx = SearchContext::new(scenes, words);

        let (parent, _) = ctx
            .search_scene(&global, None)
            .unwrap()
            .unwrap_or_else(|| panic!("global not found: sym={sym:?}"));
        assert!(
            ctx.search_scene(&local, Some(&parent)).unwrap().is_some(),
            "local not found: sym={sym:?}"
        );
        assert_eq!(
            ctx.search_word("通常", Some(&format!("__actor_{actor}__")))
                .unwrap(),
            Some("\\s[0]".to_string()),
            "actor word not found: sym={sym:?}"
        );
    }
}

/// Build a context with the given alias table holding global scenes
/// `OnTalk`, `OnTalk朝`, `会話・朝` and `メイン` (with local `会話`),
/// global word `会話`, mock selectors.
fn create_alias_context(aliases: SceneAliasTable) -> SearchContext {
    let mut scenes = SceneRegistry::new();
    scenes.register_global("OnTalk", Vec::new());
    scenes.register_global("OnTalk朝", Vec::new());
    scenes.register_global("会話・朝", Vec::new());
    let (_, counter) = scenes.register_global("メイン", Vec::new());
    scenes.register_local("会話", "メイン", counter, 1, Vec::new());
    let mut words = WordDefRegistry::new();
    words.register_global("会話", vec!["こんにちは".to_string()]);

    let mut ctx = SearchContext::with_aliases(scenes, words, aliases);
    ctx.set_scene_selector(Some(vec![0])).unwrap();
    ctx.set_word_selector(Some(vec![0])).unwrap();
    ctx
}

/// Global names returned by `n` consecutive global searches, deduplicated.
fn global_hits(ctx: &mut SearchContext, name: &str, n: usize) -> Vec<String> {
    let mut got: Vec<String> = (0..n)
        .filter_map(|_| ctx.search_scene(name, None).unwrap().map(|(g, _)| g))
        .collect();
    got.sort();
    got.dedup();
    got
}

#[test]
fn test_alias_global_search_replaces_written_name() {
    // `会話` is searched as `OnTalk` by prefix, so both `OnTalk`
    // and `OnTalk朝` are candidates; `会話・朝` is not.
    let mut ctx = create_alias_context(SceneAliasTable::builtin_default());
    assert_eq!(global_hits(&mut ctx, "会話", 4), ["OnTalk_1", "OnTalk朝_1"]);

    // Same candidates as searching the target name directly.
    let mut ctx = create_alias_context(SceneAliasTable::builtin_default());
    assert_eq!(
        global_hits(&mut ctx, "OnTalk", 4),
        ["OnTalk_1", "OnTalk朝_1"]
    );
}

#[test]
fn test_alias_not_applied_to_longer_written_name() {
    // `会話・朝` is not an exact alias match; only its own scene hits.
    let mut ctx = create_alias_context(SceneAliasTable::builtin_default());
    assert_eq!(global_hits(&mut ctx, "会話・朝", 3), ["会話_朝_1"]);
}

#[test]
fn test_alias_not_applied_to_local_search_or_words() {
    // a parent scope or a word search ignores the alias table.
    let mut ctx = create_alias_context(SceneAliasTable::builtin_default());
    assert_eq!(
        ctx.search_scene("会話", Some("メイン_1")).unwrap(),
        Some(("メイン_1".to_string(), "会話_1".to_string()))
    );
    assert_eq!(
        ctx.search_word("会話", None).unwrap(),
        Some("こんにちは".to_string())
    );
}

#[test]
fn test_empty_alias_table_keeps_written_name() {
    // `new` and an explicit empty table both search the written name.
    let mut ctx = create_alias_context(SceneAliasTable::empty());
    assert_eq!(global_hits(&mut ctx, "会話", 3), ["会話_朝_1"]);

    let mut scenes = SceneRegistry::new();
    scenes.register_global("OnTalk", Vec::new());
    let mut ctx = SearchContext::new(scenes, WordDefRegistry::new());
    assert_eq!(ctx.search_scene("会話", None).unwrap(), None);
    assert!(ctx.search_scene("OnTalk", None).unwrap().is_some());
}

#[tracing_test::traced_test]
#[test]
fn test_alias_miss_logs_both_names() {
    // a miss after replacement records the written and resolved names.
    let mut ctx = SearchContext::with_aliases(
        SceneRegistry::new(),
        WordDefRegistry::new(),
        SceneAliasTable::builtin_default(),
    );
    assert_eq!(ctx.search_scene("会話", None).unwrap(), None);
    assert!(logs_contain("Scene not found (alias applied)"));
    assert!(logs_contain("name=会話"));
    assert!(logs_contain("resolved=OnTalk"));
}

#[tracing_test::traced_test]
#[test]
fn test_plain_miss_does_not_log() {
    // Without a replacement, a miss stays silent as before.
    let mut ctx = SearchContext::with_aliases(
        SceneRegistry::new(),
        WordDefRegistry::new(),
        SceneAliasTable::builtin_default(),
    );
    assert_eq!(ctx.search_scene("存在しない", None).unwrap(), None);
    assert!(!logs_contain("alias applied"));
}

/// 大域 `会話・朝` を 2 つ（1 つ目はローカル無し、2 つ目にローカル `挨拶・A` を 2 つ）、
/// 大域 `OnTalk`（ローカル `挨拶`）を持ち、組み込みの別名表（会話 → OnTalk）と
/// 順送りのモックを持つ文脈。
fn create_local_search_context() -> SearchContext {
    let mut scenes = SceneRegistry::new();
    scenes.register_global("会話・朝", Vec::new());
    let (_, counter) = scenes.register_global("会話・朝", Vec::new());
    scenes.register_local("挨拶・A", "会話・朝", counter, 1, Vec::new());
    scenes.register_local("挨拶・A", "会話・朝", counter, 2, Vec::new());
    let (_, counter) = scenes.register_global("OnTalk", Vec::new());
    scenes.register_local("挨拶", "OnTalk", counter, 1, Vec::new());
    let mut ctx = SearchContext::with_aliases(
        scenes,
        WordDefRegistry::new(),
        SceneAliasTable::builtin_default(),
    );
    ctx.set_scene_selector(Some(vec![0])).unwrap();
    ctx
}

fn found(global_name: &str, local_name: &str) -> LocalSceneMatch {
    LocalSceneMatch::Found {
        global_name: global_name.to_string(),
        local_name: local_name.to_string(),
    }
}

#[test]
fn test_search_local_scene_exact_returns_registered_names() {
    // 書いた名前を直し、ローカルを持つ大域だけから選ぶ。
    // 同じ大域の中の同名のローカルは順送り。
    let mut ctx = create_local_search_context();
    let got: Vec<LocalSceneMatch> = (0..3)
        .map(|_| ctx.search_local_scene_exact("会話・朝", "挨拶・A").unwrap())
        .collect();
    assert_eq!(
        got,
        [
            found("会話_朝_2", "挨拶_A_1"),
            found("会話_朝_2", "挨拶_A_2"),
            found("会話_朝_2", "挨拶_A_1"),
        ]
    );
    // 直したあとの名前でも同じものに当たる
    assert_eq!(
        ctx.search_local_scene_exact("会話_朝", "挨拶_A").unwrap(),
        found("会話_朝_2", "挨拶_A_2")
    );
}

#[test]
fn test_search_local_scene_exact_alias_applies_to_global_only() {
    // 大域の名前にだけ別名が当たる
    let mut ctx = create_local_search_context();
    assert_eq!(
        ctx.search_local_scene_exact("会話", "挨拶").unwrap(),
        found("OnTalk_1", "挨拶_1")
    );
    // ローカルの名前 `会話` は OnTalk に置き換わらない
    let mut scenes = SceneRegistry::new();
    let (_, counter) = scenes.register_global("OnTalk", Vec::new());
    scenes.register_local("OnTalk", "OnTalk", counter, 1, Vec::new());
    let mut ctx = SearchContext::with_aliases(
        scenes,
        WordDefRegistry::new(),
        SceneAliasTable::builtin_default(),
    );
    assert_eq!(
        ctx.search_local_scene_exact("OnTalk", "会話").unwrap(),
        LocalSceneMatch::NoLocal
    );
}

#[test]
fn test_search_local_scene_exact_not_found_cases() {
    // 大域が無い／大域はあるがローカルが無い。前方一致はしない。
    let mut ctx = create_local_search_context();
    assert_eq!(
        ctx.search_local_scene_exact("存在しない", "挨拶").unwrap(),
        LocalSceneMatch::NoGlobal
    );
    assert_eq!(
        ctx.search_local_scene_exact("会話・", "挨拶・A").unwrap(),
        LocalSceneMatch::NoGlobal
    );
    assert_eq!(
        ctx.search_local_scene_exact("会話・朝", "挨拶").unwrap(),
        LocalSceneMatch::NoLocal
    );
    assert_eq!(
        ctx.search_local_scene_exact("会話・朝", "存在しない")
            .unwrap(),
        LocalSceneMatch::NoLocal
    );
}

#[tracing_test::traced_test]
#[test]
fn test_search_local_scene_exact_alias_miss_logs_both_names() {
    let mut ctx = SearchContext::with_aliases(
        SceneRegistry::new(),
        WordDefRegistry::new(),
        SceneAliasTable::builtin_default(),
    );
    assert_eq!(
        ctx.search_local_scene_exact("会話", "挨拶").unwrap(),
        LocalSceneMatch::NoGlobal
    );
    assert!(logs_contain("Scene not found (alias applied)"));
    assert!(logs_contain("name=会話"));
    assert!(logs_contain("resolved=OnTalk"));
}

#[test]
fn test_search_local_scene_exact_lua_method_returns() {
    let lua = mlua::Lua::new();
    lua.globals()
        .set(
            "SEARCH",
            lua.create_userdata(create_local_search_context()).unwrap(),
        )
        .unwrap();
    let call = |g: &str, l: &str| -> (Option<String>, Option<String>) {
        lua.load("return SEARCH:search_local_scene_exact(...)")
            .call((g, l))
            .unwrap()
    };
    let s = |v: &str| Some(v.to_string());
    assert_eq!(call("会話・朝", "挨拶・A"), (s("会話_朝_2"), s("挨拶_A_1")));
    assert_eq!(call("存在しない", "挨拶"), (None, s("global")));
    assert_eq!(call("会話・朝", "挨拶"), (None, s("local")));

    // 内部の失敗（空の名前）は Lua のエラー
    let err = lua
        .load(r#"return SEARCH:search_local_scene_exact("会話・朝", "")"#)
        .exec()
        .unwrap_err();
    assert!(err.to_string().contains("Invalid scene name"), "{err}");
}

#[test]
fn test_choice_conds_met_lua_method() {
    let lua = mlua::Lua::new();
    lua.globals()
        .set(
            "SEARCH",
            lua.create_userdata(create_test_search_context()).unwrap(),
        )
        .unwrap();
    let met: bool = lua
            .load(
                r#"
                local conds = { { key = "＄＊経験値", op = ">=", value = 500 }, { key = "＄初回" } }
                return SEARCH:choice_conds_met(conds, "告白", { ["初回"] = true }, { ["経験値"] = 600 })
                    and not SEARCH:choice_conds_met(conds, "告白", nil, { ["経験値"] = 600 })
                "#,
            )
            .eval()
            .unwrap();
    assert!(met);

    let err = lua
        .load(r#"return SEARCH:choice_conds_met({ { key = "＄x", op = "≧", value = 1 } }, "告白")"#)
        .exec()
        .unwrap_err();
    assert!(
        err.to_string().contains("invalid choice condition item"),
        "{err}"
    );
}

#[test]
fn test_selector_reset_to_default_succeeds() {
    let mut ctx = create_test_search_context();
    ctx.set_scene_selector(Some(vec![0])).unwrap();
    ctx.set_word_selector(Some(vec![0])).unwrap();

    // Reset to default selectors; subsequent searches still succeed.
    ctx.set_scene_selector(None).unwrap();
    ctx.set_word_selector(None).unwrap();

    assert!(ctx.search_scene("メイン", None).unwrap().is_some());
    assert!(ctx.search_word("場所", None).unwrap().is_some());
}
