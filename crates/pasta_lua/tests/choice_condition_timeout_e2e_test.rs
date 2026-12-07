//! 選択肢の行の条件と時間切れの飛び先の端から端のテスト。
//!
//! 一時ゴーストを `PastaLoader::load_with_config` で読み込み、`SHIORI.request` に
//! GET のリクエストを渡して、辞書の読み込みから応答までを確かめる。
//! `PASTA_DEBUG` の中和は `common` の `#[ctor]` に従う。

mod common;

use std::path::{Path, PathBuf};

use pasta_lua::mlua::{Function, Table};
use pasta_lua::{PastaLoader, PastaLuaRuntime, RuntimeConfig};

const FIXTURE: &str = "\
＊OnTestSave
　さくら：どうする？
　＠？手を振る「手を振ってみる」　＆＄＊鍵＝１
　＠？帰る「帰ってみる」

＊OnTestLocal
　＄気分＝「高」
　さくら：どうする？
　＠？告白「告白する」　＆＄気分＝「高」
　＠？黙る「黙っておく」　＆＄気分＝「低」

＊OnTestLocalAllUnmet
　＄気分＝「低」
　さくら：どうする？
　＠？告白「告白する」　＆＄気分＝「高」

＊OnTestNoChoice
　さくら：選択肢なし
";

/// `{DROP}` を外れる選択肢の行か空に置き換えて、書いた辞書と書かなかった辞書を作る。
const DROP_TEMPLATE: &str = "\
％さくら
　＠笑顔：\\s[5]

＊OnTalk
　さくら：前半の声
　＞チェイントーク
　さくら：後半の声

＊チェイントーク中断
　さくら：中断の声

＊OnTestDrop
　さくら：前の行
{DROP}　さくら：後の行
　＠？帰る

＊OnTestQuietDrop
　さくら：＠笑顔
　＠？帰る
{DROP}";

const DROP_LINE: &str = "　＠？手を振る　＆＄＊鍵＝１\n";

fn load_ghost(base: &Path, dic: &str) -> PastaLuaRuntime {
    load_ghost_with_toml(base, dic, "")
}

fn load_ghost_with_toml(base: &Path, dic: &str, toml: &str) -> PastaLuaRuntime {
    let pasta_file = base.join("dic/test/choice_condition_timeout.pasta");
    std::fs::create_dir_all(pasta_file.parent().unwrap()).unwrap();
    std::fs::write(&pasta_file, dic).unwrap();
    std::fs::write(
        base.join("pasta.toml"),
        format!("[loader]\ndebug_mode = true\n{toml}"),
    )
    .unwrap();

    let crate_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for sub in ["pasta_scripts", "scriptlibs"] {
        let dst = base.join(sub);
        std::fs::create_dir_all(&dst).unwrap();
        common::copy_dir_recursive(&crate_root.join(sub), &dst).unwrap();
    }
    let runtime =
        PastaLoader::load_with_config(base, RuntimeConfig::new()).expect("ghost must load");
    // 仮想ディスパッチャの OnTalk の時機と同じく、待っている続きを返す
    runtime
        .exec(
            r#"
            local REG = require("pasta.shiori.event.register")
            REG.OnTestContinue = function() return require("pasta.store").co_scene end
            "#,
        )
        .unwrap();
    runtime
}

fn request(runtime: &PastaLuaRuntime, id: &str) -> String {
    let lua = runtime.lua();
    let req = lua.create_table().unwrap();
    req.set("id", id).unwrap();
    req.set("method", "get").unwrap();
    req.set("version", 30).unwrap();
    req.set("security_level", "local").unwrap();
    req.set("reference", lua.create_table().unwrap()).unwrap();
    req.set("dic", lua.create_table().unwrap()).unwrap();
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

fn set_save(runtime: &PastaLuaRuntime, name: &str, lua_value: &str) {
    runtime
        .exec(&format!(r#"require("pasta.save")["{name}"] = {lua_value}"#))
        .unwrap();
}

const UNMET: &str = "条件に合うシーンが無い";

/// `＄＊` の条件を満たす選択肢だけが出て、条件の無い選択肢が残る出力に失敗表記は出ない。
#[test]
fn save_var_condition_filters_choices() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), FIXTURE);

    let value = value_of_200(&request(&runtime, "OnTestSave"));
    assert!(
        !value.contains("手を振ってみる") && value.contains("帰ってみる"),
        "unmet choice dropped: {value}"
    );
    assert!(!value.contains(UNMET), "kept choice, no notice: {value}");

    set_save(&runtime, "鍵", "1");
    let value = value_of_200(&request(&runtime, "OnTestSave"));
    assert!(
        value.contains("手を振ってみる") && value.contains("帰ってみる"),
        "met choice shown: {value}"
    );
}

