//! pasta.toml の [loader] と [scene] を pasta.dll と同じ厳しさで読む段。

use std::collections::{BTreeMap, BTreeSet};

use pasta_core::{
    ActorFont, ActorFontError, CueAliasTable, FontInput, FontValue, FontValueProblem,
    LINE_END_WAIT_KEYS, SaveDefaultError, SaveDefaultValue, SceneAliasError, SceneAliasTable,
    SceneMatchMode, WrittenCueAlias, WrittenSaveDefaults, WrittenValue, check_save_defaults,
};
use serde::Deserialize;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use super::{Finding, FindingKind, TomlSource, msg};

/// 検査の残りの段が使う設定。誤りがあった部分は既定値になる
#[derive(Debug, Clone)]
pub(crate) struct GhostConfig {
    pub pasta_patterns: Vec<String>,
    pub aliases: SceneAliasTable,
    /// `[scene] match`。誤りのときは前方一致
    pub match_mode: SceneMatchMode,
    /// `[cue.alias]` の表。pasta.toml が読めない・表に誤りがあるときは None
    pub cue_aliases: Option<CueAliasTable>,
    /// `[save.default]` に書いたキー（誤りのあるキーも含む）。表が無い・表でないときは空
    pub save_defaults: BTreeSet<String>,
}

impl Default for GhostConfig {
    fn default() -> Self {
        GhostConfig {
            pasta_patterns: vec!["dic/**/*.pasta".to_string()],
            aliases: SceneAliasTable::builtin_default(),
            match_mode: SceneMatchMode::default(),
            cue_aliases: None,
            save_defaults: BTreeSet::new(),
        }
    }
}

/// 設定と、設定の誤りを返す。誤りがあっても既定値で検査を続ける
pub(crate) fn read_config(src: &TomlSource) -> (GhostConfig, Vec<Finding>) {
    let mut config = GhostConfig::default();
    let text = match src {
        TomlSource::Text { text } => text,
        TomlSource::Missing => {
            let f = Finding::new(
                FindingKind::ConfigMissing,
                PATH,
                None,
                None,
                msg::config_missing(),
            );
            return (config, vec![f]);
        }
        TomlSource::Unreadable { reason } => {
            let f = Finding::new(
                FindingKind::FileUnreadable,
                PATH,
                None,
                None,
                msg::file_unreadable(reason),
            );
            return (config, vec![f]);
        }
    };

    // pasta.dll（PastaConfig::parse）と同じく、まず表として読む
    if let Err(e) = toml::from_str::<toml::Table>(text) {
        let (line, column) = position(text, &e);
        let f = Finding::new(
            FindingKind::ConfigSyntax,
            PATH,
            line,
            column,
            msg::config_syntax(e.message()),
        );
        return (config, vec![f]);
    }

    let mut findings = Vec::new();
    match read_loader(text) {
        Ok(Some(patterns)) => config.pasta_patterns = patterns,
        Ok(None) => {}
        Err(found) => findings.extend(found),
    }
    match read_aliases(text) {
        Ok(Some(aliases)) => config.aliases = aliases,
        Ok(None) => {}
        Err(found) => findings.extend(found),
    }
    match read_match_mode(text) {
        Ok(mode) => config.match_mode = mode,
        Err(found) => findings.push(found),
    }
    match read_cue_aliases(text) {
        Ok(table) => config.cue_aliases = Some(table),
        Err(found) => findings.extend(found),
    }
    // 装いはシーンの集まりに関わらないので GhostConfig は変えない
    findings.extend(read_actor_fonts(text));
    findings.extend(read_line_end_waits(text));
    let (save_defaults, found) = read_save_defaults(text);
    config.save_defaults = save_defaults;
    findings.extend(found);
    (config, findings)
}

pub(super) use super::input::PASTA_TOML as PATH;

/// [loader] の 4 つのキー。pasta.dll の LoaderConfig と同じ型で読む（知らないキーは無視）
#[derive(Deserialize)]
struct LoaderProbe {
    loader: Option<BTreeMap<String, Spanned<toml::Value>>>,
}

