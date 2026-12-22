//! 一致テスト: 検査の核の規則が同じ版の pasta.dll（pasta_lua）と同じであること。
//!
//! (a) モジュール名 (b) 辞書の選び出し (c) 読み込みの成否 (d) トランスパイルの成否 を照らす。
//! pasta_lua の規則が変わるとここが落ちる。

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use pasta_check::validate::{
    ACT_METHODS, ENGINE_SAVE_VARS, FileText, FindingKind, GLOBAL_NAMES, GhostInput, Report,
    SHIORI_ACT_METHODS, Severity, TomlSource, module_name_of, pasta_dll_folders, pasta_dll_paths,
    select_dictionary_files, validate_ghost,
};
use pasta_lua::loader::{CacheManager, LoaderError, PastaLoader, discover_files};
use tempfile::TempDir;

/// PASTA_DEBUG が環境にあるとデバッグの関門が開き、PASTA_LOG はログの絞りを変える。main の前（単一スレッド）で外す
#[ctor::ctor(unsafe)]
fn neutralize_debug_env() {
    unsafe {
        std::env::remove_var("PASTA_DEBUG");
        std::env::remove_var("PASTA_LOG");
    }
}

const TOML: &str = "[loader]\npasta_patterns = [\"dic/**/*.pasta\"]\n";
const TALK: &str = "＊挨拶\n  さくら：こんにちは。\n";

/// (ゴーストからの相対パス, 中身)。パスが `/` で終わるものは中身の無いフォルダ
type File<'a> = (&'a str, &'a [u8]);

/// 一時のゴースト（ghost/master に当たるフォルダ）を作る
fn ghost(files: &[File]) -> TempDir {
    let temp = TempDir::new().unwrap();
    for (path, body) in files {
        let full = temp.path().join(path);
        if path.ends_with('/') {
            fs::create_dir_all(full).unwrap();
            continue;
        }
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, body).unwrap();
    }
    temp
}

/// CLI の殻と同じ形の入力: 最上位の profile に入らず、相対パスを `/` でつなぐ。
/// 入ったフォルダの相対パスも集める
fn input_of(base: &Path) -> GhostInput {
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>, dirs: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            let rel = format!("{prefix}{name}");
            if entry.file_type().unwrap().is_dir() {
                if rel != "profile" {
                    walk(&entry.path(), &format!("{rel}/"), out, dirs);
                    dirs.push(rel);
                }
            } else {
                out.push(rel);
            }
        }
    }
    let mut entries = Vec::new();
    let mut dirs = Vec::new();
    walk(base, "", &mut entries, &mut dirs);
    let pasta_toml = match fs::read_to_string(base.join("pasta.toml")) {
        Ok(text) => TomlSource::Text { text },
        Err(_) => TomlSource::Missing,
    };
    GhostInput {
        pasta_toml,
        entries,
        dirs,
    }
}

fn check(base: &Path) -> Report {
    let input = input_of(base);
    let files: BTreeMap<_, _> = select_dictionary_files(&input)
        .into_iter()
        .map(|p| {
            let text = match String::from_utf8(fs::read(base.join(&p)).unwrap()) {
                Ok(text) => FileText::Text { text },
                Err(_) => FileText::NotUtf8,
            };
            (p, text)
        })
        .collect();
    validate_ghost(&input, &files)
}

// ---- (a) モジュール名 ----

#[test]
fn module_name_matches_cache_manager() {
    let base = std::env::temp_dir().join("ghost");
    let cache = CacheManager::new(base.clone(), "profile/pasta/cache/lua");
    for rel in [
        "dic/a.pasta",
        "dic/a-b.pasta",
        "dic/a.b.pasta",
        "dic/a_b.pasta",
        "dic/dialog/npc/shop-keeper.lua",
        "dic/x.y/z.pasta",
        "talk.pasta",
        "dic.pasta",
        "dicx/a.pasta",
        "Dic/a.pasta",
        "x/dic/a.pasta",
        "dic/日本語/会話.pasta",
        "dic/A-b.pasta",
        "dic/a_B.pasta",
    ] {
        assert_eq!(
            module_name_of(rel),
            cache.source_to_module_name(&base.join(rel)),
            "{rel}"
        );
    }
    // 大文字と小文字だけ違う 2 つは、畳んだ名前が両側で等しい
    let fold_check = |rel: &str| module_name_of(rel).to_lowercase();
    let fold_dll = |rel: &str| cache.source_to_module_name(&base.join(rel)).to_lowercase();
    assert_eq!(fold_check("dic/A-b.pasta"), fold_check("dic/a_B.pasta"));
    assert_eq!(fold_dll("dic/A-b.pasta"), fold_dll("dic/a_B.pasta"));
}

/// 衝突の読み込みエラー（LoaderError::ModuleNameCollision）と、検査の衝突のエラーが一致する
#[test]
fn module_collision_matches_loader() {
    let lua: &[u8] = b"return {}
";
    let cases: &[(&str, &[&str], bool)] = &[
        // (見本, dic の下のファイル, ローダーが衝突で止まるか)
        ("日本語の - と _", &["会話-朝.pasta", "会話_朝.pasta"], true),
        (".lua の - と .", &["x-y.lua", "x.y.lua"], true),
        ("大文字と小文字だけ違う", &["A-b.pasta", "a_b.pasta"], true),
        (
            ".pasta が隠す .lua どうしの衝突",
            &["q-r.pasta", "q-r.lua", "q.r.lua"],
            true,
        ),
        (
            "日本語の別の名前",
            &["会話-朝.pasta", "会話-夜.pasta"],
            false,
        ),
        (
            "サブフォルダと _",
            &["x/y.pasta", "x_y.pasta", "x/y/z.lua"],
            false,
        ),
        (
            "日本語のサブフォルダ",
            &["日本語/会話.pasta", "会話.pasta"],
            false,
        ),
        (
            ".pasta が .lua を隠すだけ",
            &["q-r.pasta", "Q_r.lua"],
            false,
        ),
    ];
    for (name, names, collides) in cases {
        let paths: Vec<String> = names.iter().map(|n| format!("dic/{n}")).collect();
        let mut files: Vec<File> = vec![("pasta.toml", TOML.as_bytes())];
        for p in &paths {
            let body = if p.ends_with(".lua") {
                lua
            } else {
                TALK.as_bytes()
            };
            files.push((p, body));
        }
        let temp = ghost(&files);
        let result = PastaLoader::load(temp.path());
        let load_collided = matches!(result, Err(LoaderError::ModuleNameCollision { .. }));
        assert_eq!(load_collided, *collides, "見本の前提が違う: {name}");
        if !collides {
            assert!(result.is_ok(), "{name}: {:?}", result.err());
        }

        let report = check(temp.path());
        let reported = report.findings.iter().any(|f| {
            f.severity == Severity::Error
                && matches!(
                    f.code,
                    FindingKind::ModulePastaCollision | FindingKind::ModuleLuaCollision
                )
        });
        assert_eq!(reported, load_collided, "{name}: {:?}", report.findings);
    }
}