/// 同じシーンの前の行で入れた `＄名前` が条件に効く。
#[test]
fn local_var_set_earlier_in_scene_is_used() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), FIXTURE);

    let value = value_of_200(&request(&runtime, "OnTestLocal"));
    assert!(
        value.contains("告白する") && !value.contains("黙っておく"),
        "local var decides: {value}"
    );
    assert!(!value.contains(UNMET), "no notice: {value}");
}

/// 全部外れた出力は、選択肢を出したシーンが分かる条件漏れの失敗表記。選択肢の無い出力には出ない。
#[test]
fn all_unmet_notice_only_when_every_choice_dropped() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), FIXTURE);

    let value = value_of_200(&request(&runtime, "OnTestLocalAllUnmet"));
    assert!(
        value.contains("【条件に合うシーンが無い：＠？告白（＊OnTestLocalAllUnmet）】"),
        "all unmet notice: {value}"
    );
    assert!(!value.contains("告白する"), "no choice shown: {value}");

    let value = value_of_200(&request(&runtime, "OnTestNoChoice"));
    assert!(
        value.contains("選択肢なし") && !value.contains(UNMET),
        "no choice line, no notice: {value}"
    );
}

/// 外れた選択肢の行は、行の閉じ方もチェイントークの中断の判定も、書かなかったときと同じ。
#[test]
fn dropped_choice_output_matches_dictionary_without_the_line() {
    let ids = ["OnTestDrop", "OnTalk", "OnTestQuietDrop", "OnTestContinue"];
    let run = |drop: &str| -> Vec<String> {
        let temp = tempfile::TempDir::new().unwrap();
        let runtime = load_ghost(temp.path(), &DROP_TEMPLATE.replace("{DROP}", drop));
        ids.iter().map(|id| request(&runtime, id)).collect()
    };

    let written = run(DROP_LINE);
    let omitted = run("");
    for ((id, w), o) in ids.iter().zip(&written).zip(&omitted) {
        assert_eq!(w, o, "{id}: dropped choice must leave no trace");
    }
    assert!(written[0].contains("後の行"), "{:?}", written[0]);
    assert!(
        written[2].contains("中断の声") && written[3].starts_with("SHIORI/3.0 204"),
        "chain talk interrupted the same way: {written:?}"
    );
}

const TIMEOUT_FIXTURE: &str = "\
＊OnTestLocal
　さくら：どうする？
　＠？手を振る
　！select（２００００、時間切れ）

　・時間切れ
　　さくら：ローカルの時間切れ

＊OnTestLua
　さくら：Lua で置き換える本文
```lua
function SCENE.__start__(act, ...)
    act:init_scene(SCENE, \"OnTestLua\", nil, \"__start__\", { ... })
    act:line()
    act:actor_proxy(\"さくら\"):talk(\"どうする？\")
    act:choice(\"手を振る\", \"手を振る\")
    act:choice_timeout(20000, \"時間切れ\")
end
```

　・時間切れ
　　さくら：ローカルの時間切れ

＊OnTestGlobal
　さくら：どうする？
　＠？手を振る
　！select（２００００、時間切れ）

＊時間切れ
　さくら：グローバルの時間切れ

＊OnTestPrefix
　さくら：どうする？
　＠？手を振る
　！select（２００００、前方）

＊前方一致の飛び先
　さくら：前方一致で着いた

＊OnTestUnmet
　さくら：どうする？
　＠？手を振る
　！select（２００００、条件付き）

＊条件付き　＆＄＊鍵＝１
　さくら：条件付きの飛び先

＊OnTestMissing
　さくら：どうする？
　＠？手を振る
　！select（２００００、無い名前）

＊OnTestOther
　さくら：別の応答

＊OnChoiceTimeout
　さくら：作者の時間切れ
";

/// 時間切れの飛び先を持つ選択肢を返し、続く `OnChoiceTimeout` の値を返す。
fn choose_then_timeout(runtime: &PastaLuaRuntime, id: &str) -> (String, String) {
    let choices = value_of_200(&request(runtime, id));
    (choices, request(runtime, "OnChoiceTimeout"))
}

