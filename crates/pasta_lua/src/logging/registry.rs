//! Global Logger Registry - Manages multiple PastaLogger instances.
//!
//! This module provides a singleton registry for PastaLogger instances,
//! allowing log routing based on the current load_dir context.
//!
//! # Routing rules
//!
//! Each log event is routed by the calling thread's load_dir context:
//!
//! 1. Context set -> the logger registered for that load_dir; discarded if
//!    none is registered (never written to another instance's logger).
//! 2. No context and exactly one logger registered -> that logger.
//! 3. Otherwise (no context with zero or two or more loggers) -> discarded.
//!
//! Discarded output still reports success. Threads that know their load_dir
//! (actor threads, the loader) set the context with [`LoadDirGuard`] so that
//! routing stays correct when several loggers are registered.
//!
//! # 項目と占有
//!
//! 表の 1 項目は「ロガー（無いこともある）＋量の設定＋世代」。項目が在ること＝そのディレクトリが
//! 占有されていること。`try_claim` は項目が無いときだけ札（[`ClaimToken`]）を返し、
//! `release_claim` は札の世代が今の世代と同じときだけ項目を消す。量の判定も上の選び方で選んだ
//! 項目の量の設定で行う。
//!
//! # Usage
//!
//! Applications using pasta_lua (SHIORI DLLs, CLI tools, etc.) can register
//! their PastaLogger instances with this registry for centralized log routing.
//!
//! ```rust,ignore
//! use pasta_lua::logging::{GlobalLoggerRegistry, LoadDirGuard, PastaLogger};
//!
//! // Register a logger for a specific load_dir
//! let logger = Arc::new(PastaLogger::new(load_dir, config)?);
//! GlobalLoggerRegistry::instance().register(load_dir.clone(), logger);
//!
//! // Set context for log routing
//! let _guard = LoadDirGuard::new(load_dir);
//! tracing::info!("This goes to the registered logger");
//! ```

use super::PastaLogger;
use super::tracing_init::build_filter;
use crate::loader::LoggingConfig;
use std::collections::HashMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use tracing::Metadata;
use tracing_subscriber::filter::{EnvFilter, LevelFilter};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::Context;

/// Global singleton instance of the logger registry.
static REGISTRY: OnceLock<GlobalLoggerRegistry> = OnceLock::new();

/// 表の 1 項目（ゴーストのディレクトリ 1 つ）。項目が在ること＝占有されていること。
struct Entry {
    /// 書き先のロガー（占有だけでまだ無いこともある）
    logger: Option<Arc<PastaLogger>>,
    /// この項目の量の設定
    filter: EnvFilter,
    /// 占有の世代（札と比べる）
    generation: u64,
}

/// ディレクトリ→項目の表と、世代の数。
#[derive(Default)]
struct Table {
    entries: HashMap<PathBuf, Entry>,
    /// 次に配る世代。項目を消しても戻さないので、古い札が新しい項目と重ならない
    next_generation: u64,
}

impl Table {
    fn new_generation(&mut self) -> u64 {
        self.next_generation += 1;
        self.next_generation
    }

    /// 項目が無ければ「ロガー無し・既定の量」で新しい世代の項目を足す
    fn entry_or_default(&mut self, load_dir: PathBuf) -> &mut Entry {
        if !self.entries.contains_key(&load_dir) {
            let generation = self.new_generation();
            self.entries.insert(
                load_dir.clone(),
                Entry {
                    logger: None,
                    filter: build_filter(&LoggingConfig::default()),
                    generation,
                },
            );
        }
        self.entries.get_mut(&load_dir).expect("inserted above")
    }

