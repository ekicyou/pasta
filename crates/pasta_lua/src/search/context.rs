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
mod tests {
    use super::*;

    /// Build a SearchContext with a small fixed dataset:
    /// - Global scenes: 挨拶 (×2), メイン (with local 選択肢)
    /// - Global words: 場所 = [東京, 大阪]
    /// - Local words (メイン_1): 挨拶 = [やあ]
    fn create_test_search_context() -> SearchContext {
        let mut scene_registry = SceneRegistry::new();
        scene_registry.register_global("挨拶", Vec::new());
        scene_registry.register_global("挨拶", Vec::new());
        let (_, counter) = scene_registry.register_global("メイン", Vec::new());
        scene_registry.register_local("選択肢", "メイン", counter, 1, Vec::new());

        let mut word_registry = WordDefRegistry::new();
        word_registry.register_global("場所", vec!["東京".to_string(), "大阪".to_string()]);
        word_registry.register_local("メイン_1", "挨拶", vec!["やあ".to_string()]);

        SearchContext::new(scene_registry, word_registry)
    }

    #[test]
    fn test_search_scene_global_found() {
        let mut ctx = create_test_search_context();
        // Deterministic order: mock selector [0] keeps candidate order.
        ctx.set_scene_selector(Some(vec![0])).unwrap();

        let result = ctx.search_scene("メイン", None).unwrap();
        assert_eq!(
            result,
            Some(("メイン_1".to_string(), "__start__".to_string()))
        );
    }

