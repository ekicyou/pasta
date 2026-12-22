-- pasta.play_frame 1 本の枠（頭と末尾）の SSP の形・時間・設定・既読スキップ・パラレルの印・口のテスト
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
local SHIORI_ACT = require("pasta.shiori.act")
local FRAME = require("pasta.play_frame")

-- 待ちを入れないアクター
local SAKURA = { name = "さくら", spot = 0, script_wait_period = 50 }
-- 句読点の後と行末に待ちが入るアクター
local WAITER = { name = "さくら", spot = 0, script_wait_period = 1000, script_wait_period_eol = 1000 }

local TAIL = "\\x\\![raise,OnPlayNext,1]\\e"

local function case(name, fn)
    test(name, function()
        FRAME._reset()
        STORE.reset()
        STORE.actor_spots = { ["さくら"] = 0 }
        local save = require("pasta.save")
        local saved_mode, saved_ms = save["クリック待ちモード"], save["クリック待ち時間"]
        local ok, err = pcall(fn, save)
        save["クリック待ちモード"], save["クリック待ち時間"] = saved_mode, saved_ms
        FRAME._reset()
        STORE.reset()
        if not ok then error(err, 0) end
    end)
end

local function unit(mode, extra)
    local u = { mode = mode, here = { global = "g_1", local_key = "__start__", scene_name = "g" }, line = 3 }
    for k, v in pairs(extra or {}) do u[k] = v end
    return u
end

-- fill(act) で積み、u を枠の元にして組み立てる
local function build(u, fill, actor)
    local act = SHIORI_ACT.new({})
    act:talk(actor or SAKURA, actor and "あ。い。" or "あ。")
    if fill then fill(act) end
    act._play_unit = u
    return act:build(), act
end

local function has(s, part)
    return s:find(part, 1, true) ~= nil
end

local function count(s, part)
    local n, pos = 0, 1
    while true do
        local i = s:find(part, pos, true)
        if not i then return n end
        n, pos = n + 1, i + #part
    end
end

