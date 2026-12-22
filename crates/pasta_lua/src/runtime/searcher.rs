//! LuaJIT 標準の Lua ファイル searcher（`package.loaders[2]`）の同型置換。
//!
//! 標準との差は 2 点だけである。
//!
//! 1. ファイルを開く API を narrow `fopen` から Rust std（wide API）へ変える。
//!    std は 248 文字以上の絶対パスへ拡張長プレフィックスを内部で付与するため、
//!    設置パスが 260 文字を超えてもモジュールを解決できる。
//! 2. `package.path` とモジュール名を ANSI ではなく UTF-8 として解釈する。
//!
//! 候補パスの生成規則・探索順・チャンク識別子・メッセージ文言は LuaJIT
//! `lib_package.c`（`searchpath` / `loader_Lua`）と同一に保つ。ASCII パスでは
//! 標準とバイト単位で同一の結果になる。
//!
//! パス長の判定・`\\?\` の明示付与・短縮名変換・`canonicalize` は一切行わない。
//! 候補パス文字列は、ファイルを開くパス・チャンク識別子・エラーメッセージの 3 箇所に
//! **そのまま**使われる。

use crate::loader::DicSource;
use mlua::{Function, Lua, Result as LuaResult, Table, Value};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

/// モジュール名の `.` を置換するディレクトリ区切り（LuaJIT の `LUA_DIRSEP`）。
#[cfg(windows)]
const DIR_SEP: &str = "\\";
#[cfg(not(windows))]
const DIR_SEP: &str = "/";

/// 検索パス設定文字列の区切り（LuaJIT の `LUA_PATHSEP`）。
const PATH_SEP: char = ';';

/// テンプレート中のモジュール名プレースホルダ（LuaJIT の `LUA_PATH_MARK`）。
const PATH_MARK: char = '?';

/// 想定する `package.loaders` の要素数（preload / Lua / C / C-root）。
const EXPECTED_LOADERS_LEN: usize = 4;

/// 標準の Lua ファイル searcher が置かれている位置。
const LUA_LOADER_INDEX: usize = 2;

/// searcher 本体となる Lua ラッパ。
///
/// Rust 側は値を返すだけにし、ロード失敗の送出はこの Lua 側で行う。Rust の `Err`
/// をそのまま返すと `pcall(require, …)` が受け取る値が文字列から userdata へ
/// 変わるためである。`error(msg, 0)` は位置情報を付けないので、
/// 標準（C 関数からの `luaL_error`）と文言がバイト単位で一致する。
const WRAPPER_CHUNK: &str = r#"
local find = ...
return function(name)
  local loader, message, is_load_error = find(name)
  if is_load_error then
    error(message, 0)
  end
  if loader ~= nil then
    return loader
  end
  return message
end
"#;

/// 探索の結果。
enum SearchOutcome {
    /// 最初に開けた候補。`candidate` は命名と読み込みに共通の文字列。
    Found { candidate: String, source: Vec<u8> },
    /// すべての候補が開けなかった。`message` は `"\n\tno file '<candidate>'"` の連結。
    NotFound { message: String },
    /// 開けたが読み込めなかった。
    Unreadable {
        candidate: String,
        cause: std::io::Error,
    },
}

/// `package.path` とモジュール名から候補パスを順に生成する（純粋関数・FS 非依存）。
///
/// 空テンプレートはスキップする。戻り値の順序がそのまま探索順である。
/// 長さの判定は行わない。
fn candidate_paths(package_path: &str, module_name: &str) -> Vec<String> {
    // 標準は `luaL_gsub(name, ".", LUA_DIRSEP)` をループの外で 1 回だけ行う。
    let name = module_name.replace('.', DIR_SEP);
    package_path
        .split(PATH_SEP)
        .filter(|template| !template.is_empty())
        .map(|template| template.replace(PATH_MARK, &name))
        .collect()
}