    /// 項目の選び方: 文脈があればその項目。無ければロガーを持つ項目がちょうど 1 つならそれ。
    /// ほかは選ばない（ほかのゴーストの設定へ逃げない）。
    fn select(&self, context: Option<&Path>) -> Option<&Entry> {
        match context {
            Some(dir) => self.entries.get(dir),
            None => {
                let mut with_logger = self.entries.values().filter(|e| e.logger.is_some());
                match (with_logger.next(), with_logger.next()) {
                    (Some(entry), None) => Some(entry),
                    _ => None,
                }
            }
        }
    }
}

/// ディレクトリの占有の札（鍵＋世代）。
///
/// [`GlobalLoggerRegistry::release_claim`] は、札の世代が項目の今の世代と同じときだけ項目を消す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimToken {
    load_dir: PathBuf,
    generation: u64,
}

/// Global Logger Registry - ディレクトリごとのロガー・量の設定・占有を 1 つの表で持つ。
///
/// Each application instance registers its PastaLogger with load_dir as key.
/// The registry routes log output based on the current thread's load_dir context
/// (see the module-level routing rules).
#[derive(Clone)]
pub struct GlobalLoggerRegistry {
    table: Arc<Mutex<Table>>,
}

impl GlobalLoggerRegistry {
    fn new() -> Self {
        Self {
            table: Arc::new(Mutex::new(Table::default())),
        }
    }

    /// Get the singleton instance.
    pub fn instance() -> &'static Self {
        REGISTRY.get_or_init(GlobalLoggerRegistry::new)
    }

    fn table(&self) -> MutexGuard<'_, Table> {
        self.table
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// 表を変えた後（ロックを外した後）に、コールサイトの関心の表を作り直す。
    /// ロックを持ったまま呼ぶと、購読者のフィルタの `max_level_hint` が同じロックを取って止まる。
    fn rebuild_interest() {
        tracing::callsite::rebuild_interest_cache();
    }

    /// Register a logger for the given load_dir.
    ///
    /// 項目のロガーを入れ替える。量の設定は残す（項目が無ければ既定の量で足す）。
    /// The replaced logger is dropped (flushed) after the lock is released.
    pub fn register(&self, load_dir: PathBuf, logger: Arc<PastaLogger>) {
        let replaced = self
            .table()
            .entry_or_default(load_dir)
            .logger
            .replace(logger);
        drop(replaced);
        Self::rebuild_interest();
    }

    /// Unregister the given load_dir.
    ///
    /// 項目ごと消す（ロガー・量の設定・占有）。世代は見ない。
    /// The removed logger is dropped (flushed) after the lock is released.
    pub fn unregister(&self, load_dir: &Path) {
        let removed = self.table().entries.remove(load_dir);
        drop(removed);
        Self::rebuild_interest();
    }

    /// Get the logger for the given load_dir.
    pub fn get(&self, load_dir: &Path) -> Option<Arc<PastaLogger>> {
        self.table()
            .entries
            .get(load_dir)
            .and_then(|e| e.logger.clone())
    }

    /// ディレクトリを占有する。項目が無ければ「ロガー無し・既定の量」の項目を新しい世代で足して札を返す。
    /// 項目が在れば（占有されていれば）`None`。
    pub fn try_claim(&self, load_dir: PathBuf) -> Option<ClaimToken> {
        let token = {
            let mut table = self.table();
            if table.entries.contains_key(&load_dir) {
                return None;
            }
            let generation = table.entry_or_default(load_dir.clone()).generation;
            ClaimToken {
                load_dir,
                generation,
            }
        };
        Self::rebuild_interest();
        Some(token)
    }

    /// 占有を新しい世代で奪って札を返す（ロガーと量の設定は引き継ぐ。項目が無ければ足す）。
    /// 旧来の口の再読み込みだけが使う。
    pub fn take_over(&self, load_dir: PathBuf) -> ClaimToken {
        let token = {
            let mut table = self.table();
            let generation = table.new_generation();
            table.entry_or_default(load_dir.clone()).generation = generation;
            ClaimToken {
                load_dir,
                generation,
            }
        };
        Self::rebuild_interest();
        token
    }

    /// 札の世代が項目の今の世代と同じときだけ項目を消す（古い世代の札では何もしない）。
    pub fn release_claim(&self, token: &ClaimToken) {
        let removed = {
            let mut table = self.table();
            let current = table
                .entries
                .get(&token.load_dir)
                .is_some_and(|e| e.generation == token.generation);
            if !current {
                return;
            }
            table.entries.remove(&token.load_dir)
        };
        drop(removed);
        Self::rebuild_interest();
    }

    /// 項目の量の設定を替える（項目が無ければ作る）。
    pub(crate) fn set_filter(&self, load_dir: &Path, filter: EnvFilter) {
        let replaced = std::mem::replace(
            &mut self.table().entry_or_default(load_dir.to_path_buf()).filter,
            filter,
        );
        drop(replaced);
        Self::rebuild_interest();
    }

    /// スレッドの文脈で選んだ項目の量の設定でイベントを判定する。選べなければ出さない。
    pub(crate) fn event_enabled<S>(&self, meta: &Metadata<'_>, cx: &Context<'_, S>) -> bool {
        CURRENT_LOAD_DIR.with(|cell| {
            self.table()
                .select(cell.borrow().as_deref())
                .is_some_and(|e| e.filter.enabled(meta, cx.clone()))
        })
    }

    /// 全部の項目の量の最大（項目が無ければ OFF。分からない項目が 1 つでもあれば `None`）。
    pub(crate) fn max_level_hint(&self) -> Option<LevelFilter> {
        self.table()
            .entries
            .values()
            .try_fold(LevelFilter::OFF, |max, e| {
                e.filter.max_level_hint().map(|hint| max.max(hint))
            })
    }

    /// Decide which logger a log event goes to (項目の選び方は量の判定と同じ).
    fn resolve(&self, context: Option<&Path>) -> Option<Arc<PastaLogger>> {
        self.table().select(context).and_then(|e| e.logger.clone())
    }
}

