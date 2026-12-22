//! 見た目に関わるタグの見分けと、bind の引数の読み取り。

/// 見た目に関わるタグの種類
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TagKind<'a> {
    Surface(&'a [u8]),
    Scope,
    Bind(&'a [u8]),
}

/// bind の引数の 2〜4 番目（省いた欄は空）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BindSpec<'a> {
    pub cat: &'a [u8],
    pub part: &'a [u8],
    pub val: &'a [u8],
}

fn surface_id<'a>(name: &'a [u8], arg: Option<&'a [u8]>) -> Option<&'a [u8]> {
    let id = match (name, arg) {
        (b"s", Some(a)) => a,
        ([b's', d], _) if d.is_ascii_digit() => &name[1..],
        _ => return None,
    };
    (!id.is_empty()).then_some(id)
}

fn is_scope(name: &[u8], arg: Option<&[u8]>) -> bool {
    matches!(name, b"0" | b"1" | b"h" | b"u")
        || (name == b"p" && arg.is_some())
        || matches!(name, [b'p', d] if d.is_ascii_digit())
}

fn is_bind(name: &[u8], arg: Option<&[u8]>) -> bool {
    name == b"!" && arg.is_some_and(|a| a.starts_with(b"bind,") || a.starts_with(b"bind-noevent,"))
}

/// タグを名前の正確な一致で分類する。見た目に関わらなければ None。
pub(crate) fn classify<'a>(name: &'a [u8], arg: Option<&'a [u8]>) -> Option<TagKind<'a>> {
    if let Some(id) = surface_id(name, arg) {
        Some(TagKind::Surface(id))
    } else if is_scope(name, arg) {
        Some(TagKind::Scope)
    } else if is_bind(name, arg) {
        arg.map(TagKind::Bind)
    } else {
        None
    }
}

/// bind の引数を `,` の単純な分割で読む。`"`・`\` を含むかカテゴリが空なら None。
pub(crate) fn parse_bind(arg: &[u8]) -> Option<BindSpec<'_>> {
    if arg.iter().any(|&b| b == b'"' || b == b'\\') {
        return None;
    }
    let mut f = arg.split(|&b| b == b',').skip(1);
    let cat = f.next().filter(|c| !c.is_empty())?;
    Some(BindSpec {
        cat,
        part: f.next().unwrap_or_default(),
        val: f.next().unwrap_or_default(),
    })
}