/// 書いた pasta_patterns を返す（書いていなければ None）。型の誤りはキーごとに返す
fn read_loader(text: &str) -> Result<Option<Vec<String>>, Vec<Finding>> {
    let loader = match toml::from_str::<LoaderProbe>(text) {
        Ok(probe) => probe.loader,
        Err(e) => {
            let f = Finding::new(
                FindingKind::ConfigLoaderType,
                PATH,
                position(text, &e).0,
                None,
                msg::config_loader_not_table(e.message()),
            );
            return Err(vec![f]);
        }
    };
    let Some(loader) = loader else {
        return Ok(None);
    };

    let mut findings = Vec::new();
    let mut check = |key: &str, result: Result<(), toml::de::Error>| {
        if let Err(e) = result {
            let line = line_of(text, loader[key].span().start);
            findings.push(Finding::new(
                FindingKind::ConfigLoaderType,
                PATH,
                Some(line),
                None,
                msg::config_loader_type(key, e.message()),
            ));
        }
    };
    let mut patterns = None;
    for (key, value) in &loader {
        let value = value.get_ref().clone();
        match key.as_str() {
            "pasta_patterns" => check(key, value.try_into().map(|p| patterns = Some(p))),
            "lua_search_paths" => check(key, value.try_into::<Vec<String>>().map(drop)),
            "transpiled_output_dir" => check(key, value.try_into::<String>().map(drop)),
            "debug_mode" => check(key, value.try_into::<bool>().map(drop)),
            _ => {}
        }
    }
    if findings.is_empty() {
        Ok(patterns)
    } else {
        Err(findings)
    }
}

/// pasta.dll の SceneProbe と同じ形（`[scene]` の alias 以外のキーは無視する）
#[derive(Deserialize)]
struct SceneProbe {
    scene: Option<SceneSection>,
}

#[derive(Deserialize)]
struct SceneSection {
    alias: Option<BTreeMap<String, Vec<Spanned<String>>>>,
    #[serde(rename = "match")]
    match_mode: Option<Spanned<toml::Value>>,
}

/// `[scene] match` を読む。書かなければ前方一致。`[scene]` の型の誤りは別名の読みが報告する
fn read_match_mode(text: &str) -> Result<SceneMatchMode, Finding> {
    let Some(v) = toml::from_str::<SceneProbe>(text)
        .ok()
        .and_then(|p| p.scene)
        .and_then(|s| s.match_mode)
    else {
        return Ok(SceneMatchMode::default());
    };
    SceneMatchMode::from_written(&written_cue_value(v.get_ref())).map_err(|e| {
        Finding::new(
            FindingKind::ConfigSceneMatch,
            PATH,
            Some(line_of(text, v.span().start)),
            None,
            e.to_string(),
        )
    })
}

