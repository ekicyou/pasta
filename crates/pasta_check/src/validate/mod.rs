//! 検査の核。ファイルの一覧と中身を受け取り、報告を返す（ファイルシステムに触れない）。
//!
//! 状態を持たず、`std::fs`・`std::time`・乱数源を使わない。同じ入力には同じ報告を返す。
//! パスはすべて ghost/master からの相対パスで、区切りは `/`。

mod builtins;
mod calendar;
mod conditions;
mod config;
mod cues;
mod discovery;
mod homeurl;
mod input;
mod module_name;
mod recommend;
mod references;
mod report;
mod scenes;
mod syntax;
mod transpile_rules;

use std::collections::BTreeMap;

use pasta_dsl::parser::Span;

pub use homeurl::{HELLO_NOVEL_UPDATE_URL, HELLO_PASTA_UPDATE_URL, derived_homeurl_finding};
pub use input::{FileText, GhostInput, TomlSource};
pub use report::{Finding, FindingKind, Report, Severity, SkipReason, Stats, msg};
pub use syntax::syntax_finding;

/// 一致テスト用: pasta.dll が見るパスからモジュール名を作る（`CacheManager::source_to_module_name` と同じ規則）
#[doc(hidden)]
pub use module_name::module_name_of;

/// 一致テスト用: 組み込みの飛び先の名前（GLOBAL・act・SHIORI 用の act のメソッド）
#[doc(hidden)]
pub use builtins::{ACT_METHODS, ENGINE_SAVE_VARS, GLOBAL_NAMES, SHIORI_ACT_METHODS};

/// 殻が読むべきパスを、決まった順で返す: 辞書ファイル（.pasta のパターンに一致したもの）、
/// その後ろに行事の表（ghost/master 直下の calendar.csv）。
pub fn select_dictionary_files(input: &GhostInput) -> Vec<String> {
    let (found, _) = discover(input);
    let mut paths: Vec<String> = found.pasta.into_iter().map(|f| f.path).collect();
    paths.extend(calendar::paths(input));
    paths
}

/// 一致テスト用: pasta.dll が見るパスの（.pasta の一覧, .lua の一覧）。実物の相対パスの昇順
#[doc(hidden)]
pub fn pasta_dll_paths(input: &GhostInput) -> (Vec<String>, Vec<String>) {
    let (found, _) = discover(input);
    let dll = |files: Vec<discovery::DictFile>| files.into_iter().map(|f| f.dll_path).collect();
    (dll(found.pasta), dll(found.lua))
}

/// 一致テスト用: 辞書のパターンに一致したフォルダの、pasta.dll が見る綴りの相対パス（昇順・重複なし。
/// ghost/master そのものは ""）
#[doc(hidden)]
pub fn pasta_dll_folders(input: &GhostInput) -> Vec<String> {
    let (found, _) = discover(input);
    let mut folders: Vec<String> = found.folders.into_iter().map(|f| f.dll_path).collect();
    folders.sort();
    folders.dedup();
    folders
}

/// 一致テスト用: 登録した各シーンの属性。キーは（グローバルの登録名, ローカルの関数名。グローバル自身は "__start__"）
#[doc(hidden)]
pub fn scene_attrs(
    input: &GhostInput,
    files: &BTreeMap<String, FileText>,
) -> BTreeMap<(String, String), Vec<pasta_core::SceneAttr>> {
    let (config, _) = config::read_config(&input.pasta_toml);
    let (discovered, _) = discovery::discover(input, &config);
    let texts: Vec<(String, FileText)> = discovered
        .pasta
        .into_iter()
        .map(|f| {
            let text = file_text(files, &f.path);
            (f.path, text)
        })
        .collect();
    let (parsed, _) = syntax::check(&texts);
    let (scenes, _) = scenes::check(&parsed, &config.aliases);
    (0..)
        .map_while(|i| scenes.table.get_scene(pasta_core::SceneId(i)))
        .map(|s| {
            let (global, local) = s
                .fn_name
                .split_once("::")
                .expect("シーンの関数名は `グローバル::ローカル` の形");
            (
                (global.to_string(), local.to_string()),
                s.attributes.clone(),
            )
        })
        .collect()
}

fn discover(input: &GhostInput) -> (discovery::Discovered, Vec<Finding>) {
    let (config, _) = config::read_config(&input.pasta_toml);
    discovery::discover(input, &config)
}

/// ゴースト全体を検査する。`files` には select_dictionary_files が返した全パスの中身を入れる。
///
/// 順番: 設定 → 集め方 → モジュール名・構文 → トランスパイル・ト書き・シーン → 飛び先・条件。
/// すべての段の報告がそろった後に省く理由を 1 回だけ決め、構文エラー・読めない辞書ファイル・
/// pasta.toml の誤りが 1 つでもあれば飛び先と条件の検査を丸ごと省く。
pub fn validate_ghost(input: &GhostInput, files: &BTreeMap<String, FileText>) -> Report {
    let (config, mut findings) = config::read_config(&input.pasta_toml);
    // 表の誤りは skip_reasons に入らないので、飛び先と条件の検査を省く理由にならない
    findings.extend(calendar::check(input, files));

    let (discovered, found) = discovery::discover(input, &config);
    findings.extend(found);
    findings.extend(module_name::check(&discovered));
    let dictionary_files: Vec<String> = discovered.pasta.into_iter().map(|f| f.path).collect();

    let texts: Vec<(String, FileText)> = dictionary_files
        .iter()
        .map(|path| (path.clone(), file_text(files, path)))
        .collect();
    let (parsed, found) = syntax::check(&texts);
    findings.extend(found);

    findings.extend(transpile_rules::check(&parsed, &texts));
    findings.extend(cues::check(&parsed, &texts, config.cue_aliases.as_ref()));
    findings.extend(cues::check_pillars(&parsed, &texts));
    let (scenes, found) = scenes::check(&parsed, &config.aliases);
    findings.extend(found);

    let skip_reasons = report::skip_reasons(&findings);
    let mut unchecked_dynamic_calls = 0;
    if skip_reasons.is_empty() {
        let (found, dynamic) =
            references::check(&scenes, &config.aliases, config.match_mode, &parsed, &texts);
        findings.extend(found);
        unchecked_dynamic_calls = dynamic;
        findings.extend(recommend::check(&scenes, &config.aliases, &parsed, &texts));
        findings.extend(conditions::check(&scenes, &parsed, &config.save_defaults));
    }

    Report::new(
        findings,
        Stats {
            dictionary_files: dictionary_files.len(),
            unchecked_dynamic_calls,
            skip_reasons,
            ..Stats::default()
        },
    )
}

