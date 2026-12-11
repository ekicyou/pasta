use super::*;
use crate::code_gen::source_map::SourceMapSink;
use pasta_dsl::parser::{
    Action, ActionLine, CallScene, CallTarget, ChoiceNode, CodeBlock, CueArgToken, CueCommandNode,
    GlobalSceneScope, KeyWords, Span,
};

fn gen_to_string<F>(f: F) -> String
where
    F: FnOnce(&mut LuaCodeGenerator<'_, Vec<u8>>) -> Result<(), TranspileError>,
{
    let mut output = Vec::new();
    {
        let mut cg = LuaCodeGenerator::new(&mut output);
        f(&mut cg).unwrap();
    }
    String::from_utf8(output).unwrap()
}

/// Test sink capturing each `record_scene(join_key, span)` notification as
/// `(join_key, span.start_line)`. Leaves `record_line` as the only required
/// method; `record_scene` is overridden to observe scene recording.
#[derive(Default)]
struct CapturingSceneSink {
    scenes: Vec<(String, u32)>,
}

impl SourceMapSink for CapturingSceneSink {
    fn record_line(&mut self, _lua_line: u32, _pasta_line: u32) {}
    fn record_scene(&mut self, scene_join_key: &str, span: Span) {
        self.scenes
            .push((scene_join_key.to_string(), span.start_line as u32));
    }
}

fn talk_line(actor: &str, text: &str) -> LocalSceneItem {
    LocalSceneItem::ActionLine(ActionLine {
        actor: actor.to_string(),
        actions: vec![Action::Talk {
            text: text.to_string(),
            span: Span::default(),
        }],
        span: Span::default(),
    })
}

fn call_item(target: &str) -> LocalSceneItem {
    LocalSceneItem::CallScene(CallScene {
        target: CallTarget::Static(target.to_string()),
        args: None,
        exact: false,
        span: Span::default(),
    })
}

// ------------------------------------------------------------------
// generate_actor filters
// ------------------------------------------------------------------

/// Actor generation skips empty word definitions and expands ONLY
/// `lua`-language code blocks (other languages are silently dropped).
#[test]
fn actor_skips_empty_words_and_non_lua_code_blocks() {
    let actor = ActorScope {
        name: "さくら".to_string(),
        attrs: vec![],
        words: vec![
            KeyWords {
                names: vec!["空".to_string()],
                words: vec![], // empty -> skipped entirely
                weight_spans: vec![],
                span: Span::default(),
            },
            KeyWords {
                names: vec!["通常".to_string()],
                words: vec!["\\s[0]".to_string()],
                weight_spans: vec![],
                span: Span::default(),
            },
        ],
        var_sets: vec![],
        code_blocks: vec![
            CodeBlock {
                language: Some("rust".to_string()),
                content: "fn ignored() {}".to_string(),
                span: Span::default(),
            },
            CodeBlock {
                language: Some("lua".to_string()),
                content: "function ACTOR.時刻(act)\nend".to_string(),
                span: Span::default(),
            },
            CodeBlock {
                language: None,
                content: "also ignored".to_string(),
                span: Span::default(),
            },
        ],
        span: Span::default(),
    };

    let text = gen_to_string(|cg| cg.generate_actor(&actor));

    assert!(
        text.contains("local ACTOR = PASTA.create_actor(\"さくら\")"),
        "actor header missing: {}",
        text
    );
    assert!(
        !text.contains("ACTOR:create_word(\"空\")"),
        "empty word definition must be skipped: {}",
        text
    );
    assert!(
        text.contains("ACTOR:create_word(\"通常\")"),
        "non-empty word definition must be emitted: {}",
        text
    );
    assert!(
        text.contains("function ACTOR.時刻(act)"),
        "lua code block must be expanded: {}",
        text
    );
    assert!(
        !text.contains("fn ignored") && !text.contains("also ignored"),
        "non-lua code blocks must be dropped: {}",
        text
    );
    assert!(
        text.ends_with("end\n") && !text.ends_with("\n\n"),
        "block closed via end_block without a trailing blank line: {}",
        text
    );
}

// ------------------------------------------------------------------
// generate_local_scene: naming and spot initialization
// ------------------------------------------------------------------

fn local_scene(name: Option<&str>) -> LocalSceneScope {
    LocalSceneScope {
        name: name.map(|s| s.to_string()),
        attrs: vec![],
        items: vec![],
        code_blocks: vec![],
        span: Span::default(),
    }
}

fn scene_actors() -> Vec<SceneActorItem> {
    vec![
        SceneActorItem {
            name: "さくら".to_string(),
            number: 0,
            span: Span::default(),
        },
        SceneActorItem {
            name: "うにゅう".to_string(),
            number: 10,
            span: Span::default(),
        },
    ]
}

/// The anonymous start scene (name=None, counter=0) is named `__start__`
/// and emits actor initialization: `clear_spot` THEN each `set_spot` in
/// declaration order with the precomputed numbers.
#[test]
fn start_scene_emits_clear_spot_then_set_spots_in_order() {
    let text = gen_to_string(|cg| {
        cg.generate_local_scene(&local_scene(None), 0, &scene_actors(), "会話#1", "会話")
    });

    assert!(
        text.contains("function SCENE.__start__(act, ...)"),
        "start scene fn name: {}",
        text
    );
    let clear = text.find("act:clear_spot()").expect("clear_spot present");
    let spot1 = text
        .find("act:set_spot(\"さくら\", 0)")
        .expect("first set_spot present");
    let spot2 = text
        .find("act:set_spot(\"うにゅう\", 10)")
        .expect("second set_spot present");
    assert!(
        clear < spot1 && spot1 < spot2,
        "order must be clear_spot -> set_spot(さくら) -> set_spot(うにゅう): {}",
        text
    );
}

/// A named local scene uses `{sanitized}_{counter}` and does NOT emit the
/// spot-initialization block even when actors exist (counter != 0).
#[test]
fn named_scene_uses_counter_suffix_and_skips_spot_init() {
    let text = gen_to_string(|cg| {
        cg.generate_local_scene(
            &local_scene(Some("会話")),
            2,
            &scene_actors(),
            "会話#1",
            "会話",
        )
    });

    assert!(
        text.contains("function SCENE.会話_2(act, ...)"),
        "per-name counter suffix: {}",
        text
    );
    assert!(
        !text.contains("clear_spot") && !text.contains("set_spot"),
        "spot init is __start__-only: {}",
        text
    );
    // Session initialization is always present.
    assert!(text.contains("local args = { ... }"), "{}", text);
    assert!(
        text.contains(r#"local save, var = act:init_scene(SCENE, "会話", "会話", "会話_2", args)"#),
        "{}",
        text
    );
}

/// A start scene with NO actors emits no spot block at all.
#[test]
fn start_scene_without_actors_emits_no_spot_block() {
    let text =
        gen_to_string(|cg| cg.generate_local_scene(&local_scene(None), 0, &[], "会話#1", "会話"));
    assert!(
        !text.contains("clear_spot") && !text.contains("set_spot"),
        "no actors -> no spot init: {}",
        text
    );
}

// ------------------------------------------------------------------
// Tail call optimization in generate_local_scene_items
// ------------------------------------------------------------------

/// When the LAST item is a scene call, it gets the `return ` TCO prefix;
/// a scene call in non-tail position does not.
#[test]
fn tco_return_only_for_trailing_call_scene() {
    let tail = gen_to_string(|cg| {
        cg.generate_local_scene_items(&[talk_line("さくら", "やあ"), call_item("次")])
    });
    assert!(
        tail.contains("return act:call(SCENE.__global_name__, \"次\""),
        "trailing call must be a tail call: {}",
        tail
    );

    let non_tail = gen_to_string(|cg| {
        cg.generate_local_scene_items(&[call_item("次"), talk_line("さくら", "やあ")])
    });
    assert!(
        non_tail.contains("act:call_restore(SCENE.__global_name__, \"次\"")
            && !non_tail.contains("return act:call"),
        "non-trailing call must NOT get return prefix: {}",
        non_tail
    );
}

/// The line marker goes only before action lines and continuation lines:
/// var sets, calls and choices get none.
#[test]
fn line_marker_only_on_action_and_continuation_lines() {
    use pasta_dsl::parser::{ContinueAction, Expr, SetValue, VarScope, VarSet};
    let text = gen_to_string(|cg| {
        cg.generate_local_scene_items(&[
            LocalSceneItem::VarSet(VarSet {
                name: Some("x".to_string()),
                scope: VarScope::Local,
                value: SetValue::Expr(Expr::Integer(1)),
                span: Span::default(),
            }),
            talk_line("さくら", "やあ"),
            LocalSceneItem::ContinueAction(ContinueAction {
                actions: vec![Action::Talk {
                    text: "続き".to_string(),
                    span: Span::default(),
                }],
                span: Span::default(),
            }),
            choice_item("はい", None),
            call_item("次"),
        ])
    });
    let lines: Vec<&str> = text.lines().collect();
    let markers: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].starts_with("act:line("))
        .collect();
    assert_eq!(
        markers.len(),
        2,
        "one marker per action/continuation line: {}",
        text
    );
    for i in markers {
        assert!(
            lines[i + 1].starts_with("act:actor_proxy("),
            "marker must directly precede the line's actions: {}",
            text
        );
    }
}

