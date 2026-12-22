use super::*;
use tempfile::TempDir;

#[test]
fn test_logger_creation() {
    let temp_dir = TempDir::new().unwrap();
    let base_dir = temp_dir.path();

    std::fs::create_dir_all(base_dir.join("profile/pasta/logs")).unwrap();

    let config = LoggingConfig::default();
    let logger = PastaLogger::new(base_dir, Some(&config)).unwrap();

    assert!(logger.is_enabled());
    assert!(logger.log_path().to_string_lossy().contains("pasta.log"));
}

#[test]
fn test_path_validation_rejects_traversal() {
    let temp_dir = TempDir::new().unwrap();
    let base_dir = temp_dir.path();

    let config = LoggingConfig {
        file_path: "../outside.log".to_string(),
        level: "debug".to_string(),
        filter: None,
        ..Default::default()
    };

    let result = PastaLogger::new(base_dir, Some(&config));
    assert!(result.is_err());
}

#[test]
fn test_path_validation_rejects_non_profile() {
    let temp_dir = TempDir::new().unwrap();
    let base_dir = temp_dir.path();

    let config = LoggingConfig {
        file_path: "other/logs/pasta.log".to_string(),
        level: "debug".to_string(),
        filter: None,
        ..Default::default()
    };

    let result = PastaLogger::new(base_dir, Some(&config));
    assert!(result.is_err());
}

const LOG: &str = "profile/pasta/logs/pasta.log";

fn logger(base_dir: &Path, rotation_days: u32) -> PastaLogger {
    let config = LoggingConfig {
        rotation_days,
        ..Default::default()
    };
    PastaLogger::new(base_dir, Some(&config)).unwrap()
}

/// ログのフォルダの（名前, 中身）を名前順に並べたもの。
fn files(base_dir: &Path) -> Vec<(String, String)> {
    let mut files: Vec<_> = fs::read_dir(base_dir.join(LOG).parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap())
        .map(|e| {
            (
                e.file_name().into_string().unwrap(),
                fs::read_to_string(e.path()).unwrap(),
            )
        })
        .collect();
    files.sort();
    files
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected
        .iter()
        .map(|(n, c)| (n.to_string(), c.to_string()))
        .collect()
}

#[test]
fn rotates_when_the_day_changes_and_keeps_rotation_days_files() {
    let temp = TempDir::new().unwrap();
    let logger = logger(temp.path(), 3);
    for line in [
        "2026-12-10T01 a\n",
        "2026-12-10T02 b\n",
        "no date\n",
        "2026-12-11T01 c\n",
        "2026-12-12T01 d\n",
        "2026-12-13T01 e\n",
    ] {
        logger.write(line.as_bytes()).unwrap();
        if line.contains(" c") {
            assert_eq!(
                files(temp.path()),
                pairs(&[
                    ("pasta.log", "2026-12-11T01 c\n"),
                    ("pasta.log.1", "2026-12-10T01 a\n2026-12-10T02 b\nno date\n"),
                ])
            );
        }
    }
    assert_eq!(
        files(temp.path()),
        pairs(&[
            ("pasta.log", "2026-12-13T01 e\n"),
            ("pasta.log.1", "2026-12-12T01 d\n"),
            ("pasta.log.2", "2026-12-11T01 c\n"),
        ])
    );
}

#[test]
fn reopening_rotates_only_a_file_of_another_day() {
    let temp = TempDir::new().unwrap();
    logger(temp.path(), 7).write(b"2026-12-12T01 a\n").unwrap();
    logger(temp.path(), 7).write(b"2026-12-12T02 b\n").unwrap();
    logger(temp.path(), 7).write(b"2026-12-13T01 c\n").unwrap();
    assert_eq!(
        files(temp.path()),
        pairs(&[
            ("pasta.log", "2026-12-13T01 c\n"),
            ("pasta.log.1", "2026-12-12T01 a\n2026-12-12T02 b\n"),
        ])
    );
}

#[test]
fn two_loggers_on_one_file_rotate_once() {
    let temp = TempDir::new().unwrap();
    let (a, b) = (logger(temp.path(), 7), logger(temp.path(), 7));
    a.write(b"2026-12-12T01 a\n").unwrap();
    b.write(b"2026-12-12T02 b\n").unwrap();
    a.write(b"2026-12-13T01 a\n").unwrap();
    b.write(b"2026-12-13T02 b\n").unwrap();
    assert_eq!(
        files(temp.path()),
        pairs(&[
            ("pasta.log", "2026-12-13T01 a\n2026-12-13T02 b\n"),
            ("pasta.log.1", "2026-12-12T01 a\n2026-12-12T02 b\n"),
        ])
    );
}

