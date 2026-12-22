use super::*;

/// 検索パス設定文字列は `;` で分割され、空要素はスキップされる。
#[test]
fn candidate_paths_splits_on_path_separator_and_skips_empty() {
    let got = candidate_paths(";a/?.lua;;b/?/init.lua;", "m");
    // テンプレート側の区切りはそのまま残る（置換対象はモジュール名の `.` だけ）。
    assert_eq!(got, vec!["a/m.lua".to_string(), "b/m/init.lua".to_string()]);
}

/// テンプレート中の `?` は最初の 1 個ではなく全て置換される。
#[test]
fn candidate_paths_replaces_every_mark() {
    let got = candidate_paths("x/?/?.lua", "m");
    assert_eq!(got, vec!["x/m/m.lua".to_string()]);
}

/// モジュール名の `.` は OS のディレクトリ区切りへ置換される。
#[test]
fn candidate_paths_replaces_dots_with_dir_separator() {
    let got = candidate_paths("r/?.lua", "pasta.shiori.entry");
    assert_eq!(
        got,
        vec![format!("r/pasta{DIR_SEP}shiori{DIR_SEP}entry.lua")]
    );
}

/// 非 ASCII のモジュール名（`dic/会話.pasta` 由来）も UTF-8 のまま扱う。
#[test]
fn candidate_paths_keeps_non_ascii_module_name() {
    let got = candidate_paths("r/?.lua", "pasta.scene.会話");
    assert_eq!(got, vec![format!("r/pasta{DIR_SEP}scene{DIR_SEP}会話.lua")]);
}

/// `?` を含まないテンプレートはそのまま候補になる（標準と同じ）。
#[test]
fn candidate_paths_keeps_template_without_mark() {
    let got = candidate_paths("fixed.lua", "m");
    assert_eq!(got, vec!["fixed.lua".to_string()]);
}

/// 独自のパス長上限を持たない。
#[test]
fn candidate_paths_has_no_length_limit() {
    let deep = format!("C:/{}/?.lua", "d".repeat(400));
    let got = candidate_paths(&deep, "m");
    assert_eq!(got.len(), 1);
    assert!(got[0].len() > 400);
    assert!(!got[0].contains("\\?\\"));
}

/// 未検出メッセージは候補順の `no file` 行の連結である。
#[test]
fn search_not_found_message_lists_every_candidate_in_order() {
    let outcome = search("no/such/?.lua;other/?/init.lua", "m");
    match outcome {
        SearchOutcome::NotFound { message } => assert_eq!(
            message,
            "\n\tno file 'no/such/m.lua'\n\tno file 'other/m/init.lua'"
        ),
        _ => panic!("見つからないはずの候補で NotFound 以外になった"),
    }
}

/// 想定レイアウト（4 要素）なら 2 番目だけが置換される。
#[test]
fn install_module_searcher_replaces_only_the_lua_loader() {
    let lua = production_like_vm();
    let before: Vec<mlua::Function> = loaders_of(&lua);
    install_module_searcher(&lua).expect("標準レイアウトの VM で設置に失敗した");
    let after: Vec<mlua::Function> = loaders_of(&lua);

    assert_eq!(after.len(), 4);
    assert_eq!(before[0], after[0]);
    assert_ne!(before[1], after[1]);
    assert_eq!(before[2], after[2]);
    assert_eq!(before[3], after[3]);
}

/// レイアウトが想定と異なる VM では設置せずに Err を返す。
#[test]
fn install_module_searcher_rejects_unexpected_layout() {
    let lua = production_like_vm();
    lua.load("table.remove(package.loaders)")
        .exec()
        .expect("searcher テーブルの縮小に失敗した");
    let err = install_module_searcher(&lua).expect_err("レイアウト違反なのに設置が成功した");
    assert!(err.to_string().contains("package.loaders"), "{err}");
}