// ------------------------------------------------------------------
// Choice and !select cue command
// ------------------------------------------------------------------

fn choice_item(target: &str, label: Option<&str>) -> LocalSceneItem {
    LocalSceneItem::Choice(ChoiceNode {
        target: target.to_string(),
        label: label.map(|s| s.to_string()),
        label_items: vec![],
        conds: vec![],
        span: Span::new(1, 1, 1, 5, 0, 9),
    })
}

/// Choice display text: explicit label wins; otherwise the target id is
/// reused as the display string.
#[test]
fn choice_uses_label_or_falls_back_to_target() {
    let labeled =
        gen_to_string(|cg| cg.generate_local_scene_items(&[choice_item("はい", Some("Yes"))]));
    assert_eq!(labeled, "act:choice(\"はい\", \"Yes\")\n");

    let fallback = gen_to_string(|cg| cg.generate_local_scene_items(&[choice_item("はい", None)]));
    assert_eq!(fallback, "act:choice(\"はい\", \"はい\")\n");
}

fn parsed_choice(line: &str) -> String {
    let file = pasta_dsl::parse_str(&format!("＊メニュー\n{line}\n"), "t.pasta").unwrap();
    let pasta_dsl::parser::FileItem::GlobalSceneScope(scene) = &file.items[0] else {
        unreachable!()
    };
    gen_to_string(|cg| cg.generate_local_scene_items(&scene.local_scenes[0].items))
}

