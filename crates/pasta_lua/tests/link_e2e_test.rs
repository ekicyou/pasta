//! リンクの端から端のテスト（辞書の読み込みからクリックの応答まで）。
//!
//! 一時ゴーストを `PastaLoader::load_with_config` で読み込み、`SHIORI.request` の応答を比べる。
//! クリックには、出力の `\_a[飛び先,登録名]` から読み取った値を渡す。
//! `PASTA_DEBUG` の中和は `common` の `#[ctor]` に従う。

mod common;

use std::path::PathBuf;

use pasta_lua::mlua::{Function, Table};
use pasta_lua::{PastaLoader, PastaLuaRuntime, RuntimeConfig};
use tempfile::TempDir;

const LINK_DIC: &str = "\
＊OnTestTopic
　＞話題（「甲」）

＊話題
　＄気分＝「高い」
　さくら：今日は＠？散歩「お散歩」か＠？五月晴れ　だね

　・散歩
　　さくら：話題の散歩＄気分　＄０　＄ｒ０　＄hour

＊五月晴れ
　さくら：梅雨の晴れ間＄気分　＄０　＄ｒ０　＄hour

＊散歩
　さくら：グローバルの散歩

＊OnTestPlain
　さくら：リンクなし

　・散歩
　　さくら：別の散歩＄ｒ０

＊OnTestLater
　＄気分＝「低い」
　さくら：また＠？散歩　しよう

　・散歩
　　さくら：後の散歩＄気分

＊OnTestHandWritten
　＄気分＝「普通」
　さくら：\\_a[散歩]手書き\\_aと＠？散歩　だよ

　・散歩
　　さくら：手書きの散歩＄気分

＊OnTestUnmet
　＄気分＝「高い」
　さくら：＠？条件付き　と＠？昼寝　だよ

　・昼寝　＆＄気分＝「高い」
　　さくら：気分のよい昼寝

　・昼寝　＆＄気分＝「低い」
　　さくら：気分の悪い昼寝

＊条件付き　＆＄＊鍵＝１
　さくら：条件付きの飛び先

＊OnTestMixed
　＄気分＝「高い」
　さくら：＠？散歩　か＠？無い所　かな
　＠？泳ぐ
　！select（２００００、時間切れ）

　・散歩
　　さくら：混ぜた散歩＄気分

　・泳ぐ
　　さくら：混ぜた泳ぎ＄気分

　・時間切れ
　　さくら：混ぜた時間切れ＄気分
";

const STAGE_DIC: &str = "\
％さくら
　＠笑顔：\\s[5]

＊OnTestStage
　＆再生モード：演劇
　＄気分＝「高い」
　さくら：＠？用語　や＠？静か　や＠？無い所　や＠？設定画面「設定」。
　さくら：二行目。
　さくら：三行目。

＊OnTestStageChoice
　＆再生モード：演劇
　＄気分＝「高い」
　さくら：＠？用語　や＠？静か　や＠？無い所　かな。
　＠？進む
　＠？用語
　！select（２００００、時間切れ）

　・進む
　　さくら：進んだ＄気分

　・時間切れ
　　さくら：時間切れ＄気分

＊OnTestStageLinkOnly
　＆再生モード：演劇
　さくら：＠？用語
　さくら：次の行。

＊用語
　さくら：用語一＄気分
　さくら：用語二。

＊静か
　＄＊静かに走った＝１

＊設定画面
　＆再生モード：設定
　＄演劇＝＠中断中の演劇（）
　さくら：＠？用語　か＠？戻る　か＄演劇

　・戻る
　　＞演劇再開

＊OnTestTalk
　＄気分＝「高い」
　さくら：＠？用語　や＠？静か　や＠？無い所　や＠？表情　や＠？リンクだけ　だよ。
　＞チェイントーク
　さくら：後半。

＊表情
　さくら：＠笑顔

＊リンクだけ
　さくら：＠？用語
";

const TALK_INTERRUPT: &str = "
＊チェイントーク中断
　さくら：中断一。
　＞チェイントーク
　さくら：中断の続き。
";

const STAGE_INTERRUPT: &str = "
＊チェイントーク中断
　＆再生モード：演劇
　さくら：演劇の中断一。
　さくら：演劇の中断二。
";

