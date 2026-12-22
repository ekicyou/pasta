//! SearchContext - UserData for Lua search operations.
//!
//! This module provides the SearchContext struct which manages
//! scene and word search state for each Lua runtime instance.

use super::SearchError;
use super::scene_cond::{choice_conds_met, cond_predicate};
use mlua::{IntoLuaMulti, MultiValue, Table, UserData, UserDataMethods};
use pasta_core::registry::{
    CondFn, DefaultRandomSelector, MockRandomSelector, PickWarning, RandomSelector,
    SceneAliasTable, SceneInfo, SceneMatch, SceneMatchMode, SceneRegistry, SceneTable,
    WordDefRegistry, WordTable, scene_play_mode,
};

/// [`SearchContext::search_scene_where`] の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneLookup {
    /// 登録名の組（グローバルの検索なら local_name は `__start__`）。
    Found {
        global_name: String,
        local_name: String,
    },
    /// その名前のシーンが無い。
    NotFound,
    /// 名前に合うシーンはあるが条件を満たす候補が無い
    Unmet,
}

impl SceneLookup {
    /// 条件なしの口の形（条件を渡さなければ Unmet にならない）
    fn into_option(self) -> Option<(String, String)> {
        match self {
            SceneLookup::Found {
                global_name,
                local_name,
            } => Some((global_name, local_name)),
            SceneLookup::NotFound | SceneLookup::Unmet => None,
        }
    }

    fn into_lua(self, lua: &mlua::Lua) -> mlua::Result<MultiValue> {
        match self {
            SceneLookup::Found {
                global_name,
                local_name,
            } => (global_name, local_name).into_lua_multi(lua),
            SceneLookup::NotFound => Ok(MultiValue::new()),
            SceneLookup::Unmet => (mlua::Value::Nil, "unmet").into_lua_multi(lua),
        }
    }
}

/// [`SearchContext::search_local_scene_exact`] の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalSceneMatch {
    /// 登録名の組（例: ("会話_1", "挨拶_1")）。
    Found {
        global_name: String,
        local_name: String,
    },
    /// その名前の大域シーンが無い。
    NoGlobal,
    /// 大域シーンはあるが、どれもそのローカルシーンを持たない。
    NoLocal,
}

/// SearchContext - manages search state for a Lua runtime instance.
///
/// Each Lua runtime has its own SearchContext with independent
/// SceneTable and WordTable state. This ensures thread safety
/// and isolation between runtime instances.
pub struct SearchContext {
    scene_table: SceneTable,
    word_table: WordTable,
    scene_aliases: SceneAliasTable,
    match_mode: SceneMatchMode,
}

impl SearchContext {
    /// Create a new SearchContext from registries, with an empty scene
    /// alias table (no alias is applied).
    ///
    /// Converts SceneRegistry and WordDefRegistry into runtime tables
    /// with default random selectors.
    pub fn new(scene_registry: SceneRegistry, word_registry: WordDefRegistry) -> Self {
        Self::with_aliases(scene_registry, word_registry, SceneAliasTable::empty())
    }

    /// Create a new SearchContext whose global scene search replaces a
    /// written name that exactly matches an alias in `aliases`.
    pub fn with_aliases(
        scene_registry: SceneRegistry,
        word_registry: WordDefRegistry,
        scene_aliases: SceneAliasTable,
    ) -> Self {
        let scene_table =
            SceneTable::from_scene_registry(scene_registry, Box::new(DefaultRandomSelector::new()));
        let word_table = WordTable::from_word_def_registry(
            word_registry,
            Box::new(DefaultRandomSelector::new()),
        );

        Self {
            scene_table,
            word_table,
            scene_aliases,
            match_mode: SceneMatchMode::default(),
        }
    }

    /// `[scene] match` のモードを決めた文脈を返す。
    pub fn with_match_mode(mut self, mode: SceneMatchMode) -> Self {
        self.match_mode = mode;
        self
    }