/// ラッパ経由の往復: 解決したチャンクの識別子が `@` + 候補パスであり、未検出と
/// 構文エラーがいずれも Lua **文字列**エラーとして届く。
#[test]
fn installed_searcher_resolves_and_raises_string_errors() {
    let dir = tempfile::tempdir().expect("一時ディレクトリの作成に失敗した");
    let root = dir.path().to_string_lossy().replace('\\', "/");
    std::fs::write(
        dir.path().join("ok.lua"),
        "return debug.getinfo(1, 'S').source",
    )
    .unwrap();
    std::fs::write(dir.path().join("bad.lua"), "return return").unwrap();

    let lua = production_like_vm();
    install_module_searcher(&lua).unwrap();
    let package: mlua::Table = lua.globals().get("package").unwrap();
    package.set("path", format!("{root}/?.lua")).unwrap();

    let source: String = lua.load("return require('ok')").eval().unwrap();
    assert_eq!(source, format!("@{root}/ok.lua"));

    let (missing_type, missing): (String, String) = lua
        .load("local ok, e = pcall(require, 'missing') return type(e), tostring(e)")
        .eval()
        .unwrap();
    assert_eq!(missing_type, "string");
    assert!(
        missing.contains(&format!("no file '{root}/missing.lua'")),
        "{missing}"
    );

    let (bad_type, bad): (String, String) = lua
        .load("local ok, e = pcall(require, 'bad') return type(e), tostring(e)")
        .eval()
        .unwrap();
    assert_eq!(bad_type, "string");
    assert!(
        bad.starts_with(&format!(
            "error loading module 'bad' from file '{root}/bad.lua':
	"
        )),
        "{bad}"
    );
    assert!(!bad.contains("syntax error:"), "{bad}");
}

/// キーの形は LuaJIT が実際にエラー文に出すチャンク名と一致する（59・60・61 バイトと
/// 日本語で割れる場合を、`@` 付きの名前で読み込んだチャンクのエラーで確かめる）。
#[test]
fn error_form_matches_luajit_error_prefix() {
    let lua = production_like_vm();
    let cases = [
        "a".repeat(59),
        "b".repeat(60),
        "c".repeat(61),
        format!("C:/ghost/{}/scripts/天気.lua", "d".repeat(40)),
        // 61 バイト。末尾 56 バイトは「気」の 3 バイト目から始まる（文字が割れる）。
        format!("天気{}", "e".repeat(55)),
    ];
    for name in cases {
        let message: mlua::LuaString = lua
            .load("local function f() error('x') end local ok, e = pcall(f) return e")
            .set_name(format!("@{name}"))
            .eval()
            .unwrap();
        let mut expected = error_form(&name);
        expected.extend_from_slice(b":1: x");
        assert_eq!(message.as_bytes().to_vec(), expected, "{name}");
    }
    assert_eq!(error_form(&"a".repeat(59)), "a".repeat(59).into_bytes());
    assert_eq!(
        error_form(&"c".repeat(61)),
        format!("...{}", "c".repeat(56)).into_bytes()
    );
}

/// 探索関数が読み込んだファイルを表に控える: 作者の `.lua` はゴーストから
/// 見たパス、元の分からないキャッシュと標準ランタイムは控えない。キーは
/// エラー文の位置の接頭辞と同じ形で、チャンク名は `@` ＋ 候補パスのまま。
#[test]
fn chunk_table_records_author_and_cache_but_not_runtime() {
    let dir = tempfile::tempdir().unwrap();
    // Linux の一時フォルダー（`/tmp/.tmpXXXXXX`）は短いので、縮めた形のキーを試せるよう
    // 長さを足す（どの OS でも作者の .lua のパスが 60 バイトを超える）。
    let ghost = dir.path().join("p".repeat(40)).join("ghost");
    let write = |rel: &str| {
        let path = ghost.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "error('boom')").unwrap();
    };
    write("scripts/天気.lua");
    write("profile/pasta/cache/lua/pasta/scene/天気.lua");
    write("profile/pasta/pasta_scripts/rt.lua");
    std::fs::write(
        ghost.join("scripts/src.lua"),
        "return debug.getinfo(1, 'S').source",
    )
    .unwrap();

    let lua = ghost_vm(&ghost);
    let root = ghost.to_string_lossy().replace('\\', "/");

    let source: String = lua.load("return require('src')").eval().unwrap();
    assert_eq!(source, format!("@{root}/scripts/src.lua"));

    let chunks = chunk_table(&lua);
    for (module, expected) in [
        (
            "天気",
            Some(Value::String(
                lua.create_string("scripts\\天気.lua").unwrap(),
            )),
        ),
        ("pasta.scene.天気", None),
        ("rt", None),
    ] {
        let err: mlua::LuaString = lua
            .load(format!("local ok, e = pcall(require, '{module}') return e"))
            .eval()
            .unwrap();
        let err = err.as_bytes().to_vec();
        let key = &err[..err.windows(4).position(|w| w == b":1: ").unwrap()];
        let got: Value = chunks.raw_get(lua.create_string(key).unwrap()).unwrap();
        match expected {
            Some(v) => assert_eq!(got, v, "{module}"),
            None => assert!(got.is_nil(), "{module}: {got:?}"),
        }
    }
    // 作者の .lua の値は、縮めた形のキーで引ける（上で足した長さで 60 バイトを超える）。
    let author_key = error_form(&format!("{root}/scripts/src.lua"));
    assert!(author_key.starts_with(b"..."), "一時フォルダーが短すぎる");
    let got: Value = chunks
        .raw_get(lua.create_string(&author_key).unwrap())
        .unwrap();
    assert_eq!(
        got,
        Value::String(lua.create_string("scripts\\src.lua").unwrap())
    );
}

