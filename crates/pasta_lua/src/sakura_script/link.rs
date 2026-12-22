//! リンク（台詞の中の、押すと飛び先のシーンが走る字）の組み立て。

use super::builder_text::{ends_with_lone_backslash, escape_choice};

/// 登録名を付ける飛び先か（`On`・`script:` で始まる物には付けない）
pub(crate) fn takes_scope(target: &[u8]) -> bool {
    !target.starts_with(b"On") && !target.starts_with(b"script:")
}

/// リンクの字 `\_a[飛び先,登録名]表示\_a` を作る（登録名は `takes_scope` の飛び先だけに付ける）
pub(crate) fn wrap(target: &[u8], scope: Option<&[u8]>, display: &[u8]) -> Vec<u8> {
    let mut out = br"\_a[".to_vec();
    out.extend(escape_choice(target));
    if let Some(scope) = scope.filter(|_| takes_scope(target)) {
        out.push(b',');
        out.extend(escape_choice(scope));
    }
    out.push(b']');
    for &b in display {
        if b == b'\\' {
            out.push(b'\\');
        }
        out.push(b);
    }
    out.extend_from_slice(br"\_a");
    out
}

/// リンクと隣の台詞の境目に挟む字を返す（要らなければ空。`after_link` は最後に出した空でない台詞がリンクだったか）
pub(crate) fn glue(
    before: &[u8],
    after: &[u8],
    after_link: bool,
    after_is_link: bool,
) -> &'static [u8] {
    if after_link && after.starts_with(b"[") {
        // そのまま続けると、閉じの `\_a` と合わせて新しいアンカーの開きに読まれる
        br"\_w[0]"
    } else if after_is_link && ends_with_lone_backslash(before) {
        br"\"
    } else {
        b""
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrapped(target: &str, scope: Option<&str>, display: &str) -> String {
        let out = wrap(
            target.as_bytes(),
            scope.map(str::as_bytes),
            display.as_bytes(),
        );
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn takes_scope_except_on_and_script() {
        for t in ["散歩", "on", "Script:", "xOn", "script", ""] {
            assert!(takes_scope(t.as_bytes()), "{t}");
        }
        for t in ["On", "OnTalk", "script:", r"script:\e"] {
            assert!(!takes_scope(t.as_bytes()), "{t}");
        }
    }

    #[test]
    fn wraps_with_and_without_scope() {
        assert_eq!(
            wrapped("散歩", Some("メイン_1"), "お散歩"),
            r"\_a[散歩,メイン_1]お散歩\_a"
        );
        assert_eq!(wrapped("散歩", None, "お散歩"), r"\_a[散歩]お散歩\_a");
        assert_eq!(
            wrapped("OnTalk", Some("メイン_1"), "話"),
            r"\_a[OnTalk]話\_a"
        );
        assert_eq!(
            wrapped("script:x", Some("メイン_1"), "話"),
            r"\_a[script:x]話\_a"
        );
    }

    #[test]
    fn escapes_delimiters_in_each_part() {
        assert_eq!(
            wrapped(r"a,b]c\d%e", Some(r"f,g]h\i%j"), r"k,l]m\n%o"),
            r"\_a[a\,b\]c\\d%e,f\,g\]h\\i%j]k,l]m\\n%o\_a"
        );
    }

    #[test]
    fn glue_guards_bracket_after_link_and_lone_backslash_before_link() {
        let link = br"\_a[x]y\_a";
        assert_eq!(glue(link, "[注]".as_bytes(), true, false), br"\_w[0]");
        assert_eq!(glue(b"", b"[", true, false), br"\_w[0]");
        assert_eq!(glue(link, "［注］".as_bytes(), true, false), b"");
        assert_eq!(glue(link, b"a[b]", true, false), b"");
        assert_eq!(glue(b"a", b"[b]", false, false), b"");

        assert_eq!(glue(br"a\", link, false, true), br"\");
        assert_eq!(glue(br"a\\", link, false, true), b"");
        assert_eq!(glue(b"a", link, false, true), b"");
        assert_eq!(glue(br"a\", b"b", false, false), b"");
        assert_eq!(glue(link, link, true, true), b"");
    }
}
