//! Configuration management for Pasta Loader.
//!
//! This module provides configuration file parsing and default values
//! for the pasta loader startup sequence.

use pasta_core::{
    CueAliasTable, SceneAliasError, SceneAliasTable, SceneMatchMode, WrittenCueAlias, WrittenValue,
};
use serde::Deserialize;
use std::fs;
use std::path::Path;

use super::LoaderError;

/// Main configuration structure for pasta.toml.
///
/// Contains loader-specific settings and custom user fields.
#[derive(Debug, Clone)]
pub struct PastaConfig {
    /// Loader-specific configuration (`[loader]` section)
    pub loader: LoaderConfig,

    /// All other fields/sections (custom user configuration)
    /// Note: The `[loader]` section is explicitly excluded.
    /// `[scene]` stays here as written (the alias table is NOT filled in).
    pub custom_fields: toml::Table,

    /// Effective scene alias table (`[scene.alias]`, or the builtin default).
    pub scene_aliases: SceneAliasTable,

    /// Where `scene_aliases` came from (for the load-time log).
    pub scene_alias_source: SceneAliasSource,

    /// シーン名の比べ方（`[scene] match`）。
    pub scene_match_mode: SceneMatchMode,
}

impl Default for PastaConfig {
    fn default() -> Self {
        Self {
            loader: LoaderConfig::default(),
            custom_fields: toml::Table::new(),
            scene_aliases: SceneAliasTable::builtin_default(),
            scene_alias_source: SceneAliasSource::BuiltinDefault,
            scene_match_mode: SceneMatchMode::default(),
        }
    }
}

impl PastaConfig {
    /// Load configuration from pasta.toml in the base directory.
    ///
    /// Returns an error if pasta.toml doesn't exist.
    ///
    /// # Arguments
    /// * `base_dir` - Base directory to look for pasta.toml
    ///
    /// # Returns
    /// * `Ok(PastaConfig)` - Configuration loaded successfully
    /// * `Err(LoaderError)` - File not found, read error, or parse error
    pub fn load(base_dir: &Path) -> Result<Self, LoaderError> {
        let config_path = base_dir.join("pasta.toml");

        if !config_path.exists() {
            return Err(LoaderError::config_not_found(&config_path));
        }

        let content =
            fs::read_to_string(&config_path).map_err(|e| LoaderError::io(&config_path, e))?;

        Self::parse(&content).map_err(|e| LoaderError::config(&config_path, e))
    }

    /// Parse configuration from TOML string.
    fn parse(content: &str) -> Result<Self, toml::de::Error> {
        let mut table: toml::Table = toml::from_str(content)?;

        let loader = if let Some(loader_value) = table.remove("loader") {
            loader_value.try_into()?
        } else {
            LoaderConfig::default()
        };

        // [scene.alias] is read from the same content again for span info;
        // [scene] itself stays in custom_fields as written.
        let (scene_aliases, scene_alias_source) = Self::parse_scene_aliases(content)?;

        let scene_match_mode = Self::parse_scene_match_mode(content)?;

        Self::check_cue_aliases(content)?;

        let mut custom_fields = table;

        // `[actor."name"].font` → checked tag string (written order from spans).
        actor_font::apply(content, &mut custom_fields)?;
        line_end_wait::check(content, &custom_fields)?;
        save_default::check(content, &custom_fields)?;

        tracing::debug!("Parsed configuration");
        let mut config = Self {
            loader,
            custom_fields,
            scene_aliases,
            scene_alias_source,
            scene_match_mode,
        };

        // Single SHIORI-defaults completion choke point: applied exactly once,
        // here, so Rust consumers and the Lua exposure path (`@pasta_config` via
        // `custom_fields`) see the same post-completion state. Do NOT call
        // `apply_shiori_defaults` anywhere else.
        config.apply_shiori_defaults();

        Ok(config)
    }