/// 字だけの表示の字は文字列のまま。変数・単語・関数があれば、出す時に組み立てる関数を渡す
#[test]
fn choice_label_with_references_becomes_a_deferred_parts_function() {
    assert_eq!(
        parsed_choice("　＠？はい「Yes, sir」"),
        "act:choice(\"はい\", \"Yes, sir\")\n"
    );
    assert_eq!(
        parsed_choice("　＠？a「１　＄一＾表題（＄＊数）」　＆＄一"),
        "act:choice(\"a\", function() return { { \"１　\" }, { PASTA.field(var.一, \"表題\"), \"var.一＾表題\" }, { \"（\" }, { save.数, \"save.数\" }, { \"）\" } } end, { { key = \"＄一\" } })\n"
    );
    assert_eq!(
        parsed_choice("　＠？a「＠場所＠関数（１）＠＄名前　＠＠」"),
        "act:choice(\"a\", function() return { { act:word(\"場所\") }, { (act:expr_fn(\"関数\", 1)) }, { act:word(var.名前, \"var.名前\") }, { \"＠\" } } end)\n"
    );
}

fn select_cmd(command: &str, args: Vec<CueArgToken>) -> LocalSceneItem {
    LocalSceneItem::CueCommand(CueCommandNode {
        command: command.to_string(),
        scope: None,
        args,
        span: Span::new(1, 1, 1, 8, 0, 12),
    })
}

