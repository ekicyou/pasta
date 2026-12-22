use super::*;

#[test]
fn test_registry_singleton() {
    let r1 = GlobalLoggerRegistry::instance();
    let r2 = GlobalLoggerRegistry::instance();
    assert!(std::ptr::eq(r1, r2));
}

#[test]
fn test_load_dir_context() {
    assert!(get_current_load_dir().is_none());

    set_current_load_dir(Some(PathBuf::from("/test/path")));
    assert_eq!(get_current_load_dir(), Some(PathBuf::from("/test/path")));

    set_current_load_dir(None);
    assert!(get_current_load_dir().is_none());
}

#[test]
fn test_load_dir_guard() {
    set_current_load_dir(Some(PathBuf::from("/original")));

    {
        let _guard = LoadDirGuard::new(PathBuf::from("/guarded"));
        assert_eq!(get_current_load_dir(), Some(PathBuf::from("/guarded")));
    }

    assert_eq!(get_current_load_dir(), Some(PathBuf::from("/original")));

    set_current_load_dir(None);
}

#[test]
fn test_load_dir_guard_nested() {
    set_current_load_dir(None);

    {
        let _outer = LoadDirGuard::new(PathBuf::from("/outer"));
        assert_eq!(get_current_load_dir(), Some(PathBuf::from("/outer")));

        {
            let _inner = LoadDirGuard::new(PathBuf::from("/inner"));
            assert_eq!(get_current_load_dir(), Some(PathBuf::from("/inner")));
        }

        assert_eq!(get_current_load_dir(), Some(PathBuf::from("/outer")));
    }

    assert!(get_current_load_dir().is_none());
}

/// A logger writing under a fresh temp dir (kept alive by the returned TempDir).
fn temp_logger() -> (tempfile::TempDir, Arc<PastaLogger>) {
    let dir = tempfile::TempDir::new().unwrap();
    let logger = Arc::new(PastaLogger::new(dir.path(), None).unwrap());
    (dir, logger)
}

fn same(a: Option<Arc<PastaLogger>>, b: &Arc<PastaLogger>) -> bool {
    a.is_some_and(|a| Arc::ptr_eq(&a, b))
}

// The tests below use a private registry (not the process-wide singleton),
// so they are not affected by other tests running in parallel.

#[test]
fn test_resolve_no_context_zero_loggers_discards() {
    let registry = GlobalLoggerRegistry::new();
    assert!(registry.resolve(None).is_none());
}

#[test]
fn test_resolve_no_context_sole_logger() {
    let registry = GlobalLoggerRegistry::new();
    let (dir, logger) = temp_logger();
    registry.register(dir.path().to_path_buf(), logger.clone());
    assert!(same(registry.resolve(None), &logger));
}

#[test]
fn test_resolve_no_context_two_loggers_discards() {
    let registry = GlobalLoggerRegistry::new();
    let (dir_a, a) = temp_logger();
    let (dir_b, b) = temp_logger();
    registry.register(dir_a.path().to_path_buf(), a);
    registry.register(dir_b.path().to_path_buf(), b);
    assert!(registry.resolve(None).is_none());
}

#[test]
fn test_resolve_context_registered() {
    let registry = GlobalLoggerRegistry::new();
    let (dir_a, a) = temp_logger();
    let (dir_b, b) = temp_logger();
    registry.register(dir_a.path().to_path_buf(), a.clone());
    registry.register(dir_b.path().to_path_buf(), b.clone());
    assert!(same(registry.resolve(Some(dir_a.path())), &a));
    assert!(same(registry.resolve(Some(dir_b.path())), &b));
}

#[test]
fn test_resolve_context_unregistered_does_not_fall_back() {
    // Another ghost's logger is the only one registered: still discard.
    let registry = GlobalLoggerRegistry::new();
    let (dir, logger) = temp_logger();
    registry.register(dir.path().to_path_buf(), logger);
    let other = tempfile::TempDir::new().unwrap();
    assert!(registry.resolve(Some(other.path())).is_none());
}

#[test]
fn test_registry_register_get_unregister() {
    let registry = GlobalLoggerRegistry::new();
    let (dir, logger) = temp_logger();
    let load_dir = dir.path().to_path_buf();

    assert!(registry.get(&load_dir).is_none());

    registry.register(load_dir.clone(), logger.clone());
    assert!(same(registry.get(&load_dir), &logger));

    registry.unregister(&load_dir);
    assert!(registry.get(&load_dir).is_none());
}

#[test]
fn test_registry_register_replaces_existing() {
    let registry = GlobalLoggerRegistry::new();
    let (dir, first) = temp_logger();
    let (_dir_b, second) = temp_logger();
    let key = dir.path().to_path_buf();

    registry.register(key.clone(), first);
    registry.register(key.clone(), second.clone());

    assert!(
        same(registry.get(&key), &second),
        "second registration should replace the first"
    );
}

