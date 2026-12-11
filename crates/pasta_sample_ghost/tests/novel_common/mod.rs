//! hello-novel の見本のテストの共通の手助け
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use pasta_lua::PastaLuaRuntime;
use pasta_lua::loader::PastaLoader;
use tempfile::TempDir;

/// 環境の PASTA_DEBUG を main の前に外す（デバッグの関門が開いてシーンマップを作るのを避ける）。
/// main の前（まだ 1 スレッド）なので Rust 2024 の unsafe な `remove_var` を競合なく呼べる。
#[ctor::ctor(unsafe)]
fn neutralize_debug_env() {
    unsafe {
        std::env::remove_var("PASTA_DEBUG");
    }
}

#[derive(Debug)]
pub struct Choice {
    pub label: String,
    pub id: String,
    /// 選択肢を出したグローバルシーンの名前。`\q` に第 3 引数が無ければ空
    pub scene: String,
}

#[derive(Debug)]
pub struct PlayState {
    pub mode: String,
    pub held: bool,
}

#[derive(Debug)]
pub struct SceneEntry {
    pub file: String,
    pub global: String,
    pub local: Option<String>,
    pub calls: Vec<String>,
}

/// コミット済みの hello-novel の ghost/master
pub fn master_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("ghosts/hello-novel/ghost/master")
}

/// hello-novel の ghost/master を profile/ と pasta.dll を除いて一時フォルダへ写す
pub fn novel_master_copy() -> TempDir {
    let temp = TempDir::new().expect("tempdir");
    copy(&master_dir(), temp.path());
    temp
}

fn copy(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).expect("create dst dir");
    for entry in std::fs::read_dir(src).expect("read src dir") {
        let entry = entry.expect("read dir entry");
        let path = entry.path();
        let name = entry.file_name();
        if entry.metadata().expect("metadata").is_dir() {
            if name != "profile" {
                copy(&path, &dst.join(&name));
            }
        } else if name != "pasta.dll" {
            std::fs::copy(&path, dst.join(&name)).expect("copy file");
        }
    }
}

/// 写したフォルダを読み込む（同じフォルダを読み直せば、起動し直しになる）
pub fn load(dir: &Path) -> PastaLuaRuntime {
    PastaLoader::load(dir).unwrap_or_else(|e| panic!("{} を読み込めない: {e}", dir.display()))
}

/// SHIORI.request に GET を渡し、応答の全文を返す。refs は Reference0 から順に
pub fn request(rt: &PastaLuaRuntime, id: &str, refs: &[&str]) -> String {
    // 値は長括弧で埋め込む（引用符が入っても壊れない）
    let lua_str = |v: &str| {
        assert!(!v.contains("]=]"), "Reference の値 `{v}` に `]=]` がある");
        format!("[=[{v}]=]")
    };
    let reference: String = refs
        .iter()
        .enumerate()
        .map(|(n, v)| format!("[{n}] = {}, ", lua_str(v)))
        .collect();
    let script = format!(
        r#"local SHIORI = require("pasta.shiori.entry")
return SHIORI.request({{ id = {id}, method = "get", version = 30, charset = "UTF-8",
    sender = "SSP", reference = {{ {reference}}}, dic = {{}} }})"#,
        id = lua_str(id),
    );
    let v = rt
        .exec(&script)
        .unwrap_or_else(|e| panic!("{id} {refs:?}: SHIORI.request が Lua の誤りで止まった: {e}"));
    v.as_string()
        .and_then(|s| s.to_str().ok().map(|s| s.to_string()))
        .unwrap_or_else(|| panic!("{id} {refs:?}: SHIORI.request が文字列を返さない: {v:?}"))
}

/// 200 の Value を返す。200 でなければ panic
pub fn value(rt: &PastaLuaRuntime, id: &str, refs: &[&str]) -> String {
    value_of(&request(rt, id, refs))
}