/// 書いた別名表を返す（`[scene.alias]` が無ければ None）。拒むときは該当する別名の行を全部返す
fn read_aliases(text: &str) -> Result<Option<SceneAliasTable>, Vec<Finding>> {
    let probe = toml::from_str::<SceneProbe>(text).map_err(|e| {
        vec![Finding::new(
            FindingKind::ConfigSceneAlias,
            PATH,
            position(text, &e).0,
            None,
            msg::config_scene_alias_type(e.message()),
        )]
    })?;
    let Some(map) = probe.scene.and_then(|s| s.alias) else {
        return Ok(None);
    };
    let entries = map
        .iter()
        .map(|(target, aliases)| (target.clone(), aliases.iter().map(|a| a.get_ref().clone())));
    // pasta.dll と同じく書いたキーだけを既定に重ねる（見出しだけなら既定と等しい）
    let error = match SceneAliasTable::with_written(entries) {
        Ok(table) => return Ok(Some(table)),
        Err(e) => e,
    };

    // pasta.dll と同じ選び方で、誤りに関わる別名を探す
    let hit = |target: &str, alias: &str| match &error {
        SceneAliasError::EmptyName { .. } => target.is_empty() || alias.is_empty(),
        SceneAliasError::DuplicateAlias { alias: dup, .. } => alias == dup,
        SceneAliasError::Chain { name } => alias == name,
        SceneAliasError::ConflictsWithDefault {
            alias: dup,
            target: t,
            ..
        } => alias == dup && target == t,
        SceneAliasError::TargetIsDefaultAlias { target: t, .. } => target == t,
    };
    let message = |target: &str| match &error {
        SceneAliasError::EmptyName { .. } => msg::config_scene_alias_empty(target),
        SceneAliasError::DuplicateAlias { alias, targets } => {
            msg::config_scene_alias_duplicate(alias, targets)
        }
        SceneAliasError::Chain { name } => msg::config_scene_alias_chain(name),
        SceneAliasError::ConflictsWithDefault {
            alias,
            target,
            default_target,
        } => msg::config_scene_alias_default_conflict(alias, target, default_target),
        SceneAliasError::TargetIsDefaultAlias {
            target,
            default_target,
        } => msg::config_scene_alias_target_is_default(target, default_target),
    };
    let mut findings: Vec<Finding> = map
        .iter()
        .flat_map(|(target, aliases)| aliases.iter().map(move |a| (target, a)))
        .filter(|(target, a)| hit(target, a.get_ref()))
        .map(|(target, a)| {
            let line = line_of(text, a.span().start);
            Finding::new(
                FindingKind::ConfigSceneAlias,
                PATH,
                Some(line),
                None,
                message(target),
            )
        })
        .collect();
    if findings.is_empty() {
        // 別名の無い置き換え先が空の名前のときは行が取れない
        let target = match &error {
            SceneAliasError::EmptyName { target } => target.as_str(),
            _ => "",
        };
        findings.push(Finding::new(
            FindingKind::ConfigSceneAlias,
            PATH,
            None,
            None,
            message(target),
        ));
    }
    Err(findings)
}

/// pasta.dll の CueProbe と同じ形（`[cue]` の alias 以外のキーは無視する）
#[derive(Deserialize)]
struct CueProbe {
    cue: Option<CueSection>,
}

#[derive(Deserialize)]
struct CueSection {
    alias: Option<BTreeMap<String, Spanned<toml::Value>>>,
}

fn written_cue_value(v: &toml::Value) -> WrittenValue {
    match v {
        toml::Value::String(s) => WrittenValue::Str(s.clone()),
        toml::Value::Boolean(b) => WrittenValue::Bool(*b),
        toml::Value::Array(a) => WrittenValue::Array(a.iter().map(written_cue_value).collect()),
        other => WrittenValue::Other(other.type_str()),
    }
}

fn written_cue_row(v: &toml::Value) -> WrittenCueAlias {
    match v {
        toml::Value::Array(a) => WrittenCueAlias::Array(a.iter().map(written_cue_value).collect()),
        toml::Value::Table(t) => WrittenCueAlias::Table {
            tag: t.get("tag").map(written_cue_value),
            remain: t.get("remain").map(written_cue_value),
        },
        other => WrittenCueAlias::Other(other.type_str()),
    }
}

/// pasta.dll と同じ取り出し方で `[cue.alias]` を読み、表か最初の誤りを返す。
/// 文言は pasta.dll の読み込みの失敗と同じ。行は値の行（`[cue.alias."名前"]` の形は見出しの行）
fn read_cue_aliases(text: &str) -> Result<CueAliasTable, Vec<Finding>> {
    let found = |line, message| {
        Err(vec![Finding::new(
            FindingKind::ConfigCueAlias,
            PATH,
            line,
            None,
            message,
        )])
    };
    let probe = match toml::from_str::<CueProbe>(text) {
        Ok(probe) => probe,
        Err(e) => {
            return found(
                position(text, &e).0,
                msg::config_cue_alias_type(e.message()),
            );
        }
    };
    let Some(rows) = probe.cue.and_then(|c| c.alias) else {
        return Ok(CueAliasTable::empty());
    };
    let written = rows
        .iter()
        .map(|(name, v)| (name.as_str(), written_cue_row(v.get_ref())));
    let e = match CueAliasTable::from_written(written, pasta_dsl::parser::is_id) {
        Ok(table) => return Ok(table),
        Err(e) => e,
    };
    match rows.get(e.name()) {
        Some(v) => {
            let line = line_of(text, v.span().start);
            found(Some(line), e.at_line(line as usize))
        }
        None => found(None, e.to_string()),
    }
}