    /// 呼び方の種類（`None`・`"exact"`・`"event"`）とモードから比べ方を決める
    fn scene_match(&self, how: Option<&str>) -> Result<SceneMatch, SearchError> {
        match how {
            None => Ok(self.match_mode.for_call(false)),
            Some("exact") => Ok(self.match_mode.for_call(true)),
            Some("event") => Ok(self.match_mode.for_event()),
            Some(other) => Err(invalid_match_kind(&format!("{other:?}"))),
        }
    }

    /// Search for a scene.
    ///
    /// When `global_scene_name` is given, the search is local-only within
    /// that parent scope (no local → global fallback). When it is `None`,
    /// only global scenes are searched.
    ///
    /// `name` is matched with the same rule as registration
    /// (`SceneRegistry::sanitize_name`), so `会話・朝` finds the scene
    /// registered from `＊会話・朝`. `global_scene_name` is a registered name
    /// and is passed through unchanged.
    ///
    /// In the global search only, a `name` that exactly matches an alias is
    /// first replaced by its target (e.g. `会話` → `OnTalk`), then sanitized
    /// and matched by the `[scene] match` mode. A miss after replacement is logged at
    /// warn level with both names.
    ///
    /// # Arguments
    /// * `name` - Search prefix (sanitized before matching)
    /// * `global_scene_name` - Parent scene's registered name, not sanitized (None for global only)
    ///
    /// # Returns
    /// * `Ok(Some((global_name, local_name)))` - Scene found
    /// * `Ok(None)` - No scene found
    /// * `Err(e)` - Internal error
    ///
    /// # Note
    ///
    /// The returned names match the transpiler output format:
    /// - `global_name`: e.g., "メイン_1" (from fn_name before "::")
    /// - `local_name`: e.g., "選択肢_1" or "__start__" (Lua function name format)
    pub fn search_scene(
        &mut self,
        name: &str,
        global_scene_name: Option<&str>,
    ) -> Result<Option<(String, String)>, SearchError> {
        let how = self.match_mode.for_call(false);
        self.search_scene_by(name, global_scene_name, how, None)
            .map(SceneLookup::into_option)
    }

    /// Exact-match version of [`Self::search_scene`].
    ///
    /// Sanitizing, alias replacement (global search only) and the return
    /// shape are the same as `search_scene`; only the candidates differ:
    /// a scene is a candidate only when its key equals the sanitized name
    /// (so `つっつき反応女` does not hit `つっつき反応女の子Head`).
    pub fn search_scene_exact(
        &mut self,
        name: &str,
        global_scene_name: Option<&str>,
    ) -> Result<Option<(String, String)>, SearchError> {
        let how = self.match_mode.for_call(true);
        self.search_scene_by(name, global_scene_name, how, None)
            .map(SceneLookup::into_option)
    }

    /// 条件つきの、比べ方を指定するシーン検索。
    ///
    /// `cond` を満たす候補だけから、優先の段で 1 つ選ぶ。名前に合うシーンはあるが
    /// 満たす候補が無ければ [`SceneLookup::Unmet`]。
    pub fn search_scene_where(
        &mut self,
        name: &str,
        global_scene_name: Option<&str>,
        how: SceneMatch,
        cond: CondFn<'_>,
    ) -> Result<SceneLookup, SearchError> {
        self.search_scene_by(name, global_scene_name, how, Some(cond))
    }