local function ends_with(s, part)
    return s:sub(-#part) == part
end

describe("pasta.play_frame - トークの枠", function()
    case("枠が無ければ字は変わらない", function()
        local plain = build(nil)
        expect(plain):toBe("\\p[0]あ。\\e")
    end)

    case("トークの枠は字を足さず、自動の待ちも止めない", function()
        local plain = build(nil, nil, WAITER)
        local talk = build(unit("トーク", { form = "read_skip" }), nil, WAITER)
        expect(talk):toBe(plain)
        expect(count(talk, "\\_w[")):toBe(2)
    end)

    case("トークでは ！クリック待ち の印でタグを出さない", function()
        local out = build(unit("トーク"), function(act) act:cue("クリック待ち", nil, { n = 1, "3000" }) end)
        expect(out):toBe("\\p[0]あ。\\e")
    end)

    case("トークでは頭の口を呼ばない", function()
        local called = false
        FRAME.on_head(function() called = true end)
        build(unit("トーク"))
        expect(called):toBe(false)
    end)
end)

describe("pasta.play_frame - 演劇の形", function()
    case("クリック待ちの末尾は \\e の手前に \\x\\![raise,OnPlayNext,ID]", function()
        local out = build(unit("演劇"))
        expect(out):toBe("\\p[0]あ。" .. TAIL)
        expect(count(out, "\\x")):toBe(1)
    end)

    case("行末の待ちは末尾の \\x より前", function()
        local out = build(unit("演劇"), nil, WAITER)
        expect(out:match("^\\p%[0%]あ。\\_w%[%d+%]い。\\_w%[%d+%]\\x\\!%[raise,OnPlayNext,1%]\\e$") ~= nil):toBe(true)
    end)

    case("！クリック待ち（ミリ秒）の時間付きの形", function()
        local out = build(unit("演劇"), function(act) act:cue("クリック待ち", nil, { n = 1, "3000" }) end)
        expect(out):toBe("\\p[0]あ。\\![timerraise,3000,1,OnPlayNext,1]\\x"
            .. "\\![timerraise,0,1,OnPlayNext]\\![raise,OnPlayNext,1]\\e")
    end)

    case("シーンの最後の 1 本の時間付きは、\\x の代わりに時間の待ち", function()
        local fill = function(act) act:cue("クリック待ち", nil, { n = 1, "3000" }) end
        expect(build(unit("演劇", { last = true }), fill)):toBe("\\p[0]あ。\\_w[3000]\\![raise,OnPlayNext,1]\\e")
        expect(build(unit("設定", { last = true }), fill))
            :toBe("\\__v[disable]\\p[0]あ。\\__v\\_w[3000]\\![raise,OnPlayNext,2]\\e")
        expect(build(unit("演劇", { last = true }))):toBe("\\p[0]あ。\\x\\![raise,OnPlayNext,3]\\e")
    end)

    case("クリック待ちモードがオートならオートの時間で同じ形", function(save)
        save["クリック待ちモード"] = "オート"
        save["クリック待ち時間"] = 2000
        local out = build(unit("演劇"))
        expect(ends_with(out, "\\![timerraise,2000,1,OnPlayNext,1]\\x"
            .. "\\![timerraise,0,1,OnPlayNext]\\![raise,OnPlayNext,1]\\e")):toBe(true)
    end)

    case("オートでも印の時間が勝つ", function(save)
        save["クリック待ちモード"] = "オート"
        save["クリック待ち時間"] = 2000
        local out = build(unit("演劇"), function(act) act:cue("クリック待ち", nil, { n = 1, "500" }) end)
        expect(has(out, "\\![timerraise,500,1,OnPlayNext,1]")):toBe(true)
        expect(has(out, "2000")):toBe(false)
    end)

    case("引数の無い ！クリック待ち はオートでも押されるまで待つ", function(save)
        save["クリック待ちモード"] = "オート"
        save["クリック待ち時間"] = 2000
        local out = build(unit("演劇"), function(act) act:cue("クリック待ち", nil, { n = 0 }) end)
        expect(out):toBe("\\p[0]あ。" .. TAIL)
    end)

    case("選択肢待ちは \\x も raise も付けず、オートでも時間を付けない", function(save)
        save["クリック待ちモード"] = "オート"
        save["クリック待ち時間"] = 2000
        local out = build(unit("演劇"), function(a) a:choice("はい", "Yes") end)
        expect(has(out, "\\x")):toBe(false)
        expect(has(out, "OnPlayNext")):toBe(false)
        expect(ends_with(out, "]\\e")):toBe(true)
    end)

    case("待たない 1 本は末尾を付けない", function()
        local out = build(unit("演劇", { kind = "none" }))
        expect(out):toBe("\\p[0]あ。\\e")
    end)

    case("ID は 1 本ごとに違う", function()
        local a = build(unit("演劇"))
        local b = build(unit("演劇"))
        expect(ends_with(a, "\\![raise,OnPlayNext,1]\\e")):toBe(true)
        expect(ends_with(b, "\\![raise,OnPlayNext,2]\\e")):toBe(true)
    end)

    case("枠は 1 回の組み立てで使い切る（次の組み立ては枠なし）", function()
        local act = SHIORI_ACT.new({})
        act:talk(SAKURA, "あ。")
        act._play_unit = unit("演劇")
        act:build()
        act:talk(SAKURA, "い。")
        expect(act:build()):toBe("\\p[0]い。\\e")
    end)
end)

describe("pasta.play_frame - 設定の形", function()
    case("設定のクリック待ちは \\__v[disable] の区間で、\\__v で閉じてから末尾", function()
        local out = build(unit("設定"))
        expect(out):toBe("\\__v[disable]\\p[0]あ。\\__v" .. TAIL)
    end)

    case("設定の時間付きも演劇と同じ形", function()
        local out = build(unit("設定"), function(act) act:cue("クリック待ち", nil, { n = 1, "3000" }) end)
        expect(out):toBe("\\__v[disable]\\p[0]あ。\\__v\\![timerraise,3000,1,OnPlayNext,1]\\x"
            .. "\\![timerraise,0,1,OnPlayNext]\\![raise,OnPlayNext,1]\\e")
    end)

    case("設定の選択肢待ちと待たない 1 本は区間だけ", function()
        local choice = build(unit("設定"), function(a) a:choice("はい", "Yes") end)
        expect(choice:sub(1, 14)):toBe("\\__v[disable]\\")
        expect(ends_with(choice, "]\\__v\\e")):toBe(true)
        expect(has(choice, "\\x")):toBe(false)
        expect(build(unit("設定", { kind = "none" }))):toBe("\\__v[disable]\\p[0]あ。\\__v\\e")
    end)

    case("設定では既読スキップの形にしない", function()
        local out = build(unit("設定", { form = "read_skip" }))
        expect(out):toBe("\\__v[disable]\\p[0]あ。\\__v" .. TAIL)
    end)
end)

describe("pasta.play_frame - 既読スキップの形", function()
    case("頭に \\_q、末尾は raise だけ、自動の待ちも瞬間の命令も出さない", function()
        local out = build(unit("演劇", { form = "read_skip" }), function(act)
            act:cue("効果音", nil, { n = 1, "se.ogg" })
        end, WAITER)
        expect(out):toBe("\\_q\\p[0]あ。い。\\![raise,OnPlayNext,1]\\e")
    end)

    case("選択肢待ちの 1 本はふつうの形", function()
        local out = build(unit("演劇", { form = "read_skip" }), function(a) a:choice("はい", "Yes") end)
        expect(has(out, "\\_q")):toBe(false)
    end)
end)

describe("pasta.play_frame - 出し直しの形", function()
    case("頭に \\_q\\__v[disable]、末尾は \\__v とクリック待ち、自動の待ちも瞬間の命令も出さない", function()
        local out = build(unit("演劇", { kind = "click", form = "again" }), function(act)
            act:cue("効果音", nil, { n = 1, "se.ogg" })
        end, WAITER)
        expect(out):toBe("\\_q\\__v[disable]\\p[0]あ。い。\\__v" .. TAIL)
    end)

    case("設定の出し直しも \\__v[disable] は 1 つ", function()
        local out = build(unit("設定", { kind = "click", form = "again" }))
        expect(out):toBe("\\_q\\__v[disable]\\p[0]あ。\\__v" .. TAIL)
    end)

    case("選択肢待ちの出し直しは、選択肢を付けて末尾に待ちを足さない", function()
        local out = build(unit("演劇", { kind = "choice", form = "again" }), function(a) a:choice("はい", "Yes") end)
        expect(out:sub(1, 17)):toBe("\\_q\\__v[disable]\\")
        expect(has(out, "\\q[")):toBe(true)
        expect(has(out, "\\x")):toBe(false)
        expect(ends_with(out, "]\\__v\\e")):toBe(true)
    end)

    case("出し直しの 1 本にも頭の口が渡る", function()
        FRAME.on_head(function(_, frame) frame.head[#frame.head + 1] = "<M" .. frame.form .. ">" end)
        local out = build(unit("演劇", { kind = "click", form = "again" }))
        expect(out):toBe("\\_q\\__v[disable]<Magain>\\p[0]あ。\\__v" .. TAIL)
    end)
end)

describe("pasta.play_frame - パラレルの印", function()
    local OPEN = "\\![parallel,1]"

    case("has_parallel は from から後ろの talk と sakura_script の本文を見る", function()
        local tokens = {
            { type = "talk", text = OPEN .. "\\s[5]" },
            { type = "talk", text = "x" },
            { type = "sakura_script", text = "\\![parallel]" },
        }
        expect(FRAME.has_parallel(tokens, 1)):toBe(true)
        expect(FRAME.has_parallel(tokens, 2)):toBe(false)
        expect(FRAME.has_parallel({ { type = "raw_script", text = OPEN } }, 1)):toBe(false)
    end)

    case("strip_parallel は開く印と閉じる印を消し、元の列を変えない", function()
        local tokens = { { type = "talk", text = "a" .. OPEN .. "\\s[1]b\\s[2]\\![parallel,0]c" } }
        local out = FRAME.strip_parallel(tokens, false)
        expect(out[1].text):toBe("a\\s[1]b\\s[2]c")
        expect(tokens[1].text):toBe("a" .. OPEN .. "\\s[1]b\\s[2]\\![parallel,0]c")
    end)

    case("collapse は区間を中の最後の表情だけにする（閉じる印が無ければ本文の終わりまで）", function()
        local out = FRAME.strip_parallel({
            { type = "talk", text = "a" .. OPEN .. "\\s[1]ピカ\\s2ッ" },
            { type = "sakura_script", text = OPEN .. "\\s[3]x\\s[4]\\![parallel,0]y" },
            { type = "talk", text = OPEN .. "字だけ" },
            { type = "actor", tokens = { { type = "talk", text = OPEN .. "\\s[7]z" } } },
        }, true)
        expect(out[1].text):toBe("a\\s2")
        expect(out[2].text):toBe("\\s[4]y")
        expect(out[3].text):toBe("")
        expect(out[4].tokens[1].text):toBe("\\s[7]")
    end)

    case("\\\\ の後ろの ![parallel,1] は字で、印に数えない", function()
        local text = "\\_a[用語]\\\\![parallel,1]\\_a"
        local tokens = { { type = "talk", text = text } }
        expect(FRAME.has_parallel(tokens, 1)):toBe(false)
        expect(FRAME.strip_parallel(tokens, false)[1].text):toBe(text)
        expect(FRAME.strip_parallel(tokens, true)[1].text):toBe(text)
        -- 字の円記号 1 つと本物の印
        expect(FRAME.strip_parallel({ { type = "talk", text = "\\\\" .. OPEN .. "x" } }, false)[1].text):toBe("\\\\x")
        -- 区間の中の字は、閉じる印にも表情にも数えない
        local section = OPEN .. "\\s[1]\\\\![parallel,0]\\\\s[2]\\![parallel,0]y"
        expect(FRAME.strip_parallel({ { type = "talk", text = section } }, true)[1].text):toBe("\\s[1]y")
    end)

    case("演劇の 1 本では印を出さない", function()
        local act = SHIORI_ACT.new({})
        act:talk(SAKURA, OPEN .. "\\s[5]")
        act:talk(SAKURA, "あ。")
        act._play_unit = unit("演劇")
        local out = act:build()
        expect(has(out, "parallel")):toBe(false)
        expect(has(out, "\\s[5]")):toBe(true)
    end)

    case("既読スキップの 1 本では区間を最後の表情だけにする", function()
        local act = SHIORI_ACT.new({})
        act:talk(SAKURA, OPEN .. "\\s[5]ピカ\\s[6]")
        act:talk(SAKURA, "あ。")
        act._play_unit = unit("演劇", { form = "read_skip" })
        local out = act:build()
        expect(has(out, "parallel")):toBe(false)
        expect(has(out, "ピカ")):toBe(false)
        expect(has(out, "\\s[6]")):toBe(true)
        expect(has(out, "\\s[5]")):toBe(false)
        expect(has(out, "あ。")):toBe(true)
    end)

    case("続く字とまとめる時、区間を単語の終わりで閉じる", function()
        local act = SHIORI_ACT.new({})
        act:talk(SAKURA, OPEN .. "\\s[5]")
        act:talk(SAKURA, "あ。")
        act:talk(SAKURA, "a" .. OPEN .. "b\\![parallel,0]c")
        act:talk(SAKURA, "い。")
        local merged = require("pasta.act").IMPL.build(act)
        expect(merged[1].tokens[1].text):toBe(OPEN .. "\\s[5]\\![parallel,0]あ。a" .. OPEN .. "b\\![parallel,0]cい。")
    end)
end)

describe("pasta.play_frame - 形の差し替えの口と頭の口", function()
    case("末尾の形を差し替えられる（受け手は枠を受ける）", function()
        local seen
        FRAME.define_form("tail", function(frame)
            seen = frame
            return "<TAIL " .. frame.id .. ">", "<HEAD>"
        end)
        local out = build(unit("演劇"))
        expect(out):toBe("<HEAD>\\p[0]あ。<TAIL 1>\\e")
        expect(seen.mode):toBe("演劇")
        expect(seen.kind):toBe("click")
        expect(seen.line):toBe(3)
        expect(seen.here.global):toBe("g_1")
        expect(seen.action):toBe(true)
    end)

    case("既読スキップの形を差し替えられる", function()
        FRAME.define_form("read_skip", function(frame) return "<RS " .. frame.id .. ">", "<Q>" end)
        expect(build(unit("演劇", { form = "read_skip" }))):toBe("<Q>\\p[0]あ。<RS 1>\\e")
    end)

    case("進めるの形は既定で空、差し替えられる", function()
        local frame = { mode = "演劇", kind = "click", form = "normal", head = {} }
        expect(FRAME.form("advance", frame)):toBe("")
        FRAME.define_form("advance", function() return "<ADV>" end)
        expect(FRAME.form("advance", frame)):toBe("<ADV>")
    end)

    case("形の受け手のエラーはログに出して既定の形で進む", function()
        local warned = {}
        local saved_log = package.loaded["@pasta_log"]
        package.loaded["@pasta_log"] = setmetatable({ warn = function(m) warned[#warned + 1] = m end },
            { __index = saved_log })
        FRAME.define_form("tail", function() error("boom") end)
        local ok, out = pcall(build, unit("演劇"))
        package.loaded["@pasta_log"] = saved_log
        expect(ok):toBe(true)
        expect(out):toBe("\\p[0]あ。" .. TAIL)
        expect(#warned):toBe(1)
    end)

    case("頭の口の中身はふつうと既読スキップの 1 本に同じに渡り、設定の 1 本には渡らない", function()
        FRAME.on_head(function(_, frame) frame.head[#frame.head + 1] = "<M" .. frame.line .. ">" end)
        expect(build(unit("演劇"))):toBe("<M3>\\p[0]あ。" .. TAIL)
        expect(build(unit("演劇", { form = "read_skip" }))):toBe("\\_q<M3>\\p[0]あ。\\![raise,OnPlayNext,2]\\e")
        expect(build(unit("設定"))):toBe("\\__v[disable]\\p[0]あ。\\__v\\x\\![raise,OnPlayNext,3]\\e")
    end)

    case("頭の口のエラーはログに出して進む", function()
        local warned = 0
        local saved_log = package.loaded["@pasta_log"]
        package.loaded["@pasta_log"] = setmetatable({ warn = function() warned = warned + 1 end },
            { __index = saved_log })
        FRAME.on_head(function() error("boom") end)
        FRAME.on_head(function(_, frame) frame.head[#frame.head + 1] = "<OK>" end)
        local ok, out = pcall(build, unit("演劇"))
        package.loaded["@pasta_log"] = saved_log
        expect(ok):toBe(true)
        expect(out):toBe("<OK>\\p[0]あ。" .. TAIL)
        expect(warned):toBe(1)
    end)
end)
