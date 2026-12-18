-- Rust へ移す殻の約束（不正なバイト列・巻き戻しの控え・tag_at の戻り値の数・組み立てと cue の描画）の特性化テスト
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

describe("SAKURA_BUILDER - UTF-8 でないバイトを含む生のさくらスクリプト", function()
    local function build(text)
        local BUILDER = require("pasta.shiori.sakura_builder")
        local actor = { name = "さくら", spot = 0 }
        return BUILDER.build({
            {
                type = "actor",
                actor = actor,
                tokens = {
                    { type = "talk", actor = actor, text = "" },
                    { type = "raw_script", text = text },
                },
            },
        }, {})
    end

    test("文字の中のバイトはそのまま出る", function()
        expect(build("a\255\254b")):toBe("\\p[0]a\255\254b\\e")
    end)
    test("タグの引数の中のバイトはそのまま出る", function()
        expect(build("\\![raise,\255\254]")):toBe("\\p[0]\\![raise,\255\254]\\e")
    end)
    test("囲みの中のバイトはそのまま出る", function()
        expect(build("\\_?\255\254\\n\\_?z")):toBe("\\p[0]\\_?\255\254\\n\\_?z\\e")
    end)
    test("3 つが混ざってもそのまま出る", function()
        expect(build("a\255\254\\![raise,\255]\\_?\255\\_?\\s[3]"))
            :toBe("\\p[0]a\255\254\\![raise,\255]\\_?\255\\_?\\s[3]\\e")
    end)
    test("装いのあるアクターでは、バイトの後ろの引数の無い \\c の直後に装いが入る", function()
        local BUILDER = require("pasta.shiori.sakura_builder")
        local actor = { name = "さくら", spot = 0, font = "\\f[bold,true]" }
        expect(BUILDER.build({
            {
                type = "actor",
                actor = actor,
                tokens = {
                    { type = "talk", actor = actor, text = "" },
                    { type = "raw_script", text = "\\![raise,\255]x\255\\cy\254" },
                },
            },
        }, {}, { ["さくら"] = 0 })):toBe("\\p[0]\\f[bold,true]\\![raise,\255]x\255\\c\\f[bold,true]y\254\\e")
    end)
end)

describe("SAKURA_BUILDER - UTF-8 でないバイトの表情と bind を記録し、戻ったときに出し直す", function()
    local BUILDER = require("pasta.shiori.sakura_builder")
    local APPEARANCE = require("pasta.shiori.appearance")
    local A = { name = "A", surface = 0, dressup = { ["帽子"] = { ["リボン"] = 0 } } }
    local B = { name = "B", surface = 10 }
    -- 本物の台詞の変換は文字列を UTF-8 として読むので、バイトは素通しの変換で運ぶ
    local SAKURA = require("@pasta_sakura_script")
    local function run()
        local saved = SAKURA.talk_to_script
        SAKURA.talk_to_script = SAKURA._internal.talk_passthrough
        local state = APPEARANCE.new()
        local ok, out = pcall(BUILDER.build, {
            {
                type = "actor",
                actor = A,
                tokens = {
                    { type = "talk", actor = A, text = "" },
                    { type = "surface", id = "\255" },
                    { type = "sakura_script", actor = A, text = "\\![bind,帽子,\255,1]" },
                },
            },
            { type = "actor", actor = B, tokens = { { type = "talk", actor = B, text = "x" } } },
            { type = "actor", actor = A, tokens = { { type = "talk", actor = A, text = "y" } } },
        }, {}, { A = 0, B = 0 }, state)
        SAKURA.talk_to_script = saved
        if not ok then error(out, 0) end
        return out, state
    end

    test("同じスポットへ戻ると、記録したバイトのまま表情と bind を出し直す", function()
        expect((run())):toBe("\\p[0]\\![bind-noevent,帽子,リボン,0]\\s[\255]\\![bind,帽子,\255,1]"
            .. "\\p[0]\\s[10]x"
            .. "\\p[0]\\s[\255]\\![bind-noevent,帽子,リボン,0]\\![bind-noevent,帽子,\255,1]\\n[150]y\\e")
    end)
    test("その記録の上で、バイトを含む控えを write_all が書く", function()
        local _, state = run()
        local look = { surface = "\255", binds = { ["帽子"] = { ["\255"] = 1 } }, order = { ["帽子"] = { "\255" } } }
        expect(APPEARANCE.write_all(state, A, 0, look))
            :toBe("\\s[\255]\\![bind-noevent,帽子,リボン,0]\\![bind-noevent,帽子,\255,1]")
    end)
end)