    #[test]
    fn test_search_scene_not_found_returns_none() {
        let mut ctx = create_test_search_context();
        let result = ctx.search_scene("存在しない", None).unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn test_search_scene_local_found() {
        let mut ctx = create_test_search_context();
        let result = ctx.search_scene("選択肢", Some("メイン_1")).unwrap();
        assert_eq!(
            result,
            Some(("メイン_1".to_string(), "選択肢_1".to_string()))
        );
    }

    #[test]
    fn test_search_scene_with_parent_is_local_only() {
        // Documents actual behavior: when a parent scope is given, the
        // search is local-only — a name that exists only globally is NOT
        // found via fallback (collect_scene_candidates has no fallback).
        let mut ctx = create_test_search_context();
        let result = ctx.search_scene("挨拶", Some("メイン_1")).unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn test_search_scene_global_excludes_local_keys() {
        // A global search for a ':'-prefixed name must not hit the local
        // scene registered under ":メイン_1:選択肢_1".
        let mut ctx = create_test_search_context();
        let result = ctx.search_scene(":メイン_1:選択肢", None).unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn test_search_scene_empty_name_is_error() {
        // Empty search key is InvalidScene in pasta_core, which is not a
        // not-found variant and must surface as Err.
        let mut ctx = create_test_search_context();
        let result = ctx.search_scene("", None);
        assert!(matches!(result, Err(SearchError::SceneTableError(_))));
    }

    #[test]
    fn test_search_scene_sequential_no_repeat_with_mock_selector() {
        // With mock selector [0] (candidate order), candidates with the same prefix
        // are consumed sequentially without repetition until exhausted.
        let mut ctx = create_test_search_context();
        ctx.set_scene_selector(Some(vec![0])).unwrap();

        let first = ctx.search_scene("挨拶", None).unwrap().unwrap();
        let second = ctx.search_scene("挨拶", None).unwrap().unwrap();
        assert_eq!(first.0, "挨拶_1");
        assert_eq!(second.0, "挨拶_2");

        // Third call wraps around after the cache is exhausted.
        let third = ctx.search_scene("挨拶", None).unwrap().unwrap();
        assert_eq!(third.0, "挨拶_1");
    }

    /// Registered name of the global scene `会話・朝` (same form before and
    /// after finalize).
    const SYMBOL_GLOBAL: &str = "会話_朝_1";

    /// Build contexts holding a global scene `会話・朝` with a local scene
    /// `選択・A`, in both registry shapes: transpile-time (`register_global` /
    /// `register_local`) and finalized (`register_global_raw`). Both shapes
    /// yield the registered name [`SYMBOL_GLOBAL`].
    fn create_symbol_name_contexts() -> Vec<SearchContext> {
        let mut transpiled = SceneRegistry::new();
        let (_, counter) = transpiled.register_global("会話・朝", Vec::new());
        transpiled.register_local("選択・A", "会話・朝", counter, 1, Vec::new());

        let mut finalized = SceneRegistry::new();
        finalized.register_global_raw(
            SYMBOL_GLOBAL,
            &[
                ("__start__".to_string(), Vec::new()),
                ("選択_A_1".to_string(), Vec::new()),
            ],
            Vec::new(),
        );

        [transpiled, finalized]
            .into_iter()
            .map(|r| SearchContext::new(r, WordDefRegistry::new()))
            .collect()
    }

    #[test]
    fn test_search_scene_symbol_global_name_and_prefix() {
        let expected = Some((SYMBOL_GLOBAL.to_string(), "__start__".to_string()));
        for mut ctx in create_symbol_name_contexts() {
            assert_eq!(ctx.search_scene("会話・朝", None).unwrap(), expected);
            assert_eq!(ctx.search_scene("会話・", None).unwrap(), expected);
        }
    }

    #[test]
    fn test_search_scene_symbol_local_name_and_prefix() {
        // The parent (registered name) is passed through unchanged.
        let expected = Some((SYMBOL_GLOBAL.to_string(), "選択_A_1".to_string()));
        for mut ctx in create_symbol_name_contexts() {
            let parent = Some(SYMBOL_GLOBAL);
            assert_eq!(ctx.search_scene("選択・A", parent).unwrap(), expected);
            assert_eq!(ctx.search_scene("選択・", parent).unwrap(), expected);
        }
    }

    #[test]
    fn test_search_scene_registered_name_is_treated_as_name() {
        // 第 1 引数の登録名は作者が書いた名前として扱う。
        // 検索キーは通し番号を除いた名前なので、登録名ではそのシーンに当たらない。
        for mut ctx in create_symbol_name_contexts() {
            assert_eq!(ctx.search_scene(SYMBOL_GLOBAL, None).unwrap(), None);
            assert_eq!(
                ctx.search_scene("選択_A_1", Some(SYMBOL_GLOBAL)).unwrap(),
                None
            );
        }
    }

    #[test]
    fn test_search_scene_overlapping_sanitized_names_share_candidates() {
        // `会話・朝` and `会話_朝` sanitize to the same name, so either name
        // yields both scenes, each once, in sequential consumption. Both
        // registry shapes give the same registered names.
        let build = |finalized: bool| {
            let mut registry = SceneRegistry::new();
            if finalized {
                registry.register_global_raw("会話_朝_1", &[], Vec::new());
                registry.register_global_raw("会話_朝_2", &[], Vec::new());
            } else {
                registry.register_global("会話・朝", Vec::new());
                registry.register_global("会話_朝", Vec::new());
            }
            let mut ctx = SearchContext::new(registry, WordDefRegistry::new());
            ctx.set_scene_selector(Some(vec![0])).unwrap();
            ctx
        };

        let expected = ["会話_朝_1", "会話_朝_2"];
        for finalized in [false, true] {
            for name in ["会話・朝", "会話_朝"] {
                let mut ctx = build(finalized);
                let mut got: Vec<String> = (0..2)
                    .map(|_| ctx.search_scene(name, None).unwrap().unwrap().0)
                    .collect();
                got.sort();
                assert_eq!(got, expected, "name={name} finalized={finalized}");
            }
        }
    }

    #[test]
    fn test_search_word_deterministic_with_mock_selector() {
        // Mock selector [0] keeps candidate order: words come back in registration
        // order, sequentially, without repetition until exhausted.
        let mut ctx = create_test_search_context();
        ctx.set_word_selector(Some(vec![0])).unwrap();

        let first = ctx.search_word("場所", None).unwrap();
        let second = ctx.search_word("場所", None).unwrap();
        assert_eq!(first, Some("東京".to_string()));
        assert_eq!(second, Some("大阪".to_string()));
    }

    #[test]
    fn test_search_word_local_scope() {
        let mut ctx = create_test_search_context();
        let result = ctx.search_word("挨拶", Some("メイン_1")).unwrap();
        assert_eq!(result, Some("やあ".to_string()));
    }

    #[test]
    fn test_search_word_with_parent_is_local_only() {
        // Documents actual behavior: a global-only word is not visible when
        // a parent scope is specified (no local→global fallback).
        let mut ctx = create_test_search_context();
        let result = ctx.search_word("場所", Some("メイン_1")).unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn test_search_word_not_found_returns_none() {
        let mut ctx = create_test_search_context();
        let result = ctx.search_word("存在しない単語", None).unwrap();
        assert_eq!(result, None);
    }

    /// Build a SearchContext holding only the given actor words
    /// `(actor_name, word_name, value)`, with a mock word selector.
    fn create_actor_word_context(words: &[(&str, &str, &str)]) -> SearchContext {
        let mut word_registry = WordDefRegistry::new();
        for (actor, name, value) in words {
            word_registry.register_actor(actor, name, vec![value.to_string()]);
        }
        let mut ctx = SearchContext::new(SceneRegistry::new(), word_registry);
        ctx.set_word_selector(Some(vec![0])).unwrap();
        ctx
    }

    #[test]
    fn test_search_word_actor_scope_with_symbol() {
        // The scope is built by actor.lua from the raw actor name.
        let mut ctx = create_actor_word_context(&[("さくら・改", "通常", "\\s[0]")]);
        let scope = Some("__actor_さくら・改__");
        assert_eq!(
            ctx.search_word("通常", scope).unwrap(),
            Some("\\s[0]".to_string())
        );
        assert_eq!(ctx.search_word("存在しない", scope).unwrap(), None);
    }

    #[test]
    fn test_search_word_actor_scope_colon_not_confused() {
        // Actor `a__:b` word `x` vs actor `a` word `b__:x`: the scope's `:`
        // becomes `_`, the word key is not sanitized.
        let mut ctx = create_actor_word_context(&[("a__:b", "x", "AB_X"), ("a", "b__:x", "A_BX")]);
        assert_eq!(
            ctx.search_word("x", Some("__actor_a__:b__")).unwrap(),
            Some("AB_X".to_string())
        );
        assert_eq!(
            ctx.search_word("b__:x", Some("__actor_a__")).unwrap(),
            Some("A_BX".to_string())
        );
    }

    #[test]
    fn test_search_word_overlapping_actor_names_share_dictionary() {
        // `さくら・改` and `さくら_改` sanitize to the same name, so either
        // actor's scope yields both words, each once, in sequential consumption.
        for actor in ["さくら・改", "さくら_改"] {
            let mut ctx = create_actor_word_context(&[
                ("さくら・改", "通常", "A"),
                ("さくら_改", "通常", "B"),
            ]);
            let scope = format!("__actor_{actor}__");
            let mut got: Vec<String> = (0..2)
                .map(|_| ctx.search_word("通常", Some(&scope)).unwrap().unwrap())
                .collect();
            got.sort();
            assert_eq!(got, ["A", "B"], "actor={actor}");
        }
    }

    #[test]
    fn test_register_then_search_by_raw_name_round_trip() {
        // Registration and search must share one matching rule: whatever
        // the raw name, registering it and searching by the same raw name
        // finds it. Fails if either side alone changes the rule.
        for sym in ["・", "·", "＿", "-", ":", " ", "！"] {
            let global = format!("会話{sym}朝");
            let local = format!("選択{sym}A");
            let actor = format!("さくら{sym}改");

            let mut scenes = SceneRegistry::new();
            let (_, counter) = scenes.register_global(&global, Vec::new());
            scenes.register_local(&local, &global, counter, 1, Vec::new());
            let mut words = WordDefRegistry::new();
            words.register_actor(&actor, "通常", vec!["\\s[0]".to_string()]);
            let mut ctx = SearchContext::new(scenes, words);

            let (parent, _) = ctx
                .search_scene(&global, None)
                .unwrap()
                .unwrap_or_else(|| panic!("global not found: sym={sym:?}"));
            assert!(
                ctx.search_scene(&local, Some(&parent)).unwrap().is_some(),
                "local not found: sym={sym:?}"
            );
            assert_eq!(
                ctx.search_word("通常", Some(&format!("__actor_{actor}__")))
                    .unwrap(),
                Some("\\s[0]".to_string()),
                "actor word not found: sym={sym:?}"
            );
        }
    }

    /// Build a context with the given alias table holding global scenes
    /// `OnTalk`, `OnTalk朝`, `会話・朝` and `メイン` (with local `会話`),
    /// global word `会話`, mock selectors.
    fn create_alias_context(aliases: SceneAliasTable) -> SearchContext {
        let mut scenes = SceneRegistry::new();
        scenes.register_global("OnTalk", Vec::new());
        scenes.register_global("OnTalk朝", Vec::new());
        scenes.register_global("会話・朝", Vec::new());
        let (_, counter) = scenes.register_global("メイン", Vec::new());
        scenes.register_local("会話", "メイン", counter, 1, Vec::new());
        let mut words = WordDefRegistry::new();
        words.register_global("会話", vec!["こんにちは".to_string()]);

        let mut ctx = SearchContext::with_aliases(scenes, words, aliases);
        ctx.set_scene_selector(Some(vec![0])).unwrap();
        ctx.set_word_selector(Some(vec![0])).unwrap();
        ctx
    }

    /// Global names returned by `n` consecutive global searches, deduplicated.
    fn global_hits(ctx: &mut SearchContext, name: &str, n: usize) -> Vec<String> {
        let mut got: Vec<String> = (0..n)
            .filter_map(|_| ctx.search_scene(name, None).unwrap().map(|(g, _)| g))
            .collect();
        got.sort();
        got.dedup();
        got
    }

    #[test]
    fn test_alias_global_search_replaces_written_name() {
        // `会話` is searched as `OnTalk` by prefix, so both `OnTalk`
        // and `OnTalk朝` are candidates; `会話・朝` is not.
        let mut ctx = create_alias_context(SceneAliasTable::builtin_default());
        assert_eq!(global_hits(&mut ctx, "会話", 4), ["OnTalk_1", "OnTalk朝_1"]);

        // Same candidates as searching the target name directly.
        let mut ctx = create_alias_context(SceneAliasTable::builtin_default());
        assert_eq!(
            global_hits(&mut ctx, "OnTalk", 4),
            ["OnTalk_1", "OnTalk朝_1"]
        );
    }

    #[test]
    fn test_alias_not_applied_to_longer_written_name() {
        // `会話・朝` is not an exact alias match; only its own scene hits.
        let mut ctx = create_alias_context(SceneAliasTable::builtin_default());
        assert_eq!(global_hits(&mut ctx, "会話・朝", 3), ["会話_朝_1"]);
    }

    #[test]
    fn test_alias_not_applied_to_local_search_or_words() {
        // a parent scope or a word search ignores the alias table.
        let mut ctx = create_alias_context(SceneAliasTable::builtin_default());
        assert_eq!(
            ctx.search_scene("会話", Some("メイン_1")).unwrap(),
            Some(("メイン_1".to_string(), "会話_1".to_string()))
        );
        assert_eq!(
            ctx.search_word("会話", None).unwrap(),
            Some("こんにちは".to_string())
        );
    }

    #[test]
    fn test_empty_alias_table_keeps_written_name() {
        // `new` and an explicit empty table both search the written name.
        let mut ctx = create_alias_context(SceneAliasTable::empty());
        assert_eq!(global_hits(&mut ctx, "会話", 3), ["会話_朝_1"]);

        let mut scenes = SceneRegistry::new();
        scenes.register_global("OnTalk", Vec::new());
        let mut ctx = SearchContext::new(scenes, WordDefRegistry::new());
        assert_eq!(ctx.search_scene("会話", None).unwrap(), None);
        assert!(ctx.search_scene("OnTalk", None).unwrap().is_some());
    }

    #[tracing_test::traced_test]
    #[test]
    fn test_alias_miss_logs_both_names() {
        // a miss after replacement records the written and resolved names.
        let mut ctx = SearchContext::with_aliases(
            SceneRegistry::new(),
            WordDefRegistry::new(),
            SceneAliasTable::builtin_default(),
        );
        assert_eq!(ctx.search_scene("会話", None).unwrap(), None);
        assert!(logs_contain("Scene not found (alias applied)"));
        assert!(logs_contain("name=会話"));
        assert!(logs_contain("resolved=OnTalk"));
    }

    #[tracing_test::traced_test]
    #[test]
    fn test_plain_miss_does_not_log() {
        // Without a replacement, a miss stays silent as before.
        let mut ctx = SearchContext::with_aliases(
            SceneRegistry::new(),
            WordDefRegistry::new(),
            SceneAliasTable::builtin_default(),
        );
        assert_eq!(ctx.search_scene("存在しない", None).unwrap(), None);
        assert!(!logs_contain("alias applied"));
    }

    /// 大域 `会話・朝` を 2 つ（1 つ目はローカル無し、2 つ目にローカル `挨拶・A` を 2 つ）、
    /// 大域 `OnTalk`（ローカル `挨拶`）を持ち、組み込みの別名表（会話 → OnTalk）と
    /// 順送りのモックを持つ文脈。
    fn create_local_search_context() -> SearchContext {
        let mut scenes = SceneRegistry::new();
        scenes.register_global("会話・朝", Vec::new());
        let (_, counter) = scenes.register_global("会話・朝", Vec::new());
        scenes.register_local("挨拶・A", "会話・朝", counter, 1, Vec::new());
        scenes.register_local("挨拶・A", "会話・朝", counter, 2, Vec::new());
        let (_, counter) = scenes.register_global("OnTalk", Vec::new());
        scenes.register_local("挨拶", "OnTalk", counter, 1, Vec::new());
        let mut ctx = SearchContext::with_aliases(
            scenes,
            WordDefRegistry::new(),
            SceneAliasTable::builtin_default(),
        );
        ctx.set_scene_selector(Some(vec![0])).unwrap();
        ctx
    }

    fn found(global_name: &str, local_name: &str) -> LocalSceneMatch {
        LocalSceneMatch::Found {
            global_name: global_name.to_string(),
            local_name: local_name.to_string(),
        }
    }

    #[test]
    fn test_search_local_scene_exact_returns_registered_names() {
        // 書いた名前を直し、ローカルを持つ大域だけから選ぶ。
        // 同じ大域の中の同名のローカルは順送り。
        let mut ctx = create_local_search_context();
        let got: Vec<LocalSceneMatch> = (0..3)
            .map(|_| ctx.search_local_scene_exact("会話・朝", "挨拶・A").unwrap())
            .collect();
        assert_eq!(
            got,
            [
                found("会話_朝_2", "挨拶_A_1"),
                found("会話_朝_2", "挨拶_A_2"),
                found("会話_朝_2", "挨拶_A_1"),
            ]
        );
        // 直したあとの名前でも同じものに当たる
        assert_eq!(
            ctx.search_local_scene_exact("会話_朝", "挨拶_A").unwrap(),
            found("会話_朝_2", "挨拶_A_2")
        );
    }

    #[test]
    fn test_search_local_scene_exact_alias_applies_to_global_only() {
        // 大域の名前にだけ別名が当たる
        let mut ctx = create_local_search_context();
        assert_eq!(
            ctx.search_local_scene_exact("会話", "挨拶").unwrap(),
            found("OnTalk_1", "挨拶_1")
        );
        // ローカルの名前 `会話` は OnTalk に置き換わらない
        let mut scenes = SceneRegistry::new();
        let (_, counter) = scenes.register_global("OnTalk", Vec::new());
        scenes.register_local("OnTalk", "OnTalk", counter, 1, Vec::new());
        let mut ctx = SearchContext::with_aliases(
            scenes,
            WordDefRegistry::new(),
            SceneAliasTable::builtin_default(),
        );
        assert_eq!(
            ctx.search_local_scene_exact("OnTalk", "会話").unwrap(),
            LocalSceneMatch::NoLocal
        );
    }

    #[test]
    fn test_search_local_scene_exact_not_found_cases() {
        // 大域が無い／大域はあるがローカルが無い。前方一致はしない。
        let mut ctx = create_local_search_context();
        assert_eq!(
            ctx.search_local_scene_exact("存在しない", "挨拶").unwrap(),
            LocalSceneMatch::NoGlobal
        );
        assert_eq!(
            ctx.search_local_scene_exact("会話・", "挨拶・A").unwrap(),
            LocalSceneMatch::NoGlobal
        );
        assert_eq!(
            ctx.search_local_scene_exact("会話・朝", "挨拶").unwrap(),
            LocalSceneMatch::NoLocal
        );
        assert_eq!(
            ctx.search_local_scene_exact("会話・朝", "存在しない")
                .unwrap(),
            LocalSceneMatch::NoLocal
        );
    }

    #[tracing_test::traced_test]
    #[test]
    fn test_search_local_scene_exact_alias_miss_logs_both_names() {
        let mut ctx = SearchContext::with_aliases(
            SceneRegistry::new(),
            WordDefRegistry::new(),
            SceneAliasTable::builtin_default(),
        );
        assert_eq!(
            ctx.search_local_scene_exact("会話", "挨拶").unwrap(),
            LocalSceneMatch::NoGlobal
        );
        assert!(logs_contain("Scene not found (alias applied)"));
        assert!(logs_contain("name=会話"));
        assert!(logs_contain("resolved=OnTalk"));
    }

    #[test]
    fn test_search_local_scene_exact_lua_method_returns() {
        let lua = mlua::Lua::new();
        lua.globals()
            .set(
                "SEARCH",
                lua.create_userdata(create_local_search_context()).unwrap(),
            )
            .unwrap();
        let call = |g: &str, l: &str| -> (Option<String>, Option<String>) {
            lua.load("return SEARCH:search_local_scene_exact(...)")
                .call((g, l))
                .unwrap()
        };
        let s = |v: &str| Some(v.to_string());
        assert_eq!(call("会話・朝", "挨拶・A"), (s("会話_朝_2"), s("挨拶_A_1")));
        assert_eq!(call("存在しない", "挨拶"), (None, s("global")));
        assert_eq!(call("会話・朝", "挨拶"), (None, s("local")));

        // 内部の失敗（空の名前）は Lua のエラー
        let err = lua
            .load(r#"return SEARCH:search_local_scene_exact("会話・朝", "")"#)
            .exec()
            .unwrap_err();
        assert!(err.to_string().contains("Invalid scene name"), "{err}");
    }

    #[test]
    fn test_choice_conds_met_lua_method() {
        let lua = mlua::Lua::new();
        lua.globals()
            .set(
                "SEARCH",
                lua.create_userdata(create_test_search_context()).unwrap(),
            )
            .unwrap();
        let met: bool = lua
            .load(
                r#"
                local conds = { { key = "＄＊経験値", op = ">=", value = 500 }, { key = "＄初回" } }
                return SEARCH:choice_conds_met(conds, "告白", { ["初回"] = true }, { ["経験値"] = 600 })
                    and not SEARCH:choice_conds_met(conds, "告白", nil, { ["経験値"] = 600 })
                "#,
            )
            .eval()
            .unwrap();
        assert!(met);

        let err = lua
            .load(r#"return SEARCH:choice_conds_met({ { key = "＄x", op = "≧", value = 1 } }, "告白")"#)
            .exec()
            .unwrap_err();
        assert!(
            err.to_string().contains("invalid choice condition item"),
            "{err}"
        );
    }

    #[test]
    fn test_selector_reset_to_default_succeeds() {
        let mut ctx = create_test_search_context();
        ctx.set_scene_selector(Some(vec![0])).unwrap();
        ctx.set_word_selector(Some(vec![0])).unwrap();

        // Reset to default selectors; subsequent searches still succeed.
        ctx.set_scene_selector(None).unwrap();
        ctx.set_word_selector(None).unwrap();

        assert!(ctx.search_scene("メイン", None).unwrap().is_some());
        assert!(ctx.search_word("場所", None).unwrap().is_some());
    }
}