/// 字下げから始まる行の span（選択肢・継続行）の列を、字下げの後ろの中身の列にする。
/// 字下げ（文法の pad）の文字はどれも Unicode の空白
fn col_after_indent(texts: &[(String, FileText)], path: &str, span: Span) -> usize {
    let line = texts.iter().find_map(|(p, t)| match t {
        FileText::Text { text } if p == path => text.lines().nth(span.start_line - 1),
        _ => None,
    });
    let pad = line.map_or(0, |l| l.chars().take_while(|c| c.is_whitespace()).count());
    span.start_col + pad
}

/// 殻が渡し忘れたファイルは黙って通さず、読めないファイルとして扱う
fn file_text(files: &BTreeMap<String, FileText>, path: &str) -> FileText {
    files.get(path).cloned().unwrap_or(FileText::Unreadable {
        reason: "読み込まれていません".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pasta_core::{CmpOp, SceneAttr, SceneAttrValue};

    fn ghost(dics: &[(&str, &str)]) -> (GhostInput, BTreeMap<String, FileText>) {
        let input = GhostInput {
            pasta_toml: TomlSource::Text {
                text: "[loader]\npasta_patterns = [\"dic/**/*.pasta\"]\n".into(),
            },
            entries: dics.iter().map(|(p, _)| p.to_string()).collect(),
            dirs: vec![],
        };
        let files: BTreeMap<_, _> = dics
            .iter()
            .map(|(p, t)| {
                (
                    p.to_string(),
                    FileText::Text {
                        text: t.to_string(),
                    },
                )
            })
            .collect();
        (input, files)
    }

    #[test]
    fn two_file_attr_lines_are_a_syntax_error() {
        let (input, files) = ghost(&[("dic/a.pasta", "＆a：1\n＆b：2\n＊雑談\n　Alice：あ\n")]);
        let report = validate_ghost(&input, &files);
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.code == FindingKind::Syntax),
            "{:?}",
            report.findings
        );
    }

    #[test]
    fn scene_attrs_hook_returns_inherited_and_folded_attrs_per_scene() {
        let (input, files) = ghost(&[
            (
                "dic/a.pasta",
                "＆背景：教室＆＄＊初回\n＊雑談＆背景：屋上＆＄＊経験値≧500\n　Alice：やあ\n　・選択肢＆優先：1＆優先：3＆＄x\n　Alice：ほい\n＊＆重み：5\n　Alice：よう\n",
            ),
            ("dic/b.pasta", "＊別\n　Alice：あ\n"),
        ]);

        let decl = |k: &str, v: SceneAttrValue| SceneAttr::Decl {
            key: k.into(),
            value: v,
        };
        let flag = |k: &str| SceneAttr::Flag { key: k.into() };
        let key = |g: &str, l: &str| (g.to_string(), l.to_string());
        let expected: BTreeMap<_, _> = [
            (
                key("雑談_1", "__start__"),
                vec![
                    decl("背景", SceneAttrValue::String("屋上".into())),
                    flag("＄＊初回"),
                    SceneAttr::Cond {
                        key: "＄＊経験値".into(),
                        op: CmpOp::Ge,
                        value: SceneAttrValue::Integer(500),
                    },
                ],
            ),
            // ローカルはファイル属性も親の属性も受け継がず、宣言行の中だけ畳む
            (
                key("雑談_1", "選択肢_1"),
                vec![decl("優先", SceneAttrValue::Integer(3)), flag("＄x")],
            ),
            // 名前なしの `＊` は名前だけ受け継ぎ、属性はファイル属性から
            (
                key("雑談_2", "__start__"),
                vec![
                    decl("背景", SceneAttrValue::String("教室".into())),
                    flag("＄＊初回"),
                    decl("重み", SceneAttrValue::Integer(5)),
                ],
            ),
            // ファイル属性はファイルをまたがない
            (key("別_1", "__start__"), vec![]),
        ]
        .into_iter()
        .collect();
        assert_eq!(scene_attrs(&input, &files), expected);
    }

    #[test]
    fn file_not_passed_is_unreadable_not_loaded() {
        let mut files = BTreeMap::new();
        files.insert("dic/a.pasta".to_string(), FileText::NotUtf8);
        assert!(matches!(
            file_text(&files, "dic/a.pasta"),
            FileText::NotUtf8
        ));
        assert!(matches!(
            file_text(&files, "dic/b.pasta"),
            FileText::Unreadable { reason } if reason == "読み込まれていません"
        ));
    }
}
