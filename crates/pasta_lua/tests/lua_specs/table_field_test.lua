-- ============================================================================
-- PASTA.field 欄の辿り方と、台詞に表を出した時の失敗の表記のテスト
-- ============================================================================

local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

local PASTA = require("pasta")

describe("PASTA.field", function()
    test("名前と数のキーで表の中の表を辿る", function()
        local list = { { ["表題"] = "第一章" } }
        expect(PASTA.field(list, 1, "表題")):toBe("第一章")
        expect(PASTA.field(list)):toBe(list)
    end)

    test("数のキーは数で引き、無ければ同じ数字の文字列で引く", function()
        expect(PASTA.field({ ["1"] = "s" }, 1)):toBe("s")
        expect(PASTA.field({ [1] = "n", ["1"] = "s" }, 1)):toBe("n")
    end)

    test("数字だけの文字列のキーも数を先に引く", function()
        expect(PASTA.field({ [1] = "n", ["1"] = "s" }, "1")):toBe("n")
        expect(PASTA.field({ ["1"] = "s" }, "1")):toBe("s")
    end)

    test("頭に 0 の付く数（＾０１）は数 1 → 書いたままの \"01\" の順に引く", function()
        expect(PASTA.field({ [1] = "n", ["01"] = "z" }, "01")):toBe("n")
        expect(PASTA.field({ ["01"] = "z", ["1"] = "s" }, "01")):toBe("z")
        expect(PASTA.field({ ["1"] = "s" }, "01")):toBeNil()
    end)

    test("メタテーブルは通さない", function()
        local t = setmetatable({}, { __index = function() return "meta" end })
        expect(PASTA.field(t, "表題")):toBeNil()
        expect(PASTA.field(t, 1)):toBeNil()
        local inner = setmetatable({}, { __index = { ["表題"] = "meta" } })
        expect(PASTA.field({ inner }, 1, "表題")):toBeNil()
    end)

    test("途中が表でないか欄が無ければ値なし", function()
        expect(PASTA.field(nil, 1)):toBeNil()
        expect(PASTA.field("文字列", 1)):toBeNil()
        expect(PASTA.field({ [1] = 5 }, 1, "表題")):toBeNil()
        expect(PASTA.field({}, 3, "表題")):toBeNil()
    end)

    test("キーの値が文字列でも数でもなければ値なし", function()
        local t = { [true] = "b", ["表題"] = "x" }
        expect(PASTA.field(t, true)):toBeNil()
        expect(PASTA.field(t, nil)):toBeNil()
        expect(PASTA.field(t, {})):toBeNil()
    end)
end)

describe("台詞の表", function()
    local RELOAD = { "pasta.word", "pasta.actor", "pasta.act" }

    --- 警告を記録するログを差し込み、pasta.act を読み直して body を走らせる
    --- @param body fun(ACT: table, warns: string[])
    local function with_act(body)
        local saved_log = package.loaded["@pasta_log"]
        local saved = {}
        for _, name in ipairs(RELOAD) do
            saved[name] = package.loaded[name]
            package.loaded[name] = nil
        end
        local warns = {}
        local noop = function() end
        package.loaded["@pasta_log"] = {
            trace = noop, debug = noop, info = noop, error = noop,
            warn = function(msg) warns[#warns + 1] = tostring(msg) end,
        }
        local ok, err = pcall(body, require("pasta.act"), warns)
        package.loaded["@pasta_log"] = saved_log
        for _, name in ipairs(RELOAD) do
            package.loaded[name] = saved[name]
        end
        if not ok then error(err, 0) end
    end

    local function texts(act)
        local out = {}
        for _, t in ipairs(act.token) do out[#out + 1] = t.type .. "|" .. tostring(t.text) end
        return out
    end

    test("表は字を出さず「文字列にできない値」を変数の道筋を対象にして出す", function()
        with_act(function(ACT, warns)
            local act = ACT.new({})
            act:talk(nil, { 1 }, "var.一覧＾１")
            expect(texts(act)):toEqual({ "raw_script|【文字列にできない値：＄一覧＾１】" })
            expect(#warns):toBe(1)
        end)
    end)

    test("道筋の無い表は対象なしで出す", function()
        with_act(function(ACT)
            local act = ACT.new({})
            act:talk(nil, {})
            expect(texts(act)):toEqual({ "raw_script|【文字列にできない値】" })
        end)
    end)

    test("欄が無ければ書いた道筋のまま「値の無い変数」を出す", function()
        with_act(function(ACT)
            local act = ACT.new({})
            act:talk(nil, PASTA.field({}, 3, "表題"), "var.一覧＾３＾表題")
            expect(texts(act)):toEqual({ "raw_script|【値の無い変数：＄一覧＾３＾表題】" })
        end)
    end)
end)
