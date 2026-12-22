//! 控えとスロットの結合テスト（辞書から SHIORI の応答まで、起動し直しを挟む）。
//!
//! ゴーストを一時フォルダに作って `PastaLoader::load_with_config` で読み込み、
//! `SHIORI.request` の応答を比べる。`PASTA_DEBUG` の中和は `common` の `#[ctor]` に従う。

mod common;

use std::path::{Path, PathBuf};

use pasta_lua::mlua::{Function, Table};
use pasta_lua::{PastaLoader, PastaLuaRuntime, RuntimeConfig};

const ACTORS: &str = "[actor.\"さくら\"]\nspot = 0\n\n[actor.\"うにゅう\"]\nspot = 1\n";

const ACTOR_DIC: &str = "\
％さくら
　＠笑顔：\\s[5]
";

const STAGE_DIC: &str = "\
＆再生モード：演劇

＊OnTestStart
　＄＊スロット好感度＝３
　＞第一章

＊OnTestPrologue
　＄＊スロット好感度＝３
　さくら：＠笑顔　はじまり。
　＞第一章

＊第一章　＆表題：第一章
　＆曲：a.ogg
　＞スロット保存（「自動保存」）
　さくら：おはよう。
　＄＊スロット好感度＝＄＊スロット好感度＋１
　うにゅう：せやな。
　さくら：＠笑顔　また明日。

＊OnTestAbsent
　％さくら
　さくら：ひとり。
　さくら：まだひとり。
　＞スロット保存（１）
　うにゅう：おるで。
";

const SETTING_DIC: &str = "\
＊OnTestSave
　＆再生モード：設定
　さくら：どこに保存する？
　＞スロット１

　・スロット１
　　＞スロット保存（１）
　　＞演劇再開
";

const TITLE_DIC: &str = "\
＊OnTestDressUp
　うにゅう：\\s[7]\\![bind,帽子,ニット,1]\\![bind,腕,,0]\\![bind,腕,杖,1]よし。

＊OnTestLoad
　＞スロット読込（１）

＊OnTestLoadAuto
　＞スロット読込（「自動保存」）

＊OnTestMenu
　＄s＝＠スロット情報（１）
　さくら：どうする？
　＠？はじめから
　＠？つづきから　＆＄s

　・はじめから
　　さくら：はじめから。

　・つづきから
　　さくら：＄s＾表題　から。
　　＞スロット読込（１）
";

const CHOICE_DIC: &str = "\
＆再生モード：演劇

＊OnTestAsk
　＞問い（「タイトル」）

＊問い
　＄開いた所＝＄０
　＞下ごしらえ（「別」）
　さくら：どうする？
　＠？進む
　！select

　・下ごしらえ
　　＄下ごしらえ＝＄０

　・進む
　　さくら：＄開いた所　から　＄０　へ。
";

fn write_ghost(base: &Path) {
    let dic = base.join("dic/novel");
    std::fs::create_dir_all(&dic).unwrap();
    std::fs::write(dic.join("actor.pasta"), ACTOR_DIC).unwrap();
    std::fs::write(dic.join("stage.pasta"), STAGE_DIC).unwrap();
    std::fs::write(dic.join("setting.pasta"), SETTING_DIC).unwrap();
    std::fs::write(dic.join("title.pasta"), TITLE_DIC).unwrap();
    std::fs::write(dic.join("choice.pasta"), CHOICE_DIC).unwrap();
    std::fs::write(
        base.join("pasta.toml"),
        format!("[loader]\ndebug_mode = true\n\n{ACTORS}"),
    )
    .unwrap();

    let crate_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for sub in ["pasta_scripts", "scriptlibs"] {
        let dst = base.join(sub);
        std::fs::create_dir_all(&dst).unwrap();
        common::copy_dir_recursive(&crate_root.join(sub), &dst).unwrap();
    }
}

fn load(base: &Path) -> PastaLuaRuntime {
    PastaLoader::load_with_config(base, RuntimeConfig::new()).expect("ghost must load")
}