/// Writer that routes to the appropriate PastaLogger based on current context.
///
/// Uses thread-local storage to determine which logger to use.
pub struct RoutingWriter {
    /// The logger to write to, or None for no-op.
    logger: Option<Arc<PastaLogger>>,
}

impl Write for RoutingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Some(ref logger) = self.logger {
            logger.write(buf)
        } else {
            Ok(buf.len())
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Some(ref logger) = self.logger {
            logger.flush()
        } else {
            Ok(())
        }
    }
}

impl<'a> MakeWriter<'a> for GlobalLoggerRegistry {
    type Writer = RoutingWriter;

    fn make_writer(&'a self) -> Self::Writer {
        let logger = CURRENT_LOAD_DIR.with(|cell| self.resolve(cell.borrow().as_deref()));
        RoutingWriter { logger }
    }
}

thread_local! {
    static CURRENT_LOAD_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Set the current load_dir context for logging.
///
/// All log messages in this thread will be routed to the logger
/// registered for this load_dir.
pub fn set_current_load_dir(load_dir: Option<PathBuf>) {
    CURRENT_LOAD_DIR.with(|cell| {
        *cell.borrow_mut() = load_dir;
    });
}

/// Get the current load_dir context.
pub fn get_current_load_dir() -> Option<PathBuf> {
    CURRENT_LOAD_DIR.with(|cell| cell.borrow().clone())
}

/// Guard that sets the load_dir context and restores it on drop.
///
/// Use this to ensure proper context cleanup in scoped operations.
pub struct LoadDirGuard {
    previous: Option<PathBuf>,
}

impl LoadDirGuard {
    /// Create a new guard that sets the load_dir context.
    pub fn new(load_dir: PathBuf) -> Self {
        let previous = get_current_load_dir();
        set_current_load_dir(Some(load_dir));
        Self { previous }
    }
}

impl Drop for LoadDirGuard {
    fn drop(&mut self) {
        set_current_load_dir(self.previous.take());
    }
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
