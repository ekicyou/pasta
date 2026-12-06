//! シーンの柱の結合テスト。
//!
//! ゴーストを一時フォルダに作って `PastaLoader::load_with_config` で読み込み、
//! DSL の変換・着いた時の判定・差し込み・組み立て・要求の出口での確定を本物のまま、
//! `SHIORI.request` の応答と着いた時の知らせで確かめる。
//! `PASTA_DEBUG` の中和は `common` の `#[ctor]` に従う。

mod common;

use std::path::{Path, PathBuf};

use pasta_lua::mlua::{Function, Table};
use pasta_lua::{PastaLoader, PastaLuaRuntime, RuntimeConfig};

const DIC: &str = "\
％さくら
　＠笑顔：\\s[5]

＊OnArrive
　＆曲：a.ogg
　さくら：こんにちは

＊OnSameCue
　！曲（a.ogg）
　さくら：こんにちは

＊OnTwoLinePillar
　＆曲：a.ogg
　さくら：こんにちは。
　さくら：＠笑顔　またね？

＊OnTwoLineCue
　！曲（a.ogg）
　さくら：こんにちは。
　さくら：＠笑顔　またね？

＊OnBarePillar
　＆曲：a.ogg

＊OnOnlyCue
　＆曲：a.ogg
　！効果音（ぽん.wav）

＊OnFace
　＆曲：a.ogg
　さくら：＠笑顔

＊OnChoice
　＆曲：a.ogg
　＠？着く先「行く」

＊OnLastCall
　さくら：前
　＞着く先

＊OnMidCall
　さくら：前
　＞途中先
　さくら：戻り

＊途中先
　＆曲：c.ogg
　さくら：中
　＞着く先

＊着く先
　＆曲：b.ogg
　！効果音（ぽん.wav）
　さくら：後

＊OnFnCall
```lua
function SCENE.呼ぶ(act)
    act:call(nil, \"着く先\", {})
    return \"\"
end
```
　さくら：前＠呼ぶ（）

＊OnLuaCall
```lua
function SCENE.移る(act)
    return act:call(nil, \"着く先\", {})
end
```
　さくら：前
　＞移る

＊OnLuaRestore
```lua
function SCENE.寄る(act)
    act:call_restore(nil, \"着く先\", {})
end
```
　さくら：前
　＞寄る

＊OnRelay
　＆曲：a.ogg
　＆環境音：雨
　！効果音（ぽん.wav）
　＞中継先

＊中継先
　＆曲：b.ogg
　さくら：台詞

＊OnWait
　＆曲：a.ogg
　！効果音（ぽん.wav）
　＞チェイントーク
　さくら：続き

＊OnChain
　＆曲：a.ogg
　さくら：前半
　＞チェイントーク
　さくら：後半

＊OnRain
　！環境音（雨）
　さくら：降ってきた

＊OnOverride
　＆曲：a.ogg
　さくら：あ
　！曲（b.ogg）
　さくら：い

＊OnUnnamed
　＆曲：a.ogg
　さくら：一つ目
＊
　さくら：二つ目
";

/// `＊チェイントーク中断` に柱を書いたゴースト
const DIC_INTERRUPT: &str = "\
％さくら
　＠笑顔：\\s[5]

＊OnTalk
　さくら：前半の声
　＞チェイントーク
　さくら：後半の声

＊チェイントーク中断
　＆曲：c.ogg
　さくら：中断の声

＊OnTestSpeak
　＆曲：d.ogg
　さくら：反応の声
";

/// 柱の名前を書いていない属性だけの辞書と、属性を除いた同じ辞書
const DIC_WEATHER: &str = "\
％さくら
　＠笑顔：\\s[5]

＊OnTest
　＆天気：晴れ
　さくら：こんにちは。
　さくら：＠笑顔　またね？
　＞続き

＊続き
　＆季節：春
　さくら：「行くよ。」
";

const DIC_PLAIN: &str = "\
％さくら
　＠笑顔：\\s[5]

＊OnTest
　さくら：こんにちは。
　さくら：＠笑顔　またね？
　＞続き

＊続き
　さくら：「行くよ。」
";

