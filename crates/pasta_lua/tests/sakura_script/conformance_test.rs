//! タグの読み取りの適合テスト
//!
//! 1 つの事例の表 `CASES` を、タグの読み取りを持つ 3 か所に通す。
//! - Rust: `Tokenizer::tokenize`（正。`SAKURA_TAG_PATTERN`）
//! - Lua: `pasta.shiori.appearance` の `tag_at`（写し）
//! - DSL: `grammar.pest` のアクション行（写し）
//!
//! 期待値は新しい規則で書く。3 つの読み取りが全事例を通る。

use mlua::prelude::*;
use pasta_dsl::parser::{Action, FileItem, LocalSceneItem, parse_str};
use pasta_lua::loader::TalkConfig;
use pasta_lua::sakura_script::tokenizer::{TokenKind, Tokenizer};
use std::path::PathBuf;

/// 単位の種別。連続する通常の文字は 1 つの `Text` にまとめる。
#[derive(Debug, Clone, Copy, PartialEq)]
enum K {
    Tag,
    Escape,
    Literal,
    Text,
}
use K::*;

/// DSL での扱い
#[derive(Debug, Clone, Copy, PartialEq)]
enum Dsl {
    /// 3 つの読み取りと同じ並び
    Same,
    /// パースエラー
    ParseError,
}

struct Case {
    input: &'static str,
    units: &'static [(K, &'static str)],
    dsl: Dsl,
}