// ---- (b) 辞書の選び出し ----

/// pasta.dll（discover_files）が見るパスを、ゴーストからの相対・`/` 区切り・昇順・重複なしで、
/// (ファイル, フォルダ) に分けて。ghost/master そのものは ""
fn dll_discover(base: &Path, patterns: &[String]) -> (Vec<String>, Vec<String>) {
    let (mut files, mut dirs) = (Vec::new(), Vec::new());
    for p in discover_files(base, patterns).unwrap() {
        // `dic/.` の `.` は Path::components に残らない（pasta.dll が読もうとするのも同じフォルダ）
        let rel = p
            .strip_prefix(base)
            .unwrap()
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        if p.is_dir() { &mut dirs } else { &mut files }.push(rel);
    }
    // pasta_lua はパターンごとに glob の順で連結する（並べ替え・重複除去をしない）ので集合で比べる
    for found in [&mut files, &mut dirs] {
        found.sort();
        found.dedup();
    }
    (files, dirs)
}

/// pasta.toml を書き換えながら、核と discover_files の選び出しを照らす
fn assert_discovery_parity(base: &Path, pattern_sets: &[&[&str]]) {
    for patterns in pattern_sets {
        let list = patterns
            .iter()
            .map(|p| format!("{p:?}"))
            .collect::<Vec<_>>()
            .join(", ");
        fs::write(
            base.join("pasta.toml"),
            format!("[loader]\npasta_patterns = [{list}]\n"),
        )
        .unwrap();
        let patterns: Vec<String> = patterns.iter().map(|p| p.to_string()).collect();
        // .lua のパターンは pasta_lua（process.rs）と同じく `.pasta` で終わるものから作る
        let lua_patterns: Vec<String> = patterns
            .iter()
            .filter_map(|p| p.strip_suffix(".pasta").map(|s| format!("{s}.lua")))
            .collect();

        let input = input_of(base);
        let (pasta, lua) = pasta_dll_paths(&input);
        let (dll_pasta, mut dll_dirs) = dll_discover(base, &patterns);
        let (dll_lua, lua_dirs) = dll_discover(base, &lua_patterns);
        assert_eq!(pasta, dll_pasta, ".pasta: {patterns:?}");
        assert_eq!(lua, dll_lua, ".lua: {patterns:?}");
        // フォルダは .pasta と .lua のパターンの和（pasta.dll はどちらで見つけても読もうとして失敗する）
        dll_dirs.extend(lua_dirs);
        dll_dirs.sort();
        dll_dirs.dedup();
        assert_eq!(
            pasta_dll_folders(&input),
            dll_dirs,
            "フォルダ: {patterns:?}"
        );
    }
}

#[test]
fn discovery_matches_discover_files() {
    let temp = ghost(&[
        ("dic/a.pasta", b""),
        ("dic/x/b.pasta", b""),
        ("dic/x/y/c.pasta", b""),
        ("dic/X.PASTA", b""),
        ("dic/d.lua", b""),
        ("dic/x/e.lua", b""),
        ("a.pasta", b""),
        ("dic.pasta", b""),
        ("other/o.pasta", b""),
        ("profile/p.pasta", b""),
        ("profile/q.lua", b""),
        ("notes.txt", b""),
        // 辞書のパターンに一致するフォルダ（中身の無いもの・入れ子・.lua）と、一致しないフォルダ
        ("dic/f.pasta/", b""),
        ("dic/f.lua/", b""),
        ("dic/n.pasta/m.pasta/", b""),
        ("dic/w.txt/", b""),
        ("profile/pf.pasta/", b""),
    ]);
    assert_discovery_parity(
        temp.path(),
        &[
            &["dic/**/*.pasta"],
            &["dic/*.pasta"],
            &["**/*.pasta", "dic/*.pasta"],
            &["d?c/*.pasta"],
            &["dic/**"],
            &["dic/"],
            &["dic/*"],
            &["dic/."],
            &["**"],
            &["*/*.pasta"],
            &[""],
            &["*.txt"],
            &["../*.pasta", "dic/*.pasta"],
            &[],
        ],
    );
}

/// `Dic/` のフォルダ: ワイルドカードの無い成分は Windows のファイルシステムで引かれ、パターンの綴りで見える。
/// 大文字・小文字を区別するファイルシステムでは pasta.dll も一致しないので Windows でだけ照らす
#[cfg(windows)]
#[test]
fn discovery_matches_discover_files_with_capitalized_dic_folder() {
    let temp = ghost(&[
        ("Dic/talk.pasta", b""),
        ("Dic/sub/a.lua", b""),
        ("DIC2/b.pasta", b""),
    ]);
    assert_discovery_parity(
        temp.path(),
        &[&["*/*.pasta"], &["dic/*.pasta"], &["dic/**/*.pasta"]],
    );
    // 最後の pasta.toml（dic/**/*.pasta）のまま、見えるパスがパターンの綴りであること
    let (pasta, lua) = pasta_dll_paths(&input_of(temp.path()));
    assert_eq!(pasta, vec!["dic/talk.pasta"]);
    assert_eq!(lua, vec!["dic/sub/a.lua"]);
}

// ---- (c) 読み込みの成否 ----

/// 読み込みを止める誤り。飛び先・シーン・モジュール名の重なりは読み込みを止めない（＆順番 の番号の重なりは止める）
fn stops_loading(kind: FindingKind) -> bool {
    use FindingKind::*;
    matches!(
        kind,
        ConfigMissing
            | ConfigSyntax
            | ConfigLoaderType
            | ConfigSceneAlias
            | ConfigSceneMatch
            | ConfigCueAlias
            | ConfigActorFont
            | ConfigLineEndWait
            | ConfigSaveDefault
            | ConfigPatternInvalid
            | InitFileName
            | FolderMatchesPattern
            | FileNotUtf8
            | FileUnreadable
            | Syntax
            | TranspileArgAssign
            | TranspilePropertyInExpr
            | TranspileContinuationWithoutActor
            | TranspileInvalidPriority
            | TranspileInvalidWeight
            | TranspileInvalidOrder
            | TranspileInvalidPlayMode
            | TranspileWeightWithOrder
            | SceneOrderDuplicate
    )
}

