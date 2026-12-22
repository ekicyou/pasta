//! 同梱バルーン判定モジュール
//!
//! 配布フォルダの `install.txt`・バルーンの `descript.txt` を読むだけで、ファイルは書きません。

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::Path;

use crate::path_error;

/// UTF-8 の `key,value` ファイルを読む。BOM を除き、1 行目が `charset,UTF-8` であることを確かめ、
/// 2 行目以降を (小文字化したキー, trim した値) の列で返す。カンマの無い行は無視する。
/// 重複キーは出現順のまま残す（重複の扱いは呼び出し側が決める）。
/// 文字コードの変換は行わない。`label` はエラー文に出すファイル名。
fn read_utf8_kv(path: &Path, label: &str) -> io::Result<Vec<(String, String)>> {
    let not_utf8 = |reason: &str| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{label} is not UTF-8: {reason}"),
        )
    };

    let bytes = fs::read(path).map_err(|e| path_error(e, "read", path))?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let text =
        std::str::from_utf8(bytes).map_err(|_| not_utf8("contains invalid UTF-8 byte sequence"))?;

    let split = |line: &str| {
        line.split_once(',')
            .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))
    };
    let mut lines = text.split('\n');

    let charset_ok = lines
        .next()
        .and_then(split)
        .is_some_and(|(k, v)| k == "charset" && v.eq_ignore_ascii_case("UTF-8"));
    if !charset_ok {
        return Err(not_utf8(
            "the first line must be \"charset,UTF-8\" (pasta_check supports UTF-8 only)",
        ));
    }

    Ok(lines.filter_map(split).collect())
}

/// バルーン指定 1 件。key は採用した行のキー（エラー表示用）。
struct BalloonSpec {
    key: String,
    value: String,
    hierarchical_allowed: bool,
}

/// 番号なし → balloon0 → balloon1 … の順に探す（キーの重複・欠番の後ろの指定はエラー）。
/// `P.source.directory` の行があれば（値が空でも）それを、無ければ `P.directory` を採る。
/// 番号付きは両方の行が無い最初の番号で打ち切り、それより後ろの番号の指定はエラーにする。
/// エラーの優先順: 重複キー → 先頭に 0 の付いた番号 → 欠番の後ろの指定（それぞれ行順で最初のもの）。
fn find_balloon_specs(kv: &[(String, String)]) -> io::Result<Vec<BalloonSpec>> {
    let invalid =
        |msg: String| io::Error::new(io::ErrorKind::InvalidData, format!("install.txt: {msg}"));

    // ベースウェアはキーを文字列で引くため、番号も書かれた文字列のまま扱う。
    // (番号の文字列（番号なしは ""）, source.directory か) → (キー, 値)
    let mut found = HashMap::new();
    // 番号付きの指定の (番号の文字列, キー)。行順。
    let mut numbered = Vec::new();
    for (key, value) in kv {
        let Some((num, source)) = parse_spec_key(key) else {
            continue;
        };
        if found.insert((num, source), (key, value)).is_some() {
            return Err(invalid(format!("duplicate key {key}")));
        }
        if !num.is_empty() {
            numbered.push((num, key));
        }
    }

    if let Some((_, key)) = numbered
        .iter()
        .find(|(num, _)| num.len() > 1 && num.starts_with('0'))
    {
        return Err(invalid(format!(
            "{key} is never read by the baseware (numbers must not have leading zeros)"
        )));
    }

    let take = |num: &str| {
        let (source, (key, value)) = [true, false]
            .into_iter()
            .find_map(|source| found.get(&(num, source)).map(|kv| (source, kv)))?;
        Some(BalloonSpec {
            key: key.to_string(),
            value: value.to_string(),
            hierarchical_allowed: source,
        })
    };

    let mut specs: Vec<BalloonSpec> = take("").into_iter().collect();
    let mut cut: u32 = 0;
    while let Some(spec) = take(&cut.to_string()) {
        specs.push(spec);
        cut += 1;
    }

    // 読まれた番号は 0..cut だけ。u32 に収まらない番号は打ち切った番号より後ろとみなす。
    if let Some((_, key)) = numbered
        .iter()
        .find(|(num, _)| num.parse::<u32>().map_or(true, |n| n > cut))
    {
        return Err(invalid(format!(
            "{key} is never read by the baseware because balloon{cut} is missing (numbered entries must not have gaps)"
        )));
    }
    Ok(specs)
}

