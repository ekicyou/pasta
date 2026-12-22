//! hello-novel の物語のテスト（通し・分岐・待つ場面・保存と読込・既読スキップ）

mod novel_common;

use novel_common::*;
use pasta_lua::PastaLuaRuntime;

const SECS: u64 = 30;

/// 待っている 1 本の ID で OnPlayNext を送り、次の 1 本を返す
fn next_line(rt: &PastaLuaRuntime, cur: &str) -> String {
    let id = next_id(cur).unwrap_or_else(|| panic!("OnPlayNext の ID が無い:\n{cur}"));
    value(rt, "OnPlayNext", &[&id])
}

/// 左クリック（Reference3 スコープ・Reference4 当たり判定）の応答の全文
fn click(rt: &PastaLuaRuntime, scope: &str, hit: &str) -> String {
    request(rt, "OnMouseClick", &["0", "0", "0", scope, hit, "0"])
}

fn open_menu(rt: &PastaLuaRuntime) -> String {
    value_of(&click(rt, "2", "Menu"))
}

fn pick(rt: &PastaLuaRuntime, script: &str, label: &str) -> String {
    value_of(&choose(rt, script, label))
}

/// `＄＊名前` の値（無ければ "nil"）
fn save_var(rt: &PastaLuaRuntime, name: &str) -> String {
    let v = rt
        .exec(&format!(
            r#"return tostring(require("pasta.save")["{name}"])"#
        ))
        .unwrap_or_else(|e| panic!("＄＊{name} を読めない: {e}"));
    v.as_string()
        .and_then(|s| s.to_str().ok().map(|s| s.to_string()))
        .unwrap_or_else(|| panic!("＄＊{name} の読み出しが文字列でない: {v:?}"))
}

fn labels(script: &str) -> Vec<String> {
    choices(script).into_iter().map(|c| c.label).collect()
}

/// 選択肢の 1 本まで OnPlayNext で進める
fn to_choice(rt: &PastaLuaRuntime, mut cur: String) -> String {
    for _ in 0..10 {
        if !choices(&cur).is_empty() {
            return cur;
        }
        cur = next_line(rt, &cur);
    }
    panic!("選択肢に着かない:\n{cur}")
}

/// 台詞の一部を含む 1 本まで OnPlayNext で進める
fn to_line(rt: &PastaLuaRuntime, mut cur: String, part: &str) -> String {
    for _ in 0..10 {
        if cur.contains(part) {
            return cur;
        }
        cur = next_line(rt, &cur);
    }
    panic!("`{part}` の行に着かない:\n{cur}")
}

/// タイトルの「はじめから」で `＊放課後` の 1 本目を返す
fn start(rt: &PastaLuaRuntime) -> String {
    let title = value(rt, "OnBoot", &[]);
    pick(rt, &title, "はじめから")
}

/// 選択肢 1 を選び、待つ場面の促す 1 本まで進める
fn to_search(rt: &PastaLuaRuntime, first: &str) -> String {
    let c1 = to_choice(rt, start(rt));
    to_line(rt, pick(rt, &c1, first), "二人のどこかを押して")
}

/// 男の子の Body を押して鍵を見つけ、`＊廊下` の選択肢 2 まで進める
fn find_key(rt: &PastaLuaRuntime) -> String {
    let found = value_of(&click(rt, "1", "Body"));
    assert!(found.contains("\\![sound,play,sound/key.ogg]"), "{found}");
    to_choice(rt, found)
}

/// 結末の 1 本目から、あとがきまで進め、走り方がトークになることを確かめる
fn to_afterword(rt: &PastaLuaRuntime, ending: String) {
    let after = to_line(rt, ending, "最後まで読んでくれて");
    assert!(
        next_id(&after).is_none(),
        "あとがきが待つ 1 本になった:\n{after}"
    );
    assert!(after.contains("\\![sound,stop,sound/dusk.ogg]"), "{after}");
    assert_eq!(play_state(rt).mode, "トーク");
}

const ENDING_A: &str = "今日はありがとう";
const ENDING_B: &str = "気をつけてね";