const fn case(input: &'static str, units: &'static [(K, &'static str)], dsl: Dsl) -> Case {
    Case { input, units, dsl }
}

use Dsl::*;

#[rustfmt::skip]
const CASES: &[Case] = &[
    // 主な事例
    case(r"\nHello", &[(Tag, r"\n"), (Text, "Hello")], Same),
    case(r"\w9OK", &[(Tag, r"\w9"), (Text, "OK")], Same),
    case(r"\w0", &[(Tag, r"\w"), (Text, "0")], Same),
    case(r"\s12", &[(Tag, r"\s1"), (Text, "2")], Same),
    case(r"\_w[100]", &[(Tag, r"\_w[100]")], Same),
    case(r"\__w[1]", &[(Tag, r"\__w[1]")], Same),
    case(r#"\![raise,X,"a]b"]"#, &[(Tag, r#"\![raise,X,"a]b"]"#)], Same),
    case(r"\q[a\]b,X]", &[(Tag, r"\q[a\]b,X]")], Same),
    case(r"\s[0", &[(Tag, r"\s"), (Text, "[0")], Same),
    case(r"\\", &[(Escape, r"\\")], Same),
    case(r"\%", &[(Escape, r"\%")], Same),
    case(r"\あ", &[(Text, r"\あ")], ParseError),
    case(r"あ\", &[(Text, r"あ\")], ParseError),
    case(r"\_?\s[1]\_?", &[(Literal, r"\_?\s[1]\_?")], Same),
    case(r"\_?abc", &[(Tag, r"\_?"), (Text, "abc")], Same),
    case(r"\-", &[(Tag, r"\-")], Same),
    case(r"\+", &[(Tag, r"\+")], Same),
    case(r"\*", &[(Tag, r"\*")], Same),
    case(r"\&[amp]", &[(Tag, r"\&[amp]")], Same),
    // その他の事例
    case(r"\s3[x]", &[(Tag, r"\s3"), (Text, "[x]")], Same),
    case(r"\_", &[(Text, r"\_")], ParseError),
    case(r"\n!?", &[(Tag, r"\n"), (Text, "!?")], Same),
    case(r"\_?\_?", &[(Literal, r"\_?\_?")], Same),
    // 引用（引数の先頭の `"` だけが引用を開く）
    case(r#"\q[5"x,OnX]"#, &[(Tag, r#"\q[5"x,OnX]"#)], Same),
    case(r#"\![raise,X,a"]b]"#, &[(Tag, r#"\![raise,X,a"]"#), (Text, "b]")], Same),
    case(r#"\q["a]b"c,X]z"#, &[(Tag, r#"\q["a]b"c,X]"#), (Text, "z")], Same),
    case(r#"\q[a\,"b]c"]"#, &[(Tag, r#"\q[a\,"b]"#), (Text, r#"c"]"#)], Same),
    case(r#"\![a,"b""c]d"]e"#, &[(Tag, r#"\![a,"b""c]d"]"#), (Text, "e")], Same),
    case(r#"\![call,ghost,"the ""Name"""]"#, &[(Tag, r#"\![call,ghost,"the ""Name"""]"#)], Same),
    case(r#"\q["abc,OnX]y"#, &[(Tag, r"\q"), (Text, r#"["abc,OnX]y"#)], Same),
    case(r#"\![a,"b""]"#, &[(Tag, r"\!"), (Text, r#"[a,"b""]"#)], Same),
    // `\_?` と `\_!` の混在（同じ印でだけ閉じる）
    case(r"\_?a\_!b\_?", &[(Literal, r"\_?a\_!b\_?")], Same),
    case(r"\_!a\_?b\_!c", &[(Literal, r"\_!a\_?b\_!"), (Text, "c")], Same),
    // エスケープ
    case(r"C:\\new", &[(Text, "C:"), (Escape, r"\\"), (Text, "new")], Same),
    case(r"100\%です", &[(Text, "100"), (Escape, r"\%"), (Text, "です")], Same),
    case(r"\\s[0]", &[(Escape, r"\\"), (Text, "s[0]")], Same),
    case(r"\\\s[0]", &[(Escape, r"\\"), (Tag, r"\s[0]")], Same),
    // 既存のタグ列
    case(
        r"\h\s[0]\_w[500]\![open,inputbox]\-\+\*\_?\&[ID]\n\w8\e",
        &[
            (Tag, r"\h"), (Tag, r"\s[0]"), (Tag, r"\_w[500]"), (Tag, r"\![open,inputbox]"),
            (Tag, r"\-"), (Tag, r"\+"), (Tag, r"\*"), (Tag, r"\_?"), (Tag, r"\&[ID]"),
            (Tag, r"\n"), (Tag, r"\w8"), (Tag, r"\e"),
        ],
        Same,
    ),
];

type Units = Vec<(K, String)>;

/// 単位を積む。連続する `Text` は 1 つにまとめる。
fn push(units: &mut Units, kind: K, text: &str) {
    if kind == Text
        && let Some((Text, last)) = units.last_mut()
    {
        last.push_str(text);
        return;
    }
    units.push((kind, text.to_string()));
}

/// 期待値を、読み取りが区別できる種別に丸めて返す
fn expected(case: &Case, coarse: impl Fn(K) -> K) -> Units {
    let mut units = Units::new();
    for &(kind, text) in case.units {
        push(&mut units, coarse(kind), text);
    }
    units
}

/// 表の全事例を 1 つの読み取りに通す。
/// `run` は事例ごとに (期待値, 読み取りの結果) を返す（`None` はパースエラー）。
fn check(reader: &str, run: impl Fn(&Case) -> (Option<Units>, Option<Units>)) {
    let mut failures = Vec::new();
    for case in CASES {
        let (want, got) = run(case);
        if want != got {
            failures.push(format!(
                "  {:?}\n    want {want:?}\n    got  {got:?}",
                case.input
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "conformance[{reader}] mismatches:\n{}",
        failures.join("\n")
    );
}

/// Rust: トークナイザの `SakuraScript` を単位、それ以外を `Text` として並べる（範囲だけを比べる）
#[test]
fn conformance_rust_tokenizer() {
    let tokenizer = Tokenizer::new(&TalkConfig::default()).unwrap();
    check("rust", |case| {
        let mut got = Units::new();
        for token in tokenizer.tokenize(case.input) {
            let kind = if token.kind == TokenKind::SakuraScript {
                Tag
            } else {
                Text
            };
            push(&mut got, kind, &token.text);
        }
        let want = expected(case, |k| if k == Text { Text } else { Tag });
        (Some(want), Some(got))
    });
}

/// Lua: `APPEARANCE.tag_at` を左から回す
#[test]
fn conformance_lua_tag_at() -> LuaResult<()> {
    let lua = Lua::new();
    let scripts = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pasta_scripts");
    let package_path = format!("{0}/?.lua;{0}/?/init.lua", scripts.display()).replace('\\', "/");
    lua.globals()
        .get::<LuaTable>("package")?
        .set("path", package_path)?;
    let read: LuaFunction = lua
        .load(
            r#"
            local tag_at = require("pasta.shiori.appearance").tag_at
            return function(s)
                local out, i = {}, 1
                while i <= #s do
                    if s:sub(i, i) ~= "\\" then
                        local j = s:find("\\", i, true) or (#s + 1)
                        out[#out + 1] = { "Text", s:sub(i, j - 1) }
                        i = j
                    else
                        local name, _, next_pos, literal = tag_at(s, i)
                        local kind = (literal and "Literal") or (name and "Tag")
                            or (next_pos == i + 2 and "Escape") or "Text"
                        out[#out + 1] = { kind, s:sub(i, next_pos - 1) }
                        i = next_pos
                    end
                end
                return out
            end
            "#,
        )
        .eval()?;
    check("lua", |case| {
        let mut got = Units::new();
        let out: LuaTable = read.call(case.input).unwrap();
        for unit in out.sequence_values::<LuaTable>() {
            let unit = unit.unwrap();
            let kind = match unit.get::<String>(1).unwrap().as_str() {
                "Tag" => Tag,
                "Escape" => Escape,
                "Literal" => Literal,
                _ => Text,
            };
            push(&mut got, kind, &unit.get::<String>(2).unwrap());
        }
        (Some(expected(case, |k| k)), Some(got))
    });
    Ok(())
}

/// DSL: アクション行 1 行をパースし、`SakuraScript` を単位、`Escape` をエスケープ、`Talk` を `Text` として並べる
#[test]
fn conformance_dsl_grammar() {
    check("dsl", |case| {
        let want = match case.dsl {
            Same => Some(expected(case, |k| if k == Literal { Tag } else { k })),
            ParseError => None,
        };
        let source = format!("＊t\n　a：{}\n", case.input);
        let got = parse_str(&source, "conformance.pasta").ok().map(|file| {
            let mut got = Units::new();
            for action in action_line(file) {
                match action {
                    Action::SakuraScript { script, .. } => push(&mut got, Tag, &script),
                    Action::Escape { sequence, .. } => push(&mut got, Escape, &sequence),
                    Action::Talk { text, .. } => push(&mut got, Text, &text),
                    other => panic!("unexpected action {other:?} in {:?}", case.input),
                }
            }
            got
        });
        (want, got)
    });
}

/// パース結果から最初のアクション行のアクションを取り出す
fn action_line(file: pasta_dsl::parser::PastaFile) -> Vec<Action> {
    file.items
        .into_iter()
        .find_map(|item| match item {
            FileItem::GlobalSceneScope(scope) => Some(scope),
            _ => None,
        })
        .and_then(|scope| scope.local_scenes.into_iter().next())
        .and_then(|local| {
            local.items.into_iter().find_map(|item| match item {
                LocalSceneItem::ActionLine(line) => Some(line.actions),
                _ => None,
            })
        })
        .expect("アクション行が存在すべし")
}

/// 見える字の判定: Lua の `read_unit` と `Token::shows_text` が同じ単位の並びで一致する
#[test]
fn conformance_shows_text() -> LuaResult<()> {
    let lua = Lua::new();
    let scripts = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("pasta_scripts");
    let package_path = format!("{0}/?.lua;{0}/?/init.lua", scripts.display()).replace('\\', "/");
    lua.globals()
        .get::<LuaTable>("package")?
        .set("path", package_path)?;
    let sakura = pasta_lua::sakura_script::register(&lua, None)?;
    lua.globals()
        .get::<LuaTable>("package")?
        .get::<LuaTable>("loaded")?
        .set("@pasta_sakura_script", sakura)?;
    let read: LuaFunction = lua
        .load(
            r#"
            package.preload["@pasta_log"] = function() return {} end
            local read_unit = require("pasta.shiori.sakura_builder")._internal.read_unit
            return function(s)
                local out, i = {}, 1
                while i <= #s do
                    local next_pos, visible = read_unit(s, i, #s + 1, true)
                    out[#out + 1] = { s:sub(i, next_pos - 1), visible }
                    i = next_pos
                end
                return out
            end
            "#,
        )
        .eval()?;
    let tokenizer = Tokenizer::new(&TalkConfig::default()).unwrap();
    let inputs = [
        "こんにちは",
        r"\\",
        r"\%",
        r"\_?\s[1]\_?",
        r"\_!a\_!",
        r"\_?\_?",
        r"\_?abc",
        r"\_?[abc]",
        r"\_![x]",
        r"\_u[0x01]",
        r"\_m[0x01]",
        r"\&[amp]",
        r"\s[5]",
        r"\_w[500]",
        r"\n",
        r"\h\s[0]あ",
        r"あ\",
        r"\あ",
    ];
    for input in inputs {
        let want: Vec<bool> = tokenizer
            .tokenize(input)
            .iter()
            .map(|t| t.shows_text())
            .collect();
        // Lua は単位ごと（タグ以外の連続は 1 単位）、Rust はクラスタごと。単位の本文を同じ規則で分けて比べる。
        let mut got = Vec::new();
        let out: LuaTable = read.call(input)?;
        for unit in out.sequence_values::<LuaTable>() {
            let unit = unit?;
            let text: String = unit.get(1)?;
            let visible: bool = unit.get(2)?;
            got.extend(tokenizer.tokenize(&text).iter().map(|_| visible));
        }
        assert_eq!(want, got, "{input:?}");
    }
    Ok(())
}
