-- 組み立て（sakura_builder）に cue のトークンを通すテスト
-- 本物の @pasta_sakura_script（BudouX・待ち）を使う
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

local BUILDER = require("pasta.shiori.sakura_builder")
local APPEARANCE = require("pasta.shiori.appearance")
local CUE_RENDER = require("pasta.shiori.cue_render")

local MARK = "\\![cbmark]"
local MARK_PATTERN = "\\!%[cbmark%]"

local function spots()
    return { ["さくら"] = 0, ["うにゅう"] = 1 }
end

local function new_act(extra, line_newlines)
    local ACT = require("pasta.act")
    local a = { name = "さくら", spot = 0 }
    local b = { name = "うにゅう", spot = 1 }
    for k, v in pairs(extra or {}) do
        a[k] = v
        b[k] = v
    end
    local act = ACT.new({ sakura = a, kero = b })
    act._line_newlines = line_newlines
    return act
end

-- fill(act, さくら, うにゅう, cue) で積んで組み立てる。cue() は with_cues の時だけ印のト書きを積む
local function build_once(fill, opts, with_cues)
    local act = new_act(opts.actor, opts.line_newlines)
    local function cue()
        if with_cues then act:cue("cbmark") end
    end
    fill(act, act.actors.sakura, act.actors.kero, cue)
    local config = { line_newlines = opts.line_newlines, columns_out = {} }
    local appearance = APPEARANCE.new()
    local out = BUILDER.build(act:build(), config, spots(), appearance)
    return out, config.columns_out, appearance
end

-- ト書きを挟まない出力と、挟んでト書きの出力を取り除いた出力が一致することを確かめる
local function same_without_cues(fill, opts)
    opts = opts or {}
    local plain, plain_cols, plain_app = build_once(fill, opts, false)
    local mixed, mixed_cols, mixed_app = build_once(fill, opts, true)
    local stripped, n = mixed:gsub(MARK_PATTERN, "")
    expect(stripped):toBe(plain)
    expect(mixed_cols):toEqual(plain_cols)
    expect(mixed_app):toEqual(plain_app)
    expect(n > 0):toBe(true)
    return plain, mixed
end