#[test]
fn first_line_of_after_school_has_music_dialogue_and_wait() {
    watchdog("放課後の 1 本目", SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        let first = start(&rt);
        assert!(
            first.starts_with("\\![sound,loop,sound/day.ogg]"),
            "{first}"
        );
        assert!(first.contains("家の鍵が無い"), "{first}");
        let id = next_id(&first).expect("末尾の OnPlayNext");
        assert!(
            first.ends_with(&format!("\\x\\![raise,OnPlayNext,{id}]\\e")),
            "{first}"
        );
        assert_eq!(play_state(&rt).mode, "演劇");

        let second = next_line(&rt, &first);
        assert!(second.contains("どうしたの？"), "{second}");
        assert!(!second.contains("家の鍵が無い"), "{second}");
        assert_ne!(next_id(&second), Some(id), "{second}");
    });
}

#[test]
fn every_ending_is_reached_by_choices() {
    let routes = [
        ("いっしょに探す", "寄り道して帰る", ENDING_A, "見た結末Ａ"),
        ("いっしょに探す", "お礼をねだる", ENDING_A, "見た結末Ａ"),
        ("いっしょに探す", "まっすぐ帰る", ENDING_B, "見た結末Ｂ"),
        ("今日は急いでいる", "まっすぐ帰る", ENDING_B, "見た結末Ｂ"),
    ];
    for (first, second, ending, seen) in routes {
        watchdog(&format!("{first} → {second}"), SECS, move || {
            let dir = novel_master_copy();
            let rt = load(dir.path());
            to_search(&rt, first);
            let corridor = find_key(&rt);
            let line = to_line(&rt, pick(&rt, &corridor, second), ending);
            assert_eq!(save_var(&rt, seen), "1", "{first} → {second}");
            to_afterword(&rt, line);
        });
    }
}

#[test]
fn timeout_reaches_ending_b_and_thanks_needs_affinity() {
    watchdog("時間切れで結末 B", SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        to_search(&rt, "今日は急いでいる");
        let corridor = find_key(&rt);
        assert_eq!(save_var(&rt, "スロット好感度"), "nil");
        assert_eq!(labels(&corridor), ["寄り道して帰る", "まっすぐ帰る"]);
        assert!(
            corridor.contains("\\![set,choicetimeout,10000]"),
            "{corridor}"
        );

        let lost = value(&rt, "OnChoiceTimeout", &[]);
        assert!(lost.contains("迷っているうちに"), "{lost}");
        let line = to_line(&rt, lost, ENDING_B);
        assert_eq!(save_var(&rt, "見た結末Ｂ"), "1");
        assert_eq!(save_var(&rt, "見た結末Ａ"), "nil");
        to_afterword(&rt, line);
    });
    watchdog("手伝うとお礼が出る", SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        to_search(&rt, "いっしょに探す");
        let corridor = find_key(&rt);
        assert_eq!(save_var(&rt, "スロット好感度"), "1");
        assert!(
            labels(&corridor).iter().any(|l| l == "お礼をねだる"),
            "{corridor}"
        );
    });
}

#[test]
fn waiting_scene_reacts_to_hits_and_advances_on_miss() {
    watchdog("待つ場面", SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        to_search(&rt, "いっしょに探す");

        let head = value_of(&click(&rt, "0", "Head"));
        assert!(head.contains("頭の上には無いよ"), "{head}");
        assert!(next_id(&head).is_some(), "{head}");

        // 反応の最後の行の ＞鍵さがし で、促す 1 本へ戻る
        let back = value_of(&click(&rt, "0", ""));
        assert!(back.contains("二人のどこかを押して"), "{back}");
        // 促す 1 本の先は無いので、外を押すとシーンが終わる
        let ended = click(&rt, "0", "");
        assert!(is_no_content(&ended), "{ended}");
        assert_eq!(play_state(&rt).mode, "演劇");

        let face = value_of(&click(&rt, "1", "Face"));
        assert!(face.contains("鍵は出てこないよ"), "{face}");
        // 答えの行の間は、人物を押しても別の反応を拾わず、進める
        let back = value_of(&click(&rt, "0", "Body"));
        assert!(back.contains("二人のどこかを押して"), "{back}");
        let body = value_of(&click(&rt, "0", "Body"));
        assert!(body.contains("もう見たよ"), "{body}");
        let back = value_of(&click(&rt, "0", ""));
        assert!(back.contains("二人のどこかを押して"), "{back}");
        let corridor = find_key(&rt);
        assert!(corridor.contains("このあと"), "{corridor}");
    });
}

