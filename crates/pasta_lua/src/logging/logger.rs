//! PastaLogger - ゴーストごとのログファイルと、日ごとのローテート。
//!
//! 書き先の名前はいつも `file_path` のとおり。行の日付が変わると、それまでのファイルを
//! `pasta.log.1`、`pasta.log.2`、… とずらしてから新しいファイルに書く。

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use crate::loader::{LoggingConfig, default_log_file_path};

/// ログの行の頭の日付（`2026-12-13`）。
type Day = [u8; 10];

/// PastaLogger - Instance-specific file logger.
///
/// Each instance manages its own log file with synchronous writes.
pub struct PastaLogger {
    /// Absolute path to the log file.
    log_path: PathBuf,

    /// Synchronous writer. No worker thread: a worker outlives its guard and would run
    /// unmapped code once the host frees pasta.dll right after unload.
    writer: Mutex<DailyFile>,
}

/// 日付が変わると番号をずらす、追記のファイル。
struct DailyFile {
    path: PathBuf,
    file: File,
    /// 最後に書いた行の日付（開いた直後は `None`）
    day: Option<Day>,
    /// 今日を含めて残すファイルの数（`None` は、設定を読む前なので消さない）
    keep: Option<u32>,
}

impl DailyFile {
    fn open(path: &Path, keep: Option<u32>) -> io::Result<Self> {
        Ok(Self {
            path: path.to_path_buf(),
            file: open_append(path)?,
            day: None,
            keep,
        })
    }

    /// 日付は時計でもファイルの更新日時でもなく、書く行の頭から取る。ベースウェアが pasta の時計だけを
    /// 進めると、更新日時とは食い違い続け、読み込み直すたびにずらしてしまう。
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Some(day) = day_of(buf)
            && self.day != Some(day)
        {
            self.day = Some(day);
            // ずらせないとき（ほかのプログラムが開いているなど）は、今のファイルに書き続ける。
            let _ = self.start_day(day);
        }
        self.file.write(buf)
    }

    /// 今のファイルが別の日のものなら番号をずらし、開き直す。
    fn start_day(&mut self, day: Day) -> io::Result<()> {
        let head = read_head(&self.path)?;
        // 同じファイルに書く別のロガーが先にずらしていれば、開き直すだけでよい。
        if !head.is_empty() && day_of(&head) != Some(day) {
            shift(&self.path, self.keep)?;
        }
        self.file = open_append(&self.path)?;
        Ok(())
    }
}

fn open_append(path: &Path) -> io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

/// 行の頭が `YYYY-MM-DD` の形ならその 10 バイト。
fn day_of(line: &[u8]) -> Option<Day> {
    let day: Day = line.get(..10)?.try_into().ok()?;
    day.iter()
        .enumerate()
        .all(|(i, b)| match i {
            4 | 7 => *b == b'-',
            _ => b.is_ascii_digit(),
        })
        .then_some(day)
}

/// ファイルの頭の 10 バイト（短ければあるだけ、ファイルが無ければ空）。
fn read_head(path: &Path) -> io::Result<Vec<u8>> {
    let mut head = Vec::new();
    match File::open(path) {
        Ok(file) => {
            file.take(10).read_to_end(&mut head)?;
            Ok(head)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(head),
        Err(e) => Err(e),
    }
}

/// `path` の隣にある `<名前>.<番号>` の番号（順不同）。
fn old_numbers(path: &Path) -> io::Result<Vec<u32>> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str())) else {
        return Ok(Vec::new());
    };
    let mut numbers = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?.file_name();
        let number = entry
            .to_str()
            .and_then(|n| n.strip_prefix(name)?.strip_prefix('.'))
            .and_then(|n| n.parse::<u16>().ok().filter(|v| v.to_string() == n));
        if let Some(number) = number.filter(|n| *n > 0) {
            numbers.push(u32::from(number));
        }
    }
    Ok(numbers)
}

/// `number` 番のファイルのパス（0 は今のログファイル）。
fn numbered(path: &Path, number: u32) -> PathBuf {
    if number == 0 {
        return path.to_path_buf();
    }
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{number}"));
    name.into()
}