/// 候補を順に開き、最初に開けたものを採用する。
///
/// 開けなかった理由（不在・権限・不正なパス）は標準と同じく区別せず、次の候補へ進む。
fn search(package_path: &str, module_name: &str) -> SearchOutcome {
    let mut message = String::new();
    for candidate in candidate_paths(package_path, module_name) {
        let Ok(mut file) = std::fs::File::open(&candidate) else {
            message.push_str(&format!("\n\tno file '{candidate}'"));
            continue;
        };
        let mut source = Vec::new();
        return match file.read_to_end(&mut source) {
            Ok(_) => SearchOutcome::Found { candidate, source },
            Err(cause) => SearchOutcome::Unreadable { candidate, cause },
        };
    }
    SearchOutcome::NotFound { message }
}

/// searcher の本体（Lua ラッパから呼ばれる Rust 関数）。
///
/// 戻り値は `(loader, message, is_load_error)`。
/// - 解決成功: `(関数, nil, false)`
/// - 未検出: `(nil, no file 行の連結, false)` — `require` が他の searcher の文字列と
///   連結して `module '<name>' not found:…` を送出する。
/// - ロード失敗: `(nil, メッセージ, true)` — ラッパが `error(message, 0)` する。
fn find_module(
    lua: &Lua,
    module_name: mlua::LuaString,
) -> LuaResult<(Option<Function>, Option<String>, bool)> {
    let module_name = String::from_utf8_lossy(&module_name.as_bytes()).into_owned();

    let package: Table = lua.globals().get("package")?;
    let Value::String(package_path) = package.get::<Value>("path")? else {
        // 標準（`findfile` の `luaL_error`）と同一文言・同一の型（文字列エラー）。
        return Ok((
            None,
            Some("'package.path' must be a string".to_string()),
            true,
        ));
    };
    // `package.path` に UTF-8 として不正なバイト列が含まれる場合は lossy 変換され、
    // その候補は開けず `no file` 行に載る。
    let package_path = String::from_utf8_lossy(&package_path.as_bytes()).into_owned();

    match search(&package_path, &module_name) {
        SearchOutcome::Found { candidate, source } => {
            // チャンク識別子は `@` + 候補パス。標準 `luaL_loadfilex` と同一。
            match lua
                .load(&source[..])
                .set_name(format!("@{candidate}"))
                .into_function()
            {
                Ok(loader) => {
                    record_chunk(lua, &module_name, &candidate)?;
                    Ok((Some(loader), None, false))
                }
                Err(e) => Ok((None, Some(load_error(&module_name, &candidate, &e)), true)),
            }
        }
        SearchOutcome::NotFound { message } => Ok((None, Some(message), false)),
        SearchOutcome::Unreadable { candidate, cause } => {
            let cause = format!("cannot read {candidate}: {cause}");
            Ok((
                None,
                Some(format!(
                    "error loading module '{module_name}' from file '{candidate}':\n\t{cause}"
                )),
                true,
            ))
        }
    }
}

/// 標準 `loaderror` と同一書式のロード失敗メッセージを組み立てる。
///
/// 構文エラーの本文は `SyntaxError { message }` をそのまま使う。mlua の Display が
/// 付ける `syntax error: ` 接頭辞を載せると標準と文言が食い違うためである。
fn load_error(module_name: &str, candidate: &str, error: &mlua::Error) -> String {
    let cause = match error {
        mlua::Error::SyntaxError { message, .. } => message.clone(),
        other => other.to_string(),
    };
    format!("error loading module '{module_name}' from file '{candidate}':\n\t{cause}")
}

/// 読み込んだファイルの表を Lua から読む名前（`require("@pasta_chunks")`）。
pub const CHUNK_TABLE_MODULE: &str = "@pasta_chunks";

/// 標準ランタイムの置き場所（ゴーストのフォルダーから見た形）。この下は表に控えない。
const RUNTIME_REL: &str = "profile/pasta/pasta_scripts/";