/// 2 つのファイルが同じキーになったら、そのキーは見分けられない（`false`）。同じファイルを
/// 読み直しても重複にはならない。
#[test]
fn chunk_table_drops_duplicate_keys() {
    let dir = tempfile::tempdir().unwrap();
    let ghost = dir.path().join("ghost");
    let tail = "t".repeat(50);
    for rel in [
        format!("scripts/x/{tail}/m.lua"),
        format!("scripts/y/{tail}/m.lua"),
        "scripts/once.lua".to_string(),
    ] {
        let path = ghost.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "return 1").unwrap();
    }
    let lua = ghost_vm(&ghost);
    let root = ghost.to_string_lossy().replace('\\', "/");
    let chunks = chunk_table(&lua);

    lua.load(format!("require('x.{tail}.m')")).exec().unwrap();
    let key = error_form(&format!("{root}/scripts/x/{tail}{DIR_SEP}m.lua"));
    let key_y = error_form(&format!("{root}/scripts/y/{tail}{DIR_SEP}m.lua"));
    assert_eq!(key, key_y, "末尾 56 バイトがそろっていない");
    let first: Value = chunks.raw_get(lua.create_string(&key).unwrap()).unwrap();
    assert!(first.is_string(), "{first:?}");

    lua.load(format!("require('y.{tail}.m')")).exec().unwrap();
    let got: Value = chunks.raw_get(lua.create_string(&key).unwrap()).unwrap();
    assert_eq!(got, Value::Boolean(false));
    // もう一度最初のファイルを読んでも、見分けられないまま。
    lua.load(format!(
        "package.loaded['x.{tail}.m'] = nil require('x.{tail}.m')"
    ))
    .exec()
    .unwrap();
    let got: Value = chunks.raw_get(lua.create_string(&key).unwrap()).unwrap();
    assert_eq!(got, Value::Boolean(false));

    // 同じファイルの読み直しは重複ではない。
    lua.load("require('once') package.loaded.once = nil require('once')")
        .exec()
        .unwrap();
    let key = error_form(&format!("{root}/scripts/once.lua"));
    let got: Value = chunks.raw_get(lua.create_string(&key).unwrap()).unwrap();
    assert_eq!(
        got,
        Value::String(lua.create_string("scripts\\once.lua").unwrap())
    );
}