    /// Shared body of `search_scene`, `search_scene_exact` and `search_scene_where`.
    fn search_scene_by(
        &mut self,
        name: &str,
        global_scene_name: Option<&str>,
        how: SceneMatch,
        cond: Option<CondFn<'_>>,
    ) -> Result<SceneLookup, SearchError> {
        // Global search only when there is no parent (local keys starting with
        // ':' are excluded); an exact alias match is replaced before sanitizing.
        // With a parent, local-only search within it (no global fallback).
        let alias = match global_scene_name {
            Some(_) => None,
            None => self.scene_aliases.resolve(name),
        };
        let key = SceneRegistry::sanitize_name(alias.unwrap_or(name));
        let result =
            self.scene_table
                .resolve_scene_id_by(global_scene_name.unwrap_or(""), &key, how, cond);
        Self::warn_pick_fallback(&mut self.scene_table, name);
        match result {
            Ok(scene_id) => {
                let scene = self.scene_table.get_scene(scene_id).ok_or_else(|| {
                    SearchError::InvalidArgument("Scene ID not found".to_string())
                })?;

                // fn_name format: "グローバル名::ローカル名" (e.g. "メイン_1::選択肢_1")
                let (global_name, local_name) = Self::parse_fn_name(&scene.fn_name);
                let local_name = match global_scene_name {
                    Some(_) => local_name,
                    None => "__start__".to_string(),
                };
                Ok(SceneLookup::Found {
                    global_name,
                    local_name,
                })
            }
            Err(pasta_core::SceneTableError::NoMatchingScene { .. }) => {
                tracing::trace!(
                    target: "pasta_lua::search",
                    name = %name,
                    "No scene candidate meets the conditions"
                );
                Ok(SceneLookup::Unmet)
            }
            Err(pasta_core::SceneTableError::SceneNotFound { .. }) => {
                if let Some(target) = alias {
                    tracing::warn!(
                        name = %name,
                        resolved = %target,
                        "Scene not found (alias applied)"
                    );
                }
                Ok(SceneLookup::NotFound)
            }
            Err(e) => Err(SearchError::SceneTableError(e)),
        }
    }

    /// `＞名前` のグローバル検索（`search_scene(name, None)`、モードどおり）が選べる候補の数。
    ///
    /// 別名を当ててから揃える順は `search_scene_by` のグローバルの枝と同じ。
    /// 読むだけで、巡回の控えも属性の絞り込みも通さない。無ければ `0`
    /// （警告なし）。空の名前はエラー。
    pub fn count_scene(&self, name: &str) -> Result<usize, SearchError> {
        self.count_scene_by(name, self.match_mode.for_call(false))
    }

    /// グローバルの完全一致の検索（`search_scene_exact(name, None)`）が選べる
    /// 候補の数。規則は [`Self::count_scene`] と同じ。
    pub fn count_scene_exact(&self, name: &str) -> Result<usize, SearchError> {
        self.count_scene_by(name, self.match_mode.for_call(true))
    }

    fn count_scene_by(&self, name: &str, how: SceneMatch) -> Result<usize, SearchError> {
        let alias = self.scene_aliases.resolve(name);
        let key = SceneRegistry::sanitize_name(alias.unwrap_or(name));
        match self.scene_table.collect_candidates_by("", &key, how) {
            Ok(ids) => Ok(ids.len()),
            Err(pasta_core::SceneTableError::SceneNotFound { .. }) => Ok(0),
            Err(e) => Err(SearchError::SceneTableError(e)),
        }
    }

    /// 大域とローカルの書いた名前から、そのローカルを持つ大域を順送りで選び、
    /// ローカルを完全一致で引く。
    ///
    /// 別名（`[scene.alias]`）は大域の名前にだけ当て、両方の名前を
    /// `SceneRegistry::sanitize_name` で直してから探す。別名を当てて大域が
    /// 無かったときは `search_scene` と同じ警告を出す。
    pub fn search_local_scene_exact(
        &mut self,
        global_name: &str,
        local_name: &str,
    ) -> Result<LocalSceneMatch, SearchError> {
        let alias = self.scene_aliases.resolve(global_name);
        let global_key = SceneRegistry::sanitize_name(alias.unwrap_or(global_name));
        let local_key = SceneRegistry::sanitize_name(local_name);

        let result =
            self.scene_table
                .resolve_global_owning_local_exact(&global_key, &local_key, None);
        Self::warn_pick_fallback(&mut self.scene_table, global_name);
        let global_id = match result {
            Ok(Some(id)) => id,
            Ok(None) => return Ok(LocalSceneMatch::NoLocal),
            Err(
                pasta_core::SceneTableError::SceneNotFound { .. }
                | pasta_core::SceneTableError::NoMatchingScene { .. },
            ) => {
                if let Some(target) = alias {
                    tracing::warn!(
                        name = %global_name,
                        resolved = %target,
                        "Scene not found (alias applied)"
                    );
                }
                return Ok(LocalSceneMatch::NoGlobal);
            }
            Err(e) => return Err(SearchError::SceneTableError(e)),
        };
        let parent = self
            .scene_table
            .get_scene(global_id)
            .map(|scene| Self::parse_fn_name(&scene.fn_name).0)
            .ok_or_else(|| SearchError::InvalidArgument("Scene ID not found".to_string()))?;

        // 選んだ大域の中で、今の完全一致でローカルを選ぶ（同名のローカルは順送り）
        match self.search_scene_exact(&local_key, Some(&parent))? {
            Some((global_name, local_name)) => Ok(LocalSceneMatch::Found {
                global_name,
                local_name,
            }),
            None => Ok(LocalSceneMatch::NoLocal),
        }
    }