/// LuaJIT がエラー文のチャンク名を縮める長さ（`LUA_IDSIZE`）。
const LUA_IDSIZE: usize = 60;

/// 表を作るための場所と、キーごとに最初に読み込んだ候補パス（重複の見分け用）。
struct ChunkTable {
    /// ゴーストのフォルダー（`\` を `/` にそろえ、末尾の `/` を落とした形）。
    ghost_dir: String,
    /// 変換した Lua のキャッシュ（ゴーストから見た形・`/` 区切り・末尾に `/`）。
    cache_rel: String,
    /// キー → そのキーを最初に作った候補パス。標準ランタイム・ゴーストの外も含む。
    seen: HashMap<Vec<u8>, String>,
    /// 辞書のモジュール名 → キャッシュの元のファイル（`LoaderContext::pasta_sources`）。
    pasta_sources: HashMap<String, DicSource>,
    /// 読み込んだ `.pasta` のキャッシュの候補パス（全体）→ その `.pasta` のパス。
    pasta_of: HashMap<String, String>,
}

/// 候補パスを、エラー文の位置の接頭辞に出る形（`@` を除いたチャンク名）にする。
///
/// LuaJIT `lj_debug_shortname` と同じく、60 バイト以上なら `...` ＋ 末尾 56 バイト。
/// バイトで切るので、先頭で UTF-8 の文字が割れることがある。
fn error_form(candidate: &str) -> Vec<u8> {
    let bytes = candidate.as_bytes();
    if bytes.len() < LUA_IDSIZE {
        return bytes.to_vec();
    }
    let mut key = b"...".to_vec();
    key.extend_from_slice(&bytes[bytes.len() - (LUA_IDSIZE - 4)..]);
    key
}

/// 読み込んだファイルの表（`@pasta_chunks`）を作り、探索関数が控えられるようにする。
///
/// キーは [`error_form`] の形、値は次のどれか。
/// - 作者の `.lua`: ゴーストのフォルダーから見たパス（区切りは `\`。例 `scripts\天気.lua`）
/// - `dic/` の `.lua` をキャッシュに写したもの: 元の `.lua` のパス（例 `dic\道具.lua`）
/// - `.pasta` から変換したキャッシュ: 表 `{ pasta = "dic\\天気.pasta" }`
/// - 2 つのファイルが同じキーになった: `false`（見分けられない。無いのと同じに扱う）
///
/// 標準ランタイム・ゴーストの外・`pasta_sources` に無いキャッシュは控えない（重複の見分けには数える）。
pub(crate) fn register_chunk_table(
    lua: &Lua,
    ghost_dir: &Path,
    cache_dir: &str,
    pasta_sources: &HashMap<String, DicSource>,
) -> LuaResult<()> {
    let ghost_dir = ghost_dir.to_string_lossy().replace('\\', "/");
    let cache_rel = format!("{}/", cache_dir.replace('\\', "/").trim_matches('/'));
    lua.set_app_data(ChunkTable {
        ghost_dir: ghost_dir.trim_end_matches('/').to_string(),
        cache_rel,
        seen: HashMap::new(),
        pasta_sources: pasta_sources.clone(),
        pasta_of: HashMap::new(),
    });
    let package: Table = lua.globals().get("package")?;
    let loaded: Table = package.get("loaded")?;
    loaded.set(CHUNK_TABLE_MODULE, lua.create_table()?)
}