#[test]
fn menu_after_the_waiting_line_ended_returns_to_the_search() {
    watchdog("待つ場面の終わりからメニュー", SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        let prompt = to_search(&rt, "いっしょに探す");
        let id = next_id(&prompt).expect("促す 1 本の OnPlayNext");
        let ended = request(&rt, "OnPlayNext", &[&id]);
        assert!(is_no_content(&ended), "{ended}");

        let menu = open_menu(&rt);
        let back = choose(&rt, &menu, "演劇へ戻る");
        assert!(is_no_content(&back), "{back}");
        assert_eq!(play_state(&rt).mode, "演劇");

        let corridor = find_key(&rt);
        assert!(
            labels(&corridor).iter().any(|l| l == "寄り道して帰る"),
            "{corridor}"
        );
    });
}

#[test]
fn answer_in_progress_is_not_interrupted_by_other_reactions() {
    watchdog("答えの台詞の間の押下", SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        to_search(&rt, "いっしょに探す");
        let found = value_of(&click(&rt, "1", "Body"));
        assert!(found.contains("さっき昇降口で拾った"), "{found}");

        // 保存の後の演劇再開で出し直した答えの 1 行目
        let screen = pick(&rt, &open_menu(&rt), "保存");
        let done = pick(&rt, &screen, "１");
        let reshown = next_line(&rt, &done);
        assert!(reshown.contains("さっき昇降口で拾った"), "{reshown}");
        let second = value_of(&click(&rt, "1", "Body"));
        assert!(second.contains("早く言ってよ"), "{second}");
        assert!(!second.contains("sound/key.ogg"), "{second}");

        let corridor = value_of(&click(&rt, "0", "Body"));
        assert!(corridor.contains("すっかり夕方"), "{corridor}");

        // 読込で戻った答えの行
        let load_screen = pick(&rt, &open_menu(&rt), "読込");
        let back = pick(&rt, &load_screen, "１");
        let first = next_line(&rt, &back);
        assert!(first.contains("さっき昇降口で拾った"), "{first}");
        let second = value_of(&click(&rt, "1", "Body"));
        assert!(second.contains("早く言ってよ"), "{second}");
        let corridor = value_of(&click(&rt, "0", "Body"));
        assert!(!corridor.contains("もう見たよ"), "{corridor}");
        assert!(corridor.contains("すっかり夕方"), "{corridor}");
    });
}

#[test]
fn slot_load_returns_to_saved_line_and_affinity() {
    watchdog("保存と読込", SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        let c1 = to_choice(&rt, start(&rt));
        let saved = pick(&rt, &c1, "いっしょに探す");
        assert!(saved.contains("いいよ、"), "{saved}");
        assert_eq!(save_var(&rt, "スロット好感度"), "1");

        let screen = pick(&rt, &open_menu(&rt), "保存");
        let done = pick(&rt, &screen, "１");
        assert!(done.contains("保存したよ"), "{done}");
        let resumed = next_line(&rt, &done);
        assert!(resumed.contains("探そう"), "{resumed}");

        to_line(&rt, next_line(&rt, &resumed), "二人のどこかを押して");
        let corridor = find_key(&rt);
        pick(&rt, &corridor, "寄り道して帰る");
        assert_eq!(save_var(&rt, "スロット好感度"), "2");

        let load_screen = pick(&rt, &open_menu(&rt), "読込");
        assert!(load_screen.contains("放課後"), "{load_screen}");
        let back = pick(&rt, &load_screen, "１");
        assert!(back.contains("\\![sound,loop,sound/day.ogg]"), "{back}");
        let line = next_line(&rt, &back);
        assert!(line.contains("探そう"), "{line}");
        assert!(line.contains("\\x\\![raise,OnPlayNext,"), "{line}");
        assert_eq!(save_var(&rt, "スロット好感度"), "1");
        assert_eq!(play_state(&rt).mode, "演劇");
    });
}

/// トークの走り方のボタンでタイトルへ戻り、手伝う道で `＊廊下` の選択肢 2 まで進める
fn next_lap_to_corridor(rt: &PastaLuaRuntime) -> String {
    let c1 = to_choice(rt, pick(rt, &open_menu(rt), "はじめから"));
    to_line(rt, pick(rt, &c1, "いっしょに探す"), "二人のどこかを押して");
    find_key(rt)
}

/// メニューの設定画面で既読スキップモードを入にし、演劇再開の出し直しの 1 本（押さずに進む形）を返す
fn skip_read_from_menu(rt: &PastaLuaRuntime) -> String {
    let ways = pick(rt, &open_menu(rt), "設定");
    let notice = pick(rt, &ways, "既読スキップを入にする");
    let resumed = next_line(rt, &notice);
    assert!(
        !resumed.contains("\\x") && resumed.contains("\\__v\\![raise,OnPlayNext,"),
        "出し直しの 1 本がクリックを待った:\n{resumed}"
    );
    assert_eq!(save_var(rt, "既読スキップモード"), "入", "{resumed}");
    resumed
}