describe("cue の組み立て - 台詞の出力が変わらない（特性化）", function()
    test("BudouX の改行: 同じ話し手の行の間", function()
        same_without_cues(function(act, s, _, cue)
            act:line():talk(s, "きょうはとてもいいてんきですね。")
            cue()
            act:line():talk(s, "おさんぽにでかけましょう。")
            cue()
            act:line():talk(s, "そうしましょう。")
        end, { actor = { budoux = { 10 } } })
    end)

    test("BudouX の改行: 言葉の途中で行を分けた時", function()
        same_without_cues(function(act, s, _, cue)
            act:line():talk(s, "わたしのな")
            cue()
            act:line():talk(s, "まえはさくらです。よろしくおねがいします。")
        end, { actor = { budoux = { 8 } } })
    end)

    test("自動の待ちと行末の待ち", function()
        same_without_cues(function(act, s, _, cue)
            act:line():talk(s, "こんにちは。")
            cue()
            act:line():talk(s, "げんき、ですか？")
            cue()
            act:line():talk(s, "それは……よかった！")
        end, { actor = { script_wait_period_eol = 700, script_wait_normal_eol = 300 } })
    end)

    test("自動の待ち: 「！」と「？」の並びの間", function()
        same_without_cues(function(act, s, _, cue)
            act:line():talk(s, "あ！")
            cue()
            act:line():talk(s, "？い")
        end, { actor = { script_wait_period_eol = 700, script_wait_normal_eol = 300 } })
    end)

    test("自動の待ち: 「。」と「」」の並びの間", function()
        same_without_cues(function(act, s, _, cue)
            act:talk(s, "「あ。")
            cue()
            act:talk(s, "」いい。")
        end)
    end)

    test("行末の待ち: 行末の直後の作者の待ち", function()
        same_without_cues(function(act, s, _, cue)
            act:talk(s, "あ。")
            cue()
            act:sakura_script(s, "\\_w[500]")
        end, { actor = { script_wait_period_eol = 700 } })
        same_without_cues(function(act, s, _, cue)
            act:talk(s, "あ。")
            cue()
            act:talk(s, "\\_w[500]")
        end, { actor = { script_wait_period_eol = 700 } })
        same_without_cues(function(act, s, _, cue)
            act:line():talk(s, "あ。")
            cue()
            act:line():talk(s, "\\_w[500]い。")
        end, { actor = { script_wait_period_eol = 700 } })
    end)

    test("縦書きの列（幅の違う列と飛び）", function()
        same_without_cues(function(act, s, _, cue)
            act:line():talk(s, "あいうえおかきくけこ")
            cue()
            act:line():talk(s, "さしすせそ")
            cue()
            act:line():sakura_script(s, "\\_l[-283,0]")
            cue()
            act:line():talk(s, "たちつてと")
        end, { actor = { budoux = { 4, 8 }, budoux_jump = { 6, 4 } } })
    end)

    test("継ぎ目の改行（line_newlines）", function()
        same_without_cues(function(act, s, _, cue)
            act:line():talk(s, "いちぎょうめ。")
            cue()
            act:line():talk(s, "にぎょうめ。")
            cue()
            act:line():sakura_script(s, "\\s[5]")
            cue()
            act:line():talk(s, "さんぎょうめ。")
        end, { line_newlines = 1.8, actor = { budoux = { 12 } } })
    end)

    test("話者の切り替えと段落の区切り", function()
        same_without_cues(function(act, s, k, cue)
            cue()
            act:line():talk(s, "おはよう。")
            cue()
            act:line():talk(k, "おう。")
            cue()
            act:line():talk(s, "きょうも")
            cue()
            act:line():talk(s, "がんばろう。")
            cue()
        end, { line_newlines = 1.8, actor = { budoux = { 8 } } })
    end)

    test("表情・待ち・改行・消去を挟む", function()
        same_without_cues(function(act, s, k, cue)
            act:line():sakura_script(s, "\\s[5]")
            cue()
            act:talk(s, "にこっ。")
            cue()
            act:surface(3)
            cue()
            act:wait(500)
            cue()
            act:newline(1)
            act:line():talk(s, "つづき。")
            cue()
            act:clear()
            cue()
            act:line():talk(k, "けろ。")
        end, { actor = { budoux = { 6 } } })
    end)

    test("選択肢の前後", function()
        same_without_cues(function(act, s, _, cue)
            act:line():talk(s, "どうする？")
            cue()
            act:choice("甲先", "甲")
            cue()
            act:choice("乙先", "乙")
            cue()
            act:line():talk(s, "えらんでね。")
        end, { actor = { budoux = { 10 } } })
    end)

    test("話し手の無い出力の頭と選択肢だけ", function()
        same_without_cues(function(act, _, _, cue)
            cue()
            act:choice("甲先", "甲")
            cue()
            act:choice("乙先", "乙")
        end)
    end)
end)