/// 番号を 1 つずつ増やし、残す数からあふれたものを消す。
///
/// 動かすのは空いている番号の手前まで。途中で失敗して空きができても、やり直すたびに
/// 古いファイルが押し出されることはない。大きい番号から動かすので、上書きで失うこともない。
fn shift(path: &Path, keep: Option<u32>) -> io::Result<()> {
    let numbers = old_numbers(path)?;
    let mut free = 1;
    while numbers.contains(&free) {
        free += 1;
    }
    for number in (0..free).rev() {
        let from = numbered(path, number);
        if keep.is_some_and(|keep| number + 1 >= keep) {
            fs::remove_file(from)?;
        } else {
            fs::rename(from, numbered(path, number + 1))?;
        }
    }
    Ok(())
}

/// 残す数からあふれた番号のファイルを消す。消せないものは次の機会に回す。
fn prune(path: &Path, keep: u32) {
    for number in old_numbers(path).unwrap_or_default() {
        if number >= keep {
            let _ = fs::remove_file(numbered(path, number));
        }
    }
}

impl PastaLogger {
    /// Create a new logger with the given configuration.
    ///
    /// # Arguments
    /// * `base_dir` - Base directory (load_dir)
    /// * `config` - Logging configuration. `None` means it has not been read yet: the default
    ///   file is used and no old file is deleted, because the number to keep is unknown.
    ///
    /// # Returns
    /// * `Ok(Self)` - Logger created successfully
    /// * `Err(e)` - Failed to create log directory or file
    pub fn new(base_dir: &Path, config: Option<&LoggingConfig>) -> io::Result<Self> {
        let default_path = base_dir.join(default_log_file_path());
        let log_path = config.map_or_else(|| default_path.clone(), |c| base_dir.join(&c.file_path));

        Self::validate_path(base_dir, &log_path)?;

        if let Some(parent) = log_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let keep = config.map(|c| c.rotation_days.max(1));
        let writer = Mutex::new(DailyFile::open(&log_path, keep)?);

        if let Some(keep) = keep {
            prune(&log_path, keep);
            // 設定を読む前のログは、`file_path` を変えたゴーストでも既定の場所に書かれる。
            if log_path != default_path {
                prune(&default_path, keep);
            }
        }

        Ok(Self { log_path, writer })
    }

    /// Validate that the log path is within allowed directories.
    ///
    /// Prevents path traversal attacks by ensuring the log path
    /// stays under the profile/ directory.
    fn validate_path(base_dir: &Path, log_path: &Path) -> io::Result<()> {
        let relative = log_path.strip_prefix(base_dir).map_err(|_| {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Log path must be relative to base_dir: {:?}", log_path),
            )
        })?;

        let relative_str = relative.to_string_lossy();
        // The first component must be exactly `profile`, followed by at least
        // one more component (`profile.log`, `profiles/x.log`, `profile` are invalid).
        let mut components = relative.components();
        let under_profile = components.next() == Some(Component::Normal("profile".as_ref()))
            && components.next().is_some();
        if !under_profile {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("Log path must be within profile/ directory: {:?}", log_path),
            ));
        }

        if relative_str.contains("..") {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Path traversal not allowed in log path",
            ));
        }

        Ok(())
    }

    /// Get the absolute path to the log file.
    pub fn log_path(&self) -> &Path {
        &self.log_path
    }

    /// Write bytes to the log file.
    pub fn write(&self, buf: &[u8]) -> io::Result<usize> {
        let mut writer = self
            .writer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        writer.write(buf)
    }

    /// Flush the log buffer.
    pub fn flush(&self) -> io::Result<()> {
        let mut writer = self
            .writer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        writer.file.flush()
    }

    /// Check if logging is enabled.
    pub fn is_enabled(&self) -> bool {
        true
    }
}

impl Drop for PastaLogger {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

#[cfg(test)]
#[path = "logger_tests.rs"]
mod tests;
