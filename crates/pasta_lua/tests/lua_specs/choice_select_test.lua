-- ============================================================================
-- OnChoiceSelectEx 自動ルーティングハンドラテスト
-- ============================================================================

local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

describe("OnChoiceSelectEx auto-routing handler", function()
    local REG
    local SCENE
    local STORE
    local SHIORI_ACT
    local original_search

    local function setup()
        -- Reset modules
        package.loaded["pasta.shiori.event.register"] = nil
        package.loaded["pasta.shiori.event.choice_select"] = nil
        package.loaded["pasta.scene"] = nil
        package.loaded["pasta.store"] = nil
        package.loaded["pasta.shiori.act"] = nil
        package.loaded["pasta.act"] = nil

        STORE = require("pasta.store")
        SCENE = require("pasta.scene")
        SHIORI_ACT = require("pasta.shiori.act")
        REG = require("pasta.shiori.event.register")

        -- Save original before choice_select overwrites it
        original_search = SCENE.search

        -- Load choice_select handler (registers REG.OnChoiceSelectEx)
        require("pasta.shiori.event.choice_select")
    end

    local function teardown()
        if SCENE and original_search then
            SCENE.search = original_search
        end
    end

    local function make_actors()
        return { sakura = { name = "さくら", spot = 0 } }
    end

    local function make_req(choice_id, choice_label)
        return {
            id = "OnChoiceSelectEx",
            method = "get",
            version = 30,
            reference = {
                [0] = choice_label or "label",
                [1] = choice_id,
            },
        }
    end

    -- ================================================================
    -- マッチ実行 — 選択IDがシーンにマッチしたら実行
    -- ================================================================
    test("returns thread when choice_id matches a scene (3.1)", function()
        setup()

        SCENE.search = function(name, global_scene_name, attrs)
            if name == "choice_greeting" then
                return {
                    func = function(act)
                        act.sakura:talk("こんにちは")
                    end,
                    global_name = "TestScene1",
                    local_name = "choice_greeting",
                }
            end
            return nil
        end

        local act = SHIORI_ACT.new(make_actors(), make_req("choice_greeting"))
        local result = REG.OnChoiceSelectEx(act)

        expect(type(result)):toBe("thread")
        expect(coroutine.status(result)):toBe("suspended")

        -- Resume to verify scene executes
        local ok, value = coroutine.resume(result, act)
        expect(ok):toBe(true)
        expect(type(value)):toBe("string")
        expect(value:find("こんにちは")):toBeTruthy()

        teardown()
    end)

    -- ================================================================
    -- 複数マッチ → SCENE.search が正しく呼ばれている
    -- (シャッフル＆順次消費は SCENE.search/co_exec 内部処理)
    -- ================================================================
    test("delegates shuffle/consumption to SCENE.search (3.2)", function()
        setup()

        local search_called_with = {}
        SCENE.search = function(name, global_scene_name, attrs)
            table.insert(search_called_with, { name = name, global = global_scene_name })
            -- Explicit handler check should return nil
            if name == "OnChoiceSelectEx" then
                return nil
            end
            return {
                func = function(act)
                    act.sakura:talk("shuffled result")
                end,
                global_name = "TestScene1",
                local_name = "matched_scene",
            }
        end

        STORE.last_global_scene = "CurrentGlobal"
        local act = SHIORI_ACT.new(make_actors(), make_req("multi_match"))
        local result = REG.OnChoiceSelectEx(act)

        expect(type(result)):toBe("thread")

        -- Verify SCENE.search was called with choice_id and last_global_scene
        -- First call is for explicit handler check ("OnChoiceSelectEx", nil)
        -- Second call is for choice_id search
        expect(#search_called_with >= 1):toBe(true)
        local last_call = search_called_with[#search_called_with]
        expect(last_call.name):toBe("multi_match")
        expect(last_call.global):toBe("CurrentGlobal")

        teardown()
    end)

    -- ================================================================
    -- 非マッチ時 → nil を返す（EVENT.fire が 204 に変換）
    -- ================================================================
    test("returns nil when no scene matches choice_id (3.3)", function()
        setup()

        SCENE.search = function(name, global_scene_name, attrs)
            return nil
        end

        local act = SHIORI_ACT.new(make_actors(), make_req("nonexistent_choice"))
        local result = REG.OnChoiceSelectEx(act)

        expect(result):toBe(nil)

        teardown()
    end)

    -- ================================================================
    -- ローカル→グローバル検索 — STORE.last_global_scene をスコープに使用
    -- ================================================================
    test("searches local scope first, then global (3.4)", function()
        setup()

        local scopes = {}
        SCENE.search = function(name, global_scene_name, attrs)
            -- Only capture for the choice_id search, not the explicit handler check
            if name ~= "OnChoiceSelectEx" then
                table.insert(scopes, global_scene_name or "<global>")
            end
            return nil
        end

        STORE.last_global_scene = "MyGlobalScene1"
        local act = SHIORI_ACT.new(make_actors(), make_req("some_choice"))
        REG.OnChoiceSelectEx(act)

        expect(table.concat(scopes, ",")):toBe("MyGlobalScene1,<global>")

        teardown()
    end)

    test("falls back to global scene when no local scene matches (3.4)", function()
        setup()

        SCENE.search = function(name, global_scene_name, attrs)
            if name == "global_target" and global_scene_name == nil then
                return {
                    func = function(act)
                        act.sakura:talk("global hit")
                    end,
                    global_name = "global_target1",
                    local_name = "__start__",
                }
            end
            return nil
        end

        STORE.last_global_scene = "MyGlobalScene1"
        local act = SHIORI_ACT.new(make_actors(), make_req("global_target"))
        local result = REG.OnChoiceSelectEx(act)

        expect(type(result)):toBe("thread")
        local ok, value = coroutine.resume(result, act)
        expect(ok):toBe(true)
        expect(value:find("global hit")):toBeTruthy()

        teardown()
    end)

    test("passes nil global scope when STORE.last_global_scene is nil (3.4)", function()
        setup()

        local captured_global_scope = "sentinel"
        SCENE.search = function(name, global_scene_name, attrs)
            if name ~= "OnChoiceSelectEx" then
                captured_global_scope = global_scene_name
            end
            return nil
        end

        STORE.last_global_scene = nil
        local act = SHIORI_ACT.new(make_actors(), make_req("some_choice"))
        REG.OnChoiceSelectEx(act)

        expect(captured_global_scope):toBe(nil)

        teardown()
    end)

    -- ================================================================
    -- Reference2（選択肢を出したシーン）を最初の探索範囲にする
    -- ================================================================
    local function capture_scopes(ref2)
        local scopes = {}
        SCENE.search = function(name, global_scene_name, attrs)
            if name ~= "OnChoiceSelectEx" then
                table.insert(scopes, global_scene_name or "<global>")
            end
            return nil
        end
        local req = make_req("some_choice")
        req.reference[2] = ref2
        REG.OnChoiceSelectEx(SHIORI_ACT.new(make_actors(), req))
        return table.concat(scopes, ",")
    end

    test("uses Reference2 as the first scope when it is a known global scene (2.1-2.6)", function()
        setup()
        STORE.scenes["出したシーン"] = {}
        STORE.last_global_scene = "最後のシーン"

        expect(capture_scopes("出したシーン")):toBe("出したシーン,<global>")

        teardown()
    end)

    test("falls back to last_global_scene when Reference2 is an unknown name (2.9)", function()
        setup()
        STORE.last_global_scene = "最後のシーン"

        expect(capture_scopes("無いシーン")):toBe("最後のシーン,<global>")

        teardown()
    end)

    test("falls back to last_global_scene when Reference2 is missing (2.9)", function()
        setup()
        STORE.last_global_scene = "最後のシーン"

        expect(capture_scopes(nil)):toBe("最後のシーン,<global>")

        teardown()
    end)

    -- ================================================================
    -- 明示的 OnChoiceSelectEx シーン優先
    -- ================================================================
    test("explicit OnChoiceSelectEx scene takes priority over auto-routing (3.5)", function()
        setup()

        local auto_route_searched = false
        SCENE.search = function(name, global_scene_name, attrs)
            if name == "OnChoiceSelectEx" then
                -- Explicit scene found
                return {
                    func = function(act)
                        act.sakura:talk("explicit handler")
                    end,
                    global_name = "ExplicitHandler1",
                    local_name = "__start__",
                }
            end
            -- This should NOT be reached if explicit handler is found
            auto_route_searched = true
            return nil
        end

        local act = SHIORI_ACT.new(make_actors(), make_req("choice_greeting"))
        local result = REG.OnChoiceSelectEx(act)

        expect(type(result)):toBe("thread")
        expect(auto_route_searched):toBe(false)

        -- Verify the explicit handler content
        local ok, value = coroutine.resume(result, act)
        expect(ok):toBe(true)
        expect(value:find("explicit handler")):toBeTruthy()

        teardown()
    end)

    test("falls through to auto-routing when no explicit scene exists (3.5)", function()
        setup()

        local choice_id_searched = false
        SCENE.search = function(name, global_scene_name, attrs)
            if name == "OnChoiceSelectEx" then
                return nil  -- No explicit scene
            end
            choice_id_searched = true
            return {
                func = function(act)
                    act.sakura:talk("auto-routed")
                end,
                global_name = "AutoRoute1",
                local_name = "choice_test",
            }
        end

        local act = SHIORI_ACT.new(make_actors(), make_req("choice_test"))
        local result = REG.OnChoiceSelectEx(act)

        expect(type(result)):toBe("thread")
        expect(choice_id_searched):toBe(true)

        teardown()
    end)

    -- ================================================================
    -- Edge cases: empty/nil choice_id → nil (204)
    -- ================================================================
    test("returns nil when choice_id is empty string", function()
        setup()

        SCENE.search = function(name, global_scene_name, attrs)
            return nil
        end

        local act = SHIORI_ACT.new(make_actors(), make_req(""))
        local result = REG.OnChoiceSelectEx(act)

        expect(result):toBe(nil)

        teardown()
    end)

    test("returns nil when choice_id is nil", function()
        setup()

        SCENE.search = function(name, global_scene_name, attrs)
            return nil
        end

        local act = SHIORI_ACT.new(make_actors(), make_req(nil))
        local result = REG.OnChoiceSelectEx(act)

        expect(result):toBe(nil)

        teardown()
    end)

    test("returns nil when reference table is missing", function()
        setup()

        SCENE.search = function(name, global_scene_name, attrs)
            return nil
        end

        local req = {
            id = "OnChoiceSelectEx",
            method = "get",
            version = 30,
            -- no reference table
        }
        local act = SHIORI_ACT.new(make_actors(), req)
        local result = REG.OnChoiceSelectEx(act)

        expect(result):toBe(nil)

        teardown()
    end)

    -- ================================================================
    -- 条件漏れ
    -- ================================================================
    --- scope（ローカルは名前・グローバルは "<global>"）ごとの戻り値 { result, miss } で SCENE.search を差し替える
    local function stub_search(results, calls)
        SCENE.search = function(name, global_scene_name, act)
            local scope = global_scene_name or "<global>"
            if calls then calls[#calls + 1] = { name = name, scope = scope, act = act } end
            local r = results[name .. "@" .. scope] or {}
            return r[1], r[2]
        end
    end
    local UNMET = { nil, "unmet" }
    local function hit(text)
        return { { func = function(act) act.sakura:talk(text) end } }
    end

    --- ハンドラを呼び、投げた値を返す（投げなければ nil と戻り値）
    local function raised_by(act)
        local ok, err = pcall(REG.OnChoiceSelectEx, act)
        if ok then return nil, err end
        return err
    end

    test("passes act to both choice searches (2.6)", function()
        setup()
        local calls = {}
        stub_search({}, calls)
        STORE.last_global_scene = "Scope"
        local act = SHIORI_ACT.new(make_actors(), make_req("c"))
        REG.OnChoiceSelectEx(act)

        local seen = {}
        for _, c in ipairs(calls) do
            if c.name == "c" then seen[#seen + 1] = c.act == act end
        end
        expect(table.concat({ tostring(seen[1]), tostring(seen[2]) }, ",")):toBe("true,true")
        teardown()
    end)

    test("local unmet and global not found raises SCENE_UNMET stop error (3.2)", function()
        setup()
        stub_search({ ["c@Scope"] = UNMET })
        STORE.last_global_scene = "Scope"
        local err = raised_by(SHIORI_ACT.new(make_actors(), make_req("c")))

        local FAILURE = require("pasta.failure")
        expect(FAILURE.is_raised(err)):toBe(true)
        expect(err.label):toBe(FAILURE.LABEL.SCENE_UNMET)
        expect(err.subject):toBe("OnChoiceSelectEx ＞c")
        teardown()
    end)

    test("local not found and global unmet raises SCENE_UNMET stop error (3.2)", function()
        setup()
        stub_search({ ["c@<global>"] = UNMET })
        STORE.last_global_scene = "Scope"
        local err = raised_by(SHIORI_ACT.new(make_actors(), make_req("c")))

        expect(require("pasta.failure").is_raised(err)):toBe(true)
        expect(err.subject):toBe("OnChoiceSelectEx ＞c")
        teardown()
    end)

    test("local unmet but global found runs the global scene (2.6)", function()
        setup()
        stub_search({ ["c@Scope"] = UNMET, ["c@<global>"] = hit("global ok") })
        STORE.last_global_scene = "Scope"
        local act = SHIORI_ACT.new(make_actors(), make_req("c"))
        local err, co = raised_by(act)

        expect(err):toBe(nil)
        expect(type(co)):toBe("thread")
        local ok, value = coroutine.resume(co, act)
        expect(ok):toBe(true)
        expect(value:find("global ok")):toBeTruthy()
        teardown()
    end)

    test("explicit OnChoiceSelectEx scene unmet goes on to choice routing (2.5, 3.3)", function()
        setup()
        stub_search({
            ["OnChoiceSelectEx@<global>"] = UNMET,
            ["c@<global>"] = hit("routed"),
        })
        STORE.last_global_scene = nil
        local act = SHIORI_ACT.new(make_actors(), make_req("c"))
        local err, co = raised_by(act)

        expect(err):toBe(nil)
        expect(type(co)):toBe("thread")
        local ok, value = coroutine.resume(co, act)
        expect(ok):toBe(true)
        expect(value:find("routed")):toBeTruthy()
        teardown()
    end)

    test("explicit scene unmet and choice not found stays 204 (3.3)", function()
        setup()
        stub_search({ ["OnChoiceSelectEx@<global>"] = UNMET })
        local err, result = raised_by(SHIORI_ACT.new(make_actors(), make_req("c")))

        expect(err):toBe(nil)
        expect(result):toBe(nil)
        teardown()
    end)

    -- ================================================================
    -- 特性化: ローカル優先・Reference2 のスコープでの条件漏れ・関数でない結果
    -- ================================================================
    test("local hit wins and global is not searched", function()
        setup()
        local calls = {}
        stub_search({ ["c@Scope"] = hit("local ok"), ["c@<global>"] = hit("global ng") }, calls)
        STORE.last_global_scene = "Scope"
        local act = SHIORI_ACT.new(make_actors(), make_req("c"))
        local err, co = raised_by(act)

        expect(err):toBe(nil)
        local scopes = {}
        for _, c in ipairs(calls) do
            if c.name == "c" then scopes[#scopes + 1] = c.scope end
        end
        expect(table.concat(scopes, ",")):toBe("Scope")
        local ok, value = coroutine.resume(co, act)
        expect(ok):toBe(true)
        expect(value:find("local ok")):toBeTruthy()
        teardown()
    end)

    test("Reference2 scope unmet and global not found raises with the choice name", function()
        setup()
        STORE.scenes["出したシーン"] = {}
        STORE.last_global_scene = "最後のシーン"
        stub_search({ ["c@出したシーン"] = UNMET })
        local req = make_req("c")
        req.reference[2] = "出したシーン"
        local err = raised_by(SHIORI_ACT.new(make_actors(), req))

        expect(require("pasta.failure").is_raised(err)):toBe(true)
        expect(err.subject):toBe("OnChoiceSelectEx ＞c")
        teardown()
    end)

    test("non-string Reference2 falls back to last_global_scene", function()
        setup()
        STORE.last_global_scene = "最後のシーン"

        expect(capture_scopes(42)):toBe("最後のシーン,<global>")

        teardown()
    end)

    test("result without a function stays 204", function()
        setup()
        stub_search({ ["c@<global>"] = { { func = "not a function" } } })
        local err, result = raised_by(SHIORI_ACT.new(make_actors(), make_req("c")))

        expect(err):toBe(nil)
        expect(result):toBe(nil)
        teardown()
    end)

    -- ================================================================
    -- リンクのクリック（OnAnchorSelectEx）
    -- ================================================================
    local function anchor_req(target, scope)
        return {
            id = "OnAnchorSelectEx",
            method = "get",
            version = 30,
            reference = { [0] = "表示", [1] = target, [2] = scope },
        }
    end

    local function anchor_act(target, scope)
        return SHIORI_ACT.new(make_actors(), anchor_req(target, scope))
    end

    local function output_of(co, act)
        local ok, value = coroutine.resume(co, act)
        expect(ok):toBe(true)
        return value
    end

    test("anchor click runs the target scene", function()
        setup()
        stub_search({ ["c@<global>"] = hit("linked") })
        local act = anchor_act("c")

        expect(output_of(REG.OnAnchorSelectEx(act), act):find("linked")):toBeTruthy()
        teardown()
    end)

    test("explicit OnAnchorSelectEx scene wins over the target", function()
        setup()
        local calls = {}
        stub_search({ ["OnAnchorSelectEx@<global>"] = hit("explicit"), ["c@<global>"] = hit("linked") }, calls)
        local act = anchor_act("c")

        expect(output_of(REG.OnAnchorSelectEx(act), act):find("explicit")):toBeTruthy()
        for _, c in ipairs(calls) do
            expect(c.name):toBe("OnAnchorSelectEx")
        end
        teardown()
    end)

    test("author's OnAnchorSelectEx handler is not overwritten", function()
        setup()
        local mine = function() end
        REG.OnAnchorSelectEx = mine
        package.loaded["pasta.shiori.event.choice_select"] = nil
        require("pasta.shiori.event.choice_select")

        expect(REG.OnAnchorSelectEx):toBe(mine)
        teardown()
    end)

    test("anchor click without a target is 204 and keeps the carried values", function()
        setup()
        stub_search({})
        local carry, memo = { c = {} }, { target = "時間切れ" }
        STORE.choice_carry, STORE.choice_timeout = carry, memo

        expect(REG.OnAnchorSelectEx(anchor_act("c"))):toBe(nil)
        require("pasta.choice_timeout").commit_returned(anchor_req("c"), "SHIORI/3.0 204 No Content\r\n\r\n")
        expect(STORE.choice_carry):toBe(carry)
        expect(STORE.choice_timeout):toBe(memo)
        STORE.choice_carry, STORE.choice_timeout = nil, nil
        teardown()
    end)

    test("anchor condition miss raises SCENE_UNMET with OnAnchorSelectEx", function()
        setup()
        stub_search({ ["c@<global>"] = UNMET })
        local ok, err = pcall(REG.OnAnchorSelectEx, anchor_act("c"))

        local FAILURE = require("pasta.failure")
        expect(ok):toBe(false)
        expect(err.label):toBe(FAILURE.LABEL.SCENE_UNMET)
        expect(err.subject):toBe("OnAnchorSelectEx ＞c")
        teardown()
    end)

    local function anchor_scopes(ref2)
        local calls, scopes = {}, {}
        stub_search({}, calls)
        STORE.last_global_scene = "最後のシーン"
        REG.OnAnchorSelectEx(anchor_act("c", ref2))
        for _, c in ipairs(calls) do
            if c.name == "c" then scopes[#scopes + 1] = c.scope end
        end
        return table.concat(scopes, ",")
    end

    test("anchor click without Reference2 searches like a hand-written choice", function()
        setup()
        expect(anchor_scopes(nil)):toBe("最後のシーン,<global>")
        teardown()
    end)

    test("anchor click with an unregistered Reference2 searches like a hand-written choice", function()
        setup()
        expect(anchor_scopes("無いシーン")):toBe("最後のシーン,<global>")
        teardown()
    end)

    -- ================================================================
    -- Handler registration
    -- ================================================================
    test("handler is registered as REG.OnChoiceSelectEx", function()
        setup()

        expect(type(REG.OnChoiceSelectEx)):toBe("function")

        teardown()
    end)
end)