describe("APPEARANCE.write_all - 保存ファイルから読み戻した形の控え", function()
    local APPEARANCE = require("pasta.shiori.appearance")
    local actor = { name = "A", surface = 0, dressup = { ["帽子"] = { ["リボン"] = 1 }, ["服"] = { ["上着"] = 0 } } }
    local function look(order)
        return {
            surface = "5",
            binds = { ["帽子"] = { ["リボン"] = 1, ["麦わら"] = 0 }, ["服"] = false },
            order = order,
        }
    end

    test("order が空なら表情だけを書く", function()
        expect(APPEARANCE.write_all(APPEARANCE.new(), actor, 0, look({}))):toBe("\\s[5]")
    end)
    test("binds の false のカテゴリは書かず、order の部品を順に書く", function()
        expect(APPEARANCE.write_all(APPEARANCE.new(), actor, 0, look({ ["帽子"] = { "リボン", "麦わら" } })))
            :toBe("\\s[5]\\![bind-noevent,帽子,リボン,1]\\![bind-noevent,帽子,麦わら,0]")
    end)
end)

describe("APPEARANCE.tag_at - 戻り値の数", function()
    local APPEARANCE = require("pasta.shiori.appearance")

    test("囲みは 4 つ", function()
        expect(select("#", APPEARANCE.tag_at("\\_?x\\_?", 1))):toBe(4)
    end)
    test("タグ・エスケープ・閉じない囲みは 3 つ", function()
        expect(select("#", APPEARANCE.tag_at("\\s[3]", 1))):toBe(3)
        expect(select("#", APPEARANCE.tag_at("\\\\", 1))):toBe(3)
        expect(select("#", APPEARANCE.tag_at("\\_?x", 1))):toBe(3)
    end)
    test("単位にならない \\ は 3 つで、名前と引数は nil", function()
        expect(select("#", APPEARANCE.tag_at("a\\", 2))):toBe(3)
        local name, arg, next_pos = APPEARANCE.tag_at("a\\", 2)
        expect(name):toBe(nil)
        expect(arg):toBe(nil)
        expect(next_pos):toBe(3)
    end)
    test("空の囲みは 4 つで、中身は空文字列", function()
        expect(select("#", APPEARANCE.tag_at("\\_?\\_?", 1))):toBe(4)
        expect(select(4, APPEARANCE.tag_at("\\_?\\_?", 1))):toBe("")
    end)
end)

