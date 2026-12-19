//! hello-novel の静的な検査と、見本のテストの手助けの自己テスト

mod novel_common;

use novel_common::*;

#[test]
fn helper_loads_novel_and_answers_boot() {
    let dir = novel_master_copy();
    let rt = load(dir.path());
    let title = value(&rt, "OnBoot", &[]);
    let labels: Vec<String> = choices(&title).into_iter().map(|c| c.label).collect();
    assert!(
        labels.iter().any(|l| l == "はじめから"),
        "タイトルの選択肢: {labels:?}\n{title}"
    );
    assert_eq!(play_state(&rt).mode, "設定");

    let first = value_of(&choose(&rt, &title, "はじめから"));
    assert!(
        next_id(&first).is_some(),
        "演劇の 1 本に OnPlayNext が無い:\n{first}"
    );
    assert_eq!(play_state(&rt).mode, "演劇");
}

#[test]
#[should_panic(expected = "止まらない筋書き")]
fn watchdog_names_the_scenario_on_timeout() {
    watchdog("止まらない筋書き", 1, || {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    });
}

#[test]
#[should_panic(expected = "筋書きの中の panic")]
fn watchdog_passes_scenario_panic_through() {
    watchdog("落ちる筋書き", 5, || panic!("筋書きの中の panic"));
}

/// 同じグローバルの中で `＞L` と呼ばれ、L という名前のグローバルシーンも在るローカルシーン L（呼び先を隠す）
fn shadowing_locals(entries: &[SceneEntry]) -> Vec<String> {
    entries
        .iter()
        .filter_map(|l| {
            let name = l.local.as_ref()?;
            let global_exists = entries
                .iter()
                .any(|e| e.local.is_none() && e.global == *name);
            let called = entries
                .iter()
                .any(|g| g.global == l.global && g.calls.contains(name));
            (global_exists && called).then(|| format!("{} ・{name}", l.global))
        })
        .collect()
}

#[test]
fn scan_dic_finds_local_named_like_a_call() {
    let dir = tempfile::TempDir::new().expect("tempdir");
    std::fs::write(
        dir.path().join("a.pasta"),
        "＃ 注釈\n＊放課後　＆表題：x\n　＞廊下\n　＞＞スロット保存（１）\n```lua\n＊外\n　＞外\n```\n　・廊下\n　　＞結末\n＊結末\n＊廊下\n",
    )
    .expect("write a.pasta");

    let entries = scan_dic(dir.path());
    let shape: Vec<(&str, Option<&str>, Vec<&str>)> = entries
        .iter()
        .map(|e| {
            (
                e.global.as_str(),
                e.local.as_deref(),
                e.calls.iter().map(String::as_str).collect(),
            )
        })
        .collect();
    assert_eq!(
        shape,
        [
            ("放課後", None, vec!["廊下", "スロット保存"]),
            ("放課後", Some("廊下"), vec!["結末"]),
            ("結末", None, vec![]),
            ("廊下", None, vec![]),
        ]
    );

    assert_eq!(
        shadowing_locals(&entries),
        ["放課後 ・廊下"],
        "同名のグローバルを隠すローカルを拾えていない: {entries:?}"
    );
}

fn novel_root() -> std::path::PathBuf {
    master_dir().join("../..")
}

fn read_text(path: &std::path::Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{} を読めない: {e}", path.display()))
}

fn dic_dir() -> std::path::PathBuf {
    master_dir().join("dic")
}

#[test]
fn local_scene_never_shadows_a_global_called_in_its_global() {
    let shadows = shadowing_locals(&scan_dic(&dic_dir()));
    assert!(
        shadows.is_empty(),
        "呼び先のグローバルを隠すローカル: {shadows:?}"
    );
}

/// pasta_check は bin のクレートで test から使えないので、組み込みの名前の表をソースから読む
fn builtin_names() -> Vec<String> {
    let source = include_str!("../../pasta_check/src/validate/builtins.rs");
    let start = source.find("GLOBAL_NAMES: [").expect("GLOBAL_NAMES");
    let body = &source[start..];
    let body = &body[body.find("= [").expect("= [")..body.find("];").expect("];")];
    let names: Vec<String> = body
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect();
    assert!(names.len() == 30, "組み込みの名前を読めていない: {names:?}");
    names
}

#[test]
fn scene_names_do_not_start_with_a_builtin_name() {
    let builtins = builtin_names();
    let bad: Vec<String> = scan_dic(&dic_dir())
        .iter()
        .flat_map(|e| std::iter::once(&e.global).chain(e.local.as_ref()))
        .filter(|n| builtins.iter().any(|b| n.starts_with(b.as_str())))
        .cloned()
        .collect();
    assert!(bad.is_empty(), "組み込みの名前で始まるシーン: {bad:?}");
}

