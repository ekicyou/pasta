-- ============================================================================
-- pasta.save_default 実際の既定値の表（pasta の 5 つ＋作者の表）と fill のテスト
-- ============================================================================

local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

--- @pasta_config を stub に差し替えて pasta.save_default を読み直し、body を走らせる
--- @param stub table|nil nil なら @pasta_config の無い環境
--- @param body fun(SAVE_DEFAULT: table)
local function with_save_default(stub, body)
    local saved_mod = package.loaded["pasta.save_default"]
    local saved_cfg = package.loaded["@pasta_config"]
    package.loaded["pasta.save_default"] = nil
    package.loaded["@pasta_config"] = stub
    local ok, err = pcall(function() body(require("pasta.save_default")) end)
    package.loaded["pasta.save_default"] = saved_mod
    package.loaded["@pasta_config"] = saved_cfg
    if not ok then error(err, 0) end
end

describe("SAVE_DEFAULT.fill（@pasta_config が無い）", function()
    test("値の無いキーに pasta の 5 つの既定値が入る", function()
        with_save_default(nil, function(SD)
            local t = {}
            SD.fill(t)
            expect(t["クリック待ちモード"]):toBe("クリック")
            expect(t["クリック待ち時間"]):toBe(3000)
            expect(t.pasta_volume_music):toBe(100)
            expect(t.pasta_volume_effect):toBe(100)
            expect(t.pasta_volume_voice):toBe(100)
            expect(t["既読スキップモード"]):toBe(nil)
        end)
    end)

    test("在るキーと型の違うキーは残る", function()
        with_save_default(nil, function(SD)
            local t = { ["クリック待ち時間"] = 1500, ["クリック待ちモード"] = 7, pasta_volume_music = false }
            SD.fill(t)
            expect(t["クリック待ち時間"]):toBe(1500)
            expect(t["クリック待ちモード"]):toBe(7)
            expect(t.pasta_volume_music):toBe(false)
            expect(t.pasta_volume_voice):toBe(100)
        end)
    end)
end)

describe("SAVE_DEFAULT.fill（作者の表）", function()
    local cfg = { save = { default = {
        ["好感度"] = 0,
        ["スロット章"] = "序",
        ["クリック待ち時間"] = 2000,
    } } }

    test("作者の表のキーが入り、pasta の既定値をキーごとに置き換える", function()
        with_save_default(cfg, function(SD)
            local t = { ["既読スキップモード"] = "切" }
            SD.fill(t)
            expect(t["好感度"]):toBe(0)
            expect(t["スロット章"]):toBe("序")
            expect(t["クリック待ち時間"]):toBe(2000)
            expect(t["クリック待ちモード"]):toBe("クリック")
            expect(t["既読スキップモード"]):toBe("切")
        end)
    end)

    test("絞り込みの外のキーには入らない", function()
        with_save_default(cfg, function(SD)
            local t = {}
            SD.fill(t, function(k) return k:sub(1, #"スロット") == "スロット" end)
            expect(t["スロット章"]):toBe("序")
            expect(t["好感度"]):toBe(nil)
            expect(t["クリック待ち時間"]):toBe(nil)
        end)
    end)

    test("表に無いキーには触れない", function()
        with_save_default(cfg, function(SD)
            local t = { other = "x" }
            SD.fill(t)
            expect(t.other):toBe("x")
            expect(t["未定義"]):toBe(nil)
        end)
    end)

    test("save や default が表でなければ pasta の 5 つだけ", function()
        with_save_default({ save = { default = 1 } }, function(SD)
            local t = {}
            SD.fill(t)
            expect(t["クリック待ち時間"]):toBe(3000)
        end)
        with_save_default({ save = 1 }, function(SD)
            local t = {}
            SD.fill(t)
            expect(t.pasta_volume_effect):toBe(100)
        end)
    end)
end)