#[test]
fn rotation_days_of_one_or_zero_keeps_only_today() {
    for days in [0, 1] {
        let temp = TempDir::new().unwrap();
        let logger = logger(temp.path(), days);
        logger.write(b"2026-12-12T01 a\n").unwrap();
        logger.write(b"2026-12-13T01 b\n").unwrap();
        assert_eq!(
            files(temp.path()),
            pairs(&[("pasta.log", "2026-12-13T01 b\n")])
        );
    }
}

/// 設定を読む前のロガーは、ずらすだけで消さない。設定を読んだロガーが、あふれた番号だけを消す。
#[test]
fn only_a_configured_logger_deletes_old_files() {
    let temp = TempDir::new().unwrap();
    let log = temp.path().join(LOG);
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(&log, "2026-12-12T01 a\n").unwrap();
    for name in ["1", "2", "9", "01", "2026-03-16", "bak"] {
        fs::write(format!("{}.{name}", log.display()), name).unwrap();
    }

    let unread = PastaLogger::new(temp.path(), None).unwrap();
    unread.write(b"2026-12-13T01 b\n").unwrap();
    let mut expected = pairs(&[
        ("pasta.log", "2026-12-13T01 b\n"),
        ("pasta.log.01", "01"),
        ("pasta.log.1", "2026-12-12T01 a\n"),
        ("pasta.log.2", "1"),
        ("pasta.log.2026-03-16", "2026-03-16"),
        ("pasta.log.3", "2"),
        ("pasta.log.9", "9"),
        ("pasta.log.bak", "bak"),
    ]);
    assert_eq!(files(temp.path()), expected);

    // `file_path` を変えたゴーストでも、既定の場所の古いファイルを片付ける。
    let config = LoggingConfig {
        file_path: "profile/app.log".to_string(),
        rotation_days: 3,
        ..Default::default()
    };
    PastaLogger::new(temp.path(), Some(&config)).unwrap();
    expected.retain(|(n, _)| n != "pasta.log.9" && n != "pasta.log.3");
    assert_eq!(files(temp.path()), expected);
}

/// ずらせないときは今のファイルに書き続ける。やり直しても古いファイルを押し出さない。
#[test]
fn failed_rotation_loses_nothing() {
    let temp = TempDir::new().unwrap();
    let dir = temp.path().join("profile/pasta/logs");
    // フォルダは `remove_file` で消せないので、そこでずらすのが止まる
    fs::create_dir_all(dir.join("pasta.log.3")).unwrap();
    fs::write(dir.join("pasta.log.2"), "old2").unwrap();
    fs::write(dir.join("pasta.log.1"), "old1").unwrap();
    fs::write(dir.join("pasta.log"), "2026-12-11T01 a\n").unwrap();
    let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap();

    for _ in 0..3 {
        logger(temp.path(), 4).write(b"2026-12-12T01 b\n").unwrap();
    }
    assert_eq!(
        read("pasta.log"),
        format!("2026-12-11T01 a\n{}", "2026-12-12T01 b\n".repeat(3))
    );
    assert_eq!(read("pasta.log.1"), "old1");
    assert_eq!(read("pasta.log.2"), "old2");
}

/// 今のログだけ名前を変えられないとき、番号の空きは 1 回分しかできない。
#[cfg(windows)]
#[test]
fn locked_log_does_not_push_out_old_files() {
    use std::os::windows::fs::OpenOptionsExt;

    let temp = TempDir::new().unwrap();
    let dir = temp.path().join("profile/pasta/logs");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("pasta.log.1"), "old1").unwrap();
    fs::write(dir.join("pasta.log"), "2026-12-11T01 a\n").unwrap();
    // FILE_SHARE_READ | FILE_SHARE_WRITE（名前の変更は許さない）
    let viewer = OpenOptions::new()
        .read(true)
        .share_mode(0x3)
        .open(dir.join("pasta.log"))
        .unwrap();

    for _ in 0..5 {
        logger(temp.path(), 4).write(b"2026-12-12T01 b\n").unwrap();
    }
    drop(viewer);
    logger(temp.path(), 4).write(b"2026-12-12T02 c\n").unwrap();
    let kept = format!("2026-12-11T01 a\n{}", "2026-12-12T01 b\n".repeat(5));
    assert_eq!(
        files(temp.path()),
        pairs(&[
            ("pasta.log", "2026-12-12T02 c\n"),
            ("pasta.log.1", &kept),
            ("pasta.log.2", "old1"),
        ])
    );
}

