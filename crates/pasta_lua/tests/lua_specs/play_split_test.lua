-- pasta.play アクション行ごとの区切り・シーンの終わり・柱と印の持ち越し・パラレルの印・N 行目のテスト
--
-- STORE.scenes はスイート間で共有されるため、衝突しない接頭辞 "ply23_" を使う。
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

local RELOAD = {
    "pasta.shiori.act",
    "pasta.shiori.sakura_builder",
    "pasta.play_frame",
}
for _, name in ipairs(RELOAD) do
    package.loaded[name] = nil
end

local STORE = require("pasta.store")
local SCENE = require("pasta.scene")
local PILLAR = require("pasta.pillar")
local PLAY = require("pasta.play")
local SHIORI_ACT = require("pasta.shiori.act")
local FRAME = require("pasta.play_frame")

local SAKURA = { name = "さくら", spot = 0, script_wait_period = 50 }
local UNYU = { name = "うにゅう", spot = 1, script_wait_period = 50 }

local seek_lines = {}
PLAY.on_seek(function(_, _, line) return seek_lines[line] == true end)

-- 枠の頭の口で、組んだ 1 本の枠を順に控える
local frames = {}

local function case(name, fn)
    test(name, function()
        FRAME._reset()
        PILLAR._reset()
        PLAY._register()
        PLAY._reset()
        STORE.reset()
        STORE.actor_spots = { ["さくら"] = 0, ["うにゅう"] = 1 }
        frames = {}
        seek_lines = {}
        FRAME.on_head(function(_, frame) frames[#frames + 1] = frame end)
        local ok, err = pcall(fn)
        FRAME._reset()
        PILLAR._reset()
        PLAY._register()
        STORE.reset()
        seek_lines = {}
        if not ok then error(err, 0) end
    end)
end

local function tail(id)
    return "\\x\\![raise,OnPlayNext," .. id .. "]\\e"
end

-- 生成コードと同じ形のシーン関数を登録する（mode は ＆再生モード の値。nil は書かない）
local function gen(global, mode, body, extra)
    local SCN = SCENE.create_global_table(global)
    local fn = function(act, ...)
        act:init_scene(SCN, global, nil, "__start__", { ... }, nil)
        return body(act)
    end
    SCENE.register(global, "__start__", fn)
    local items = {}
    if mode then items[1] = { key = "再生モード", value = mode } end
    for _, item in ipairs(extra or {}) do items[#items + 1] = item end
    SCENE.set_attrs(SCN, "__start__", items)
    return fn
end

local function say(act, actor, text, continued)
    act:line(continued)
    act:talk(actor, text)
end

-- シーンのコルーチンを終わるまで走らせ、出した 1 本を順に返す。driven が偽なら区切りの印を付けない
local function run(fn, driven)
    local act = SHIORI_ACT.new({})
    if driven ~= false then PLAY.drive(act) end
    local co = SCENE.wrap(fn)
    local outs = {}
    local ok, v = coroutine.resume(co, act)
    while true do
        if not ok then error(v, 0) end
        if v ~= nil then outs[#outs + 1] = v end
        if coroutine.status(co) == "dead" then break end
        ok, v = coroutine.resume(co)
    end
    return outs, act
end

describe("pasta.play - アクション行ごとの区切り", function()
    case("演劇の間はアクション行ごとに 1 本を返し、最後の行も待つ", function()
        local outs = run(gen("ply23_劇_1", "演劇", function(act)
            say(act, SAKURA, "むかしむかし。")
            say(act, UNYU, "ほう。")
        end))
        expect(outs):toEqual({
            "\\p[0]むかしむかし。" .. tail(1),
            "\\p[1]ほう。" .. tail(2),
        })
    end)

    case("字の無いアクション行（表情だけ）も 1 本", function()
        local outs = run(gen("ply23_表_1", "演劇", function(act)
            act:line()
            act:sakura_script(SAKURA, "\\s[5]")
            say(act, SAKURA, "あ。")
        end))
        expect(#outs):toBe(2)
        expect(outs[1]):toBe("\\p[0]\\s[5]" .. tail(1))
        expect(outs[2]):toBe("\\p[0]あ。" .. tail(2))
    end)

    case("継続行の頭では区切らず、間のト書きも同じ 1 本に入る", function()
        local outs = run(gen("ply23_継_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            act:cue("効果音", nil, { n = 1, "se.ogg" })
            say(act, SAKURA, "い。", true)
            say(act, UNYU, "う。")
        end))
        expect(outs):toEqual({
            "\\p[0]あ。\\![sound,play,se.ogg]い。" .. tail(1),
            "\\p[1]う。" .. tail(2),
        })
    end)

    case("選択肢は直前のアクション行の 1 本に入り、選ばれるのを待つ", function()
        local outs = run(gen("ply23_選_1", "演劇", function(act)
            say(act, SAKURA, "どっち？")
            act:choice("はい", "Yes")
            act:choice("いいえ", "No")
        end))
        expect(#outs):toBe(1)
        expect(outs[1]:find("どっち？", 1, true) ~= nil):toBe(true)
        expect(outs[1]:find("Yes", 1, true) ~= nil):toBe(true)
        expect(outs[1]:find("OnPlayNext", 1, true)):toBeNil()
        expect(outs[1]:find("\\x", 1, true)):toBeNil()
    end)

    case("作者の \\x は区切りにしない", function()
        local outs = run(gen("ply23_ｘ_1", "演劇", function(act)
            say(act, SAKURA, "あ\\xい")
        end))
        expect(outs):toEqual({ "\\p[0]あ\\xい" .. tail(1) })
    end)

    case("区切りの印の無い act は区切らずに 1 本へ集める", function()
        local outs = run(gen("ply23_無印_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            say(act, UNYU, "う。")
        end), false)
        expect(outs):toEqual({ "\\p[0]あ。\\p[1]う。\\e" })
    end)

    case("トークの走り方では区切らず、印の無い act と同じ字を返す", function()
        local body = function(act)
            say(act, SAKURA, "あ。")
            act:cue("クリック待ち", nil, { n = 1, "3000" })
            say(act, UNYU, "う。")
        end
        local plain = run(gen("ply23_話_1", nil, body), false)
        local driven = run(gen("ply23_話_2", nil, body))
        expect(driven):toEqual(plain)
        expect(#driven):toBe(1)
    end)
end)

describe("pasta.play - 持ち越し", function()
    case("後ろのト書き（効果音）は次の 1 本へ持ち越す", function()
        local outs = run(gen("ply23_越_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            act:cue("効果音", nil, { n = 1, "se.ogg" })
            say(act, UNYU, "う。")
        end))
        expect(outs):toEqual({
            "\\p[0]あ。" .. tail(1),
            "\\![sound,play,se.ogg]\\p[1]う。" .. tail(2),
        })
    end)

    case("！クリック待ち の印は、打った位置の 1 本に効く（前の 1 本の印も残る）", function()
        local outs = run(gen("ply23_印_1", "演劇", function(act)
            act:cue("クリック待ち", nil, { n = 1, "3000" })
            say(act, SAKURA, "あ。")
            act:cue("クリック待ち", nil, { n = 1, "5000" })
            say(act, UNYU, "う。")
            act:cue("クリック待ち", nil, { n = 0 })
            say(act, SAKURA, "え。")
        end))
        expect(#outs):toBe(3)
        expect(outs[1]):toBe("\\p[0]あ。\\![timerraise,3000,1,OnPlayNext,1]\\x"
            .. "\\![timerraise,0,1,OnPlayNext]\\![raise,OnPlayNext,1]\\e")
        expect(outs[2]):toBe("\\p[1]う。\\![timerraise,5000,1,OnPlayNext,2]\\x"
            .. "\\![timerraise,0,1,OnPlayNext]\\![raise,OnPlayNext,2]\\e")
        expect(outs[3]):toBe("\\p[0]え。" .. tail(3))
    end)

    case("引数の無い ！クリック待ち も次の 1 本へ持ち越し、オートの前の 1 本は時間付きのまま", function()
        local save = require("pasta.save")
        local saved_mode, saved_ms = save["クリック待ちモード"], save["クリック待ち時間"]
        save["クリック待ちモード"], save["クリック待ち時間"] = "オート", 2000
        local ok, err = pcall(function()
            local outs = run(gen("ply23_印_2", "演劇", function(act)
                say(act, SAKURA, "あ。")
                act:cue("クリック待ち", nil, { n = 0 })
                say(act, UNYU, "う。")
            end))
            expect(outs[1]:find("timerraise,2000", 1, true) ~= nil):toBe(true)
            expect(outs[2]):toBe("\\p[1]う。" .. tail(2))
        end)
        save["クリック待ちモード"], save["クリック待ち時間"] = saved_mode, saved_ms
        if not ok then error(err, 0) end
    end)

    case("最後の行の ＞ で着いた先の柱は、その先の 1 本に入る", function()
        PILLAR.register("ply23幕", function(act, args) act:raw_script("[幕" .. tostring(args[1]) .. "]") end)
        local second = gen("ply23_次_1", nil, function(act)
            say(act, UNYU, "う。")
        end, { { key = "ply23幕", value = "二" } })
        local outs = run(gen("ply23_前_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            return second(act)
        end))
        expect(outs):toEqual({ "\\p[0]あ。" .. tail(1), "[幕二]\\p[1]う。" .. tail(2) })
    end)

    case("着いた先の柱の ！クリック待ち は、その先の 1 本にだけ効く", function()
        local second = gen("ply23_次_2", nil, function(act)
            say(act, UNYU, "う。")
        end, { { key = "クリック待ち", value = "3000" } })
        local outs = run(gen("ply23_前_2", "演劇", function(act)
            say(act, SAKURA, "あ。")
            return second(act)
        end))
        expect(outs):toEqual({
            "\\p[0]あ。" .. tail(1),
            "\\p[1]う。\\_w[3000]\\![raise,OnPlayNext,2]\\e",
        })
    end)

    case("1 本の走り方と今のシーンは、その 1 本の持ち物から読む", function()
        local second = gen("ply23_設_1", "設定", function(act)
            say(act, UNYU, "う。")
        end)
        local outs = run(gen("ply23_元_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            return second(act)
        end))
        expect(outs[1]):toBe("\\p[0]あ。" .. tail(1))
        expect(outs[2]):toBe("\\__v[disable]\\p[1]う。\\__v" .. tail(2))
        expect(frames[1].mode):toBe("演劇")
        expect(frames[1].here.global):toBe("ply23_元_1")
        expect(frames[1].line):toBe(1)
        -- 設定の 1 本は頭の口へ渡らないので、確定した状態で見る
        expect(#frames):toBe(1)
        PLAY.commit_returned({ id = "OnPlyTest", method = "get" },
            "SHIORI/3.0 200 OK\r\nCharset: UTF-8\r\nValue: " .. outs[2] .. "\r\n\r\n")
        expect(STORE.play.mode):toBe("設定")
        expect(STORE.play.here.global):toBe("ply23_設_1")
        expect(STORE.play.line):toBe(1)
    end)

    case("トークの字は最初の演劇の 1 本に入る", function()
        local stage = gen("ply23_幕_1", "演劇", function(act)
            say(act, UNYU, "う。")
            say(act, SAKURA, "え。")
        end)
        local outs = run(gen("ply23_雑_1", nil, function(act)
            say(act, SAKURA, "あ。")
            return stage(act)
        end))
        expect(outs):toEqual({ "\\p[0]あ。\\p[1]う。" .. tail(1), "\\p[0]え。" .. tail(2) })
    end)
end)

describe("pasta.play - アクター無しの生のスクリプト", function()
    local function bye(act)
        say(act, SAKURA, "またね。")
        require("pasta.shiori.entry")
        require("pasta.global")["ゴースト終了"](act, 1500)
    end

    case("演劇の間は、書いた行の 1 本の末尾に入り、次の 1 本へ回らない", function()
        local outs = run(gen("ply23_終了_1", "演劇", bye))
        expect(outs):toEqual({ "\\p[0]またね。\\_w[1500]\\-" .. tail(1) })
    end)

    case("設定の間も、書いた行の 1 本の末尾に入る", function()
        local outs = run(gen("ply23_終了_2", "設定", bye))
        expect(outs):toEqual({ "\\__v[disable]\\p[0]またね。\\_w[1500]\\-\\__v" .. tail(1) })
    end)

    case("トークの走り方の字は変わらない", function()
        local outs = run(gen("ply23_終了_3", nil, bye))
        expect(outs):toEqual({ "\\p[0]またね。\\_w[1500]\\-\\e" })
    end)

    case("ほかのアクター無しの生の字（プロパティの書き込み）は、前のト書きと一緒に次の 1 本へ回る", function()
        local outs = run(gen("ply23_終了_4", "演劇", function(act)
            say(act, SAKURA, "あ。")
            act:cue("効果音", nil, { n = 1, "se.ogg" })
            act:set_property("ply23", "1")
            say(act, UNYU, "う。")
        end))
        expect(outs):toEqual({
            "\\p[0]あ。" .. tail(1),
            "\\![sound,play,se.ogg]\\![set,property,ply23,1]\\p[1]う。" .. tail(2),
        })
    end)

    case("アクター無しの失敗の表記も、前のト書きと一緒に次の 1 本へ回る", function()
        local FAILURE = require("pasta.failure")
        local outs = run(gen("ply23_終了_5", "演劇", function(act)
            say(act, SAKURA, "あ。")
            act:cue("効果音", nil, { n = 1, "se.ogg" })
            FAILURE.report(act, {
                label = FAILURE.LABEL.UNDEFINED_VAR,
                subject = FAILURE.var("ply23"),
                warning = "ply23 test",
            })
            say(act, UNYU, "う。")
        end))
        expect(#outs):toBe(2)
        expect(outs[1]):toBe("\\p[0]あ。" .. tail(1))
        expect(outs[2]:sub(1, #"\\![sound,play,se.ogg]")):toBe("\\![sound,play,se.ogg]")
        expect(outs[2]:find("\\p[1]う。", 1, true) ~= nil):toBe(true)
        expect(outs[2]:find("【", 1, true) ~= nil):toBe(true)
    end)
end)

describe("pasta.play - シーンの終わり", function()
    case("後ろにアクション行の無い残りは、待たない 1 本で返す", function()
        local outs = run(gen("ply23_終_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            act:cue("効果音", nil, { n = 1, "end.ogg" })
        end))
        expect(outs):toEqual({ "\\p[0]あ。" .. tail(1), "\\![sound,play,end.ogg]\\e" })
    end)

    case("アクション行の無いシーンは、待たない 1 本", function()
        local outs = run(gen("ply23_空_1", "演劇", function(act)
            act:cue("効果音", nil, { n = 1, "only.ogg" })
        end))
        expect(outs):toEqual({ "\\![sound,play,only.ogg]\\e" })
    end)
end)

describe("pasta.play - パラレルの印", function()
    local OPEN = "\\![parallel,1]"

    case("印の行では区切らず次の行と同じ 1 本にし、その 1 本は最初の行の番号で指す", function()
        local outs = run(gen("ply23_並_1", "演劇", function(act)
            act:line()
            act:talk(SAKURA, OPEN .. "\\s[5]ピカ")
            say(act, UNYU, "う。")
            say(act, SAKURA, "え。")
        end))
        expect(outs):toEqual({ "\\p[0]\\s[5]ピカ\\p[1]う。" .. tail(1), "\\p[0]え。" .. tail(2) })
        expect(frames[1].line):toBe(1)
        expect(frames[2].line):toBe(3)
    end)

    case("印の行の後ろにアクション行が無ければ、待たない 1 本", function()
        local outs = run(gen("ply23_並_2", "演劇", function(act)
            act:line()
            act:talk(SAKURA, OPEN .. "\\s[5]ピカ")
        end))
        expect(outs):toEqual({ "\\p[0]\\s[5]ピカ\\e" })
    end)
end)

describe("pasta.play - N 行目", function()
    case("継続行とト書きは数えず、途中の ＞ で呼んだ先の行も続けて数える", function()
        local callee = gen("ply23_呼_1", "設定", function(act)
            say(act, UNYU, "C。")
            say(act, UNYU, "D。")
        end)
        local outs = run(gen("ply23_数_1", "演劇", function(act)
            say(act, SAKURA, "A。")
            say(act, SAKURA, "A2。", true)
            act:cue("効果音", nil, { n = 1, "se.ogg" })
            say(act, SAKURA, "B。")
            act:restore_scene(callee, act)
            say(act, SAKURA, "E。")
        end))
        expect(#outs):toBe(5)
        local lines, globals, modes = {}, {}, {}
        for i, f in ipairs(frames) do
            lines[i], globals[i], modes[i] = f.line, f.here.global, f.mode
        end
        expect(lines):toEqual({ 1, 2, 3, 4, 5 })
        expect(globals):toEqual({ "ply23_数_1", "ply23_数_1", "ply23_数_1", "ply23_数_1", "ply23_数_1" })
        expect(modes):toEqual({ "演劇", "演劇", "演劇", "演劇", "演劇" })
    end)

    case("一時の列の間は区切らず、数えない", function()
        local outs = run(gen("ply23_一時_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            local saved = act.token
            act.token = {}
            say(act, UNYU, "一時。")
            act.token = saved
            say(act, UNYU, "う。")
        end))
        expect(#outs):toBe(2)
        expect(outs[1]):toBe("\\p[0]あ。" .. tail(1))
        expect(outs[2]):toBe("\\p[1]う。" .. tail(2))
        expect(frames[2].line):toBe(2)
    end)
end)

describe("pasta.play - 頭出しと ＞yield", function()
    case("頭出しの口が真なら 1 本を捨てて止まらずに進み、N 行目は進む", function()
        seek_lines[1] = true
        local outs = run(gen("ply23_頭_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            say(act, UNYU, "う。")
        end))
        expect(outs):toEqual({ "\\p[1]う。" .. tail(2) })
        expect(frames[#frames].line):toBe(2)
    end)

    case("区切る act では ＞yield は何もせず、自動トークの停止も解かない", function()
        STORE.auto_talk_paused = true
        local outs = run(gen("ply23_譲_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            act:yield()
            say(act, UNYU, "う。")
        end))
        expect(outs):toEqual({ "\\p[0]あ。" .. tail(1), "\\p[1]う。" .. tail(2) })
        expect(STORE.auto_talk_paused):toBe(true)
    end)

    case("演劇の 1 本を返す前にトークのシーンへ着いても、＞yield はその 1 本の枠を落とさない", function()
        local talk = gen("ply23_戻_1", "トーク", function(act)
            act:yield()
            say(act, UNYU, "う。")
            say(act, SAKURA, "え。")
        end)
        local outs = run(gen("ply23_発_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            return talk(act)
        end))
        expect(outs):toEqual({ "\\p[0]あ。" .. tail(1), "\\p[1]う。\\p[0]え。\\e" })
    end)
end)

describe("pasta.play - 続きの駆動", function()
    case("EVENT.drive は再開する act に区切りの印を付ける", function()
        local EVENT = require("pasta.shiori.event")
        STORE.play.mode = "演劇"
        local act = SHIORI_ACT.new({})
        local co = SCENE.wrap(function(a)
            say(a, SAKURA, "あ。")
            say(a, UNYU, "う。")
        end)
        local ok, value = EVENT.drive(co, act, act)
        expect(ok):toBe(true)
        expect(act._play_driven):toBe(true)
        expect(value):toBe("\\p[0]あ。" .. tail(1))
        STORE.co_scene = nil
    end)
end)

describe("pasta.play - 控えと確定", function()
    local CUE_STATE = require("pasta.cue_state")
    local REQ = { method = "get", id = "OnTest" }

    local function res(script)
        return "SHIORI/3.0 200 OK\r\nCharset: UTF-8\r\nValue: " .. script .. "\r\n\r\n"
    end

    -- 出口の順（残る命令 → 柱 → 再生）で確定する
    local function exit(response)
        CUE_STATE.commit_returned(REQ, response)
        PILLAR.commit_returned(REQ, response)
        PLAY.commit_returned(REQ, response)
    end

    -- 最初の 1 本を返したところで止めた act とその 1 本
    local function first(fn)
        local act = SHIORI_ACT.new({})
        PLAY.drive(act)
        local co = SCENE.wrap(fn)
        local ok, v = coroutine.resume(co, act)
        if not ok then error(v, 0) end
        return v, act, co
    end

    case("応答に入った 1 本で、走り方・今のシーン・N 行目・待ち（外見と残る命令の写し）を確定する", function()
        local script = first(gen("ply24_確_1", "演劇", function(act)
            act:line()
            act:cue("曲", nil, { n = 1, "bgm.ogg" })
            act:cue("位置", "さくら", { n = 2, 10, 20 })
            act:talk(SAKURA, "あ。")
            say(act, UNYU, "う。")
        end))
        exit(res(script))
        local play = STORE.play
        expect(play.mode):toBe("演劇")
        expect(play.here.global):toBe("ply24_確_1")
        expect(play.line):toBe(1)
        expect(play.wait.id):toBe("1")
        expect(play.wait.kind):toBe("click")
        expect(play.wait.mode):toBe("演劇")
        expect(play.wait.line):toBe(1)
        expect(play.wait.here.global):toBe("ply24_確_1")
        expect(play.wait.cues["曲@"].args):toEqual({ "bgm.ogg" })
        expect(play.wait.cues["位置@さくら"]):toBeNil()
        expect(play.wait.actors["位置@さくら"].args):toEqual({ "10", "20" })
        -- 写しなので、後の確定で変わらない
        STORE.cue_state["曲@"].args[1] = "other.ogg"
        expect(play.wait.cues["曲@"].args):toEqual({ "bgm.ogg" })
    end)

    case("応答に入らなかった 1 本では状態が変わらず、控えは捨てる", function()
        local script = first(gen("ply24_捨_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            say(act, UNYU, "う。")
        end))
        exit(res("\\0別の字\\e"))
        expect(STORE.play):toEqual({ mode = "トーク", line = 0, seq = 1 })
        exit(res(script))
        expect(STORE.play.mode):toBe("トーク")
        expect(STORE.play.wait):toBeNil()
    end)

    case("NOTIFY の応答では確定しない", function()
        local script = first(gen("ply24_通_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            say(act, UNYU, "う。")
        end))
        PLAY.commit_returned({ method = "notify", id = "OnTest" }, res(script))
        expect(STORE.play.mode):toBe("トーク")
    end)

    case("アクション行を持たない 1 本は着いたと数えない", function()
        STORE.play.mode = "演劇"
        STORE.play.wait = { id = "7", kind = "click" }
        local outs = run(gen("ply24_無_1", "設定", function(act)
            act:cue("効果音", nil, { n = 1, "se.ogg" })
        end))
        expect(#outs):toBe(1)
        exit(res(outs[1]))
        expect(STORE.play.mode):toBe("演劇")
        expect(STORE.play.here):toBeNil()
        expect(STORE.play.wait.id):toBe("7")
    end)

    case("待たない 1 本は待ちを消す", function()
        STORE.play.mode = "演劇"
        STORE.play.wait = { id = "7", kind = "click" }
        local outs = run(gen("ply24_並_1", "演劇", function(act)
            say(act, SAKURA, "\\![parallel,1]\\s[1]\\s[2]")
        end))
        expect(#outs):toBe(1)
        exit(res(outs[1]))
        expect(STORE.play.mode):toBe("演劇")
        expect(STORE.play.wait):toBeNil()
    end)

    case("演劇からトークへ確定すると、待ちと取っておいた演劇を捨て、時計を決め直す", function()
        local VD = require("pasta.shiori.event.virtual_dispatcher")
        local restart = VD.restart_timers
        local calls = {}
        VD.restart_timers = function(a) calls[#calls + 1] = a end
        local ok, err = pcall(function()
            STORE.play.mode = "演劇"
            STORE.play.wait = { id = "7", kind = "click" }
            STORE.play.held = { mode = "演劇" }
            local outs = run(gen("ply24_ト_1", "トーク", function(act)
                say(act, SAKURA, "ただいま。")
            end))
            exit(res(outs[1]))
            expect(STORE.play.mode):toBe("トーク")
            expect(STORE.play.here.global):toBe("ply24_ト_1")
            expect(STORE.play.wait):toBeNil()
            expect(STORE.play.held):toBeNil()
            expect(#calls):toBe(1)
            expect(calls[1].req):toBe(REQ)
            -- トークのままなら決め直さない
            outs = run(gen("ply24_ト_2", "トーク", function(act)
                say(act, SAKURA, "まだ。")
            end))
            exit(res(outs[1]))
            expect(#calls):toBe(1)
        end)
        VD.restart_timers = restart
        if not ok then error(err, 0) end
    end)

    case("演劇の最後の行の ＞ で着いたトークのシーンが ＞yield で返した 1 本でも、トークへ確定する", function()
        local VD = require("pasta.shiori.event.virtual_dispatcher")
        local restart = VD.restart_timers
        local calls = {}
        VD.restart_timers = function(a) calls[#calls + 1] = a end
        local ok, err = pcall(function()
            local talk = gen("ply24_鎖_2", "トーク", function(act)
                say(act, UNYU, "う。")
                act:yield()
                say(act, SAKURA, "え。")
            end)
            local script, _, co = first(gen("ply24_鎖_1", "演劇", function(act)
                say(act, SAKURA, "あ。")
                return talk(act)
            end))
            STORE.play.held = { mode = "演劇" }
            exit(res(script))
            expect(STORE.play.mode):toBe("演劇")
            expect(STORE.play.wait.id):toBe("1")
            local resumed, chain = coroutine.resume(co)
            expect(resumed):toBe(true)
            expect(chain):toBe("\\p[1]う。\\e")
            exit(res(chain))
            expect(STORE.play.mode):toBe("トーク")
            expect(STORE.play.here.global):toBe("ply24_鎖_2")
            expect(STORE.play.line):toBe(1)
            expect(STORE.play.wait):toBeNil()
            expect(STORE.play.held):toBeNil()
            expect(#calls):toBe(1)
        end)
        VD.restart_timers = restart
        if not ok then error(err, 0) end
    end)

    case("トークから演劇へ確定すると、演劇が始まった知らせを送る", function()
        local got = {}
        PLAY.on_stage_start(function(here) got[#got + 1] = here.global end)
        local script = first(gen("ply24_始_1", "演劇", function(act)
            say(act, SAKURA, "あ。")
            say(act, UNYU, "う。")
        end))
        exit(res(script))
        expect(got):toEqual({ "ply24_始_1" })
        local script2 = first(gen("ply24_始_2", "演劇", function(act)
            say(act, SAKURA, "い。")
            say(act, UNYU, "え。")
        end))
        exit(res(script2))
        expect(got):toEqual({ "ply24_始_1" })
    end)

    case("続きがエラーで止まったら、待ちと控えを捨て、その act の枠を止める", function()
        local EVENT = require("pasta.shiori.event")
        STORE.play.mode = "演劇"
        STORE.play.wait = { id = "7", kind = "click" }
        local script, act = first(gen("ply24_誤_1", "演劇", function(a)
            say(a, SAKURA, "あ。")
            say(a, UNYU, "う。")
        end))
        local co = SCENE.wrap(function(a)
            say(a, SAKURA, "い。")
            error("boom")
        end)
        local ok = EVENT.drive(co, act, act)
        expect(ok):toBe(false)
        expect(STORE.play.wait):toBeNil()
        expect(act._play_driven):toBeNil()
        exit(res(script))
        expect(STORE.play.wait):toBeNil()
        expect(STORE.play.here):toBeNil()
        STORE.co_scene = nil
    end)
end)

describe("pasta.play - 既読と既読スキップ", function()
    local CUE_STATE = require("pasta.cue_state")
    local SAVE = require("pasta.save")
    local REQ = { method = "get", id = "OnTest" }
    local MODE = "既読スキップモード"

    local function exit(script)
        local response = "SHIORI/3.0 200 OK\r\nCharset: UTF-8\r\nValue: " .. script .. "\r\n\r\n"
        CUE_STATE.commit_returned(REQ, response)
        PILLAR.commit_returned(REQ, response)
        PLAY.commit_returned(REQ, response)
    end

    -- 1 本ずつ返して確定しながら、終わりまで走らせる
    local function play_all(fn)
        local act = SHIORI_ACT.new({})
        PLAY.drive(act)
        local co = SCENE.wrap(fn)
        local outs = {}
        local ok, v = coroutine.resume(co, act)
        while true do
            if not ok then error(v, 0) end
            if v ~= nil then
                outs[#outs + 1] = v
                exit(v)
            end
            if coroutine.status(co) == "dead" then break end
            ok, v = coroutine.resume(co)
        end
        return outs
    end

    -- 登録名 reg・書いた名前 written・ローカル（local_key と書いた名前）のシーン
    local function scene(reg, written, mode, body, local_key, local_name)
        local SCN = SCENE.create_global_table(reg)
        local key = local_key or "__start__"
        local fn = function(act)
            act:init_scene(SCN, written, local_name, key, {}, nil)
            return body(act)
        end
        SCENE.register(reg, key, fn)
        SCENE.set_attrs(SCN, "__start__", { { key = "再生モード", value = mode } })
        return fn
    end

    local function two_lines(act)
        say(act, SAKURA, "あ。")
        say(act, UNYU, "う。")
    end

    local function read_case(name, fn)
        case(name, function()
            SAVE.pasta_read = nil
            SAVE[MODE] = nil
            local ok, err = pcall(fn)
            SAVE.pasta_read = nil
            SAVE[MODE] = nil
            if not ok then error(err, 0) end
        end)
    end

    read_case("演劇のクリック待ちを返すと既読に印し、2 回目の同じ行は既読スキップの形になる", function()
        local fn = scene("ply25_既_1", "ply25_既", "演劇", two_lines)
        local first = play_all(fn)
        expect(first[1]):toBe("\\p[0]あ。" .. tail(1))
        expect(SAVE.pasta_read["ply25_既"]):toEqual({ ["1"] = true, ["2"] = true })
        SAVE[MODE] = "入"
        local again = play_all(fn)
        expect(again):toEqual({
            "\\_q\\p[0]あ。\\![raise,OnPlayNext,3]\\e",
            "\\_q\\p[1]う。\\![raise,OnPlayNext,4]\\e",
        })
        expect(SAVE[MODE]):toBe("入")
    end)

    read_case("既読スキップモードが切なら、既読でもふつうの形", function()
        local fn = scene("ply25_切_1", "ply25_切", "演劇", two_lines)
        play_all(fn)
        local again = play_all(fn)
        expect(again[1]):toBe("\\p[0]あ。" .. tail(3))
    end)

    read_case("未読の 1 本はふつうの形で、確定で既読スキップモードを切にする", function()
        local fn = scene("ply25_未_1", "ply25_未", "演劇", two_lines)
        SAVE.pasta_read = { ["ply25_未"] = { ["1"] = true } }
        SAVE[MODE] = "入"
        local outs = play_all(fn)
        expect(outs[1]):toBe("\\_q\\p[0]あ。\\![raise,OnPlayNext,1]\\e")
        expect(outs[2]):toBe("\\p[1]う。" .. tail(2))
        expect(SAVE[MODE]):toBe("切")
        expect(SAVE.pasta_read["ply25_未"]["2"]):toBe(true)
    end)

    read_case("選択肢を待つ 1 本はふつうの形で、確定で既読スキップモードを切にせず、既読にしない", function()
        local fn = scene("ply25_選_1", "ply25_選", "演劇", function(act)
            say(act, SAKURA, "どっち？")
            act:choice("はい", "Yes")
        end)
        SAVE.pasta_read = { ["ply25_選"] = { ["1"] = true } }
        SAVE[MODE] = "入"
        local outs = play_all(fn)
        expect(outs[1]:find("\\_q", 1, true)):toBeNil()
        expect(SAVE[MODE]):toBe("入")
        expect(SAVE.pasta_read["ply25_選"]):toEqual({ ["1"] = true })
    end)

    read_case("設定の 1 本は既読スキップにも既読にもしない", function()
        local fn = scene("ply25_設_1", "ply25_設", "設定", two_lines)
        SAVE.pasta_read = { ["ply25_設"] = { ["1"] = true } }
        SAVE[MODE] = "入"
        local outs = play_all(fn)
        expect(outs[1]:find("\\_q", 1, true)):toBeNil()
        expect(SAVE.pasta_read["ply25_設"]):toEqual({ ["1"] = true })
        expect(SAVE[MODE]):toBe("入")
    end)

    read_case("同名のシーンは同じ書いた名前で数え、ローカルは ・ で続けた名前で数える", function()
        play_all(scene("ply25_同_1", "ply25_同", "演劇", two_lines))
        SAVE[MODE] = "入"
        local outs = play_all(scene("ply25_同_2", "ply25_同", "演劇", two_lines))
        expect(outs[1]:sub(1, 3)):toBe("\\_q")
        play_all(scene("ply25_局_1", "ply25_局", "演劇", two_lines, "ply25_局_1_ロ_1", "ロ"))
        expect(SAVE.pasta_read["ply25_局・ロ"]):toEqual({ ["1"] = true, ["2"] = true })
    end)
end)

describe("pasta.play - 1 本の始まりの知らせと控えの運び", function()
    local CUE_STATE = require("pasta.cue_state")
    local SAVE = require("pasta.save")
    local REQ = { method = "get", id = "OnTest" }
    local OPEN = "\\![parallel,1]"

    local function res(script)
        return "SHIORI/3.0 200 OK\r\nCharset: UTF-8\r\nValue: " .. script .. "\r\n\r\n"
    end

    local function exit(response)
        CUE_STATE.commit_returned(REQ, response)
        PILLAR.commit_returned(REQ, response)
        PLAY.commit_returned(REQ, response)
    end

    -- 受け手は 1 回だけ登録し、ケースごとに中身を差し替える
    local receiver
    local registered = false
    local function on_line_start(fn)
        if not registered then
            PLAY.on_line_start(function(act, p) if receiver then receiver(act, p) end end)
            registered = true
        end
        receiver = fn
    end

    -- 受け手が、その 1 本の N 行目を控えとして置く
    local function place_line()
        on_line_start(function(_, p) p.checkpoint = { line = p.line } end)
    end

    local function cp_case(name, fn)
        case(name, function()
            local ok, err = pcall(fn)
            receiver = nil
            if not ok then error(err, 0) end
        end)
    end

    local function start(fn)
        local act = SHIORI_ACT.new({})
        PLAY.drive(act)
        local co = SCENE.wrap(fn)
        local ok, v = coroutine.resume(co, act)
        if not ok then error(v, 0) end
        return v, act, co
    end

    local function two_lines(act)
        say(act, SAKURA, "あ。")
        say(act, UNYU, "う。")
    end

    cp_case("知らせは新しい 1 本ごとに 1 回来て、パラレルで前の 1 本に続く行では来ない", function()
        local lines = {}
        on_line_start(function(act, p)
            expect(act._play_pending):toBe(p)
            lines[#lines + 1] = p.line
        end)
        run(gen("ply26_知_1", "演劇", function(act)
            act:line()
            act:talk(SAKURA, OPEN .. "\\s[5]ピカ")
            say(act, UNYU, "う。")
            say(act, SAKURA, "え。")
        end))
        expect(lines):toEqual({ 1, 3 })
    end)

    cp_case("受け手の失敗は警告にして、1 本は今のまま組む", function()
        on_line_start(function() error("boom") end)
        local outs = run(gen("ply26_失_1", "演劇", two_lines))
        expect(outs):toEqual({ "\\p[0]あ。" .. tail(1), "\\p[1]う。" .. tail(2) })
    end)

    cp_case("置いた控えは、返した 1 本の確定でだけ STORE.play.checkpoint に入る", function()
        place_line()
        local script, _, co = start(gen("ply26_確_1", "演劇", two_lines))
        expect(STORE.play.checkpoint):toBeNil()
        exit(res(script))
        expect(STORE.play.checkpoint):toEqual({ line = 1 })
        local ok, second = coroutine.resume(co)
        expect(ok):toBe(true)
        -- 次の 1 本の控えは、その 1 本を返すまで入らない
        expect(STORE.play.checkpoint):toEqual({ line = 1 })
        exit(res(second))
        expect(STORE.play.checkpoint):toEqual({ line = 2 })
    end)

    cp_case("トークから演劇へ入った 1 本が控えを持たなければ、前の演劇の控えは消える", function()
        STORE.play.mode = PLAY.MODE.TALK
        STORE.play.checkpoint = { line = 9 }
        on_line_start(function(_, p) p.checkpoint = nil end)
        local script = start(gen("ply26_始_1", "演劇", two_lines))
        exit(res(script))
        expect(STORE.play.checkpoint):toBeNil()
    end)

    cp_case("返さなかった 1 本の控えは確定しない", function()
        place_line()
        start(gen("ply26_捨_1", "演劇", two_lines))
        exit(res("\\0別の字\\e"))
        expect(STORE.play.checkpoint):toBeNil()
    end)

    cp_case("エラーで止まった続きの 1 本は確定せず、確定した控えは残る", function()
        place_line()
        local kept = { line = 9 }
        STORE.play.checkpoint = kept
        local script, act = start(gen("ply26_誤_1", "演劇", two_lines))
        PLAY.abort(act)
        exit(res(script))
        expect(STORE.play.checkpoint):toBe(kept)
    end)

    for _, mode in ipairs({ "設定", "トーク" }) do
        cp_case(mode .. "の 1 本は、控えを持っていても書かない", function()
            place_line()
            local outs = run(gen("ply26_走_" .. mode, mode, two_lines))
            for _, script in ipairs(outs) do exit(res(script)) end
            expect(STORE.play.checkpoint):toBeNil()
        end)
    end

    cp_case("出し直しの 1 本は確定した控えを書き換えない", function()
        place_line()
        local script = start(gen("ply26_出_1", "演劇", two_lines))
        exit(res(script))
        local kept = { line = 9 }
        STORE.play.checkpoint = kept
        local again = FRAME.reshow(STORE.play.wait, REQ)
        exit(res(again))
        expect(STORE.play.wait.id):toBe("2")
        expect(STORE.play.checkpoint):toBe(kept)
    end)

    cp_case("戻る時の 1 本目は中身が空でも続きのイベントを付けて返し、確定で控えを置き、既読にしない", function()
        local saved_read, saved_mode = SAVE.pasta_read, SAVE["既読スキップモード"]
        local ok, err = pcall(function()
            SAVE.pasta_read = nil
            SAVE["既読スキップモード"] = "入"
            local cp = { line = 3 }
            local here = { global = "ply26_戻_1", local_key = "__start__", scene_name = "ply26_戻" }
            local script = FRAME.return_script(SHIORI_ACT.new({}), {}, here, 3, cp)
            expect(script):toBe("\\![raise,OnPlayNext,1]\\e")
            exit(res(script))
            expect(STORE.play.checkpoint):toBe(cp)
            expect(STORE.play.mode):toBe("演劇")
            expect(STORE.play.line):toBe(3)
            expect(STORE.play.wait.id):toBe("1")
            expect(SAVE.pasta_read):toBeNil()
            expect(SAVE["既読スキップモード"]):toBe("入")
        end)
        SAVE.pasta_read, SAVE["既読スキップモード"] = saved_read, saved_mode
        if not ok then error(err, 0) end
    end)
end)
