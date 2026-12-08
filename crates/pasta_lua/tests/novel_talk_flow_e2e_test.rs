//! ノベルの走り方の結合テスト（辞書から SHIORI の応答まで）。
//!
//! ゴーストを一時フォルダに作って `PastaLoader::load_with_config` で読み込み、
//! `SHIORI.request` の応答を比べる。`PASTA_DEBUG` の中和は `common` の `#[ctor]` に従う。

mod common;

use std::path::{Path, PathBuf};

use pasta_lua::mlua::{Function, Table};
use pasta_lua::{PastaLoader, PastaLuaRuntime, RuntimeConfig};

const ACTORS: &str = "[actor.\"さくら\"]\nspot = 0\n\n[actor.\"うにゅう\"]\nspot = 1\n";

const STAGE_DIC: &str = "\
＆再生モード：演劇

＊OnTestStart
　＞第一章

＊第一章
　さくら：むかしむかし。
　うにゅう：ほう。
　＞エンディング

＊エンディング
　さくら：おしまい。

＊OnTestReplaySkipping
　＞既読スキップモード（「入」）
　＞第一章
";

const SETTING_DIC: &str = "\
＊OnTestSetting
　＆再生モード：設定
　さくら：設定です。
　＞演劇再開
";

fn load_ghost(base: &Path) -> PastaLuaRuntime {
    let dic = base.join("dic/novel");
    std::fs::create_dir_all(&dic).unwrap();
    std::fs::write(dic.join("stage.pasta"), STAGE_DIC).unwrap();
    std::fs::write(dic.join("setting.pasta"), SETTING_DIC).unwrap();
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

    PastaLoader::load_with_config(base, RuntimeConfig::new()).expect("ghost must load")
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

fn lua_string(runtime: &PastaLuaRuntime, code: &str) -> String {
    runtime.lua().load(code).eval::<String>().unwrap()
}

/// 既読の印を「書いた名前:N」の並びで返す。
fn read_marks(runtime: &PastaLuaRuntime) -> String {
    lua_string(
        runtime,
        r#"
        local o = {}
        for name, lines in pairs(require("pasta.save").pasta_read or {}) do
            for n in pairs(lines) do o[#o + 1] = name .. ":" .. n end
        end
        table.sort(o)
        return table.concat(o, ",")
        "#,
    )
}

fn play_state(runtime: &PastaLuaRuntime) -> String {
    lua_string(
        runtime,
        r#"
        local play = require("pasta.store").play
        return play.mode .. "/" .. (play.wait and play.wait.id or "-") .. "/" .. (play.held and "held" or "-")
        "#,
    )
}

/// 第一章へ着いたイベントで 1 行目を返し、OnPlayNext（同じ ID）で 2 行目を返す。
#[test]
fn stage_returns_one_action_line_per_request() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path());

    let first = value(&runtime, "OnTestStart", &[]);
    let id = next_id(&first);
    assert_eq!(
        first,
        format!("\\p[0]むかしむかし。\\_w[950]\\x\\![raise,OnPlayNext,{id}]\\e")
    );
    assert_eq!(play_state(&runtime), format!("演劇/{id}/-"));

    let second = value(&runtime, "OnPlayNext", &[&id]);
    let id2 = next_id(&second);
    assert_eq!(
        second,
        format!("\\p[1]ほう。\\_w[950]\\x\\![raise,OnPlayNext,{id2}]\\e")
    );
    assert_eq!(id2.parse::<u64>().unwrap(), id.parse::<u64>().unwrap() + 1);

    let third = value(&runtime, "OnPlayNext", &[&id2]);
    assert!(third.starts_with("\\p[0]おしまい。"), "{third}");
}

/// 返した後に遅れて届いた前の ID の OnPlayNext は捨て、待ちを変えない。
#[test]
fn late_on_play_next_is_discarded() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path());

    let old = next_id(&value(&runtime, "OnTestStart", &[]));
    let current = next_id(&value(&runtime, "OnPlayNext", &[&old]));

    let response = request(&runtime, "OnPlayNext", &[&old]);
    assert!(
        response.starts_with("SHIORI/3.0 204 No Content"),
        "{response:?}"
    );
    assert_eq!(play_state(&runtime), format!("演劇/{current}/-"));

    let next = value(&runtime, "OnPlayNext", &[&current]);
    assert!(next.starts_with("\\p[0]おしまい。"), "{next}");
}

/// 演劇の待ちの間に設定へ入り、＞演劇再開 で演劇の待っていた 1 本を出し直して続きへ戻る。
#[test]
fn setting_returns_to_stage_with_stage_resume() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path());

    let id = next_id(&value(&runtime, "OnTestStart", &[]));
    let waiting = next_id(&value(&runtime, "OnPlayNext", &[&id]));

    let setting = value(&runtime, "OnTestSetting", &[]);
    let sid = next_id(&setting);
    assert_eq!(
        setting,
        format!("\\__v[disable]\\p[0]設定です。\\_w[950]\\__v\\x\\![raise,OnPlayNext,{sid}]\\e")
    );
    assert_eq!(play_state(&runtime), format!("設定/{sid}/held"));

    let again = value(&runtime, "OnPlayNext", &[&sid]);
    let aid = next_id(&again);
    assert_ne!(aid, waiting);
    assert!(
        again.starts_with("\\_q\\__v[disable]\\p[0]"),
        "reshow head: {again}"
    );
    assert!(
        again.ends_with(&format!(
            "\\p[1]ほう。\\__v\\x\\![raise,OnPlayNext,{aid}]\\e"
        )),
        "reshow body: {again}"
    );
    assert!(!again.contains("設定です"), "{again}");
    assert_eq!(play_state(&runtime), format!("演劇/{aid}/-"));

    let next = value(&runtime, "OnPlayNext", &[&aid]);
    assert!(next.starts_with("\\p[0]おしまい。"), "{next}");
    assert_eq!(read_marks(&runtime), "エンディング:1,第一章:1,第一章:2");
}

/// 既読の行は既読スキップの形で返し、未読の行に着くと既読スキップモードを切にする。
#[test]
fn read_skip_mode_skips_read_lines_until_unread() {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path());

    let id = next_id(&value(&runtime, "OnTestStart", &[]));
    value(&runtime, "OnPlayNext", &[&id]);
    assert_eq!(read_marks(&runtime), "第一章:1,第一章:2");

    let first = value(&runtime, "OnTestReplaySkipping", &[]);
    let id = next_id(&first);
    assert_eq!(
        first,
        format!("\\_q\\p[0]むかしむかし。\\![raise,OnPlayNext,{id}]\\e")
    );
    let second = value(&runtime, "OnPlayNext", &[&id]);
    let id = next_id(&second);
    assert_eq!(
        second,
        format!("\\_q\\p[1]ほう。\\![raise,OnPlayNext,{id}]\\e")
    );
    assert_eq!(
        lua_string(
            &runtime,
            r#"return require("pasta.save")["既読スキップモード"]"#
        ),
        "入"
    );

    let unread = value(&runtime, "OnPlayNext", &[&id]);
    let id = next_id(&unread);
    assert_eq!(
        unread,
        format!("\\p[0]おしまい。\\_w[950]\\x\\![raise,OnPlayNext,{id}]\\e")
    );
    assert_eq!(
        lua_string(
            &runtime,
            r#"return require("pasta.save")["既読スキップモード"]"#
        ),
        "切"
    );
    assert_eq!(read_marks(&runtime), "エンディング:1,第一章:1,第一章:2");
}
