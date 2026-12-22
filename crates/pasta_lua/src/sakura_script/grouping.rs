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
mod tests {
    use super::*;

    /// `group` を引けるようにした Lua で、assert を並べた Lua のコードを走らせる。
    fn run(code: &str) {
        let lua = Lua::new();
        let internal = lua.create_table().unwrap();
        register_internal(&lua, &internal).unwrap();
        lua.globals()
            .set("group", internal.get::<mlua::Function>("group").unwrap())
            .unwrap();
        lua.load(
            r#"
            function snapshot(v)
                if type(v) ~= "table" then return v end
                local out = {}
                for k, x in pairs(v) do out[k] = snapshot(x) end
                return out
            end
            function same(a, b)
                if type(a) ~= "table" or type(b) ~= "table" then return a == b end
                for k, x in pairs(a) do if not same(x, b[k]) then return false end end
                for k in pairs(b) do if a[k] == nil then return false end end
                return true
            end
            function keys(t)
                local n = 0
                for _ in pairs(t) do n = n + 1 end
                return n
            end
            "#,
        )
        .exec()
        .unwrap();
        if let Err(e) = lua.load(code).exec() {
            panic!("{e}");
        }
    }

    #[test]
    fn close_parallel_adds_close_only_when_open() {
        assert_eq!(
            close_parallel(br"a\![parallel,1]b").as_deref(),
            Some(&br"a\![parallel,1]b\![parallel,0]"[..])
        );
        assert_eq!(close_parallel(br"a\![parallel,1]b\![parallel,0]c"), None);
        assert_eq!(close_parallel(b"abc"), None);
        assert_eq!(close_parallel(b""), None);
        // 最後に開いた区間だけを見る
        assert_eq!(
            close_parallel(br"\![parallel,1]x\![parallel,0]\![parallel,1]y").as_deref(),
            Some(&br"\![parallel,1]x\![parallel,0]\![parallel,1]y\![parallel,0]"[..])
        );
        // 閉じる印が開く印より前にしか無い
        assert_eq!(
            close_parallel(br"\![parallel,0]\![parallel,1]").as_deref(),
            Some(&br"\![parallel,0]\![parallel,1]\![parallel,0]"[..])
        );
        // `\\` の後ろは字
        assert_eq!(close_parallel(br"a\\![parallel,1]b"), None);
        assert_eq!(
            close_parallel(br"\\\![parallel,1]b\\![parallel,0]").as_deref(),
            Some(&br"\\\![parallel,1]b\\![parallel,0]\![parallel,0]"[..])
        );
    }

