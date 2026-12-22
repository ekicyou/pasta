//! hello-novel のシステム画面のテスト（総当たり・入口・演劇再開・設定）

mod novel_common;

use std::path::Path;

use novel_common::*;
use pasta_lua::PastaLuaRuntime;

const ESCAPE: &[&str] = &["escape", "27"];
const BUTTON: &[&str] = &["0", "0", "0", "2", "Menu", "0"];
const WATCH_SECS: u64 = 30;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Screen {
    Title,
    Menu,
    Save,
    Load,
    Mode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Outcome {
    Stage,
    At(Screen),
    Talk,
    Exit,
}

/// 設定の 1 本がどの画面か（台詞の一部で見分ける）
fn screen_of(script: &str) -> Option<Screen> {
    [
        ("ようこそ", Screen::Title),
        ("どこに保存する？", Screen::Save),
        ("どこから読む？", Screen::Load),
        ("クリック待ちは「", Screen::Mode),
        ("どうする？", Screen::Menu),
    ]
    .into_iter()
    .find(|(text, _)| script.contains(text))
    .map(|(_, s)| s)
}

fn lua_string(rt: &PastaLuaRuntime, code: &str) -> String {
    let v = rt
        .exec(code)
        .unwrap_or_else(|e| panic!("Lua の誤り: {e}\n{code}"));
    v.as_string()
        .and_then(|s| s.to_str().ok().map(|s| s.to_string()))
        .unwrap_or_else(|| panic!("文字列でない: {v:?}\n{code}"))
}

/// pasta.save の値（無ければ "nil"）
fn save_value(rt: &PastaLuaRuntime, key: &str) -> String {
    lua_string(
        rt,
        &format!(r#"return tostring(require("pasta.save")["{key}"])"#),
    )
}

/// 既読の印の数
fn read_marks(rt: &PastaLuaRuntime) -> usize {
    lua_string(
        rt,
        r#"local n = 0
for _, lines in pairs(require("pasta.save").pasta_read or {}) do
    for _ in pairs(lines) do n = n + 1 end
end
return tostring(n)"#,
    )
    .parse()
    .expect("数")
}

fn labels(script: &str) -> Vec<String> {
    choices(script).into_iter().map(|c| c.label).collect()
}

fn assert_screen(script: &str, screen: Screen) {
    assert_eq!(
        screen_of(script),
        Some(screen),
        "{screen:?} でない:\n{script}"
    );
}

/// 起動して「はじめから」を選び、演劇の 2 行目（「どうしたの？」）で待つ所まで進める
fn start_stage(rt: &PastaLuaRuntime) -> String {
    let title = value(rt, "OnBoot", &[]);
    let first = value_of(&choose(rt, &title, "はじめから"));
    let id = next_id(&first).unwrap_or_else(|| panic!("演劇の 1 本でない:\n{first}"));
    let second = value(rt, "OnPlayNext", &[&id]);
    assert!(second.contains("どうしたの？"), "演劇の 2 行目:\n{second}");
    second
}

fn open_menu(rt: &PastaLuaRuntime) -> String {
    let menu = value(rt, "OnKeyPress", ESCAPE);
    assert_screen(&menu, Screen::Menu);
    menu
}

/// 演劇の行の間からメニュー → 保存画面 → スロット slot へ保存し、演劇の待っていた行へ戻る
fn save_to(rt: &PastaLuaRuntime, slot: &str) -> String {
    let menu = open_menu(rt);
    let save = value_of(&choose(rt, &menu, "保存"));
    assert_screen(&save, Screen::Save);
    let saved = value_of(&choose(rt, &save, slot));
    assert!(saved.contains("保存したよ"), "保存の知らせ:\n{saved}");
    let id = next_id(&saved).unwrap_or_else(|| panic!("知らせに OnPlayNext が無い:\n{saved}"));
    let resumed = value(rt, "OnPlayNext", &[&id]);
    assert_eq!(play_state(rt).mode, "演劇", "保存の後:\n{resumed}");
    resumed
}

/// 自動保存とスロット 1〜3 に保存がある状態で、演劇の行で待つ
fn stage_with_all_slots(rt: &PastaLuaRuntime) {
    start_stage(rt);
    for slot in ["１", "２", "３"] {
        save_to(rt, slot);
    }
}

/// 画面を開く（演劇の行で待つ所から。from_title なら、メニューからタイトルへ出てタイトルから開く）
fn open(rt: &PastaLuaRuntime, screen: Screen, from_title: bool) -> String {
    stage_with_all_slots(rt);
    let menu = open_menu(rt);
    let script = match (screen, from_title) {
        (Screen::Menu, _) => menu,
        (Screen::Save, _) => value_of(&choose(rt, &menu, "保存")),
        (Screen::Title, _) => value_of(&choose(rt, &menu, "タイトルへ")),
        (Screen::Load, true) | (Screen::Mode, true) => {
            let title = value_of(&choose(rt, &menu, "タイトルへ"));
            let label = if screen == Screen::Load {
                "つづきから"
            } else {
                "設定"
            };
            value_of(&choose(rt, &title, label))
        }
        (Screen::Mode, false) => value_of(&choose(rt, &menu, "設定")),
        (Screen::Load, false) => value_of(&choose(rt, &menu, "読込")),
    };
    assert!(
        script.contains("\\![set,choicetimeout,0]"),
        "{screen:?} に時間切れ無しが無い:\n{script}"
    );
    assert_screen(&script, screen);
    script
}

/// label を選び、4 回以内の応答で着いた所を返す。途中の知らせは OnPlayNext で進める
fn walk(rt: &PastaLuaRuntime, script: &str, label: &str) -> Outcome {
    let mut response = choose(rt, script, label);
    for _ in 0..4 {
        assert!(
            !response.contains("【使い方の誤り"),
            "`{label}` の先で使い方の誤り:\n{response}"
        );
        let mode = play_state(rt).mode;
        if mode == "トーク" {
            return Outcome::Talk;
        }
        let v = value_of(&response);
        if v.contains("\\-") {
            return Outcome::Exit;
        }
        if mode == "演劇" {
            assert!(next_id(&v).is_some(), "演劇の 1 本でない:\n{v}");
            return Outcome::Stage;
        }
        if !choices(&v).is_empty() {
            let s = screen_of(&v).unwrap_or_else(|| panic!("知らない画面:\n{v}"));
            return Outcome::At(s);
        }
        let id = next_id(&v).unwrap_or_else(|| panic!("`{label}` の先で行き止まり:\n{v}"));
        response = request(rt, "OnPlayNext", &[&id]);
    }
    panic!("`{label}` が 4 回の応答で画面にも演劇にもトークにも着かない")
}

/// 画面の全項目を 1 つずつ新しい一時フォルダで選ぶ。expected は項目の字と着く所（項目の全部を並べる）
fn walk_all(
    screen: Screen,
    from_title: bool,
    setup: fn(&PastaLuaRuntime),
    expected: &[(&'static str, Outcome)],
) {
    let want: Vec<&'static str> = expected.iter().map(|(l, _)| *l).collect();
    for &(label, outcome) in expected {
        let name = format!("{screen:?}（タイトルから={from_title}）の {label}");
        let want = want.clone();
        let got = watchdog(&name.clone(), WATCH_SECS, move || {
            let dir = novel_master_copy();
            let rt = load(dir.path());
            setup(&rt);
            let script = open(&rt, screen, from_title);
            // スロットの行は「番号　表題（日時）」なので、頭の番号で比べる
            let heads: Vec<String> = labels(&script)
                .iter()
                .map(|l| l.split('　').next().unwrap_or_default().to_string())
                .collect();
            assert_eq!(heads, want, "{screen:?} の項目:\n{script}");
            walk(&rt, &script, label)
        });
        assert_eq!(got, outcome, "{name}");
    }
}

fn nothing(_: &PastaLuaRuntime) {}

#[test]
fn every_title_item_reaches_a_screen_stage_talk_or_exit() {
    use Outcome::*;
    walk_all(
        Screen::Title,
        false,
        nothing,
        &[
            ("はじめから", Stage),
            ("つづきから", At(Screen::Load)),
            ("設定", At(Screen::Mode)),
            ("デスクトップで過ごす", Talk),
            ("終わる", Exit),
        ],
    );
}

#[test]
fn every_menu_item_reaches_a_screen_stage_or_exit() {
    use Outcome::*;
    walk_all(
        Screen::Menu,
        false,
        nothing,
        &[
            ("保存", At(Screen::Save)),
            ("読込", At(Screen::Load)),
            ("設定", At(Screen::Mode)),
            ("演劇へ戻る", Stage),
            ("タイトルへ", At(Screen::Title)),
            ("終わる", Exit),
        ],
    );
}

#[test]
fn every_save_screen_item_reaches_the_stage_or_menu() {
    use Outcome::*;
    walk_all(
        Screen::Save,
        false,
        nothing,
        &[
            ("１", Stage),
            ("２", Stage),
            ("３", Stage),
            ("やめる", At(Screen::Menu)),
        ],
    );
}

#[test]
fn every_load_screen_item_reaches_the_stage_or_where_it_was_opened() {
    use Outcome::*;
    for (from_title, back) in [(false, Screen::Menu), (true, Screen::Title)] {
        walk_all(
            Screen::Load,
            from_title,
            nothing,
            &[
                ("自動", Stage),
                ("１", Stage),
                ("２", Stage),
                ("３", Stage),
                ("やめる", At(back)),
            ],
        );
    }
}

fn auto(rt: &PastaLuaRuntime) {
    rt.exec(r#"require("pasta.save")["クリック待ちモード"] = "オート""#)
        .expect("オートにする");
}

#[test]
fn every_mode_screen_item_reaches_the_stage_or_menu_from_the_menu() {
    use Outcome::*;
    for (setup, switch) in [
        (nothing as fn(&PastaLuaRuntime), "オートにする"),
        (auto, "クリックにする"),
    ] {
        walk_all(
            Screen::Mode,
            false,
            setup,
            &[
                (switch, Stage),
                ("既読スキップを入にする", Stage),
                ("やめる", At(Screen::Menu)),
            ],
        );
    }
}

#[test]
fn every_mode_screen_item_returns_to_the_title_from_the_title() {
    use Outcome::*;
    for (setup, switch) in [
        (nothing as fn(&PastaLuaRuntime), "オートにする"),
        (auto, "クリックにする"),
    ] {
        walk_all(
            Screen::Mode,
            true,
            setup,
            &[
                (switch, At(Screen::Title)),
                ("既読スキップを入にする", At(Screen::Title)),
                ("やめる", At(Screen::Title)),
            ],
        );
    }
}

#[test]
fn mode_screen_opened_from_the_title_switches_the_modes() {
    watchdog(
        "タイトルから開いた設定画面",
        WATCH_SECS,
        || {
            for (setup, label, key, want) in [
                (
                    auto as fn(&PastaLuaRuntime),
                    "クリックにする",
                    "クリック待ちモード",
                    "クリック",
                ),
                (nothing, "オートにする", "クリック待ちモード", "オート"),
                (
                    nothing,
                    "既読スキップを入にする",
                    "既読スキップモード",
                    "入",
                ),
            ] {
                let dir = novel_master_copy();
                let rt = load(dir.path());
                setup(&rt);
                let mode = open(&rt, Screen::Mode, true);
                assert_eq!(walk(&rt, &mode, label), Outcome::At(Screen::Title));
                assert_eq!(save_value(&rt, key), want, "{label}");
            }
        },
    );
}

#[test]
fn button_and_escape_open_the_menu_and_resume_the_waiting_line() {
    watchdog("ボタンと Escape でメニュー", WATCH_SECS, || {
        for (name, refs) in [("ボタン", BUTTON), ("Escape", ESCAPE)] {
            let dir = novel_master_copy();
            let rt = load(dir.path());
            start_stage(&rt);
            let menu = value(
                &rt,
                if name == "ボタン" {
                    "OnMouseClick"
                } else {
                    "OnKeyPress"
                },
                refs,
            );
            assert_screen(&menu, Screen::Menu);
            let state = play_state(&rt);
            assert_eq!(state.mode, "設定", "{name}");
            assert!(state.held, "{name}: 演劇を取っていない");

            let resumed = value_of(&choose(&rt, &menu, "演劇へ戻る"));
            assert!(
                resumed.contains("どうしたの？"),
                "{name}: 待っていた行でない:\n{resumed}"
            );
            assert!(next_id(&resumed).is_some(), "{name}:\n{resumed}");
            assert_eq!(play_state(&rt).mode, "演劇", "{name}");
        }
    });
}

#[test]
fn right_click_on_the_button_does_not_open_the_menu() {
    const RIGHT: &[&str] = &["0", "0", "0", "2", "Menu", "1"];
    watchdog(
        "起動のタイトルの右クリック",
        WATCH_SECS,
        || {
            let dir = novel_master_copy();
            let rt = load(dir.path());
            assert_screen(&value(&rt, "OnBoot", &[]), Screen::Title);
            let r = request(&rt, "OnMouseClick", RIGHT);
            assert!(is_no_content(&r), "右クリックで画面が出た:\n{r}");
        },
    );
    watchdog("右クリック", WATCH_SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        start_stage(&rt);
        let r = request(&rt, "OnMouseClick", RIGHT);
        assert!(
            !r.contains("どうする？"),
            "右クリックでメニューが開いた:\n{r}"
        );
        assert_eq!(play_state(&rt).mode, "演劇");
    });
}

const ENTRANCES: [(&str, &[&str]); 2] = [("OnMouseClick", BUTTON), ("OnKeyPress", ESCAPE)];

#[test]
fn button_and_escape_open_the_menu_while_a_stage_is_held() {
    for screen in [Screen::Title, Screen::Load, Screen::Mode] {
        for (id, refs) in ENTRANCES {
            watchdog(
                &format!("演劇がある {screen:?} の {id}"),
                WATCH_SECS,
                move || {
                    let dir = novel_master_copy();
                    let rt = load(dir.path());
                    open(&rt, screen, true);

                    let menu = value(&rt, id, refs);
                    assert_screen(&menu, Screen::Menu);
                    let resumed = value_of(&choose(&rt, &menu, "演劇へ戻る"));
                    assert!(
                        resumed.contains("どうしたの？"),
                        "{screen:?} の {id}: 待っていた行でない:\n{resumed}"
                    );
                    assert_eq!(play_state(&rt).mode, "演劇", "{screen:?} の {id}");
                },
            );
        }
    }
}

/// 今の保存の値を書き出した save.toml の中身（終了時にしか書かれない値の変化も見える）
fn save_file(rt: &PastaLuaRuntime, dir: &Path) -> String {
    rt.exec(r#"assert(require("@pasta_persistence").save(require("pasta.save")))"#)
        .expect("保存を書き出す");
    std::fs::read_to_string(dir.join("profile/pasta/save/save.toml")).expect("save.toml を読む")
}

#[test]
fn button_and_escape_open_the_title_without_a_stage() {
    for (place, path, reached) in [
        ("タイトル", &[][..], "ようこそ"),
        ("読込画面", &["つづきから"], "どこから読む？"),
        ("設定画面", &["設定"], "クリック待ちは「"),
        (
            "「オートにしたよ。」の 1 本",
            &["設定", "オートにする"],
            "オートにしたよ。",
        ),
    ] {
        for (id, refs) in ENTRANCES {
            watchdog(
                &format!("演劇が無い {place} の {id}"),
                WATCH_SECS,
                move || {
                    let dir = novel_master_copy();
                    let rt = load(dir.path());
                    start_stage(&rt);
                    save_to(&rt, "１");
                    drop(rt);

                    let rt = load(dir.path());
                    let mut script = value(&rt, "OnBoot", &[]);
                    for label in path {
                        script = value_of(&choose(&rt, &script, label));
                    }
                    assert!(script.contains(reached), "{place} でない:\n{script}");

                    let before = save_file(&rt, dir.path());
                    assert!(before.contains("pasta_slots"), "スロットが無い:\n{before}");
                    let title = value(&rt, id, refs);
                    assert_screen(&title, Screen::Title);
                    assert_eq!(save_file(&rt, dir.path()), before, "{place} の {id}");
                },
            );
        }
    }
}

#[test]
fn loading_a_slot_without_a_place_discards_the_held_stage() {
    for (id, refs) in ENTRANCES {
        watchdog(
            &format!("場所の無いスロットの読込の後の {id}"),
            WATCH_SECS,
            move || {
                let dir = novel_master_copy();
                let rt = load(dir.path());
                rt.exec(
                    r#"require("pasta.save").pasta_slots = {
    ["1"] = { saved = "2026/12/22 10:00", slot = {} },
}"#,
                )
                .expect("場所の無いスロットを置く");
                save_file(&rt, dir.path());
                drop(rt);

                let rt = load(dir.path());
                start_stage(&rt);
                let screen = value_of(&choose(&rt, &open_menu(&rt), "読込"));
                assert_screen(&screen, Screen::Load);
                let title = value_of(&choose(&rt, &screen, "１"));
                assert_screen(&title, Screen::Title);

                assert_screen(&value(&rt, id, refs), Screen::Title);
            },
        );
    }
}

#[test]
fn save_from_menu_resumes_the_waiting_line() {
    watchdog("保存して演劇再開", WATCH_SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        start_stage(&rt);
        let resumed = save_to(&rt, "１");
        assert!(
            resumed.contains("どうしたの？"),
            "待っていた行でない:\n{resumed}"
        );
        assert!(next_id(&resumed).is_some(), "{resumed}");
    });
}

#[test]
fn setting_units_disable_the_log_and_add_no_read_marks() {
    watchdog("設定の 1 本", WATCH_SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        start_stage(&rt);
        let before = read_marks(&rt);
        let menu = open_menu(&rt);
        let save = value_of(&choose(&rt, &menu, "保存"));
        let menu = value_of(&choose(&rt, &save, "やめる"));
        let mode = value_of(&choose(&rt, &menu, "設定"));
        let menu = value_of(&choose(&rt, &mode, "やめる"));
        for unit in [&menu, &save, &mode] {
            assert!(
                unit.starts_with("\\__v[disable]"),
                "記録を止めていない:\n{unit}"
            );
        }
        assert_eq!(read_marks(&rt), before, "設定の 1 本で既読の印が増えた");
    });
}

#[test]
fn mode_screen_shows_only_the_other_click_mode_and_switches_it() {
    watchdog(
        "設定画面のクリック待ちモード",
        WATCH_SECS,
        || {
            let dir = novel_master_copy();
            let rt = load(dir.path());
            start_stage(&rt);
            assert_eq!(save_value(&rt, "クリック待ちモード"), "クリック");

            let mode = value_of(&choose(&rt, &open_menu(&rt), "設定"));
            assert!(mode.contains("クリック待ちは「クリック」"), "{mode}");
            assert!(
                !labels(&mode).iter().any(|l| l == "クリックにする"),
                "{mode}"
            );
            let done = value_of(&choose(&rt, &mode, "オートにする"));
            assert!(done.contains("オートにしたよ。"), "{done}");
            assert_eq!(save_value(&rt, "クリック待ちモード"), "オート");

            let id = next_id(&done).unwrap_or_else(|| panic!("{done}"));
            value(&rt, "OnPlayNext", &[&id]);
            let mode = value_of(&choose(&rt, &open_menu(&rt), "設定"));
            assert!(mode.contains("クリック待ちは「オート」"), "{mode}");
            assert!(!labels(&mode).iter().any(|l| l == "オートにする"), "{mode}");
            let done = value_of(&choose(&rt, &mode, "クリックにする"));
            assert!(done.contains("クリックにしたよ。"), "{done}");
            assert_eq!(save_value(&rt, "クリック待ちモード"), "クリック");
        },
    );
}

/// 設定画面の既読スキップの項目の字
fn read_skip_items(script: &str) -> Vec<String> {
    labels(script)
        .into_iter()
        .filter(|l| l.starts_with("既読スキップ"))
        .collect()
}

#[test]
fn mode_screen_turns_read_skip_on_and_off_as_a_pair() {
    watchdog("設定画面の既読スキップ", WATCH_SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        let title = value(&rt, "OnBoot", &[]);
        let mode = value_of(&choose(&rt, &title, "設定"));
        assert!(mode.contains("既読スキップは「切」だよ。"), "{mode}");
        assert_eq!(read_skip_items(&mode), ["既読スキップを入にする"], "{mode}");
        let done = value_of(&choose(&rt, &mode, "既読スキップを入にする"));
        assert!(done.contains("既読スキップを入にしたよ。"), "{done}");
        assert_eq!(save_value(&rt, "既読スキップモード"), "入");

        let id = next_id(&done).unwrap_or_else(|| panic!("{done}"));
        let title = value(&rt, "OnPlayNext", &[&id]);
        assert_screen(&title, Screen::Title);
        let mode = value_of(&choose(&rt, &title, "設定"));
        assert!(mode.contains("既読スキップは「入」だよ。"), "{mode}");
        assert_eq!(read_skip_items(&mode), ["既読スキップを切にする"], "{mode}");
        assert_eq!(
            walk(&rt, &mode, "既読スキップを切にする"),
            Outcome::At(Screen::Title)
        );
        assert_eq!(save_value(&rt, "既読スキップモード"), "切");
    });
}

#[test]
fn mode_screen_opened_from_the_menu_turns_read_skip_off_and_resumes() {
    watchdog(
        "メニューから既読スキップを切",
        WATCH_SECS,
        || {
            let dir = novel_master_copy();
            let rt = load(dir.path());
            start_stage(&rt);
            let menu = open_menu(&rt);
            rt.exec(r#"require("pasta.save")["既読スキップモード"] = "入""#)
                .expect("入にする");
            let mode = value_of(&choose(&rt, &menu, "設定"));
            assert!(mode.contains("クリック待ちは「クリック」、"), "{mode}");
            assert!(mode.contains("既読スキップは「入」だよ。"), "{mode}");
            let done = value_of(&choose(&rt, &mode, "既読スキップを切にする"));
            assert!(done.contains("既読スキップを切にしたよ。"), "{done}");
            assert_eq!(save_value(&rt, "既読スキップモード"), "切");
            let id = next_id(&done).unwrap_or_else(|| panic!("{done}"));
            let resumed = value(&rt, "OnPlayNext", &[&id]);
            assert!(resumed.contains("どうしたの？"), "{resumed}");
            assert_eq!(play_state(&rt).mode, "演劇");
        },
    );
}

#[test]
fn save_screen_shows_titles_of_saved_slots_and_empty_ones() {
    watchdog("保存画面の表題", WATCH_SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        start_stage(&rt);
        save_to(&rt, "２");
        let save = value_of(&choose(&rt, &open_menu(&rt), "保存"));
        let l = labels(&save);
        assert_eq!(l.len(), 4, "{l:?}");
        assert_eq!(l[0], "１　空き");
        assert!(
            l[1].starts_with("２　放課後（") && l[1].ends_with("）"),
            "表題と日時が無い: {l:?}"
        );
        assert_eq!(l[2], "３　空き");
        assert!(!save.contains('【'), "失敗表記:\n{save}");
    });
}

#[test]
fn load_screen_rows_are_the_choices_and_empty_slots_are_not_shown() {
    watchdog("読込画面の行", WATCH_SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        start_stage(&rt);
        save_to(&rt, "２");
        let load = value_of(&choose(&rt, &open_menu(&rt), "読込"));
        let l = labels(&load);
        assert_eq!(l.len(), 3, "{l:?}");
        assert!(l[0].starts_with("自動　放課後（"), "{l:?}");
        assert!(
            l[1].starts_with("２　放課後（") && l[1].ends_with("）"),
            "{l:?}"
        );
        assert_eq!(l[2], "やめる");
        assert!(!load.contains('【'), "失敗表記:\n{load}");
    });
}
