//! hello-novel のいつもの反応の絞り込みと、閉じる時・切り替える時の挨拶

mod novel_common;

use novel_common::*;
use pasta_lua::PastaLuaRuntime;

// 台詞の一部。読点の後ろにはウェイトが入るので、読点をまたがない
const CLICK_GIRL: &str = "なあに";
const CLICK_BOY: &str = "ぼくを呼んだ";
const POKE_GIRL: &str = "つつかないで";
const POKE_BOY: &str = "くすぐったいよ";
const TALK_PLAIN: &str = "また読む";
const TALK_ENDING_A: &str = "鍵が見つかって";
const TALK_ENDING_B: &str = "あっさり";
const FAREWELL: &str = "またね";
const CHANGING: &str = "また会おうね";

/// 走らせ切れない時の上限（物語の 1 本の数より十分に多い）
const MAX_STEPS: usize = 60;

// OnMouseClick・OnMouseDoubleClick の Reference: x, y, ホイール, スコープ, 当たり判定, ボタン
const GIRL_NO_PART: [&str; 6] = ["0", "0", "0", "0", "", "0"];
const BOY_NO_PART: [&str; 6] = ["0", "0", "0", "1", "", "0"];
const GIRL_HEAD: [&str; 6] = ["0", "0", "0", "0", "Head", "0"];
const BOY_HEAD: [&str; 6] = ["0", "0", "0", "1", "Head", "0"];
const BOY_BODY: [&str; 6] = ["0", "0", "0", "1", "Body", "0"];
const MENU_BUTTON: [&str; 6] = ["0", "0", "0", "2", "Menu", "0"];
const ESCAPE: [&str; 2] = ["escape", "27"];
// 右クリックはベースウェアのいつものメニューの役
const RIGHT_CLICKS: [[&str; 6]; 3] = [
    ["0", "0", "0", "0", "", "1"],
    ["0", "0", "0", "1", "", "1"],
    ["0", "0", "0", "2", "Menu", "1"],
];

fn title_labels(script: &str) -> Vec<String> {
    choices(script).into_iter().map(|c| c.label).collect()
}

fn assert_title(script: &str, what: &str) {
    assert!(
        title_labels(script).iter().any(|l| l == "はじめから"),
        "{what}: タイトルの 1 本を期待した:\n{script}"
    );
}

/// 応答が 204 か、200 でも台詞 line を含まない
fn assert_lacks(response: &str, line: &str, what: &str) {
    assert!(
        is_no_content(response) || !value_of(response).contains(line),
        "{what}: `{line}` を返してはいけない:\n{response}"
    );
}

/// トークの走り方の間の右クリックが、一言もタイトルも返さない
fn assert_right_clicks_ignored(rt: &PastaLuaRuntime) {
    for refs in RIGHT_CLICKS {
        let r = request(rt, "OnMouseClick", &refs);
        let what = format!("トークの間の右クリック {refs:?}");
        assert_lacks(&r, CLICK_GIRL, &what);
        assert_lacks(&r, CLICK_BOY, &what);
        assert!(
            is_no_content(&r)
                || !title_labels(&value_of(&r))
                    .iter()
                    .any(|l| l == "はじめから"),
            "{what}: タイトルを返してはいけない:\n{r}"
        );
    }
}

/// タイトルから「はじめから」を選び、演劇の 1 本目を返す
fn start_story(rt: &PastaLuaRuntime) -> String {
    let title = value(rt, "OnBoot", &[]);
    let first = value_of(&choose(rt, &title, "はじめから"));
    assert_eq!(play_state(rt).mode, "演劇", "はじめからの後:\n{first}");
    first
}

/// タイトルから「デスクトップで過ごす」を選び、トークの走り方にする
fn enter_desktop(rt: &PastaLuaRuntime, title: &str) {
    choose(rt, title, "デスクトップで過ごす");
    assert_eq!(play_state(rt).mode, "トーク");
}

/// 続きの ID を OnPlayNext で送り続け、done が真の 1 本を返す
fn play_until(
    rt: &PastaLuaRuntime,
    start: String,
    what: &str,
    done: impl Fn(&str) -> bool,
) -> String {
    let mut script = start;
    for _ in 0..MAX_STEPS {
        if done(&script) {
            return script;
        }
        let id = next_id(&script)
            .unwrap_or_else(|| panic!("{what}: 着く前に続きの ID が無くなった:\n{script}"));
        script = value(rt, "OnPlayNext", &[&id]);
    }
    panic!("{what}: {MAX_STEPS} 本のうちに着かない（最後の 1 本:\n{script}）")
}

