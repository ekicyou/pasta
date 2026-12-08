-- 演劇と設定の間のイベント（シーンの探し方・続き・進める・出し直し）のテスト
--
-- STORE.scenes はスイート間で共有されるため、衝突しない接頭辞 "pev_" を使う。
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

local RELOAD = {
    "pasta.shiori.entry",
    "pasta.shiori.event",
    "pasta.shiori.event.register",
    "pasta.shiori.event.callback",
    "pasta.shiori.event.boot",
    "pasta.shiori.event.choice_select",
    "pasta.shiori.event.choice_timeout",
    "pasta.shiori.event.second_change",
    "pasta.shiori.event.sys_resume",
    "pasta.shiori.event.mouse",
    "pasta.shiori.event.scene_play",
    "pasta.shiori.event.external_control",
    "pasta.shiori.event.play",
    "pasta.shiori.event.virtual_dispatcher",
    "pasta.shiori.res",
    "pasta.shiori.stop",
    "pasta.shiori.act",
    "pasta.shiori.sakura_builder",
    "pasta.act",
    "pasta.actor",
    "pasta.scene",
    "pasta.word",
    "pasta.global",
    "pasta.store",
    "pasta.config",
    "pasta.save",
}
for _, name in ipairs(RELOAD) do
    package.loaded[name] = nil
end

local ENTRY = require("pasta.shiori.entry")
local CALLBACK = require("pasta.shiori.event.callback")
local DISPATCHER = require("pasta.shiori.event.virtual_dispatcher")
local MOUSE = require("pasta.shiori.event.mouse")
local CLOCK = require("pasta.shiori.clock")
local CHOICE_TIMEOUT = require("pasta.choice_timeout")
local SCENE = require("pasta.scene")
local STORE = require("pasta.store")
local PILLAR = require("pasta.pillar")
local PLAY = require("pasta.play")

local PREFIX = "pev_"

-- 登録名 → { written, mode, cond, locals = { 書いた名前 → 登録名 } }。globals は登録した順
local defs, globals = {}, {}

local function staged_mode(mode)
    return mode == "演劇" or mode == "設定"
end

-- @pasta_search の代役。ローカルは書いた名前どおり、グローバルは cond と staged の絞りを Rust と同じに見る
local function pick(name, gsn, var, staged)
    if gsn then
        local d = defs[gsn]
        local key = d and d.locals[name]
        if key then return gsn, key end
        return nil
    end
    for _, global in ipairs(globals) do
        local d = defs[global]
        if d.written == name
            and (not staged or staged_mode(d.mode))
            and (d.cond == nil or (var ~= nil and d.cond(var))) then
            return global, "__start__"
        end
    end
    return nil
end

local SEARCH = {
    search_scene = function(_, name, gsn, var, _save, _how, staged)
        return pick(name, gsn, var, staged)
    end,
    search_scene_exact = function(_, name, gsn, var, _save, staged)
        return pick(name, gsn, var, staged)
    end,
}

local count = 0

