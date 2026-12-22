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

local OPEN = "\\_a[散歩,メイン_1]"

local function strip(script)
    return (script:gsub("\\_a%[[^%]]*%]", ""):gsub("\\_a", ""))
end

local function has(script, needle)
    return script:find(needle, 1, true) ~= nil
end

local function utf8_chars(text)
    local out = {}
    for ch in text:gmatch("[%z\1-\127\194-\244][\128-\191]*") do out[#out + 1] = ch end
    return out
end

--- scene が積んだ物を組み立てる。as_link が真なら put はリンクを、偽なら同じ字の台詞を積む
--- @param opts table actor はさくらの設定に足す欄、line_newlines は行の間の改行の幅
--- @param scene fun(act: table, put: fun(actor: table, text: string), sakura: table, unyu: table)
local function render(opts, as_link, scene)
    local script, spoke
    with_act(function(act, sakura)
        for k, v in pairs(opts.actor or {}) do sakura[k] = v end
        if opts.line_newlines then act._line_newlines = opts.line_newlines end
        act:init_scene({ __global_name__ = "メイン_1" })
        scene(act, function(actor, text)
            if as_link then act:link(actor, "散歩", text) else act:talk(actor, text) end
        end, sakura, { name = "うにゅう", spot = 0 })
        script = act:build()
        spoke = act._spoke
    end)
    return script, spoke
end

--- リンクと同じ字の台詞の出力が \_a のほかで一致し、needle が台詞の側に入っていることを確かめる
--- @return string リンクの側の出力
local function expect_same(opts, needle, scene)
    local link, talk = render(opts, true, scene), render(opts, false, scene)
    expect(has(link, OPEN)):toBe(true)
    expect(has(talk, needle)):toBe(true)
    expect(strip(link)):toBe(talk)
    return link
end

describe("リンクの前後の改行", function()
    test("話し手の切り替えの改行は、リンクの前に出る", function()
        local link = expect_same({}, "\\n[150]公園", function(act, put, sakura, unyu)
            act:line()
            act:talk(unyu, "どこ")
            act:line()
            put(sakura, "公園")
            act:talk(sakura, "へ")
        end)
        expect(has(link, "\\n[150]" .. OPEN .. "公園\\_aへ")):toBe(true)
    end)

    test("選択肢の後の改行は、リンクの前に出る", function()
        local link = expect_same({}, "]\\n公園", function(act, put, sakura)
            act:line()
            act:talk(sakura, "どこ")
            act:choice("買い物", "買う")
            act:line()
            put(sakura, "公園")
        end)
        expect(has(link, "]\\n" .. OPEN .. "公園\\_a")):toBe(true)
    end)

    test("行の間の改行は、行の頭・リンクだけの行・リンクの続く行で台詞と揃う", function()
        expect_same({ line_newlines = 1.8 }, "\\n[180]公園へ", function(act, put, sakura)
            act:line()
            act:talk(sakura, "今日は")
            act:line()
            put(sakura, "公園")
            act:talk(sakura, "へ")
        end)
        expect_same({ line_newlines = 1.8 }, "\\n[180]公園\\n[180]次", function(act, put, sakura)
            act:line()
            act:talk(sakura, "今日は")
            act:line()
            put(sakura, "公園")
            act:line()
            act:talk(sakura, "次")
        end)
        expect_same({ line_newlines = 1.8 }, "公園\\n[180]駅前店", function(act, put, sakura)
            act:line()
            put(sakura, "公園")
            act:line()
            put(sakura, "駅前")
            put(sakura, "店")
        end)
    end)

    test("自動の改行は、文のどこをリンクにしても台詞と同じ位置に入る", function()
        local chars = utf8_chars("今日は公園まで、散歩に行こう。")
        local broken_inside = false
        for _, width in ipairs({ 4, 6, 9 }) do
            local opts = { actor = { budoux = { width }, script_wait_normal = 100 } }
            local talk = render(opts, false, function(act, put, sakura)
                act:line()
                put(sakura, table.concat(chars))
            end)
            expect(has(talk, "\\n")):toBe(true)
            for from = 1, #chars do
                for to = from, #chars do
                    local link = render(opts, true, function(act, put, sakura)
                        act:line()
                        act:talk(sakura, table.concat(chars, "", 1, from - 1))
                        put(sakura, table.concat(chars, "", from, to))
                        act:talk(sakura, table.concat(chars, "", to + 1))
                    end)
                    local inside = link:match("\\_a%[[^%]]*%](.-)\\_a")
                    expect(inside ~= nil):toBe(true)
                    broken_inside = broken_inside or has(inside, "\\n")
                    expect(strip(link)):toBe(talk)
                end
            end
        end
        expect(broken_inside):toBe(true)
    end)

    test("続くリンクの境目でも、自動の改行は台詞と揃う", function()
        for _, width in ipairs({ 4, 6, 9 }) do
            expect_same({ actor = { budoux = { width } } }, "\\n", function(act, put, sakura)
                act:line()
                act:talk(sakura, "今日は")
                put(sakura, "公園ま")
                put(sakura, "で散歩")
                act:talk(sakura, "に行こう")
            end)
        end
    end)

    test("手書きの \\_a では、切り替えと選択肢の後と行の間の改行がアンカーの内側に入る", function()
        local function by_hand(act, actor)
            act:line()
            act:sakura_script(actor, "\\_a[ID]")
            act:talk(actor, "公園")
            act:sakura_script(actor, "\\_a")
        end
        local script = render({}, false, function(act, _, sakura, unyu)
            act:line()
            act:talk(unyu, "どこ")
            by_hand(act, sakura)
        end)
        expect(has(script, "\\p[0]\\_a[ID]\\n[150]公園\\_a")):toBe(true)
        script = render({}, false, function(act, _, sakura)
            act:line()
            act:choice("買い物", "買う")
            by_hand(act, sakura)
        end)
        expect(has(script, "]\\_a[ID]\\n公園\\_a")):toBe(true)
        script = render({ line_newlines = 1.8 }, false, function(act, _, sakura)
            act:line()
            act:talk(sakura, "どこ")
            by_hand(act, sakura)
        end)
        expect(has(script, "どこ\\_a[ID]\\n[180]公園\\_a")):toBe(true)
    end)
end)

describe("リンクの前後の待ち", function()
    local WAITS = {
        script_wait_normal = 100,
        script_wait_period = 1000,
        script_wait_comma = 500,
        script_wait_strong = 600,
        script_wait_leader = 200,
        script_wait_normal_eol = 310,
        script_wait_period_eol = 320,
        script_wait_strong_eol = 330,
    }

    test("文字と句読点の待ちは、リンクの中・前・後で台詞と揃う", function()
        for _, c in ipairs({
            { "今日は", "公園", "へ", "園\\_w[50]へ" },
            { "晴れ、", "公園", "へ", "、\\_w[450]公" },
            { "今日は", "公園", "、へ", "、\\_w[450]へ" },
            { "ねえ", "晴れ。公園", "へ", "。\\_w[950]公" },
            { "ねえ", "公園！", "へ", "！\\_w[550]へ" },
            { "ねえ", "公…園", "へ", "…\\_w[150]園" },
        }) do
            expect_same({ actor = WAITS }, c[4], function(act, put, sakura)
                act:line()
                act:talk(sakura, c[1])
                put(sakura, c[2])
                act:talk(sakura, c[3])
            end)
        end
    end)

    test("行末の待ちは、行末のリンクでもその前の行でも台詞と揃う", function()
        for _, c in ipairs({ { "公園", 260 }, { "公園。", 270 }, { "公園！", 280 } }) do
            local wait = "\\_w[" .. c[2] .. "]"
            expect_same({ actor = WAITS, line_newlines = 1.8 }, wait .. "\\n[180]次", function(act, put, sakura)
                act:line()
                act:talk(sakura, "今日は")
                put(sakura, c[1])
                act:line()
                act:talk(sakura, "次")
            end)
            expect_same({ actor = WAITS }, wait .. "\\e", function(act, put, sakura)
                act:line()
                put(sakura, c[1])
            end)
        end
    end)

    test("句読点の並びが境目をまたぐと、待ちが境目の前と後に 1 回ずつ入る", function()
        local actor = { script_wait_strong = 600 }
        local function after(act, put, sakura)
            act:line()
            put(sakura, "なに！")
            act:talk(sakura, "？ねえ")
        end
        expect(has(render({ actor = actor }, false, after), "なに！？\\_w[550]ねえ")):toBe(true)
        expect(has(render({ actor = actor }, true, after),
            OPEN .. "なに！\\_w[550]\\_a？\\_w[550]ねえ")):toBe(true)
        local function before(act, put, sakura)
            act:line()
            act:talk(sakura, "なに！")
            put(sakura, "？ねえ")
        end
        expect(has(render({ actor = actor }, true, before),
            "なに！\\_w[550]" .. OPEN .. "？\\_w[550]ねえ\\_a")):toBe(true)
    end)

    test("行末のリンクの直後に書いた \\_w[…] は、行末の待ちに置き換わらず両方出る", function()
        local function scene(act, put, sakura)
            act:line()
            put(sakura, "公園")
            act:sakura_script(sakura, "\\_w[700]")
        end
        local opts = { actor = { script_wait_normal_eol = 310 } }
        expect(has(render(opts, false, scene), "公園\\_w[700]")):toBe(true)
        expect(has(render(opts, true, scene), OPEN .. "公園\\_w[260]\\_a\\_w[700]")):toBe(true)
    end)
end)

describe("リンクだけの行は台詞の行", function()
    test("後ろの選択肢の前に改行が入り、リンクは選択肢待ちにしない", function()
        local link = expect_same({}, "公園\\n[150]\\![*]\\q[", function(act, put, sakura)
            act:line()
            put(sakura, "公園")
            act:choice("買い物", "買う")
        end)
        expect(has(link, "公園\\_a\\n[150]\\![*]\\q[")):toBe(true)

        local alone = render({}, true, function(act, put, sakura)
            act:line()
            put(sakura, "公園")
        end)
        for _, tag in ipairs({ "\\q", "\\![*]", "choicetimeout", "\\n" }) do
            expect(has(alone, tag)):toBe(false)
        end
    end)

    test("チェイントークの中断の判定で、台詞を出したことになる", function()
        for _, as_link in ipairs({ true, false }) do
            local asked = 0
            local _, spoke = render({}, as_link, function(act, put, sakura)
                act._on_speech = function() asked = asked + 1 end
                act:line()
                put(sakura, "公園")
            end)
            expect(spoke):toBe(true)
            expect(asked):toBe(1)
        end
    end)

    test("1 行ずつの走り方で、台詞の行と同じに区切る", function()
        local PLAY = require("pasta.play")
        local STORE = require("pasta.store")
        local function steps(as_link)
            local outs = {}
            STORE.reset()
            with_act(function(act, sakura)
                act:init_scene({ __global_name__ = "メイン_1" })
                PLAY.drive(act)
                act._play_mode = PLAY.MODE.STAGE
                local co = coroutine.create(function()
                    act:line()
                    act:talk(sakura, "今日は")
                    act:line()
                    if as_link then act:link(sakura, "散歩", "公園") else act:talk(sakura, "公園") end
                    act:line()
                    act:talk(sakura, "次")
                    return PLAY.finish(act)
                end)
                while coroutine.status(co) ~= "dead" do
                    local ok, script = coroutine.resume(co)
                    if not ok then error(script, 0) end
                    outs[#outs + 1] = script
                end
            end)
            STORE.reset()
            return outs
        end
        local link, talk = steps(true), steps(false)
        expect(#talk):toBe(3)
        expect(#link):toBe(3)
        expect(has(link[2], OPEN .. "公園\\_a\\x")):toBe(true)
        for i, script in ipairs(link) do expect(strip(script)):toBe(talk[i]) end
    end)
end)
