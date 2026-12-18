//! Pasta Core - Language-independent registry and utility layer.
//!
//! This crate provides the registry functionality for the Pasta DSL.
//!
//! # Modules
//!
//! - `registry`: Scene and word registries (filled at transpile time and rebuilt at
//!   runtime finalize) and the runtime lookup tables
//! - `error`: Registry-related error types (SceneTableError, WordTableError)
//!
//! # Example
//!
//! ```no_run
//! use pasta_core::registry::{SceneRegistry, WordDefRegistry};
//!
//! let mut scene_reg = SceneRegistry::new();
//! let mut word_reg = WordDefRegistry::new();
//! ```

pub mod actor_font;
pub mod calendar;
pub mod error;
pub mod line_end_wait;
pub mod registry;
pub mod save_default;

// Convenience re-exports
pub use actor_font::{ActorFont, FONT_ATTRIBUTES, FontInput, FontValue};
pub use calendar::{CALENDAR_FILE_NAME, CalendarTable, holiday_name, is_calendar_file_name};
pub use error::{
    ActorFontError, CalendarError, CalendarProblem, FontValueProblem, SceneAliasError,
    SceneTableError, WordTableError,
};
pub use line_end_wait::LINE_END_WAIT_KEYS;
pub use registry::{
    ArgRule, CueAlias, CueAliasError, CueAliasTable, CueArgError, KNOWN_CUES, KnownCue, LiteralArg,
    TargetRule, WrittenCueAlias, WrittenValue, check_literal,
};
pub use registry::{
    CmpOp, DefaultRandomSelector, MockRandomSelector, RandomSelector, SceneAliasTable, SceneAttr,
    SceneAttrValue, SceneEntry, SceneId, SceneInfo, SceneMatch, SceneMatchError, SceneMatchMode,
    SceneRegistry, SceneScope, SceneTable, WordDefRegistry, WordEntry, WordTable,
};
pub use save_default::{
    ENGINE_SAVE_VARS, EVERY_BOOT_SAVE_VAR, SaveDefaultError, SaveDefaultValue, WrittenSaveDefaults,
    check_save_defaults,
};
