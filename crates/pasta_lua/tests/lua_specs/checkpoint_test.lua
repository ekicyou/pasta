-- pasta.checkpoint 控えの取り方・着いた時の取り直しと取り消し・いちばん新しい控え・捨てる口のテスト
--
-- STORE.scenes はスイート間で共有されるため、衝突しない接頭辞 "cpt41_" を使う。
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

local STORE = require("pasta.store")
local SAVE = require("pasta.save")
local SCENE = require("pasta.scene")
local PILLAR = require("pasta.pillar")
local PLAY = require("pasta.play")
local FRAME = require("pasta.play_frame")
local CUE_STATE = require("pasta.cue_state")
local SHIORI_ACT = require("pasta.shiori.act")
local CHECKPOINT = require("pasta.checkpoint")
local FAILURE = require("pasta.failure")
local CALLBACK = require("pasta.shiori.event.callback")

local SAKURA = { name = "さくら", spot = 0, script_wait_period = 50 }
local UNYU = { name = "うにゅう", spot = 1, script_wait_period = 50 }
local REQ = { method = "get", id = "OnTest" }
local LIKE = "スロット好感度"
local SHARED = "cpt43_見た数"

local discarded = {}
CHECKPOINT.on_discard(function(reason) discarded[#discarded + 1] = reason end)

local function case(name, fn)
    test(name, function()
        -- 前のテストが返さなかった 1 本の残る命令を確定させない
        CUE_STATE.commit_returned({ method = "notify" }, nil)
        FRAME._reset()
        PILLAR._reset()
        PLAY._register()
        CHECKPOINT._register()
        PLAY._reset()
        STORE.reset()
        STORE.actor_spots = { ["さくら"] = 0, ["うにゅう"] = 1 }
        SAVE[LIKE], SAVE[SHARED] = nil, nil
        discarded = {}
        local ok, err = pcall(fn)
        FRAME._reset()
        PILLAR._reset()
        PLAY._register()
        PLAY._reset()
        STORE.reset()
        SAVE[LIKE], SAVE[SHARED] = nil, nil
        if not ok then error(err, 0) end
    end)
end

local function res(script)
    return "SHIORI/3.0 200 OK\r\nCharset: UTF-8\r\nValue: " .. script .. "\r\n\r\n"
end

local function exit(response)
    CUE_STATE.commit_returned(REQ, response)
    PILLAR.commit_returned(REQ, response)
    PLAY.commit_returned(REQ, response)
end

-- 生成コードと同じ形のシーン関数を登録する（mode は ＆再生モード の値。nil は書かない）
local function gen(global, mode, body)
    local SCN = SCENE.create_global_table(global)
    local fn = function(act, ...)
        act:init_scene(SCN, global, nil, "__start__", { ... }, nil)
        return body(act, ...)
    end
    SCENE.register(global, "__start__", fn)
    SCENE.set_attrs(SCN, "__start__", mode and { { key = "再生モード", value = mode } } or {})
    return fn
end

local function say(act, actor, text)
    act:line()
    act:talk(actor, text)
end

local function here_of(global)
    return { global = global, local_key = "__start__", scene_name = global }
end

-- シーンのコルーチンを 1 本目まで走らせる
local function start(fn, ...)
    local act = SHIORI_ACT.new({})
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

-- 要件の導入の例の第一章（＞スロット保存（「自動保存」）の所で latest を読む）
local function chapter_one(global, seen)
    return gen(global, "演劇", function(act)
        seen.head = CHECKPOINT.latest(act)
        say(act, SAKURA, "\\s[0]おはよう。")
        SAVE[LIKE] = SAVE[LIKE] + 1
        say(act, UNYU, "せやな。")
        say(act, SAKURA, "\\s[5]また明日。")
    end)
end

describe("pasta.checkpoint - 演劇の 1 本ごとの控え", function()
    case("要件の導入の例: 1〜3 本目の控えの中身", function()
        SAVE[LIKE] = 3
        local seen = {}
        local first, act, co = start(chapter_one("cpt41_第一章", seen))
        local cp1 = act._checkpoint
        exit(res(first))
        expect(STORE.play.checkpoint):toBe(cp1)

        local second = step(co)
        local cp2 = act._checkpoint
        exit(res(second))
        expect(STORE.play.checkpoint):toBe(cp2)

        local third = step(co)
        local cp3 = act._checkpoint
        exit(res(third))
        expect(STORE.play.checkpoint):toBe(cp3)

        local here = here_of("cpt41_第一章")
        expect(seen.head):toBe(cp1)
        expect(cp1.here):toEqual(here)
        expect(cp1.line):toBe(1)
        expect(cp1.arrived):toBe(true)
        expect(cp1.slot):toEqual({ [LIKE] = 3 })
        expect(cp1.args):toEqual({})
        expect(cp1.actors.spots):toEqual({ ["さくら"] = 0, ["うにゅう"] = 1 })

        expect(cp2.here):toEqual(here)
        expect(cp2.line):toBe(2)
        expect(cp2.arrived):toBeNil()
        expect(cp2.slot):toEqual({ [LIKE] = 4 })

        expect(cp3.line):toBe(3)
        expect(cp3.slot):toEqual({ [LIKE] = 4 })
        -- 笑顔の前のアクター状態
        expect(cp3.actors.looks["さくら"].surface):toBe("0")
        expect(STORE.appearance.actors["さくら"].surface):toBe("5")
    end)

    case("控えは写しで、後の書き換えに動かない", function()
        SAVE[LIKE] = 3
        local first, act, co = start(gen("cpt41_写_1", "演劇", function(act)
            act.var.x = { 1, 2 }
            say(act, SAKURA, "\\s[0]あ。")
            say(act, UNYU, "う。")
        end))
        exit(res(first))
        step(co)
        local cp = act._checkpoint
        expect(cp.line):toBe(2)
        SAVE[LIKE] = 10
        act.var.x[1] = 9
        STORE.actor_spots["さくら"] = 5
        STORE.appearance.actors["さくら"].surface = "9"
        CUE_STATE.restore_actor({ ["k@さくら"] = { head = { "k" }, target = "さくら", args = { "1" }, actor = true } })
        expect(cp.slot):toEqual({ [LIKE] = 3 })
        expect(cp.var.x):toEqual({ 1, 2 })
        expect(cp.actors.spots["さくら"]):toBe(0)
        expect(cp.actors.looks["さくら"].surface):toBe("0")
        expect(cp.actors.cues):toEqual({})
    end)

    case("控えは位置などの値（アクターに付く残る命令）を写す", function()
        local cue = { head = { "k" }, target = "さくら", args = { "1" }, actor = true }
        CUE_STATE.restore_actor({ ["k@さくら"] = cue })
        local _, act = start(gen("cpt41_値_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            say(act, UNYU, "う。")
        end))
        expect(act._checkpoint.actors.cues):toEqual({ ["k@さくら"] = cue })
    end)

    case("シーンの引数を控える", function()
        local _, act = start(gen("cpt41_引_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            say(act, UNYU, "う。")
        end), "一", 2)
        expect(act._checkpoint.args):toEqual({ "一", 2 })
    end)

    case("引数の穴から先は控えない", function()
        local _, act = start(gen("cpt41_穴_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            say(act, UNYU, "う。")
        end), "一", nil, 3)
        expect(act._checkpoint.args):toEqual({ "一" })
    end)

    case("頭出しの印の付いた act では取らない", function()
        local act = SHIORI_ACT.new({})
        PLAY.drive(act)
        act._play_seek = { cp = { here = here_of("cpt41_印_1"), line = 9 } }
        local co = SCENE.wrap(gen("cpt41_印_1", "演劇", function(a)
            say(a, SAKURA, "あ。")
            say(a, UNYU, "う。")
        end))
        local ok, err = coroutine.resume(co, act)
        expect(ok):toBe(true)
        expect(err):toBeNil()
        expect(act._checkpoint):toBeNil()
        expect(CHECKPOINT.seeking(act)):toBe(true)
    end)

    for _, mode in ipairs({ "設定", "トーク" }) do
        case(mode .. "の走り方では取らず、確定した控えも変えない", function()
            local kept = { line = 9 }
            STORE.play.checkpoint = kept
            local first, act, co = start(gen("cpt41_走_" .. mode, mode, function(a)
                say(a, SAKURA, "あ。")
                say(a, UNYU, "う。")
            end))
            exit(res(first))
            while coroutine.status(co) ~= "dead" do
                local v = step(co)
                if v then exit(res(v)) end
            end
            expect(act._checkpoint):toBeNil()
            expect(STORE.play.checkpoint):toBe(kept)
        end)
    end

    case("エラーの 200 は確定した控えを変えない", function()
        local kept = { line = 9 }
        STORE.play.checkpoint = kept
        local first, act = start(gen("cpt41_誤_1", "演劇", function(a)
            say(a, SAKURA, "あ。")
            say(a, UNYU, "う。")
        end))
        PLAY.abort(act)
        exit(res(first))
        expect(STORE.play.checkpoint):toBe(kept)
    end)
end)

describe("pasta.checkpoint - 着いた時の取り直し", function()
    case("最後の行の ＞ で着いた時に取り直し、1 行目はその下書きを使う", function()
        SAVE[LIKE] = 1
        local seen = {}
        local second = gen("cpt41_着_2", "演劇", function(act)
            seen.head = CHECKPOINT.latest(act)
            say(act, SAKURA, "\\s[3]い。")
            say(act, UNYU, "う。")
        end)
        local first, act, co = start(gen("cpt41_着_1", "演劇", function(act)
            say(act, SAKURA, "\\s[1]あ。")
            SAVE[LIKE] = 2
            return second(act)
        end))
        -- 待っている続き（着いた所の流れが残る）
        STORE.co_scene = co
        exit(res(first))
        exit(res(step(co)))
        local cp = act._checkpoint
        expect(seen.head):toBe(cp)
        expect(cp.here):toEqual(here_of("cpt41_着_2"))
        expect(cp.line):toBe(1)
        expect(cp.arrived):toBe(true)
        expect(cp.slot):toEqual({ [LIKE] = 2 })
        -- アクター状態は 1 行目の 1 本の始まり（前のシーンの最後の表情）で取り直す
        expect(cp.actors.looks["さくら"].surface):toBe("1")
        expect(STORE.play.checkpoint):toBe(cp)
    end)

    case("着いた知らせの取り消しで、前の下書きへ戻る", function()
        local second = gen("cpt41_消_2", "演劇", function(act)
            say(act, SAKURA, "い。")
        end)
        local _, act = start(gen("cpt41_消_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            return second(act)
        end))
        local arrived = act._checkpoint
        expect(arrived.arrived):toBe(true)
        expect(arrived.here):toEqual(here_of("cpt41_消_2"))
        -- 前のシーンの 1 本も着いた所も返さない
        exit(res("\\0別の字\\e"))
        expect(act._checkpoint.here):toEqual(here_of("cpt41_消_1"))
        expect(act._checkpoint.line):toBe(1)
        expect(STORE.play.checkpoint):toBeNil()
    end)

    case("途中の行の ＞ で呼んだ先では取り直さない", function()
        local seen = {}
        local callee = gen("cpt41_途_2", "演劇", function(act)
            seen.inside = CHECKPOINT.latest(act)
        end)
        local _, act = start(gen("cpt41_途_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            act:restore_scene(callee, act)
            say(act, UNYU, "う。")
        end))
        expect(seen.inside.line):toBe(1)
        expect(seen.inside.here):toEqual(here_of("cpt41_途_1"))
        expect(act._checkpoint):toBe(seen.inside)
    end)

    case("設定のシーンに着いた時は取り直さない", function()
        local setting = gen("cpt41_設_2", "設定", function(act)
            say(act, SAKURA, "い。")
        end)
        local before
        local _, act = start(gen("cpt41_設_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            before = act._checkpoint
            return setting(act)
        end))
        expect(act._checkpoint):toBe(before)
        expect(before.here):toEqual(here_of("cpt41_設_1"))
    end)
end)

describe("pasta.checkpoint - いちばん新しい控え", function()
    local cp = { line = 2 }

    case("演劇は今の 1 本の下書き、無ければ確定した控え", function()
        STORE.play.checkpoint = cp
        local draft = { line = 3 }
        local act = { _play_mode = "演劇", _checkpoint = draft }
        expect(CHECKPOINT.latest(act)):toBe(draft)
        expect(CHECKPOINT.latest({ _play_mode = "演劇" })):toBe(cp)
        STORE.play.mode = "演劇"
        expect(CHECKPOINT.latest({})):toBe(cp)
    end)

    case("取っておいた演劇の在る設定は確定した控え", function()
        STORE.play.checkpoint = cp
        expect(CHECKPOINT.latest({ _play_mode = "設定", _play_held_op = { mode = "演劇" } })):toBe(cp)
        STORE.play.held = { mode = "演劇" }
        expect(CHECKPOINT.latest({ _play_mode = "設定", _checkpoint = { line = 7 } })):toBe(cp)
    end)

    case("トークと、取っておいた演劇の無い設定は無い", function()
        STORE.play.checkpoint = cp
        expect(CHECKPOINT.latest({ _play_mode = "トーク", _checkpoint = { line = 7 } })):toBeNil()
        expect(CHECKPOINT.latest({})):toBeNil()
        expect(CHECKPOINT.latest({ _play_mode = "設定" })):toBeNil()
        expect(CHECKPOINT.latest({ _play_mode = "設定", _play_held_op = { mode = "トーク" } })):toBeNil()
    end)

    case("待っている行が無くても走り方から答える", function()
        STORE.play.checkpoint = cp
        STORE.play.mode = "演劇"
        STORE.play.wait = nil
        expect(CHECKPOINT.latest({})):toBe(cp)
    end)
end)

describe("pasta.checkpoint - 捨てる口", function()
    case("確定した控え・act の下書き・待つ 1 本の控えを捨て、受け手へ知らせる", function()
        local _, act = start(gen("cpt41_捨_1", "演劇", function(a)
            say(a, SAKURA, "あ。")
            say(a, UNYU, "う。")
        end))
        STORE.play.checkpoint = { line = 1 }
        act._play_pending = { checkpoint = { line = 2 } }
        CHECKPOINT.discard(act, "clear")
        expect(STORE.play.checkpoint):toBeNil()
        expect(act._checkpoint):toBeNil()
        expect(act._play_pending.checkpoint):toBeNil()
        expect(CHECKPOINT.latest(act)):toBeNil()
        CHECKPOINT.discard(nil, "restore")
        expect(discarded):toEqual({ "clear", "restore" })
    end)

    case("ゴーストの終了で控えは消える（メモリの中だけ）", function()
        STORE.play.checkpoint = { line = 1 }
        STORE.reset()
        expect(STORE.play.checkpoint):toBeNil()
    end)
end)

describe("pasta.checkpoint - 戻る時の画面", function()
    local A = { name = "さくら", spot = 0, surface = 0, script_wait_period = 50 }
    local B = { name = "うにゅう", spot = 1, surface = 10, script_wait_period = 50 }
    local ACTORS = { ["さくら"] = A, ["うにゅう"] = B }

    local function copy(t)
        if type(t) ~= "table" then return t end
        local out = {}
        for k, v in pairs(t) do out[k] = copy(v) end
        return out
    end

    -- act を組んで応答として返したことにする
    local function speak(fn)
        local act = SHIORI_ACT.new(ACTORS, REQ)
        fn(act)
        local script = act:build()
        exit(res(script))
        return script
    end

    local function has(script, s)
        return script:find(s, 1, true) ~= nil
    end

    local function cp_of(spots, looks, cues)
        return { actors = { spots = spots, looks = looks or {}, cues = cues or {} } }
    end

    case("変わっていない表情も出し、今だけ付いている部品を 0 で書く", function()
        speak(function(act) act:sakura_script(A, "\\s[5]") end)
        local looks = copy(STORE.appearance.actors)
        speak(function(act) act:sakura_script(A, "\\![bind,帽子,麦わら,1]") end)
        local script = speak(function(act)
            CHECKPOINT.push_screen(act, cp_of({ ["さくら"] = 0, ["うにゅう"] = 1 }, looks))
        end)
        expect(has(script, "\\s[5]")):toBe(true)
        expect(has(script, "\\![bind-noevent,帽子,麦わら,0]")):toBe(true)
        -- 控えに記録の無いアクターは既定の表情
        expect(has(script, "\\s[10]")):toBe(true)
    end)

    case("並びを控えの並びに置き換える", function()
        local script = speak(function(act)
            CHECKPOINT.push_screen(act, cp_of({ ["さくら"] = 1, ["うにゅう"] = 0 }))
        end)
        expect(STORE.actor_spots):toEqual({ ["さくら"] = 1, ["うにゅう"] = 0 })
        expect(has(script, "\\s[10]")):toBe(true)
    end)

    case("控えに無い大きさ・透明度は 100 で書き、控えの値は同じでも書く", function()
        CUE_STATE.restore_actor({
            ["大きさ@さくら"] = { head = { "大きさ" }, target = "さくら", args = { "50" }, actor = true },
            ["透明度@さくら"] = { head = { "透明度" }, target = "さくら", args = { "60" }, actor = true },
        })
        local cues = {
            ["大きさ@うにゅう"] = { head = { "大きさ" }, target = "うにゅう", args = { "80" }, actor = true },
        }
        local script = speak(function(act)
            CHECKPOINT.push_screen(act, cp_of({ ["さくら"] = 0, ["うにゅう"] = 1 }, nil, cues))
        end)
        expect(has(script, "\\![set,scaling,100]")):toBe(true)
        expect(has(script, "\\![set,alpha,100]")):toBe(true)
        expect(has(script, "\\![set,scaling,80]")):toBe(true)
        expect(has(script, "zorder")):toBe(true)
        expect(has(script, "50")):toBe(false)

        -- 次の 1 本で前の値をもう一度書くと出る
        local next_script = speak(function(act)
            act:cue("大きさ", "さくら", { n = 1, "50" })
            act:sakura_script(A, "あ")
        end)
        expect(has(next_script, "\\![set,scaling,50]")):toBe(true)
        -- 控えの値と同じ値は出さない
        local again = speak(function(act)
            act:cue("大きさ", "うにゅう", { n = 1, "80" })
            act:sakura_script(B, "う")
        end)
        expect(has(again, "scaling")):toBe(false)
    end)

    case("重ね順は控えの値で並べ、今だけの値は記録に残さない", function()
        CUE_STATE.restore_actor({
            ["重ね順@うにゅう"] = { head = { "重ね順" }, target = "うにゅう", args = { "5" }, actor = true },
        })
        local script = speak(function(act)
            CHECKPOINT.push_screen(act, cp_of({ ["さくら"] = 0, ["うにゅう"] = 1 }))
        end)
        expect(has(script, "\\![reset,zorder]\\![set,zorder,0,1]")):toBe(true)

        local next_script = speak(function(act)
            act:cue("重ね順", "うにゅう", { n = 1, "5" })
            act:sakura_script(B, "う")
        end)
        expect(has(next_script, "\\![set,zorder,1,0]")):toBe(true)
    end)

    case("顔ぶれが替わっても控えの並びで重ね順を書く", function()
        local cues = {
            ["重ね順@ちび"] = { head = { "重ね順" }, target = "ちび", args = { "3" }, actor = true },
        }
        local actors = { ["さくら"] = A, ["うにゅう"] = B, ["ちび"] = { name = "ちび", spot = 2, surface = 20 } }
        STORE.actor_spots = { ["さくら"] = 0 }
        CUE_STATE.restore_actor({})
        local act = SHIORI_ACT.new(actors, REQ)
        CHECKPOINT.push_screen(act, cp_of({ ["うにゅう"] = 0, ["ちび"] = 1 }, nil, cues))
        local script = act:build()
        exit(res(script))
        expect(has(script, "\\![reset,zorder]\\![set,zorder,1,0]")):toBe(true)
        expect(CUE_STATE.get("重ね順@ちび").args):toEqual({ "3" })
    end)
end)

describe("pasta.checkpoint - 頭出し", function()
    local function copy(t)
        if type(t) ~= "table" then return t end
        local out = {}
        for k, v in pairs(t) do out[k] = copy(v) end
        return out
    end

    local function cp_of(global, line, fields)
        local cp = {
            here = here_of(global), line = line, slot = { [LIKE] = 7 }, var = {}, args = {},
            actors = { spots = {}, looks = {}, cues = {} },
        }
        for k, v in pairs(fields or {}) do cp[k] = v end
        return cp
    end

    -- 呼んだシーンのコルーチンの中で戻る（act を渡さなければ区切る act）。成功なら 1 本目の字が返る
    local function restore_in(cp, act)
        if act == nil then
            act = SHIORI_ACT.new({}, REQ)
            PLAY.drive(act)
        end
        local co = coroutine.create(function() return CHECKPOINT.restore(act, cp) end)
        local ok, first, why, msg = coroutine.resume(co)
        if not ok then error(first, 0) end
        return first, why, msg, act, co
    end

    -- 1 本目を返した後の、続きに置いた目当てのコルーチンとその act
    local function target_of(act)
        PLAY.after_drive(act)
        local co = STORE.co_scene
        return co, co and FAILURE.act_of(co)
    end

    -- 頭で好感度と見た数を足し、行ごとに log へ書く 3 行のシーン
    local function counted(global, mode, log)
        return gen(global, mode, function(act, arg)
            log[#log + 1] = { like = SAVE[LIKE], x = act.var.x, arg = arg }
            SAVE[LIKE] = SAVE[LIKE] + 1
            SAVE[SHARED] = SAVE[SHARED] + 1
            say(act, SAKURA, "\\s[5]あ。")
            log[#log + 1] = "1"
            say(act, UNYU, "う。")
            log[#log + 1] = "2"
            say(act, SAKURA, "い。")
            log[#log + 1] = "3"
        end)
    end

    -- 失敗の後、スロット変数・スロット変数でないグローバル変数・最後のグローバルシーンが元のまま
    local function fails(cp, act)
        SAVE[LIKE], SAVE[SHARED], STORE.last_global_scene = 3, 0, "cpt43_前_1"
        local target, why, msg = restore_in(cp, act)
        expect(target):toBeNil()
        expect(SAVE[LIKE]):toBe(3)
        expect(SAVE[SHARED]):toBe(0)
        expect(STORE.last_global_scene):toBe("cpt43_前_1")
        return why, msg
    end

    case("N 行目の行の始まりで止まり、控えの変数と引数で頭出しを始める", function()
        SAVE[LIKE], SAVE[SHARED] = 3, 0
        local log = {}
        counted("cpt43_止_1", "演劇", log)
        local first, why, _, act = restore_in(cp_of("cpt43_止_1", 2, { var = { x = "控え" }, args = { "引数" } }))
        expect(why):toBeNil()
        expect(type(first)):toBe("string")
        expect(coroutine.status(target_of(act))):toBe("suspended")
        expect(log):toEqual({ { like = 7, x = "控え", arg = "引数" }, "1" })
    end)

    case("着いた時の控えは、最初の着いた知らせの中で止まる", function()
        local log = {}
        counted("cpt43_着_1", "演劇", log)
        local first, why, _, act = restore_in(cp_of("cpt43_着_1", 1, { arrived = true }))
        expect(why):toBeNil()
        expect(type(first)):toBe("string")
        expect(coroutine.status(target_of(act))):toBe("suspended")
        expect(log):toEqual({})
    end)

    case("頭出しの間に既読・チェイントーク中断・外見の記録が動かず、作者の Lua の関数は走る", function()
        local called, interrupted = 0, false
        gen("cpt43_静_1", "演劇", function(act)
            act._on_speech = function() interrupted = true end
            say(act, SAKURA, "\\s[5]あ。")
            act:cue("大きさ", "さくら", { n = 1, "50" })
            called = called + 1
            say(act, UNYU, "\\s[11]う。")
            say(act, SAKURA, "い。")
        end)
        local before = {
            appearance = copy(STORE.appearance), spots = copy(STORE.actor_spots), cues = copy(STORE.cue_state),
        }
        -- 戻った時の画面を積まないよう、全部の行を頭出しで走らせてから「行」で失敗させる
        local _, why = restore_in(cp_of("cpt43_静_1", 4))
        exit(res("\\0別の字\\e"))
        expect(why):toBe("line")
        expect(called):toBe(1)
        expect(interrupted):toBe(false)
        expect((SAVE.pasta_read or {})["cpt43_静_1"]):toBeNil()
        expect(STORE.appearance):toEqual(before.appearance)
        expect(STORE.actor_spots):toEqual(before.spots)
        expect(STORE.cue_state):toEqual(before.cues)
        expect(STORE.play.checkpoint):toBeNil()
    end)

    case("シーンが無い・書いた名前が違うと「シーン」", function()
        counted("cpt43_名_1", "演劇", {})
        local cp = cp_of("cpt43_名_1", 2)
        cp.here.scene_name = "古い名前"
        expect(fails(cp)):toBe("scene")
        expect(fails(cp_of("cpt43_無い_1", 1))):toBe("scene")
    end)

    case("N が行の数を超えると「行」", function()
        counted("cpt43_超_1", "演劇", {})
        expect(fails(cp_of("cpt43_超_1", 4))):toBe("line")
    end)

    case("N 行目の前に別のシーンに着くと「行」", function()
        local second = counted("cpt43_別_2", "演劇", {})
        gen("cpt43_別_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            return second(act)
        end)
        expect(fails(cp_of("cpt43_別_1", 2))):toBe("line")
    end)

    case("頭出しの中のエラーは「エラー」で、文言も返す", function()
        gen("cpt43_誤_1", "演劇", function(act)
            SAVE[SHARED] = SAVE[SHARED] + 1
            say(act, SAKURA, "あ。")
            error("壊れた")
        end)
        local why, msg = fails(cp_of("cpt43_誤_1", 3))
        expect(why):toBe("error")
        expect(msg:find("壊れた", 1, true) ~= nil):toBe(true)
    end)

    for _, mode in ipairs({ "設定", "トーク" }) do
        case("着いた時の走り方が" .. mode .. "なら「走り方」", function()
            counted("cpt43_走_" .. mode, mode, {})
            expect(fails(cp_of("cpt43_走_" .. mode, 2))):toBe("mode")
        end)
    end

    case("シーンのコルーチンの外・NOTIFY・駆動が再開しないコルーチンからは何もせず「呼ぶ所」", function()
        local log = {}
        counted("cpt43_所_1", "演劇", log)
        local cp = cp_of("cpt43_所_1", 2)
        SAVE[LIKE], SAVE[SHARED] = 3, 0
        local main = SHIORI_ACT.new({}, REQ)
        PLAY.drive(main)
        local target, why = CHECKPOINT.restore(main, cp)
        expect(target):toBeNil()
        expect(why):toBe("notify")

        local notify = SHIORI_ACT.new({}, { method = "notify", id = "OnTest" })
        PLAY.drive(notify)
        expect(fails(cp, notify)):toBe("notify")
        expect(fails(cp, SHIORI_ACT.new({}, REQ))):toBe("notify")
        local menu = SHIORI_ACT.new({}, REQ)
        PLAY.drive(menu)
        menu.build = require("pasta.act").IMPL.build
        expect(fails(cp, menu)):toBe("notify")
        expect(log):toEqual({})
    end)

    -- 頭で変数を足してローカル変数を書き、2 行目の始まりのローカル変数を log へ書く 3 行のシーン
    local function returning(global, log)
        return gen(global, "演劇", function(act)
            log[#log + 1] = "頭"
            SAVE[LIKE] = SAVE[LIKE] + 1
            SAVE[SHARED] = SAVE[SHARED] + 1
            act.var.x = "頭"
            say(act, SAKURA, "\\s[5]あ。")
            say(act, UNYU, "う。")
            log[#log + 1] = act.var.x
            say(act, SAKURA, "い。")
        end)
    end

    local function has(script, s)
        return script:find(s, 1, true) ~= nil
    end

    local function ends_with_raise(script)
        return script:match("\\!%[raise,OnPlayNext,%d+%]\\e$") ~= nil
    end

    case("戻り方: N=2 へ戻ると 1 本目は字も \\x も無く raise で終わり、2 本目が N 行目", function()
        SAVE[LIKE], SAVE[SHARED] = 3, 0
        local log = {}
        returning("cpt44_戻_1", log)
        local cp = cp_of("cpt44_戻_1", 2, { slot = { [LIKE] = 4 }, var = { x = "控え" } })
        local first, why, _, act, caller = restore_in(cp)
        expect(why):toBeNil()
        expect(has(first, "\\x")):toBe(false)
        expect(has(first, "あ。")):toBe(false)
        expect(has(first, "う。")):toBe(false)
        expect(ends_with_raise(first)):toBe(true)
        expect(coroutine.status(caller)):toBe("suspended")
        -- 頭出しで足した分は控えの値へ戻り、スロット変数でないグローバル変数は元へ戻る
        expect(SAVE[LIKE]):toBe(4)
        expect(SAVE[SHARED]):toBe(0)
        expect(discarded):toEqual({ "restore" })
        exit(res(first))
        expect(STORE.play.checkpoint):toBe(cp)
        expect(STORE.play.wait.kind):toBe("click")

        local co, b = target_of(act)
        expect(CHECKPOINT.seeking(b)):toBe(false)
        local resumed = { req = { method = "get", id = "OnPlayNext" } }
        local ok, second = coroutine.resume(co, resumed)
        expect(ok):toBe(true)
        expect(b._resume_req):toBe(resumed.req)
        expect(has(second, "う。")):toBe(true)
        expect(has(second, "あ。")):toBe(false)
        expect(has(second, "\\x")):toBe(true)
        expect(log):toEqual({ "頭", "控え" })
        expect(SAVE[LIKE]):toBe(4)
        expect(SAVE[SHARED]):toBe(0)
        exit(res(second))
        expect(STORE.play.checkpoint):toBe(cp)
        expect(STORE.play.line):toBe(2)
        expect(STORE.play.wait.kind):toBe("click")
    end)

    case("戻り方: 着いた時の控えへ戻ると、2 本目が 1 行目で控えをそのまま使う", function()
        SAVE[LIKE], SAVE[SHARED] = 3, 0
        local log = {}
        counted("cpt44_着_1", "演劇", log)
        local cp = cp_of("cpt44_着_1", 1, { arrived = true, args = { "引数" } })
        local first, why, _, act = restore_in(cp)
        expect(why):toBeNil()
        expect(ends_with_raise(first)):toBe(true)
        exit(res(first))
        local co, b = target_of(act)
        local second = step(co)
        expect(has(second, "あ。")):toBe(true)
        expect(log):toEqual({ { like = 7, arg = "引数" }, "1" })
        exit(res(second))
        expect(STORE.play.checkpoint):toBe(cp)
        exit(res(step(co)))
        expect(STORE.play.checkpoint.line):toBe(2)
        expect(STORE.play.checkpoint.args):toEqual({ "引数" })
        expect(b._checkpoint):toBe(STORE.play.checkpoint)
    end)

    case("戻り方: 書く物が何も無い控えでも 1 本目が文字列で返る", function()
        STORE.actor_spots = {}
        SAVE[LIKE], SAVE[SHARED] = 3, 0
        counted("cpt44_空_1", "演劇", {})
        local first, why = restore_in(cp_of("cpt44_空_1", 2))
        expect(why):toBeNil()
        expect(type(first)):toBe("string")
        expect(ends_with_raise(first)):toBe(true)
    end)

    case("戻り方: トークの走り方からは前の字 → \\x → 1 本目の順に 1 つの応答で返す", function()
        SAVE[LIKE], SAVE[SHARED] = 3, 0
        counted("cpt44_話_1", "演劇", {})
        local act = SHIORI_ACT.new({}, REQ)
        PLAY.drive(act)
        say(act, SAKURA, "前の字。")
        local first, why = restore_in(cp_of("cpt44_話_1", 2), act)
        expect(why):toBeNil()
        local text = first:find("前の字。", 1, true)
        local x = first:find("\\x", 1, true)
        local raise = first:find("\\![raise,OnPlayNext,", 1, true)
        expect(text ~= nil and x ~= nil and raise ~= nil):toBe(true)
        expect(text < x and x < raise):toBe(true)
        expect(ends_with_raise(first)):toBe(true)
    end)

    case("戻り方: 演劇の走り方からは前の 1 本を先に返す", function()
        SAVE[LIKE], SAVE[SHARED] = 3, 0
        counted("cpt44_劇_1", "演劇", {})
        local act = SHIORI_ACT.new({}, REQ)
        act._play_mode = "演劇"
        PLAY.drive(act)
        say(act, SAKURA, "前の字。")
        local prev, why, _, _, caller = restore_in(cp_of("cpt44_劇_1", 2), act)
        expect(why):toBeNil()
        expect(has(prev, "前の字。")):toBe(true)
        exit(res(prev))
        local first = step(caller)
        expect(has(first, "前の字。")):toBe(false)
        expect(has(first, "\\x")):toBe(false)
        expect(ends_with_raise(first)):toBe(true)
    end)

    case("戻り方: コールバック待ち・時間切れの飛び先・取っておいた演劇・中断の口を消す", function()
        SAVE[LIKE], SAVE[SHARED] = 3, 0
        counted("cpt44_片_1", "演劇", {})
        local act = SHIORI_ACT.new({}, REQ)
        PLAY.drive(act)
        act._play_held_op = { mode = "演劇" }
        act._on_speech = function() end
        CALLBACK.pending = { OnCpt44 = { co = coroutine.create(function() end) } }
        STORE.choice_timeout = { target = "どこか" }
        local _, why = restore_in(cp_of("cpt44_片_1", 2), act)
        local left = next(CALLBACK.pending)
        CALLBACK.reset()
        expect(why):toBeNil()
        expect(left):toBeNil()
        expect(STORE.choice_timeout):toBeNil()
        expect(act._play_held_op):toBeNil()
        expect(act._on_speech):toBeNil()
    end)

    local A = { name = "さくら", spot = 0, surface = 0, script_wait_period = 50 }
    local B = { name = "うにゅう", spot = 0, surface = 10, script_wait_period = 50 }
    local ACTORS = { ["さくら"] = A, ["うにゅう"] = B }

    local function talking()
        local act = SHIORI_ACT.new(ACTORS, REQ)
        PLAY.drive(act)
        return act
    end

    -- アクターが話した 1 本を返したことにし、その時点の外見の記録の写しを返す
    local function wear(actor, text)
        local act = SHIORI_ACT.new(ACTORS, REQ)
        act:talk(actor, text)
        exit(res(act:build()))
        return copy(STORE.appearance.actors)
    end

    -- 「さくら」だけが並びに居る、2 行目の控え。2 行目からは「うにゅう」がスポット spot で話す
    local function alone(global, looks, spot)
        gen(global, "演劇", function(act)
            say(act, A, "あ。")
            act:line()
            act:set_spot("うにゅう", spot)
            act:talk(B, "せやな。")
            say(act, B, "ほんま。")
        end)
        return cp_of(global, 2, { actors = { spots = { ["さくら"] = 0 }, looks = looks, cues = {} } })
    end

    -- 控えへ戻って 1 本目を返し、2 行目の 1 本と、続きのコルーチンを返す
    local function comes_back(cp, act)
        act = act or talking()
        local first, why = restore_in(cp, act)
        expect(why):toBeNil()
        exit(res(first))
        local co = target_of(act)
        local second = step(co)
        exit(res(second))
        return second, first, co
    end

    case("並びに居ないアクター: 控えに記録が無ければ、既定の外見で交代する", function()
        STORE.actor_spots = { ["さくら"] = 0, ["うにゅう"] = 0 }
        wear(B, "\\s[11]\\![bind,帽子,麦わら,1]う。")
        local second = comes_back(alone("cpt45_無_1", {}, 0))
        expect(has(second, "\\s[10]")):toBe(true)
        expect(has(second, "帽子")):toBe(false)
        expect(STORE.appearance.actors["うにゅう"]):toBeNil()
    end)

    case("並びに居ないアクター: 同じ控えへ何度戻っても、控えの外見で交代する", function()
        STORE.actor_spots = { ["さくら"] = 0, ["うにゅう"] = 0 }
        local looks = wear(B, "\\s[12]\\![bind,帽子,麦わら,1]う。")
        local kept = copy(looks)
        local cp = alone("cpt45_再_1", looks, 0)
        for _ = 1, 2 do
            wear(B, "\\s[11]\\![bind,帽子,麦わら,0]う。")
            local second = comes_back(cp)
            expect(has(second, "\\s[12]\\![bind-noevent,帽子,麦わら,1]")):toBe(true)
            wear(B, "\\s[11]\\![bind,帽子,麦わら,0]う。")
            expect(cp.actors.looks):toEqual(kept)
        end
    end)

    case("並びに居ないアクター: 1 本目に入る前の台詞は読込の前の外見で出し、記録には残さない", function()
        STORE.actor_spots = { ["さくら"] = 0, ["うにゅう"] = 0 }
        wear(B, "\\s[13]う。")
        wear(A, "\\s[5]あ。")
        local act = talking()
        say(act, B, "\\![bind,帽子,麦わら,1]前の字。")
        local second, first = comes_back(alone("cpt45_前_1", {}, 0), act)
        expect(first):toBe(
            "\\p[0]\\s[13]\\![bind,帽子,麦わら,1]前の字。\\x\\p[0]\\s[0]"
            .. "\\![set,scaling,100]\\![set,alpha,100]\\![reset,zorder]\\![set,zorder,0]"
            .. "\\![raise,OnPlayNext,1]\\e")
        expect(has(second, "\\s[10]")):toBe(true)
        expect(has(second, "帽子")):toBe(false)
        expect(STORE.appearance.actors["うにゅう"]):toBeNil()
    end)

    case("並びに居ないアクター: 自分のスポットに残っていても、話し始めに控えの外見へ戻す", function()
        local looks = wear(B, "\\s[12]\\![bind,腕,時計,1]う。")
        wear(B, "\\s[11]\\![bind,腕,時計,0]う。")
        local act = talking()
        say(act, B, "前の字。")
        local second, _, co = comes_back(alone("cpt45_残_1", looks, 1), act)
        expect(has(second, "\\s[12]\\![bind-noevent,腕,時計,1]")):toBe(true)
        local third = step(co)
        expect(has(third, "ほんま。")):toBe(true)
        expect(has(third, "\\s[")):toBe(false)
        expect(has(third, "bind")):toBe(false)
    end)

    case("並びに居ないアクター: 演劇再開の出し直しは控えの外見で出し、その中の指定は記録に残す", function()
        require("pasta.shiori.event.play")
        local GLOBAL = require("pasta.global")
        STORE.actor_spots = { ["さくら"] = 0 }
        wear(B, "\\s[12]\\![bind,帽子,麦わら,1]う。")
        wear(A, "\\s[5]あ。")

        local function run(fn)
            local act = talking()
            local co = SCENE.wrap(fn)
            local ok, v = coroutine.resume(co, act)
            if not ok then error(v, 0) end
            exit(res(v))
            return co
        end

        run(gen("cpt45_演_1", "演劇", function(act)
            act:line()
            act:talk(A, "あ。")
            act:set_spot("うにゅう", 0)
            act:talk(B, "せやな。\\s[13]")
            say(act, A, "次。")
        end))
        local setting = run(gen("cpt45_設_1", "設定", function(act)
            act:line()
            act:set_spot("うにゅう", 0)
            act:talk(B, "\\s[11]\\![bind,帽子,麦わら,0]変えた。")
            act:talk(A, "\\s[9]変えた。")
            GLOBAL.stage_resume(act)
        end))
        local script = step(setting)
        exit(res(script))

        local sakura = "\\_q\\__v[disable]\\p[0]\\s[5]\\![set,scaling,100]\\![set,alpha,100]\\![reset,zorder]"
            .. "\\![set,zorder,0]あ。"
        expect(script:sub(1, #sakura)):toBe(sakura)
        expect(STORE.appearance.actors["さくら"]):toEqual({ surface = "5", binds = {} })
        expect(has(script:sub(#sakura + 1), "\\s[12]\\![bind-noevent,帽子,麦わら,1]\\n[150]せやな。\\s[13]")):toBe(true)
        expect(STORE.appearance.actors["うにゅう"].surface):toBe("13")
    end)

    case("並びに居ないアクター: 読込が失敗したら、外見の記録は前のまま", function()
        wear(B, "\\s[11]\\![bind,帽子,麦わら,1]う。")
        local before = copy(STORE.appearance)
        local cp = alone("cpt45_敗_1", { ["うにゅう"] = { surface = "12", binds = {}, order = {} } }, 1)
        cp.line = 4
        expect(fails(cp, talking())):toBe("line")
        expect(STORE.appearance):toEqual(before)
    end)
end)
