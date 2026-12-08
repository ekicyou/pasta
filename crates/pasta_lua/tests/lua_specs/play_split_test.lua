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
            "\\p[1]う。\\![timerraise,3000,1,OnPlayNext,2]\\x\\![timerraise,0,1,OnPlayNext]\\![raise,OnPlayNext,2]\\e",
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
        expect(frames[2].mode):toBe("設定")
        expect(frames[2].here.global):toBe("ply23_設_1")
        expect(frames[2].line):toBe(1)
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
