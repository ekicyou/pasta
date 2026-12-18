-- Rust へ移す殻の約束（不正なバイト列・巻き戻しの控え・tag_at の戻り値の数）の特性化テスト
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
    local function run()
        local state = APPEARANCE.new()
        local out = BUILDER.build({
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
    local function with_mocks(opts, body)
        local saved = {}
        for _, k in ipairs(KEYS) do
            saved[k] = package.loaded[k]
        end
        local ok, err = pcall(function()
            mocks.install(opts)
            body()
        end)
        mocks.reset()
        for _, k in ipairs(KEYS) do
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
end)