    /// 同じ名前の中の番号の重なりがあれば、最初の組を `DuplicateOrder` で返す
    pub fn check_scene_orders(&self) -> Result<(), SearchError> {
        let Some(dup) = self.scene_table.duplicate_orders().into_iter().next() else {
            return Ok(());
        };
        let scenes: Vec<_> = dup
            .scenes
            .iter()
            .filter_map(|&id| self.scene_table.get_scene(id))
            .collect();
        Err(pasta_core::SceneTableError::DuplicateOrder {
            // キーはグローバルなら照合用の名前、ローカルなら `:親の登録名:名前`
            scene: dup.key.rsplit(':').next().unwrap_or_default().to_string(),
            order: dup.order,
            fn_names: scenes.iter().map(|s| s.fn_name.clone()).collect(),
        }
        .into())
    }

    /// 選んだ後の控え（順番を使わずシャッフルへ戻った理由）があれば注意のログに出す
    fn warn_pick_fallback(table: &mut SceneTable, name: &str) {
        let reason = match table.take_pick_warning() {
            None => return,
            Some(PickWarning::OrderMixed) => "順番の有るものと無いものが混ざっている".to_string(),
            Some(PickWarning::OrderDuplicate { order }) => {
                format!("同じ番号 {order} が 2 つ以上ある")
            }
        };
        tracing::warn!(
            target: "pasta_lua::search",
            name = %name,
            reason = %reason,
            "Scene order not used; picked by shuffle"
        );
    }

    /// Parse fn_name to extract global_name and local_name in transpiler output format.
    ///
    /// # Arguments
    /// * `fn_name` - e.g., "メイン_1::選択肢_1" or "メイン_1::__start__"
    ///
    /// # Returns
    /// * `(global_name, local_name)` - e.g., ("メイン_1", "選択肢_1") or ("メイン_1", "__start__")
    fn parse_fn_name(fn_name: &str) -> (String, String) {
        if let Some((global_part, local_part)) = fn_name.split_once("::") {
            let local_name = if local_part == "__start__" {
                "__start__".to_string()
            } else {
                // Return local_part as-is (already in Lua function name format)
                local_part.to_string()
            };
            (global_part.to_string(), local_name)
        } else {
            // Fallback: shouldn't happen with valid fn_name
            (fn_name.to_string(), "__start__".to_string())
        }
    }

    /// Search for a word.
    ///
    /// When `global_scene_name` is given, the search is local-only within
    /// that parent scope (no local → global fallback). When it is `None`,
    /// only global words are searched.
    ///
    /// `global_scene_name` (the scope) is matched with the same rule as
    /// registration (`SceneRegistry::sanitize_name`), so the actor scope
    /// `__actor_さくら・改__` built by actor.lua finds words registered for
    /// `さくら・改`. `name` (the word key) is passed through unchanged.
    ///
    /// # Arguments
    /// * `name` - Search key, not sanitized
    /// * `global_scene_name` - Scope: parent scene's registered name or actor scope, sanitized before matching (None for global only)
    ///
    /// # Returns
    /// * `Ok(Some(word))` - Word found
    /// * `Ok(None)` - No word found
    /// * `Err(e)` - Internal error
    pub fn search_word(
        &mut self,
        name: &str,
        global_scene_name: Option<&str>,
    ) -> Result<Option<String>, SearchError> {
        let module_name = global_scene_name
            .map(SceneRegistry::sanitize_name)
            .unwrap_or_default();

        match self.word_table.search_word(&module_name, name) {
            Ok(word) => Ok(Some(word)),
            Err(pasta_core::WordTableError::WordNotFound { .. }) => Ok(None),
        }
    }