/// `.pasta` の候補にだけ `.pasta` のパスを返す。`dic/` の `.lua` の写し・
/// 作者の `.lua`・元の分からないキャッシュ・読み込んでいない候補には返さない。
#[test]
fn pasta_file_of_returns_only_pasta_sources() {
    let dir = tempfile::tempdir().unwrap();
    let ghost = dir.path().join("ghost");
    for rel in [
        "scripts/作者.lua",
        "profile/pasta/cache/lua/pasta/scene/天気.lua",
        "profile/pasta/cache/lua/pasta/scene/道具.lua",
        "profile/pasta/cache/lua/pasta/scene/未知.lua",
    ] {
        let path = ghost.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "return debug.getinfo(1, 'S').source").unwrap();
    }
    let sources = HashMap::from([
        (
            "pasta.scene.天気".to_string(),
            DicSource::Pasta("dic/天気.pasta".to_string()),
        ),
        (
            "pasta.scene.道具".to_string(),
            DicSource::Lua("dic/道具.lua".to_string()),
        ),
    ]);
    let lua = ghost_vm_with(&ghost, &sources);
    let candidate = |module: &str| -> String {
        let source: String = lua
            .load(format!("return require('{module}')"))
            .eval()
            .unwrap();
        source.strip_prefix('@').unwrap().to_string()
    };

    let pasta = candidate("pasta.scene.天気");
    assert_eq!(
        pasta_file_of(&lua, &pasta).as_deref(),
        Some("dic/天気.pasta")
    );
    for module in ["pasta.scene.道具", "作者", "pasta.scene.未知"] {
        let c = candidate(module);
        assert_eq!(pasta_file_of(&lua, &c), None, "{module}");
    }
    let root = ghost.to_string_lossy().replace('\\', "/");
    assert_eq!(pasta_file_of(&lua, &format!("{root}/dic/天気.pasta")), None);

    // `@pasta_chunks` の値: `.pasta` は表、`dic/` の `.lua` の写しは元のパス、
    // 表に無いキャッシュは控えない、`scripts/` の `.lua` は今のまま。区切りは `\`。
    let chunks = chunk_table(&lua);
    let value_of = |module: &str| -> String {
        let got: Value = chunks
            .raw_get(lua.create_string(error_form(&candidate(module))).unwrap())
            .unwrap();
        match got {
            Value::Table(t) => format!("pasta={}", t.get::<String>("pasta").unwrap()),
            Value::String(s) => s.to_str().unwrap().to_string(),
            Value::Nil => "nil".to_string(),
            other => format!("{other:?}"),
        }
    };
    assert_eq!(value_of("pasta.scene.天気"), "pasta=dic\\天気.pasta");
    assert_eq!(value_of("pasta.scene.道具"), "dic\\道具.lua");
    assert_eq!(value_of("pasta.scene.未知"), "nil");
    assert_eq!(value_of("作者"), "scripts\\作者.lua");
}

/// 表の無い VM では何も返さない。
#[test]
fn pasta_file_of_without_table_is_none() {
    assert_eq!(pasta_file_of(&production_like_vm(), "x.lua"), None);
}

/// 本番と同じ検索パス（`LoaderContext::generate_package_path` の形）と表を持つ VM。
fn ghost_vm(ghost: &std::path::Path) -> Lua {
    ghost_vm_with(ghost, &HashMap::new())
}

fn ghost_vm_with(ghost: &std::path::Path, sources: &HashMap<String, DicSource>) -> Lua {
    let lua = production_like_vm();
    install_module_searcher(&lua).unwrap();
    register_chunk_table(&lua, ghost, "profile/pasta/cache/lua", sources).unwrap();
    let root = ghost.to_string_lossy().replace('\\', "/");
    let path = [
        "scripts",
        "profile/pasta/pasta_scripts",
        "profile/pasta/cache/lua",
    ]
    .iter()
    .map(|p| format!("{root}/{p}/?.lua;{root}/{p}/?/init.lua"))
    .collect::<Vec<_>>()
    .join(";");
    let package: Table = lua.globals().get("package").unwrap();
    package.set("path", path).unwrap();
    lua
}

fn chunk_table(lua: &Lua) -> Table {
    let package: Table = lua.globals().get("package").unwrap();
    let loaded: Table = package.get("loaded").unwrap();
    loaded.get(CHUNK_TABLE_MODULE).unwrap()
}

/// 本番と同じ構築方法（`unsafe_new_with`）の VM。安全モードの `Lua::new` は
/// C searcher を落とすため、`package.loaders` のレイアウトが本番と一致しない。
fn production_like_vm() -> Lua {
    unsafe { Lua::unsafe_new_with(mlua::StdLib::ALL, mlua::LuaOptions::default()) }
}

fn loaders_of(lua: &mlua::Lua) -> Vec<mlua::Function> {
    let package: mlua::Table = lua.globals().get("package").unwrap();
    let loaders: mlua::Table = package.get("loaders").unwrap();
    (1..=loaders.raw_len())
        .map(|i| loaders.get(i).unwrap())
        .collect()
}