/// 読み込めた候補パスを表に控える（[`register_chunk_table`] の前なら何もしない）。
fn record_chunk(lua: &Lua, module_name: &str, candidate: &str) -> LuaResult<()> {
    let key = error_form(candidate);
    let value = {
        let Some(mut table) = lua.app_data_mut::<ChunkTable>() else {
            return Ok(());
        };
        let table = &mut *table;
        let path = candidate.replace('\\', "/");
        let rel = path
            .strip_prefix(&table.ghost_dir)
            .and_then(|p| p.strip_prefix('/'));
        let in_cache = rel.is_some_and(|r| r.starts_with(&table.cache_rel));
        // キーの重複に左右されないよう、全体のパスで控える。
        if in_cache && let Some(DicSource::Pasta(pasta)) = table.pasta_sources.get(module_name) {
            table.pasta_of.insert(candidate.to_string(), pasta.clone());
        }
        match table.seen.get(&key) {
            Some(first) if first == candidate => return Ok(()),
            Some(_) => Value::Boolean(false),
            None => {
                table.seen.insert(key.clone(), candidate.to_string());
                let Some(rel) = rel else {
                    return Ok(()); // ゴーストの外
                };
                if in_cache {
                    match table.pasta_sources.get(module_name) {
                        Some(DicSource::Pasta(pasta)) => {
                            let entry = lua.create_table()?;
                            entry.set("pasta", pasta.replace('/', "\\"))?;
                            Value::Table(entry)
                        }
                        Some(DicSource::Lua(src)) => {
                            Value::String(lua.create_string(src.replace('/', "\\"))?)
                        }
                        None => return Ok(()), // 元の分からないキャッシュ
                    }
                } else if rel.starts_with(RUNTIME_REL) {
                    return Ok(());
                } else {
                    Value::String(lua.create_string(rel.replace('/', "\\"))?)
                }
            }
        }
    };
    let package: Table = lua.globals().get("package")?;
    let loaded: Table = package.get("loaded")?;
    let Value::Table(chunks) = loaded.get::<Value>(CHUNK_TABLE_MODULE)? else {
        return Ok(());
    };
    chunks.raw_set(lua.create_string(&key)?, value)
}

/// 読み込んだ候補の全体のパス（`Function::info().source` から `@` を除いた形）から、
/// その `.pasta` のパス（ゴーストのフォルダーから見た形）を返す。
/// `.pasta` から変換したキャッシュでなければ None（作者の `.lua`・`dic/` の `.lua` の写し・表の無い VM）。
pub(crate) fn pasta_file_of(lua: &Lua, candidate: &str) -> Option<String> {
    lua.app_data_ref::<ChunkTable>()?
        .pasta_of
        .get(candidate)
        .cloned()
}

/// `package.loaders[2]` を Rust 実装の Lua ファイル searcher へ置換する。
///
/// VM 構築時（他のどの Lua コードよりも前）に 1 回だけ呼ぶ。
///
/// `package.loaders` と `package.searchers` は LuaJIT では同一テーブルのため、
/// インプレース代入が両名称から見える。preload（1 番目）と C searcher
/// （3・4 番目）は触らない。
///
/// # Errors
///
/// `package.loaders` が想定レイアウト（4 要素のテーブル）でない場合に `Err` を返す。
/// mlua / LuaJIT の更新でレイアウトが変わったときに、黙って別の searcher を上書き
/// しないための検証である。この `Err` は起動失敗として伝搬し、500 とログで可視化
/// される。
pub fn install_module_searcher(lua: &Lua) -> LuaResult<()> {
    let package: Table = lua.globals().get("package")?;
    let loaders: Table = package.get("loaders")?;

    let len = loaders.raw_len();
    if len != EXPECTED_LOADERS_LEN {
        return Err(mlua::Error::runtime(format!(
            "unexpected 'package.loaders' layout: expected {EXPECTED_LOADERS_LEN} entries, found {len}"
        )));
    }

    let find = lua.create_function(find_module)?;
    let wrapper: Function = lua
        .load(WRAPPER_CHUNK)
        .set_name("=pasta_searcher")
        .into_function()?
        .call(find)?;

    loaders.raw_set(LUA_LOADER_INDEX, wrapper)?;
    Ok(())
}

#[cfg(test)]
#[path = "searcher_tests.rs"]
mod tests;
