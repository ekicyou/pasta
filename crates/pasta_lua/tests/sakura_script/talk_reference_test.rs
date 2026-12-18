//! `talk_to_script` の出力と書き戻した列の状態を、置き物の写しと比べる。
//!
//! 写しを作り直すのは `PASTA_TALK_REFERENCE_REGEN=1` を付けて走らせたときだけ。
//! 台詞の変換の出力は変えない約束なので、ふだんは作り直さない。

use mlua::{Lua, LuaSerdeExt, Table, Value};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const REGEN_ENV: &str = "PASTA_TALK_REFERENCE_REGEN";
const SEED: u64 = 0x7a1c_2026_1218_0001;
const ROUNDS: usize = 4;
// 写しの中で行末の待ちの出所を見分けられるよう、ほかの待ちと重ならない値にする。
const COMMA_EOL: i64 = 830;
const LEADER_EOL: i64 = 670;

#[derive(Serialize, Deserialize, Default, Clone)]
struct Actor {
    #[serde(skip_serializing_if = "Option::is_none")]
    script_wait_normal: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    script_wait_period: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    script_wait_comma: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    script_wait_strong: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    script_wait_leader: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    script_wait_normal_eol: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    script_wait_period_eol: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    script_wait_comma_eol: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    script_wait_strong_eol: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    script_wait_leader_eol: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    budoux: Option<Vec<i64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    budoux_newlines: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    budoux_jump: Option<Vec<i64>>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
struct Column {
    line: i64,
    width: i64,
    jump: bool,
}

#[derive(Serialize, Deserialize, Clone)]
struct LineEnd {
    pos: i64,
    author_wait: bool,
}

#[derive(Serialize, Deserialize, Clone)]
struct Case {
    name: String,
    text: String,
    no_wait: bool,
    output: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    actor: Option<Actor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    column: Option<Column>,
    #[serde(skip_serializing_if = "Option::is_none")]
    line_ends: Option<Vec<LineEnd>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    column_out: Option<Column>,
}

#[derive(Serialize, Deserialize)]
struct Fixture {
    case: Vec<Case>,
}

/// x86 と x64 で同じ並びを出す乱数（splitmix64）。
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

const HIRAGANA: &str = "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわをんっゃぃ";
const KANJI: &str = "雨空今日天気帽子服何思気";
const ASCII: &str = "abcXYZ019 .,!?-";
const PUNCT: &[&str] = &[
    "。", "、", "！", "？", "…", "‥", "・", "「", "」", "（", "）", "ー", "～", "，", "．",
];
const COMBINING: &[&str] = &["か\u{3099}", "e\u{301}", "は\u{309a}", "a\u{300}\u{301}"];
const EMOJI: &[&str] = &["👨\u{200d}👩\u{200d}👧", "👍🏽", "🇯🇵", "❤\u{fe0f}", "😀"];
const TAGS: &[&str] = &[
    r"\s[5]",
    r"\_w[300]",
    r"\w5",
    r"\n",
    r"\n[150]",
    r"\h",
    r"\u",
    r"\c",
    r"\x",
    r"\p[2]",
    r"\_q",
    r"\_l[10,20]",
    r"\f[color,255,0,128]",
    r"\![bind,帽子,麦わら,1]",
    r#"\![raise,"a,b",c]"#,
    r"\e",
];
const ESCAPES: &[&str] = &[r"\\", r"\%"];
const ENCLOSURES: &[&str] = &[
    r"\_?abc\_?",
    r"\_!x\_!",
    r"\_?\_?",
    r"\_?[x]",
    r"\_u[0x3042]",
    r"\_m[0x41]",
    r"\&[amp]",
];
const LONE_BACKSLASH: &[&str] = &["\\", "\\[", "\\ ", "\\あ", "\\_", "\\s[", "\\_?unclosed"];
const CUE_SLOT: &[&str] = &["\\![\u{1f}cue,3]", "\\![\u{1f}cue,12]"];
/// 集合の字で始まり結合文字が続くクラスタ（先頭のコードポイントで引く）と、2 つの集合に入る `･`・半角の集合の字。
const SET_CLUSTERS: &[&str] = &[
    "。\u{3099}",
    "！\u{fe0f}",
    "）\u{301}",
    "、\u{309a}",
    "･",
    "｡",
    "､",
    "ｰ",
    "ﾞ",
    "ﾟ",
];

fn take_chars(rng: &mut Rng, pool: &str, max: usize) -> String {
    let chars: Vec<char> = pool.chars().collect();
    (0..1 + rng.below(max))
        .map(|_| chars[rng.below(chars.len())])
        .collect()
}

/// 字の種類を混ぜた台詞を 1 つ作る。改行文字は入れない（置き物の書式を 1 行に保つ）。
pub(crate) fn gen_text(rng: &mut Rng) -> String {
    let mut s = String::new();
    for _ in 0..1 + rng.below(12) {
        match rng.below(12) {
            0 | 1 => s.push_str(&take_chars(rng, HIRAGANA, 6)),
            2 => s.push_str(&take_chars(rng, KANJI, 3)),
            3 => s.push_str(&take_chars(rng, ASCII, 5)),
            4 => s.push_str(rng.pick(PUNCT)),
            5 => s.push_str(rng.pick(COMBINING)),
            6 => s.push_str(rng.pick(EMOJI)),
            7 => s.push_str(rng.pick(TAGS)),
            8 => s.push_str(rng.pick(ESCAPES)),
            9 => s.push_str(rng.pick(ENCLOSURES)),
            10 => s.push_str(rng.pick(SET_CLUSTERS)),
            _ => s.push_str(if rng.below(2) == 0 {
                rng.pick(LONE_BACKSLASH)
            } else {
                rng.pick(CUE_SLOT)
            }),
        }
    }
    s
}

fn actor_presets() -> Vec<(&'static str, Option<Actor>)> {
    vec![
        ("nil", None),
        (
            "waits",
            Some(Actor {
                script_wait_normal: Some(90),
                script_wait_period: Some(1200),
                script_wait_comma: Some(600),
                script_wait_strong: Some(750),
                script_wait_leader: Some(300),
                script_wait_comma_eol: Some(COMMA_EOL),
                script_wait_strong_eol: Some(1200),
                script_wait_leader_eol: Some(LEADER_EOL),
                ..Default::default()
            }),
        ),
        (
            "budoux",
            Some(Actor {
                budoux: Some(vec![24]),
                ..Default::default()
            }),
        ),
        (
            "budoux_jump",
            Some(Actor {
                script_wait_normal: Some(60),
                budoux: Some(vec![16, 24]),
                budoux_newlines: Some(1.5),
                budoux_jump: Some(vec![10, 30]),
                ..Default::default()
            }),
        ),
        (
            "budoux_eol",
            Some(Actor {
                script_wait_normal_eol: Some(500),
                script_wait_period_eol: Some(1500),
                budoux: Some(vec![30]),
                budoux_newlines: Some(1.0),
                ..Default::default()
            }),
        ),
    ]
}

fn gen_line_ends(rng: &mut Rng, mode: usize, text: &str) -> Option<Vec<LineEnd>> {
    match mode {
        0 => None,
        1 => Some(Vec::new()),
        _ => {
            let ends: Vec<i64> = text
                .char_indices()
                .map(|(i, c)| (i + c.len_utf8()) as i64)
                .collect();
            let mut v: Vec<LineEnd> = (0..1 + rng.below(2))
                .map(|_| LineEnd {
                    pos: ends[rng.below(ends.len())],
                    author_wait: mode == 3,
                })
                .collect();
            if rng.below(4) == 0 {
                v.push(LineEnd {
                    pos: text.len() as i64 + 5,
                    author_wait: false,
                });
            }
            v.sort_by_key(|e| e.pos);
            Some(v)
        }
    }
}

fn gen_column(rng: &mut Rng, mode: usize) -> Option<Column> {
    match mode {
        0 => None,
        1 => Some(Column {
            line: 2,
            width: rng.below(40) as i64,
            jump: false,
        }),
        _ => Some(Column {
            line: 1,
            width: rng.below(40) as i64,
            jump: true,
        }),
    }
}

/// 組み立ての時間の計測（`sakura_build_speed_test.rs`）が 1 回の組み立てで渡す 8 つの台詞。
fn speed_probe_cases() -> Vec<Case> {
    let probe = [
        (
            "こんにちは。きょうはとてもいいてんきですね。",
            (1, 0),
            vec![],
        ),
        (r"\![bind,帽子,麦わら,1]", (1, 44), vec![]),
        ("帽子をかえてみました。", (1, 44), vec![33]),
        (
            r"似合っとるな。\cところで、きょうは何するんや？",
            (1, 0),
            vec![68],
        ),
        (r"\![bind,服,シャツ,0]\![bind,服,上着,1]", (1, 66), vec![]),
        ("おでかけしようかと思って。", (2, 0), vec![39]),
        ("ほな、気ぃつけてな。", (2, 0), vec![30]),
        ("いってきます！", (3, 0), vec![21]),
    ];
    probe
        .into_iter()
        .enumerate()
        .map(|(i, (text, (line, width), ends))| Case {
            name: format!("speed_probe_{i}"),
            text: text.to_string(),
            no_wait: false,
            output: String::new(),
            actor: Some(Actor::default()),
            column: Some(Column {
                line,
                width,
                jump: false,
            }),
            line_ends: Some(
                ends.into_iter()
                    .map(|pos| LineEnd {
                        pos,
                        author_wait: false,
                    })
                    .collect(),
            ),
            column_out: None,
        })
        .collect()
}

fn plain_case(name: String, text: String, actor: Option<Actor>) -> Case {
    Case {
        name,
        text,
        no_wait: false,
        output: String::new(),
        actor,
        column: None,
        line_ends: None,
        column_out: None,
    }
}

/// 乱数では当たりにくい組み合わせを必ず入れる。
/// 集合の字のクラスタと行末の待ち、`jump = false` から `\_l[…]` で飛ぶ budoux_jump。
fn targeted_cases(rng: &mut Rng, actors: &[(&str, Option<Actor>)]) -> Vec<Case> {
    let preset = |name: &str| actors.iter().find(|(n, _)| *n == name).unwrap().1.clone();
    let waits = preset("waits");
    let jump_actor = preset("budoux_jump");
    let mut cases = Vec::new();
    for (i, c) in SET_CLUSTERS
        .iter()
        .chain(&["、", "，", "…", "‥", "・"])
        .enumerate()
    {
        let text = format!("{c}い{c}");
        let first_end = c.len() as i64;
        for author_wait in [false, true] {
            let mut case = plain_case(
                format!("set_cluster_{i}_aw{}", u8::from(author_wait)),
                text.clone(),
                waits.clone(),
            );
            case.line_ends = Some(vec![
                LineEnd {
                    pos: first_end,
                    author_wait,
                },
                LineEnd {
                    pos: text.len() as i64,
                    author_wait: false,
                },
            ]);
            cases.push(case);
        }
    }
    for i in 0..8 {
        let text = format!(
            r"{}\_l[10,20]{}",
            take_chars(rng, HIRAGANA, 30),
            take_chars(rng, HIRAGANA, 40)
        );
        let mut case = plain_case(format!("jump_from_false_{i}"), text, jump_actor.clone());
        case.column = Some(Column {
            line: 1 + (i % 2) as i64,
            width: rng.below(40) as i64,
            jump: false,
        });
        cases.push(case);
    }
    cases
}

fn gen_inputs() -> Vec<Case> {
    let mut rng = Rng::new(SEED);
    let actors = actor_presets();
    let mut cases = speed_probe_cases();
    cases.extend(targeted_cases(&mut rng, &actors));
    for round in 0..ROUNDS {
        for (actor_name, actor) in &actors {
            for col_mode in 0..3 {
                for le_mode in 0..4 {
                    for no_wait in [false, true] {
                        let text = gen_text(&mut rng);
                        cases.push(Case {
                            name: format!(
                                "r{round}_{actor_name}_col{col_mode}_le{le_mode}_nw{}",
                                u8::from(no_wait)
                            ),
                            line_ends: gen_line_ends(&mut rng, le_mode, &text),
                            column: gen_column(&mut rng, col_mode),
                            text,
                            no_wait,
                            output: String::new(),
                            actor: actor.clone(),
                            column_out: None,
                        });
                    }
                }
            }
        }
    }
    cases
}

/// 今の `talk_to_script` で 1 件を走らせ、出力と書き戻した列の状態を返す。
fn run_case(lua: &Lua, f: &mlua::Function, c: &Case) -> mlua::Result<(String, Option<Column>)> {
    let actor = match &c.actor {
        Some(a) => lua.to_value(a)?,
        None => Value::Nil,
    };
    let column = match c.column {
        Some(col) => {
            let t = lua.create_table()?;
            t.set("line", col.line)?;
            t.set("width", col.width)?;
            t.set("jump", col.jump)?;
            Some(t)
        }
        None => None,
    };
    let line_ends = match &c.line_ends {
        Some(v) => {
            let t = lua.create_table()?;
            for e in v {
                let item = lua.create_table()?;
                item.set("pos", e.pos)?;
                item.set("author_wait", e.author_wait)?;
                t.push(item)?;
            }
            Value::Table(t)
        }
        None => Value::Nil,
    };
    let opts = if c.no_wait {
        let t = lua.create_table()?;
        t.set("no_wait", true)?;
        Some(t)
    } else {
        None
    };
    let out: String = f.call((actor, c.text.as_str(), column.clone(), line_ends, opts))?;
    let column_out = column
        .map(|t: Table| {
            Ok::<_, mlua::Error>(Column {
                line: t.get("line")?,
                width: t.get("width")?,
                jump: t.get("jump")?,
            })
        })
        .transpose()?;
    Ok((out, column_out))
}

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/talk_reference/cases.toml")
}