#[test]
fn second_lap_read_skip_stops_at_unread_straight_branch() {
    watchdog("2 周目の既読スキップ", SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        to_search(&rt, "いっしょに探す");
        let corridor = find_key(&rt);
        let ending = to_line(&rt, pick(&rt, &corridor, "寄り道して帰る"), ENDING_A);
        to_afterword(&rt, ending);

        let corridor = next_lap_to_corridor(&rt);
        let detour = pick(&rt, &corridor, "寄り道して帰る");
        assert!(detour.contains("クレープ食べていこう"), "{detour}");
        let read = next_line(&rt, &skip_read_from_menu(&rt));
        assert!(read.contains("駅前の店"), "{read}");
        assert!(
            read.starts_with("\\_q") && !read.contains("\\x"),
            "既読の行で止まった:\n{read}"
        );
        assert_eq!(save_var(&rt, "既読スキップモード"), "入");
        to_afterword(&rt, to_line(&rt, read, ENDING_A));

        let corridor = next_lap_to_corridor(&rt);
        let straight = pick(&rt, &corridor, "まっすぐ帰る");
        assert!(straight.contains("まっすぐ帰ろう"), "{straight}");
        let unread = next_line(&rt, &skip_read_from_menu(&rt));
        assert!(unread.contains("暗くなる前に"), "{unread}");
        assert!(
            !unread.starts_with("\\_q") && unread.contains("\\x\\![raise,OnPlayNext,"),
            "未読の行で止まらない:\n{unread}"
        );
        assert_eq!(save_var(&rt, "既読スキップモード"), "切");
    });
}

#[test]
fn second_lap_read_skip_from_menu_runs_to_choice_without_clicks() {
    watchdog("メニューからの既読スキップ", SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        to_search(&rt, "いっしょに探す");
        let corridor = find_key(&rt);
        let ending = to_line(&rt, pick(&rt, &corridor, "寄り道して帰る"), ENDING_A);
        to_afterword(&rt, ending);

        let first = pick(&rt, &open_menu(&rt), "はじめから");
        assert!(first.contains("\\x\\![raise,OnPlayNext,"), "{first}");
        let mut cur = skip_read_from_menu(&rt);
        let mut skipped = 0;
        while choices(&cur).is_empty() {
            assert!(!cur.contains("\\x"), "既読の行で止まった:\n{cur}");
            cur = next_line(&rt, &cur);
            skipped += 1;
            assert!(skipped < 10, "選択肢に着かない:\n{cur}");
        }
        assert!(skipped >= 2, "飛ばした行が少ない: {skipped}");
        assert_eq!(save_var(&rt, "既読スキップモード"), "入");
    });
}

#[test]
fn read_skip_from_menu_survives_press_on_notice_line() {
    watchdog("知らせの行を押して進める", SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        to_search(&rt, "いっしょに探す");
        let corridor = find_key(&rt);
        let ending = to_line(&rt, pick(&rt, &corridor, "寄り道して帰る"), ENDING_A);
        to_afterword(&rt, ending);

        let mut title = open_menu(&rt);
        for by_key in [false, true] {
            pick(&rt, &title, "はじめから");
            let ways = pick(&rt, &open_menu(&rt), "設定");
            let notice = pick(&rt, &ways, "既読スキップを入にする");
            assert!(notice.contains("既読スキップを入にしたよ"), "{notice}");
            let mut cur = if by_key {
                value(&rt, "OnKeyPress", &["Return", "13"])
            } else {
                value_of(&click(&rt, "0", "Body"))
            };
            assert_eq!(save_var(&rt, "既読スキップモード"), "入", "{cur}");
            let mut skipped = 0;
            while choices(&cur).is_empty() {
                assert!(!cur.contains("\\x"), "既読の行で止まった:\n{cur}");
                cur = next_line(&rt, &cur);
                skipped += 1;
                assert!(skipped < 10, "選択肢に着かない:\n{cur}");
            }
            assert!(skipped >= 2, "飛ばした行が少ない: {skipped}");
            // 選択肢で待っている演劇を、メニューからタイトルへ戻して捨てる
            title = pick(&rt, &open_menu(&rt), "タイトルへ");
        }
    });
}