describe("lua_test.mocks - 替え玉に本物の _internal を入れる", function()
    local mocks = require("lua_test.mocks")
    local KEYS = {
        "@pasta_sakura_script",
        "pasta.shiori.appearance",
        "pasta.shiori.actor_style",
        "pasta.shiori.tag",
        "pasta.shiori.sakura_builder",
    }
    local function build()
        local actor = { name = "さくら", spot = 0 }
        return require("pasta.shiori.sakura_builder").build({
            {
                type = "actor",
                actor = actor,
                tokens = {
                    { type = "talk", actor = actor, text = "" },
                    { type = "raw_script", text = "a\255\\![raise,\255]\\_?\255\\_?\\s[3]" },
                },
            },
        }, {})
    end
    -- reset() は替え玉を入れた口を全部消すので、後のテストのために本物も戻す
    local RESTORED = { "@pasta_persistence", "@pasta_search", "@pasta_config", "@pasta_log" }
    for _, k in ipairs(KEYS) do RESTORED[#RESTORED + 1] = k end
    local function with_mocks(opts, body)
        local saved = {}
        for _, k in ipairs(RESTORED) do
            saved[k] = package.loaded[k]
        end
        local ok, err = pcall(function()
            mocks.install(opts)
            body()
        end)
        mocks.reset()
        for _, k in ipairs(RESTORED) do
            package.loaded[k] = saved[k]
        end
        if not ok then error(err, 0) end
    end

    test("install() の後に殻と組み立てを読み直しても、移す前と同じ文字列を返す", function()
        local before = build()
        with_mocks(nil, function()
            for _, k in ipairs(KEYS) do
                if k ~= "@pasta_sakura_script" then package.loaded[k] = nil end
            end
            expect(build()):toBe(before)
        end)
    end)
    test("install() の後に替え玉の _internal.tag_at が呼べる", function()
        with_mocks(nil, function()
            local name, arg = package.loaded["@pasta_sakura_script"]._internal.tag_at("\\s[3]", 1)
            expect(name):toBe("s")
            expect(arg):toBe("3")
        end)
    end)
    test("作者が渡した _internal の無い替え玉に本物を書き足す", function()
        local mine = { talk_to_script = function(_, t) return t end }
        with_mocks({ sakura_script = mine }, function()
            expect(package.loaded["@pasta_sakura_script"]):toBe(mine)
            expect(type(mine._internal.tag_at)):toBe("function")
        end)
    end)
    test("作者の替え玉にある _internal を本物として掴まない", function()
        local fake = {}
        with_mocks({ sakura_script = { _internal = fake } }, function()
            mocks.install()
            expect(package.loaded["@pasta_sakura_script"]._internal == fake):toBe(false)
        end)
    end)
    test("reset() の後に読み直しても、掴んだ本物を失わない", function()
        with_mocks(nil, function()
            mocks.reset()
            expect(type(require("lua_test.mocks").make_sakura_script()._internal.tag_at)):toBe("function")
        end)
    end)

    local function reload_shell()
        for _, k in ipairs(KEYS) do
            if k ~= "@pasta_sakura_script" then package.loaded[k] = nil end
        end
    end
    local function build_talk()
        local actor = { name = "さくら", spot = 0 }
        return require("pasta.shiori.sakura_builder").build({
            { type = "actor", actor = actor, tokens = { { type = "talk", actor = actor, text = "こんにちは。" } } },
        }, {})
    end

    test("既定の替え玉で殻を読み直すと、台詞のあるトークン列がウェイトの無い、移す前と同じ文字列になる", function()
        with_mocks(nil, function()
            reload_shell()
            expect(build_talk()):toBe("\\p[0]こんにちは。\\e")
        end)
    end)
    test("作者が自分の talk_to_script を渡すと、殻はエラーを出さず、作者の関数は組み立てから呼ばれない", function()
        local calls = 0
        local mine = { talk_to_script = function(_, t) calls = calls + 1; return t end }
        with_mocks({ sakura_script = mine }, function()
            reload_shell()
            local out
            expect(pcall(function() out = build_talk() end)):toBe(true)
            expect(out):toBe("\\p[0]こんにちは。\\_w[950]\\e")
            expect(calls):toBe(0)
        end)
    end)
end)

describe("凍らせた旧版の組み立て - 今の殻の上で読む", function()
    local found = package.searchpath("shell_contract_test", package.path) -- luacheck: ignore 143
    local dir = found:match("^(.*)[/\\]lua_specs[/\\][^/\\]+$") .. "/fixtures/legacy_shell/"

    local CASES = assert(loadfile(dir .. "shell_cases.lua"))()
    test("取り置いた事例がある", function()
        expect(#CASES >= 3):toBe(true)
    end)
    for _, case in ipairs(CASES) do
        test(case.name .. " は 8.1 で取り置いた出力と同じ文字列を返す", function()
            local OLD = assert(loadfile(dir .. "sakura_builder.lua"))()
            expect(OLD.build(case.input())):toBe(case.expected)
        end)
    end
end)

describe("殻の組み立てと cue の描画 - 作者の描画の関数", function()
    local BUILDER = require("pasta.shiori.sakura_builder")
    local CUE = require("pasta.cue")
    local CUE_RENDER = require("pasta.shiori.cue_render")
    local actor = { name = "A", spot = 0 }

    local function cue_groups()
        return {
            {
                type = "actor",
                actor = actor,
                tokens = {
                    { type = "talk", actor = actor, text = "" },
                    { type = "cue", def = CUE.def("待つ"), args = { "300" } },
                },
            },
        }
    end
    local function with_format(fn, body)
        local saved = CUE._formats["待つ"]
        CUE.define_format("待つ", fn)
        local ok, err = pcall(body)
        CUE._formats["待つ"] = saved
        if not ok then error(err, 0) end
    end

    test("コルーチンの中から build・speaks・last_choice_timeout・cue の描画を呼べる", function()
        local ok, err = coroutine.resume(coroutine.create(function()
            local groups = cue_groups()
            expect(type(BUILDER.build(groups, {}))):toBe("string")
            expect(BUILDER.speaks(groups)):toBe(false)
            expect(BUILDER.last_choice_timeout(groups)):toBe(nil)
            expect(CUE_RENDER.render(CUE_RENDER.new(), groups[1].tokens[2], { A = 0 }, 0)):toBe("\\_w[300]")
        end))
        expect(err):toBe(nil)
        expect(ok):toBe(true)
    end)
    test("作者の関数が投げた表は、呼び手が同じ表で受け取る", function()
        local thrown = { code = 1 }
        with_format(function() error(thrown) end, function()
            local ok, err = pcall(BUILDER.build, cue_groups(), {})
            expect(ok):toBe(false)
            expect(rawequal(err, thrown)):toBe(true)
            local ok2, err2 = pcall(CUE_RENDER.render, CUE_RENDER.new(), cue_groups()[1].tokens[2], { A = 0 }, 0)
            expect(ok2):toBe(false)
            expect(rawequal(err2, thrown)):toBe(true)
        end)
    end)
    test("作者の関数の中の yield はエラーになる", function()
        with_format(function() coroutine.yield() end, function()
            local ok, err = coroutine.resume(coroutine.create(function() BUILDER.build(cue_groups(), {}) end))
            expect(ok):toBe(false)
            expect(tostring(err):find("yield", 1, true) ~= nil):toBe(true)
        end)
    end)
    test("_formats を持たない古い pasta.cue でも format_of の形を使う", function()
        local token = cue_groups()[1].tokens[2]
        local real = package.loaded["pasta.cue"]
        package.loaded["pasta.cue"] = {
            format_of = function(name)
                if name == "待つ" then return function(c) return "[" .. c.default() .. "]" end end
            end,
        }
        local ok, err = pcall(function()
            expect(CUE_RENDER.render(CUE_RENDER.new(), token, { A = 0 }, 0)):toBe("[\\_w[300]]")
            expect(BUILDER.build(cue_groups(), {})):toBe("\\p[0][\\_w[300]]\\e")
        end)
        package.loaded["pasta.cue"] = real
        if not ok then error(err, 0) end
    end)
    test("殻の戻り値は 1 つ", function()
        expect(select("#", BUILDER.build(cue_groups(), {}))):toBe(1)
        expect(select("#", CUE_RENDER.render(CUE_RENDER.new(), cue_groups()[1].tokens[2], { A = 0 }, 0))):toBe(1)
    end)
end)

describe("pasta.shiori.actor_style - 移す前の版との差し替え", function()
    local NEW = require("pasta.shiori.actor_style")
    local found = package.searchpath("shell_contract_test", package.path) -- luacheck: ignore 143
    local dir = found:match("^(.*)[/\\]lua_specs[/\\][^/\\]+$")
    local OLD = assert(loadfile(dir .. "/fixtures/legacy_shell/actor_style.lua"))()

    local function dump(v)
        if type(v) ~= "table" then return tostring(v) end
        local keys = {}
        for k in pairs(v) do keys[#keys + 1] = k end
        table.sort(keys, function(a, b) return tostring(a) < tostring(b) end)
        local out = {}
        for _, k in ipairs(keys) do out[#out + 1] = tostring(k) .. "=" .. dump(v[k]) end
        return "{" .. table.concat(out, ",") .. "}"
    end

    local FONT = { name = "A", font = "\\f[bold,true]" }
    local PLAIN = { name = "B" }
    local STEPS = {
        { "switch", FONT, 0 },
        { "through", FONT, 0, "a\\cb\\xc\\c[1]d\\\\c" },
        { "switch", PLAIN, 1 },
        { "through", PLAIN, 1, "a\\cb\\x" },
        { "switch", FONT, 1 },
        { "switch", PLAIN, 1 },
        { "through", FONT, 1, "\\_?\\c\\_?\\c\\![raise,\255]\\c\255" },
        { "through", nil, 0, "\\c" },
    }

    local function run(M)
        local state, outs = M.new(), {}
        for i, step in ipairs(STEPS) do
            local f = M[step[1]]
            outs[i] = step[1] == "switch" and f(state, step[2], step[3]) or f(state, step[2], step[3], step[4])
        end
        return dump(outs), dump(state)
    end

    test("switch と through の出力と状態が同じ", function()
        local o1, s1 = run(OLD)
        local o2, s2 = run(NEW)
        expect(o2):toBe(o1)
        expect(s2):toBe(s1)
    end)
end)

describe("殻の関数 - コルーチンの中から呼ぶ", function()
    local APPEARANCE = require("pasta.shiori.appearance")
    local STYLE = require("pasta.shiori.actor_style")
    local TAG = require("pasta.shiori.tag")
    local actor = { name = "A", surface = 0, font = "\\f[bold,true]" }

    local function in_coroutine(f)
        local ok, err = coroutine.resume(coroutine.create(f))
        expect(ok):toBe(true)
        expect(err):toBe(nil)
    end

    test("APPEARANCE の observe・restore・write_all", function()
        in_coroutine(function()
            local state = APPEARANCE.new()
            APPEARANCE.observe(state, actor, 0, "\\s[1]")
            APPEARANCE.restore(state, actor, 0, {})
            APPEARANCE.write_all(state, actor, 0, nil)
        end)
    end)
    test("STYLE の switch・through", function()
        in_coroutine(function()
            local state = STYLE.new()
            STYLE.switch(state, actor, 0)
            STYLE.through(state, actor, 0, "a\\cb")
        end)
    end)
    test("TAG の arg・num・bang", function()
        in_coroutine(function()
            TAG.arg("a,b")
            TAG.num(1)
            TAG.bang({ "raise", "x" })
        end)
    end)
end)