/// 出力は `\![set,choicetimeout,20000]` で飛び先の名前が出ず、時間切れで飛び先が走る。
/// 出したシーンのローカルがグローバルより先で、`＊OnChoiceTimeout` より飛び先が先。
#[test]
fn timeout_target_runs_local_first_then_global_and_prefix() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), TIMEOUT_FIXTURE);

    let (choices, timeout) = choose_then_timeout(&runtime, "OnTestLocal");
    assert!(
        choices.contains(r"\![set,choicetimeout,20000]") && !choices.contains("時間切れ"),
        "ms out, target hidden: {choices}"
    );
    let timeout = value_of_200(&timeout);
    assert!(
        timeout.contains("ローカルの時間切れ")
            && !timeout.contains("グローバルの時間切れ")
            && !timeout.contains("作者の時間切れ"),
        "local target first: {timeout}"
    );

    let (_, timeout) = choose_then_timeout(&runtime, "OnTestGlobal");
    let timeout = value_of_200(&timeout);
    assert!(
        timeout.contains("グローバルの時間切れ") && !timeout.contains("作者の時間切れ"),
        "global target: {timeout}"
    );

    let (choices, timeout) = choose_then_timeout(&runtime, "OnTestPrefix");
    assert!(!choices.contains("前方"), "target hidden: {choices}");
    let timeout = value_of_200(&timeout);
    assert!(
        timeout.contains("前方一致で着いた"),
        "prefix match: {timeout}"
    );
}

/// `match = "exact"` では時間切れの飛び先も完全一致で探し、前方一致の名前には飛ばない。
#[test]
fn timeout_target_follows_exact_match_mode() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime =
        load_ghost_with_toml(temp.path(), TIMEOUT_FIXTURE, "[scene]\nmatch = \"exact\"\n");

    let (_, timeout) = choose_then_timeout(&runtime, "OnTestGlobal");
    assert!(
        value_of_200(&timeout).contains("グローバルの時間切れ"),
        "exact name still found: {timeout}"
    );

    let (_, timeout) = choose_then_timeout(&runtime, "OnTestPrefix");
    assert!(
        timeout.starts_with("SHIORI/3.0 204"),
        "prefix-only name is missing in exact mode: {timeout:?}"
    );
}

/// 条件漏れは主語が `OnChoiceTimeout ＞名前` の失敗表記、名前に合うシーンが無ければ 204。
#[test]
fn timeout_target_unmet_notice_and_missing_is_204() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), TIMEOUT_FIXTURE);

    let (_, timeout) = choose_then_timeout(&runtime, "OnTestUnmet");
    let timeout = value_of_200(&timeout);
    assert!(
        timeout.contains("【条件に合うシーンが無い：OnChoiceTimeout ＞条件付き】")
            && !timeout.contains("条件付きの飛び先")
            && !timeout.contains("作者の時間切れ"),
        "unmet notice: {timeout}"
    );

    set_save(&runtime, "鍵", "1");
    let (_, timeout) = choose_then_timeout(&runtime, "OnTestUnmet");
    assert!(
        value_of_200(&timeout).contains("条件付きの飛び先"),
        "met target: {timeout}"
    );

    let (_, timeout) = choose_then_timeout(&runtime, "OnTestMissing");
    assert!(
        timeout.starts_with("SHIORI/3.0 204"),
        "missing target: {timeout:?}"
    );
}

/// 選択肢の後で別の中身のある応答を返すと、次の時間切れは作者の `＊OnChoiceTimeout` へ行く。
#[test]
fn other_response_after_choices_drops_timeout_target() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), TIMEOUT_FIXTURE);

    value_of_200(&request(&runtime, "OnTestGlobal"));
    value_of_200(&request(&runtime, "OnTestOther"));
    let timeout = value_of_200(&request(&runtime, "OnChoiceTimeout"));
    assert!(
        timeout.contains("作者の時間切れ") && !timeout.contains("グローバルの時間切れ"),
        "author scene: {timeout}"
    );
}

/// Lua の `act:choice_timeout(20000, "時間切れ")` は `！select（２００００、時間切れ）` と同じ出力と動き。
#[test]
fn lua_choice_timeout_matches_dsl() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), TIMEOUT_FIXTURE);

    let (dsl_choices, dsl_timeout) = choose_then_timeout(&runtime, "OnTestLocal");
    let (lua_choices, lua_timeout) = choose_then_timeout(&runtime, "OnTestLua");
    // `\q` の 3 つ目は選択肢を出したグローバルシーンの登録名なので、そこだけ違う
    assert_eq!(
        lua_choices.replace("OnTestLua_1", "OnTestLocal_1"),
        dsl_choices,
        "same output"
    );
    assert_eq!(lua_timeout, dsl_timeout, "same timeout");
}