#[test]
fn dictionaries_have_no_lua_block_and_no_scripts_dir() {
    for entry in std::fs::read_dir(dic_dir()).expect("dic") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|e| e == "pasta") {
            let fenced = read_text(&path).lines().any(|l| l.starts_with("```"));
            assert!(!fenced, "{} に Lua のブロックがある", path.display());
        }
    }
    assert!(
        !master_dir().join("scripts").exists(),
        "ghost/master/scripts がある"
    );
}

#[test]
fn ghost_definition_files_match_the_design() {
    let root = novel_root();
    let install = read_text(&root.join("install.txt"));
    assert_eq!(install.lines().next(), Some("charset,UTF-8"));

    let descript = read_text(&master_dir().join("descript.txt"));
    let homeurls: Vec<&str> = descript
        .lines()
        .filter(|l| l.starts_with("homeurl,"))
        .collect();
    assert_eq!(
        homeurls,
        ["homeurl,https://ekicyou.github.io/pasta/hello-novel/"],
        "homeurl の行が想定と違う"
    );

    let toml = read_text(&master_dir().join("pasta.toml"));
    assert!(
        toml.lines().any(|l| l.trim() == "match = \"exact\""),
        "pasta.toml に match = \"exact\" が無い"
    );

    let pasta_ghosts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ghosts");
    let name_of = |p: std::path::PathBuf| {
        read_text(&p)
            .lines()
            .find_map(|l| l.strip_prefix("name,").map(str::to_owned))
            .expect("name,")
    };
    assert_ne!(
        name_of(master_dir().join("descript.txt")),
        name_of(pasta_ghosts.join("hello-pasta/ghost/master/descript.txt"))
    );
    assert_eq!(
        master_dir()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .file_name()
            .unwrap(),
        "hello-novel"
    );
}

fn asset_files() -> Vec<String> {
    let root = novel_root();
    let mut files = Vec::new();
    for dir in ["shell/master", "ghost/master/sound"] {
        for entry in std::fs::read_dir(root.join(dir)).expect(dir) {
            let name = entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned();
            // descript.txt・surfaces.txt は設定で、素材の記録の表に載せない
            if name != "descript.txt" && name != "surfaces.txt" {
                files.push(format!("{dir}/{name}"));
            }
        }
    }
    files.sort();
    files
}

#[test]
fn every_shell_and_sound_file_is_in_the_asset_record() {
    let record = read_text(&novel_root().join("../../art/hello-novel/README.md"));
    let rows: Vec<&str> = record
        .lines()
        .filter_map(|l| l.strip_prefix("| `")?.split('`').next())
        .collect();
    let files = asset_files();
    assert!(!files.is_empty());
    let missing: Vec<&String> = files
        .iter()
        .filter(|f| !rows.contains(&f.as_str()))
        .collect();
    assert!(missing.is_empty(), "素材の記録に無いファイル: {missing:?}");
    let stale: Vec<&&str> = rows
        .iter()
        .filter(|r| !files.iter().any(|f| f == *r))
        .collect();
    assert!(
        stale.is_empty(),
        "素材の記録にあるがファイルの無い行: {stale:?}"
    );
}

#[test]
fn sounds_are_ogg_and_within_3_mib() {
    let sound = master_dir().join("sound");
    let mut total = 0;
    let mut count = 0;
    for entry in std::fs::read_dir(&sound).expect("sound") {
        let path = entry.expect("entry").path();
        let bytes = std::fs::read(&path).expect("read sound");
        assert!(
            bytes.starts_with(b"OggS"),
            "{} が OggS で始まらない",
            path.display()
        );
        total += bytes.len();
        count += 1;
    }
    assert!(count >= 3, "音の数 {count}");
    assert!(
        total <= 3 * 1024 * 1024,
        "音の合計 {total} バイトが 3 MiB を超える"
    );
}

#[test]
fn menu_button_png_decodes_and_surfaces_have_menu_hitbox() {
    let shell = novel_root().join("shell/master");
    let file = std::fs::File::open(shell.join("surface20.png")).expect("surface20.png");
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .expect("PNG のヘッダ");
    let mut buf = vec![0; reader.output_buffer_size().expect("size")];
    let frame = reader.next_frame(&mut buf).expect("PNG の画素");
    assert_eq!((frame.width, frame.height), (160, 45));

    let surfaces = read_text(&shell.join("surfaces.txt"));
    assert!(
        surfaces
            .lines()
            .any(|l| l.starts_with("collisionex") && l.contains(",Menu,")),
        "surfaces.txt に Menu の当たり判定が無い"
    );
}
