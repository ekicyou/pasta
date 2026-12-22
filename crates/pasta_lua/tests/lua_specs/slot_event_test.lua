-- pasta.shiori.event.slot スロットの保存・消去・情報と予約の表のテスト
--
-- STORE.scenes はスイート間で共有されるため、衝突しない接頭辞 "slt51_" を使う。
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

-- 前のスイートが pasta.global を読み直しているので、イベントの読み込みからもう一度読む
local loaded_event = package.loaded["pasta.shiori.event"]
package.loaded["pasta.shiori.event"], package.loaded["pasta.shiori.event.slot"] = nil, nil
require("pasta.shiori.event")
package.loaded["pasta.shiori.event"] = loaded_event or package.loaded["pasta.shiori.event"]
local GLOBAL = require("pasta.global")
local STORE = require("pasta.store")
local SAVE = require("pasta.save")
local SCENE = require("pasta.scene")
local PILLAR = require("pasta.pillar")
local PLAY = require("pasta.play")
local FRAME = require("pasta.play_frame")
local CUE_STATE = require("pasta.cue_state")
local SHIORI_ACT = require("pasta.shiori.act")
local CHECKPOINT = require("pasta.checkpoint")

local SAKURA = { name = "さくら", spot = 0, script_wait_period = 50 }
local UNYU = { name = "うにゅう", spot = 1, script_wait_period = 50 }
local DATE = { unix = 1765283400, year = 2026, month = 12, day = 9, hour = 21, min = 30, sec = 5 }
local REQ = { method = "get", id = "OnTest", date = DATE }
local LIKE = "スロット好感度"
local SHARED = "slt51_見た数"
local SAVED = "2026/12/09 21:30"