/// キーがバルーン指定（`balloon[<数字>].source.directory`・`balloon[<数字>].directory`）なら
/// (番号の文字列（番号なしは ""）, source.directory か) を返す。キーは小文字化済みとする。
fn parse_spec_key(key: &str) -> Option<(&str, bool)> {
    let (num, field) = key.strip_prefix("balloon")?.split_once('.')?;
    let source = match field {
        "source.directory" => true,
        "directory" => false,
        _ => return None,
    };
    num.bytes()
        .all(|b| b.is_ascii_digit())
        .then_some((num, source))
}

/// 値を要素列に正規化し検証する。`/`・`\` のどちらも区切りとみなし、空要素と `.` は捨てる。
/// 検査は 空 → `directory` に区切り → 先頭区切り → `:` → `..` → 正規化後の空 → `profile`・`var`
/// の順で、最初に該当した理由でエラーにする。
fn normalize_value(spec: &BalloonSpec) -> io::Result<Vec<String>> {
    let value = spec.value.trim();
    let invalid = |reason: &str| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "install.txt: invalid value for {}: \"{value}\" ({reason})",
                spec.key
            ),
        )
    };
    let is_sep = |c: char| c == '/' || c == '\\';

    if value.is_empty() {
        return Err(invalid("empty"));
    }
    if !spec.hierarchical_allowed && value.contains(is_sep) {
        return Err(invalid("path separator is not allowed in directory"));
    }
    // 先頭の区切りはルート・UNC、`:` はドライブ名・ドライブ相対・代替ストリーム
    if value.starts_with(is_sep) || value.contains(':') {
        return Err(invalid("absolute path"));
    }
    let comps: Vec<String> = value
        .split(is_sep)
        .filter(|c| !c.is_empty() && *c != ".")
        .map(str::to_string)
        .collect();
    if comps.iter().any(|c| c == "..") {
        return Err(invalid("parent directory reference"));
    }
    if comps.is_empty() {
        return Err(invalid("empty"));
    }
    if comps
        .iter()
        .any(|c| c.eq_ignore_ascii_case("profile") || c.eq_ignore_ascii_case("var"))
    {
        return Err(invalid("excluded folder (profile/var)"));
    }
    Ok(comps)
}

/// 要素ごとに親フォルダを `read_dir` し、実在のフォルダ名へ解決して `/` で結ぶ。
/// 名前が完全一致するフォルダ（シンボリックリンクでないもの）を採り、無ければ
/// `親.join(要素).is_dir()` が真（ファイルシステムが同じとみなす）の場合に限り、
/// 小文字化（Unicode）して一致するフォルダの実在名を採る。
/// `is_dir()` だけでは採らない（Windows では `bal.`・`...` なども真になるため）。
/// 結合には検証済みの要素と `read_dir` の実在名だけを使うので、配布フォルダの外を指さない。
fn resolve_existing_dir(root: &Path, comps: &[String], key: &str) -> io::Result<String> {
    let not_found = || {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "install.txt: bundled balloon folder \"{}\" ({key}) does not exist in the release folder",
                comps.join("/")
            ),
        )
    };

    let mut dir = root.to_path_buf();
    let mut names = Vec::with_capacity(comps.len());
    for comp in comps {
        // file_type() はリンクをたどらないので、シンボリックリンク（ジャンクション含む）は is_dir() が偽
        let mut subdirs = Vec::new();
        let read_err = |e| path_error(e, "read", &dir);
        for entry in fs::read_dir(&dir).map_err(read_err)? {
            let entry = entry.map_err(read_err)?;
            if entry.file_type().map_err(read_err)?.is_dir()
                && let Ok(name) = entry.file_name().into_string()
            {
                subdirs.push(name);
            }
        }
        let name = match subdirs.iter().find(|n| *n == comp) {
            Some(name) => name,
            None if dir.join(comp).is_dir() => {
                let lower = comp.to_lowercase();
                subdirs
                    .iter()
                    .find(|n| n.to_lowercase() == lower)
                    .ok_or_else(not_found)?
            }
            None => return Err(not_found()),
        };
        dir.push(name);
        names.push(name.clone());
    }
    Ok(names.join("/"))
}

