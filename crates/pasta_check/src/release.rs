use crate::ReleaseArgs;
use crate::balloon::plan_bundled_balloons;
use crate::copy::{copy_dir_recursive, prepare_release_dir};
use crate::nar::create_nar;
use crate::path_error;
use crate::release_args::check_release_args;
use crate::update_files::generate_update_files;
use crate::validate_cmd::{ValidateOutcome, run_on_master};
use std::fs;
use std::io;
use std::path::Path;

/// release サブコマンドを実行
pub(crate) fn execute_release(args: &ReleaseArgs) -> io::Result<()> {
    // 段の表示より前に、危ない組み合わせを何にも触れずに断る
    check_release_args(args)?;

    println!("[1/6] Preparing release folder...");
    prepare_release_dir(&args.release)?;
    remove_stale_nar(&args.nar)?;

    println!("[2/6] Copying target files...");
    let count = copy_dir_recursive(&args.target, &args.release)?;
    println!("  Copied {count} files from {}", args.target.display());

    if !args.copy_dirs.is_empty() {
        println!("[3/6] Applying overlay copies...");
        for copy_dir in &args.copy_dirs {
            let c = copy_dir_recursive(copy_dir, &args.release)?;
            println!("  Copied {c} files from {}", copy_dir.display());
        }
    } else {
        println!("[3/6] Applying overlay copies... (none specified)");
    }

    // 誤りなら更新ファイルと nar の前で止める
    println!("[4/6] Validating dictionaries...");
    let outcome =
        run_on_master(&args.release.join("ghost").join("master")).map_err(io::Error::other)?;
    if let ValidateOutcome::HasErrors(n) = outcome {
        return Err(io::Error::other(format!(
            "dictionary validation found {n} error(s); update files and NAR were not created"
        )));
    }

    // 同梱バルーンの判定は --copy 上書き後の配布フォルダで行う
    println!("[5/6] Generating update files...");
    let plan = plan_bundled_balloons(&args.release)?;
    let summary = generate_update_files(&args.release, &plan.dirs)?;
    println!(
        "  Generated updates.txt ({} entries)",
        summary.ghost_entries
    );
    for (dir, entries) in &summary.balloon_entries {
        println!("  Generated {dir}/updates.txt ({entries} entries)");
    }
    // 警告は止めずに段 6 へ進む
    for w in &plan.warnings {
        eprintln!("Warning: {w}");
    }

    println!("[6/6] Creating NAR archive...");
    // 途中で失敗したら作りかけの nar を消してから元のエラーを返す
    let nar_size = create_nar(&args.release, &args.nar).inspect_err(|_| {
        let _ = fs::remove_file(&args.nar);
    })?;
    let nar_size_kb = nar_size as f64 / 1024.0;
    println!("  Created {} ({nar_size_kb:.1} KB)", args.nar.display());

    println!();
    println!("Release complete!");

    Ok(())
}

/// --nar の位置の前回の nar を消す（失敗時に古い nar を最新と誤って配らないため）。
/// 無いときは成功とみなし、それ以外の削除エラー（フォルダ・削除できない）はそのまま返す。
fn remove_stale_nar(nar: &Path) -> io::Result<()> {
    match fs::remove_file(nar) {
        Ok(()) => {
            println!("  Removed previous {}", nar.display());
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(path_error(e, "remove", nar)),
    }
}

#[cfg(test)]
#[path = "release_tests.rs"]
mod tests;
