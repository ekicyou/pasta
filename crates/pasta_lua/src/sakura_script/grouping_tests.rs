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
