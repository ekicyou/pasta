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

    test("最上位の spot・clear_spot・raw_script でも cue だけでない", function()
        for _, fill in ipairs({
            function(act) act:set_spot("sakura", 0) end,
            function(act) act:clear_spot() end,
            function(act) act:raw_script("\\![raise,x]") end,
        }) do
            local act = new_act()
            fill(act)
            act:cue("cbmark")
            local ctx = CUE_RENDER.new()
            BUILDER.build(act:build(), { cue = ctx }, spots())
            expect(ctx.cue_only):toBe(false)
        end
    end)
end)