/// 物語を結末まで読み、あとがきの後のトークの走り方にする。ending_a なら好感度 2 の道
fn read_to_ending(rt: &PastaLuaRuntime, ending_a: bool) {
    let first = start_story(rt);
    let has = |label: &'static str| move |s: &str| choices(s).iter().any(|c| c.label == label);
    let ask = play_until(rt, first, "放課後の選択肢", has("いっしょに探す"));
    let search = value_of(&choose(
        rt,
        &ask,
        if ending_a {
            "いっしょに探す"
        } else {
            "今日は急いでいる"
        },
    ));
    let search = play_until(rt, search, "鍵さがしの待つ行", |s| {
        s.contains("押して")
    });
    assert!(
        next_id(&search).is_some(),
        "鍵さがしの待つ行が待っていない:\n{search}"
    );
    let found = value(rt, "OnMouseClick", &BOY_BODY);
    let corridor = play_until(rt, found, "廊下の選択肢", has("まっすぐ帰る"));
    let ending = if ending_a {
        value_of(&choose(rt, &corridor, "寄り道して帰る"))
    } else {
        value(rt, "OnChoiceTimeout", &[])
    };
    play_until(rt, ending, "あとがき", |s| s.contains("別の結末も"));
    assert_eq!(play_state(rt).mode, "トーク", "あとがきの後");
}

#[test]
fn stage_lines_refuse_desktop_reactions() {
    watchdog("演劇の間のいつもの反応", 30, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        let first = start_story(&rt);
        let id = next_id(&first).expect("演劇の 1 本目が待っていない");

        let talk = request(&rt, "OnTalk", &["0", "0"]);
        assert_lacks(&talk, TALK_PLAIN, "演劇の間の OnTalk");
        for refs in [GIRL_NO_PART, BOY_NO_PART, GIRL_HEAD, BOY_HEAD] {
            let poke = request(&rt, "OnMouseDoubleClick", &refs);
            assert_lacks(
                &poke,
                POKE_GIRL,
                &format!("演劇の間の OnMouseDoubleClick {refs:?}"),
            );
            assert_lacks(
                &poke,
                POKE_BOY,
                &format!("演劇の間の OnMouseDoubleClick {refs:?}"),
            );
        }
        assert_eq!(play_state(&rt).mode, "演劇");

        let next = value(&rt, "OnMouseClick", &GIRL_NO_PART);
        assert!(
            !next.contains(CLICK_GIRL),
            "演劇の間の左クリックで一言が出た:\n{next}"
        );
        let second = next_id(&next)
            .unwrap_or_else(|| panic!("左クリックの応答が演劇の次の行でない:\n{next}"));
        assert_ne!(second, id, "左クリックで行が進まない:\n{next}");

        let next = value(&rt, "OnMouseClick", &BOY_NO_PART);
        assert!(
            !next.contains(CLICK_BOY),
            "演劇の間の左クリックで一言が出た:\n{next}"
        );
        assert!(
            next_id(&next).is_some_and(|n| n != second),
            "男の子の左クリックで行が進まない:\n{next}"
        );
        assert_eq!(play_state(&rt).mode, "演劇");
    });
}

#[test]
fn talk_mode_returns_desktop_reactions_and_random_talk() {
    watchdog("トークの間のいつもの反応", 30, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        enter_desktop(&rt, &value(&rt, "OnBoot", &[]));

        let cases: [(&str, &[&str], &str, &str); 6] = [
            ("OnMouseClick", &GIRL_NO_PART, CLICK_GIRL, "\\s[0]"),
            ("OnMouseClick", &BOY_NO_PART, CLICK_BOY, "\\s[11]"),
            ("OnMouseDoubleClick", &GIRL_NO_PART, POKE_GIRL, "\\s[3]"),
            ("OnMouseDoubleClick", &GIRL_HEAD, POKE_GIRL, "\\s[3]"),
            ("OnMouseDoubleClick", &BOY_NO_PART, POKE_BOY, "\\s[15]"),
            ("OnMouseDoubleClick", &BOY_HEAD, POKE_BOY, "\\s[15]"),
        ];
        for (id, refs, line, surface) in cases {
            let v = value(&rt, id, refs);
            assert!(
                v.contains(line) && v.contains(surface),
                "{id} {refs:?}: `{line}` と `{surface}` を期待した:\n{v}"
            );
            assert!(
                !v.contains("OnPlayNext"),
                "{id} {refs:?}: トークの 1 本が待っている:\n{v}"
            );
            assert_eq!(play_state(&rt).mode, "トーク", "{id} {refs:?} の後");
        }

        let talk = value(&rt, "OnTalk", &["0", "0"]);
        assert!(
            talk.contains(TALK_PLAIN),
            "ランダムトークを期待した:\n{talk}"
        );
        assert!(!talk.contains(TALK_ENDING_A) && !talk.contains(TALK_ENDING_B));
        let title = value_of(&choose(&rt, &talk, "読む"));
        assert_title(&title, "ランダムトークの「読む」");
    });
}

