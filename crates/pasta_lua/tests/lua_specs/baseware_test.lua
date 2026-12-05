-- pasta.baseware ベースウェアの名前と版・areka の判定・版の比べのテスト
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

local SAVE = require("pasta.save")
local BASEWARE = require("pasta.baseware")

local function fresh()
    SAVE.pasta_baseware_name = nil
    SAVE.pasta_baseware_version = nil
end

local function arrive(version, name)
    BASEWARE.observe({ id = "basewareversion", reference = { [0] = version, name } })
end

describe("pasta.baseware - 名前と版", function()
    test("basewareversion の Reference0 を版、Reference1 を名前として覚え、保存にも書く", function()
        fresh()
        arrive("2.6.88", "SSP")
        expect(BASEWARE.name()):toBe("SSP")
        expect(BASEWARE.version()):toBe("2.6.88")
        expect(SAVE.pasta_baseware_name):toBe("SSP")
        expect(SAVE.pasta_baseware_version):toBe("2.6.88")
        expect(BASEWARE.is_areka()):toBe(false)
    end)

    test("ほかのイベントでは何も覚えない", function()
        fresh()
        BASEWARE.observe({ id = "OnBoot", reference = { [0] = "1.0.0", "areka" } })
        expect(BASEWARE.name()):toBeNil()
    end)

    test("届くたびに上書きする", function()
        fresh()
        arrive("2.6.88", "SSP")
        arrive("0.1.0", "areka")
        expect(BASEWARE.name()):toBe("areka")
        expect(BASEWARE.version()):toBe("0.1.0")
        expect(BASEWARE.is_areka()):toBe(true)
    end)
end)

describe("pasta.baseware - areka か", function()
    test("名前の英字の大小を区別せず、版を見ない", function()
        fresh()
        arrive("abc", "AREKA")
        expect(BASEWARE.is_areka()):toBe(true)
        arrive(nil, "Areka")
        expect(BASEWARE.is_areka()):toBe(true)
    end)

    test("届く前は areka でなく、名前も版も無い", function()
        fresh()
        expect(BASEWARE.is_areka()):toBe(false)
        expect(BASEWARE.name()):toBeNil()
        expect(BASEWARE.version()):toBeNil()
        expect(BASEWARE.at_least("0.0.0")):toBe(false)
    end)

    test("名前が読めない時は届いていないのと同じ", function()
        fresh()
        arrive("1.0.0", "")
        expect(BASEWARE.is_areka()):toBe(false)
        expect(BASEWARE.name()):toBeNil()
        expect(BASEWARE.version()):toBeNil()
        SAVE.pasta_baseware_name = 1
        expect(BASEWARE.is_areka()):toBe(false)
        expect(BASEWARE.name()):toBeNil()
    end)
end)

describe("pasta.baseware - 版の比べ", function()
    test("主・副・修正の順に比べ、境目は以上", function()
        fresh()
        arrive("2.6.88", "SSP")
        expect(BASEWARE.at_least("2.6.88")):toBe(true)
        expect(BASEWARE.at_least("2.6.89")):toBe(false)
        expect(BASEWARE.at_least("2.6.87")):toBe(true)
        expect(BASEWARE.at_least("2.7.0")):toBe(false)
        expect(BASEWARE.at_least("3.0.0")):toBe(false)
        expect(BASEWARE.at_least("1.99.99")):toBe(true)
        expect(BASEWARE.at_least("2.10")):toBe(false)
    end)

    test("数でも渡せ、欠けた所は 0", function()
        fresh()
        arrive("2.6", "SSP")
        expect(BASEWARE.at_least(2, 6, 0)):toBe(true)
        expect(BASEWARE.at_least(2, 6)):toBe(true)
        expect(BASEWARE.at_least(2)):toBe(true)
        expect(BASEWARE.at_least(2, 6, 1)):toBe(false)
        expect(BASEWARE.at_least("2.6.0")):toBe(true)
        expect(BASEWARE.at_least("2.6.1")):toBe(false)
    end)

    test("版の頭だけを読み、後ろの飾りは見ない", function()
        fresh()
        arrive("1.2.3-beta", "areka")
        expect(BASEWARE.at_least("1.2.3")):toBe(true)
        expect(BASEWARE.at_least("1.2.4")):toBe(false)
    end)

    test("読めない版・読めない指定は偽", function()
        fresh()
        arrive("abc", "SSP")
        expect(BASEWARE.at_least("0.0.0")):toBe(false)
        arrive("1.0.0", "SSP")
        expect(BASEWARE.at_least("x")):toBe(false)
        expect(BASEWARE.at_least(nil)):toBe(false)
    end)
end)

describe("pasta.baseware - 保存からの復元", function()
    test("モジュールを読み直しても保存した値で同じ判定を返す", function()
        fresh()
        arrive("0.2.0", "areka")
        package.loaded["pasta.baseware"] = nil
        local again = require("pasta.baseware")
        expect(again.is_areka()):toBe(true)
        expect(again.version()):toBe("0.2.0")
        expect(again.at_least("0.2.0")):toBe(true)
        package.loaded["pasta.baseware"] = BASEWARE
    end)

    test("保存した値から始まる", function()
        fresh()
        SAVE.pasta_baseware_name = "areka"
        SAVE.pasta_baseware_version = "1.0.0"
        expect(BASEWARE.is_areka()):toBe(true)
        expect(BASEWARE.at_least(1)):toBe(true)
    end)
end)

describe("pasta.baseware - EVENT.fire", function()
    local function reload_event()
        package.loaded["pasta.shiori.event"] = nil
        package.loaded["pasta.shiori.event.register"] = nil
        package.loaded["pasta.store"] = nil
        local REG = require("pasta.shiori.event.register")
        require("pasta.store").reset()
        for k in pairs(REG) do
            REG[k] = nil
        end
        return require("pasta.shiori.event"), REG
    end

    test("basewareversion を覚えたうえで、同じ名前のハンドラを今までどおり呼ぶ", function()
        fresh()
        local EVENT, REG = reload_event()
        local called = false
        REG.basewareversion = function() called = true end
        EVENT.fire({ id = "basewareversion", method = "notify", reference = { [0] = "0.3.0", "areka" } })
        expect(called):toBe(true)
        expect(BASEWARE.is_areka()):toBe(true)
        expect(BASEWARE.version()):toBe("0.3.0")
    end)

    test("ハンドラが無ければ同じ名前のシーンを探す既定へ進む", function()
        fresh()
        local EVENT = reload_event()
        local seen
        local original = EVENT.no_entry
        EVENT.no_entry = function(act) seen = act.req.id end
        local req = { id = "basewareversion", method = "notify", reference = { [0] = "2.6.88", "SSP" } }
        local ok, err = pcall(EVENT.fire, req)
        EVENT.no_entry = original
        if not ok then error(err, 0) end
        expect(seen):toBe("basewareversion")
        expect(BASEWARE.name()):toBe("SSP")
        fresh()
    end)
end)
