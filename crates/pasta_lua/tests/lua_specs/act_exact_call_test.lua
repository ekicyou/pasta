-- 完全一致の Call（＞＞）の呼び方の種類を act の検索へ運ぶテスト
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

local ACT = require("pasta.act")
local SCENE = require("pasta.scene")
local FAILURE = require("pasta.failure")

--- SCENE.search を差し替えて body を走らせ、元に戻す（呼ばれた引数を控える）
local function with_search(results, body)
    local original = SCENE.search
    local calls = {}
    SCENE.search = function(key, scope, act, how)
        calls[#calls + 1] = { key = key, scope = scope, act = act, how = how }
        local r = results[scope or "global"] or {}
        return r[1], r[2]
    end
    local ok, err = pcall(body, calls)
    SCENE.search = original
    if not ok then error(err, 0) end
end

local function act_in_scene()
    local act = ACT.new({})
    act.current_scene = { __global_name__ = "放課後_1" }
    act.scene_name = "放課後"
    return act
end

describe("act:call - attrs.exact を検索の種類にする", function()
    test("{exact = true} は L2・L5 に \"exact\" を渡す", function()
        with_search({}, function(calls)
            local act = act_in_scene()
            act:call(nil, "告白", { exact = true })
            expect(#calls):toBe(2)
            expect(calls[1].scope):toBe("放課後_1")
            expect(calls[1].how):toBe("exact")
            expect(calls[2].scope):toBe(nil)
            expect(calls[2].how):toBe("exact")
        end)
    end)

    test("{} は nil を渡す", function()
        with_search({}, function(calls)
            local act = act_in_scene()
            act:call(nil, "告白", {})
            expect(#calls):toBe(2)
            expect(calls[1].how):toBe(nil)
            expect(calls[2].how):toBe(nil)
        end)
    end)

    test("call_restore は attrs をそのまま渡す", function()
        with_search({}, function(calls)
            local act = act_in_scene()
            act:call_restore(nil, "告白", { exact = true })
            expect(calls[1].how):toBe("exact")
        end)
    end)

    test("見つかった関数を呼ぶ", function()
        local fn = function() return "ok" end
        with_search({ global = { { func = fn } } }, function()
            local act = act_in_scene()
            expect(act:call(nil, "告白", { exact = true })):toBe("ok")
        end)
    end)
end)

describe("act:call - ＞＞ の失敗表記の主語", function()
    test("見つからないの主語は ＞＞名前", function()
        with_search({}, function()
            local act = act_in_scene()
            act:call(nil, "告白", { exact = true })
            local last = act.token[#act.token]
            expect(last.text):toBe("【シーンが見つからない：＞＞告白】")
        end)
    end)

    test("条件漏れの主語は ＞＞名前", function()
        with_search({ ["放課後_1"] = { nil, "unmet" } }, function()
            local act = act_in_scene()
            local ok, err = pcall(act.call, act, nil, "告白", { exact = true })
            expect(ok):toBe(false)
            expect(FAILURE.is_raised(err)):toBe(true)
            expect(err.label):toBe(FAILURE.LABEL.SCENE_UNMET)
            expect(err.subject):toBe("＞＞告白")
        end)
    end)

    test("＞ の主語は ＞名前のまま", function()
        with_search({}, function()
            local act = act_in_scene()
            act:call(nil, "告白", {})
            local last = act.token[#act.token]
            expect(last.text):toBe("【シーンが見つからない：＞告白】")
        end)
    end)
end)

describe("種類を運ぶ道・運ばない道", function()
    test("find_act_handler の how を L2・L5 へ渡す", function()
        with_search({}, function(calls)
            act_in_scene():find_act_handler("scene", "告白", nil, "event")
            expect(calls[1].how):toBe("event")
            expect(calls[2].how):toBe("event")
        end)
    end)

    test("アクターの代理の find_handler は how を act へ渡す", function()
        local act = act_in_scene()
        local seen
        act.find_act_handler = function(_, mode, key, skip, how)
            seen = { mode = mode, key = key, skip = skip, how = how }
        end
        local ACTOR = require("pasta.actor")
        act.actors["種類の代理"] = ACTOR.get_or_create("種類の代理")
        act["種類の代理"]:find_handler("scene", "告白", nil, "exact")
        expect(seen.mode):toBe("scene")
        expect(seen.how):toBe("exact")
    end)

    test("act:find_scene は how を渡さない", function()
        with_search({}, function(calls)
            act_in_scene():find_scene("告白", nil, { exact = true })
            expect(#calls):toBe(2)
            expect(calls[1].how):toBe(nil)
            expect(calls[2].how):toBe(nil)
        end)
    end)

    test("＠関数（） の道は how を渡さない", function()
        with_search({}, function(calls)
            act_in_scene():expr_fn("告白")
            expect(#calls):toBe(2)
            expect(calls[1].how):toBe(nil)
        end)
    end)
end)

describe("SCENE.co_exec - 受け口の探し方", function()
    test("L2・L5 に \"event\" を渡す", function()
        with_search({}, function(calls)
            expect(SCENE.co_exec(act_in_scene(), "OnBoot")):toBeNil()
            expect(#calls):toBe(2)
            expect(calls[1].how):toBe("event")
            expect(calls[2].how):toBe("event")
        end)
    end)

    test("条件漏れは見つからないと同じく nil", function()
        with_search({ global = { nil, "unmet" } }, function()
            expect(SCENE.co_exec(act_in_scene(), "OnBoot")):toBeNil()
        end)
    end)

    test("SCENE.search は how を search_scene の 5 つ目へ渡す", function()
        local saved = package.loaded["@pasta_search"]
        local seen
        package.loaded["@pasta_search"] = {
            search_scene = function(_, _name, _scope, _var, _save, how)
                seen = how
                return nil
            end,
        }
        local ok, err = pcall(SCENE.search, "OnBoot", nil, nil, "event")
        package.loaded["@pasta_search"] = saved
        if not ok then error(err, 0) end
        expect(seen):toBe("event")
    end)
end)