/// `!select` argument rendering: a float WITH a fractional part is kept
/// as-is (`2.5`), while a non-numeric first arg renders as `nil`.
/// (Integer and fract==0 float cases are covered by the transpile
/// integration tests.)
#[test]
fn choice_timeout_keeps_fractional_float_and_defaults_to_nil() {
    let fractional = gen_to_string(|cg| {
        cg.generate_local_scene_items(&[select_cmd("select", vec![CueArgToken::Float(2.5)])])
    });
    assert_eq!(fractional, "act:choice_timeout(2.5)\n");

    let ident_arg = gen_to_string(|cg| {
        cg.generate_local_scene_items(&[select_cmd(
            "select",
            vec![CueArgToken::Ident("fast".to_string())],
        )])
    });
    assert_eq!(ident_arg, "act:choice_timeout(nil)\n");
}

#[test]
fn choice_line_emits_conds_as_third_argument() {
    use pasta_dsl::parser::{AttrBody, AttrValue, CmpOp};
    let cond_choice = |conds| {
        let LocalSceneItem::Choice(mut c) = choice_item("手を振る", Some("手を振ってみる"))
        else {
            unreachable!()
        };
        c.conds = conds;
        gen_to_string(|cg| cg.generate_local_scene_items(&[LocalSceneItem::Choice(c)]))
    };
    let cond = attr(
        "＄＊スロット訪ねた数",
        AttrBody::Cond {
            op: CmpOp::Ge,
            value: AttrValue::Integer(3),
        },
    );
    assert_eq!(
        cond_choice(vec![cond.clone()]),
        "act:choice(\"手を振る\", \"手を振ってみる\", { { key = \"＄＊スロット訪ねた数\", op = \">=\", value = 3 } })\n"
    );
    assert_eq!(
        cond_choice(vec![attr("＄済み", AttrBody::Flag)]),
        "act:choice(\"手を振る\", \"手を振ってみる\", { { key = \"＄済み\" } })\n"
    );
    assert_eq!(
        cond_choice(vec![cond, attr("＄済み", AttrBody::Flag)]),
        "act:choice(\"手を振る\", \"手を振ってみる\", { { key = \"＄＊スロット訪ねた数\", op = \">=\", value = 3 }, { key = \"＄済み\" } })\n"
    );
}

#[test]
fn choice_timeout_second_argument_is_the_target_name() {
    for second in [
        CueArgToken::Ident("時間切れ".to_string()),
        CueArgToken::StringLiteral("時間切れ".to_string()),
    ] {
        let out = gen_to_string(|cg| {
            cg.generate_local_scene_items(&[select_cmd(
                "select",
                vec![CueArgToken::Integer(20000), second.clone()],
            )])
        });
        assert_eq!(out, "act:choice_timeout(20000, \"時間切れ\")\n");
    }
    let none = gen_to_string(|cg| {
        cg.generate_local_scene_items(&[select_cmd("select", vec![CueArgToken::Integer(20000)])])
    });
    assert_eq!(none, "act:choice_timeout(20000)\n");
    let no_args =
        gen_to_string(|cg| cg.generate_local_scene_items(&[select_cmd("select", vec![])]));
    assert_eq!(no_args, "act:choice_timeout(nil)\n");
}

/// `!select` float milliseconds use one format without an i64 cast:
/// no saturation for huge values, and `-0.0` stays `0`.
#[test]
fn choice_timeout_float_ms_do_not_saturate() {
    for (ms, expected) in [
        (10.0, "10"),
        (2.5, "2.5"),
        (1e19, "10000000000000000000"),
        (-0.0, "0"),
    ] {
        let out = gen_to_string(|cg| {
            cg.generate_local_scene_items(&[select_cmd("select", vec![CueArgToken::Float(ms)])])
        });
        assert_eq!(out, format!("act:choice_timeout({expected})\n"), "{ms}");
    }
}