/// 自然なおしゃべりの時機と同じく、待っている続きを返す。
const CONTINUE_LUA: &str = r#"
    require("pasta.shiori.event.register").OnTestContinue = function()
        return require("pasta.store").co_scene
    end
"#;

/// `main_lua` は `scripts/main.lua` の中身。`TempDir` はランタイムより長く持つ。
fn load_ghost(dic: &str, main_lua: Option<&str>) -> (TempDir, PastaLuaRuntime) {
    let temp = TempDir::new().unwrap();
    let base = temp.path();
    std::fs::create_dir_all(base.join("dic/test")).unwrap();
    std::fs::write(base.join("dic/test/link.pasta"), dic).unwrap();
    std::fs::write(
        base.join("pasta.toml"),
        "[loader]\ndebug_mode = true\n\n[actor.\"さくら\"]\nspot = 0\n",
    )
    .unwrap();
    if let Some(main_lua) = main_lua {
        std::fs::create_dir_all(base.join("scripts")).unwrap();
        std::fs::write(base.join("scripts/main.lua"), main_lua).unwrap();
    }

    let crate_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for sub in ["pasta_scripts", "scriptlibs"] {
        let dst = base.join(sub);
        std::fs::create_dir_all(&dst).unwrap();
        common::copy_dir_recursive(&crate_root.join(sub), &dst).unwrap();
    }
    let runtime =
        PastaLoader::load_with_config(base, RuntimeConfig::new()).expect("ghost must load");
    (temp, runtime)
}