#[test]
fn test_make_writer_without_logger_is_noop() {
    // No logger resolved (empty registry, with and without context):
    // the routing writer silently discards output but still reports success.
    let registry = GlobalLoggerRegistry::new();
    let other = tempfile::TempDir::new().unwrap();

    for context in [None, Some(other.path().to_path_buf())] {
        set_current_load_dir(context);
        let mut writer = registry.make_writer();
        assert!(writer.logger.is_none());
        let n = writer.write(b"discarded").unwrap();
        assert_eq!(n, b"discarded".len());
        writer.flush().unwrap();
    }
    set_current_load_dir(None);
}

#[test]
fn test_make_writer_routes_to_registered_logger() {
    let registry = GlobalLoggerRegistry::new();
    let (dir, logger) = temp_logger();
    let load_dir = dir.path().to_path_buf();
    let log_path = logger.log_path().to_path_buf();
    registry.register(load_dir.clone(), logger);

    {
        let _guard = LoadDirGuard::new(load_dir.clone());
        let mut writer = registry.make_writer();
        writer.write_all(b"routed via registry\n").unwrap();
        writer.flush().unwrap();
    }

    // Drop the last Arc reference so the logger flushes.
    registry.unregister(&load_dir);

    let content = std::fs::read_to_string(&log_path).unwrap();
    assert!(
        content.contains("routed via registry"),
        "log file should contain the routed line, got: {:?}",
        content
    );
}

// ---- 占有 ----

#[test]
fn test_try_claim_only_first_time_and_again_after_release() {
    let registry = GlobalLoggerRegistry::new();
    let dir = tempfile::TempDir::new().unwrap();
    let key = dir.path().to_path_buf();

    let token = registry.try_claim(key.clone()).expect("空の表なら札が返る");
    assert!(registry.try_claim(key.clone()).is_none(), "2 回目は断る");

    registry.release_claim(&token);
    assert!(registry.try_claim(key).is_some(), "解放の後は再び札が返る");
}

#[test]
fn test_try_claim_trailing_separator_is_same_key() {
    let registry = GlobalLoggerRegistry::new();
    let dir = tempfile::TempDir::new().unwrap();
    let mut with_sep = dir.path().as_os_str().to_os_string();
    with_sep.push(std::path::MAIN_SEPARATOR_STR);

    let _token = registry.try_claim(dir.path().to_path_buf()).unwrap();
    assert!(
        registry.try_claim(PathBuf::from(with_sep)).is_none(),
        "末尾の区切りの違う同じパスは同じ鍵"
    );
}

#[test]
fn test_take_over_old_token_keeps_entry_new_token_removes() {
    let registry = GlobalLoggerRegistry::new();
    let (dir, logger) = temp_logger();
    let key = dir.path().to_path_buf();

    let old = registry.try_claim(key.clone()).unwrap();
    registry.register(key.clone(), logger.clone());
    let new = registry.take_over(key.clone());
    assert_ne!(old, new);
    assert!(same(registry.get(&key), &logger), "ロガーは引き継ぐ");

    registry.release_claim(&old);
    assert!(registry.get(&key).is_some(), "古い札では項目は消えない");
    assert!(registry.try_claim(key.clone()).is_none(), "占有も残る");

    registry.release_claim(&new);
    assert!(registry.get(&key).is_none(), "新しい札でなら消える");
    assert!(registry.try_claim(key).is_some());
}

#[test]
fn test_old_token_does_not_remove_reclaimed_entry() {
    // 消えた後に別の持ち主が占有し直しても、古い札の世代とは重ならない
    let registry = GlobalLoggerRegistry::new();
    let dir = tempfile::TempDir::new().unwrap();
    let key = dir.path().to_path_buf();

    let old = registry.try_claim(key.clone()).unwrap();
    let mid = registry.take_over(key.clone());
    registry.release_claim(&mid);
    let _current = registry.try_claim(key.clone()).unwrap();

    registry.release_claim(&old);
    assert!(registry.try_claim(key).is_none(), "今の持ち主の占有は残る");
}

// ---- 量の設定と項目の選び方 ----

use std::sync::atomic::{AtomicUsize, Ordering};
use tracing_subscriber::layer::{Context, Filter, Layer, SubscriberExt};

/// 試験用: 登録の項目で判定するフィルタ（購読者のフィルタと同じ形）
struct TestFilter(GlobalLoggerRegistry);

impl<S: tracing::Subscriber> Filter<S> for TestFilter {
    fn enabled(&self, meta: &tracing::Metadata<'_>, cx: &Context<'_, S>) -> bool {
        self.0.event_enabled(meta, cx)
    }
    fn callsite_enabled(
        &self,
        _meta: &'static tracing::Metadata<'static>,
    ) -> tracing::subscriber::Interest {
        tracing::subscriber::Interest::sometimes()
    }
    fn max_level_hint(&self) -> Option<LevelFilter> {
        self.0.max_level_hint()
    }
}

/// 試験用: 通ったイベントを数える層
struct CountLayer(Arc<AtomicUsize>);