#[test]
fn test_log_file_is_fixed_name_no_date_suffix() {
    let temp_dir = TempDir::new().unwrap();
    let base_dir = temp_dir.path();

    std::fs::create_dir_all(base_dir.join("profile/pasta/logs")).unwrap();

    let logger = PastaLogger::new(base_dir, None).unwrap();

    logger.write(b"test log line\n").unwrap();
    logger.flush().unwrap();

    let log_dir = base_dir.join("profile/pasta/logs");
    let entries: Vec<_> = std::fs::read_dir(&log_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();

    assert!(
        entries.contains(&"pasta.log".to_string()),
        "Log file should be exactly 'pasta.log', found: {:?}",
        entries
    );
    let date_files: Vec<_> = entries
        .iter()
        .filter(|n| n.starts_with("pasta.log.") && n.len() > "pasta.log".len())
        .collect();
    assert!(
        date_files.is_empty(),
        "No date-suffixed log files should exist, found: {:?}",
        date_files
    );
}

#[test]
fn test_logger_custom_file_path_under_profile() {
    let temp_dir = TempDir::new().unwrap();
    let base_dir = temp_dir.path();

    let config = LoggingConfig {
        file_path: "profile/custom/app.log".to_string(),
        level: "info".to_string(),
        filter: None,
        ..Default::default()
    };

    let logger = PastaLogger::new(base_dir, Some(&config)).unwrap();
    assert_eq!(logger.log_path(), base_dir.join("profile/custom/app.log"));
    assert!(base_dir.join("profile/custom").is_dir());
}

#[test]
fn test_path_validation_rejects_traversal_within_profile() {
    let temp_dir = TempDir::new().unwrap();
    let base_dir = temp_dir.path();

    let config = LoggingConfig {
        file_path: "profile/../escape.log".to_string(),
        level: "info".to_string(),
        filter: None,
        ..Default::default()
    };

    let result = PastaLogger::new(base_dir, Some(&config));
    match result {
        Err(err) => assert_eq!(err.kind(), io::ErrorKind::PermissionDenied),
        Ok(_) => panic!("traversal inside profile/ should be rejected"),
    }
}

#[test]
fn test_validate_path_judgment_table() {
    let temp_dir = TempDir::new().unwrap();
    let base_dir = temp_dir.path();
    let check = |file_path: &str| PastaLogger::validate_path(base_dir, &base_dir.join(file_path));

    let mut valid = vec![
        crate::loader::default_log_file_path(),
        "profile/pasta/logs/pasta.log".to_string(),
        "profile/x.log".to_string(),
    ];
    if cfg!(windows) {
        // `\` is a path separator only on Windows.
        valid.push("profile\\x.log".to_string());
    }
    for file_path in &valid {
        assert!(check(file_path).is_ok(), "{file_path:?} should be valid");
    }

    for file_path in [
        "profile.log",
        "profiles/x.log",
        "profile",
        "profile/",
        "../x.log",
        "profile/../x.log",
        "C:/x.log",
        "logs/x.log",
    ] {
        match check(file_path) {
            Err(err) => assert_eq!(
                err.kind(),
                io::ErrorKind::PermissionDenied,
                "{file_path:?} wrong error kind"
            ),
            Ok(()) => panic!("{file_path:?} should be invalid"),
        }
    }
}

#[test]
fn test_logger_write_content_persisted_after_drop() {
    let temp_dir = TempDir::new().unwrap();
    let base_dir = temp_dir.path();

    let logger = PastaLogger::new(base_dir, None).unwrap();
    let log_path = logger.log_path().to_path_buf();

    let written = logger.write(b"persisted log line\n").unwrap();
    assert_eq!(written, b"persisted log line\n".len());

    drop(logger);

    let content = std::fs::read_to_string(&log_path).unwrap();
    assert!(
        content.contains("persisted log line"),
        "log file should contain the written line, got: {:?}",
        content
    );
}