/// pasta.dll（loader/config/actor_font.rs）と同じ取り出し方で `[actor.*.font]` を読み、
/// 誤りを 1 つずつ返す。行は属性の値の行（表でないときは font の値の行）
fn read_actor_fonts(text: &str) -> Vec<Finding> {
    let (Ok(table), Ok(doc)) = (toml::from_str::<toml::Table>(text), DeTable::parse(text)) else {
        return Vec::new();
    };
    let Some(toml::Value::Table(actors)) = table.get("actor") else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    for (name, actor) in actors {
        let Some(font) = actor.as_table().and_then(|t| t.get("font")) else {
            continue;
        };
        let spanned = entry(doc.get_ref(), "actor")
            .and_then(|a| a.get_ref().as_table())
            .and_then(|a| entry(a, name))
            .and_then(|a| a.get_ref().as_table())
            .and_then(|a| entry(a, "font"));
        let font_pos = spanned.map_or(text.len(), |f| f.span().start);
        let pos_of = |key: &str| {
            spanned
                .and_then(|f| f.get_ref().as_table())
                .and_then(|t| entry(t, key))
                .map_or(text.len(), |v| v.span().start)
        };
        let input = match font {
            toml::Value::Table(t) => {
                let mut entries: Vec<_> = t
                    .iter()
                    .map(|(k, v)| (pos_of(k), k.clone(), font_value(v)))
                    .collect();
                entries.sort_by_key(|(pos, ..)| *pos);
                FontInput::Table(entries.into_iter().map(|(_, k, v)| (k, v)).collect())
            }
            _ => FontInput::NotTable,
        };
        let Err(errors) = ActorFont::from_input(name, input) else {
            continue;
        };
        for e in errors {
            let (pos, message) = match &e {
                ActorFontError::NotTable { .. } => {
                    (font_pos, msg::config_actor_font_not_table(name))
                }
                ActorFontError::UnknownAttribute { attribute, .. } => (
                    pos_of(attribute),
                    msg::config_actor_font_unknown(name, attribute),
                ),
                ActorFontError::InvalidValue {
                    attribute, problem, ..
                } => (
                    pos_of(attribute),
                    match problem {
                        FontValueProblem::BreaksTag => {
                            msg::config_actor_font_breaks_tag(name, attribute)
                        }
                        FontValueProblem::Empty => {
                            msg::config_actor_font_value(name, attribute, "空の文字列")
                        }
                        FontValueProblem::WrongType { type_name } => {
                            msg::config_actor_font_value(name, attribute, type_label(type_name))
                        }
                    },
                ),
            };
            let line = line_of(text, pos.min(text.len()));
            findings.push(Finding::new(
                FindingKind::ConfigActorFont,
                PATH,
                Some(line),
                None,
                message,
            ));
        }
    }
    findings
}

/// pasta.dll（loader/config/line_end_wait.rs）と同じ取り出し方で行末のキーを読み、誤りを 1 つずつ返す
fn read_line_end_waits(text: &str) -> Vec<Finding> {
    let (Ok(table), Ok(doc)) = (toml::from_str::<toml::Table>(text), DeTable::parse(text)) else {
        return Vec::new();
    };
    let mut places: Vec<(Vec<&str>, String, &toml::Table)> = Vec::new();
    if let Some(toml::Value::Table(talk)) = table.get("talk") {
        places.push((vec!["talk"], "[talk]".to_string(), talk));
    }
    if let Some(toml::Value::Table(actors)) = table.get("actor") {
        for (name, actor) in actors {
            if let toml::Value::Table(actor) = actor {
                places.push((vec!["actor", name], format!("[actor.\"{name}\"]"), actor));
            }
        }
    }
    let mut findings = Vec::new();
    for (path, place, values) in &places {
        for key in LINE_END_WAIT_KEYS {
            let Some(value) = values.get(key) else {
                continue;
            };
            if value.is_integer() {
                continue;
            }
            findings.push(Finding::new(
                FindingKind::ConfigLineEndWait,
                PATH,
                Some(value_line(text, &doc, path, key)),
                None,
                msg::config_line_end_wait(place, key, type_label(value.type_str())),
            ));
        }
    }
    findings
}