    /// Read `[scene.alias]` into the effective alias table and its source.
    ///
    /// No `alias` table → builtin default. Written rows are laid over the
    /// builtin default per key (`SceneAliasTable::with_written`); the source
    /// stays `BuiltinDefault` for a header-only table and becomes `PastaToml`
    /// ("written rows laid over the default") once at least one row is written.
    /// Type mismatches come from toml with line/column; semantic errors (empty
    /// name, duplicate, chain, conflicts with the default) get the written
    /// target key, the alias and the alias's line number appended.
    fn parse_scene_aliases(
        content: &str,
    ) -> Result<(SceneAliasTable, SceneAliasSource), toml::de::Error> {
        let probe: SceneProbe = toml::from_str(content)?;
        let Some(map) = probe.scene.and_then(|s| s.alias) else {
            return Ok((
                SceneAliasTable::builtin_default(),
                SceneAliasSource::BuiltinDefault,
            ));
        };

        let entries = map.iter().map(|(target, aliases)| {
            (
                target.clone(),
                aliases
                    .iter()
                    .map(|a| a.get_ref().clone())
                    .collect::<Vec<_>>(),
            )
        });
        let table = SceneAliasTable::with_written(entries).map_err(|e| {
            // Locate the aliases the error is about, with their line numbers.
            let hit = |target: &str, alias: &str| match &e {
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
            let locations: Vec<String> = map
                .iter()
                .flat_map(|(target, aliases)| aliases.iter().map(move |a| (target, a)))
                .filter(|(target, a)| hit(target, a.get_ref()))
                .map(|(target, a)| {
                    let line = content[..a.span().start].matches('\n').count() + 1;
                    format!("[scene.alias] {target} = \"{}\" (line {line})", a.get_ref())
                })
                .collect();
            if locations.is_empty() {
                serde::de::Error::custom(e)
            } else {
                serde::de::Error::custom(format!("{e}; at {}", locations.join(", ")))
            }
        })?;
        let source = if map.is_empty() {
            SceneAliasSource::BuiltinDefault
        } else {
            SceneAliasSource::PastaToml
        };
        Ok((table, source))
    }

    /// `[scene] match` を読む。書かなければ前方一致。
    fn parse_scene_match_mode(content: &str) -> Result<SceneMatchMode, toml::de::Error> {
        let probe: SceneProbe = toml::from_str(content)?;
        let Some(v) = probe.scene.and_then(|s| s.match_mode) else {
            return Ok(SceneMatchMode::default());
        };
        SceneMatchMode::from_written(&written_cue_value(v.get_ref())).map_err(|e| {
            let line = content[..v.span().start].matches('\n').count() + 1;
            serde::de::Error::custom(format!("{e}; at [scene] match (line {line})"))
        })
    }

    /// `[cue.alias]` を確かめる。表そのものは `custom_fields` に残って Lua へ渡る。
    fn check_cue_aliases(content: &str) -> Result<(), toml::de::Error> {
        let probe: CueProbe = toml::from_str(content)?;
        let Some(rows) = probe.cue.and_then(|c| c.alias) else {
            return Ok(());
        };
        let written = rows
            .iter()
            .map(|(name, v)| (name.as_str(), written_cue_row(v.get_ref())));
        CueAliasTable::from_written(written, pasta_dsl::parser::is_id).map_err(|e| {
            match rows.get(e.name()) {
                Some(v) => {
                    let line = content[..v.span().start].matches('\n').count() + 1;
                    serde::de::Error::custom(e.at_line(line))
                }
                None => serde::de::Error::custom(e),
            }
        })?;
        Ok(())
    }

    /// Fill missing SHIORI-profile defaults into `custom_fields`.
    ///
    /// Normalizes the `[ghost]` section by filling **only the missing keys** from
    /// [`GhostConfig::default()`] (the SSOT) without overwriting values the author
    /// wrote. If the `[ghost]` table is absent it is created and all five keys are
    /// filled (so `@pasta_config.ghost.*` always exists).
    ///
    /// Idempotent. Engine-profile-only sections (`[package]`) and every
    /// non-`[ghost]` section are left untouched; `[ghost]` keeps flowing through
    /// `custom_fields` to Lua.
    ///
    /// Invoked exactly once, from [`PastaConfig::parse`]; it must not be called
    /// from anywhere else.
    fn apply_shiori_defaults(&mut self) {
        let defaults = GhostConfig::default();

        // Ensure the `ghost` entry exists as a table, then fill only missing
        // keys. `entry(..).or_insert_with(..)` keeps an existing table (and its
        // explicit values) intact, guaranteeing idempotence and non-override.
        let ghost = self
            .custom_fields
            .entry("ghost")
            .or_insert_with(|| toml::Value::Table(toml::Table::new()));

        if let Some(ghost) = ghost.as_table_mut() {
            ghost
                .entry("talk_interval_min")
                .or_insert_with(|| toml::Value::Integer(defaults.talk_interval_min));
            ghost
                .entry("talk_interval_max")
                .or_insert_with(|| toml::Value::Integer(defaults.talk_interval_max));
            ghost
                .entry("hour_margin")
                .or_insert_with(|| toml::Value::Integer(defaults.hour_margin));
            ghost
                .entry("spot_newlines")
                .or_insert_with(|| toml::Value::Float(defaults.spot_newlines));
            ghost
                .entry("choice_newlines")
                .or_insert_with(|| toml::Value::Float(defaults.choice_newlines));
            ghost
                .entry("after_choice_newlines")
                .or_insert_with(|| toml::Value::Float(defaults.after_choice_newlines));
            ghost
                .entry("line_newlines")
                .or_insert_with(|| toml::Value::Float(defaults.line_newlines));
        }

        // `[actor]` is the single SHIORI-required section. Its value (name/spot) is
        // ghost-specific and cannot be defaulted, so a missing one does not block
        // startup: emit ONE lightweight warning, generic (no file paths, no secrets).
        let has_actor_table = self
            .custom_fields
            .get("actor")
            .is_some_and(toml::Value::is_table);
        if !has_actor_table {
            tracing::warn!(
                "No [actor] section is defined in pasta.toml. \
                 At least one [actor] is required for the ghost to act as a SHIORI; \
                 without it the ghost may not function correctly."
            );
        }
    }

    /// Get a custom configuration section by key.
    ///
    /// Deserializes a TOML section into the target type.
    /// Returns `None` if the section is missing or cannot be deserialized.
    fn get_custom_config<T: serde::de::DeserializeOwned>(&self, key: &str) -> Option<T> {
        self.custom_fields
            .get(key)
            .and_then(|v| v.clone().try_into().ok())
    }

    /// Get logging configuration from `[logging]` section.
    pub fn logging(&self) -> Option<LoggingConfig> {
        self.get_custom_config("logging")
    }

    /// Get persistence configuration from `[persistence]` section.
    pub fn persistence(&self) -> Option<PersistenceConfig> {
        self.get_custom_config("persistence")
    }

    /// Get talk configuration from `[talk]` section.
    pub fn talk(&self) -> Option<TalkConfig> {
        self.get_custom_config("talk")
    }

    /// Get debug configuration from `[debug]` section.
    ///
    /// Returns `None` if the `[debug]` section is absent. When present, missing
    /// fields fall back to their serde defaults (`enabled = false`).
    pub fn debug(&self) -> Option<DebugFileConfig> {
        self.get_custom_config("debug")
    }

    /// Create from TOML string.
    #[allow(
        clippy::should_implement_trait,
        reason = "Public API stability: keep the existing inherent from_str constructor name without renaming"
    )]
    pub fn from_str(s: &str) -> Result<Self, toml::de::Error> {
        Self::parse(s)
    }
}

