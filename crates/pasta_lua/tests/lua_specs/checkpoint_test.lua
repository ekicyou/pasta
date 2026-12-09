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

local SAKURA = { name = "さくら", spot = 0, script_wait_period = 50 }
local UNYU = { name = "うにゅう", spot = 1, script_wait_period = 50 }
local REQ = { method = "get", id = "OnTest" }
local LIKE = "スロット好感度"

local discarded = {}
CHECKPOINT.on_discard(function(reason) discarded[#discarded + 1] = reason end)

local function case(name, fn)
    test(name, function()
        FRAME._reset()
        PILLAR._reset()
        PLAY._register()
        CHECKPOINT._register()
        PLAY._reset()
        STORE.reset()
        STORE.actor_spots = { ["さくら"] = 0, ["うにゅう"] = 1 }
        SAVE[LIKE] = nil
        discarded = {}
        local ok, err = pcall(fn)
        FRAME._reset()
        PILLAR._reset()
        PLAY._register()
        PLAY._reset()
        STORE.reset()
        SAVE[LIKE] = nil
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

    case("頭出しの印の付いた act では取らない", function()
        local act = SHIORI_ACT.new({})
        PLAY.drive(act)
        act._play_seek = {}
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
