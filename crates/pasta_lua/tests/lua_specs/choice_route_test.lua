-- ============================================================================
-- pasta.choice_route 選択肢の振り分けのテスト
-- ============================================================================

local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

describe("CHOICE_ROUTE.route", function()
    local CHOICE_ROUTE
    local SCENE
    local STORE
    local FAILURE
    local SHIORI_ACT
    local original_search

    local function setup()
        package.loaded["pasta.choice_route"] = nil
        package.loaded["pasta.scene"] = nil
        package.loaded["pasta.store"] = nil
        package.loaded["pasta.shiori.act"] = nil
        package.loaded["pasta.act"] = nil

        STORE = require("pasta.store")
        SCENE = require("pasta.scene")
        FAILURE = require("pasta.failure")
        SHIORI_ACT = require("pasta.shiori.act")
        original_search = SCENE.search
        CHOICE_ROUTE = require("pasta.choice_route")
    end

    local function teardown()
        if SCENE and original_search then
            SCENE.search = original_search
        end
    end

    local function new_act()
        return SHIORI_ACT.new({ sakura = { name = "さくら", spot = 0 } }, { id = "OnChoiceTimeout", reference = {} })
    end

    --- scope ごとの戻り値 { result, miss } で SCENE.search を差し替え、呼ばれた引数を calls に残す
    local function stub_search(results, calls)
        SCENE.search = function(name, global_scene_name, act, how)
            local scope = global_scene_name or "<global>"
            calls[#calls + 1] = { name = name, scope = scope, act = act, how = how }
            local r = results[name .. "@" .. scope] or {}
            return r[1], r[2]
        end
    end
    local UNMET = { nil, "unmet" }
    local function hit(text)
        return { { func = function(act) act.sakura:talk(text) end } }
    end

    test("event name becomes the head of the unmet subject", function()
        setup()
        stub_search({ ["行き先@Scope"] = UNMET }, {})
        STORE.scenes["Scope"] = {}
        local ok, err = pcall(CHOICE_ROUTE.route, new_act(), "行き先", "Scope", "OnChoiceTimeout")

        expect(ok):toBe(false)
        expect(FAILURE.is_raised(err)):toBe(true)
        expect(err.label):toBe(FAILURE.LABEL.SCENE_UNMET)
        expect(err.subject):toBe("OnChoiceTimeout ＞行き先")
        teardown()
    end)

    test("searches the known scope then global with act and no play mode", function()
        setup()
        local calls = {}
        stub_search({}, calls)
        STORE.scenes["Scope"] = {}
        local act = new_act()
        local result = CHOICE_ROUTE.route(act, "c", "Scope", "OnChoiceSelectEx")

        expect(result):toBe(nil)
        expect(#calls):toBe(2)
        expect(calls[1].scope .. "," .. calls[2].scope):toBe("Scope,<global>")
        for _, c in ipairs(calls) do
            expect(c.act == act):toBe(true)
            expect(c.how):toBe(nil)
        end
        teardown()
    end)

    test("unknown scope falls back to last_global_scene", function()
        setup()
        local calls = {}
        stub_search({}, calls)
        STORE.last_global_scene = "最後のシーン"
        CHOICE_ROUTE.route(new_act(), "c", "無いシーン", "OnChoiceSelectEx")

        expect(calls[1].scope):toBe("最後のシーン")
        teardown()
    end)

    test("names starting with On or script: are searched as scene names", function()
        setup()
        local calls = {}
        stub_search({ ["OnFoo@<global>"] = hit("on"), ["script:x@<global>"] = hit("script") }, calls)
        local act = new_act()

        local co1 = CHOICE_ROUTE.route(act, "OnFoo", nil, "OnChoiceTimeout")
        local co2 = CHOICE_ROUTE.route(act, "script:x", nil, "OnChoiceTimeout")

        expect(type(co1)):toBe("thread")
        expect(type(co2)):toBe("thread")
        local ok, value = coroutine.resume(co1, act)
        expect(ok):toBe(true)
        expect(value:find("on")):toBeTruthy()
        teardown()
    end)

    test("returns nil when no scene has the name", function()
        setup()
        stub_search({}, {})
        expect(CHOICE_ROUTE.route(new_act(), "無い", nil, "OnChoiceTimeout")):toBe(nil)
        teardown()
    end)
end)