/// Loader-specific configuration (`[loader]` section).
#[derive(Debug, Clone, Deserialize)]
pub struct LoaderConfig {
    /// Pasta file discovery patterns (default: ["dic/**/*.pasta"])
    #[serde(default = "default_pasta_patterns")]
    pub pasta_patterns: Vec<String>,

    /// Lua module search paths in priority order
    #[serde(default = "default_lua_search_paths")]
    pub lua_search_paths: Vec<String>,

    /// Directory for transpiled output (default: "profile/pasta/cache/lua")
    #[serde(default = "default_transpiled_output_dir")]
    pub transpiled_output_dir: String,

    /// Debug mode - additionally log processing statistics and orphaned cache paths at load
    /// (orphaned caches are always warned regardless of this flag)
    /// (default: true). Transpiled files are cached regardless of this flag.
    #[serde(default = "default_debug_mode")]
    pub debug_mode: bool,

    /// LuaJIT の FFI を開く（既定 false）。真のときだけ VM に `std_ffi` を足す。
    #[serde(default)]
    pub ffi: bool,
}

impl Default for LoaderConfig {
    fn default() -> Self {
        Self {
            pasta_patterns: default_pasta_patterns(),
            lua_search_paths: default_lua_search_paths(),
            transpiled_output_dir: default_transpiled_output_dir(),
            debug_mode: default_debug_mode(),
            ffi: false,
        }
    }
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

fn default_pasta_patterns() -> Vec<String> {
    vec!["dic/**/*.pasta".to_string()]
}

pub fn default_lua_search_paths() -> Vec<String> {
    vec![
        "profile/pasta/save/lua".to_string(),
        "scripts".to_string(),
        "profile/pasta/pasta_scripts".to_string(),
        "profile/pasta/cache/lua".to_string(),
        "scriptlibs".to_string(),
    ]
}

fn default_transpiled_output_dir() -> String {
    "profile/pasta/cache/lua".to_string()
}

fn default_debug_mode() -> bool {
    true
}

/// Typed custom-field sections (`[logging]`/`[persistence]`/`[talk]`/
/// `[ghost]`/`[debug]`) split out to keep this hub small. Re-exported so the
/// public surface (and `loader::mod` re-exports) stays unchanged.
mod sections;
pub use sections::*;

/// `[actor."name"].font` loading (checked display-style tags).
mod actor_font;

/// Type check of the line-end wait keys in `[talk]` and `[actor."name"]`.
mod line_end_wait;

/// `[save.default]` の書き方の検査。
mod save_default;

#[cfg(test)]
#[path = "../config_tests.rs"]
mod tests;