fn new_ghost(base: &Path) -> PastaLuaRuntime {
    write_ghost(base);
    load(base)
}

/// `SHIORI.request` に GET のリクエストを渡し、応答の文字列を返す。
fn request(runtime: &PastaLuaRuntime, id: &str, refs: &[&str]) -> String {
    let lua = runtime.lua();
    let req = lua.create_table().unwrap();
    req.set("id", id).unwrap();
    req.set("method", "get").unwrap();
    req.set("version", 30).unwrap();
    req.set("security_level", "local").unwrap();
    req.set("dic", lua.create_table().unwrap()).unwrap();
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

/// 200 OK の Value を返す。
fn value(runtime: &PastaLuaRuntime, id: &str, refs: &[&str]) -> String {
    let response = request(runtime, id, refs);
    assert_eq!(
        response.lines().next(),
        Some("SHIORI/3.0 200 OK"),
        "{id}: 200 expected: {response:?}"
    );
    response
        .lines()
        .find_map(|l| l.strip_prefix("Value: "))
        .unwrap_or_else(|| panic!("{id}: Value line expected: {response:?}"))
        .to_string()
}

/// 1 本の末尾の `\![raise,OnPlayNext,ID]` の ID を返す。
fn next_id(script: &str) -> String {
    let start = script
        .rfind("\\![raise,OnPlayNext,")
        .unwrap_or_else(|| panic!("raise OnPlayNext expected: {script}"))
        + "\\![raise,OnPlayNext,".len();
    let end = start + script[start..].find(']').unwrap();
    script[start..end].to_string()
}

fn like(runtime: &PastaLuaRuntime) -> i64 {
    runtime
        .lua()
        .load(r#"return require("pasta.save")["スロット好感度"]"#)
        .eval::<i64>()
        .unwrap()
}

fn set_like(runtime: &PastaLuaRuntime, n: i64) {
    runtime
        .exec(&format!(r#"require("pasta.save")["スロット好感度"] = {n}"#))
        .unwrap();
}

fn save_file(base: &Path) -> PathBuf {
    base.join("profile/pasta/save/save.toml")
}

fn read_save(base: &Path) -> String {
    std::fs::read_to_string(save_file(base)).unwrap()
}

/// 演劇を 2 本目「せやな。」まで進め、その待ちの間に設定のシーンからスロット 1 へ保存して演劇再開する。
fn save_slot_one(runtime: &PastaLuaRuntime) {
    let first = value(runtime, "OnTestStart", &[]);
    let id = next_id(&first);
    assert_eq!(
        first,
        format!("\\![sound,loop,a.ogg]\\p[0]おはよう。\\_w[950]\\x\\![raise,OnPlayNext,{id}]\\e")
    );
    let second = value(runtime, "OnPlayNext", &[&id]);
    let id = next_id(&second);
    assert_eq!(
        second,
        format!("\\p[1]せやな。\\_w[950]\\x\\![raise,OnPlayNext,{id}]\\e")
    );
    assert_eq!(like(runtime), 4);

    let setting = value(runtime, "OnTestSave", &[]);
    assert!(setting.contains("どこに保存する？"), "{setting}");
    let again = value(runtime, "OnPlayNext", &[&next_id(&setting)]);
    assert!(again.starts_with("\\_q\\__v[disable]"), "{again}");
    assert!(again.contains("\\p[1]せやな。\\__v\\x"), "{again}");
}

/// 2 本目を待つ間に設定のシーンから保存し、起動し直して読み込むと、1 本目で画面と柱を打ち、2 本目が「せやな。」になる。
#[test]
fn save_in_setting_and_load_after_restart() {
    let temp = tempfile::TempDir::new().unwrap();
    let base = temp.path();
    let runtime = new_ghost(base);
    save_slot_one(&runtime);
    let saved = read_save(base);
    assert!(saved.contains("[pasta_slots.1]\nline = 2\n"), "{saved}");
    drop(runtime);

    let runtime = load(base);
    set_like(&runtime, 0);
    let first = value(&runtime, "OnTestLoad", &[]);
    let id = next_id(&first);
    assert_eq!(
        first,
        format!(
            "\\p[0]\\![set,scaling,100]\\p[0]\\![set,alpha,100]\\p[1]\\![set,scaling,100]\\p[1]\\![set,alpha,100]\\![reset,zorder]\\![set,zorder,0,1]\\![sound,loop,a.ogg]\\![raise,OnPlayNext,{id}]\\e"
        )
    );
    assert_eq!(like(&runtime), 4);

    let second = value(&runtime, "OnPlayNext", &[&id]);
    let id = next_id(&second);
    assert_eq!(
        second,
        format!("\\p[1]せやな。\\_w[950]\\x\\![raise,OnPlayNext,{id}]\\e")
    );
    assert_eq!(like(&runtime), 4);

    let third = value(&runtime, "OnPlayNext", &[&id]);
    assert!(third.starts_with("\\p[0]\\s[5]また明日。"), "{third}");
}

/// 章の頭の自動保存: 前の章の最後の 1 本が先に返り、読込で章の頭から前の章の最後の表情のまま続き、2 本目で保存がもう一度走る。
#[test]
fn chapter_head_autosave_resumes_from_chapter_head() {
    let temp = tempfile::TempDir::new().unwrap();
    let base = temp.path();
    let runtime = new_ghost(base);

    let prologue = value(&runtime, "OnTestPrologue", &[]);
    let id = next_id(&prologue);
    assert_eq!(
        prologue,
        format!("\\p[0]\\s[5]はじまり。\\_w[950]\\x\\![raise,OnPlayNext,{id}]\\e")
    );
    assert!(!save_file(base).exists());

    let head = value(&runtime, "OnPlayNext", &[&id]);
    assert_eq!(
        head,
        format!(
            "\\![sound,loop,a.ogg]\\p[0]おはよう。\\_w[950]\\x\\![raise,OnPlayNext,{}]\\e",
            next_id(&head)
        )
    );
    let saved = read_save(base);
    assert!(
        saved.contains("[pasta_slots.\"自動保存\"]\narrived = true\nline = 1\n"),
        "{saved}"
    );
    assert!(
        saved.contains("[pasta_slots.\"自動保存\".actors.looks.\"さくら\"]\nsurface = \"5\"\n"),
        "{saved}"
    );
    drop(runtime);

    let runtime = load(base);
    set_like(&runtime, 0);
    let first = value(&runtime, "OnTestLoadAuto", &[]);
    let id = next_id(&first);
    assert_eq!(
        first,
        format!(
            "\\p[0]\\s[5]\\![set,scaling,100]\\![set,alpha,100]\\p[1]\\![set,scaling,100]\\p[0]\\p[1]\\![set,alpha,100]\\p[0]\\![reset,zorder]\\![set,zorder,0,1]\\![sound,loop,a.ogg]\\![raise,OnPlayNext,{id}]\\e"
        )
    );
    assert_eq!(like(&runtime), 3);

    std::fs::remove_file(save_file(base)).unwrap();
    let second = value(&runtime, "OnPlayNext", &[&id]);
    assert_eq!(
        second,
        format!(
            "\\p[0]おはよう。\\_w[950]\\x\\![raise,OnPlayNext,{}]\\e",
            next_id(&second)
        )
    );
    let saved = read_save(base);
    assert!(saved.contains("[pasta_slots.\"自動保存\"]"), "{saved}");
}

/// タイトルの「つづきから」は保存の在る時だけ出て、選ぶと表題を出し、前の字 → `\x` → 1 本目の順で戻る。
#[test]
fn title_menu_continues_only_with_saved_slot() {
    let temp = tempfile::TempDir::new().unwrap();
    let base = temp.path();
    let runtime = new_ghost(base);
    let start = "\\p[0]どうする？\\_w[450]\\n[150]\\![*]\\q[はじめから,はじめから,OnTestMenu_1]";
    assert_eq!(value(&runtime, "OnTestMenu", &[]), format!("{start}\\e"));

    save_slot_one(&runtime);
    drop(runtime);

    let runtime = load(base);
    assert_eq!(
        value(&runtime, "OnTestMenu", &[]),
        format!("{start}\\n\\![*]\\q[つづきから,つづきから,OnTestMenu_1]\\e")
    );
    let first = value(
        &runtime,
        "OnChoiceSelectEx",
        &["つづきから", "つづきから", "OnTestMenu_1"],
    );
    let id = next_id(&first);
    assert_eq!(
        first,
        format!(
            "\\p[0]第一章から。\\_w[950]\\x\\p[0]\\![set,scaling,100]\\p[0]\\![set,alpha,100]\\p[1]\\![set,scaling,100]\\p[1]\\![set,alpha,100]\\![reset,zorder]\\![set,zorder,0,1]\\![sound,loop,a.ogg]\\![raise,OnPlayNext,{id}]\\e"
        )
    );
    // トークから演劇へ確定しても、読み込んだ控えは捨てない
    let line: i64 = runtime
        .lua()
        .load(r#"return require("pasta.store").play.checkpoint.line"#)
        .eval()
        .unwrap();
    assert_eq!(line, 2);

    let second = value(&runtime, "OnPlayNext", &[&id]);
    assert_eq!(
        second,
        format!(
            "\\p[1]せやな。\\_w[950]\\x\\![raise,OnPlayNext,{}]\\e",
            next_id(&second)
        )
    );
    assert_eq!(like(&runtime), 4);
}

/// 選択肢を待つ間に保存し、起動し直して読み込んでも、選んだ枝は選択肢を出したシーンのローカル変数と引数で走る。
#[test]
fn saved_choice_carries_locals_and_args_into_branch_after_restart() {
    let temp = tempfile::TempDir::new().unwrap();
    let base = temp.path();
    let runtime = new_ghost(base);
    let choice = "\\q[進む,進む,問い_1]";
    let asked = value(&runtime, "OnTestAsk", &[]);
    assert!(asked.contains(choice), "{asked}");
    let setting = value(&runtime, "OnTestSave", &[]);
    let again = value(&runtime, "OnPlayNext", &[&next_id(&setting)]);
    assert!(again.contains(choice), "{again}");
    drop(runtime);

    let runtime = load(base);
    let first = value(&runtime, "OnTestLoad", &[]);
    let asked = value(&runtime, "OnPlayNext", &[&next_id(&first)]);
    assert!(asked.contains(choice), "{asked}");
    let branch = value(&runtime, "OnChoiceSelectEx", &["進む", "進む", "問い_1"]);
    assert!(branch.contains("タイトルから　タイトルへ。"), "{branch}");
}

/// 並びに居ないアクターも、起動し直して読み込んだ後は保存の時点の表情と着せ替えで話し始める。
#[test]
fn absent_actor_keeps_saved_look_after_restart() {
    let temp = tempfile::TempDir::new().unwrap();
    let base = temp.path();
    let runtime = new_ghost(base);
    value(&runtime, "OnTestDressUp", &[]);
    let first = value(&runtime, "OnTestAbsent", &[]);
    let second = value(&runtime, "OnPlayNext", &[&next_id(&first)]);
    assert!(second.contains("まだひとり。"), "{second}");
    // 保存の呼び出しは、2 本目の続きを再開した時に走る
    value(&runtime, "OnPlayNext", &[&next_id(&second)]);
    let saved = read_save(base);
    assert!(saved.contains("[pasta_slots.1]\nline = 2\n"), "{saved}");
    drop(runtime);

    let runtime = load(base);
    let first = value(&runtime, "OnTestLoad", &[]);
    let second = value(&runtime, "OnPlayNext", &[&next_id(&first)]);
    let third = value(&runtime, "OnPlayNext", &[&next_id(&second)]);
    assert!(
        third.starts_with(
            "\\p[0]\\s[7]\\![bind-noevent,帽子,ニット,1]\\![bind-noevent,腕,,0]\\![bind-noevent,腕,杖,1]おるで。"
        ),
        "{third}"
    );
}
