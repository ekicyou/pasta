-- 決まった種の乱数で作った入力で、凍らせた旧版と内部用の組み立て（Rust）・今のまとめ・cue の描画を比べるテスト
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

local LC = require("legacy_compare")
local CUE = require("pasta.cue")
local CUE_RENDER = require("pasta.shiori.cue_render")
local APPEARANCE = require("pasta.shiori.appearance")
local FAILURE = require("pasta.failure")

local SEED = 20261218
local COUNT = 2000

-- 0 以上 2^31 - 1 未満の整数を返す Park–Miller（積が 2^53 を超えないので x86 と x64 で同じ並び）
local function rng(seed)
    local s = seed % 2147483647
    return function(n)
        s = (s * 16807) % 2147483647
        return s % n + 1
    end
end

local function pick(r, list) return list[r(#list)] end
local function chance(r, percent) return r(100) <= percent end

local UNREGISTERED = { name = "だれ" }
FAILURE.mark_unregistered_actor(UNREGISTERED)

local ACTORS = {
    { a = { name = "さくら", surface = 0, font = "\\f[color,255,0,128]",
        dressup = { ["帽子"] = { ["リボン"] = 1 }, ["服"] = { ["シャツ"] = 1 } } },
        cats = { "actor:font", "actor:dressup" } },
    { a = { name = "うにゅう", surface = 10, budoux = { 20, 24 }, budoux_newlines = 1.5, budoux_jump = { 8 } },
        cats = { "actor:budoux" } },
    { a = { name = "まゆら", script_wait_normal = 80, script_wait_period = 900, script_wait_comma = 400,
        script_wait_period_eol = 1200 }, cats = { "actor:script_wait" } },
    { a = { name = "なし" }, cats = { "actor:plain" } },
}

local PARTS = {
    { "こんにちは。" }, { "あ、そう！" }, { "ねえ…" }, { "abc" },
    { "\\s[3]", "part:s" }, { "\\s[-1]", "part:s" },
    { "\\c", "part:c" }, { "\\x", "part:x" }, { "\\c[1]", "part:c" },
    { "\\n", "part:n" }, { "\\n[150]", "part:n" },
    { "\\_l[0,0]", "part:_l" }, { "\\_l[10,@20]", "part:_l" },
    { "\\\\", "part:escape" }, { "\\%", "part:escape" }, { "\\]", "part:escape" },
    { "\\", "part:lone" },
    { "\\_?a\\n\\_?", "part:enclosure" }, { "\\_?\\_?", "part:enclosure" },
    { "\\![bind,帽子,麦わら,1]", "part:bind" }, { "\\![bind,服,シャツ,0]", "part:bind" },
    { "\\![bind,服,上着]", "part:bind" },
    { "\\_w[300]", "part:tag" }, { "\\![parallel,1]", "part:tag" }, { "\\u", "part:tag" },
    { "\\h", "part:tag" }, { "\\p[1]", "part:tag" }, { "\\_u[0x3042]", "part:tag" }, { "\\&[amp]", "part:tag" },
    { "\\f[bold,true]", "part:tag" }, { "\\![raise,OnX,a]", "part:tag" },
}
-- 台詞の変換は UTF-8 でないバイトをエラーにするので、バイトは主に raw_script に入れる
local BYTES = { "a\255\254b", "\\![raise,\255]", "\\_?\255\\_?" }

local KNOWN_ARGS = {
    ["曲"] = { {}, { "bgm.mp3" }, { "song.ogg" } },
    ["環境音"] = { {}, { "rain.wav" }, { "rain.wav", "wind.wav" }, { "wind.wav", "rain.wav" } },
    ["効果音"] = { { "se.wav" } },
    ["音量"] = { { "曲", "50" }, { "効果音", "100" }, { "声", "30" } },
    ["待つ"] = { { "300" }, { "-5" }, { "abc" }, { "2.7" } },
    ["位置"] = { { "100", "200" }, {} },
    ["大きさ"] = { { "150" }, {} },
    ["透明度"] = { { "50" }, {} },
    ["重ね順"] = { { "2" }, {}, { "1" } },
    ["舞台"] = { { "開く" }, {} },
    ["転換"] = { { "フェード" } },
}
local KNOWN_NAMES = {}
for name in pairs(KNOWN_ARGS) do KNOWN_NAMES[#KNOWN_NAMES + 1] = name end
table.sort(KNOWN_NAMES)
local NEEDS_SPOT = { ["位置"] = true, ["大きさ"] = true, ["透明度"] = true, ["重ね順"] = true }
local ALIASES = {
    { name = "合図", head = { "play", "jingle" }, remain = false },
    { name = "背景", head = { "set", "bg" }, remain = true },
    { name = "並走", head = { "parallel", "x" }, remain = false },
}

local function add(cats, c) cats[c] = true end

local function gen_text(r, cats, nparts)
    local pieces, bounds, len = {}, {}, 0
    for i = 1, nparts do
        local p = pick(r, PARTS)
        if p[2] then add(cats, p[2]) end
        pieces[i] = p[1]
        len = len + #p[1]
        bounds[i] = len + 1
    end
    local seams
    if nparts > 1 and chance(r, 40) then
        seams = {}
        for i = 1, nparts do
            if chance(r, 50) then seams[#seams + 1] = bounds[i] end
        end
        if #seams > 0 then add(cats, "seam") else seams = nil end
    end
    return table.concat(pieces), seams
end

local function gen_cue(r, cats, actor_names)
    local t = r(10)
    local def, args, known
    if t <= 7 then
        known = pick(r, KNOWN_NAMES)
        def = CUE.def(known)
        args = pick(r, KNOWN_ARGS[known])
        add(cats, "cue:" .. known)
    elseif t <= 9 then
        local a = pick(r, ALIASES)
        def = { name = a.name, head = a.head, remain = a.remain }
        args = { "x" }
        add(cats, "cue:alias")
    else
        def = CUE.def("演出")
        args = { "a,b", "c]d" }
        add(cats, "cue:generic")
    end
    local token = { type = "cue", def = def, args = args }
    if def.target_rule == "actor" then
        token.target = pick(r, actor_names)
    end
    if chance(r, 15) then token.force = true; add(cats, "cue:force") end
    if chance(r, 15) then token.quiet = true; add(cats, "cue:quiet") end
    return token, known
end

local MAKERS = {
    { 9, function(r, cats, actor_of)
        local text, seams = gen_text(r, cats, r(4))
        local actor
        if not chance(r, 5) then actor = actor_of() end
        if chance(r, 2) then text = text .. pick(r, BYTES) end
        return { type = "talk", actor = actor, text = text, seams = seams }
    end },
    { 2, function(r, cats, actor_of)
        local text, seams = gen_text(r, cats, r(3))
        return { type = "sakura_script", actor = actor_of(), text = text, seams = seams }
    end },
    { 1, function(r) return { type = "surface", id = pick(r, { 5, 11, "笑顔" }) } end },
    { 1, function(r) return { type = "wait", ms = pick(r, { 100, 250, 1.5 }) } end },
    { 1, function(r) return { type = "newline", n = r(2) } end },
    { 1, function() return { type = "clear" } end },
    { 1, function(r, cats)
        if chance(r, 30) then return { type = "raw_script", actor = UNREGISTERED, text = "" } end
        local text = gen_text(r, cats, r(2))
        if chance(r, 50) then text = text .. pick(r, BYTES); add(cats, "part:bytes") end
        return { type = "raw_script", text = text }
    end },
    { 2, function(r)
        return { type = "choice", display = pick(r, { "はい", "い,い]え\\" }),
            target = pick(r, { "シーンA", "OnFoo", "script:x" }), scope = pick(r, { "グローバル", false }) or nil }
    end },
    { 1, function(r) return { type = "choice_timeout", ms = pick(r, { 3000, 2.7, -1.5, 0 / 0, "abc", 1 / 0 }) } end },
    { 3, function(r, cats, _, actor_names) return (gen_cue(r, cats, actor_names)) end },
    { 2, function(r) return { type = "spot", actor = pick(r, ACTORS).a, spot = r(3) - 1 } end },
    { 1, function() return { type = "clear_spot" } end },
    { 1, function(_, cats) add(cats, "type:unknown"); return { type = "mystery" } end },
}
local MAKER_WEIGHT = 0
for _, m in ipairs(MAKERS) do MAKER_WEIGHT = MAKER_WEIGHT + m[1] end

local function make_token(r, cats, actor_of, actor_names)
    local k = r(MAKER_WEIGHT)
    for _, m in ipairs(MAKERS) do
        if k <= m[1] then return m[2](r, cats, actor_of, actor_names) end
        k = k - m[1]
    end
end

local function gen_flat(r, cats, actor_names)
    local tokens = {}
    local function actor_of()
        local e = pick(r, ACTORS)
        for _, c in ipairs(e.cats) do add(cats, c) end
        return e.a
    end
    for i = 1, r(12) do
        local tok = make_token(r, cats, actor_of, actor_names)
        if tok.type ~= "mystery" then add(cats, "type:" .. tok.type) end
        tokens[i] = tok
    end
    return tokens
end

local function gen_config(r, cats)
    local config = {}
    if chance(r, 30) then
        config.spot_newlines = pick(r, { 1.0, 2.0, 0.5 })
        config.choice_newlines = pick(r, { 1.0, 1.25, 0 })
        config.after_choice_newlines = pick(r, { 1.0, 1.5, 0 })
        add(cats, "config:newlines")
    end
    if chance(r, 30) then config.no_wait = true; add(cats, "config:no_wait") end
    if chance(r, 35) then config.line_newlines = pick(r, { 0, 0.5, 1.0, 1.25 }); add(cats, "config:line_newlines") end
    if chance(r, 50) then
        local instant = chance(r, 50)
        config.cue = CUE_RENDER.new({ instant = instant })
        if chance(r, 30) then
            config.cue.pending["曲@"] = { head = { "曲" }, args = { "bgm.mp3" } }
            config.cue.pending["音量@曲"] = { head = { "音量" }, args = { "曲", "40" } }
        end
        add(cats, instant and "config:cue_ctx" or "config:not_instant")
    else
        add(cats, "config:no_cue_ctx")
    end
    if chance(r, 50) then config.columns_out = {} end
    return config
end

local function gen_spots(r)
    if chance(r, 10) then return nil end
    local spots = {}
    for _, e in ipairs(ACTORS) do
        if chance(r, 70) then spots[e.a.name] = r(3) - 1 end
    end
    return spots
end

local function gen_appearance(r, cats)
    if chance(r, 30) then add(cats, "appearance:nil"); return nil end
    local state = APPEARANCE.new()
    if chance(r, 50) then
        APPEARANCE.observe(state, ACTORS[1].a, 0, "\\s[3]\\![bind,帽子,麦わら,1]")
        APPEARANCE.observe(state, ACTORS[2].a, 1, "\\s[11]")
    end
    add(cats, "appearance:given")
    return state
end

local CASES = LC.load_fixture("shell_cases.lua")

local CATEGORIES = {
    "type:talk", "type:sakura_script", "type:surface", "type:wait", "type:newline", "type:clear",
    "type:raw_script", "type:choice", "type:choice_timeout", "type:cue", "type:spot", "type:clear_spot",
    "type:unknown",
    "part:tag", "part:c", "part:x", "part:n", "part:_l", "part:escape", "part:lone", "part:enclosure",
    "part:bind", "part:s", "part:bytes", "seam",
    "actor:font", "actor:dressup", "actor:budoux", "actor:script_wait", "actor:plain",
    "config:newlines", "config:no_wait", "config:line_newlines", "config:cue_ctx", "config:not_instant",
    "config:no_cue_ctx",
    "cue:alias", "cue:generic", "cue:force", "cue:quiet", "cue:spot", "cue:no_spot",
    "appearance:given", "appearance:nil", "speed_probe", "run:warned", "run:error", "run:output",
}
for _, name in ipairs(KNOWN_NAMES) do CATEGORIES[#CATEGORIES + 1] = "cue:" .. name end

local function compare_input(r, cats, flat, config, spots, appearance)
    local d, grouped = LC.compare_group(flat)
    if d then return "group " .. d end
    local outcome
    d, outcome = LC.compare_build(grouped, config, spots, appearance)
    for name, hit in pairs(outcome) do
        if hit then add(cats, "run:" .. name) end
    end
    d = d or LC.compare_speaks(grouped)
        or LC.compare_last_choice_timeout(grouped)
    if d then return "build " .. d end
    for _, tok in ipairs(flat) do
        if tok.type == "cue" then
            local cue_spots = LC.deep_copy(spots) or {}
            if NEEDS_SPOT[tok.def.known] then
                add(cats, cue_spots[tok.target] ~= nil and "cue:spot" or "cue:no_spot")
            end
            d = LC.compare_cue_render(CUE_RENDER.new({ instant = chance(r, 80) }), tok, cue_spots,
                pick(r, { 0, 1, false }) or nil)
            if d then return "cue_render " .. d end
        end
    end
    return nil
end

describe("旧版と内部用の組み立て - 作った入力で比べる", function()
    local passed, diffs = {}, {}
    local r = rng(SEED)
    local names = {}
    for _, e in ipairs(ACTORS) do names[#names + 1] = e.a.name end

    for i = 1, COUNT do
        local cats = {}
        local flat = gen_flat(r, cats, names)
        local config = gen_config(r, cats)
        local spots = gen_spots(r)
        local appearance = gen_appearance(r, cats)
        local d = compare_input(r, cats, flat, config, spots, appearance)
        if d then
            diffs[#diffs + 1] = string.format("#%d %s", i, d)
        else
            for c in pairs(cats) do passed[c] = (passed[c] or 0) + 1 end
        end
    end

    -- 計測（sakura_build_speed_test.rs）と同じ入力
    local groups, config, spots, appearance = CASES[1].input()
    local d = LC.compare_build(groups, config, spots, appearance)
        or LC.compare_speaks(groups) or LC.compare_last_choice_timeout(groups)
    if d then diffs[#diffs + 1] = "speed_probe " .. d else passed["speed_probe"] = 1 end

    test("違いが無い", function()
        expect(table.concat(diffs, "\n", 1, math.min(#diffs, 5))):toBe("")
    end)

    for _, c in ipairs(CATEGORIES) do
        test("種別 " .. c .. " が 1 回以上通る", function()
            expect((passed[c] or 0) >= 1):toBe(true)
        end)
    end
end)

describe("旧版と今の cue の描画 - 作者の形・エラー・スポットの表が無いとき", function()
    local function with_format(name, fn, body)
        local saved = CUE._formats[name]
        CUE._formats[name] = fn
        local ok, err = pcall(body)
        CUE._formats[name] = saved
        if not ok then error(err, 0) end
    end
    local function token(name, target, args)
        return { type = "cue", def = CUE.def(name), target = target, args = args }
    end

    test("作者の形が既定の形を包んでも同じ", function()
        with_format("曲", function(c) return "<" .. c.default() .. ">" .. tostring(c.prev and c.prev.args[1]) end,
            function()
                local ctx = CUE_RENDER.new()
                expect(LC.compare_cue_render(ctx, token("曲", nil, { "a.mp3" }), nil, nil)):toBeNil()
                expect(LC.compare_cue_render(ctx, token("曲", nil, { "b.mp3" }), nil, nil)):toBeNil()
                expect(LC.compare_cue_render(ctx, token("透明度", "さくら", { "50" }), { ["さくら"] = 1 }, 0))
                    :toBeNil()
            end)
    end)

    test("作者の形が nil・false を返しても同じ", function()
        for _, v in ipairs({ false, "nil" }) do
            with_format("効果音", function() if v ~= "nil" then return v end end, function()
                expect(LC.compare_cue_render(CUE_RENDER.new(), token("効果音", nil, { "se.wav" }), nil, nil))
                    :toBeNil()
            end)
        end
    end)

    -- 旧版は数をそのまま返し、組み立ての .. で文字列にしていた。今の版は描画の中で同じ規則で文字列にする
    test("作者の形が返した数は、旧版を .. でつないだ文字列と同じ", function()
        for _, v in ipairs({ 12, 1.5, -0.0, 1e300 }) do
            with_format("効果音", function() return v end, function()
                local cur = CUE_RENDER.render(CUE_RENDER.new(), token("効果音", nil, { "se.wav" }))
                local old = LC.legacy.cue_render.render(CUE_RENDER.new(), token("効果音", nil, { "se.wav" }))
                expect(cur):toBe("" .. old)
            end)
        end
    end)

    test("作者の形が投げた表は、同じ値のまま殻から出る", function()
        local ERR = { code = 1 }
        with_format("効果音", function() error(ERR) end, function()
            local ok, e = pcall(CUE_RENDER.render, CUE_RENDER.new(), token("効果音", nil, { "se.wav" }))
            expect(ok):toBe(false)
            expect(rawequal(e, ERR)):toBe(true)
            ok, e = pcall(LC.legacy.cue_render.render, CUE_RENDER.new(), token("効果音", nil, { "se.wav" }))
            expect(ok):toBe(false)
            expect(rawequal(e, ERR)):toBe(true)
        end)
    end)

    test("スポットの表が nil でも同じ", function()
        expect(LC.compare_cue_render(CUE_RENDER.new(), token("位置", "さくら", { "1", "2" }), nil, 0)):toBeNil()
        expect(LC.compare_cue_render(CUE_RENDER.new(), token("重ね順", "さくら", { "1" }), nil, nil)):toBeNil()
    end)
end)

describe("凍らせた旧版の組み立てを今の殻の上で読む", function()
    local OLD = LC.load_fixture("sakura_builder.lua")
    local BUILDER = require("pasta.shiori.sakura_builder")

    for _, case in ipairs(CASES) do
        test(case.name .. " で取り置いた出力と同じ", function()
            expect(OLD.build(case.input())):toBe(case.expected)
            expect(BUILDER.build(case.input())):toBe(case.expected)
        end)
    end
end)