#[test]
fn load_failure_matches_errors() {
    let toml = TOML.as_bytes();
    let talk = TALK.as_bytes();
    let cases: &[(&str, &[File], bool)] = &[
        // (見本, ファイル, pasta.dll が読み込みに失敗するか)
        (
            "正しい",
            &[("pasta.toml", toml), ("dic/a.pasta", talk)],
            false,
        ),
        (
            "注意だけ（.lua が .pasta に隠れる・飛び先が無い）",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊挨拶\n  さくら：はい。\n  ＞無い場面\n".as_bytes(),
                ),
                ("dic/a.lua", b"return {}\n"),
            ],
            false,
        ),
        (
            // 誤りでも実行時は注意してシャッフルで選ぶ
            "Call の候補に ＆順番 の有る・無いが混ざる",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊会話\n  ＞挨拶\n＊挨拶　＆順番：１\n  さくら：あ。\n＊挨拶\n  さくら：い。\n"
                        .as_bytes(),
                ),
            ],
            false,
        ),
        (
            "別名の表",
            &[
                (
                    "pasta.toml",
                    "[scene.alias]\nOnTalk = [\"会話\", \"雑談\"]\n".as_bytes(),
                ),
                ("dic/a.pasta", "＊雑談\n  さくら：はい。\n".as_bytes()),
            ],
            false,
        ),
        (
            "[cue.alias] の正しい表",
            &[
                (
                    "pasta.toml",
                    "[cue.alias]\n\"着せ替え\" = [\"bind\"]\n\"拍手\" = { tag = [\"wait\"], remain = true }\n"
                        .as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            false,
        ),
        (
            "[cue.alias] の形の誤り",
            &[
                (
                    "pasta.toml",
                    "[cue.alias]\n\"着せ替え\" = \"bind\"\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "[cue.alias] の見出しの形の誤り",
            &[
                (
                    "pasta.toml",
                    "[cue.alias.\"着せ替え\"]\ntag = [\"bind\"]\nremain = 1\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "[cue.alias] の予約の名前",
            &[
                (
                    "pasta.toml",
                    "[cue.alias]\nselect = [\"bind\"]\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "[cue.alias] の書けない名前",
            &[
                (
                    "pasta.toml",
                    "[cue.alias]\n\"a b\" = [\"bind\"]\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "[cue.alias] の空の名前",
            &[
                ("pasta.toml", "[cue.alias]\n\"\" = [\"bind\"]\n".as_bytes()),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        ("pasta.toml が無い", &[("dic/a.pasta", talk)], true),
        (
            "TOML として読めない",
            &[("pasta.toml", b"a = = 1\n"), ("dic/a.pasta", talk)],
            true,
        ),
        (
            "[loader] の型",
            &[
                ("pasta.toml", b"[loader]\npasta_patterns = \"x\"\n"),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "[scene.alias] の型",
            &[
                (
                    "pasta.toml",
                    "[scene.alias]\nOnTalk = \"会話\"\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "[scene.alias] の重複",
            &[
                (
                    "pasta.toml",
                    "[scene.alias]\nOnTalk = [\"会話\"]\nOnBoot = [\"会話\"]\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "[scene.alias] の連鎖",
            &[
                (
                    "pasta.toml",
                    "[scene.alias]\nOnTalk = [\"会話\"]\n\"会話\" = [\"雑談\"]\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "init.pasta",
            &[
                ("pasta.toml", toml),
                ("dic/a.pasta", talk),
                ("dic/init.pasta", talk),
            ],
            true,
        ),
        (
            "init.lua",
            &[
                ("pasta.toml", toml),
                ("dic/a.pasta", talk),
                ("dic/init.lua", b"return {}\n"),
            ],
            true,
        ),
        (
            "構文エラー",
            &[
                ("pasta.toml", toml),
                ("dic/a.pasta", "＊\n  ＞＞＞\n".as_bytes()),
            ],
            true,
        ),
        (
            "UTF-8 で読めない",
            &[("pasta.toml", toml), ("dic/a.pasta", b"\x82\xa0\xff\n")],
            true,
        ),
        (
            "中身の無い dic/x.pasta/",
            &[
                ("pasta.toml", toml),
                ("dic/a.pasta", talk),
                ("dic/x.pasta/", b""),
            ],
            true,
        ),
        (
            "中身の無い dic/x.lua/",
            &[
                ("pasta.toml", toml),
                ("dic/a.pasta", talk),
                ("dic/x.lua/", b""),
            ],
            true,
        ),
        (
            "パターンに一致しない dic/sub/",
            &[
                ("pasta.toml", toml),
                ("dic/a.pasta", talk),
                ("dic/sub/", b""),
            ],
            false,
        ),
        // アクターの装い
        (
            "正しい装い",
            &[
                (
                    "pasta.toml",
                    "[actor.\"おじさん\"]\nfont = { color = \"90,110,140\", bold = true, height = -2 }\n"
                        .as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            false,
        ),
        (
            "属性の無い装い",
            &[
                ("pasta.toml", "[actor.\"おじさん\"]\nfont = {}\n".as_bytes()),
                ("dic/a.pasta", talk),
            ],
            false,
        ),
        (
            "装いの知らない属性",
            &[
                (
                    "pasta.toml",
                    "[actor.\"おじさん\"]\nfont = { Color = \"red\" }\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "装いの値が浮動小数点数",
            &[
                (
                    "pasta.toml",
                    "[actor.\"おじさん\"]\nfont = { height = 1.5 }\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "装いの値が表",
            &[
                (
                    "pasta.toml",
                    "[actor.\"おじさん\"]\nfont = { color = { r = 1 } }\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "装いの値が空の文字列",
            &[
                (
                    "pasta.toml",
                    "[actor.\"おじさん\"]\nfont = { name = \"\" }\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "装いの値に ]",
            &[
                (
                    "pasta.toml",
                    "[actor.\"おじさん\"]\nfont = { name = \"a]b\" }\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "装いの値に \\",
            &[
                (
                    "pasta.toml",
                    r#"[actor."おじさん"]
font = { name = "a\\b" }
"#
                    .as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "装いが表でない",
            &[
                (
                    "pasta.toml",
                    "[actor.\"おじさん\"]\nfont = \"red\"\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        // 行末のキー
        (
            "正しい行末のキー",
            &[
                (
                    "pasta.toml",
                    "[talk]
script_wait_period_eol = 1200
[actor.\"妹\"]
script_wait_normal_eol = 800
"
                        .as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            false,
        ),
        (
            "[talk] の行末のキーが浮動小数点数",
            &[
                (
                    "pasta.toml",
                    "[talk]
script_wait_strong_eol = 1.5
".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "アクターの行末のキーが文字列",
            &[
                (
                    "pasta.toml",
                    "[actor.\"妹\"]
script_wait_normal_eol = \"1200\"
".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        // [save.default]
        (
            "正しい [save.default]",
            &[
                (
                    "pasta.toml",
                    "[save.default]\n\"好感度\" = 0\n\"呼び名\" = \"あなた\"\n\"機嫌\" = 1.5\n"
                        .as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            false,
        ),
        (
            "[save] に他のキーだけ",
            &[
                ("pasta.toml", "[save]\nother = 1\n".as_bytes()),
                ("dic/a.pasta", talk),
            ],
            false,
        ),
        (
            "[save.default] の値の型",
            &[
                ("pasta.toml", "[save.default]\n\"好感度\" = true\n".as_bytes()),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "[save.default] が表でない",
            &[
                ("pasta.toml", "[save]\ndefault = 3\n".as_bytes()),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "[save.default] の既読スキップモード",
            &[
                (
                    "pasta.toml",
                    "[save.default]\n\"既読スキップモード\" = \"入\"\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "[save.default] の予約の名前 pasta_slots",
            &[
                ("pasta.toml", "[save.default]\npasta_slots = 1\n".as_bytes()),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "[save.default] の予約の名前 デバッグ",
            &[
                (
                    "pasta.toml",
                    "[save.default]\n\"デバッグ\" = 1\n".as_bytes(),
                ),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "[save.default] の予約の名前 debug",
            &[
                ("pasta.toml", "[save.default]\ndebug = 1\n".as_bytes()),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "[save.default] の pasta が値を入れる音量",
            &[
                ("pasta.toml", "[save.default]\npasta_volume_music = 50\n".as_bytes()),
                ("dic/a.pasta", talk),
            ],
            false,
        ),
        (
            "[save.default] の書けない名前",
            &[
                ("pasta.toml", "[save.default]\nend = 1\n".as_bytes()),
                ("dic/a.pasta", talk),
            ],
            true,
        ),
        (
            "トランスパイルで失敗する",
            &[
                ("pasta.toml", toml),
                ("dic/a.pasta", "＊場面\n  ：続き\n".as_bytes()),
            ],
            true,
        ),
        (
            "＆優先 の値が整数でない",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊場面　＆優先：高い\n  さくら：はい。\n".as_bytes(),
                ),
            ],
            true,
        ),
        // 読み込みを止める 4 種
        (
            "＆重み の値が 1 以上の整数でない",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊場面　＆重み：多め\n  さくら：はい。\n".as_bytes(),
                ),
            ],
            true,
        ),
        (
            "＆順番 の値が整数でない",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊場面　＆順番：1.5\n  さくら：はい。\n".as_bytes(),
                ),
            ],
            true,
        ),
        (
            "＆再生モード の値が 3 つ以外",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊場面　＆再生モード：劇\n  さくら：はい。\n".as_bytes(),
                ),
            ],
            true,
        ),
        (
            "ファイル属性の ＆再生モード の値が 3 つ以外",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＆再生モード：劇\n＊場面\n  さくら：はい。\n".as_bytes(),
                ),
            ],
            true,
        ),
        (
            "正しい ＆再生モード",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊場面　＆再生モード：演劇\n  さくら：はい。\n".as_bytes(),
                ),
            ],
            false,
        ),
        (
            "＆重み と ＆順番 の両方書き",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊場面　＆重み：２　＆順番：１\n  さくら：はい。\n".as_bytes(),
                ),
            ],
            true,
        ),
        (
            "受け継いだ ＆重み と シーンの ＆順番",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＆重み：２\n＊場面　＆順番：１\n  さくら：はい。\n".as_bytes(),
                ),
            ],
            true,
        ),
        (
            "同じ名前の ＆順番 の重なり",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊挨拶　＆順番：１\n  さくら：あ。\n＊挨拶　＆順番：１\n  さくら：い。\n"
                        .as_bytes(),
                ),
            ],
            true,
        ),
        (
            "別のファイルで同じ名前の ＆順番 の重なり",
            &[
                ("pasta.toml", toml),
                ("dic/a.pasta", "＊挨拶　＆順番：１\n  さくら：あ。\n".as_bytes()),
                ("dic/b.pasta", "＊挨拶　＆順番：１\n  さくら：い。\n".as_bytes()),
            ],
            true,
        ),
        (
            // 既定の別名（会話 → OnTalk）を畳んだ後の同じ名前
            "別名を畳んだ後の同じ名前の ＆順番 の重なり",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊OnTalk　＆順番：１\n  さくら：あ。\n＊会話　＆順番：１\n  さくら：い。\n"
                        .as_bytes(),
                ),
            ],
            true,
        ),
        (
            "ファイル属性の ＆順番 を受け継いだ重なり",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＆順番：１\n＊挨拶\n  さくら：あ。\n＊挨拶\n  さくら：い。\n".as_bytes(),
                ),
            ],
            true,
        ),
        (
            "正しい ＆重み・＆順番 と単語の重み",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＠挨拶：こんにちは＠３、やあ\n＊場面　＆重み：２\n  さくら：はい。\n＊場面\n  さくら：うん。\n＊挨拶　＆順番：１\n  さくら：あ。\n＊挨拶　＆順番：２\n  さくら：い。\n"
                        .as_bytes(),
                ),
            ],
            false,
        ),
        // 単語の重みの構文エラー
        (
            "単語の重みが ＠０",
            &[
                ("pasta.toml", toml),
                ("dic/a.pasta", "＠挨拶：a＠０\n".as_bytes()),
            ],
            true,
        ),
        (
            "単語の値が重みだけ",
            &[
                ("pasta.toml", toml),
                ("dic/a.pasta", "＠挨拶：＠２\n".as_bytes()),
            ],
            true,
        ),
        (
            "単語の重みが大きすぎる",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＠挨拶：a＠99999999999999999999999\n".as_bytes(),
                ),
            ],
            true,
        ),
        (
            "シーンの中の単語の重みが ＠０",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊場面\n  ＠挨拶：a＠０\n  さくら：はい。\n".as_bytes(),
                ),
            ],
            true,
        ),
        // 選択肢の行と ！select
        (
            "選択肢の行の正しい条件と ！select の飛び先",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊場面\n  ＠？帰る　＆＄フラグ\n  ！select（１０００、帰る）\n  ・帰る\n    さくら：はい。\n"
                        .as_bytes(),
                ),
            ],
            false,
        ),
        (
            "選択肢の行の宣言",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊場面\n  ＠？帰る　＆優先：1\n  ・帰る\n    さくら：はい。\n".as_bytes(),
                ),
            ],
            true,
        ),
        (
            "選択肢の行の条件の書き間違い",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊場面\n  ＠？帰る　＆＄x≧＄y\n  ・帰る\n    さくら：はい。\n".as_bytes(),
                ),
            ],
            true,
        ),
        (
            "！select の 2 つ目が数",
            &[
                ("pasta.toml", toml),
                (
                    "dic/a.pasta",
                    "＊場面\n  ＠？帰る\n  ！select（１０００、３）\n  ・帰る\n    さくら：はい。\n"
                        .as_bytes(),
                ),
            ],
            true,
        ),
    ];
    for (name, files, dll_fails) in cases {
        let temp = ghost(files);
        let loaded = PastaLoader::load(temp.path());
        let load_failed = loaded.is_err();
        assert_eq!(load_failed, *dll_fails, "見本の前提が違う: {name}");

        let report = check(temp.path());
        if let Err(e) = &loaded {
            for f in report
                .findings
                .iter()
                .filter(|f| f.code == FindingKind::ConfigCueAlias)
            {
                let dll = e.to_string();
                assert!(dll.contains(&f.message), "{name}: {dll} / {}", f.message);
            }
        }
        let stopping: Vec<_> = report
            .findings
            .iter()
            .filter(|f| f.severity == Severity::Error && stops_loading(f.code))
            .collect();
        assert_eq!(!stopping.is_empty(), load_failed, "{name}: {stopping:?}");
    }
}

/// 順番の混ざりは誤りとして出すが、その誤りだけの辞書を pasta.dll は読み込める
#[test]
fn call_order_mixed_only_dictionary_loads() {
    let temp = ghost(&[
        ("pasta.toml", TOML.as_bytes()),
        (
            "dic/a.pasta",
            "＊会話\n  ＞挨拶\n＊挨拶　＆順番：１\n  さくら：あ。\n＊挨拶\n  さくら：い。\n"
                .as_bytes(),
        ),
    ]);
    assert!(PastaLoader::load(temp.path()).is_ok());
    let errors: Vec<_> = check(temp.path())
        .findings
        .into_iter()
        .filter(|f| f.severity == Severity::Error)
        .map(|f| f.code)
        .collect();
    assert_eq!(errors, vec![FindingKind::CallOrderMixed]);
}

// ---- (d) トランスパイルの成否 ----

#[test]
fn transpile_failure_matches_transpile_errors() {
    for body in [
        // 3 つの書き方
        "  ＄x＝＄％p＋1",
        "  ＞場面（＄％p）",
        "  ＞＄％p",
        "  さくら：＠f（＄％p）",
        "  ＄％a＝＄％b",
        "  ・次\n  ＄x＝1\n  ：続き",
        // 許される形
        "  ＄x＝＄％p",
        "  ＄＊g＝＄％p",
        "  さくら：値は＄％pです",
        "  ＄％a＝＄x＋1",
        "  ＄x＝1\n  ：続き",
        "  ＞場面",
    ] {
        let text = format!("＊場面\n  さくら：はい。\n{body}\n");
        let ast = pasta_dsl::parse_str(&text, "dic/a.pasta").expect("構文としては読める");
        let lua_failed = pasta_lua::LuaTranspiler::default()
            .transpile(&ast, &mut Vec::new())
            .is_err();

        let temp = ghost(&[
            ("pasta.toml", TOML.as_bytes()),
            ("dic/a.pasta", text.as_bytes()),
        ]);
        let found = check(temp.path()).findings.into_iter().any(|f| {
            matches!(
                f.code,
                FindingKind::TranspileArgAssign
                    | FindingKind::TranspilePropertyInExpr
                    | FindingKind::TranspileContinuationWithoutActor
            )
        });
        assert_eq!(found, lua_failed, "{body}");
    }
}

// ---- (e) 組み込みの名前の一覧 ----

/// 読み込んだランタイムで、表の値が関数であるキーを昇順で（`__index` は除く）
fn function_keys(lua: &pasta_lua::mlua::Lua, table_expr: &str) -> Vec<String> {
    let mut keys: Vec<String> = lua
        .load(format!(
            "local t = {table_expr}\n\
             local out = {{}}\n\
             for k, v in pairs(t) do\n\
               if type(v) == 'function' and k ~= '__index' then out[#out + 1] = k end\n\
             end\n\
             return out"
        ))
        .eval()
        .unwrap();
    keys.sort();
    keys
}

fn sorted(names: &[&str]) -> Vec<String> {
    let mut names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    names.sort();
    names
}

#[test]
fn builtin_names_match_runtime() {
    let temp = ghost(&[
        ("pasta.toml", TOML.as_bytes()),
        ("dic/a.pasta", TALK.as_bytes()),
    ]);
    let runtime = PastaLoader::load(temp.path()).unwrap();
    let lua = runtime.lua();
    assert_eq!(
        function_keys(lua, "require 'pasta.global'"),
        sorted(&GLOBAL_NAMES),
        "GLOBAL"
    );
    assert_eq!(
        function_keys(lua, "require('pasta.act').IMPL"),
        sorted(&ACT_METHODS),
        "ACT_IMPL"
    );
    assert_eq!(
        function_keys(lua, "require('pasta.shiori.act').IMPL"),
        sorted(&SHIORI_ACT_METHODS),
        "SHIORI_ACT_IMPL"
    );
}

#[test]
fn engine_save_vars_have_values_after_load() {
    let temp = ghost(&[
        ("pasta.toml", TOML.as_bytes()),
        ("dic/a.pasta", TALK.as_bytes()),
    ]);
    let runtime = PastaLoader::load(temp.path()).unwrap();
    for name in ENGINE_SAVE_VARS {
        let has: bool = runtime
            .lua()
            .load(format!("return require('pasta.save')['{name}'] ~= nil"))
            .eval()
            .unwrap();
        assert!(has, "読み込みの後に ＄＊{name} の値が無い");
    }
}

#[test]
fn save_default_key_has_value_after_load_and_is_not_warned() {
    let toml = format!("{TOML}[save.default]\n\"好感度\" = 3\n");
    let dic = "＊雑談＆＄＊好感度≧１０\n  さくら：はい。\n";
    let temp = ghost(&[
        ("pasta.toml", toml.as_bytes()),
        ("dic/a.pasta", dic.as_bytes()),
    ]);
    let runtime = PastaLoader::load(temp.path()).unwrap();
    let value: i64 = runtime
        .lua()
        .load("return require('pasta.save')['好感度']")
        .eval()
        .unwrap();
    assert_eq!(value, 3);
    assert!(
        !check(temp.path())
            .findings
            .iter()
            .any(|f| f.code == FindingKind::CondVarUnassigned),
        "既定値のある変数に注意が出た"
    );
}

// ---- (f) 静的な Call の検索 ----

#[test]
fn static_call_lookup_matches_runtime() {
    // (書いたグローバルシーン, Call のキー, 実行時に見つかるか)。1 行 1 Call で、行番号から核の判定を引く
    let calls = [
        ("挨拶", "ローカル", true),             // L2 ローカル
        ("挨拶", "ロー", true),                 // L2 ローカルの前方一致
        ("挨拶", "会話", true), // L5 別名を置き換えたグローバル（既定 OnTalk = ["会話"]）
        ("挨拶", "OnTa", true), // L5 グローバルの前方一致
        ("挨拶", "チェイントーク", true), // L4 GLOBAL
        ("挨拶", "ゴースト終了", true), // L4 GLOBAL（shiori/entry.lua）
        ("挨拶", "自動トーク停止", true), // L4 GLOBAL（shiori/entry.lua）
        ("挨拶", "自動トーク", false), // 組み込みに前方一致は無い
        ("挨拶", "call_key", true), // L3 ACT_IMPL
        ("挨拶", "transfer_date_to_var", true), // L3 SHIORI_ACT_IMPL
        ("挨拶", "無い場面", false), // 無い
        ("挨拶", "内", false),  // 別のグローバルシーンの配下のローカルは届かない
        ("挨拶", "ｙｉｅｌｄ", false), // 組み込みは完全一致だけ
        ("OnTalk", "内", true), // L2 ローカル
        ("OnTalk", "挨", true), // L5 グローバルの前方一致
    ];
    let mut text = String::from("＊挨拶\n  さくら：はい。\n");
    let mut lines = Vec::new();
    let mut current = "挨拶";
    for (global, key, _) in calls {
        if global != current {
            text.push_str("  ・ローカル\n    さくら：ローカル。\n＊OnTalk\n  さくら：雑談。\n");
            current = global;
        }
        text.push_str(&format!("  ＞{key}\n"));
        lines.push(text.lines().count() as u32);
    }
    text.push_str("  ・内\n    さくら：内。\n");

    let temp = ghost(&[
        ("pasta.toml", TOML.as_bytes()),
        ("dic/a.pasta", text.as_bytes()),
    ]);
    let report = check(temp.path());
    let runtime = PastaLoader::load(temp.path()).unwrap();
    let lua = runtime.lua();
    // 実行時の Call と同じ: そのグローバルシーンの表を current_scene にした SHIORI 用の act の find_act_handler
    let find = lua
        .load(
            "local global, key = ...\n\
             local SEARCH = require '@pasta_search'\n\
             local registered = SEARCH:search_scene(global, nil)\n\
             local act = require('pasta.shiori.act').new({})\n\
             act.current_scene = require('pasta.scene').get_global_table(registered)\n\
             assert(act.current_scene, global)\n\
             return act:find_act_handler('scene', key) ~= nil",
        )
        .into_function()
        .unwrap();

    for ((global, key, expected), line) in calls.into_iter().zip(lines) {
        let found_at_runtime: bool = find.call((global, key)).unwrap();
        assert_eq!(
            found_at_runtime, expected,
            "見本の前提が違う: {global} ＞{key}"
        );
        let missing = report
            .findings
            .iter()
            .any(|f| f.code == FindingKind::CallTargetMissing && f.line == Some(line));
        assert_eq!(!missing, found_at_runtime, "{global} ＞{key}（{line} 行）");
    }
}

// ---- (f2) 意味を知るト書きの字面の引数 ----

/// 同じ行を検査（`cue-bad-args`）と実行時の `act:cue`（`BAD_CUE_ARGS`）に通し、誤りの有無を比べる
#[test]
fn cue_literal_args_match_runtime() {
    use pasta_dsl::parser::{CueArgToken, FileItem, LocalSceneItem};
    use pasta_lua::mlua::Value;

    let cues = [
        "！曲",
        "！曲（a.ogg）",
        "！曲（a.ogg、b.ogg）",
        "！曲＠さくら（a.ogg）",
        "！環境音（a.ogg、b.ogg、c.ogg）",
        "！効果音",
        "！効果音（a.wav）",
        "！音量",
        "！音量（曲、50）",
        "！音量（声、「100」）",
        "！音量（曲、101）",
        "！音量（効果音、-1）",
        "！音量（全部、50）",
        "！音量（曲）",
        "！待つ（1500）",
        "！待つ（0）",
        "！待つ（-1）",
        "！待つ（長く）",
        "！待つ（1、2）",
        "！クリック待ち（3000）",
        "！クリック待ち",
        "！位置＠さくら",
        "！位置＠さくら（10、20）",
        "！位置＠さくら（10）",
        "！位置（10、20）",
        "！位置＠さくら（「-5」、「1e2」）",
        "！重ね順＠さくら（3）",
        "！重ね順＠さくら（1、2）",
        "！大きさ＠さくら（150）",
        "！大きさ＠さくら（-0.5）",
        "！透明度＠さくら（100）",
        "！透明度＠さくら（「100.0」）",
        "！透明度＠さくら（101）",
        "！透明度＠さくら（濃い）",
        "！舞台",
        "！舞台（開く）",
        "！舞台（閉じる）",
        "！舞台（半分）",
        "！舞台（開く、閉じる）",
        "！転換（500）",
        "！転換（500、待つ）",
        "！転換（500、急ぐ）",
        "！転換（待つ）",
        // 数として読める文字列の境目
        "！待つ（「inf」）",
        "！待つ（「nan」）",
        "！待つ（「-inf」）",
        "！待つ（「Infinity」）",
        "！透明度＠さくら（「nan」）",
        "！位置＠さくら（「nan」、「1e400」）",
        "！待つ（「0b101」）",
        "！待つ（「0b102」）",
        "！待つ（「0xA.8P0」）",
        "！待つ（「0x1p2.5」）",
        "！待つ（「0o7」）",
        "！待つ（「nan(1)」）",
        "！待つ（「１０」）",
        "！待つ（「0x10」）",
        "！待つ（「0X1f」）",
        "！待つ（「0x」）",
        "！待つ（「0x1p4」）",
        "！待つ（「0x10000000000000000」）",
        "！待つ（「1e2」）",
        "！待つ（「1e」）",
        "！待つ（「.5」）",
        "！待つ（「5.」）",
        "！待つ（「 5 」）",
        "！待つ（「+5」）",
        "！待つ（「5abc」）",
        "！待つ（「」）",
    ];
    let mut text = String::from("＊場面\n  さくら：はい。\n");
    for cue in cues {
        text.push_str(&format!("  {cue}\n"));
    }
    let temp = ghost(&[
        ("pasta.toml", TOML.as_bytes()),
        ("dic/a.pasta", text.as_bytes()),
    ]);
    let report = check(temp.path());
    let runtime = PastaLoader::load(temp.path()).unwrap();
    let lua = runtime.lua();
    let push = lua
        .load(
            "local name, target, argv = ...\n\
             local FAILURE = require 'pasta.failure'\n\
             local saved, bad = FAILURE.report, false\n\
             FAILURE.report = function(act, record)\n\
               bad = bad or record.label == FAILURE.LABEL.BAD_CUE_ARGS\n\
               return saved(act, record)\n\
             end\n\
             local ok, err = pcall(require('pasta.cue').push, require('pasta.act').new({}), name, target, argv)\n\
             FAILURE.report = saved\n\
             assert(ok, err)\n\
             return bad",
        )
        .into_function()
        .unwrap();

    let ast = pasta_dsl::parse_str(&text, "dic/a.pasta").unwrap();
    let nodes: Vec<_> = ast
        .items
        .iter()
        .filter_map(|item| match item {
            FileItem::GlobalSceneScope(scene) => Some(scene),
            _ => None,
        })
        .flat_map(|scene| &scene.local_scenes)
        .flat_map(|local| &local.items)
        .filter_map(|item| match item {
            LocalSceneItem::CueCommand(cmd) => Some(cmd),
            _ => None,
        })
        .collect();
    assert_eq!(nodes.len(), cues.len());

    for (cue, cmd) in cues.into_iter().zip(nodes) {
        let target = cmd.scope.as_ref().map(|s| s.name.clone());
        let argv = lua.create_table().unwrap();
        argv.set("n", cmd.args.len()).unwrap();
        for (i, arg) in cmd.args.iter().enumerate() {
            let value = match arg {
                CueArgToken::Ident(s) | CueArgToken::StringLiteral(s) => {
                    Value::String(lua.create_string(s).unwrap())
                }
                CueArgToken::Integer(n) => Value::Number(*n as f64),
                CueArgToken::Float(f) => Value::Number(*f),
                other => panic!("字面でない引数: {other:?}"),
            };
            argv.set(i + 1, value).unwrap();
        }
        let failed: bool = push.call((cmd.command.as_str(), target, argv)).unwrap();
        let line = cmd.span.start_line as u32;
        let found = report
            .findings
            .iter()
            .any(|f| f.code == FindingKind::CueBadArgs && f.line == Some(line));
        assert_eq!(found, failed, "{cue}（{line} 行）");
    }
}

// ---- (f3) リンク・選択肢・時間切れの飛び先 ----

#[test]
fn link_choice_and_timeout_targets_match_runtime() {
    assert_targets_match_runtime(
        TOML,
        &[
            ("挨拶", "ローカル", true),
            ("挨拶", "ロー", true),       // ローカルの前方一致
            ("挨拶", "会話", true),       // 別名を置き換えたグローバル（既定 OnTalk = ["会話"]）
            ("挨拶", "挨", true),         // グローバルの前方一致
            ("挨拶", "OnTa", true),       // On で始まる名前は時間切れだけ探す
            ("挨拶", "OnNothing", false), // 同上
            ("挨拶", "無い場面", false),
            ("挨拶", "内", false), // 別のグローバルシーンの配下のローカルは届かない
            ("OnTalk", "内", true),
            ("OnTalk", "挨", true),
        ],
    );
}

#[test]
fn exact_match_targets_match_runtime() {
    let toml = format!("{TOML}[scene]\nmatch = \"exact\"\n[scene.alias]\nOnTalk = [\"雑談\"]\n");
    assert_targets_match_runtime(
        &toml,
        &[
            ("挨拶", "ローカル", true),
            ("挨拶", "ロー", false),
            ("挨拶", "挨拶", true),
            ("挨拶", "挨", false),
            ("挨拶", "雑談", true),  // 書いた別名
            ("挨拶", "会話", false), // 既定の別名は置き換わって無い
            ("挨拶", "OnTa", false),
            ("OnTalk", "内", true),
        ],
    );
}

/// `targets` は (書いたグローバルシーン, 名前, 実行時に見つかるか)。1 つの名前にリンク・`＠？`・`！select` の 3 行
fn assert_targets_match_runtime(toml: &str, targets: &[(&str, &str, bool)]) {
    let mut text = String::from("＊挨拶\n  さくら：はい。\n");
    let mut lines = Vec::new();
    let mut current = "挨拶";
    for &(global, name, _) in targets {
        if global != current {
            text.push_str("  ・ローカル\n    さくら：ローカル。\n＊OnTalk\n  さくら：雑談。\n");
            current = global;
        }
        text.push_str(&format!("  さくら：＠？{name}\n"));
        text.push_str(&format!("  ＠？{name}\n  ！select（１０００、{name}）\n"));
        let select_line = text.lines().count() as u32;
        lines.push((select_line - 2, select_line - 1, select_line));
    }
    text.push_str("  ・内\n    さくら：内。\n");

    let temp = ghost(&[
        ("pasta.toml", toml.as_bytes()),
        ("dic/a.pasta", text.as_bytes()),
    ]);
    let report = check(temp.path());
    let runtime = PastaLoader::load(temp.path()).unwrap();
    let route = runtime
        .lua()
        .load(
            "local global, name, event = ...\n\
             local registered = require('@pasta_search'):search_scene(global, nil)\n\
             assert(require('pasta.scene').get_global_table(registered), global)\n\
             local act = require('pasta.shiori.act').new({})\n\
             return require('pasta.choice_route').route(act, name, registered, event) ~= nil",
        )
        .into_function()
        .unwrap();
    let reported = |kind: FindingKind, line: u32| {
        report
            .findings
            .iter()
            .any(|f| f.code == kind && f.line == Some(line))
    };

    for (&(global, name, expected), (link_line, choice_line, select_line)) in
        targets.iter().zip(lines)
    {
        let found_at_runtime: bool = route.call((global, name, "OnChoiceSelectEx")).unwrap();
        assert_eq!(
            found_at_runtime, expected,
            "見本の前提が違う: {global} {name}"
        );
        assert_eq!(
            !reported(FindingKind::ChoiceTimeoutTargetMissing, select_line),
            found_at_runtime,
            "{global} ！select（１０００、{name}）（{select_line} 行）"
        );
        let link_found: bool = route.call((global, name, "OnAnchorSelectEx")).unwrap();
        assert_eq!(link_found, expected, "リンクの飛び先: {global} {name}");
        for (kind, line, found) in [
            (FindingKind::LinkTargetMissing, link_line, link_found),
            (
                FindingKind::ChoiceTargetMissing,
                choice_line,
                found_at_runtime,
            ),
        ] {
            let missing = reported(kind, line);
            if name.starts_with("On") {
                assert!(!missing, "{global} ＠？{name}（{line} 行）");
            } else {
                assert_eq!(!missing, found, "{global} ＠？{name}（{line} 行）");
            }
        }
    }
}

// ---- (g) 行事の表（calendar.csv） ----

/// 殻（collect）と同じ入力で検査し、行事の表の誤りの有無と行番号（昇順）を返す
fn calendar_errors(base: &Path) -> (bool, Vec<u32>) {
    let (input, files) = pasta_check::ghost_files::collect(base).unwrap();
    let report = validate_ghost(&input, &files);
    let errors: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.code == FindingKind::CalendarInvalid && f.severity == Severity::Error)
        .collect();
    let mut lines: Vec<u32> = errors.iter().filter_map(|f| f.line).collect();
    lines.sort();
    (!errors.is_empty(), lines)
}

/// pasta.dll の行事の表の読み込み失敗と、検査の CalendarInvalid の誤りが（有無も行番号の集合も）一致する
#[test]
fn calendar_load_failure_matches_errors() {
    let toml = TOML.as_bytes();
    let talk = TALK.as_bytes();
    let with = |name: &'static str, body: &'static [u8]| -> Vec<File<'static>> {
        vec![
            ("pasta.toml", TOML.as_bytes()),
            ("dic/a.pasta", TALK.as_bytes()),
            (name, body),
        ]
    };
    let cases: Vec<(&str, Vec<File>, bool)> = vec![
        (
            "表が無い",
            vec![("pasta.toml", toml), ("dic/a.pasta", talk)],
            false,
        ),
        (
            "正しい表",
            with(
                "calendar.csv",
                "# c\n0101,元日\n0301-0305,春\n20270101,特別\n".as_bytes(),
            ),
            false,
        ),
        (
            "Calendar.CSV の誤り",
            with("Calendar.CSV", b"0101,a\n0230,b\n"),
            true,
        ),
        (
            "Calendar.CSV（正しい）",
            with("Calendar.CSV", b"0101,a\n"),
            false,
        ),
        ("引用符", with("calendar.csv", b"# c\n0101,\"a\"\n"), true),
        ("欄の数", with("calendar.csv", b"# c\n0101\n"), true),
        ("日付の形", with("calendar.csv", b"# c\n13xx,a\n"), true),
        ("存在しない日", with("calendar.csv", b"# c\n0230,a\n"), true),
        ("空の名前", with("calendar.csv", b"# c\n0101,\n"), true),
        (
            "複数行の誤り",
            with("calendar.csv", b"0101,a\n0230,b\n\n0101\n\"x\",y\n"),
            true,
        ),
        (
            "UTF-8 で読めない",
            with("calendar.csv", b"0101,\x8c\xb3\n"),
            true,
        ),
        (
            "calendar.csv という名前のフォルダ",
            with("calendar.csv/", b""),
            true,
        ),
        (
            "直下でも名前も当たらない表は読まれない",
            vec![
                ("pasta.toml", toml),
                ("dic/a.pasta", talk),
                ("dic/calendar.csv", b"bad\n"),
                ("calendar.csv.bak", b"bad\n"),
            ],
            false,
        ),
    ];
    for (name, files, dll_fails) in &cases {
        let temp = ghost(files);
        let result = PastaLoader::load(temp.path());
        assert_eq!(result.is_err(), *dll_fails, "見本の前提が違う: {name}");
        let (any, lines) = calendar_errors(temp.path());
        assert_eq!(any, *dll_fails, "{name}");
        // 行の無い誤り（読めない・重複）は両側で空
        let runtime_lines = match result {
            Err(LoaderError::Calendar { errors, .. }) => {
                let mut v: Vec<u32> = errors.iter().map(|e| e.line as u32).collect();
                v.sort();
                v
            }
            _ => vec![],
        };
        assert_eq!(lines, runtime_lines, "{name}");
    }
}

/// 大文字・小文字だけ違う 2 つ（区別するファイルシステムだけ）と、シンボリックリンク（unix）
#[cfg(unix)]
#[test]
fn calendar_duplicate_and_symlink_match_loader() {
    let temp = ghost(&[
        ("pasta.toml", TOML.as_bytes()),
        ("dic/a.pasta", TALK.as_bytes()),
        ("calendar.csv", b"0101,a\n"),
        ("Calendar.CSV", b"0101,b\n"),
    ]);
    // 大文字・小文字を畳むファイルシステム（macOS）では 2 つにならないので照らさない
    if fs::read_dir(temp.path()).unwrap().count() == 4 {
        assert!(PastaLoader::load(temp.path()).is_err());
        assert!(calendar_errors(temp.path()).0);
    }

    let temp = ghost(&[
        ("pasta.toml", TOML.as_bytes()),
        ("dic/a.pasta", TALK.as_bytes()),
        ("real.csv", b"0230,bad\n"),
    ]);
    let link = temp.path().join("calendar.csv");
    std::os::unix::fs::symlink(temp.path().join("real.csv"), link).unwrap();
    assert!(PastaLoader::load(temp.path()).is_ok());
    assert!(!calendar_errors(temp.path()).0);
}