/// 応答の全文から 200 の Value を返す。200 でなければ panic
pub fn value_of(response: &str) -> String {
    assert!(
        response.starts_with("SHIORI/3.0 200 OK"),
        "200 でない応答:\n{response}"
    );
    response
        .lines()
        .find_map(|l| l.strip_prefix("Value: "))
        .unwrap_or_else(|| panic!("200 の応答に Value が無い:\n{response}"))
        .to_string()
}

/// 応答が 204 か
pub fn is_no_content(response: &str) -> bool {
    response.starts_with("SHIORI/3.0 204")
}

/// 1 本の末尾（`\e` の手前）の \![raise,OnPlayNext,ID] の ID
pub fn next_id(script: &str) -> Option<String> {
    const TAG: &str = "\\![raise,OnPlayNext,";
    let script = script.strip_suffix("\\e").unwrap_or(script);
    let rest = script.strip_suffix(']')?;
    let at = rest.rfind(TAG)?;
    let id = &rest[at + TAG.len()..];
    (!id.contains(['[', ']', ','])).then(|| id.to_string())
}

/// 1 本の \q[字,ID,シーン] を全部返す（`\\`・`\]`・`\,` の逃がしを戻す）
pub fn choices(script: &str) -> Vec<Choice> {
    let mut found = Vec::new();
    let mut rest = script;
    while let Some(at) = rest.find("\\q[") {
        let mut args = vec![String::new()];
        let mut chars = rest[at + 3..].char_indices();
        let mut end = None;
        while let Some((i, c)) = chars.next() {
            match c {
                '\\' => {
                    let (_, escaped) = chars
                        .next()
                        .unwrap_or_else(|| panic!("\\q が閉じていない: {script}"));
                    args.last_mut().unwrap().push(escaped);
                }
                ',' => args.push(String::new()),
                ']' => {
                    end = Some(at + 3 + i + 1);
                    break;
                }
                _ => args.last_mut().unwrap().push(c),
            }
        }
        let end = end.unwrap_or_else(|| panic!("\\q が閉じていない: {script}"));
        let mut args = args.into_iter();
        found.push(Choice {
            label: args.next().unwrap_or_default(),
            id: args.next().unwrap_or_default(),
            scene: args.next().unwrap_or_default(),
        });
        rest = &rest[end..];
    }
    found
}

/// 字が label の選択肢（無ければ、字が `label　…` で始まる一覧の行）を OnChoiceSelectEx で選び、応答の全文を返す。無ければ panic
pub fn choose(rt: &PastaLuaRuntime, script: &str, label: &str) -> String {
    let all = choices(script);
    let row = format!("{label}　");
    let c = all
        .iter()
        .find(|c| c.label == label)
        .or_else(|| all.iter().find(|c| c.label.starts_with(&row)))
        .unwrap_or_else(|| {
            let labels: Vec<&str> = all.iter().map(|c| c.label.as_str()).collect();
            panic!("選択肢 `{label}` が無い（在るのは {labels:?}）:\n{script}")
        });
    // On・script: の ID は SSP が OnChoiceSelectEx でなくその名前で送る。見本はこの形を出さない
    assert!(
        !c.id.starts_with("On") && !c.id.starts_with("script:"),
        "選択肢 `{label}` の ID `{}` は OnChoiceSelectEx で送らない形",
        c.id
    );
    request(rt, "OnChoiceSelectEx", &[&c.label, &c.id, &c.scene])
}

/// 確定した走り方（"トーク"・"演劇"・"設定"）と、演劇を取っておいているか
pub fn play_state(rt: &PastaLuaRuntime) -> PlayState {
    let v = rt
        .exec(
            r#"local p = require("pasta.store").play
return tostring(p.mode) .. "\n" .. tostring(p.held ~= nil)"#,
        )
        .unwrap_or_else(|e| panic!("pasta.store の play を読めない: {e}"));
    let s = v
        .as_string()
        .and_then(|s| s.to_str().ok().map(|s| s.to_string()))
        .unwrap_or_else(|| panic!("play の読み出しが文字列でない: {v:?}"));
    let (mode, held) = s.split_once('\n').expect("mode と held の 2 行");
    PlayState {
        mode: mode.to_string(),
        held: held == "true",
    }
}