--- 生成コードと同じ形でグローバルシーンを作る
--- @param written string 書いた名前
--- @param mode string|nil ＆再生モード の値
--- @param body fun(act: table)
--- @param cond fun(var: table): boolean|nil 条件（＆＄ｒ４＝「ドア」 など）
--- @return string 登録名
local function scene(written, mode, body, cond)
    count = count + 1
    local global = PREFIX .. written .. "_" .. count
    local SCN = SCENE.create_global_table(global)
    SCENE.register(global, "__start__", function(act, ...)
        act:init_scene(SCN, written, nil, "__start__", { ... }, nil)
        act:clear_spot()
        act:set_spot("さくら", 0)
        act:set_spot("うにゅう", 1)
        return body(act)
    end)
    SCENE.set_attrs(SCN, "__start__", mode and { { key = "再生モード", value = mode } } or {})
    defs[global] = { written = written, mode = mode, cond = cond, locals = {} }
    globals[#globals + 1] = global
    return global
end

--- グローバルにローカルシーンを足す
local function local_scene(global, written, body)
    local key = written .. "_1"
    local SCN = SCENE.create_global_table(global)
    SCENE.register(global, key, function(act, ...)
        act:init_scene(SCN, defs[global].written, written, key, { ... }, nil)
        return body(act)
    end)
    SCENE.set_attrs(SCN, key, {})
    defs[global].locals[written] = key
    return key
end

local function say(act, actor, text)
    act:line()
    act:actor_proxy(actor):talk(text)
end

local function reset_state()
    STORE.reset()
    CALLBACK.reset()
    DISPATCHER._reset()
    MOUSE._reset()
    CLOCK._reset()
    PILLAR._reset()
    PLAY._register()
    PLAY._reset()
    CHOICE_TIMEOUT.take()
    STORE.actors = {
        ["さくら"] = { name = "さくら", spot = 0 },
        ["うにゅう"] = { name = "うにゅう", spot = 1 },
    }
    defs, globals = {}, {}
end

local function with_env(fn)
    local saved = package.loaded["@pasta_search"]
    package.loaded["@pasta_search"] = SEARCH
    reset_state()
    local ok, err = pcall(fn)
    reset_state()
    package.loaded["@pasta_search"] = saved
    if not ok then error(err, 0) end
end

--- 確定した走り方を、global の頭のシーンで置く
local function stepping_at(mode, global)
    STORE.play.mode = mode
    STORE.play.here = { global = global, local_key = "__start__", scene_name = defs[global].written }
end

local function request(id, reference)
    return ENTRY.request({
        id = id, method = "get", version = 30, reference = reference or {},
        security_level = "local", dic = { ["X-Pasta-Time"] = "1" },
    })
end

local function has(response, text)
    return response:find(text, 1, true) ~= nil
end

local NO_CONTENT = "SHIORI/3.0 204 No Content\r\nCharset: UTF-8\r\nSender: Pasta\r\nSecurityLevel: local\r\n\r\n"

describe("演劇と設定の間のイベントのシーンの探し方", function()
    test("今のシーンのグローバルのローカルを、グローバルより先に選ぶ", function()
        with_env(function()
            local stage = scene("第一章", "演劇", function(act) say(act, "さくら", "むかしむかし。") end)
            local_scene(stage, "OnMouseClick", function(act) say(act, "さくら", "ローカルの反応。") end)
            scene("OnMouseClick", "演劇", function(act) say(act, "さくら", "グローバルの反応。") end)
            stepping_at("演劇", stage)
            local res = request("OnMouseClick")
            expect(has(res, "ローカルの反応。")):toBe(true)
            expect(has(res, "グローバルの反応。")):toBe(false)
        end)
    end)

    test("今のシーンのローカルは、＆再生モードを書いていなくても選ぶ（設定の間も）", function()
        with_env(function()
            local setting = scene("設定画面", "設定", function(act) say(act, "さくら", "設定です。") end)
            local_scene(setting, "OnPevKey", function(act) say(act, "さくら", "キーの反応。") end)
            stepping_at("設定", setting)
            expect(has(request("OnPevKey"), "キーの反応。")):toBe(true)
        end)
    end)

    test("＆再生モードの無いグローバルは選ばれず、演劇か設定のグローバルだけが選ばれる", function()
        with_env(function()
            local stage = scene("第一章", "演劇", function(act) say(act, "さくら", "むかしむかし。") end)
            scene("OnPevPlain", nil, function(act) say(act, "さくら", "トークの反応。") end)
            stepping_at("演劇", stage)
            expect(request("OnPevPlain")):toBe(NO_CONTENT)
            scene("OnPevPlain", "設定", function(act) say(act, "さくら", "設定の反応。") end)
            local res = request("OnPevPlain")
            expect(has(res, "設定の反応。")):toBe(true)
            expect(has(res, "トークの反応。")):toBe(false)
        end)
    end)

    test("OnMouseClick は Reference4 を条件（＆＄ｒ４＝「ドア」）で見て選ぶ", function()
        with_env(function()
            local stage = scene("第一章", "演劇", function(act) say(act, "さくら", "むかしむかし。") end)
            scene("OnMouseClick", "演劇", function(act) say(act, "さくら", "ドアを開けた。") end,
                function(var) return var["ｒ４"] == "ドア" end)
            stepping_at("演劇", stage)
            expect(request("OnMouseClick", { [3] = "0", [4] = "窓" })):toBe(NO_CONTENT)
            expect(has(request("OnMouseClick", { [3] = "0", [4] = "ドア" }), "ドアを開けた。")):toBe(true)
        end)
    end)

    test("トークの間は、今のまま＆再生モードの無いグローバルを選ぶ", function()
        with_env(function()
            scene("OnPevPlain", nil, function(act) say(act, "さくら", "トークの反応。") end)
            expect(has(request("OnPevPlain"), "トークの反応。")):toBe(true)
        end)
    end)

    test("完全一致の道（近道）も、ローカル → 絞ったグローバルの順で探す", function()
        with_env(function()
            local stage = scene("第一章", "演劇", function(act) say(act, "さくら", "むかしむかし。") end)
            scene("つっつき反応その他", nil, function(act) say(act, "さくら", "トークのつつき。") end)
            stepping_at("演劇", stage)
            local act = require("pasta.shiori.act").new(STORE.actors, { id = "OnMouseDoubleClick" })
            expect(SCENE.co_exec_event_exact(act, "つっつき反応その他")):toBeNil()
            local_scene(stage, "つっつき反応その他", function(a) say(a, "さくら", "場面のつつき。") end)
            expect(type(SCENE.co_exec_event_exact(act, "つっつき反応その他"))):toBe("thread")
            local res = request("OnMouseDoubleClick", { [4] = "" })
            expect(has(res, "場面のつつき。")):toBe(true)
        end)
    end)

    test("おすすめメニューと開発の操作の完全一致の引き方は、演劇の間も絞らない", function()
        with_env(function()
            local stage = scene("第一章", "演劇", function(act) say(act, "さくら", "むかしむかし。") end)
            scene("おすすめの飛び先", nil, function(act) say(act, "さくら", "飛んだ。") end)
            stepping_at("演劇", stage)
            expect(type(SCENE.co_exec_exact("おすすめの飛び先"))):toBe("thread")
        end)
    end)

    test("選択肢の飛び先は、演劇の間も＆再生モードの無いグローバルへ飛ぶ", function()
        with_env(function()
            local stage = scene("第一章", "演劇", function(act) say(act, "さくら", "むかしむかし。") end)
            scene("選んだ先", nil, function(act) say(act, "さくら", "選ばれた。") end)
            stepping_at("演劇", stage)
            expect(has(request("OnChoiceSelectEx", { [0] = "選ぶ", [1] = "選んだ先" }), "選ばれた。")):toBe(true)
        end)
    end)
end)

describe("演劇の間のイベントで選ばれたシーン", function()
    test("アクション行の 1 本を返したローカルが今のシーンになる", function()
        with_env(function()
            local stage = scene("第一章", "演劇", function(act) say(act, "さくら", "むかしむかし。") end)
            local key = local_scene(stage, "OnMouseClick", function(act) say(act, "さくら", "ローカルの反応。") end)
            stepping_at("演劇", stage)
            request("OnMouseClick")
            expect(STORE.play.here.global):toBe(stage)
            expect(STORE.play.here.local_key):toBe(key)
        end)
    end)

    test("字の無いアクション行（表情だけ）の 1 本でも、待っていた続きを置き換える", function()
        with_env(function()
            local stage = scene("第一章", "演劇", function(act) say(act, "さくら", "むかしむかし。") end)
            local_scene(stage, "OnMouseClick", function(act)
                act:line()
                act:actor_proxy("さくら"):sakura_script("\\s[5]")
                say(act, "さくら", "続き。")
            end)
            stepping_at("演劇", stage)
            local old = coroutine.create(function() coroutine.yield("x") end)
            coroutine.resume(old)
            STORE.co_scene = old
            local res = request("OnMouseClick")
            expect(has(res, "\\s[5]")):toBe(true)
            expect(STORE.co_scene ~= old):toBe(true)
            expect(type(STORE.co_scene)):toBe("thread")
        end)
    end)

    test("同じローカルのイベントがもう一度届くと、頭から走らせる", function()
        with_env(function()
            local stage = scene("第一章", "演劇", function(act) say(act, "さくら", "むかしむかし。") end)
            local_scene(stage, "OnMouseClick", function(act)
                say(act, "さくら", "一行目。")
                say(act, "さくら", "二行目。")
            end)
            stepping_at("演劇", stage)
            expect(has(request("OnMouseClick"), "一行目。")):toBe(true)
            local res = request("OnMouseClick")
            expect(has(res, "一行目。")):toBe(true)
            expect(has(res, "二行目。")):toBe(false)
        end)
    end)
end)

describe("演劇の間の中断のシーン", function()
    local EVENT = require("pasta.shiori.event")

    local function waiting_continuation()
        local old = coroutine.create(function() coroutine.yield("x") end)
        coroutine.resume(old)
        STORE.co_scene = old
        return old
    end

    test("柱を書いた中断のシーンは 1 行ずつ進み、割り込みの 1 本に中断の ！クリック待ち が効く", function()
        with_env(function()
            local stage = scene("第一章", "演劇", function(act) say(act, "さくら", "むかしむかし。") end)
            scene("OnPevPoke", "演劇", function(act)
                act:line()
                act:cue("クリック待ち", nil, { n = 1, "500" })
                act:actor_proxy("さくら"):talk("反応。")
            end)
            local chudan = scene("チェイントーク中断", "演劇", function(act)
                act:line()
                act:cue("クリック待ち", nil, { n = 1, "3000" })
                act:actor_proxy("さくら"):talk("中断一。")
                say(act, "さくら", "中断二。")
            end)
            stepping_at("演劇", stage)
            local old = waiting_continuation()
            local res = request("OnPevPoke")
            expect(has(res, "中断一。")):toBe(true)
            expect(has(res, "中断二。")):toBe(false)
            expect(has(res, "反応。")):toBe(false)
            expect(has(res, "\\![timerraise,3000,1,OnPlayNext,")):toBe(true)
            expect(has(res, "timerraise,500,")):toBe(false)
            expect(STORE.play.here.global):toBe(chudan)
            expect(type(STORE.co_scene)):toBe("thread")
            expect(STORE.co_scene ~= old):toBe(true)
            local ok, next_unit = EVENT.drive(STORE.co_scene, nil)
            expect(ok):toBe(true)
            expect(has(next_unit, "中断二。")):toBe(true)
        end)
    end)

    test("＆再生モードの無い中断のシーンは、演劇の間は選ばれない", function()
        with_env(function()
            local stage = scene("第一章", "演劇", function(act) say(act, "さくら", "むかしむかし。") end)
            scene("OnPevPoke", "演劇", function(act) say(act, "さくら", "反応。") end)
            scene("チェイントーク中断", nil, function(act) say(act, "さくら", "トークの中断。") end)
            stepping_at("演劇", stage)
            local old = waiting_continuation()
            local res = request("OnPevPoke")
            expect(has(res, "反応。")):toBe(true)
            expect(has(res, "トークの中断。")):toBe(false)
            expect(STORE.co_scene ~= old):toBe(true)
        end)
    end)

    test("台詞を出さないシーンは、中断のシーンが置いた続きに触れない", function()
        with_env(function()
            local stage = scene("第一章", "演劇", function(act) say(act, "さくら", "むかしむかし。") end)
            scene("OnPevPoke", "演劇", function(act) say(act, "さくら", "反応。") end)
            scene("OnPevQuiet", "演劇", function() end)
            scene("チェイントーク中断", "演劇", function(act)
                say(act, "さくら", "中断一。")
                say(act, "さくら", "中断二。")
            end)
            stepping_at("演劇", stage)
            waiting_continuation()
            request("OnPevPoke")
            local kept = STORE.co_scene
            expect(type(kept)):toBe("thread")
            request("OnPevQuiet")
            expect(STORE.co_scene):toBe(kept)
        end)
    end)
end)

describe("続きのイベントと進める", function()
    local FRAME = require("pasta.play_frame")
    local SAVE = require("pasta.save")

    local function two_lines()
        return scene("OnPevStart", "演劇", function(act)
            say(act, "さくら", "一行目。")
            say(act, "さくら", "二行目。")
        end)
    end

    local function wait_id(res)
        return res:match("OnPlayNext,(%d+)%]")
    end

    test("ID が合う OnPlayNext で続きを再開する", function()
        with_env(function()
            two_lines()
            local id = wait_id(request("OnPevStart"))
            expect(STORE.play.wait.id):toBe(id)
            local res = request("OnPlayNext", { [0] = id })
            expect(has(res, "二行目。")):toBe(true)
            expect(has(res, "一行目。")):toBe(false)
        end)
    end)

    test("違う ID の OnPlayNext は何も返さず、続きを進めない", function()
        with_env(function()
            two_lines()
            local id = wait_id(request("OnPevStart"))
            local co = STORE.co_scene
            expect(request("OnPlayNext", { [0] = "999" })):toBe(NO_CONTENT)
            expect(STORE.co_scene):toBe(co)
            expect(STORE.play.wait.id):toBe(id)
            expect(has(request("OnPlayNext", { [0] = id }), "二行目。")):toBe(true)
        end)
    end)

    test("待ちが無い時と選択肢を待っている時の OnPlayNext は何も返さない", function()
        with_env(function()
            expect(request("OnPlayNext", { [0] = "1" })):toBe(NO_CONTENT)
            two_lines()
            request("OnPevStart")
            local co = STORE.co_scene
            STORE.play.wait = { id = "5", kind = "choice" }
            expect(request("OnPlayNext", { [0] = "5" })):toBe(NO_CONTENT)
            expect(STORE.co_scene):toBe(co)
        end)
    end)

    test("拾わなかった左クリックで進め、ほかのボタンでは進めない", function()
        with_env(function()
            two_lines()
            request("OnPevStart")
            expect(request("OnMouseClick", { [5] = "1" })):toBe(NO_CONTENT)
            expect(has(request("OnMouseClick", { [5] = "0" }), "二行目。")):toBe(true)
        end)
    end)

    test("Enter とスペースのキーで進め、ほかのキーでは何も返さない", function()
        with_env(function()
            scene("OnPevStart", "演劇", function(act)
                say(act, "さくら", "一行目。")
                say(act, "さくら", "二行目。")
                say(act, "さくら", "三行目。")
            end)
            request("OnPevStart")
            expect(request("OnKeyPress", { [0] = "a", [1] = "65" })):toBe(NO_CONTENT)
            expect(has(request("OnKeyPress", { [0] = "return", [1] = "13" }), "二行目。")):toBe(true)
            expect(has(request("OnKeyPress", { [0] = "", [1] = "32" }), "三行目。")):toBe(true)
        end)
    end)

    test("トークの間の拾わなかったクリックとキーは、続きが在っても何も返さない", function()
        with_env(function()
            local old = coroutine.create(function() coroutine.yield("x") end)
            coroutine.resume(old)
            STORE.co_scene = old
            expect(request("OnMouseClick", { [5] = "0" })):toBe(NO_CONTENT)
            expect(request("OnKeyPress", { [0] = "space", [1] = "32" })):toBe(NO_CONTENT)
            expect(request("OnPlayNext", { [0] = "1" })):toBe(NO_CONTENT)
            expect(STORE.co_scene):toBe(old)
        end)
    end)

    test("クリックを拾ったシーンが何も出さなければ、待ちをそのままにする", function()
        with_env(function()
            local stage = two_lines()
            local_scene(stage, "OnMouseClick", function() end)
            local id = wait_id(request("OnPevStart"))
            STORE.play.here = { global = stage, local_key = "__start__", scene_name = "OnPevStart" }
            local co = STORE.co_scene
            expect(request("OnMouseClick", { [5] = "0" })):toBe(NO_CONTENT)
            expect(STORE.play.wait.id):toBe(id)
            expect(STORE.co_scene):toBe(co)
            expect(has(request("OnPlayNext", { [0] = id }), "二行目。")):toBe(true)
        end)
    end)

    test("進めた 1 本には形 advance の頭と末尾が付く", function()
        with_env(function()
            FRAME.define_form("advance", function() return "<T>", "<H>" end)
            local ok, err = pcall(function()
                two_lines()
                local id = wait_id(request("OnPevStart"))
                local res = request("OnMouseClick", { [5] = "0" })
                expect(has(res, "<H>")):toBe(true)
                expect(has(res, "<T>\\e")):toBe(true)
                expect(id ~= nil):toBe(true)
            end)
            FRAME._reset()
            if not ok then error(err, 0) end
        end)
    end)

    test("入力のイベントで既読スキップモードを切にする", function()
        with_env(function()
            for _, id in ipairs({ "OnMouseClick", "OnMouseDoubleClick", "OnKeyPress" }) do
                SAVE["既読スキップモード"] = "入"
                request(id, { [0] = "a", [4] = "", [5] = "1" })
                expect(SAVE["既読スキップモード"]):toBe("切")
            end
            SAVE["既読スキップモード"] = nil
        end)
    end)

    test("選択肢のイベントで選択肢の待ちを消し、クリック待ちは残す", function()
        with_env(function()
            STORE.play.wait = { id = "3", kind = "choice" }
            request("OnChoiceTimeout", {})
            expect(STORE.play.wait):toBeNil()
            STORE.play.wait = { id = "4", kind = "click" }
            request("OnChoiceSelectEx", { [0] = "x", [1] = "pev_none" })
            expect(STORE.play.wait.id):toBe("4")
        end)
    end)
end)

describe("待っている 1 本の出し直し", function()
    local FRAME = require("pasta.play_frame")
    local CUE = require("pasta.cue")
    local CUE_STATE = require("pasta.cue_state")

    local function two_lines()
        return scene("OnPevStart", "演劇", function(act)
            say(act, "さくら", "一行目。そう。")
            say(act, "さくら", "二行目。")
        end)
    end

    local function wait_id(res)
        return res:match("OnPlayNext,(%d+)%]")
    end

    local function second(status)
        return ENTRY.request({
            id = "OnSecondChange", method = "get", version = 30, reference = {},
            security_level = "local", status = status, dic = { ["X-Pasta-Time"] = "1" },
        })
    end

    test("Status に talking も choosing も無ければ、同じ字を新しい ID のクリック待ちを付ける", function()
        with_env(function()
            two_lines()
            local first = request("OnPevStart")
            local id = wait_id(first)
            local co, line = STORE.co_scene, STORE.play.line
            local res = second("balloon(0=0)")
            local new_id = wait_id(res)
            expect(new_id ~= nil and new_id ~= id):toBe(true)
            expect(has(res, "一行目。そう。")):toBe(true)
            expect(has(res, "二行目。")):toBe(false)
            expect(has(res, "\\_q\\__v[disable]")):toBe(true)
            expect(has(res, "\\__v\\x\\![raise,OnPlayNext," .. new_id .. "]\\e")):toBe(true)
            expect(STORE.play.wait.id):toBe(new_id)
            expect(STORE.co_scene):toBe(co)
            expect(STORE.play.line):toBe(line)
        end)
    end)

    test("出し直しの後の OnPlayNext は新しい ID で進み、もとの ID では進まない", function()
        with_env(function()
            two_lines()
            local id = wait_id(request("OnPevStart"))
            local new_id = wait_id(second(""))
            expect(request("OnPlayNext", { [0] = id })):toBe(NO_CONTENT)
            local res = request("OnPlayNext", { [0] = new_id })
            expect(has(res, "二行目。")):toBe(true)
            expect(has(res, "一行目。")):toBe(false)
        end)
    end)

    test("出し直しを重ねても字は同じで、外見の全部書きは 1 回だけ", function()
        with_env(function()
            two_lines()
            request("OnPevStart")
            local a = second("")
            local b = second("")
            local _, n = b:gsub("\\!%[reset,zorder%]", "")
            expect(n):toBe(1)
            expect(a:gsub("OnPlayNext,%d+", "")):toBe((b:gsub("OnPlayNext,%d+", "")))
        end)
    end)

    test("待っている 1 本の時点のアクター状態を全部書く", function()
        with_env(function()
            two_lines()
            request("OnPevStart")
            local def = CUE.def("位置")
            STORE.play.wait.actors[CUE_STATE.key_of(def, "さくら")] =
                { head = def.head, target = "さくら", args = { "10", "20" }, actor = true }
            local res = second("")
            expect(has(res, "--X=10")):toBe(true)
            expect(has(res, "\\![set,scaling,100]")):toBe(true)
            expect(has(res, "\\![reset,zorder]")):toBe(true)
            expect(CUE_STATE.get(CUE_STATE.key_of(def, "さくら")).args[1]):toBe("10")
        end)
    end)

    local function timed_lines(args)
        return scene("OnPevStart", "演劇", function(act)
            act:line()
            act:cue("クリック待ち", nil, args)
            act:actor_proxy("さくら"):talk("一行目。")
            say(act, "さくら", "二行目。")
        end)
    end

    test("時間付きのクリック待ちは、同じ時間と新しい ID で出し直し、重ねても同じ", function()
        with_env(function()
            timed_lines({ n = 1, "3000" })
            local id = wait_id(request("OnPevStart"))
            for _ = 1, 2 do
                local res = second("")
                local new_id = res:match("timerraise,3000,1,OnPlayNext,(%d+)%]")
                expect(new_id ~= nil and new_id ~= id):toBe(true)
                expect(has(res, "\\![raise,OnPlayNext," .. new_id .. "]\\e")):toBe(true)
                id = new_id
            end
        end)
    end)

    test("引数の無い ！クリック待ち は、オートでも時間を付けずに出し直す", function()
        with_env(function()
            local SAVE = require("pasta.save")
            SAVE["クリック待ちモード"], SAVE["クリック待ち時間"] = "オート", 2000
            local ok, err = pcall(function()
                timed_lines({ n = 0 })
                local first = request("OnPevStart")
                expect(has(first, "timerraise")):toBe(false)
                local res = second("")
                expect(has(res, "timerraise")):toBe(false)
                expect(has(res, "\\x\\![raise,OnPlayNext,")):toBe(true)
            end)
            SAVE["クリック待ちモード"], SAVE["クリック待ち時間"] = nil, nil
            if not ok then error(err, 0) end
        end)
    end)

    test("Status に talking か choosing が在れば何も返さず、待ちを変えない", function()
        with_env(function()
            two_lines()
            local id = wait_id(request("OnPevStart"))
            expect(second("talking,balloon(0=0)")):toBe(NO_CONTENT)
            expect(second("choosing")):toBe(NO_CONTENT)
            expect(STORE.play.wait.id):toBe(id)
        end)
    end)

    test("待ちが無ければ何も返さない", function()
        with_env(function()
            expect(second("")):toBe(NO_CONTENT)
        end)
    end)

    test("選択肢待ちの出し直しは、同じ選択肢を付け、選択肢の待ちを置き直す", function()
        with_env(function()
            scene("OnPevStart", "演劇", function(act)
                say(act, "さくら", "どうする？")
                act:choice("pev_yes", "はい")
                say(act, "さくら", "後。")
            end)
            request("OnPevStart")
            expect(STORE.play.wait.kind):toBe("choice")
            local res = second("")
            expect(has(res, "どうする？")):toBe(true)
            expect(has(res, "\\q[はい,pev_yes")):toBe(true)
            expect(has(res, "\\x")):toBe(false)
            expect(STORE.play.wait.kind):toBe("choice")
        end)
    end)

    test("戻る時の 1 本目は字も \\x も無く、末尾で続きのイベントを打つ", function()
        with_env(function()
            local act = require("pasta.shiori.act").new(STORE.actors, nil)
            local here = { global = "g", local_key = "__start__", scene_name = "g" }
            local token = { { type = "raw_script", text = "\\![set,x]" } }
            local script = FRAME.return_script(act, token, here, 3)
            expect(script:find("\\x", 1, true)):toBeNil()
            expect(script:match("\\!%[raise,OnPlayNext,%d+%]\\e$") ~= nil):toBe(true)
            expect(has(script, "\\![set,x]")):toBe(true)
        end)
    end)
end)

describe("演劇と設定の間の自動のおしゃべり", function()
    local GLOBAL = require("pasta.global")
    local BASE = 1702648800
    local HOUR = 3600

    local function act_at(unix)
        return { token = {}, req = { id = "OnSecondChange", status = "idle", date = { unix = unix, hour = 15 } } }
    end

    local function ready()
        DISPATCHER._set_scene_executor(function(event_name)
            return coroutine.create(function() return event_name end)
        end)
        DISPATCHER.dispatch(act_at(BASE))
        DISPATCHER.dispatch(act_at(BASE))
    end

    for _, mode in ipairs({ "演劇", "設定" }) do
        test(mode .. "の間は時報もランダムトークも出ず、トークへ戻れば出る", function()
            with_env(function()
                ready()
                STORE.play.mode = mode
                expect(DISPATCHER.dispatch(act_at(BASE + HOUR))):toBe(nil)
                expect(DISPATCHER.dispatch(act_at(BASE + HOUR + 600))):toBe(nil)
                STORE.play.mode = "トーク"
                expect(type(DISPATCHER.dispatch(act_at(BASE + HOUR + 601)))):toBe("thread")
            end)
        end)
    end

    test("演劇の間は続きのタイマーも出ず、続きは捨てない", function()
        with_env(function()
            ready()
            local co = coroutine.create(function() end)
            STORE.co_scene = co
            STORE.play.mode = "演劇"
            expect(DISPATCHER.dispatch(act_at(BASE + 600))):toBe(nil)
            expect(STORE.co_scene):toBe(co)
        end)
    end)

    test("＞自動トーク再開は止めの印を解くが、演劇の間は出ないまま", function()
        with_env(function()
            ready()
            GLOBAL.pause_auto_talk(nil)
            STORE.play.mode = "演劇"
            GLOBAL.resume_auto_talk(act_at(BASE + 10))
            expect(STORE.auto_talk_paused):toBe(false)
            expect(DISPATCHER.dispatch(act_at(BASE + HOUR))):toBe(nil)
            expect(DISPATCHER.dispatch(act_at(BASE + HOUR + 600))):toBe(nil)
        end)
    end)
end)
