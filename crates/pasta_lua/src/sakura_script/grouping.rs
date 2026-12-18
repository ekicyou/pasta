//! 話者のまとめ（トークン列を話者ごとにまとめ、続いた台詞をつなぐ）。

use mlua::{Lua, Table, Value};

const PARALLEL_OPEN: &[u8] = br"\![parallel,1]";
const PARALLEL_CLOSE: &[u8] = br"\![parallel,0]";

/// つなぎかけの台詞。`text` は 2 つ目をつなぐまで元の値のまま持つ。
struct Pending {
    actor: Value,
    text: Value,
    joined: Option<Vec<u8>>,
    seams: Option<Vec<f64>>,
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

impl Pending {
    fn start(lua: &Lua, talk: &Table) -> mlua::Result<Self> {
        let mut seams = None;
        push_seams(lua, &mut seams, talk.get("seams")?, 0.0)?;
        Ok(Self {
            actor: talk.get("actor")?,
            text: talk.get("text")?,
            joined: None,
            seams,
        })
    }

    fn join(&mut self, lua: &Lua, talk: &Table) -> mlua::Result<()> {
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
        push_seams(lua, &mut self.seams, talk.get("seams")?, text.len() as f64)?;
        let next: Value = talk.get("text")?;
        let type_name = next.type_name();
        let Some(next) = lua.coerce_string(next)? else {
            return Err(mlua::Error::runtime(format!(
                "attempt to concatenate field 'text' (a {type_name} value)"
            )));
        };
        text.extend_from_slice(&next.as_bytes());
        self.joined = Some(text);
        Ok(())
    }

    /// Lua の `{ type = "talk", actor = …, text = …, seams = … }` と同じ順で欄を入れる。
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

    fn push(&mut self, lua: &Lua, token: Table, ty: &Value) -> mlua::Result<()> {
        if type_is(ty, "talk") {
            match &mut self.pending {
                Some(p) => p.join(lua, &token)?,
                None => self.pending = Some(Pending::start(lua, &token)?),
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
                g.push(lua, token, &ty)?;
            }
        } else if type_is(&ty, "raw_script") {
            match current.as_mut() {
                Some(g) => g.push(lua, token, &ty)?,
                None => result.raw_push(token)?,
            }
        } else {
            if current.is_none() {
                current = Some(Group::open(lua, &result, Value::Nil)?);
            }
            if let Some(g) = current.as_mut() {
                g.push(lua, token, &ty)?;
            }
        }
    }
    close(lua, &mut current)?;
    Ok(result)
}

/// 開いたままのパラレルの区間を閉じる。閉じる印を足すときだけ `Some`。
pub(crate) fn close_parallel(text: &[u8]) -> Option<Vec<u8>> {
    let open = text
        .windows(PARALLEL_OPEN.len())
        .rposition(|w| w == PARALLEL_OPEN)?;
    if text[open..]
        .windows(PARALLEL_CLOSE.len())
        .any(|w| w == PARALLEL_CLOSE)
    {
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
