//! 話者のまとめ（トークン列を話者ごとにまとめ、続いた台詞をつなぐ）。

use super::link;
use mlua::{Lua, LuaString, Table, Value};

const PARALLEL_OPEN: &[u8] = br"\![parallel,1]";
const PARALLEL_CLOSE: &[u8] = br"\![parallel,0]";

/// つなぎかけの台詞。`text` は 2 つ目をつなぐまで元の値のまま持つ。
struct Pending {
    actor: Value,
    text: Value,
    joined: Option<Vec<u8>>,
    seams: Option<Vec<f64>>,
    /// 台詞の中のリンクの欄（出てきた順）
    links: Vec<Table>,
}

/// 開いているまとまり。表は開いた時に上の並びへ入れ、中身は走査しながら足す。
struct Group {
    actor: Value,
    tokens: Table,
    pending: Option<Pending>,
}

fn is_truthy(v: &Value) -> bool {
    !matches!(v, Value::Nil | Value::Boolean(false))
}

fn type_is(ty: &Value, name: &str) -> bool {
    matches!(ty, Value::String(s) if s.as_bytes() == name.as_bytes())
}

fn push_seams(
    lua: &Lua,
    dest: &mut Option<Vec<f64>>,
    seams: Value,
    offset: f64,
) -> mlua::Result<()> {
    if !is_truthy(&seams) {
        return Ok(());
    }
    let Value::Table(seams) = seams else {
        return Err(mlua::Error::runtime(
            "bad argument #1 to 'ipairs' (table expected)",
        ));
    };
    let dest = dest.get_or_insert_with(Vec::new);
    for i in 1.. {
        let p: Value = seams.raw_get(i)?;
        if p.is_nil() {
            break;
        }
        let Some(p) = lua.coerce_number(p)? else {
            return Err(mlua::Error::runtime(
                "attempt to perform arithmetic on a seam",
            ));
        };
        dest.push(p + offset);
    }
    Ok(())
}

fn concat_error(text: &Value) -> mlua::Error {
    mlua::Error::runtime(format!(
        "attempt to concatenate field 'text' (a {} value)",
        text.type_name()
    ))
}

/// 台詞の字を読む。リンクならアンカーの字に替え、欄を `links` へ足す。
fn talk_text(lua: &Lua, talk: &Table, links: &mut Vec<Table>) -> mlua::Result<Value> {
    let text: Value = talk.get("text")?;
    let Value::Table(link) = talk.get("link")? else {
        return Ok(text);
    };
    let Some(display) = lua.coerce_string(text.clone())? else {
        return Err(concat_error(&text));
    };
    let target: LuaString = link.get("target")?;
    let scope = match link.get("scope")? {
        Value::String(s) => Some(s),
        _ => None,
    };
    let wrapped = link::wrap(
        &target.as_bytes(),
        scope.as_ref().map(|s| s.as_bytes()).as_deref(),
        &display.as_bytes(),
    );
    links.push(link);
    Ok(Value::String(lua.create_string(wrapped)?))
}

/// 台詞の字 `piece` の前に挟む字を返し、空でなければ `after_link` を書き換える。
fn next_glue(before: &[u8], piece: &[u8], after_link: &mut bool, is_link: bool) -> &'static [u8] {
    let glue = link::glue(before, piece, *after_link, is_link);
    if !piece.is_empty() {
        *after_link = is_link;
    }
    glue
}

impl Pending {
    fn start(lua: &Lua, talk: &Table, after_link: &mut bool) -> mlua::Result<Self> {
        let mut links = Vec::new();
        let mut text = talk_text(lua, talk, &mut links)?;
        let mut glue: &[u8] = b"";
        if let Value::String(s) = &text {
            let glued = {
                let piece = s.as_bytes();
                glue = next_glue(b"", &piece, after_link, !links.is_empty());
                (!glue.is_empty()).then(|| [glue, &piece].concat())
            };
            if let Some(glued) = glued {
                text = Value::String(lua.create_string(glued)?);
            }
        }
        let mut seams = None;
        push_seams(lua, &mut seams, talk.get("seams")?, glue.len() as f64)?;
        Ok(Self {
            actor: talk.get("actor")?,
            text,
            joined: None,
            seams,
            links,
        })
    }

    fn join(&mut self, lua: &Lua, talk: &Table, after_link: &mut bool) -> mlua::Result<()> {
        let mut text = match self.joined.take() {
            Some(b) => b,
            None => match &self.text {
                Value::String(s) => s.as_bytes().to_vec(),
                other => {
                    return Err(mlua::Error::runtime(format!(
                        "attempt to index field 'text' (a {} value)",
                        other.type_name()
                    )));
                }
            },
        };
        if let Some(closed) = close_parallel(&text) {
            text = closed;
        }
        let link_count = self.links.len();
        let next = talk_text(lua, talk, &mut self.links)?;
        let is_link = self.links.len() > link_count;
        let Some(piece) = lua.coerce_string(next.clone())? else {
            return Err(concat_error(&next));
        };
        let piece = piece.as_bytes();
        text.extend_from_slice(next_glue(&text, &piece, after_link, is_link));
        push_seams(lua, &mut self.seams, talk.get("seams")?, text.len() as f64)?;
        text.extend_from_slice(&piece);
        self.joined = Some(text);
        Ok(())
    }