/// pasta.dll（loader/config/save_default.rs）と同じ取り出し方で `[save.default]` を読み、
/// 書いたキーと誤りを 1 つずつ返す。行は値の行（表でないときは default の値の行）
fn read_save_defaults(text: &str) -> (BTreeSet<String>, Vec<Finding>) {
    let (Ok(table), Ok(doc)) = (toml::from_str::<toml::Table>(text), DeTable::parse(text)) else {
        return Default::default();
    };
    let (written, keys) = match table.get("save").and_then(|s| s.get("default")) {
        None => (WrittenSaveDefaults::Absent, BTreeSet::new()),
        Some(toml::Value::Table(rows)) => (
            WrittenSaveDefaults::Table(
                rows.iter()
                    .map(|(name, value)| (name.as_str(), save_default_value(value)))
                    .collect(),
            ),
            rows.keys().cloned().collect(),
        ),
        Some(other) => (
            WrittenSaveDefaults::NotTable(other.type_str()),
            BTreeSet::new(),
        ),
    };
    let findings = check_save_defaults(written, pasta_dsl::parser::is_id)
        .into_iter()
        .map(|e| {
            let line = match &e {
                SaveDefaultError::NotTable { .. } => value_line(text, &doc, &["save"], "default"),
                _ => value_line(text, &doc, &["save", "default"], e.name()),
            };
            Finding::new(
                FindingKind::ConfigSaveDefault,
                PATH,
                Some(line),
                None,
                e.to_string(),
            )
        })
        .collect();
    (keys, findings)
}

fn save_default_value(value: &toml::Value) -> SaveDefaultValue {
    match value {
        toml::Value::Integer(_) | toml::Value::Float(_) => SaveDefaultValue::Number,
        toml::Value::String(_) => SaveDefaultValue::Text,
        other => SaveDefaultValue::Other(other.type_str()),
    }
}

/// `path` の表の `key` の値の行。見つからなければ最後の行
fn value_line(text: &str, doc: &Spanned<DeTable<'_>>, path: &[&str], key: &str) -> u32 {
    let pos = path
        .iter()
        .try_fold(doc.get_ref(), |t, segment| {
            entry(t, segment).and_then(|v| v.get_ref().as_table())
        })
        .and_then(|t| entry(t, key))
        .map_or(text.len(), |v| v.span().start);
    line_of(text, pos.min(text.len()))
}

/// 表のキーを名前で引く（キーが span つきなので走査する）
fn entry<'a, 'i>(table: &'a DeTable<'i>, key: &str) -> Option<&'a Spanned<DeValue<'i>>> {
    table
        .iter()
        .find(|(k, _)| k.get_ref().as_ref() == key)
        .map(|(_, v)| v)
}

fn font_value(value: &toml::Value) -> FontValue {
    match value {
        toml::Value::String(s) => FontValue::String(s.clone()),
        toml::Value::Integer(i) => FontValue::Integer(*i),
        toml::Value::Boolean(b) => FontValue::Boolean(*b),
        other => FontValue::Other {
            type_name: other.type_str(),
        },
    }
}

/// toml の型の名前（`type_str`）を文言の言い方に
fn type_label(type_name: &str) -> &'static str {
    match type_name {
        "string" => "文字列",
        "boolean" => "真偽値",
        "float" => "浮動小数点数",
        "array" => "配列",
        "table" => "表",
        "datetime" => "日時",
        _ => "ほかの型",
    }
}

/// toml のエラーの位置（1 始まりの行・列。列は文字で数える）
fn position(text: &str, e: &toml::de::Error) -> (Option<u32>, Option<u32>) {
    match e.span() {
        Some(span) => {
            let start = span.start.min(text.len());
            let line_start = text[..start].rfind('\n').map_or(0, |i| i + 1);
            let column = text[line_start..start].chars().count() + 1;
            (Some(line_of(text, start)), Some(column as u32))
        }
        None => (None, None),
    }
}

