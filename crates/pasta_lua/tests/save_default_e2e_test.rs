//! `[save.default]`（グローバル変数の既定値）の結合テスト。
//!
//! ゴーストと保存ファイルを一時フォルダに作って `PastaLoader::load` で読み込み、
//! 読み込み・シーン・スロット・終了の保存までを本物のまま確かめる。
//! `PASTA_DEBUG` の中和は `common` の `#[ctor]` に従う。

mod common;

use std::path::{Path, PathBuf};

use pasta_lua::mlua::{Function, Table};
use pasta_lua::{PastaLoader, PastaLuaRuntime};

const ACTORS: &str = "[actor.\"さくら\"]\nspot = 0\n";

const DIC: &str = "\
＊OnBoot　＆＄＊好感度≧０
　さくら：＄＊呼び名　好感度＄＊好感度

＊OnTestClear
　＄＊スロット好感度＝９
　＞スロット消去

＊OnTestLoad
　＄＊スロット好感度＝９
　＞スロット読込（１）
";

/// 足したスロット変数（スロット好感度）を持たない、控えの無いスロット
const OLD_SLOT: &str = "\
[pasta_slots.1]
saved = \"2026/01/01 00:00\"

[pasta_slots.1.slot]
\"スロット旧\" = 5
";

fn write_ghost(base: &Path, save_default: &str) {
    let dic = base.join("dic/test");
    std::fs::create_dir_all(&dic).unwrap();
    std::fs::write(dic.join("save_default.pasta"), DIC).unwrap();
    std::fs::write(
        base.join("pasta.toml"),
        format!("[loader]\ndebug_mode = true\n\n{ACTORS}\n{save_default}"),
    )
    .unwrap();

    let crate_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for sub in ["pasta_scripts", "scriptlibs"] {
        let dst = base.join(sub);
        std::fs::create_dir_all(&dst).unwrap();
        common::copy_dir_recursive(&crate_root.join(sub), &dst).unwrap();
    }
}

fn save_file(base: &Path) -> PathBuf {
    base.join("profile/pasta/save/save.toml")
}

