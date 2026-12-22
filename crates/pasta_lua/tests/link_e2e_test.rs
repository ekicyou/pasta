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