impl<S: tracing::Subscriber> Layer<S> for CountLayer {
    fn on_event(&self, _event: &tracing::Event<'_>, _cx: Context<'_, S>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// `registry` の判定で info のイベントが通るかを、文脈 `context` で確かめる
fn info_passes(registry: &GlobalLoggerRegistry, context: Option<&Path>) -> bool {
    let count = Arc::new(AtomicUsize::new(0));
    let subscriber = tracing_subscriber::registry()
        .with(CountLayer(count.clone()).with_filter(TestFilter(registry.clone())));
    set_current_load_dir(context.map(Path::to_path_buf));
    tracing::subscriber::with_default(subscriber, || tracing::info!("probe"));
    set_current_load_dir(None);
    count.load(Ordering::SeqCst) == 1
}

#[test]
fn test_event_enabled_context_uses_that_entry() {
    let registry = GlobalLoggerRegistry::new();
    let (dir_a, a) = temp_logger();
    let (dir_b, b) = temp_logger();
    registry.register(dir_a.path().to_path_buf(), a);
    registry.register(dir_b.path().to_path_buf(), b);
    registry.set_filter(dir_a.path(), EnvFilter::new("warn"));
    registry.set_filter(dir_b.path(), EnvFilter::new("info"));

    assert!(!info_passes(&registry, Some(dir_a.path())));
    assert!(info_passes(&registry, Some(dir_b.path())));

    // 登録の無いディレクトリの文脈は、ほかのゴーストの設定へ逃げない
    let other = tempfile::TempDir::new().unwrap();
    assert!(!info_passes(&registry, Some(other.path())));
}

#[test]
fn test_event_enabled_no_context_sole_logger_entry() {
    // ロガーを持つ項目は A だけ（C は占有だけでロガー無し）→ A の量で判定
    let registry = GlobalLoggerRegistry::new();
    let (dir_a, a) = temp_logger();
    let dir_c = tempfile::TempDir::new().unwrap();
    registry.register(dir_a.path().to_path_buf(), a.clone());
    registry.set_filter(dir_a.path(), EnvFilter::new("info"));
    let _claim = registry.try_claim(dir_c.path().to_path_buf()).unwrap();
    registry.set_filter(dir_c.path(), EnvFilter::new("warn"));

    assert!(info_passes(&registry, None));
    assert!(same(registry.resolve(None), &a));

    registry.set_filter(dir_a.path(), EnvFilter::new("warn"));
    assert!(!info_passes(&registry, None));
}

#[test]
fn test_event_enabled_no_context_two_loggers_selects_none() {
    let registry = GlobalLoggerRegistry::new();
    let (dir_a, a) = temp_logger();
    let (dir_b, b) = temp_logger();
    registry.register(dir_a.path().to_path_buf(), a);
    registry.register(dir_b.path().to_path_buf(), b);
    registry.set_filter(dir_a.path(), EnvFilter::new("info"));
    registry.set_filter(dir_b.path(), EnvFilter::new("info"));

    assert!(!info_passes(&registry, None));
}

#[test]
fn test_set_filter_while_subscribed_takes_effect() {
    // 購読者が入ったまま量を替えても止まらず（ロックの外で作り直す）、判定が変わる
    let registry = GlobalLoggerRegistry::new();
    let (dir, logger) = temp_logger();
    registry.register(dir.path().to_path_buf(), logger);
    registry.set_filter(dir.path(), EnvFilter::new("warn"));

    let count = Arc::new(AtomicUsize::new(0));
    let subscriber = tracing_subscriber::registry()
        .with(CountLayer(count.clone()).with_filter(TestFilter(registry.clone())));
    tracing::subscriber::with_default(subscriber, || {
        let _guard = LoadDirGuard::new(dir.path().to_path_buf());
        tracing::debug!("before");
        registry.set_filter(dir.path(), EnvFilter::new("debug"));
        tracing::debug!("after");
    });
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn test_max_level_hint_is_max_of_entries() {
    let registry = GlobalLoggerRegistry::new();
    assert_eq!(registry.max_level_hint(), Some(LevelFilter::OFF));

    let dir_a = tempfile::TempDir::new().unwrap();
    let dir_b = tempfile::TempDir::new().unwrap();
    registry.set_filter(dir_a.path(), EnvFilter::new("warn"));
    registry.set_filter(dir_b.path(), EnvFilter::new("debug"));
    assert_eq!(registry.max_level_hint(), Some(LevelFilter::DEBUG));

    registry.unregister(dir_b.path());
    assert_eq!(registry.max_level_hint(), Some(LevelFilter::WARN));
}

#[test]
fn test_register_keeps_filter() {
    let registry = GlobalLoggerRegistry::new();
    let (dir, logger) = temp_logger();
    registry.set_filter(dir.path(), EnvFilter::new("debug"));
    registry.register(dir.path().to_path_buf(), logger);
    assert_eq!(registry.max_level_hint(), Some(LevelFilter::DEBUG));
}