/// 既読スキップの形の 1 本か（字を一度に出し、クリックを待たない）
fn assert_skipped(script: &str) {
    assert!(
        script.contains("\\_q") && !script.contains("\\x"),
        "既読の行で止まった:\n{script}"
    );
}

/// 既読スキップの形の 1 本を押さずに進め、選択肢の 1 本を返す
fn skip_to_choice(rt: &PastaLuaRuntime, mut cur: String) -> String {
    for _ in 0..10 {
        if !choices(&cur).is_empty() {
            return cur;
        }
        assert_skipped(&cur);
        cur = next_line(rt, &cur);
    }
    panic!("選択肢に着かない:\n{cur}")
}

/// 結末 A と結末 B を読んだ後の 3 周目を、メニューからの既読スキップで `＊廊下` の選択肢 2 まで進める
fn third_lap_skip_to_corridor(rt: &PastaLuaRuntime) -> String {
    to_search(rt, "いっしょに探す");
    let corridor = find_key(rt);
    let ending = to_line(rt, pick(rt, &corridor, "寄り道して帰る"), ENDING_A);
    to_afterword(rt, ending);
    let corridor = next_lap_to_corridor(rt);
    let ending = to_line(rt, pick(rt, &corridor, "まっすぐ帰る"), ENDING_B);
    to_afterword(rt, ending);

    pick(rt, &open_menu(rt), "はじめから");
    let c1 = skip_to_choice(rt, skip_read_from_menu(rt));
    assert_eq!(save_var(rt, "既読スキップモード"), "入", "{c1}");

    let mut cur = pick(rt, &c1, "いっしょに探す");
    assert!(cur.contains("いいよ、"), "{cur}");
    for _ in 0..10 {
        assert_skipped(&cur);
        if cur.contains("二人のどこかを押して") {
            break;
        }
        cur = next_line(rt, &cur);
    }
    // 促す 1 本は押さずに進み、場面の終わりで読み手が人物を押すのを待つ
    let id = next_id(&cur).expect("促す 1 本の OnPlayNext");
    let ended = request(rt, "OnPlayNext", &[&id]);
    assert!(is_no_content(&ended), "{ended}");
    let found = value_of(&click(rt, "1", "Body"));
    assert!(found.contains("さっき昇降口で拾った"), "{found}");
    assert_eq!(save_var(rt, "既読スキップモード"), "入", "{found}");
    let corridor = skip_to_choice(rt, found);
    assert_eq!(save_var(rt, "既読スキップモード"), "入", "{corridor}");
    corridor
}

#[test]
fn third_lap_read_skip_keeps_skipping_after_read_choices() {
    watchdog("3 周目の既読の選択肢", SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        let corridor = third_lap_skip_to_corridor(&rt);
        let mut cur = pick(&rt, &corridor, "寄り道して帰る");
        assert!(cur.contains("クレープ食べていこう"), "{cur}");
        for _ in 0..10 {
            if cur.contains("最後まで読んでくれて") {
                break;
            }
            assert_skipped(&cur);
            cur = next_line(&rt, &cur);
        }
        assert!(cur.contains("最後まで読んでくれて"), "{cur}");
        assert_eq!(play_state(&rt).mode, "トーク");
    });
}

#[test]
fn third_lap_read_skip_stops_at_unread_line_after_choice() {
    watchdog("3 周目の未読の選択肢", SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        let corridor = third_lap_skip_to_corridor(&rt);
        let unread = pick(&rt, &corridor, "お礼をねだる");
        assert!(unread.contains("今度クレープおごるね"), "{unread}");
        assert!(
            !unread.starts_with("\\_q") && unread.contains("\\x\\![raise,OnPlayNext,"),
            "未読の行で止まらない:\n{unread}"
        );
        assert_eq!(save_var(&rt, "既読スキップモード"), "切");
    });
}

#[test]
fn auto_from_menu_resumes_with_timed_wait() {
    watchdog("メニューからのオート", SECS, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        let first = start(&rt);
        assert!(!first.contains("timerraise"), "{first}");
        let ways = pick(&rt, &open_menu(&rt), "設定");
        let notice = pick(&rt, &ways, "オートにする");
        let resumed = next_line(&rt, &notice);
        assert!(
            resumed.contains("\\__v\\![timerraise,3000,1,OnPlayNext,"),
            "出し直しの 1 本が時間で進まない:\n{resumed}"
        );
        let next = next_line(&rt, &resumed);
        assert!(next.contains("\\![timerraise,3000,1,OnPlayNext,"), "{next}");
    });
}
