//! SSP ネットワーク更新ファイル生成モジュール
//!
//! `updates.txt` を SSP 仕様に準拠して生成します。

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const EXCLUDED_DIRS: &[&str] = &["profile", "var"];

const EXCLUDED_FILES: &[&str] = &["updates2.dau", "updates.txt", "developer_options.txt"];

#[derive(Debug, Clone)]
struct FileEntry {
    /// 相対パス（スラッシュ区切り）
    path: String,
    /// MD5 ハッシュ（32文字小文字16進数）
    md5: String,
    size: u64,
    modified: SystemTime,
}

/// SystemTime を ISO 8601 形式 (UTC) に変換: `YYYY-MM-DDTHH:MM:SS`
fn format_datetime(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let sec = secs % 60;
    let min = (secs / 60) % 60;
    let hour = (secs / 3600) % 24;
    let days = secs / 86400;

    // 1970-01-01 からの日数をグレゴリオ暦に変換
    let (year, month, day) = days_to_ymd(days as u32);

    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        year, month, day, hour, min, sec
    )
}

fn is_leap(year: u32) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

fn days_to_ymd(mut days: u32) -> (u32, u32, u32) {
    let mut year = 1970u32;
    loop {
        let y_days = if is_leap(year) { 366 } else { 365 };
        if days < y_days {
            break;
        }
        days -= y_days;
        year += 1;
    }
    let month_days = [
        31u32,
        if is_leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    let mut month = 1u32;
    for &md in &month_days {
        if days < md {
            break;
        }
        days -= md;
        month += 1;
    }
    (year, month, days + 1)
}

/// 段 5 の生成結果
pub(crate) struct UpdateSummary {
    /// ゴースト用 updates.txt の登録件数（0 なら生成していない）
    pub ghost_entries: usize,
    /// 生成したバルーン用 updates.txt の (フォルダ, 登録件数)。0 件で生成しなかったものは含めない
    pub balloon_entries: Vec<(String, usize)>,
}

/// 更新ファイルを生成する。
///
/// `balloon_dirs`: 配布フォルダからの相対パス（`/` 区切り・実在名・検証済み）。
/// ゴースト用の収集から外し、各フォルダ直下にバルーン用 updates.txt を書く。
pub(crate) fn generate_update_files(
    root_dir: &Path,
    balloon_dirs: &[String],
) -> io::Result<UpdateSummary> {
    // 読み取りを全部終えてから書く（途中で止まっても updates.txt を残さない）
    let entries = collect_files(root_dir, balloon_dirs)?;
    let ghost_entries = entries.len();
    let balloon_lists = balloon_dirs
        .iter()
        .map(|dir| Ok((dir, collect_files(&root_dir.join(dir), &[])?)))
        .collect::<io::Result<Vec<_>>>()?;

    if !entries.is_empty() {
        generate_updates_txt(root_dir, &entries)?;

        let ghost_master = root_dir.join("ghost/master");
        if ghost_master.is_dir() {
            let from = root_dir.join("updates.txt");
            let to = ghost_master.join("updates.txt");
            fs::copy(&from, &to)
                .map_err(|e| crate::path_error(e, &format!("copy {} to", from.display()), &to))?;
        }
    }

    // バルーン用: フォルダ直下にだけ書く（ghost/master への複製はしない）
    let mut balloon_entries = Vec::new();
    for (dir, entries) in balloon_lists {
        if entries.is_empty() {
            continue;
        }
        generate_updates_txt(&root_dir.join(dir), &entries)?;
        balloon_entries.push((dir.clone(), entries.len()));
    }

    Ok(UpdateSummary {
        ghost_entries,
        balloon_entries,
    })
}

/// ディレクトリ内のファイルを再帰的に収集
///
/// `excluded_dirs`: 基準フォルダからの相対パス（`/` 区切り）が完全一致したフォルダを丸ごと外す
/// （名前一致の既存除外に追加）
fn collect_files(root_dir: &Path, excluded_dirs: &[String]) -> io::Result<Vec<FileEntry>> {
    let mut entries = Vec::new();
    collect_files_recursive(root_dir, root_dir, excluded_dirs, &mut entries)?;
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

fn collect_files_recursive(
    root_dir: &Path,
    current_dir: &Path,
    excluded_dirs: &[String],
    entries: &mut Vec<FileEntry>,
) -> io::Result<()> {
    let read_err = |e| crate::path_error(e, "read", current_dir);
    for entry in fs::read_dir(current_dir).map_err(read_err)? {
        let entry = entry.map_err(read_err)?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|e| crate::path_error(e, "read", &path))?;

        // シンボリックリンクはスキップ（リンク先を追跡しない）
        if file_type.is_symlink() {
            continue;
        }

        let name = entry.file_name();

        // 基準フォルダからの相対パス（スラッシュ区切り。read_dir の実在名から作る）
        let relative_path = path
            .strip_prefix(root_dir)
            .map_err(|e| io::Error::other(e.to_string()))?
            .to_str()
            .ok_or_else(|| crate::non_unicode_name(&path))?
            .replace('\\', "/");

        if file_type.is_dir() {
            if EXCLUDED_DIRS.iter().any(|&d| d == name) || excluded_dirs.contains(&relative_path) {
                continue;
            }
            collect_files_recursive(root_dir, &path, excluded_dirs, entries)?;
        } else if file_type.is_file() {
            if EXCLUDED_FILES.iter().any(|&f| f == name) {
                continue;
            }

            let read_err = |e| crate::path_error(e, "read", &path);
            let metadata = fs::metadata(&path).map_err(read_err)?;

            entries.push(FileEntry {
                md5: calculate_md5(&path).map_err(read_err)?,
                size: metadata.len(),
                modified: metadata.modified().map_err(read_err)?,
                path: relative_path,
            });
        }
    }

    Ok(())
}

/// SSP 仕様準拠の非暗号学的ファイル変更検出用途。認証・署名には使用しない。
fn calculate_md5(path: &Path) -> io::Result<String> {
    let mut context = md5::Context::new();
    io::copy(&mut File::open(path)?, &mut context)?;
    let digest = context.finalize();
    Ok(format!("{:032x}", digest))
}

/// フォーマット (Version 3):
///   1行目: `charset,UTF-8`
///   以降: `file,<filepath>\x01<md5>\x01size=<bytes>\x01date=<YYYY-MM-DDTHH:MM:SS>\x01<CRLF>`
fn generate_updates_txt(root_dir: &Path, entries: &[FileEntry]) -> io::Result<()> {
    let output_path = root_dir.join("updates.txt");
    let write_err = |e| crate::path_error(e, "write", &output_path);
    let mut file = File::create(&output_path).map_err(write_err)?;

    file.write_all(b"charset,UTF-8\r\n").map_err(write_err)?;

    for entry in entries {
        let date = format_datetime(entry.modified);
        let record = format!(
            "file,{}\x01{}\x01size={}\x01date={}\x01\r\n",
            entry.path, entry.md5, entry.size, date
        );
        file.write_all(record.as_bytes()).map_err(write_err)?;
    }

    Ok(())
}

#[cfg(test)]
#[path = "update_files_tests.rs"]
mod tests;