local discarded = {}
CHECKPOINT.on_discard(function(reason) discarded[#discarded + 1] = reason end)

local function clear_vars()
    SAVE[LIKE], SAVE[SHARED], SAVE.pasta_slots = nil, nil, nil
end

-- ctx.writes: 保存ファイルへ書いた回数、ctx.warns: 警告、ctx.fail: 真なら書けない
local function case(name, fn)
    test(name, function()
        CUE_STATE.commit_returned({ method = "notify" }, nil)
        FRAME._reset()
        PILLAR._reset()
        PLAY._register()
        CHECKPOINT._register()
        PLAY._reset()
        STORE.reset()
        STORE.actor_spots = { ["さくら"] = 0, ["うにゅう"] = 1 }
        clear_vars()
        discarded = {}
        local ctx = { writes = 0, warns = {} }
        local saved_log, saved_persistence = package.loaded["@pasta_log"], package.loaded["@pasta_persistence"]
        local function nop() end
        package.loaded["@pasta_log"] = {
            trace = nop, debug = nop, info = nop, error = nop,
            warn = function(msg) ctx.warns[#ctx.warns + 1] = tostring(msg) end,
        }
        package.loaded["@pasta_persistence"] = {
            load = function() return {} end,
            save = function(data)
                ctx.writes = ctx.writes + 1
                ctx.written = data
                if ctx.fail then return nil, "Failed to save: disk full" end
                return true
            end,
        }
        local ok, err = pcall(fn, ctx)
        package.loaded["@pasta_log"], package.loaded["@pasta_persistence"] = saved_log, saved_persistence
        FRAME._reset()
        PILLAR._reset()
        PLAY._register()
        PLAY._reset()
        STORE.reset()
        clear_vars()
        if not ok then error(err, 0) end
    end)
end

-- [save.default] を defaults にした pasta.save_default へ差し替えて body を走らせる
local function with_defaults(defaults, body)
    local saved_mod, saved_cfg = package.loaded["pasta.save_default"], package.loaded["@pasta_config"]
    package.loaded["pasta.save_default"] = nil
    package.loaded["@pasta_config"] = { save = { default = defaults } }
    require("pasta.save_default")
    package.loaded["@pasta_config"] = saved_cfg
    local ok, err = pcall(body)
    package.loaded["pasta.save_default"] = saved_mod
    SAVE.slot_mood = nil
    if not ok then error(err, 0) end
end

local DEFAULTS = { [LIKE] = 10, slot_mood = "普通", [SHARED] = 1 }

local function res(script)
    return "SHIORI/3.0 200 OK\r\nCharset: UTF-8\r\nValue: " .. script .. "\r\n\r\n"
end

local function exit(response)
    CUE_STATE.commit_returned(REQ, response)
    PILLAR.commit_returned(REQ, response)
    PLAY.commit_returned(REQ, response)
end

-- 生成コードと同じ形のシーン関数を登録する（attrs は __start__ の属性）
local function gen(global, attrs, body)
    local SCN = SCENE.create_global_table(global)
    local fn = function(act, ...)
        act:init_scene(SCN, global, nil, "__start__", { ... }, nil)
        return body(act, ...)
    end
    SCENE.register(global, "__start__", fn)
    SCENE.set_attrs(SCN, "__start__", attrs)
    return fn, SCN
end

local function mode(m) return { { key = "再生モード", value = m } } end

local function say(act, actor, text)
    act:line()
    act:talk(actor, text)
end

local function here_of(global)
    return { global = global, local_key = "__start__", scene_name = global }
end

local function start(fn, ...)
    local act = SHIORI_ACT.new({}, REQ)
    PLAY.drive(act)
    local co = SCENE.wrap(fn)
    local ok, v = coroutine.resume(co, act, ...)
    if not ok then error(v, 0) end
    return v, act, co
end

local function step(co)
    local ok, v = coroutine.resume(co)
    if not ok then error(v, 0) end
    return v
end

local function talk_act()
    return SHIORI_ACT.new({}, REQ)
end

local function notations(act)
    local out = {}
    for _, t in ipairs(act.token) do
        if t.type == "raw_script" then out[#out + 1] = t.text end
    end
    return out
end

local function keys(t)
    local list = {}
    for k in pairs(t) do list[#list + 1] = k end
    table.sort(list)
    return list
end

describe("pasta.shiori.event.slot - 読み込みと名前", function()
    case("イベントの読み込みで、4 つの関数が日本語と英字の名前で在る", function()
        expect(type(GLOBAL.slot_save)):toBe("function")
        expect(type(GLOBAL.slot_clear)):toBe("function")
        expect(type(GLOBAL.slot_info)):toBe("function")
        expect(GLOBAL["スロット保存"]):toBe(GLOBAL.slot_save)
        expect(GLOBAL["スロット消去"]):toBe(GLOBAL.slot_clear)
        expect(GLOBAL["スロット情報"]):toBe(GLOBAL.slot_info)
        expect(type(GLOBAL.save_count)):toBe("function")
        expect(GLOBAL["保存数"]):toBe(GLOBAL.save_count)
    end)

    case("（１）と（「1」）は同じスロットで、「１」は別", function()
        SAVE[LIKE] = 1
        GLOBAL.slot_save(talk_act(), 1)
        SAVE[LIKE] = 2
        GLOBAL.slot_save(talk_act(), "1")
        SAVE[LIKE] = 3
        GLOBAL.slot_save(talk_act(), "１")
        expect(keys(SAVE.pasta_slots)):toEqual({ "1", "１" })
        expect(SAVE.pasta_slots["1"].slot):toEqual({ [LIKE] = 2 })
        expect(SAVE.pasta_slots["１"].slot):toEqual({ [LIKE] = 3 })
    end)

    for _, bad in ipairs({ { nil, "値なし" }, { "", "空文字列" }, { true, "真偽値" }, { {}, "表" } }) do
        case("名前にならない値（" .. bad[2] .. "）は何もせず札を出す", function(ctx)
            local act = talk_act()
            GLOBAL.slot_save(act, bad[1])
            expect(notations(act)):toEqual({ "【名前にならない値：＞スロット保存（" .. bad[2] .. "）】" })
            expect(SAVE.pasta_slots):toBeNil()
            expect(ctx.writes):toBe(0)
            local info_act = talk_act()
            expect(GLOBAL.slot_info(info_act, bad[1])):toBeNil()
            expect(#notations(info_act)):toBe(1)
            expect(#ctx.warns):toBe(2)
        end)
    end
end)

describe("pasta.shiori.event.slot - 保存", function()
    case("演劇の途中の保存は、前の 1 本を先に返し、控えの写しと日時を置き、保存ファイルを 1 回書く", function(ctx)
        SAVE[LIKE] = 3
        local first, act, co = start(gen("slt51_保_1", mode("演劇"), function(a)
            say(a, SAKURA, "\\s[0]あ。")
            SAVE[LIKE] = 4
            say(a, UNYU, "う。")
            GLOBAL["スロット保存"](a, 1)
            say(a, SAKURA, "え。")
        end))
        exit(res(first))
        local second = step(co)
        expect(second:find("う。", 1, true) ~= nil):toBe(true)
        expect(ctx.writes):toBe(0)
        exit(res(second))
        step(co)
        expect(ctx.writes):toBe(1)
        expect(ctx.written):toBe(SAVE)
        local entry = SAVE.pasta_slots["1"]
        expect(entry.saved):toBe(SAVED)
        expect(entry.here):toEqual(here_of("slt51_保_1"))
        expect(entry.line):toBe(2)
        expect(entry.slot):toEqual({ [LIKE] = 4 })
        expect(entry.actors.spots):toEqual({ ["さくら"] = 0, ["うにゅう"] = 1 })
        -- 控えの写しで、控えそのものではない
        local cp = CHECKPOINT.latest(act)
        expect(cp.line):toBe(3)
        expect(STORE.play.checkpoint.saved):toBeNil()
    end)

    case("最後の行の ＞ で着いたシーンの頭の保存は、前のシーンの最後の表情を持つ", function(ctx)
        SAVE[LIKE] = 1
        local second = gen("slt51_着_2", mode("演劇"), function(a)
            GLOBAL.slot_save(a, "自動保存")
            say(a, SAKURA, "\\s[3]い。")
            say(a, UNYU, "う。")
        end)
        local first, _, co = start(gen("slt51_着_1", mode("演劇"), function(a)
            say(a, SAKURA, "\\s[1]あ。")
            SAVE[LIKE] = 2
            return second(a)
        end))
        STORE.co_scene = co
        expect(first:find("あ。", 1, true) ~= nil):toBe(true)
        expect(ctx.writes):toBe(0)
        exit(res(first))
        step(co)
        expect(ctx.writes):toBe(1)
        local entry = SAVE.pasta_slots["自動保存"]
        expect(entry.here):toEqual(here_of("slt51_着_2"))
        expect(entry.line):toBe(1)
        expect(entry.arrived):toBe(true)
        expect(entry.slot):toEqual({ [LIKE] = 2 })
        expect(entry.actors.looks["さくら"].surface):toBe("1")
    end)

    case("トークの時は、スロット変数と日時だけを置く", function(ctx)
        SAVE[LIKE], SAVE[SHARED] = 5, 9
        STORE.play.checkpoint = { line = 7 }
        GLOBAL.slot_save(talk_act(), 2)
        expect(ctx.writes):toBe(1)
        expect(SAVE.pasta_slots["2"]):toEqual({ slot = { [LIKE] = 5 }, saved = SAVED })
    end)

    case("前の中身を置き換える", function()
        SAVE[LIKE] = 1
        GLOBAL.slot_save(talk_act(), 1)
        SAVE.pasta_slots["1"].extra = true
        GLOBAL.slot_save(talk_act(), 1)
        expect(SAVE.pasta_slots["1"].extra):toBeNil()
    end)

    case("日付の無い要求では OS の時計で日時を置く", function()
        GLOBAL.slot_save(SHIORI_ACT.new({}, { method = "get", id = "OnTest" }), 1)
        expect(SAVE.pasta_slots["1"].saved:match("^%d%d%d%d/%d%d/%d%d %d%d:%d%d$") ~= nil):toBe(true)
    end)

    case("保存ファイルを書けない時は、札と警告を出し、メモリのスロットを残す", function(ctx)
        ctx.fail = true
        SAVE[LIKE] = 6
        local act = talk_act()
        GLOBAL.slot_save(act, 1)
        expect(notations(act)):toEqual({ "【スロットを使えない：＞スロット保存（保存ファイルを書けない）】" })
        expect(#ctx.warns):toBe(1)
        expect(ctx.warns[1]:find("disk full", 1, true) ~= nil):toBe(true)
        expect(SAVE.pasta_slots["1"].slot):toEqual({ [LIKE] = 6 })
        expect(SAVE[LIKE]):toBe(6)
    end)

    case("予約の表が表でなければ、作り直して警告する", function(ctx)
        SAVE.pasta_slots = "壊れた"
        GLOBAL.slot_save(talk_act(), 1)
        expect(type(SAVE.pasta_slots)):toBe("table")
        expect(keys(SAVE.pasta_slots)):toEqual({ "1" })
        expect(#ctx.warns):toBe(1)
    end)
end)

describe("pasta.shiori.event.slot - 消去", function()
    case("スロット変数を全部消し、控えを全部捨て、保存したスロットとほかの変数を変えない", function(ctx)
        local entry = { slot = { [LIKE] = 1 }, saved = SAVED }
        SAVE[LIKE], SAVE[SHARED], SAVE.slot_x = 3, 7, "x"
        SAVE.pasta_slots = { ["1"] = entry }
        STORE.play.checkpoint = { line = 1 }
        local act = talk_act()
        GLOBAL["スロット消去"](act)
        expect(SAVE[LIKE]):toBeNil()
        expect(SAVE.slot_x):toBeNil()
        expect(SAVE[SHARED]):toBe(7)
        expect(STORE.play.checkpoint):toBeNil()
        expect(discarded):toEqual({ "clear" })
        expect(SAVE.pasta_slots["1"]):toBe(entry)
        expect(entry):toEqual({ slot = { [LIKE] = 1 }, saved = SAVED })
        expect(ctx.writes):toBe(0)
        expect(#act.token):toBe(0)
    end)

    case("消した後、スロット変数にだけ既定値が入る", function()
        with_defaults(DEFAULTS, function()
            SAVE[LIKE], SAVE.slot_mood = 3, "怒り"
            GLOBAL["スロット消去"](talk_act())
            expect(SAVE[LIKE]):toBe(10)
            expect(SAVE.slot_mood):toBe("普通")
            expect(SAVE[SHARED]):toBeNil()
        end)
    end)

    case("スロット変数を戻す部品そのものは既定値を入れない", function()
        with_defaults(DEFAULTS, function()
            SAVE[LIKE] = 3
            require("pasta.slot_vars").restore({})
            expect(SAVE[LIKE]):toBeNil()
            expect(SAVE.slot_mood):toBeNil()
        end)
    end)
end)

describe("pasta.shiori.event.slot - 頭出しの間", function()
    case("頭出しの印の在る act では、保存も消去も何もせず失敗の表記も出さない", function(ctx)
        SAVE[LIKE] = 3
        STORE.play.checkpoint = { line = 1 }
        local act = talk_act()
        act._play_seek = { cp = { line = 2 } }
        GLOBAL.slot_save(act, 1)
        GLOBAL.slot_save(act, true)
        GLOBAL.slot_clear(act)
        expect(SAVE.pasta_slots):toBeNil()
        expect(ctx.writes):toBe(0)
        expect(SAVE[LIKE]):toBe(3)
        expect(STORE.play.checkpoint):toEqual({ line = 1 })
        expect(discarded):toEqual({})
        expect(#act.token):toBe(0)
    end)

    case("頭出しの間も情報はふつうに答える", function()
        SAVE.pasta_slots = { ["1"] = { slot = {}, saved = SAVED } }
        local act = talk_act()
        act._play_seek = { cp = { line = 2 } }
        expect(GLOBAL.slot_info(act, 1)):toEqual({ ["日時"] = SAVED, datetime = SAVED })
    end)
end)

describe("pasta.shiori.event.slot - 情報", function()
    local function entry_at(global, local_key, scene_name)
        return {
            saved = SAVED, line = 1,
            here = { global = global, local_key = local_key, scene_name = scene_name },
            slot = {}, var = {}, args = {}, actors = { spots = {}, looks = {}, cues = {} },
        }
    end

    case("新しい表を日本語と英字のキーで返し、書き換えてもスロットが変わらない", function()
        gen("slt51_情_1", { { key = "表題", value = "第一章" } }, function() end)
        local entry = entry_at("slt51_情_1", "__start__", "slt51_情_1")
        SAVE.pasta_slots = { ["1"] = entry }
        local info = GLOBAL["スロット情報"](talk_act(), 1)
        expect(info):toEqual({ ["表題"] = "第一章", title = "第一章", ["日時"] = SAVED, datetime = SAVED })
        info["表題"], info["日時"] = "書き換え", "書き換え"
        expect(entry.saved):toBe(SAVED)
        local again = GLOBAL.slot_info(talk_act(), "1")
        expect(again["表題"]):toBe("第一章")
        expect(again == info):toBe(false)
    end)

    case("表題はグローバル → ローカルの順に、宣言の 表題／title の最後の値", function()
        local _, SCN = gen("slt51_題_1", {
            { key = "表題", value = "第一章" },
            { key = "title", op = "=", value = "条件" },
        }, function() end)
        SCENE.register("slt51_題_1", "選択肢_1", function() end)
        SCENE.set_attrs(SCN, "選択肢_1", { { key = "title", value = "序" }, { key = "再生モード", value = "演劇" } })
        SCENE.register("slt51_題_1", "選択肢_2", function() end)
        SAVE.pasta_slots = {
            ["1"] = entry_at("slt51_題_1", "選択肢_1", "slt51_題_1"),
            ["2"] = entry_at("slt51_題_1", "選択肢_2", "slt51_題_1"),
        }
        expect(GLOBAL.slot_info(talk_act(), 1).title):toBe("序")
        expect(GLOBAL.slot_info(talk_act(), 2)["表題"]):toBe("第一章")
    end)

    case("表題を書いていなければグローバルシーンの名前", function()
        gen("slt51_名_1", {}, function() end)
        SAVE.pasta_slots = { ["1"] = entry_at("slt51_名_1", "__start__", "第二章") }
        expect(GLOBAL.slot_info(talk_act(), 1)["表題"]):toBe("第二章")
    end)

    case("続きの場所が無いか、シーンが登録に無ければ表題は値なし", function()
        SAVE.pasta_slots = {
            ["1"] = { slot = { [LIKE] = 1 }, saved = SAVED },
            ["2"] = entry_at("slt51_無い_1", "__start__", "無い"),
        }
        expect(GLOBAL.slot_info(talk_act(), 1)):toEqual({ ["日時"] = SAVED, datetime = SAVED })
        expect(GLOBAL.slot_info(talk_act(), 2)):toEqual({ ["日時"] = SAVED, datetime = SAVED })
    end)

    case("保存の無いスロット・形の崩れたスロット・表でない予約の表は値なし", function(ctx)
        expect(GLOBAL.slot_info(talk_act(), 1)):toBeNil()
        SAVE.pasta_slots = {
            ["1"] = { slot = {} },
            ["2"] = { slot = {}, saved = SAVED, here = { global = "x" }, line = 1 },
            ["3"] = "字",
        }
        for i = 1, 3 do expect(GLOBAL.slot_info(talk_act(), i)):toBeNil() end
        expect(#ctx.warns):toBe(0)
        SAVE.pasta_slots = 5
        expect(GLOBAL.slot_info(talk_act(), 1)):toBeNil()
        expect(#ctx.warns):toBe(1)
    end)
end)

describe("pasta.shiori.event.slot - 保存数", function()
    local function plain() return { slot = {}, saved = SAVED } end

    for _, c in ipairs({
        { "表が無い", nil, 0 },
        { "番号だけ", { ["1"] = plain(), ["2"] = plain() }, 2 },
        { "自動保存だけ", { ["自動保存"] = plain() }, 1 },
        { "番号・自動保存・名前の混在", { ["1"] = plain(), ["自動保存"] = plain(), ["しおり"] = plain() }, 3 },
    }) do
        case("数え方：" .. c[1], function(ctx)
            SAVE.pasta_slots = c[2]
            local act = talk_act()
            expect(GLOBAL["保存数"](act)):toBe(c[3])
            expect(#act.token):toBe(0)
            expect(#ctx.warns):toBe(0)
        end)
    end

    case("形の崩れたスロットは数えず、控えの無いスロットと、シーンが登録に無いスロットは数える", function()
        SAVE.pasta_slots = {
            ["1"] = { slot = {} },
            ["2"] = { slot = {}, saved = SAVED, here = here_of("slt51_無い"), line = 1 },
            ["3"] = "壊れた",
            ["4"] = plain(),
            ["5"] = {
                slot = {}, saved = SAVED, line = 1, here = here_of("slt51_無い"),
                var = {}, args = {}, actors = { spots = {}, looks = {}, cues = {} },
            },
        }
        expect(GLOBAL.save_count()):toBe(2)
    end)

    case("予約の表が表でなければ 0 で、警告が 1 回出る", function(ctx)
        SAVE.pasta_slots = "壊れた"
        local act = talk_act()
        expect(GLOBAL.save_count(act)):toBe(0)
        expect(#ctx.warns):toBe(1)
        expect(#act.token):toBe(0)
        expect(SAVE.pasta_slots):toBe("壊れた")
    end)

    for _, m in ipairs({ "トーク", "演劇", "設定" }) do
        case(m .. "のシーンでも同じ数で、スロットも走り方の状態も変えない", function(ctx)
            local entry = plain()
            SAVE.pasta_slots = { ["1"] = entry }
            local n, before, after
            local function shallow()
                local copy = {}
                for k, v in pairs(STORE.play) do copy[k] = v end
                return copy
            end
            start(gen("slt51_数_" .. m, mode(m), function(a)
                say(a, SAKURA, "あ。")
                before = shallow()
                n = GLOBAL.save_count(a)
                after = shallow()
            end))
            expect(n):toBe(1)
            expect(after):toEqual(before)
            expect(SAVE.pasta_slots):toEqual({ ["1"] = { slot = {}, saved = SAVED } })
            expect(SAVE.pasta_slots["1"]):toBe(entry)
            expect(ctx.writes):toBe(0)
        end)
    end

    case("頭出しの間もふつうに答える", function()
        SAVE.pasta_slots = { ["1"] = plain() }
        STORE.play.checkpoint = { line = 1 }
        local act = talk_act()
        act._play_seek = { cp = { line = 2 } }
        expect(GLOBAL.save_count(act)):toBe(1)
        expect(STORE.play.checkpoint):toEqual({ line = 1 })
        expect(SAVE.pasta_slots):toEqual({ ["1"] = plain() })
        expect(#act.token):toBe(0)
    end)
end)

describe("pasta.shiori.event.slot - 読込", function()
    local function entry_of(global, line, slot)
        return {
            saved = SAVED, here = here_of(global), line = line, slot = slot, var = {}, args = {},
            actors = { spots = { ["さくら"] = 0, ["うにゅう"] = 1 }, looks = {}, cues = {} },
        }
    end

    -- 3 行の演劇のシーン。頭で好感度を足す
    local function three(global)
        return gen(global, mode("演劇"), function(a)
            SAVE[LIKE] = (SAVE[LIKE] or 0) + 1
            say(a, SAKURA, "\\s[5]あ。")
            say(a, UNYU, "う。")
            say(a, SAKURA, "い。")
        end)
    end

    -- 呼んだシーンのコルーチンの中で読み込み、続く行を書く。成功なら 1 本目、失敗なら続きの字が返る
    local function load_in(slot, play_mode)
        local act = SHIORI_ACT.new({}, REQ)
        act._play_mode = play_mode
        PLAY.drive(act)
        local co = coroutine.create(function()
            GLOBAL["スロット読込"](act, slot)
            say(act, SAKURA, "続き。")
            return "終わり"
        end)
        local ok, v = coroutine.resume(co)
        if not ok then error(v, 0) end
        return v, act, co
    end

    local function unchanged(ctx, act, label)
        expect(notations(act)):toEqual({ label })
        expect(SAVE[LIKE]):toBe(3)
        expect(STORE.play.checkpoint):toEqual({ line = 9 })
        expect(discarded):toEqual({})
        expect(#ctx.warns):toBe(1)
    end

    case("イベントの読み込みで、日本語と英字の名前で在る", function()
        expect(type(GLOBAL.slot_load)):toBe("function")
        expect(GLOBAL["スロット読込"]):toBe(GLOBAL.slot_load)
    end)

    case("保存の無いスロットは、札を出して何も変えない", function(ctx)
        SAVE[LIKE] = 3
        STORE.play.checkpoint = { line = 9 }
        local v, act = load_in(1)
        expect(v):toBe("終わり")
        unchanged(ctx, act, "【スロットを使えない：＞スロット読込（保存が無い）】")
    end)

    case("形の崩れたスロットは、札を出して何も変えない", function(ctx)
        three("slt52_崩_1")
        local broken = entry_of("slt52_崩_1", 2, { [LIKE] = 7 })
        broken.actors = nil
        SAVE[LIKE] = 3
        SAVE.pasta_slots = { ["1"] = broken }
        STORE.play.checkpoint = { line = 9 }
        local v, act = load_in(1)
        expect(v):toBe("終わり")
        unchanged(ctx, act, "【スロットを使えない：＞スロット読込（形が崩れている）】")
    end)

    case("着いた印が真偽値でないスロットも形の崩れとして扱う", function(ctx)
        three("slt52_印_1")
        local broken = entry_of("slt52_印_1", 2, { [LIKE] = 7 })
        broken.arrived = "yes"
        SAVE[LIKE] = 3
        SAVE.pasta_slots = { ["1"] = broken }
        STORE.play.checkpoint = { line = 9 }
        local v, act = load_in(1)
        expect(v):toBe("終わり")
        unchanged(ctx, act, "【スロットを使えない：＞スロット読込（形が崩れている）】")
    end)

    case("名前にならない値は札を出して何もしない", function(ctx)
        local _, act = load_in(true)
        expect(notations(act)):toEqual({ "【名前にならない値：＞スロット読込（真偽値）】" })
        expect(#ctx.warns):toBe(1)
    end)

    case("続きの場所の無いスロットは、スロット変数だけを戻し、控えを全部捨てて先へ続く", function(ctx)
        SAVE[LIKE], SAVE[SHARED], SAVE.slot_x = 3, 7, "x"
        local entry = { slot = { [LIKE] = 5, slot_tbl = { 1 } }, saved = SAVED }
        SAVE.pasta_slots = { ["1"] = entry }
        STORE.play.checkpoint = { line = 9 }
        local v, act = load_in(1)
        expect(v):toBe("終わり")
        expect(#notations(act)):toBe(0)
        expect(SAVE[LIKE]):toBe(5)
        expect(SAVE.slot_x):toBeNil()
        expect(SAVE[SHARED]):toBe(7)
        expect(STORE.play.checkpoint):toBeNil()
        expect(discarded):toEqual({ "clear" })
        SAVE.slot_tbl[1] = 2
        expect(entry.slot.slot_tbl):toEqual({ 1 })
        expect(#ctx.warns):toBe(0)
    end)

    case("続きの場所の無いスロットを戻した後、無いスロット変数に既定値が入り、スロットは変わらない", function()
        with_defaults(DEFAULTS, function()
            SAVE[LIKE] = 3
            local entry = { slot = { slot_mood = "怒り" }, saved = SAVED }
            SAVE.pasta_slots = { ["1"] = entry }
            load_in(1)
            expect(SAVE[LIKE]):toBe(10)
            expect(SAVE.slot_mood):toBe("怒り")
            expect(SAVE[SHARED]):toBeNil()
            expect(entry.slot):toEqual({ slot_mood = "怒り" })
        end)
    end)

    case("続きの場所の在るスロットは、戻しに渡す写しに既定値を足し、保存したスロットは変えない", function(ctx)
        with_defaults(DEFAULTS, function()
            three("slt52_既_1")
            local entry = entry_of("slt52_既_1", 2, { slot_mood = "怒り" })
            SAVE.pasta_slots = { ["1"] = entry }
            local passed
            local restore = CHECKPOINT.restore
            CHECKPOINT.restore = function(act, cp)
                passed = cp
                return restore(act, cp)
            end
            local ok, err = pcall(load_in, 1)
            CHECKPOINT.restore = restore
            if not ok then error(err, 0) end
            expect(passed.slot):toEqual({ [LIKE] = 10, slot_mood = "怒り" })
            expect(passed.slot == entry.slot):toBe(false)
            expect(SAVE.pasta_slots["1"]):toBe(entry)
            expect(entry.slot):toEqual({ slot_mood = "怒り" })
            expect(SAVE[LIKE]):toBe(10)
            expect(SAVE.slot_mood):toBe("怒り")
            expect(SAVE[SHARED]):toBeNil()
            expect(#ctx.warns):toBe(0)
        end)
    end)

    case("シーンが無いスロットは「シーンが見つからない」で変数を変えずに先へ続く", function(ctx)
        SAVE[LIKE] = 3
        SAVE.pasta_slots = { ["1"] = entry_of("slt52_無い_1", 2, { [LIKE] = 7 }) }
        STORE.play.checkpoint = { line = 9 }
        local v, act = load_in("1")
        expect(v):toBe("終わり")
        unchanged(ctx, act, "【シーンが見つからない：＞スロット読込】")
    end)

    case("その行に着かないスロットは「その行に着かない」", function(ctx)
        three("slt52_超_1")
        SAVE[LIKE] = 3
        SAVE.pasta_slots = { ["1"] = entry_of("slt52_超_1", 4, { [LIKE] = 7 }) }
        STORE.play.checkpoint = { line = 9 }
        local v, act = load_in(1)
        expect(v):toBe("終わり")
        unchanged(ctx, act, "【スロットを使えない：＞スロット読込（その行に着かない）】")
    end)

    case("頭出しの中のエラーは「途中でエラー」で、警告にエラーの文言", function(ctx)
        gen("slt52_誤_1", mode("演劇"), function(a)
            say(a, SAKURA, "あ。")
            error("壊れた")
        end)
        SAVE[LIKE] = 3
        SAVE.pasta_slots = { ["1"] = entry_of("slt52_誤_1", 3, { [LIKE] = 7 }) }
        STORE.play.checkpoint = { line = 9 }
        local _, act = load_in(1)
        unchanged(ctx, act, "【スロットを使えない：＞スロット読込（途中でエラー）】")
        expect(ctx.warns[1]:find("壊れた", 1, true) ~= nil):toBe(true)
    end)

    case("シーンのコルーチンの外からは「使い方の誤り」", function(ctx)
        three("slt52_外_1")
        SAVE[LIKE] = 3
        SAVE.pasta_slots = { ["1"] = entry_of("slt52_外_1", 2, { [LIKE] = 7 }) }
        STORE.play.checkpoint = { line = 9 }
        local act = talk_act()
        PLAY.drive(act)
        GLOBAL.slot_load(act, 1)
        unchanged(ctx, act, "【使い方の誤り：＞スロット読込（シーンの中から呼ぶ）】")
    end)

    for _, m in ipairs({ { nil, "トーク" }, { "演劇", "演劇" }, { "設定", "設定" } }) do
        case(m[2] .. "の走り方から読み込むと、スロットの写しへ戻り、呼んだシーンの残りを走らせない", function(ctx)
            three("slt52_戻_" .. m[2])
            SAVE[LIKE] = 3
            local entry = entry_of("slt52_戻_" .. m[2], 2, { [LIKE] = 7 })
            SAVE.pasta_slots = { ["1"] = entry }
            local first, act, caller = load_in(1, m[1])
            expect(type(first)):toBe("string")
            expect(first:match("\\!%[raise,OnPlayNext,%d+%]\\e$") ~= nil):toBe(true)
            expect(first:find("続き。", 1, true)):toBeNil()
            expect(coroutine.status(caller)):toBe("suspended")
            expect(SAVE[LIKE]):toBe(7)
            expect(#notations(act)):toBe(0)
            exit(res(first))
            -- 控えはスロットの写しで、スロットそのものではない
            expect(STORE.play.checkpoint == entry):toBe(false)
            expect(STORE.play.checkpoint.here):toEqual(entry.here)
            expect(entry.actors.spots):toEqual({ ["さくら"] = 0, ["うにゅう"] = 1 })
            expect(#ctx.warns):toBe(0)
        end)
    end

    case("ローカルシーンの行へ読み込むと、その行を待っている間は今のシーンのローカルをイベントで選ばない", function()
        local global = "slt52_答_1"
        local _, SCN = gen(global, mode("演劇"), function(a) say(a, SAKURA, "どこかを押して。") end)
        SCENE.register(global, "OnMouseClick_1", function(a, ...)
            a:init_scene(SCN, global, "OnMouseClick", "OnMouseClick_1", { ... }, nil)
            say(a, SAKURA, "答えの一行目。")
            say(a, SAKURA, "答えの二行目。")
        end)
        SCENE.set_attrs(SCN, "OnMouseClick_1", {})
        local entry = entry_of(global, 1, {})
        entry.here.local_key, entry.here.local_scene_name = "OnMouseClick_1", "OnMouseClick"
        SAVE.pasta_slots = { ["1"] = entry }
        local first, act = load_in(1, "演劇")
        exit(res(first))
        local shown = step(act._stage_resume.co)
        expect(shown:find("答えの一行目。", 1, true) ~= nil):toBe(true)
        exit(res(shown))
        expect(STORE.play.here.local_key):toBe("OnMouseClick_1")

        local saved_search = package.loaded["@pasta_search"]
        package.loaded["@pasta_search"] = {
            search_scene = function(_, name, gsn)
                if gsn == global and name == "OnMouseClick" then return global, "OnMouseClick_1" end
            end,
        }
        local ok, co = pcall(PLAY.event_scene, talk_act(), "OnMouseClick", "event")
        package.loaded["@pasta_search"] = saved_search
        if not ok then error(co, 0) end
        expect(co):toBeNil()
    end)

    case("頭出しの印の在る act では、読込は何もせず失敗の表記も出さない", function(ctx)
        SAVE[LIKE] = 3
        STORE.play.checkpoint = { line = 9 }
        local act = talk_act()
        act._play_seek = { cp = { line = 2 } }
        GLOBAL.slot_load(act, 1)
        GLOBAL.slot_load(act, true)
        expect(#act.token):toBe(0)
        expect(SAVE[LIKE]):toBe(3)
        expect(STORE.play.checkpoint):toEqual({ line = 9 })
        expect(discarded):toEqual({})
        expect(#ctx.warns):toBe(0)
    end)
end)

describe("pasta.shiori.event.slot - 取っておいた演劇", function()
    local function held_stage(act) return tostring(GLOBAL["中断中の演劇"](act)) end

    -- 演劇の 1 本を待つ間に開いた 3 行の設定で、lines 行を書いた後に op を呼ぶ。
    -- 呼ぶ前・呼んだ直後・最後の行の後の答えと、呼んだ後に確定した時ごとの STORE.play.held を返す
    local function open_setting(name, lines, op)
        local shown, _, stage_co = start(gen(name .. "_演劇", mode("演劇"), function(a)
            say(a, SAKURA, "あ。")
            say(a, SAKURA, "い。")
        end))
        STORE.co_scene = stage_co
        exit(res(shown))
        expect(STORE.play.wait ~= nil):toBe(true)
        local seen, called = {}, false
        local first, act, co = start(gen(name .. "_設定", mode("設定"), function(a)
            for i = 1, 3 do
                if i == lines + 1 then
                    seen[1] = held_stage(a)
                    op(a)
                    called = true
                    seen[2] = held_stage(a)
                end
                say(a, SAKURA, "設定。")
            end
            seen[3] = held_stage(a)
        end))
        local confirmed = {}
        local v = first
        while v do
            exit(res(v))
            expect(STORE.play.mode):toBe("設定")
            if called then confirmed[#confirmed + 1] = STORE.play.held and "在る" or "無い" end
            v = coroutine.status(co) == "suspended" and step(co) or nil
        end
        return table.concat(seen, "/"), table.concat(confirmed, "/"), act
    end

    local POSITIONS = {
        { 0, "最初のアクション行の前", 3 },
        { 1, "最初のアクション行の後", 3 },
        { 2, "最初の 1 本が確定した後", 2 },
    }

    for i, c in ipairs({
        { "スロット消去", function(a) GLOBAL["スロット消去"](a) end },
        { "控えの無いスロットの読込", function(a) GLOBAL["スロット読込"](a, 1) end },
    }) do
        for _, p in ipairs(POSITIONS) do
            case(c[1] .. "を" .. p[2] .. "に呼ぶと、演劇も捨て、次の 1 本が確定しても戻らない", function(ctx)
                SAVE.pasta_slots = { ["1"] = { slot = {}, saved = SAVED } }
                local seen, confirmed = open_setting("slt53_捨_" .. i .. p[1], p[1], c[2])
                expect(seen):toBe("1/nil/nil")
                expect(confirmed):toBe(table.concat({ "無い", "無い", "無い" }, "/", 1, p[3]))
                expect(#ctx.warns):toBe(0)
            end)
        end
    end

    case("捨てた後の演劇再開は、何も出さずにトークの走り方へ戻る", function()
        local shown, _, stage_co = start(gen("slt53_戻_演劇", mode("演劇"), function(a)
            say(a, SAKURA, "あ。")
            say(a, SAKURA, "い。")
        end))
        STORE.co_scene = stage_co
        exit(res(shown))
        local v, act = start(gen("slt53_戻_設定", mode("設定"), function(a)
            GLOBAL["スロット消去"](a)
            GLOBAL["演劇再開"](a)
        end))
        expect(v):toBe(nil)
        expect(act._play_mode):toBe("トーク")
        exit("SHIORI/3.0 204 No Content\r\n\r\n")
        expect(STORE.play.mode):toBe("トーク")
    end)

    for _, p in ipairs(POSITIONS) do
        case("保存の無いスロットの読込を" .. p[2] .. "に呼んでも、演劇は残る", function(ctx)
            local seen, confirmed = open_setting("slt53_残_" .. p[1], p[1], function(a)
                GLOBAL["スロット読込"](a, 1)
            end)
            expect(seen):toBe("1/1/1")
            expect(confirmed):toBe(table.concat({ "在る", "在る", "在る" }, "/", 1, p[3]))
            expect(#ctx.warns):toBe(1)
        end)
    end
end)