    #[test]
    fn empty_and_nil_give_empty_table() {
        run(r#"
            assert(next(group(nil)) == nil)
            assert(next(group({})) == nil)
        "#);
    }

    #[test]
    fn splits_where_actor_changes() {
        run(r#"
            local A, B = { name = "A" }, { name = "B" }
            local r = group({
                { type = "talk", actor = A, text = "a" },
                { type = "talk", actor = B, text = "b" },
                { type = "talk", actor = A, text = "c" },
            })
            assert(#r == 3)
            assert(r[1].type == "actor" and r[1].actor == A and r[1].tokens[1].text == "a")
            assert(r[2].actor == B and r[2].tokens[1].text == "b")
            assert(r[3].actor == A and r[3].tokens[1].text == "c")
            assert(keys(r[1]) == 3 and keys(r[1].tokens[1]) == 3)
        "#);
    }

    #[test]
    fn speaker_token_three_shapes() {
        run(r#"
            local A, B = { name = "A" }, { name = "B" }
            local ss = { type = "sakura_script", actor = B, text = "\\s[1]" }
            local raw_actor = { type = "raw_script", actor = "未登録", text = "x" }
            local raw = { type = "raw_script", text = "\\e" }
            local r = group({
                { type = "talk", actor = A, text = "a" },
                ss,
                raw_actor,
                raw,
            })
            assert(#r == 3)
            assert(r[1].actor == A)
            assert(r[2].actor == B and r[2].tokens[1] == ss)
            assert(r[3].actor == "未登録" and r[3].tokens[1] == raw_actor)
            -- アクターの無い raw_script はまとまりを分けず、今のまとまりに入る
            assert(r[3].tokens[2] == raw and #r[3].tokens == 2)
        "#);
    }

    #[test]
    fn places_actorless_tokens() {
        run(r#"
            local A = { name = "A" }
            local raw = { type = "raw_script", text = "\\0" }
            local surf = { type = "surface", id = 3 }
            local spot = { type = "spot", actor = A, spot = 1 }
            local r = group({
                raw,
                surf,
                { type = "talk", actor = A, text = "a" },
                spot,
                { type = "talk", actor = A, text = "b" },
            })
            -- まとまりの無い所の raw_script は上の並びへ
            assert(r[1] == raw)
            -- ほかのトークンはアクター無しのまとまりを開く
            assert(r[2].type == "actor" and r[2].actor == nil and r[2].tokens[1] == surf)
            assert(keys(r[2]) == 2)
            assert(r[3].actor == A)
            -- spot はまとまりを閉じない（後ろの台詞は同じまとまりでつながる）
            assert(r[4] == spot)
            assert(#r == 4 and #r[3].tokens == 1 and r[3].tokens[1].text == "ab")
        "#);
    }

    #[test]
    fn actorless_talk_joins_actorless_group() {
        run(r#"
            local surf = { type = "surface", id = 3 }
            local r = group({ surf, { type = "talk", text = "a" } })
            assert(#r == 1 and r[1].tokens[1] == surf and r[1].tokens[2].text == "a")
            assert(r[1].tokens[2].actor == nil and keys(r[1].tokens[2]) == 2)
        "#);
    }

    #[test]
    fn clear_spot_closes_group() {
        run(r#"
            local A = { name = "A" }
            local clear = { type = "clear_spot" }
            local raw = { type = "raw_script", text = "x" }
            local surf = { type = "surface", id = 1 }
            local r = group({
                { type = "talk", actor = A, text = "a" },
                clear,
                raw,
                surf,
                { type = "talk", actor = A, text = "b" },
            })
            assert(#r == 5)
            assert(r[1].actor == A and r[1].tokens[1].text == "a")
            assert(r[2] == clear and r[3] == raw)
            assert(r[4].actor == nil and r[4].tokens[1] == surf)
            -- アクター無しのまとまりへアクター付きの台詞が来たら分ける
            assert(#r[4].tokens == 1 and r[5].actor == A and r[5].tokens[1].text == "b")
        "#);
    }

    #[test]
    fn merge_and_no_merge() {
        run(r#"
            local A = { name = "A" }
            local surf = { type = "surface", id = 1 }
            local t1 = { type = "talk", actor = A, text = "ab", seams = { 1 } }
            local t2 = { type = "talk", actor = A, text = "cd", seams = { 2 } }
            local t3 = { type = "talk", actor = A, text = 5 }
            local t4 = { type = "talk", actor = A, text = "e" }
            local before = snapshot({ t1, t2, t3, t4 })
            local r = group({ t1, t2, t3, surf, t4 })
            assert(#r == 1)
            local ts = r[1].tokens
            assert(#ts == 3)
            assert(ts[1].text == "abcd5" and ts[1].actor == A)
            assert(same(ts[1].seams, { 1, 4 }))
            assert(ts[2] == surf)
            -- 台詞が 1 つでも新しい表
            assert(ts[3] ~= t4 and ts[3].text == "e" and ts[3].seams == nil)
            assert(same(before, { t1, t2, t3, t4 }))
        "#);
    }

    #[test]
    fn single_talk_copies_seams() {
        run(r#"
            local t = { type = "talk", text = "ab", seams = { 2 } }
            local r = group({ t })
            local m = r[1].tokens[1]
            assert(m ~= t and m.seams ~= t.seams and same(m.seams, { 2 }))
            m.seams[1] = 9
            assert(t.seams[1] == 2)
        "#);
    }

    #[test]
    fn closes_parallel_before_merging() {
        run(r#"
            local open = "\\![parallel,1]x"
            local r = group({
                { type = "talk", text = open, seams = { 1 } },
                { type = "talk", text = "y", seams = { 1 } },
            })
            local m = r[1].tokens[1]
            local closed = open .. "\\![parallel,0]"
            assert(m.text == closed .. "y")
            assert(same(m.seams, { 1, #closed + 1 }))
            -- 1 つだけなら閉じない
            r = group({ { type = "talk", text = open } })
            assert(r[1].tokens[1].text == open)
        "#);
    }

    #[test]
    fn seams_only_on_later_talk() {
        run(r#"
            local r = group({
                { type = "talk", text = "abc" },
                { type = "talk", text = "d", seams = { 1 } },
            })
            assert(same(r[1].tokens[1].seams, { 4 }))
        "#);
    }

    #[test]
    fn link_talk_becomes_anchor_and_keeps_link_fields() {
        run(r#"
            local A = { name = "A" }
            local l1 = { target = "散歩", scope = "メイン_1", args = { 1 }, var = { x = 2 } }
            local l2 = { target = "On,]", scope = "メイン_1" }
            local l3 = { target = "昼寝" }
            local tokens = {
                { type = "talk", actor = A, text = "前", seams = { 1 } },
                { type = "talk", actor = A, text = "お散歩", link = l1, seams = { 1 } },
                { type = "talk", actor = A, text = "と" },
                { type = "talk", actor = A, text = "\\e%x", link = l2 },
                { type = "talk", actor = A, text = "後", seams = { 1 } },
                { type = "surface", id = 1 },
                { type = "talk", actor = A, text = 5, link = l3 },
                { type = "talk", actor = A, text = "終" },
            }
            local before = snapshot(tokens)
            local r = group(tokens)
            assert(#r == 1 and #r[1].tokens == 3)
            local m, last = r[1].tokens[1], r[1].tokens[3]
            local head = "前\\_a[散歩,メイン_1]お散歩\\_aと\\_a[On\\,\\]]\\\\e%x\\_a"
            assert(m.text == head .. "後", m.text)
            assert(#m.links == 2 and m.links[1] == l1 and m.links[2] == l2)
            assert(m.link == nil)
            assert(same(m.seams, { 1, #"前" + 1, #head + 1 }))
            assert(last.text == "\\_a[昼寝]5\\_a終", last.text)
            assert(#last.links == 1 and last.links[1] == l3)
            assert(same(before, tokens))
        "#);
    }

    #[test]
    fn guards_seam_between_link_and_talk() {
        run(r#"
            local link = { type = "talk", text = "お散歩", link = { target = "散歩" } }
            local LINK = "\\_a[散歩]お散歩\\_a"
            local function talk(text, seams) return { type = "talk", text = text, seams = seams } end
            local function one(...)
                local ts = group({ ... })[1].tokens
                assert(#ts == 1)
                return ts[1]
            end
            local m = one(link, talk("[注]", { 1 }))
            assert(m.text == LINK .. "\\_w[0][注]", m.text)
            assert(same(m.seams, { #LINK + #"\\_w[0]" + 1 }))
            assert(one(link, talk(""), talk("[注]")).text == LINK .. "\\_w[0][注]")
            assert(one(link, talk("と"), talk("[注]")).text == LINK .. "と[注]")
            assert(one(link, talk("と[注]")).text == LINK .. "と[注]")
            assert(one(link, link).text == LINK .. LINK)

            m = one(talk("a\\"), link)
            assert(m.text == "a\\\\" .. LINK, m.text)
            assert(one(talk("a\\"), talk(""), link).text == "a\\\\" .. LINK)
            assert(one(talk("a\\\\"), link).text == "a\\\\" .. LINK)

            -- 台詞でないトークンを挟んでも、まとまりが変わっても印は残る
            local surf = { type = "surface", id = 1 }
            local ts = group({ link, surf, talk(""), surf, talk("[注]", { 1 }), talk("[2]") })[1].tokens
            assert(ts[5].text == "\\_w[0][注][2]", ts[5].text)
            assert(same(ts[5].seams, { #"\\_w[0]" + 1 }))
            local A, B = { name = "A" }, { name = "B" }
            local r = group({
                { type = "talk", actor = A, text = "x", link = { target = "散歩" } },
                { type = "talk", actor = B, text = "[注]" },
            })
            assert(r[2].tokens[1].text == "\\_w[0][注]")
        "#);
    }

    #[test]
    fn talk_without_link_has_no_links() {
        run(r#"
            local r = group({ { type = "talk", text = "a" }, { type = "talk", text = "b" } })
            local m = r[1].tokens[1]
            assert(m.text == "ab" and m.links == nil and keys(m) == 2)
        "#);
    }

    #[test]
    fn link_talk_without_text_errors() {
        run(r#"
            assert(not pcall(group, { { type = "talk", link = { target = "散歩" } } }))
        "#);
    }

    #[test]
    fn inner_tokens_are_original_tables_and_input_untouched() {
        run(r#"
            local A = { name = "A" }
            local choice = { type = "choice", var = { x = 1 } }
            local cue = { type = "cue", def = {}, args = { 1 } }
            local tokens = {
                { type = "talk", actor = A, text = "a" },
                choice,
                cue,
                { type = "spot", actor = A, spot = 0 },
                { type = "clear_spot" },
            }
            local before = snapshot(tokens)
            local r = group(tokens)
            assert(r[1].tokens[2] == choice and r[1].tokens[3] == cue)
            assert(r[1].tokens[2].var == choice.var)
            assert(r[2] == tokens[4] and r[3] == tokens[5])
            assert(r[1].actor == A)
            assert(same(before, tokens))
        "#);
    }

    #[test]
    fn non_string_first_text_errors_only_when_merging() {
        run(r#"
            local r = group({ { type = "talk", text = 7 } })
            assert(r[1].tokens[1].text == 7)
            assert(not pcall(group, { { type = "talk", text = 7 }, { type = "talk", text = "x" } }))
            assert(not pcall(group, { { type = "talk", text = "x" }, { type = "talk" } }))
        "#);
    }

    #[test]
    fn reads_sequence_until_first_nil() {
        run(r#"
            local r = group({ { type = "talk", text = "a" }, nil, { type = "talk", text = "b" } })
            assert(#r == 1 and r[1].tokens[1].text == "a")
        "#);
    }
}