    /// Build a selector: mock for a given sequence, default otherwise.
    fn build_selector(sequence: Option<Vec<usize>>) -> Box<dyn RandomSelector> {
        match sequence {
            Some(seq) => Box::new(MockRandomSelector::new(seq)),
            None => Box::new(DefaultRandomSelector::new()),
        }
    }

    /// Set scene selector for deterministic testing.
    ///
    /// # Arguments
    /// * `sequence` - None to reset to default, Some(vec) for mock selector
    pub fn set_scene_selector(&mut self, sequence: Option<Vec<usize>>) -> Result<(), SearchError> {
        self.scene_table
            .replace_selector(Self::build_selector(sequence));
        Ok(())
    }

    /// Set word selector for deterministic testing.
    ///
    /// # Arguments
    /// * `sequence` - None to reset to default, Some(vec) for mock selector
    pub fn set_word_selector(&mut self, sequence: Option<Vec<usize>>) -> Result<(), SearchError> {
        self.word_table
            .replace_selector(Self::build_selector(sequence));
        Ok(())
    }

    /// `var` と `save` の両方が nil なら述語を渡さない（条件も優先の段も見ない）。
    /// どちらかが表なら述語を渡す（渡されない方は空の表として扱う）
    fn search_scene_lua(
        &mut self,
        (name, gsn, var, save, staged): SceneSearchArgs,
        how: SceneMatch,
    ) -> mlua::Result<SceneLookup> {
        let staged = staged.unwrap_or(false) && gsn.is_none();
        let result = if var.is_none() && save.is_none() && !staged {
            self.search_scene_by(&name, gsn.as_deref(), how, None)
        } else {
            let mut base =
                (var.is_some() || save.is_some()).then(|| cond_predicate(&name, var, save));
            let mut cond = |scene: &SceneInfo| {
                base.as_mut().is_none_or(|c| c(scene))
                    && (!staged
                        || matches!(scene_play_mode(&scene.attributes), Some("演劇" | "設定")))
            };
            self.search_scene_where(&name, gsn.as_deref(), how, &mut cond)
        };
        result.map_err(mlua::Error::from)
    }
}

/// Lua の `search_scene_exact(name, gsn?, var?, save?, staged?)` の引数
type SceneSearchArgs = (
    String,
    Option<String>,
    Option<Table>,
    Option<Table>,
    Option<bool>,
);

/// Lua の `search_scene(name, gsn?, var?, save?, how?, staged?)` の引数
type SceneSearchHowArgs = (
    String,
    Option<String>,
    Option<Table>,
    Option<Table>,
    Option<mlua::Value>,
    Option<bool>,
);

fn invalid_match_kind(found: &str) -> SearchError {
    SearchError::InvalidArgument(format!("invalid scene match kind: {found}"))
}

/// Parse Lua varargs into a selector sequence (all arguments must be
/// non-negative integers). Values beyond `usize` become `usize::MAX`, which
/// every search ignores as out of range.
fn parse_selector_args(args: &MultiValue) -> mlua::Result<Vec<usize>> {
    args.iter()
        .map(|v| {
            let i = v
                .as_integer()
                .ok_or_else(|| mlua::Error::RuntimeError("expected integer argument".into()))?;
            if i < 0 {
                return Err(mlua::Error::RuntimeError(
                    "expected non-negative integer argument".into(),
                ));
            }
            Ok(usize::try_from(i).unwrap_or(usize::MAX))
        })
        .collect()
}