/// `SHIORI.request` に `hour` 時の GET のリクエストを渡し、応答の文字列を返す。
fn request_at(runtime: &PastaLuaRuntime, hour: u32, id: &str, refs: &[&str]) -> String {
    let lua = runtime.lua();
    let req = lua.create_table().unwrap();
    req.set("id", id).unwrap();
    req.set("method", "get").unwrap();
    req.set("version", 30).unwrap();
    req.set("security_level", "local").unwrap();
    req.set("dic", lua.create_table().unwrap()).unwrap();
    let date = lua.create_table().unwrap();
    date.set("hour", hour).unwrap();
    req.set("date", date).unwrap();
    let reference = lua.create_table().unwrap();
    for (i, value) in refs.iter().enumerate() {
        reference.set(i, *value).unwrap();
    }
    req.set("reference", reference).unwrap();

    let shiori: Table = lua
        .load(r#"return require("pasta.shiori.entry")"#)
        .eval()
        .unwrap();
    shiori
        .get::<Function>("request")
        .unwrap()
        .call::<String>(req)
        .expect("SHIORI.request must return a response string")
}

fn request(runtime: &PastaLuaRuntime, id: &str, refs: &[&str]) -> String {
    request_at(runtime, 9, id, refs)
}

/// 200 OK の Value を返す。
fn value_of_200(response: &str) -> String {
    assert_eq!(
        response.lines().next(),
        Some("SHIORI/3.0 200 OK"),
        "200 expected: {response:?}"
    );
    response
        .lines()
        .find_map(|l| l.strip_prefix("Value: "))
        .unwrap_or_else(|| panic!("Value line expected: {response:?}"))
        .to_string()
}

fn value(runtime: &PastaLuaRuntime, id: &str, refs: &[&str]) -> String {
    value_of_200(&request(runtime, id, refs))
}

fn assert_204(response: &str) {
    assert!(
        response.starts_with("SHIORI/3.0 204 No Content"),
        "204 expected: {response:?}"
    );
}

/// 出力の `\_a[…]表示\_a` 1 つを、クリックの Reference の並び（表示・飛び先・登録名）で返す。
fn link(script: &str, target: &str) -> Vec<String> {
    script
        .split("\\_a[")
        .skip(1)
        .map(|rest| {
            let (args, rest) = rest.split_once(']').unwrap();
            let display = rest.split_once("\\_a").unwrap().0;
            std::iter::once(display)
                .chain(args.split(','))
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .find(|refs| refs[1] == target && refs.len() == 3)
        .unwrap_or_else(|| panic!("link to {target} with a scope expected: {script}"))
}

/// リンクを 15 時に押したときの応答。
fn click(runtime: &PastaLuaRuntime, refs: &[String]) -> String {
    let refs: Vec<&str> = refs.iter().map(String::as_str).collect();
    request_at(runtime, 15, "OnAnchorSelectEx", &refs)
}

#[track_caller]
fn assert_says(response: &str, expected: &str) {
    let script = value_of_200(response);
    assert!(
        script.starts_with(&format!("\\p[0]{expected}\\")),
        "{expected}: {script}"
    );
}

/// ローカルとグローバルの飛び先が、出した時のローカル変数と引数、押した時の Reference と日時で走る。
#[test]
fn click_runs_target_with_carried_values_and_click_event_variables() {
    let (_temp, runtime) = load_ghost(LINK_DIC, None);

    let script = value(&runtime, "OnTestTopic", &["出した時"]);
    let local = link(&script, "散歩");
    let scope = &local[2];
    assert!(
        script.contains(&format!(
            "今日は\\_a[散歩,{scope}]お散歩\\_aか\\_a[五月晴れ,{scope}]五月晴れ\\_aだね"
        )),
        "{script}"
    );
    assert!(!script.contains("\\q["), "{script}");
    assert_says(&click(&runtime, &local), "話題の散歩高い甲お散歩15");

    let script = value(&runtime, "OnTestTopic", &["出した時"]);
    let global = link(&script, "五月晴れ");
    assert_says(&click(&runtime, &global), "梅雨の晴れ間高い甲五月晴れ15");
}

/// ほかのシーンが走った後でも、Reference2 の登録名のシーンのローカルから探す。
/// Reference2 が無いか登録名でなければ、最後に走ったグローバルシーンから探す。
#[test]
fn reference2_decides_where_the_search_starts() {
    type Change = fn(&mut Vec<String>);
    let cases: [(&str, Change); 3] = [
        ("話題の散歩", |_| {}),
        ("別の散歩お散歩", |refs| {
            refs[2] = "無い登録名".to_string()
        }),
        ("別の散歩お散歩", |refs| refs.truncate(2)),
    ];
    for (expected, change) in cases {
        let (_temp, runtime) = load_ghost(LINK_DIC, None);
        let mut refs = link(&value(&runtime, "OnTestTopic", &[]), "散歩");
        value(&runtime, "OnTestPlain", &[]);
        change(&mut refs);
        let script = value_of_200(&click(&runtime, &refs));
        assert!(script.contains(expected), "{refs:?}: {script}");
        assert!(!script.contains("高い"), "{refs:?}: {script}");
    }
}

/// 引き継ぐ値は最後に返したさくらスクリプトの同じ名前のリンクの物で、前のリンクを押しても変わらない。
#[test]
fn old_link_takes_values_of_same_name_link_in_last_script() {
    let (_temp, runtime) = load_ghost(LINK_DIC, None);

    let old = link(&value(&runtime, "OnTestTopic", &[]), "散歩");
    value(&runtime, "OnTestLater", &[]);
    let script = value_of_200(&click(&runtime, &old));
    assert!(script.contains("話題の散歩低い"), "{script}");
}

/// 手書きの `\_a[ID]`（Reference2 なし）も同じ名前のシーンを走らせ、同じ名前のリンクの値を引き継ぐ。
#[test]
fn hand_written_anchor_runs_scene_of_the_same_name() {
    let (_temp, runtime) = load_ghost(LINK_DIC, None);

    let script = value(&runtime, "OnTestHandWritten", &[]);
    assert!(script.contains("\\_a[散歩]手書き\\_a"), "{script}");
    let refs = ["手書き", "散歩"].map(String::from);
    assert_says(&click(&runtime, &refs), "手書きの散歩普通");
}

/// 飛び先の条件は引き継いだ値で絞り、候補が残らなければ主語が `OnAnchorSelectEx ＞飛び先` の表記になる。
#[test]
fn target_conditions_filter_candidates_and_unmet_is_reported() {
    let (_temp, runtime) = load_ghost(LINK_DIC, None);

    let script = value(&runtime, "OnTestUnmet", &[]);
    assert_says(&click(&runtime, &link(&script, "昼寝")), "気分のよい昼寝");

    let script = value(&runtime, "OnTestUnmet", &[]);
    let unmet = link(&script, "条件付き");
    let notice = value_of_200(&click(&runtime, &unmet));
    assert!(
        notice.contains("【条件に合うシーンが無い：OnAnchorSelectEx ＞条件付き】")
            && !notice.contains("条件付きの飛び先"),
        "{notice}"
    );

    runtime.exec(r#"require("pasta.save")["鍵"] = 1"#).unwrap();
    assert_says(&click(&runtime, &unmet), "条件付きの飛び先");
}

/// 飛び先の無いクリックは 204 で、その後のリンク・選択肢・時間切れはクリックしなかったときと同じに動く。
#[test]
fn missing_target_is_204_and_leaves_links_choices_and_timeout() {
    let after = |missed: bool, act: &dyn Fn(&PastaLuaRuntime, &str) -> String| {
        let (_temp, runtime) = load_ghost(LINK_DIC, None);
        let script = value(&runtime, "OnTestMixed", &[]);
        if missed {
            let missing = link(&script, "無い所");
            assert_204(&click(&runtime, &missing));
            assert_204(&request(&runtime, "OnAnchorSelect", &[&missing[1]]));
        }
        act(&runtime, &script)
    };

    type Act = dyn Fn(&PastaLuaRuntime, &str) -> String;
    let cases: [(&str, &Act); 3] = [
        ("混ぜた散歩高い", &|rt, script| {
            click(rt, &link(script, "散歩"))
        }),
        ("混ぜた泳ぎ高い", &|rt, script| {
            let scope = &link(script, "散歩")[2];
            assert!(
                script.contains(&format!("\\q[泳ぐ,泳ぐ,{scope}]")),
                "{script}"
            );
            request(rt, "OnChoiceSelectEx", &["泳ぐ", "泳ぐ", scope])
        }),
        ("混ぜた時間切れ高い", &|rt, _| {
            request(rt, "OnChoiceTimeout", &[])
        }),
    ];
    for (expected, act) in cases {
        let response = after(true, act);
        assert_says(&response, expected);
        assert_eq!(response, after(false, act), "{expected}");
    }
}

/// 飛び先の無いクリックに続く `OnAnchorSelect` は、作者のシーンかハンドラへ行く。
#[test]
fn on_anchor_select_after_missing_target_reaches_author() {
    let scene = format!("{LINK_DIC}\n＊OnAnchorSelect\n　さくら：作者の受け口＄ｒ０\n");
    let handler = r#"
        require("pasta.shiori.event.register").OnAnchorSelect = function(act)
            return "\\p[0]作者の受け口" .. act.req.reference[0] .. "\\e"
        end
    "#;
    for (dic, main_lua) in [(scene.as_str(), None), (LINK_DIC, Some(handler))] {
        let (_temp, runtime) = load_ghost(dic, main_lua);
        let missing = link(&value(&runtime, "OnTestMixed", &[]), "無い所");
        assert_204(&click(&runtime, &missing));
        assert_says(
            &request(&runtime, "OnAnchorSelect", &[&missing[1]]),
            "作者の受け口無い所",
        );
    }
}

/// 作者の `＊OnAnchorSelectEx` のシーンは飛び先より先に走る。
#[test]
fn author_scene_wins_over_target() {
    let dic = format!("{LINK_DIC}\n＊OnAnchorSelectEx\n　さくら：作者のシーン＄ｒ１\n");
    let (_temp, runtime) = load_ghost(&dic, None);
    let refs = link(&value(&runtime, "OnTestTopic", &[]), "散歩");
    assert_says(&click(&runtime, &refs), "作者のシーン散歩");
}

/// 作者が登録した `OnAnchorSelectEx` のハンドラは、シーンも飛び先も探さずに使われる。
#[test]
fn author_handler_replaces_default() {
    let dic = format!("{LINK_DIC}\n＊OnAnchorSelectEx\n　さくら：作者のシーン＄ｒ１\n");
    let handler = r#"
        require("pasta.shiori.event.register").OnAnchorSelectEx = function(act)
            return "\\p[0]作者のハンドラ" .. act.req.reference[1] .. "\\e"
        end
    "#;
    let (_temp, runtime) = load_ghost(&dic, Some(handler));
    let refs = link(&value(&runtime, "OnTestTopic", &[]), "散歩");
    assert_says(&click(&runtime, &refs), "作者のハンドラ散歩");
}

fn click_target(runtime: &PastaLuaRuntime, script: &str, target: &str) -> String {
    click(runtime, &link(script, target))
}

/// 1 本の末尾の `\![raise,OnPlayNext,ID]` の ID を返す。
fn next_id(script: &str) -> String {
    let (_, rest) = script
        .rsplit_once("\\![raise,OnPlayNext,")
        .unwrap_or_else(|| panic!("raise OnPlayNext expected: {script}"));
    rest.split_once(']').unwrap().0.to_string()
}

/// クリック待ちの 1 本を進める。
fn play_next(runtime: &PastaLuaRuntime, script: &str) -> String {
    request(runtime, "OnPlayNext", &[&next_id(script)])
}

fn left_click(runtime: &PastaLuaRuntime) -> String {
    request(runtime, "OnMouseClick", &["10", "10", "0", "0", "", "0"])
}

fn saved(runtime: &PastaLuaRuntime, name: &str) -> Option<String> {
    runtime
        .lua()
        .load(format!(r#"return require("pasta.save")["{name}"]"#))
        .eval()
        .unwrap()
}

#[track_caller]
fn assert_contains(response: &str, expected: &str) {
    let script = value_of_200(response);
    assert!(script.contains(expected), "{expected}: {script}");
}

type Step = fn(&PastaLuaRuntime, &str) -> String;
type Touch = fn(&PastaLuaRuntime, &str);

/// 演劇の待ちに触れないはずの操作。どれも何も返さない。
const UNTOUCHING: [(&str, Touch); 3] = [
    ("飛び先なし", |rt, script| {
        assert_204(&click_target(rt, script, "無い所"));
        assert_204(&request(rt, "OnAnchorSelect", &["無い所"]));
    }),
    ("何も出さない飛び先", |rt, script| {
        assert_eq!(saved(rt, "静かに走った"), None);
        assert_204(&click_target(rt, script, "静か"));
        assert_eq!(saved(rt, "静かに走った").as_deref(), Some("1"));
        assert_204(&request(rt, "OnAnchorSelect", &["静か"]));
    }),
    ("OnAnchorEnter", |rt, script| {
        let refs = link(script, "用語");
        let refs: Vec<&str> = refs.iter().map(String::as_str).collect();
        assert_204(&request(rt, "OnAnchorEnter", &refs));
    }),
];

/// `event` の 1 本を待つ間に `UNTOUCHING` を行い、その後の応答が、行わなかったゴーストと同じかを比べる。
fn assert_untouched(event: &str, follow_ups: &[(&str, Step)]) {
    let run = |touch: Option<Touch>, follow_up: Step| {
        let (_temp, runtime) = load_ghost(STAGE_DIC, None);
        let script = value(&runtime, event, &[]);
        if let Some(touch) = touch {
            touch(&runtime, &script);
        }
        follow_up(&runtime, &script)
    };
    for (expected, follow_up) in follow_ups {
        let plain = run(None, *follow_up);
        assert_contains(&plain, expected);
        for (name, touch) in UNTOUCHING {
            assert_eq!(
                run(Some(touch), *follow_up),
                plain,
                "{name} の後の {expected}"
            );
        }
    }
}

/// 飛び先が無い・何も出さないクリックと `OnAnchorEnter` は、演劇のクリック待ち・続き・リンクを変えない。
#[test]
fn click_without_output_leaves_stage_waiting_line() {
    assert_untouched(
        "OnTestStage",
        &[
            ("二行目。", |rt, _| left_click(rt)),
            ("三行目。", |rt, script| {
                play_next(rt, &value_of_200(&play_next(rt, script)))
            }),
            ("用語一高い", |rt, script| {
                click_target(rt, script, "用語")
            }),
            ("]設定\\_a。", |rt, _| request(rt, "OnSecondChange", &[])),
        ],
    );
}

/// 演劇の選択肢待ちでも同じで、選択肢と時間切れの飛び先も残る。
#[test]
fn click_without_output_leaves_stage_choices_and_timeout() {
    assert_untouched(
        "OnTestStageChoice",
        &[
            ("進んだ高い", |rt, script| {
                let scope = &link(script, "用語")[2];
                request(rt, "OnChoiceSelectEx", &["進む", "進む", scope])
            }),
            ("時間切れ高い", |rt, _| {
                request(rt, "OnChoiceTimeout", &[])
            }),
            ("用語一高い", |rt, script| {
                click_target(rt, script, "用語")
            }),
            ("\\q[進む,進む,", |rt, _| {
                request(rt, "OnSecondChange", &[])
            }),
        ],
    );
}

/// 1 本を返した飛び先は、`＆再生モード` が無くても選ばれ、演劇の続きを飛び先の続きに置き換える。
#[test]
fn speaking_target_replaces_stage_continuation() {
    let (_temp, runtime) = load_ghost(STAGE_DIC, None);
    let stage = value(&runtime, "OnTestStage", &[]);

    let first = click_target(&runtime, &stage, "用語");
    assert_says(&first, "用語一高い");
    assert_204(&play_next(&runtime, &stage));

    let second = play_next(&runtime, &value_of_200(&first));
    assert_says(&second, "用語二。");
    assert_204(&play_next(&runtime, &value_of_200(&second)));
    assert_204(&left_click(&runtime));
}

/// 演劇の `＊チェイントーク中断` は、飛び先の 1 本の代わりに出て、続きも中断のシーンの続きになる。
#[test]
fn interrupt_scene_replaces_target_line_in_stage() {
    let (_temp, runtime) = load_ghost(
        &format!("{STAGE_DIC}{TALK_INTERRUPT}{STAGE_INTERRUPT}"),
        None,
    );
    let stage = value(&runtime, "OnTestStage", &[]);

    assert_204(&click_target(&runtime, &stage, "静か"));
    let first = click_target(&runtime, &stage, "用語");
    assert_says(&first, "演劇の中断一。");
    assert!(!first.contains("用語"), "{first}");
    assert_204(&play_next(&runtime, &stage));

    let second = play_next(&runtime, &value_of_200(&first));
    assert_says(&second, "演劇の中断二。");
    assert_204(&play_next(&runtime, &value_of_200(&second)));
}

/// 設定の飛び先は演劇中断になり、`＞演劇再開` で待っていた 1 本へ戻る。戻った 1 本のリンクも値を引き継ぐ。
#[test]
fn setting_target_returns_to_waiting_line() {
    let next: [(&str, Step); 2] = [
        ("二行目。", |rt, script| play_next(rt, script)),
        ("用語一高い", |rt, script| {
            click_target(rt, script, "用語")
        }),
    ];
    for (expected, step) in next {
        let (_temp, runtime) = load_ghost(STAGE_DIC, None);
        let stage = value(&runtime, "OnTestStage", &[]);
        let (stage_line, _) = stage.split_once("\\_w[").unwrap();
        let stage_links = stage_line.strip_prefix("\\p[0]").unwrap();

        let setting = value_of_200(&click_target(&runtime, &stage, "設定画面"));
        assert!(setting.starts_with("\\__v[disable]"), "{setting}");
        assert!(setting.contains("か1"), "{setting}");
        assert_204(&play_next(&runtime, &stage));

        let again = value_of_200(&click_target(&runtime, &setting, "戻る"));
        assert!(again.contains(stage_links), "{stage_links}: {again}");
        assert_says(&step(&runtime, &again), expected);
    }
}

/// 設定の間のリンクも、`＆再生モード` の無い飛び先を選び、設定の 1 本として返す。
#[test]
fn link_in_setting_finds_target_without_play_mode() {
    let (_temp, runtime) = load_ghost(STAGE_DIC, None);
    let stage = value(&runtime, "OnTestStage", &[]);
    let setting = value_of_200(&click_target(&runtime, &stage, "設定画面"));

    let target = value_of_200(&click_target(&runtime, &setting, "用語"));
    assert!(target.starts_with("\\__v[disable]\\p[0]用語一"), "{target}");
    assert_contains(&play_next(&runtime, &target), "用語二。");
}

/// 既読スキップモードの間に押したリンクは、同じ飛び先の選択肢と同じ応答で、既読の飛び先ならモードは入のまま。
#[test]
fn read_skip_mode_stays_on_like_choice() {
    let select: [(&str, Step); 2] = [
        ("リンク", |rt, script| click_target(rt, script, "用語")),
        ("選択肢", |rt, script| {
            let scope = &link(script, "用語")[2];
            request_at(rt, 15, "OnChoiceSelectEx", &["用語", "用語", scope])
        }),
    ];
    let run = |read: bool, step: Step| {
        let (_temp, runtime) = load_ghost(STAGE_DIC, None);
        let mut script = value(&runtime, "OnTestStageChoice", &[]);
        if read {
            click_target(&runtime, &script, "用語");
            script = value(&runtime, "OnTestStageChoice", &[]);
        }
        runtime
            .exec(r#"require("pasta.save")["既読スキップモード"] = "入""#)
            .unwrap();
        for quiet in ["無い所", "静か"] {
            assert_204(&click_target(&runtime, &script, quiet));
            assert_eq!(
                saved(&runtime, "既読スキップモード").as_deref(),
                Some("入"),
                "{quiet}"
            );
        }
        let response = step(&runtime, &script);
        (response, saved(&runtime, "既読スキップモード").unwrap())
    };

    for (name, step) in select {
        let (response, mode) = run(true, step);
        let script = value_of_200(&response);
        assert_eq!(
            script,
            format!(
                "\\_q\\p[0]用語一高い\\![raise,OnPlayNext,{}]\\e",
                next_id(&script)
            ),
            "{name}"
        );
        assert_eq!(mode, "入", "{name}");
    }
    let unread = run(false, select[0].1);
    assert_says(&unread.0, "用語一高い");
    assert_eq!(unread, run(false, select[1].1));
}

/// リンクだけの行も、演劇の 1 本として区切る。
#[test]
fn link_only_line_is_one_stage_line() {
    let (_temp, runtime) = load_ghost(STAGE_DIC, None);
    let script = value(&runtime, "OnTestStageLinkOnly", &[]);
    assert!(!script.contains("次の行"), "{script}");
    assert_says(&play_next(&runtime, &script), "次の行。");
}

/// トークの続きは、台詞のある飛び先（リンクだけの台詞も）が捨て、台詞の無い飛び先と飛び先なしは残す。
#[test]
fn speech_of_target_decides_chain_talk_continuation() {
    let cases = [
        ("用語", Some("用語一高い"), false),
        ("リンクだけ", Some("\\_a[用語,"), false),
        ("表情", Some("\\s[5]"), true),
        ("静か", None, true),
        ("無い所", None, true),
    ];
    for (target, output, kept) in cases {
        let (_temp, runtime) = load_ghost(STAGE_DIC, Some(CONTINUE_LUA));
        let script = value(&runtime, "OnTestTalk", &[]);
        assert!(!script.contains("後半"), "{script}");

        let response = click_target(&runtime, &script, target);
        match output {
            Some(output) => assert_contains(&response, output),
            None => assert_204(&response),
        }
        let rest = request(&runtime, "OnTestContinue", &[]);
        if kept {
            assert_says(&rest, "後半。");
        } else {
            assert_204(&rest);
        }
    }
}

/// `＊チェイントーク中断` は台詞のある飛び先の代わりに出て続きを捨て、台詞の無い飛び先では走らない。
#[test]
fn interrupt_scene_replaces_speaking_target_in_talk() {
    for target in ["用語", "リンクだけ", "表情", "静か"] {
        let (_temp, runtime) =
            load_ghost(&format!("{STAGE_DIC}{TALK_INTERRUPT}"), Some(CONTINUE_LUA));
        let script = value(&runtime, "OnTestTalk", &[]);
        let response = click_target(&runtime, &script, target);
        let rest = request(&runtime, "OnTestContinue", &[]);
        if ["用語", "リンクだけ"].contains(&target) {
            assert_says(&response, "中断一。");
            assert!(!response.contains("用語"), "{response}");
            assert_204(&rest);
        } else {
            assert!(!response.contains("中断"), "{response}");
            assert_says(&rest, "後半。");
        }
    }
}