/// 解決後のフォルダ（.0）が同じ指定は最初の 1 件だけ残す。重なり検出より前に行う。
fn dedup_dirs(dirs: &mut Vec<(String, String)>) {
    let mut seen = HashSet::new();
    dirs.retain(|(dir, _)| seen.insert(dir.clone()));
}

/// (解決後のフォルダ, キー) の列で、ghost/master・他バルーンとの入れ子を検出する（重複除去済みとする）。
/// 要素単位の前方一致で判定し、同じ・上位・配下を重なりとする。`ghost/master` との比較だけは
/// 要素ごとに ASCII の大文字小文字を無視し、同梱バルーンどうしは実在名の完全一致で比べる。
fn check_overlaps(dirs: &[(String, String)]) -> io::Result<()> {
    let overlap = |dir: &str, key: &str, with: String| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("install.txt: bundled balloon folder \"{dir}\" ({key}) overlaps with {with}"),
        )
    };
    let nested = |a: &str, b: &str, eq: fn(&str, &str) -> bool| {
        a.split('/').zip(b.split('/')).all(|(x, y)| eq(x, y))
    };

    for (i, (dir, key)) in dirs.iter().enumerate() {
        if nested(dir, "ghost/master", |x, y| x.eq_ignore_ascii_case(y)) {
            return Err(overlap(dir, key, "ghost/master".to_string()));
        }
        if let Some((other, other_key)) = dirs[..i]
            .iter()
            .find(|(other, _)| nested(dir, other, |x, y| x == y))
        {
            return Err(overlap(
                dir,
                key,
                format!("bundled balloon folder \"{other}\" ({other_key})"),
            ));
        }
    }
    Ok(())
}

/// 同梱バルーンの判定結果。ファイルは一切書かない。
pub(crate) struct BalloonPlan {
    /// 同梱バルーンのフォルダ（配布フォルダからの相対パス、`/` 区切り、実在のフォルダ名）。
    /// 探索順（番号なし → 0 → 1 …）で並び、重複は除去済み。
    pub dirs: Vec<String>,
    /// 警告文（接頭辞なし。表示は呼び出し側が `Warning: ` を付ける）。
    pub warnings: Vec<String>,
}

/// 配布フォルダ直下の install.txt から同梱バルーンを判定する。
/// - install.txt が無い: Ok(空の BalloonPlan)
/// - 判定に関わる問題: Err(io::Error)（kind は InvalidData。メッセージにファイル・キー・値を含める）
pub(crate) fn plan_bundled_balloons(release_dir: &Path) -> io::Result<BalloonPlan> {
    // 宣言の確認（read_utf8_kv）は指定の有無より先に行う
    let kv = match read_utf8_kv(&release_dir.join("install.txt"), "install.txt") {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
        r => r?,
    };

    let mut dirs = Vec::new();
    for spec in find_balloon_specs(&kv)? {
        let comps = normalize_value(&spec)?;
        dirs.push((
            resolve_existing_dir(release_dir, &comps, &spec.key)?,
            spec.key,
        ));
    }
    // 解決 → 重複除去 → 重なり検出の順（逆だと同じフォルダが重なりと誤判定される）
    dedup_dirs(&mut dirs);
    check_overlaps(&dirs)?;

    let mut warnings = Vec::new();
    for (dir, _) in &dirs {
        let path = release_dir.join(dir).join("descript.txt");
        if !path.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("bundled balloon \"{dir}\": descript.txt not found"),
            ));
        }
        let kv = read_utf8_kv(&path, &format!("{dir}/descript.txt"))?;
        let homeurl = kv.iter().find(|(k, _)| k == "homeurl");
        if homeurl.is_none_or(|(_, v)| v.is_empty()) {
            warnings.push(format!(
                "bundled balloon \"{dir}\": descript.txt has no homeurl; the balloon cannot be network-updated"
            ));
        }
    }

    Ok(BalloonPlan {
        dirs: dirs.into_iter().map(|(dir, _)| dir).collect(),
        warnings,
    })
}

#[cfg(test)]
#[path = "balloon_tests.rs"]
mod tests;