fn write_save(base: &Path, content: &str) {
    let path = save_file(base);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn read_save(base: &Path) -> toml::Table {
    std::fs::read_to_string(save_file(base))
        .unwrap()
        .parse()
        .unwrap()
}

fn load(base: &Path) -> PastaLuaRuntime {
    PastaLoader::load(base).expect("ghost must load")
}

fn save_var<T: pasta_lua::mlua::FromLua>(runtime: &PastaLuaRuntime, name: &str) -> T {
    runtime
        .lua()
        .load(format!(r#"return require("pasta.save")["{name}"]"#))
        .eval()
        .unwrap()
}

/// `SHIORI.request` に GET のリクエストを渡し、応答の文字列を返す。
fn request(runtime: &PastaLuaRuntime, id: &str) -> String {
    let lua = runtime.lua();
    let req = lua.create_table().unwrap();
    req.set("id", id).unwrap();
    req.set("method", "get").unwrap();
    req.set("version", 30).unwrap();
    req.set("security_level", "local").unwrap();
    req.set("dic", lua.create_table().unwrap()).unwrap();
    req.set("reference", lua.create_table().unwrap()).unwrap();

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

/// 200 の Value から `\_w[..]` を除いて返す。
fn value(runtime: &PastaLuaRuntime, id: &str) -> String {
    let response = request(runtime, id);
    assert_eq!(
        response.lines().next(),
        Some("SHIORI/3.0 200 OK"),
        "{id}: 200 expected: {response:?}"
    );
    let mut script = response
        .lines()
        .find_map(|l| l.strip_prefix("Value: "))
        .unwrap_or_else(|| panic!("{id}: Value line expected: {response:?}"))
        .to_string();
    while let Some(start) = script.find("\\_w[") {
        let end = start + script[start..].find(']').unwrap();
        script.replace_range(start..=end, "");
    }
    script
}

/// 保存が無いと既定値が入り、`＊OnBoot` の候補の条件とアクション行で読め、終了で保存される。
#[test]
fn defaults_fill_without_save_and_are_saved_on_drop() {
    let temp = tempfile::TempDir::new().unwrap();
    let base = temp.path();
    write_ghost(
        base,
        "[save.default]\n\"好感度\" = 0\n\"呼び名\" = \"きみ\"\n",
    );
    assert!(!save_file(base).exists());

    let runtime = load(base);
    let boot = value(&runtime, "OnBoot");
    assert_eq!(boot, "\\p[0]きみ好感度0\\e");
    drop(runtime);

    let saved = read_save(base);
    assert_eq!(saved["好感度"].as_integer(), Some(0), "{saved}");
    assert_eq!(saved["呼び名"].as_str(), Some("きみ"), "{saved}");
}

/// 版の更新: 保存に在る値と型の違う値は残り、足した変数にだけ既定値が入る。
#[test]
fn upgrade_keeps_saved_values_and_fills_added_variables() {
    let temp = tempfile::TempDir::new().unwrap();
    let base = temp.path();
    write_ghost(
        base,
        "[save.default]\n\"好感度\" = 0\n\"段階\" = 1\n\"呼び名\" = \"きみ\"\n",
    );
    write_save(base, "\"好感度\" = 25\n\"段階\" = \"x\"\n");

    let runtime = load(base);
    assert_eq!(save_var::<i64>(&runtime, "好感度"), 25);
    assert_eq!(save_var::<String>(&runtime, "段階"), "x");
    assert_eq!(save_var::<String>(&runtime, "呼び名"), "きみ");
    drop(runtime);

    let saved = read_save(base);
    assert_eq!(saved["好感度"].as_integer(), Some(25), "{saved}");
    assert_eq!(saved["段階"].as_str(), Some("x"), "{saved}");
    assert_eq!(saved["呼び名"].as_str(), Some("きみ"), "{saved}");
}

/// 誤りの種類ごとに読み込みが失敗し、前もって書いた保存ファイルのバイト列は変わらない。
#[test]
fn each_error_kind_fails_load_and_leaves_save_file_untouched() {
    let cases = [
        ("[save.default]\n\"好感度\" = true\n", "好感度"),
        ("[save.default]\n\"好感度\" = [1]\n", "好感度"),
        ("[save.default]\n\"好感度\" = { a = 1 }\n", "好感度"),
        ("[save.default]\n\"好感度\" = 1979-05-27\n", "好感度"),
        ("[save]\ndefault = 3\n", "default"),
        (
            "[save.default]\n\"既読スキップモード\" = \"入\"\n",
            "既読スキップモード",
        ),
        ("[save.default]\npasta_slots = 1\n", "pasta_slots"),
        ("[save.default]\n\"デバッグ\" = 1\n", "デバッグ"),
        ("[save.default]\ndebug = 1\n", "debug"),
        ("[save.default]\nend = 1\n", "end"),
    ];
    let before = "\"好感度\" = 25\n\"既読スキップモード\" = \"入\"\n";
    for (case, key) in cases {
        let temp = tempfile::TempDir::new().unwrap();
        let base = temp.path();
        write_ghost(base, case);
        write_save(base, before);

        let err = PastaLoader::load(base).err().expect("load must fail");
        let message = err.to_string();
        assert!(
            message.contains("[save") && message.contains(key),
            "{case}: {message}"
        );
        assert_eq!(
            std::fs::read(save_file(base)).unwrap(),
            before.as_bytes(),
            "{case}"
        );
    }
}

/// 作者の `"クリック待ち時間" = 2000` が入り、書かない 4 つは pasta の既定値のまま。
#[test]
fn author_default_replaces_pasta_default_for_written_variable_only() {
    let temp = tempfile::TempDir::new().unwrap();
    let base = temp.path();
    write_ghost(base, "[save.default]\n\"クリック待ち時間\" = 2000\n");

    let runtime = load(base);
    assert_eq!(save_var::<i64>(&runtime, "クリック待ち時間"), 2000);
    assert_eq!(
        save_var::<String>(&runtime, "クリック待ちモード"),
        "クリック"
    );
    for name in [
        "pasta_volume_music",
        "pasta_volume_effect",
        "pasta_volume_voice",
    ] {
        assert_eq!(save_var::<i64>(&runtime, name), 100, "{name}");
    }
}

/// `＞スロット消去` の後と、足したスロット変数を持たない控えの無いスロットの `＞スロット読込` の後に既定値が入り、
/// 保存ファイルのスロットの中身は変わらない。
#[test]
fn slot_clear_and_load_fill_defaults_without_changing_slots() {
    let temp = tempfile::TempDir::new().unwrap();
    let base = temp.path();
    write_ghost(base, "[save.default]\n\"スロット好感度\" = 3\n");
    write_save(base, OLD_SLOT);
    let slots_before = read_save(base)["pasta_slots"].clone();

    let runtime = load(base);
    let no_talk = Some("SHIORI/3.0 204 No Content");
    assert_eq!(request(&runtime, "OnTestClear").lines().next(), no_talk);
    assert_eq!(save_var::<i64>(&runtime, "スロット好感度"), 3);

    assert_eq!(request(&runtime, "OnTestLoad").lines().next(), no_talk);
    assert_eq!(save_var::<i64>(&runtime, "スロット好感度"), 3);
    assert_eq!(save_var::<i64>(&runtime, "スロット旧"), 5);
    drop(runtime);

    assert_eq!(read_save(base)["pasta_slots"], slots_before);
}