impl UserData for SearchContext {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        // search_scene(name, global_scene_name?, var?, save?, how?, staged?)
        //   -> (global_name, local_name) or nil / nil, "unmet"
        //   how: nil（モードどおり）| "exact" | "event"
        methods.add_method_mut(
            "search_scene",
            |lua, this, (name, gsn, var, save, how, staged): SceneSearchHowArgs| {
                let how = match how {
                    None => this.scene_match(None),
                    Some(mlua::Value::String(s)) => this.scene_match(Some(&s.to_str()?)),
                    Some(other) => Err(invalid_match_kind(other.type_name())),
                }?;
                this.search_scene_lua((name, gsn, var, save, staged), how)?
                    .into_lua(lua)
            },
        );

        // search_scene_exact(name, global_scene_name?, var?, save?, staged?) -> search_scene と同じ
        methods.add_method_mut("search_scene_exact", |lua, this, args: SceneSearchArgs| {
            let how = this.scene_match(Some("exact"))?;
            this.search_scene_lua(args, how)?.into_lua(lua)
        });

        // search_local_scene_exact(global_name, local_name)
        //   -> (global_name, local_name) or nil, "global" / nil, "local"
        methods.add_method_mut(
            "search_local_scene_exact",
            |lua, this, (global_name, local_name): (String, String)| match this
                .search_local_scene_exact(&global_name, &local_name)
                .map_err(mlua::Error::from)?
            {
                LocalSceneMatch::Found {
                    global_name,
                    local_name,
                } => (global_name, local_name).into_lua_multi(lua),
                LocalSceneMatch::NoGlobal => (mlua::Value::Nil, "global").into_lua_multi(lua),
                LocalSceneMatch::NoLocal => (mlua::Value::Nil, "local").into_lua_multi(lua),
            },
        );

        // count_scene(name) -> integer（＞名前 のグローバル検索の候補の数、モードどおり）
        methods.add_method("count_scene", |_lua, this, name: String| {
            this.count_scene(&name).map_err(mlua::Error::from)
        });

        // count_scene_exact(name) -> integer（完全一致の候補の数）
        methods.add_method("count_scene_exact", |_lua, this, name: String| {
            this.count_scene_exact(&name).map_err(mlua::Error::from)
        });

        // search_word(name, global_scene_name?) -> string or nil
        methods.add_method_mut(
            "search_word",
            |lua, this, (name, global_scene_name): (String, Option<String>)| match this
                .search_word(&name, global_scene_name.as_deref())
            {
                Ok(Some(word)) => word.into_lua_multi(lua),
                Ok(None) => Ok(MultiValue::new()),
                Err(e) => Err(mlua::Error::from(e)),
            },
        );

        // scene_aliases() -> { [置き換え先] = { 別名, ... } }（別名は辞書順。毎回新しい表）
        methods.add_method("scene_aliases", |lua, this, ()| {
            lua.create_table_from(this.scene_aliases.entries())
        });

        // choice_conds_met(conds, target, var?, save?) -> boolean
        methods.add_method(
            "choice_conds_met",
            |_lua, _this, (conds, target, var, save): (Table, String, Option<Table>, Option<Table>)| {
                choice_conds_met(&conds, &target, var.as_ref(), save.as_ref())
            },
        );

        // set_scene_selector(n1, n2, ...) or set_scene_selector() to reset
        methods.add_method_mut("set_scene_selector", |_lua, this, args: MultiValue| {
            if args.is_empty() {
                this.set_scene_selector(None).map_err(mlua::Error::from)?;
            } else {
                let sequence = parse_selector_args(&args)?;
                this.set_scene_selector(Some(sequence))
                    .map_err(mlua::Error::from)?;
            }
            Ok(())
        });

        // set_word_selector(n1, n2, ...) or set_word_selector() to reset
        methods.add_method_mut("set_word_selector", |_lua, this, args: MultiValue| {
            if args.is_empty() {
                this.set_word_selector(None).map_err(mlua::Error::from)?;
            } else {
                let sequence = parse_selector_args(&args)?;
                this.set_word_selector(Some(sequence))
                    .map_err(mlua::Error::from)?;
            }
            Ok(())
        });
    }
}

#[cfg(test)]
#[path = "context_tests.rs"]
mod tests;
