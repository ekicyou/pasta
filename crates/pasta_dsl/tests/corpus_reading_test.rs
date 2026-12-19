//! リポジトリの辞書が、「」なしの文字列を 1 つも含まずに今までどおり読めることのテスト

use pasta_dsl::parser::*;
use pest::Parser as PestParser;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn collect_pasta(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy();
        if path.is_dir() {
            if name != "target" && name != "node_modules" && !name.starts_with('.') {
                collect_pasta(&path, out);
            }
        } else if name.ends_with(".pasta") {
            out.push(path);
        }
    }
}

#[test]
fn repo_dictionaries_parse_as_before_without_bare_strings() {
    let root = repo_root();
    let mut files = Vec::new();
    collect_pasta(&root, &mut files);
    assert!(files.len() >= 40, "辞書が見つからない: {}", files.len());

    let mut failures = Vec::new();
    let mut bare = Vec::new();
    for path in &files {
        let rel = path
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        // release/ は release.ps1 が組む写し（.gitignore 済み）で、元の辞書は別に走査している
        if rel.starts_with("release/") {
            continue;
        }
        let source = std::fs::read_to_string(path).unwrap();
        if parse_str(&source, &rel).is_err() {
            failures.push(rel);
            continue;
        }
        // hello-novel は「」なしの引数ができた後に、その書き方で書いた見本
        if rel.contains("/ghosts/hello-novel/") {
            continue;
        }
        let body = source.strip_prefix('\u{FEFF}').unwrap_or(&source);
        let pairs = PastaParser2::parse(Rule::file, body).unwrap();
        for p in pairs.flatten() {
            if p.as_rule() == Rule::string_bare {
                let (line, col) = p.line_col();
                bare.push(format!("{rel}:{line}:{col} {}", p.as_str()));
            }
        }
    }
    assert!(failures.is_empty(), "読めなくなった: {failures:#?}");
    assert!(bare.is_empty(), "「」なしの文字列に当たった: {bare:#?}");
}
