//! Pasta Search Module - Lua bindings for scene and word search.
//!
//! This module provides the `@pasta_search` Lua module that exposes
//! scene and word search functionality from pasta_core.
//!
//! # Module Registration
//!
//! Use `register()` to register the module with a Lua instance:
//!
//! ```rust,ignore
//! use pasta_lua::search;
//!
//! let lua = mlua::Lua::new();
//! search::register(&lua, scene_registry, word_registry, SceneAliasTable::empty(), SceneMatchMode::default())?;
//!
//! // Now Lua scripts can use:
//! // local SEARCH = require "@pasta_search"
//! // local global_name, local_name = SEARCH:search_scene("シーン", "親シーン")
//! ```

mod context;
mod error;
pub(crate) mod scene_cond;

pub use context::{LocalSceneMatch, SceneLookup, SearchContext};
pub use error::SearchError;
pub use scene_cond::split_cond_key;

use mlua::{Lua, Result as LuaResult, Table};
use pasta_core::registry::{SceneAliasTable, SceneMatchMode, SceneRegistry, WordDefRegistry};

/// Create the `@pasta_search` module table.
///
/// This function creates a Lua UserData containing the SearchContext.
/// The SearchContext provides all search methods as Lua methods.
///
/// # Arguments
/// * `lua` - The Lua instance
/// * `scene_registry` - SceneRegistry (from transpilation, or rebuilt by `finalize_scene`)
/// * `word_registry` - WordDefRegistry (from transpilation, or rebuilt by `finalize_scene`)
/// * `aliases` - Global scene name alias table (empty = no aliases)
/// * `mode` - `[scene] match` mode
///
/// # Returns
/// A Lua UserData representing the `@pasta_search` module
pub fn loader(
    lua: &Lua,
    scene_registry: SceneRegistry,
    word_registry: WordDefRegistry,
    aliases: SceneAliasTable,
    mode: SceneMatchMode,
) -> LuaResult<mlua::AnyUserData> {
    // Create SearchContext from registries
    let context =
        SearchContext::with_aliases(scene_registry, word_registry, aliases).with_match_mode(mode);

    // Return the SearchContext directly as UserData
    // This allows SEARCH:method() calls to work correctly
    lua.create_userdata(context)
}

/// Register the `@pasta_search` module with a Lua instance.
///
/// This function calls `loader()` and registers the result in `package.loaded`
/// so that `require "@pasta_search"` returns the module.
///
/// # Arguments
/// * `lua` - The Lua instance
/// * `scene_registry` - SceneRegistry (from transpilation, or rebuilt by `finalize_scene`)
/// * `word_registry` - WordDefRegistry (from transpilation, or rebuilt by `finalize_scene`)
/// * `aliases` - Global scene name alias table (empty = no aliases)
/// * `mode` - `[scene] match` mode
///
/// # Returns
/// The registered module (UserData)
pub fn register(
    lua: &Lua,
    scene_registry: SceneRegistry,
    word_registry: WordDefRegistry,
    aliases: SceneAliasTable,
    mode: SceneMatchMode,
) -> LuaResult<mlua::AnyUserData> {
    let module = loader(lua, scene_registry, word_registry, aliases, mode)?;

    // Register in package.loaded for require "@pasta_search"
    let package: Table = lua.globals().get("package")?;
    let loaded: Table = package.get("loaded")?;
    loaded.set("@pasta_search", module.clone())?;

    Ok(module)
}