/// Non-`select` cue commands generate one `act:cue(...)` line.
#[test]
fn non_select_cue_command_emits_act_cue() {
    let text = gen_to_string(|cg| {
        cg.generate_local_scene_items(&[select_cmd(
            "emote",
            vec![CueArgToken::Ident("smile".to_string())],
        )])
    });
    assert_eq!(text, "act:cue(\"emote\", nil, { n = 1, \"smile\" })\n");
}

// ------------------------------------------------------------------
// Scene recording for source-map join
//
// `generate_global_scene` / `generate_local_scene` must funnel each scene's
// deterministic join key + `.pasta` span to the sink via `record_scene`,
// adjacent to the existing `record_span_since` header recording. The join_key encoding
// (see scope_gen.rs `record_scene_span` doc) carries: global/local kind + nesting
// level, the parent-global reference for locals, and per-base occurrence order
// (globals' occurrence == runtime `create_scene` counter order). The captured
// (join_key, start_line) pairs let finalize reconstruct end_line/level and join
// the runtime identity (e.g. `会話_1`).
// ------------------------------------------------------------------

/// Build a named local scene with an explicit span (start_line carried into the
/// join-key capture). `end_byte` is non-zero so the span is `is_valid()`.
fn named_local_with_span(name: &str, start_line: usize) -> LocalSceneScope {
    LocalSceneScope {
        name: Some(name.to_string()),
        attrs: vec![],
        items: vec![],
        code_blocks: vec![],
        span: Span::new(
            start_line,
            1,
            start_line + 1,
            1,
            (start_line - 1) * 10,
            start_line * 10,
        ),
    }
}

/// A global scene with a valid header span at `start_line` and the given locals.
fn global_scene_with(
    name: &str,
    start_line: usize,
    locals: Vec<LocalSceneScope>,
) -> GlobalSceneScope {
    let mut scene = GlobalSceneScope::new(name.to_string());
    scene.span = Span::new(
        start_line,
        1,
        start_line + 1,
        1,
        (start_line - 1) * 10,
        start_line * 10,
    );
    scene.local_scenes = locals;
    scene
}

/// `record_scene` is invoked for BOTH the global header and each local scene
/// function, with deterministic join keys and the `.pasta` header `start_line`.
///
/// - Global key encodes kind (`G`), sanitized base, and per-base occurrence order
///   (the `counter` argument == runtime `create_scene` order).
/// - Local key encodes kind (`L`), the parent base + parent occurrence, and the
///   code_gen-computed local fn name (`{sanitize}_{counter}`), so nesting level
///   and parent reference are recoverable at finalize.
#[test]
fn global_and_local_scenes_record_join_keys_and_header_lines() {
    let mut sink = CapturingSceneSink::default();
    let attrs = Vec::<pasta_dsl::parser::Attr>::new();

    // 会話 at .pasta line 3, containing a named local 挨拶 at line 5, plus the
    // anonymous start scene (line == global header span line, counter 0).
    let scene = global_scene_with(
        "会話",
        3,
        vec![
            LocalSceneScope {
                name: None,
                attrs: vec![],
                items: vec![],
                code_blocks: vec![],
                span: Span::new(3, 1, 4, 1, 20, 30),
            },
            named_local_with_span("挨拶", 5),
        ],
    );

    {
        let mut output = Vec::new();
        let mut cg = LuaCodeGenerator::new(&mut output);
        cg.set_source_map(&mut sink);
        // counter == 1: first occurrence of base 会話 (matches runtime 会話_1).
        cg.generate_global_scene(&scene, &scene.name, 1, &attrs)
            .unwrap();
    }

    // Global header recorded first, then locals in source order.
    assert_eq!(
        sink.scenes,
        vec![
            ("G:会話#1".to_string(), 3),
            ("L:会話#1:__start__".to_string(), 3),
            ("L:会話#1:挨拶_1".to_string(), 5),
        ],
        "captured (join_key, start_line) entries: {:?}",
        sink.scenes
    );
}