#[test]
fn talk_mode_right_click_is_left_to_the_baseware() {
    watchdog("トークの間の右クリック", 30, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        enter_desktop(&rt, &value(&rt, "OnBoot", &[]));
        assert_right_clicks_ignored(&rt);
        assert_eq!(play_state(&rt).mode, "トーク");
    });
}

#[test]
fn talk_mode_menu_entries_always_open_title() {
    watchdog("トークの間のボタンと Escape", 30, || {
        let dir = novel_master_copy();
        let rt = load(dir.path());
        let mut title = value(&rt, "OnBoot", &[]);
        for i in 0..10 {
            for (id, refs) in [
                ("OnMouseClick", &MENU_BUTTON[..]),
                ("OnKeyPress", &ESCAPE[..]),
            ] {
                enter_desktop(&rt, &title);
                title = value(&rt, id, refs);
                assert_title(&title, &format!("トークの間の {id} {i} 回目"));
                assert!(!title.contains(CLICK_GIRL) && !title.contains(CLICK_BOY));
                assert_eq!(play_state(&rt).mode, "設定");
            }
        }
    });
}

#[test]
fn random_talk_can_tell_the_seen_ending() {
    for (ending_a, line, other) in [
        (true, TALK_ENDING_A, TALK_ENDING_B),
        (false, TALK_ENDING_B, TALK_ENDING_A),
    ] {
        watchdog(
            &format!("見た結末のランダムトーク（A={ending_a}）"),
            30,
            move || {
                let dir = novel_master_copy();
                let rt = load(dir.path());
                read_to_ending(&rt, ending_a);
                let talks: Vec<String> =
                    (0..20).map(|_| value(&rt, "OnTalk", &["0", "0"])).collect();
                assert!(
                    talks.iter().all(|t| t.contains(line)),
                    "見た結末の会話は優先 1 なので毎回 `{line}` を期待した:\n{talks:#?}"
                );
                assert!(
                    talks.iter().all(|t| !t.contains(other)),
                    "見ていない結末を話した:\n{talks:#?}"
                );
            },
        );
    }
}

type Setup = fn(&PastaLuaRuntime);

const MODES: [(&str, Setup); 3] = [
    ("演劇", |rt| {
        start_story(rt);
    }),
    ("トーク", |rt| {
        enter_desktop(rt, &value(rt, "OnBoot", &[]))
    }),
    ("設定", |rt| {
        value(rt, "OnBoot", &[]);
    }),
];

#[test]
fn close_and_ghost_changing_say_goodbye_in_every_mode() {
    for (mode, setup) in MODES {
        watchdog(
            &format!("{mode} の間の閉じる時と切り替える時"),
            30,
            move || {
                let dir = novel_master_copy();
                let rt = load(dir.path());
                setup(&rt);
                assert_eq!(play_state(&rt).mode, mode);
                let bye = value(&rt, "OnClose", &["user"]);
                let said = bye.find(FAREWELL);
                let close = bye.find("\\_w[1500]\\-");
                assert!(
                    matches!((said, close), (Some(s), Some(c)) if s < c && !bye[s..c].contains("\\x")),
                    "{mode} の OnClose: 挨拶の後にクリックを待たず \\_w[1500]\\- を同じ 1 本に期待した:\n{bye}"
                );

                let dir = novel_master_copy();
                let rt = load(dir.path());
                setup(&rt);
                let changing = value(&rt, "OnGhostChanging", &["hello-pasta", "manual"]);
                assert!(
                    changing.contains(CHANGING),
                    "{mode} の OnGhostChanging: 挨拶を期待した:\n{changing}"
                );
            },
        );
    }
}