fn load_ghost(base: &Path, dic: &str) -> PastaLuaRuntime {
    let pasta_file = base.join("dic/test/pillar.pasta");
    std::fs::create_dir_all(pasta_file.parent().unwrap()).unwrap();
    std::fs::write(&pasta_file, dic).unwrap();
    std::fs::write(base.join("pasta.toml"), "[loader]\ndebug_mode = true\n").unwrap();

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

/// 着いた時の知らせを `書いた名前:段` で控える受け手を置く（仮は着いた時のトークン数も控える）。
fn listen(runtime: &PastaLuaRuntime) {
    runtime
        .exec(
            r#"
            PILLAR_LOG = {}
            require("pasta.pillar").on_arrive(function(n)
                local s = n.scene_name .. ":" .. n.phase
                if n.phase == "仮" then s = s .. "/" .. #n.act.token end
                PILLAR_LOG[#PILLAR_LOG + 1] = s
            end)
            "#,
        )
        .unwrap();
}

/// 控えた知らせを取り出して空にする。
fn take_log(runtime: &PastaLuaRuntime) -> Vec<String> {
    runtime
        .lua()
        .load(
            r#"
            local out = PILLAR_LOG
            PILLAR_LOG = {}
            return out
            "#,
        )
        .eval::<Vec<String>>()
        .unwrap()
}

fn request_with(runtime: &PastaLuaRuntime, id: &str, method: &str) -> String {
    let lua = runtime.lua();
    let req = lua.create_table().unwrap();
    req.set("id", id).unwrap();
    req.set("method", method).unwrap();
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

fn request(runtime: &PastaLuaRuntime, id: &str) -> String {
    request_with(runtime, id, "get")
}

/// 200 OK であることを確かめ、Value の行の値を返す。
fn value(runtime: &PastaLuaRuntime, id: &str) -> String {
    let response = request(runtime, id);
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

fn assert_204(runtime: &PastaLuaRuntime, id: &str) {
    let response = request(runtime, id);
    assert_eq!(
        response.lines().next(),
        Some("SHIORI/3.0 204 No Content"),
        "{id}: 204 expected: {response:?}"
    );
}

fn fresh() -> (tempfile::TempDir, PastaLuaRuntime) {
    let temp = tempfile::TempDir::new().unwrap();
    let runtime = load_ghost(temp.path(), DIC);
    (temp, runtime)
}

#[test]
fn event_scene_and_last_line_call_arrive() {
    let (_t, rt) = fresh();
    listen(&rt);
    assert_eq!(
        value(&rt, "OnArrive"),
        r"\![sound,loop,a.ogg]\p[0]こんにちは\e"
    );
    assert_eq!(take_log(&rt), ["OnArrive:仮/0", "OnArrive:確定"]);

    assert_eq!(
        value(&rt, "OnLastCall"),
        r"\p[0]前\![sound,stop,a.ogg]\![sound,loop,b.ogg]\![sound,play,ぽん.wav]後\e"
    );
    assert_eq!(
        take_log(&rt),
        [
            "OnLastCall:仮/0",
            "着く先:仮/1",
            "OnLastCall:確定",
            "着く先:確定"
        ]
    );
}

#[test]
fn mid_line_call_and_function_targets_do_not_arrive() {
    let (_t, rt) = fresh();
    listen(&rt);
    // 途中の行の ＞ の先とその先の最後の行の ＞ は着かず、戻っても打ち直さない
    assert_eq!(
        value(&rt, "OnMidCall"),
        r"\p[0]前中\![sound,play,ぽん.wav]後戻り\e"
    );
    assert_eq!(take_log(&rt), ["OnMidCall:仮/0", "OnMidCall:確定"]);

    // ＠関数の先で act:call しても着かない
    assert_eq!(
        value(&rt, "OnFnCall"),
        r"\p[0]前\![sound,play,ぽん.wav]後\e"
    );
    assert_eq!(take_log(&rt), ["OnFnCall:仮/0", "OnFnCall:確定"]);

    // Lua の act:call は最後の行の ＞、act:call_restore は途中の行の ＞ と同じ
    assert_eq!(
        value(&rt, "OnLuaRestore"),
        r"\p[0]前\![sound,play,ぽん.wav]後\e"
    );
    assert_eq!(take_log(&rt), ["OnLuaRestore:仮/0", "OnLuaRestore:確定"]);
    assert_eq!(
        value(&rt, "OnLuaCall"),
        r"\p[0]前\![sound,loop,b.ogg]\![sound,play,ぽん.wav]後\e"
    );
    assert_eq!(
        take_log(&rt),
        [
            "OnLuaCall:仮/0",
            "着く先:仮/1",
            "OnLuaCall:確定",
            "着く先:確定"
        ]
    );
}

#[test]
fn waits_for_first_action_line() {
    let (_t, rt) = fresh();
    listen(&rt);
    // 柱だけで台詞なしの流れは 204 のまま、知らせは取り消し
    assert_204(&rt, "OnBarePillar");
    assert_eq!(
        take_log(&rt),
        ["OnBarePillar:仮/0", "OnBarePillar:取り消し"]
    );

    // ト書きだけの流れはト書きを今のとおり出し、柱は出さない
    assert_eq!(value(&rt, "OnOnlyCue"), r"\![sound,play,ぽん.wav]\e");
    assert_eq!(take_log(&rt), ["OnOnlyCue:仮/0", "OnOnlyCue:取り消し"]);

    // 表情だけのアクター行・選択肢の行もアクション行
    assert_eq!(value(&rt, "OnFace"), r"\![sound,loop,a.ogg]\p[0]\s[5]\e");
    assert_eq!(take_log(&rt), ["OnFace:仮/0", "OnFace:確定"]);
}

#[test]
fn choice_line_is_action_line() {
    let (_t, rt) = fresh();
    let v = value(&rt, "OnChoice");
    assert!(v.starts_with(r"\![sound,loop,a.ogg]\![*]\q[行く,"), "{v}");
}

#[test]
fn cue_only_piece_carries_pillar_to_next_piece() {
    let (_t, rt) = fresh();
    listen(&rt);
    assert_eq!(value(&rt, "OnWait"), r"\![sound,play,ぽん.wav]\e");
    assert_eq!(take_log(&rt), ["OnWait:仮/0"]);
    assert_eq!(
        value(&rt, "OnTestContinue"),
        r"\![sound,loop,a.ogg]\p[0]続き\e"
    );
    assert_eq!(take_log(&rt), ["OnWait:確定"]);
}

#[test]
fn position_and_relay_overlap() {
    let (_t, rt) = fresh();
    listen(&rt);
    assert_eq!(
        value(&rt, "OnRelay"),
        r"\![sound,loop,雨]\![sound,play,ぽん.wav]\![sound,loop,b.ogg]\p[0]台詞\e"
    );
    assert_eq!(
        take_log(&rt),
        ["OnRelay:仮/0", "中継先:仮/1", "OnRelay:確定", "中継先:確定"]
    );
}

#[test]
fn chain_talk_second_piece_has_no_pillar() {
    let (_t, rt) = fresh();
    listen(&rt);
    assert_eq!(value(&rt, "OnChain"), r"\![sound,loop,a.ogg]\p[0]前半\e");
    assert_eq!(take_log(&rt), ["OnChain:仮/0", "OnChain:確定"]);
    assert_eq!(value(&rt, "OnTestContinue"), r"\p[0]後半\e");
    assert!(take_log(&rt).is_empty());
}

#[test]
fn same_rules_as_cue_command() {
    // 柱と同じ名前のト書きは、行末の待ち・改行・外見まで同じ文字列になる
    let (_t1, pillar) = fresh();
    let (_t2, cue) = fresh();
    assert_eq!(value(&pillar, "OnArrive"), value(&cue, "OnSameCue"));
    let (_t3, pillar) = fresh();
    let (_t4, cue) = fresh();
    assert_eq!(
        value(&pillar, "OnTwoLinePillar"),
        value(&cue, "OnTwoLineCue")
    );

    // 同じ値なら何も出さず、書いていない名前（環境音）には触らない
    let (_t, rt) = fresh();
    assert_eq!(value(&rt, "OnRain"), r"\![sound,loop,雨]\p[0]降ってきた\e");
    assert_eq!(
        value(&rt, "OnArrive"),
        r"\![sound,loop,a.ogg]\p[0]こんにちは\e"
    );
    assert_eq!(value(&rt, "OnArrive"), r"\p[0]こんにちは\e");

    // ト書きで後から変えられる
    let (_t, rt) = fresh();
    assert_eq!(
        value(&rt, "OnOverride"),
        r"\![sound,loop,a.ogg]\p[0]あ\![sound,stop,a.ogg]\![sound,loop,b.ogg]い\e"
    );
}

#[test]
fn notify_has_no_notice_and_no_pillar() {
    let (_t, rt) = fresh();
    listen(&rt);
    request_with(&rt, "OnArrive", "notify");
    assert!(take_log(&rt).is_empty());
    // NOTIFY で覚えた値は改まらない
    assert_eq!(
        value(&rt, "OnArrive"),
        r"\![sound,loop,a.ogg]\p[0]こんにちは\e"
    );
}

#[test]
fn unnamed_scene_does_not_inherit_pillar() {
    let (_t, rt) = fresh();
    let mut seen = Vec::new();
    for _ in 0..2 {
        rt.exec(r#"require("pasta.store").cue_state = {}"#).unwrap();
        seen.push(value(&rt, "OnUnnamed"));
    }
    seen.sort();
    assert_eq!(
        seen,
        [r"\![sound,loop,a.ogg]\p[0]一つ目\e", r"\p[0]二つ目\e"]
    );
}

#[test]
fn interrupt_scene_pillar_goes_into_returned_piece() {
    let temp = tempfile::TempDir::new().unwrap();
    let rt = load_ghost(temp.path(), DIC_INTERRUPT);
    listen(&rt);
    assert_eq!(value(&rt, "OnTalk"), r"\p[0]前半の声\e");
    take_log(&rt);
    let v = value(&rt, "OnTestSpeak");
    assert_eq!(v, r"\![sound,loop,c.ogg]\p[0]中断の声\e");
    assert_eq!(
        take_log(&rt),
        [
            "OnTestSpeak:仮/0",
            "チェイントーク中断:仮/0",
            "OnTestSpeak:取り消し",
            "チェイントーク中断:確定"
        ]
    );
}

#[test]
fn dictionary_without_pillar_names_is_unchanged() {
    let outputs = |dic: &str, with_receiver: bool| {
        let temp = tempfile::TempDir::new().unwrap();
        let rt = load_ghost(temp.path(), dic);
        if with_receiver {
            listen(&rt);
        }
        (value(&rt, "OnTest"), value(&rt, "OnTest"))
    };
    let plain = outputs(DIC_PLAIN, false);
    assert_eq!(outputs(DIC_WEATHER, false), plain);
    assert_eq!(outputs(DIC_WEATHER, true), plain);
}