/// 筋書きを別のスレッドで走らせ、secs 秒を超えたら name を付けて panic する。
/// 筋書きの panic はそのまま返す。時間切れのスレッドは止められず、テストの実行ファイルの終わりで消える
pub fn watchdog<T: Send + 'static>(
    name: &str,
    secs: u64,
    f: impl FnOnce() -> T + Send + 'static,
) -> T {
    let (tx, rx) = mpsc::channel();
    let handle = std::thread::Builder::new()
        .name(name.to_string())
        .spawn(move || {
            let _ = tx.send(f());
        })
        .expect("筋書きのスレッドを立てられない");
    match rx.recv_timeout(Duration::from_secs(secs)) {
        Ok(v) => v,
        Err(mpsc::RecvTimeoutError::Disconnected) => match handle.join() {
            Err(payload) => std::panic::resume_unwind(payload),
            Ok(()) => unreachable!("筋書きが値を送らずに終わった"),
        },
        Err(mpsc::RecvTimeoutError::Timeout) => {
            panic!("筋書き `{name}` が {secs} 秒を超えた（止まらないループの疑い）")
        }
    }
}

/// 辞書のフォルダの *.pasta の行を読み、グローバルシーン・ローカルシーン・そこからの ＞ の飛び先を並べる。
/// ローカルシーンの前の ＞ はグローバルシーンの項目（local が None）に入る。Lua のブロックと注釈の行は読まない
pub fn scan_dic(dir: &Path) -> Vec<SceneEntry> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{} を読めない: {e}", dir.display()))
        .map(|e| e.expect("dic の項目を読めない").path())
        .filter(|p| p.extension().is_some_and(|e| e == "pasta"))
        .collect();
    files.sort();

    let name_of = |s: &str| -> String {
        s.split(|c: char| c.is_whitespace() || matches!(c, '＆' | '&' | '＃' | '#' | '（' | '('))
            .next()
            .unwrap_or("")
            .to_string()
    };

    let mut entries: Vec<SceneEntry> = Vec::new();
    for path in files {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{} を読めない: {e}", path.display()));
        let mut global: Option<String> = None;
        let mut fence = 0; // 開いている Lua ブロックのフェンスの本数（0 は外）
        for line in source.lines() {
            let ticks = line.chars().take_while(|&c| c == '`').count();
            if ticks >= 3 && (fence == 0 || ticks == fence) {
                fence = if fence == 0 { ticks } else { 0 };
                continue;
            }
            if fence > 0 {
                continue;
            }
            if let Some(rest) = line.strip_prefix('＊').or_else(|| line.strip_prefix('*')) {
                // 名前の無い ＊ は直前のグローバルシーンの続き
                let name = name_of(rest);
                let name = if name.is_empty() {
                    global.clone().unwrap_or_default()
                } else {
                    name
                };
                global = Some(name.clone());
                entries.push(SceneEntry {
                    file: file.clone(),
                    global: name,
                    local: None,
                    calls: Vec::new(),
                });
                continue;
            }
            let Some(g) = &global else { continue };
            if !line.starts_with(char::is_whitespace) {
                continue;
            }
            let body = line.trim_start();
            if let Some(rest) = body.strip_prefix('・').or_else(|| body.strip_prefix('-')) {
                entries.push(SceneEntry {
                    file: file.clone(),
                    global: g.clone(),
                    local: Some(name_of(rest)),
                    calls: Vec::new(),
                });
            } else if body.starts_with(['＞', '>']) {
                let target = name_of(body.trim_start_matches(['＞', '>']));
                entries.last_mut().expect("シーンの中").calls.push(target);
            }
        }
        assert_eq!(fence, 0, "{file}: Lua ブロックが閉じていない");
    }
    entries
}