describe("cue の組み立て - 台詞をト書きの置き場でつなぐ", function()
    local join = BUILDER._internal.join_cue_talks
    local c1, c2 = { type = "cue" }, { type = "cue" }

    test("台詞・ト書き・台詞は置き場を挟んだ 1 つの台詞になり、継ぎ目は置き場の分ずれる", function()
        local out = join({
            { type = "talk", text = "あ", seams = { 1 } },
            c1, c2,
            { type = "talk", text = "い", seams = { 1 } },
        })
        expect(#out):toBe(1)
        local slots = "\\![\31cue,1]\\![\31cue,2]"
        expect(out[1].text):toBe("あ" .. slots .. "い")
        expect(out[1].seams):toEqual({ 1, 4 + #slots })
        expect(out[1].cues[1]):toBe(c1)
        expect(out[1].cues[2]):toBe(c2)
    end)

    test("空の台詞・単独の \\ で終わる台詞・台詞でない後ろはつながない", function()
        for _, tokens in ipairs({
            { { type = "talk", text = "" }, c1, { type = "talk", text = "い" } },
            { { type = "talk", text = "あ\\" }, c1, { type = "talk", text = "い" } },
            { { type = "talk", text = "あ" }, c1, { type = "wait", ms = 1 } },
        }) do
            local out = join(tokens)
            expect(#out):toBe(3)
            expect(out[2]):toBe(c1)
        end
    end)
end)

describe("cue の組み立て - 出し方", function()
    test("組み立ての文脈が無ければ瞬間の命令を出す", function()
        local act = new_act()
        act:line():talk(act.actors.sakura, "あ")
        act:cue("cbmark")
        expect(BUILDER.build(act:build(), {}, spots())):toBe("\\p[0]あ" .. MARK .. "\\e")
    end)

    test("瞬間の命令を出さない文脈なら出さない", function()
        local act = new_act()
        act:line():talk(act.actors.sakura, "あ")
        act:cue("cbmark")
        local ctx = CUE_RENDER.new({ instant = false })
        expect(BUILDER.build(act:build(), { cue = ctx }, spots())):toBe("\\p[0]あ\\e")
        expect(ctx.emitted):toBe(false)
    end)

    test("単独の \\ の後でもタグが食われない", function()
        local act = new_act()
        act:raw_script("x\\")
        act:cue("cbmark")
        expect(BUILDER.build(act:build(), {}, spots())):toBe("x\\\\" .. MARK .. "\\e")
    end)

    test("台詞の単独の \\ の後でもタグが食われない", function()
        local act = new_act()
        act:talk(act.actors.sakura, "あ\\")
        act:cue("cbmark")
        local out = BUILDER.build(act:build(), {}, spots())
        expect(out:sub(-#MARK - 2)):toBe(MARK .. "\\e")
        expect(out:sub(-#MARK - 4, -#MARK - 3)):toBe("\\\\")
    end)

    test("作者が置き場と同じ字の並びを書いても、ト書きの無い番号は空になる", function()
        local act = new_act()
        act:talk(act.actors.sakura, "あ\\![\31cue,9]")
        act:cue("cbmark")
        act:talk(act.actors.sakura, "い")
        expect(BUILDER.build(act:build(), {}, spots())):toBe("\\p[0]あ" .. MARK .. "い\\e")
    end)

    test("アクターに付く値は今の吹き出しへ戻る", function()
        require("pasta.store").reset()
        local act = new_act()
        act:line():talk(act.actors.sakura, "あ")
        act:cue("透明度", "うにゅう", { n = 1, 50 })
        act:line():talk(act.actors.sakura, "い")
        expect(BUILDER.build(act:build(), {}, spots()))
            :toBe("\\p[0]あ\\p[1]\\![set,alpha,50]\\p[0]い\\e")
        require("pasta.store").reset()
    end)
end)

describe("cue の組み立て - 外見の記録", function()
    test("\\p の往復を含むト書きでも外見の記録が変わらない", function()
        require("pasta.store").reset()
        local function run(with_cue)
            local act = new_act()
            act:line():sakura_script(act.actors.sakura, "\\s[5]")
            act:talk(act.actors.sakura, "あ")
            if with_cue then act:cue("透明度", "うにゅう", { n = 1, 50 }) end
            act:line():talk(act.actors.kero, "い")
            local appearance = APPEARANCE.new()
            local out = BUILDER.build(act:build(), {}, spots(), appearance)
            return out, appearance
        end
        local _, plain = run(false)
        local out, mixed = run(true)
        expect(out:find("\\![set,alpha,50]", 1, true) ~= nil):toBe(true)
        expect(mixed):toEqual(plain)
        expect(mixed.actors["さくら"].surface):toBe("5")
        expect(mixed.detached):toBeNil()
        require("pasta.store").reset()
    end)
end)

describe("cue の組み立て - 台詞と選択肢に数えない", function()
    test("ト書きだけの組は台詞を話さない", function()
        local act = new_act()
        act:cue("cbmark")
        act:cue("cbmark")
        expect(BUILDER.speaks(act:build())):toBe(false)
    end)

    test("ト書きだけなら cue だけのまま、字を出せば emitted", function()
        local act = new_act()
        act:cue("cbmark")
        local ctx = CUE_RENDER.new()
        BUILDER.build(act:build(), { cue = ctx }, spots())
        expect(ctx.cue_only):toBe(true)
        expect(ctx.emitted):toBe(true)
    end)

    test("台詞を 1 つでも見たら cue だけでない", function()
        local act = new_act()
        act:cue("cbmark")
        act:talk(act.actors.sakura, "あ")
        local ctx = CUE_RENDER.new()
        BUILDER.build(act:build(), { cue = ctx }, spots())
        expect(ctx.cue_only):toBe(false)
    end)

    test("組の中の字の無いトークンでも cue だけでない", function()
        local act = new_act()
        act:cue("cbmark")
        act:wait(100)
        local ctx = CUE_RENDER.new()
        BUILDER.build(act:build(), { cue = ctx }, spots())
        expect(ctx.cue_only):toBe(false)
    end)

    test("最上位の raw_script では cue だけでない", function()
        local act = new_act()
        act:raw_script("\\![raise,x]")
        act:cue("cbmark")
        local ctx = CUE_RENDER.new()
        BUILDER.build(act:build(), { cue = ctx }, spots())
        expect(ctx.cue_only):toBe(false)
    end)

    test("割り当ての spot・clear_spot は cue だけを崩さず、cue が無ければ cue を見ていない", function()
        local act = new_act()
        act:clear_spot()
        act:set_spot("sakura", 0)
        act:cue("cbmark")
        local ctx = CUE_RENDER.new()
        BUILDER.build(act:build(), { cue = ctx }, spots())
        expect(ctx.cue_only):toBe(true)
        expect(ctx.cue_seen):toBe(true)

        act:clear_spot()
        act:set_spot("sakura", 0)
        ctx = CUE_RENDER.new()
        BUILDER.build(act:build(), { cue = ctx }, spots())
        expect(ctx.cue_seen):toBe(false)
    end)
end)

-- ============================================================================
-- SHIORI の要求を通した組み立て: 204・確定の時・印
-- 依存閉包を新しく読み込んで走らせ、終わったら元のモジュールとグローバルの SHIORI に戻す
-- ============================================================================

local SHIORI_RELOAD = {
    "pasta.shiori.entry",
    "pasta.shiori.event",
    "pasta.shiori.event.register",
    "pasta.shiori.event.callback",
    "pasta.shiori.event.boot",
    "pasta.shiori.event.choice_select",
    "pasta.shiori.event.second_change",
    "pasta.shiori.event.sys_resume",
    "pasta.shiori.event.mouse",
    "pasta.shiori.event.scene_play",
    "pasta.shiori.event.external_control",
    "pasta.shiori.event.recommend",
    "pasta.shiori.event.virtual_dispatcher",
    "pasta.shiori.res",
    "pasta.shiori.stop",
    "pasta.shiori.act",
    "pasta.shiori.sakura_builder",
    "pasta.shiori.cue_render",
    "pasta.cue",
    "pasta.cue_state",
    "pasta.baseware",
    "pasta.act",
    "pasta.actor",
    "pasta.scene",
    "pasta.word",
    "pasta.global",
    "pasta.store",
    "pasta.config",
    "pasta.save",
}

local function with_shiori(fn)
    local saved, saved_shiori, saved_search = {}, SHIORI, package.loaded["@pasta_search"]
    for _, name in ipairs(SHIORI_RELOAD) do
        saved[name] = package.loaded[name]
        package.loaded[name] = nil
    end
    SHIORI = nil
    local names = {}
    package.loaded["@pasta_search"] = {
        search_scene_exact = function(_, name)
            if names[name] then return names[name], "__start__" end
            return nil
        end,
        search_scene = function() return nil end,
    }
    local ok, err = pcall(function()
        local env = {
            ENTRY = require("pasta.shiori.entry"),
            REG = require("pasta.shiori.event.register"),
            CALLBACK = require("pasta.shiori.event.callback"),
            SCENE = require("pasta.scene"),
            STORE = require("pasta.store"),
            CUE = require("pasta.cue"),
            CUE_STATE = require("pasta.cue_state"),
            SHIORI_ACT = require("pasta.shiori.act"),
            names = names,
        }
        env.STORE.reset()
        env.CALLBACK.reset()
        env.STORE.actors = { sakura = { name = "さくら", spot = 0 } }
        fn(env)
    end)
    for _, name in ipairs(SHIORI_RELOAD) do
        package.loaded[name] = saved[name]
    end
    package.loaded["@pasta_search"] = saved_search
    SHIORI = saved_shiori
    if not ok then error(err, 0) end
end

local function request(env, id, method)
    return env.ENTRY.request({
        id = id, method = method or "get", version = 30, reference = {}, security_level = "local",
    })
end

local function has(res, part)
    return res:find(part, 1, true) ~= nil
end

local function scene(env, event, global, fn)
    env.SCENE.register(global, "__start__", fn)
    env.REG[event] = function()
        return env.SCENE.co_exec_registered(global, "__start__")
    end
end

local function talk(env, act, text)
    act:talk(env.STORE.actors.sakura, text)
end

local function music(act, name)
    act:cue("曲", nil, { n = 1, name })
end

-- 前半（ZENHAN）を出して区切り、後半（KOUHAN）を待たせる続きを作る
local function start_chain(env, method)
    scene(env, "OnCbChain", "cb_chain_1", function(act)
        talk(env, act, "ZENHAN")
        act:yield()
        talk(env, act, "KOUHAN")
    end)
    env.REG.OnCbContinue = function() return env.STORE.co_scene end
    expect(has(request(env, "OnCbChain", method), "ZENHAN")):toBe(true)
    expect(type(env.STORE.co_scene)):toBe("thread")
    return env.STORE.co_scene
end

describe("cue の組み立て - 返す時に確定する", function()
    test("ト書きだけで同じ値なら 204、違う値なら出して覚える", function()
        with_shiori(function(env)
            local name = "a.ogg"
            scene(env, "OnCbMusic", "cb_music_1", function(act) music(act, name) end)
            expect(has(request(env, "OnCbMusic"), "\\![sound,loop,a.ogg]")):toBe(true)
            expect(env.CUE_STATE.get("曲@").args):toEqual({ "a.ogg" })
            expect(has(request(env, "OnCbMusic"), "204 No Content")):toBe(true)
            name = "b.ogg"
            local res = request(env, "OnCbMusic")
            expect(has(res, "\\![sound,stop,a.ogg]\\![sound,loop,b.ogg]")):toBe(true)
            expect(env.CUE_STATE.get("曲@").args):toEqual({ "b.ogg" })
        end)
    end)

    test("割り当ての行とアクターに付くト書きだけのシーンも、同じ値なら 204", function()
        with_shiori(function(env)
            env.STORE.actors["さくら"] = env.STORE.actors.sakura
            scene(env, "OnCbAlpha", "cb_alpha_1", function(act)
                act:clear_spot()
                act:set_spot("さくら", 0)
                act:cue("透明度", "さくら", { n = 1, "50" })
            end)
            expect(has(request(env, "OnCbAlpha"), "\\![set,alpha,50]")):toBe(true)
            expect(has(request(env, "OnCbAlpha"), "204 No Content")):toBe(true)
        end)
    end)

    test("割り当ての行だけのシーンは今までどおり 204 にしない", function()
        with_shiori(function(env)
            env.STORE.actors["さくら"] = env.STORE.actors.sakura
            scene(env, "OnCbSpot", "cb_spot_1", function(act)
                act:clear_spot()
                act:set_spot("さくら", 0)
            end)
            expect(has(request(env, "OnCbSpot"), "204 No Content")):toBe(false)
        end)
    end)

    test("NOTIFY では確定せず、次の GET で同じ値をもう一度出す", function()
        with_shiori(function(env)
            scene(env, "OnCbMusic", "cb_music_1", function(act) music(act, "a.ogg") end)
            request(env, "OnCbMusic", "notify")
            expect(env.CUE_STATE.get("曲@")):toBeNil()
            expect(has(request(env, "OnCbMusic"), "\\![sound,loop,a.ogg]")):toBe(true)
            expect(env.CUE_STATE.get("曲@").args):toEqual({ "a.ogg" })
        end)
    end)

    test("NOTIFY で始まり GET で続くチェイントークは GET の分だけ確定する", function()
        with_shiori(function(env)
            scene(env, "OnCbChain", "cb_chain_1", function(act)
                music(act, "n.ogg")
                talk(env, act, "ZENHAN")
                act:yield()
                act:cue("環境音", nil, { n = 1, "g.ogg" })
                talk(env, act, "KOUHAN")
            end)
            env.REG.OnCbContinue = function() return env.STORE.co_scene end
            expect(has(request(env, "OnCbChain", "notify"), "ZENHAN")):toBe(true)
            local res = request(env, "OnCbContinue")
            expect(has(res, "KOUHAN")):toBe(true)
            expect(env.CUE_STATE.get("曲@")):toBeNil()
            expect(env.CUE_STATE.get("環境音@").args):toEqual({ "g.ogg" })
        end)
    end)

    test("割り込みで差し替えた列の値を覚えない", function()
        with_shiori(function(env)
            env.names["チェイントーク中断"] = "cb_chudan_1"
            env.SCENE.register("cb_chudan_1", "__start__", function(act) talk(env, act, "CHUDAN") end)
            start_chain(env)
            scene(env, "OnCbInterrupt", "cb_int_1", function(act)
                music(act, "int.ogg")
                talk(env, act, "REACTION")
            end)
            local res = request(env, "OnCbInterrupt")
            expect(has(res, "CHUDAN")):toBe(true)
            expect(has(res, "int.ogg")):toBe(false)
            expect(env.CUE_STATE.get("曲@")):toBeNil()
        end)
    end)

    test("掃引で捨てた候補の値を覚えない", function()
        with_shiori(function(env)
            scene(env, "OnCbWaitA", "cb_wait_a", function(act)
                act:get_property("x", -1, false)
                music(act, "a.ogg")
                talk(env, act, "AAA")
            end)
            scene(env, "OnCbWaitB", "cb_wait_b", function(act)
                act:get_property("x", -1, false)
                act:cue("環境音", nil, { n = 1, "b.ogg" })
                talk(env, act, "BBB")
            end)
            request(env, "OnCbWaitA")
            request(env, "OnCbWaitB")
            local res = request(env, "OnSecondChange")
            expect(has(res, "AAA")):toBe(true)
            expect(has(res, "BBB")):toBe(false)
            expect(env.CUE_STATE.get("曲@").args):toEqual({ "a.ogg" })
            expect(env.CUE_STATE.get("環境音@")):toBeNil()
        end)
    end)

    test("声の音量だけの GET は 204 で、値を確定して保存する。同じ値なら何も変えない", function()
        with_shiori(function(env)
            local SAVE = require("pasta.save")
            scene(env, "OnCbVoice", "cb_voice_1", function(act) act:cue("音量", nil, { n = 2, "声", "50" }) end)
            expect(has(request(env, "OnCbVoice"), "204 No Content")):toBe(true)
            expect(env.CUE_STATE.get("音量@声").args):toEqual({ "声", "50" })
            expect(SAVE.pasta_volume_voice):toBe(50)
            SAVE.pasta_volume_voice = 70
            expect(has(request(env, "OnCbVoice"), "204 No Content")):toBe(true)
            expect(SAVE.pasta_volume_voice):toBe(70)
        end)
    end)

    test("声の音量だけでも NOTIFY では確定しない", function()
        with_shiori(function(env)
            local SAVE = require("pasta.save")
            scene(env, "OnCbVoice", "cb_voice_1", function(act) act:cue("音量", nil, { n = 2, "声", "50" }) end)
            request(env, "OnCbVoice", "notify")
            expect(env.CUE_STATE.get("音量@声")):toBeNil()
            expect(SAVE.pasta_volume_voice):toBeNil()
        end)
    end)

    test("掃引で何も出さなかった候補の声の音量は覚え、捨てた候補の値は覚えない", function()
        with_shiori(function(env)
            local SAVE = require("pasta.save")
            scene(env, "OnCbWaitA", "cb_wait_a", function(act)
                act:get_property("x", -1, false)
                talk(env, act, "AAA")
            end)
            scene(env, "OnCbWaitB", "cb_wait_b", function(act)
                act:get_property("x", -1, false)
                act:cue("音量", nil, { n = 2, "声", "50" })
            end)
            scene(env, "OnCbWaitC", "cb_wait_c", function(act)
                act:get_property("x", -1, false)
                music(act, "c.ogg")
                talk(env, act, "CCC")
            end)
            request(env, "OnCbWaitA")
            request(env, "OnCbWaitB")
            request(env, "OnCbWaitC")
            local res = request(env, "OnSecondChange")
            expect(has(res, "AAA")):toBe(true)
            expect(has(res, "CCC")):toBe(false)
            expect(env.CUE_STATE.get("音量@声").args):toEqual({ "声", "50" })
            expect(SAVE.pasta_volume_voice):toBe(50)
            expect(env.CUE_STATE.get("曲@")):toBeNil()
        end)
    end)

    test("声の音量だけの区切りを飛ばして台詞を返した GET でも、声の音量を覚える", function()
        with_shiori(function(env)
            local SAVE = require("pasta.save")
            scene(env, "OnCbVoice", "cb_voice_1", function(act)
                act:cue("音量", nil, { n = 2, "声", "50" })
                act:yield()
                talk(env, act, "HANASU")
            end)
            local res = request(env, "OnCbVoice")
            expect(has(res, "200 OK")):toBe(true)
            expect(has(res, "HANASU")):toBe(true)
            expect(env.CUE_STATE.get("音量@声").args):toEqual({ "声", "50" })
            expect(SAVE.pasta_volume_voice):toBe(50)
        end)
    end)

    test("ト書きだけの割り込みはチェインを残し、出した値を覚える", function()
        with_shiori(function(env)
            local ran = false
            env.names["チェイントーク中断"] = "cb_chudan_1"
            env.SCENE.register("cb_chudan_1", "__start__", function(act)
                ran = true
                talk(env, act, "CHUDAN")
            end)
            local co = start_chain(env)
            scene(env, "OnCbInterrupt", "cb_int_1", function(act) music(act, "x.ogg") end)
            local res = request(env, "OnCbInterrupt")
            expect(has(res, "\\![sound,loop,x.ogg]")):toBe(true)
            expect(env.STORE.co_scene):toBe(co)
            expect(ran):toBe(false)
            expect(env.CUE_STATE.get("曲@").args):toEqual({ "x.ogg" })
            expect(has(request(env, "OnCbContinue"), "KOUHAN")):toBe(true)
        end)
    end)
end)

describe("cue の組み立て - 印と瞬間の命令", function()
    test("クリック待ちの印はその 1 本の受け手にだけ渡り、次の 1 本へ漏れない", function()
        with_shiori(function(env)
            local seen = {}
            env.CUE.on_built(function(_, script, marks)
                seen[#seen + 1] = { script ~= nil, marks and marks.next_ms or false }
                return script
            end)
            local act = env.SHIORI_ACT.new(env.STORE.actors)
            act:cue("クリック待ち", nil, { n = 1, "3000" })
            expect(act:build()):toBeNil()
            act:cue("クリック待ち", nil, { n = 1, "500" })
            talk(env, act, "ONE")
            expect(has(act:build(), "ONE")):toBe(true)
            talk(env, act, "TWO")
            expect(has(act:build(), "TWO")):toBe(true)
            expect(act.cue_marks):toBeNil()
            expect(seen):toEqual({ { false, 3000 }, { true, 500 }, { true, false } })
        end)
    end)

    test("瞬間の命令を出さない指定なら瞬間の命令を出さず、ト書きだけなら返さない", function()
        with_shiori(function(env)
            local act = env.SHIORI_ACT.new(env.STORE.actors)
            act.cue_instant = false
            act:cue("効果音", nil, { n = 1, "se.ogg" })
            expect(act:build()):toBeNil()
            talk(env, act, "HI")
            act:cue("効果音", nil, { n = 1, "se.ogg" })
            music(act, "b.ogg")
            local out = act:build()
            expect(has(out, "HI")):toBe(true)
            expect(has(out, "se.ogg")):toBe(false)
            expect(has(out, "\\![sound,loop,b.ogg]")):toBe(true)
        end)
    end)
end)
