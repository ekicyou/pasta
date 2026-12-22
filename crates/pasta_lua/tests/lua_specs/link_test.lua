-- act:link（台詞の中のリンク）のトークン・失敗・出力のテスト
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

local RELOAD = { "pasta.word", "pasta.actor", "pasta.act", "pasta.shiori.act" }

--- 警告の記録と検索の代役を差し込み、読み直した act で body を実行して、元へ戻す
--- @param body fun(act: table, sakura: table, warns: string[])
--- @param search table|nil @pasta_search の代役
local function with_act(body, search)
    local swapped = { "@pasta_log", "@pasta_search", unpack(RELOAD) }
    local saved = {}
    for _, name in ipairs(swapped) do
        saved[name] = package.loaded[name]
        package.loaded[name] = nil
    end
    local warns = {}
    local noop = function() end
    package.loaded["@pasta_log"] = {
        trace = noop,
        debug = noop,
        info = noop,
        warn = function(msg) table.insert(warns, msg) end,
        error = noop,
    }
    package.loaded["@pasta_search"] = search or {
        search_word = function() return nil end,
        search_scene = function() return nil end,
    }
    local ok, err = pcall(function()
        local sakura = { name = "さくら", spot = 0 }
        body(require("pasta.shiori.act").new({ ["さくら"] = sakura }), sakura, warns)
    end)
    for _, name in ipairs(swapped) do
        package.loaded[name] = saved[name]
    end
    if not ok then error(err, 0) end
end

describe("act:link のトークン", function()
    test("表示・登録名・引数を持つ台詞を 1 つ積み、choice は積まない", function()
        with_act(function(act, sakura)
            local args = { "引数" }
            act:init_scene({ __global_name__ = "メイン_1" }, "メイン", nil, nil, args)
            expect(act:link(sakura, "散歩", "お散歩")):toBe(act)
            expect(#act.token):toBe(1)
            local t = act.token[1]
            expect(t.type):toBe("talk")
            expect(t.actor):toBe(sakura)
            expect(t.text):toBe("お散歩")
            expect(t.seams):toBe(nil)
            expect(t.link.target):toBe("散歩")
            expect(t.link.scope):toBe("メイン_1")
            expect(t.link.args):toBe(args)
        end)
    end)

    test("表示を省くと飛び先の名前になり、シーンの外では登録名を持たない", function()
        with_act(function(act, sakura)
            act:link(sakura, "散歩")
            expect(act.token[1].text):toBe("散歩")
            expect(act.token[1].link.scope):toBe(nil)
        end)
    end)

    test("話し手の口からも同じに積む", function()
        with_act(function(act, sakura)
            act:actor_proxy("さくら"):link("散歩", "お散歩")
            act:actor_proxy("さくら"):link("買い物")
            expect(#act.token):toBe(2)
            expect(act.token[1].actor):toBe(sakura)
            expect(act.token[1].text):toBe("お散歩")
            expect(act.token[1].link.target):toBe("散歩")
            expect(act.token[2].text):toBe("買い物")
        end)
    end)

    test("文字列でない表示は talk と同じに字にする", function()
        with_act(function(act, sakura, warns)
            act:link(sakura, "散歩", 5)
            expect(act.token[1].text):toBe("5")
            act:link(sakura, "散歩", {})
            expect(#act.token):toBe(2)
            expect(act.token[2].type):toBe("raw_script")
            expect(#warns):toBe(1)
        end)
    end)

    test("行の頭の印は最初のリンクに付く", function()
        with_act(function(act, sakura)
            act:line()
            act:link(sakura, "散歩")
            act:link(sakura, "買い物")
            expect(act.token[1].seams[1]):toBe(1)
            expect(act.token[2].seams):toBe(nil)
        end)
    end)

    test("空の表示は何も積まず、行の頭の印を次の台詞へ残す", function()
        with_act(function(act, sakura)
            act:line()
            act:link(sakura, "散歩", "")
            act:link(sakura, "散歩", function() return { { "" } } end)
            expect(#act.token):toBe(0)
            act:talk(sakura, "次")
            expect(act.token[1].seams[1]):toBe(1)
        end)
    end)
end)

describe("act:link の表示の関数", function()
    test("部品をつないで字にする", function()
        with_act(function(act, sakura)
            act:link(sakura, "散歩", function() return { { "公園", "場所" }, { "へ" } } end)
            expect(act.token[1].text):toBe("公園へ")
        end)
    end)

    test("値の無い変数は選択肢と同じ表記と警告になる", function()
        with_act(function(act, sakura, warns)
            local function display() return { { nil, "場所" }, { "へ" } } end
            act:choice("散歩", display)
            act:link(sakura, "散歩", display)
            expect(#act.token):toBe(4)
            expect(act.token[3].type):toBe("raw_script")
            expect(act.token[3].text):toBe(act.token[1].text)
            expect(act.token[4].text):toBe("へ")
            expect(act.token[4].text):toBe(act.token[2].display)
            expect(#warns):toBe(2)
            expect(warns[2]):toBe(warns[1])
        end)
    end)
end)

describe("act:link の飛び先のエラー", function()
    test("空でない文字列でなければ、呼んだ行を示して止める", function()
        with_act(function(act, sakura)
            local proxy = act:actor_proxy("さくら")
            for _, bad in ipairs({ false, "", {}, 5 }) do
                local target = bad or nil
                for _, call in ipairs({
                    function() act:link(sakura, target, "表示") end,
                    function() proxy:link(target, "表示") end,
                }) do
                    local ok, err = pcall(call)
                    expect(ok):toBe(false)
                    expect(err:match("link_test%.lua:%d+: act:link: target") ~= nil):toBe(true)
                end
            end
            expect(#act.token):toBe(0)
        end)
    end)

    test("グローバルの単語 link があっても ＠link は act:link に届いてエラーになる", function()
        local search = {
            search_word = function(_, key, scope)
                if key == "link" and scope == nil then return "単語の値" end
                return nil
            end,
        }
        with_act(function(act)
            for _, speaker in ipairs({ act, act:actor_proxy("さくら") }) do
                local ok, err = pcall(speaker.word, speaker, "link")
                expect(ok):toBe(false)
                expect(tostring(err):find("act:link: target", 1, true) ~= nil):toBe(true)
            end
        end, search)
    end)
end)

describe("act:link の出力", function()
    local function output(emit)
        local result
        with_act(function(act, sakura)
            act:init_scene({ __global_name__ = "メイン_1" })
            act:line()
            act:talk(sakura, "今日は")
            emit(act, sakura)
            act:talk(sakura, "へ行こう。")
            result = act:build()
        end)
        return result
    end

    test("アンカーになり、アンカーのほかは同じ字の台詞と同じになる", function()
        local link = output(function(act, sakura) act:link(sakura, "散歩", "公園") end)
        local talk = output(function(act, sakura) act:talk(sakura, "公園") end)
        local open = "\\_a[散歩,メイン_1]"
        local from, to = link:find(open, 1, true)
        expect(from ~= nil):toBe(true)
        local rest = link:sub(to + 1)
        local close = rest:find("\\_a", 1, true)
        expect(rest:sub(1, close - 1):find("公", 1, true) ~= nil):toBe(true)
        expect(link:sub(1, from - 1) .. rest:sub(1, close - 1) .. rest:sub(close + 3)):toBe(talk)
    end)
end)