/// Two global scenes sharing a base name get distinct per-base occurrence
/// counters in their join keys, matching the runtime `create_scene` counter
/// order (会話_1, 会話_2). This is the property finalize relies on to join the
/// runtime identity back to the recorded span.
#[test]
fn same_base_global_scenes_get_incrementing_occurrence_in_join_key() {
    let mut sink = CapturingSceneSink::default();
    let attrs = Vec::<pasta_dsl::parser::Attr>::new();

    let first = global_scene_with("会話", 3, vec![]);
    let second = global_scene_with("会話", 10, vec![]);

    {
        let mut output = Vec::new();
        let mut cg = LuaCodeGenerator::new(&mut output);
        cg.set_source_map(&mut sink);
        cg.generate_global_scene(&first, &first.name, 1, &attrs)
            .unwrap();
        cg.generate_global_scene(&second, &second.name, 2, &attrs)
            .unwrap();
    }

    assert_eq!(
        sink.scenes,
        vec![("G:会話#1".to_string(), 3), ("G:会話#2".to_string(), 10)],
        "per-base occurrence order must match runtime counter order: {:?}",
        sink.scenes
    );
}

/// 照合用の名前が重なるローカルシーン（`・挨拶・1` と `・挨拶_1`。どちらも `挨拶_1`）は
/// 照合用の名前ごとに数えるので、別々の関数（`挨拶_1_1`・`挨拶_1_2`）になり上書きされない。
#[test]
fn local_scenes_with_same_sanitized_name_get_distinct_counters() {
    let attrs = Vec::<pasta_dsl::parser::Attr>::new();
    let scene = global_scene_with(
        "会話",
        3,
        vec![
            named_local_with_span("挨拶・1", 5),
            named_local_with_span("挨拶_1", 8),
        ],
    );
    let text = gen_to_string(|cg| cg.generate_global_scene(&scene, &scene.name, 1, &attrs));
    assert!(text.contains("function SCENE.挨拶_1_1(act, ...)"), "{text}");
    assert!(text.contains("function SCENE.挨拶_1_2(act, ...)"), "{text}");
    // init_scene には記号を直す前の書いた名前を渡す
    assert!(
        text.contains(r#"act:init_scene(SCENE, "会話", "挨拶・1", "挨拶_1_1", args)"#),
        "{text}"
    );
    assert!(
        text.contains(r#"act:init_scene(SCENE, "会話", "挨拶_1", "挨拶_1_2", args)"#),
        "{text}"
    );
}

/// 別名で置き換えた宣言名（`OnTalk`）は登録に使い、`init_scene` には書いた名前（`会話`）を
/// 渡す。`__start__` はローカルシーン名の代わりに `nil` を渡し、登録名と `args` を続ける。
/// 最後の行の対応はトランスパイラが整形の後に埋めるので、生成器だけでは出ない。
#[test]
fn init_scene_receives_written_global_name_not_alias() {
    let attrs = Vec::<pasta_dsl::parser::Attr>::new();
    let scene = global_scene_with(
        "会話",
        3,
        vec![
            LocalSceneScope {
                name: None,
                attrs: vec![],
                items: vec![],
                code_blocks: vec![],
                span: Span::default(),
            },
            named_local_with_span("挨拶", 5),
        ],
    );
    let text = gen_to_string(|cg| cg.generate_global_scene(&scene, "OnTalk", 1, &attrs));
    assert!(text.contains(r#"PASTA.create_scene("OnTalk")"#), "{text}");
    let inits: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| l.contains("act:init_scene("))
        .collect();
    assert_eq!(
        inits,
        vec![
            r#"local save, var = act:init_scene(SCENE, "会話", nil, "__start__", args)"#,
            r#"local save, var = act:init_scene(SCENE, "会話", "挨拶", "挨拶_1", args)"#,
        ],
        "{text}"
    );
}

// ------------------------------------------------------------------
// 属性の文を create_scene の行に続ける

fn attr(key: &str, body: pasta_dsl::parser::AttrBody) -> pasta_dsl::parser::Attr {
    pasta_dsl::parser::Attr {
        key: key.to_string(),
        body,
        span: Span::default(),
    }
}

/// 属性のあるグローバルと名前のあるローカルにだけ、同じ行の後ろへ `; ` で文が続く。
/// 項目は宣言・条件・フラグの 3 形で、文字列は文字列化、整数・小数は数の字句のまま。
/// 「」で囲んだ宣言の値にだけ `quoted = true` が付き、条件には付かない。
#[test]
fn attrs_follow_create_scene_on_the_same_line() {
    use pasta_dsl::parser::{AttrBody, AttrValue, CmpOp};
    let mut with_attr = named_local_with_span("選択肢", 5);
    with_attr.attrs = vec![attr("優先", AttrBody::Decl(AttrValue::Integer(3)))];
    let scene = global_scene_with(
        "会話",
        3,
        vec![
            LocalSceneScope {
                name: None,
                attrs: vec![],
                items: vec![],
                code_blocks: vec![],
                span: Span::default(),
            },
            with_attr,
            named_local_with_span("無し", 8),
        ],
    );
    let attrs = vec![
        attr("背景", AttrBody::Decl(AttrValue::AttrString("教室".into()))),
        attr("題", AttrBody::Decl(AttrValue::String("".into()))),
        attr(
            "＄＊経験値",
            AttrBody::Cond {
                op: CmpOp::Ge,
                value: AttrValue::Integer(500),
            },
        ),
        attr("率", AttrBody::Decl(AttrValue::Float(1.5))),
        attr("零", AttrBody::Decl(AttrValue::Float(-0.0))),
        attr("＄済み", AttrBody::Flag),
        attr(
            "＄天気",
            AttrBody::Cond {
                op: CmpOp::Eq,
                value: AttrValue::String("晴れ".into()),
            },
        ),
    ];
    let text = gen_to_string(|cg| cg.generate_global_scene(&scene, &scene.name, 1, &attrs));
    let line = text
        .lines()
        .find(|l| l.contains("PASTA.create_scene("))
        .unwrap()
        .trim();
    assert_eq!(
        line,
        concat!(
            r#"local SCENE = PASTA.create_scene("会話"); "#,
            r#"PASTA.set_scene_attrs(SCENE, "__start__", { { key = "背景", value = "教室" }, "#,
            r#"{ key = "題", value = "", quoted = true }, { key = "＄＊経験値", op = ">=", value = 500 }, "#,
            r#"{ key = "率", value = 1.5 }, { key = "零", value = 0 }, { key = "＄済み" }, "#,
            r#"{ key = "＄天気", op = "=", value = "晴れ" } }); "#,
            r#"PASTA.set_scene_attrs(SCENE, "選択肢_1", { { key = "優先", value = 3 } })"#,
        ),
        "{text}"
    );
}

/// 属性の無いシーンは何も出さず、属性があっても行の数は変わらない。
#[test]
fn attrs_do_not_change_line_count_or_attrless_output() {
    use pasta_dsl::parser::{AttrBody, AttrValue};
    let mut local = named_local_with_span("挨拶", 5);
    let scene = global_scene_with("会話", 3, vec![local.clone()]);
    let none = Vec::<pasta_dsl::parser::Attr>::new();
    let plain = gen_to_string(|cg| cg.generate_global_scene(&scene, &scene.name, 1, &none));
    assert!(!plain.contains("set_scene_attrs"), "{plain}");
    assert!(
        plain
            .lines()
            .any(|l| l.trim() == r#"local SCENE = PASTA.create_scene("会話")"#),
        "{plain}"
    );

    local.attrs = vec![attr("優先", AttrBody::Decl(AttrValue::Integer(1)))];
    let scene2 = global_scene_with("会話", 3, vec![local]);
    let g = vec![attr(
        "背景",
        AttrBody::Decl(AttrValue::AttrString("教室".into())),
    )];
    let rich = gen_to_string(|cg| cg.generate_global_scene(&scene2, &scene2.name, 1, &g));
    assert_eq!(plain.lines().count(), rich.lines().count(), "{rich}");
    // create_scene の行のほかは同じ
    let differing: Vec<_> = plain
        .lines()
        .zip(rich.lines())
        .filter(|(a, b)| a != b)
        .collect();
    assert_eq!(differing.len(), 1, "{differing:?}");
    assert!(differing[0].1.contains("set_scene_attrs"), "{differing:?}");
}