fn talk_to_script(lua: &Lua) -> mlua::Function {
    let module = pasta_lua::sakura_script::register(lua, None).unwrap();
    module.get("talk_to_script").unwrap()
}

#[test]
fn talk_to_script_は置き物の写しと同じ出力と列の状態を返す() {
    let lua = Lua::new();
    let f = talk_to_script(&lua);
    let path = fixture_path();

    if std::env::var(REGEN_ENV).as_deref() == Ok("1") {
        let mut cases = gen_inputs();
        for c in &mut cases {
            let (out, col) = run_case(&lua, &f, c).unwrap();
            c.output = out;
            c.column_out = col;
        }
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, toml::to_string(&Fixture { case: cases }).unwrap()).unwrap();
    }

    let src = std::fs::read_to_string(&path).expect("置き物の写しがある");
    let fixture: Fixture = toml::from_str(&src).unwrap();
    assert!(fixture.case.len() >= 300, "{} 件", fixture.case.len());
    assert!(fixture.case.iter().any(|c| c.name == "speed_probe_7"));
    for cluster in SET_CLUSTERS {
        assert!(
            fixture.case.iter().any(|c| c.text.contains(cluster)),
            "{cluster:?} を含む台詞が無い"
        );
    }
    for wait in [COMMA_EOL, LEADER_EOL] {
        let tag = format!(r"\_w[{}]", wait - 50);
        assert!(
            fixture.case.iter().any(|c| c.output.contains(&tag)),
            "行末の待ち {tag} が出ていない"
        );
    }
    let jumps = fixture
        .case
        .iter()
        .filter(|c| {
            c.actor.as_ref().is_some_and(|a| a.budoux_jump.is_some())
                && c.column.is_some_and(|col| !col.jump)
                && c.column_out.is_some_and(|col| col.jump)
        })
        .count();
    assert!(jumps >= 1, "jump が false から true になる件が無い");

    let diffs: Vec<String> = fixture
        .case
        .iter()
        .filter_map(|c| {
            let (out, col) = run_case(&lua, &f, c).unwrap();
            (out != c.output || col != c.column_out).then(|| {
                format!(
                    "{}: text={:?}\n  want {:?} {:?}\n  got  {:?} {:?}",
                    c.name, c.text, c.output, c.column_out, out, col
                )
            })
        })
        .collect();
    assert!(
        diffs.is_empty(),
        "{} 件が違う:\n{}",
        diffs.len(),
        diffs.join("\n")
    );
}