fn line_of(text: &str, offset: usize) -> u32 {
    text[..offset].matches('\n').count() as u32 + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> GhostConfig {
        read_config(&TomlSource::Text { text: text.into() }).0
    }

    #[test]
    fn reads_patterns_and_alias_table() {
        let c = read(
            "[loader]\npasta_patterns = [\"a/*.pasta\", \"b/*.pasta\"]\n[scene.alias]\nOnBoot = [\"起動\"]\n",
        );
        assert_eq!(c.pasta_patterns, vec!["a/*.pasta", "b/*.pasta"]);
        assert_eq!(c.aliases.resolve("起動"), Some("OnBoot"));
        // 書かなかったキーの既定は残る
        assert_eq!(c.aliases.resolve("会話"), Some("OnTalk"));
    }

    #[test]
    fn save_defaults_collects_written_keys_including_errors() {
        let c = read("[save.default]\n\"好感度\" = 1\n\"フラグ\" = true\n\"1abc\" = 1\n");
        assert_eq!(
            c.save_defaults
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            vec!["1abc", "フラグ", "好感度"]
        );
        for text in ["", "[save]\ndefault = 1\n", "save = 1\n", "a = = 1\n"] {
            assert!(read(text).save_defaults.is_empty(), "{text}");
        }
    }

    #[test]
    fn header_only_alias_table_equals_default() {
        let (c, findings) = read_config(&TomlSource::Text {
            text: "[scene.alias]\n".into(),
        });
        assert_eq!(c.aliases, SceneAliasTable::builtin_default());
        assert!(findings.is_empty(), "{findings:?}");
    }

    fn findings(text: &str) -> Vec<Finding> {
        read_config(&TomlSource::Text { text: text.into() }).1
    }

    #[test]
    fn conflict_with_default_is_reported_on_written_line() {
        let f = findings("[scene.alias]\nOnBoot = [\"起動\",\n  \"会話\"]\n");
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!(f[0].code, FindingKind::ConfigSceneAlias);
        assert_eq!(f[0].line, Some(3));
        let m = &f[0].message;
        assert!(m.contains("「会話」") && m.contains("OnBoot"), "{m}");
        assert!(
            m.contains("既定の OnTalk") && m.contains("OnTalk = []"),
            "{m}"
        );
        // 既定を消せば通る
        assert!(findings("[scene.alias]\nOnBoot = [\"会話\"]\nOnTalk = []\n").is_empty());
    }

    #[test]
    fn target_that_is_default_alias_is_reported() {
        let f = findings("[scene.alias]\n\"会話\" = [\"雑談\"]\n");
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!(f[0].code, FindingKind::ConfigSceneAlias);
        assert_eq!(f[0].line, Some(2));
        let m = &f[0].message;
        assert!(m.contains("「会話」") && m.contains("既定の OnTalk"), "{m}");
        assert!(m.contains("OnTalk = []"), "{m}");
    }

    #[test]
    fn defaults_when_missing_or_not_written() {
        let d = GhostConfig::default();
        for c in [
            read_config(&TomlSource::Missing).0,
            read_config(&TomlSource::Unreadable { reason: "x".into() }).0,
            read(""),
            read("[loader]\ndebug_mode = false\n"),
        ] {
            assert_eq!(c.pasta_patterns, vec!["dic/**/*.pasta"]);
            assert_eq!(c.aliases, d.aliases);
        }
    }

    #[test]
    fn errors_fall_back_to_defaults() {
        for text in [
            "a = = 1\n[loader]\npasta_patterns = [\"x/*.pasta\"]\n",
            "[loader]\npasta_patterns = [\"x/*.pasta\"]\ndebug_mode = 1\n",
            "[scene.alias]\nOnTalk = [\"会話\"]\nOnBoot = [\"会話\"]\n",
        ] {
            let c = read(text);
            assert_eq!(c.pasta_patterns, vec!["dic/**/*.pasta"], "{text}");
            assert_eq!(c.aliases, SceneAliasTable::builtin_default(), "{text}");
        }
        // 別名表だけが誤りなら、パターンは書いたとおり
        let c =
            read("[loader]\npasta_patterns = [\"x/*.pasta\"]\n[scene.alias]\nOnTalk = [\"\"]\n");
        assert_eq!(c.pasta_patterns, vec!["x/*.pasta"]);
        assert_eq!(c.aliases, SceneAliasTable::builtin_default());
    }
}