    /// Lua の `{ type = "talk", actor = …, text = …, seams = …, links = … }` と同じ順で欄を入れる。
    fn into_table(self, lua: &Lua) -> mlua::Result<Table> {
        let t = lua.create_table_with_capacity(0, 4)?;
        t.raw_set("type", "talk")?;
        t.raw_set("actor", self.actor)?;
        match self.joined {
            Some(b) => t.raw_set("text", lua.create_string(b)?)?,
            None => t.raw_set("text", self.text)?,
        }
        if let Some(seams) = self.seams {
            t.raw_set("seams", lua.create_sequence_from(seams)?)?;
        }
        if !self.links.is_empty() {
            t.raw_set("links", lua.create_sequence_from(self.links)?)?;
        }
        Ok(t)
    }
}

impl Group {
    fn open(lua: &Lua, result: &Table, actor: Value) -> mlua::Result<Self> {
        let tokens = lua.create_table()?;
        let t = lua.create_table_with_capacity(0, 3)?;
        t.raw_set("type", "actor")?;
        t.raw_set("actor", actor.clone())?;
        t.raw_set("tokens", &tokens)?;
        result.raw_push(t)?;
        Ok(Self {
            actor,
            tokens,
            pending: None,
        })
    }

    fn push(
        &mut self,
        lua: &Lua,
        token: Table,
        ty: &Value,
        after_link: &mut bool,
    ) -> mlua::Result<()> {
        if type_is(ty, "talk") {
            match &mut self.pending {
                Some(p) => p.join(lua, &token, after_link)?,
                None => self.pending = Some(Pending::start(lua, &token, after_link)?),
            }
            return Ok(());
        }
        self.flush(lua)?;
        self.tokens.raw_push(token)
    }

    fn flush(&mut self, lua: &Lua) -> mlua::Result<()> {
        if let Some(p) = self.pending.take() {
            self.tokens.raw_push(p.into_table(lua)?)?;
        }
        Ok(())
    }
}

fn close(lua: &Lua, current: &mut Option<Group>) -> mlua::Result<()> {
    if let Some(mut g) = current.take() {
        g.flush(lua)?;
    }
    Ok(())
}

/// トークン列を話者ごとにまとめ、まとまりの中で続いた台詞をつなぐ。
pub(crate) fn group(lua: &Lua, tokens: &Value) -> mlua::Result<Table> {
    let result = lua.create_table()?;
    if !is_truthy(tokens) {
        return Ok(result);
    }
    let Value::Table(tokens) = tokens else {
        return Err(mlua::Error::runtime(format!(
            "bad argument #1 to 'ipairs' (table expected, got {})",
            tokens.type_name()
        )));
    };
    let mut current: Option<Group> = None;
    // 話し手の無いまとまりは切り替えのタグを出さず、前の台詞に続くので、まとまりをまたいで持つ
    let mut after_link = false;
    for i in 1.. {
        let token = match tokens.raw_get::<Value>(i)? {
            Value::Nil => break,
            Value::Table(t) => t,
            other => {
                return Err(mlua::Error::runtime(format!(
                    "attempt to index local 'token' (a {} value)",
                    other.type_name()
                )));
            }
        };
        let ty: Value = token.get("type")?;
        if type_is(&ty, "spot") {
            result.raw_push(token)?;
        } else if type_is(&ty, "clear_spot") {
            close(lua, &mut current)?;
            result.raw_push(token)?;
        } else if type_is(&ty, "talk")
            || type_is(&ty, "sakura_script")
            || (type_is(&ty, "raw_script") && !token.get::<Value>("actor")?.is_nil())
        {
            let actor: Value = token.get("actor")?;
            if current.as_ref().is_none_or(|g| g.actor != actor) {
                close(lua, &mut current)?;
                current = Some(Group::open(lua, &result, actor)?);
            }
            if let Some(g) = current.as_mut() {
                g.push(lua, token, &ty, &mut after_link)?;
            }
        } else if type_is(&ty, "raw_script") {
            match current.as_mut() {
                Some(g) => g.push(lua, token, &ty, &mut after_link)?,
                None => result.raw_push(token)?,
            }
        } else {
            if current.is_none() {
                current = Some(Group::open(lua, &result, Value::Nil)?);
            }
            if let Some(g) = current.as_mut() {
                g.push(lua, token, &ty, &mut after_link)?;
            }
        }
    }
    close(lua, &mut current)?;
    Ok(result)
}

/// 開いたままのパラレルの区間を閉じる。閉じる印を足すときだけ `Some`。
pub(crate) fn close_parallel(text: &[u8]) -> Option<Vec<u8>> {
    let mut open = false;
    let mut rest = text;
    // `\\` の後ろは字なので、`\` は次の 1 字と組で読み飛ばす
    while let Some(at) = rest.iter().position(|b| *b == b'\\') {
        rest = &rest[at..];
        if rest.starts_with(PARALLEL_OPEN) {
            open = true;
        } else if rest.starts_with(PARALLEL_CLOSE) {
            open = false;
        }
        rest = rest.get(2..).unwrap_or_default();
    }
    if !open {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() + PARALLEL_CLOSE.len());
    out.extend_from_slice(text);
    out.extend_from_slice(PARALLEL_CLOSE);
    Some(out)
}

pub(super) fn register_internal(lua: &Lua, internal: &Table) -> mlua::Result<()> {
    internal.set(
        "group",
        lua.create_function(|lua, tokens: Value| group(lua, &tokens))?,
    )?;
    Ok(())
}

#[cfg(test)]
#[path = "grouping_tests.rs"]
mod tests;
