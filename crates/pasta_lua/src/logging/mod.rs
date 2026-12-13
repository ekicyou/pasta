//! Logging module for pasta_lua.
//!
//! Provides instance-specific logging to a fixed-name file, rotated daily,
//! and a global registry for multi-instance log routing.
//!
//! # Components
//!
//! - `PastaLogger` - Instance-specific file logger (fixed file name, rotated daily)
//! - `GlobalLoggerRegistry` - Singleton registry for log routing
//! - `LoadDirGuard` - RAII guard for setting log context

mod logger;
mod registry;
mod tracing_init;

pub use logger::PastaLogger;
pub use registry::{
    ClaimToken, GlobalLoggerRegistry, LoadDirGuard, RoutingWriter, get_current_load_dir,
    set_current_load_dir,
};
pub use tracing_init::{
    DEBUG_STATE_TARGET, LOAD_ENTRY_TARGET, init_tracing, update_tracing_filter,
};
