//! Shared registry module for Pasta.
//!
//! SceneRegistry and WordDefRegistry are filled in two places: by the Lua
//! transpiler's single document-order pass (each item is registered and then its
//! code is generated), and at runtime by `finalize_scene`, which rebuilds them from
//! the Lua-side scene/word collections. The runtime search uses the latter.
//!
//! # Design
//!
//! - SceneRegistry: Tracks scenes and assigns unique IDs
//! - WordDefRegistry: Tracks word definitions
//! - SceneTable: Runtime lookup table for scenes (built from SceneRegistry)
//! - WordTable: Runtime lookup table for words (built from WordDefRegistry)
//! - RandomSelector: Language-agnostic random selection trait

mod cue_alias;
pub mod random;
mod scene_alias;
mod scene_match_mode;
mod scene_registry;
mod scene_table;
mod scene_types;
mod word_registry;
mod word_table;

pub use cue_alias::{
    ArgRule, CueAlias, CueAliasError, CueAliasTable, CueArgError, KNOWN_CUES, KnownCue, LiteralArg,
    TargetRule, WrittenCueAlias, WrittenValue, check_literal,
};
pub use random::{DefaultRandomSelector, MockRandomSelector, RandomSelector};
pub use scene_alias::SceneAliasTable;
pub use scene_match_mode::{SceneMatchError, SceneMatchMode};
pub use scene_registry::{SceneEntry, SceneRegistry};
pub use scene_table::{CondFn, OrderDuplicate, PickWarning, SceneMatch, SceneTable};
pub use scene_types::{
    CmpOp, ORDER_KEYS, PLAY_MODE_KEYS, PLAY_MODE_VALUES, PRIORITY_KEYS, SceneAttr, SceneAttrValue,
    SceneId, SceneInfo, SceneScope, WEIGHT_KEYS, has_conditions, priority_value, scene_order,
    scene_play_mode, scene_priority, scene_weight, split_cond_key, weight_value,
};
pub use word_registry::{WordDefRegistry, WordEntry};
pub use word_table::WordTable;
