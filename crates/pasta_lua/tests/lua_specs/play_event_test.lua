-- 1 行ずつの走り方のイベント（シーンの探し方・続き・進める・出し直し）のテスト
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
        return body(act, ...)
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
        return body(act, ...)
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

describe("1 行ずつの走り方のイベントのシーンの探し方", function()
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
end)

describe("ローカルシーンの行を待っている間のイベント", function()
    local LEFT = { [5] = "0" }

    -- 促す 1 行の場面と、2 行の答え。back なら答えの最後で場面の頭へ戻る
    local function waiting_scene(back)
        local stage
        stage = scene("OnPevWait", "演劇", function(act) say(act, "さくら", "どこかを押して。") end)
        local_scene(stage, "OnMouseClick", function(act)
            say(act, "さくら", "答えの一行目。")
            say(act, "さくら", "答えの二行目。")
            if back then return SCENE.get(stage, "__start__")(act) end
        end)
        return stage
    end

    test("答えの行を待っている間のクリックは、今のシーンのローカルを選ばず、進める", function()
        with_env(function()
            waiting_scene(false)
            expect(has(request("OnPevWait"), "どこかを押して。")):toBe(true)
            expect(has(request("OnMouseClick", LEFT), "答えの一行目。")):toBe(true)
            local res = request("OnMouseClick", LEFT)
            expect(has(res, "答えの二行目。")):toBe(true)
            expect(has(res, "答えの一行目。")):toBe(false)
        end)
    end)

    test("完全一致の道（近道）も、答えの行を待っている間は今のシーンのローカルを選ばない", function()
        with_env(function()
            local stage = waiting_scene(false)
            local_scene(stage, "つっつき反応その他", function(a) say(a, "さくら", "場面のつつき。") end)
            request("OnPevWait")
            local act = require("pasta.shiori.act").new(STORE.actors, { id = "OnMouseDoubleClick" })
            expect(type(SCENE.co_exec_event_exact(act, "つっつき反応その他"))):toBe("thread")
            request("OnMouseClick", LEFT)
            expect(SCENE.co_exec_event_exact(act, "つっつき反応その他")):toBeNil()
        end)
    end)

    test("答えが最後の行の ＞ で場面の頭へ戻れば、また選ぶ", function()
        with_env(function()
            waiting_scene(true)
            request("OnPevWait")
            request("OnMouseClick", LEFT)
            expect(has(request("OnMouseClick", LEFT), "答えの二行目。")):toBe(true)
            expect(has(request("OnMouseClick", LEFT), "どこかを押して。")):toBe(true)
            expect(has(request("OnMouseClick", LEFT), "答えの一行目。")):toBe(true)
        end)
    end)

    test("場面が終わった後と、答えが ＞ なしで終わった後は、今までどおり選ぶ", function()
        with_env(function()
            waiting_scene(false)
            request("OnPevWait")
            request("OnKeyPress", { [0] = "return" })
            expect(STORE.play.wait):toBeNil()
            expect(has(request("OnMouseClick", LEFT), "答えの一行目。")):toBe(true)
            expect(has(request("OnMouseClick", LEFT), "答えの二行目。")):toBe(true)
            request("OnMouseClick", LEFT)
            expect(STORE.play.wait):toBeNil()
            expect(has(request("OnMouseClick", LEFT), "答えの一行目。")):toBe(true)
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

    local function timed_last()
        return scene("OnPevStart", "演劇", function(act)
            say(act, "さくら", "一行目。")
            act:line()
            act:cue("クリック待ち", nil, { n = 1, "1500" })
            act:actor_proxy("さくら"):talk("二行目。")
        end)
    end

    test("最後の行の時間付きのクリック待ちは、続きのイベントに頼らず、時間の待ちで終わる", function()
        with_env(function()
            timed_last()
            local res = request("OnPlayNext", { [0] = wait_id(request("OnPevStart")) })
            local id = wait_id(res)
            expect(has(res, "二行目。\\_w[1500]\\![raise,OnPlayNext," .. id .. "]\\e")):toBe(true)
            expect(has(res, "timerraise")):toBe(false)
            expect(has(res, "\\x")):toBe(false)
            expect(request("OnPlayNext", { [0] = id })):toBe(NO_CONTENT)
            expect(STORE.play.wait):toBeNil()
        end)
    end)

    test("最後の行の時間付きのクリック待ちの出し直しも、時間の待ちで終わる", function()
        with_env(function()
            timed_last()
            request("OnPlayNext", { [0] = wait_id(request("OnPevStart")) })
            local res = ENTRY.request({
                id = "OnSecondChange", method = "get", version = 30, reference = {},
                security_level = "local", status = "", dic = { ["X-Pasta-Time"] = "1" },
            })
            expect(has(res, "\\_w[1500]\\![raise,OnPlayNext," .. wait_id(res) .. "]\\e")):toBe(true)
            expect(has(res, "timerraise")):toBe(false)
        end)
    end)

    test("最後の行の時間の無いクリック待ちの OnPlayNext は、何も返さない", function()
        with_env(function()
            two_lines()
            local res = request("OnPlayNext", { [0] = wait_id(request("OnPevStart")) })
            expect(request("OnPlayNext", { [0] = wait_id(res) })):toBe(NO_CONTENT)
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

    local function with_skip(read, fn)
        with_env(function()
            local saved_read, saved_mode = SAVE.pasta_read, SAVE["既読スキップモード"]
            SAVE.pasta_read, SAVE["既読スキップモード"] = read, "入"
            local ok, err = pcall(fn)
            SAVE.pasta_read, SAVE["既読スキップモード"] = saved_read, saved_mode
            if not ok then error(err, 0) end
        end)
    end

    test("既読スキップモードが入のまま選択肢に着いても切にせず、選んだ先の既読の行を飛ばし、未読の行で止まって切にする", function()
        with_skip({ pev_branch = { ["1"] = true, ["2"] = true } }, function()
            scene("OnPevStart", "演劇", function(act)
                say(act, "さくら", "どうする？")
                act:choice("pev_branch", "はい")
            end)
            scene("pev_branch", "演劇", function(act)
                say(act, "さくら", "一行目。")
                say(act, "さくら", "二行目。")
                say(act, "さくら", "三行目。")
            end)
            local asked = request("OnPevStart")
            expect(has(asked, "\\q[はい,pev_branch")):toBe(true)
            expect(has(asked, "\\_q")):toBe(false)
            expect(STORE.play.wait.kind):toBe("choice")
            expect(SAVE["既読スキップモード"]):toBe("入")

            local first = request("OnChoiceSelectEx", { [0] = "はい", [1] = "pev_branch" })
            expect(has(first, "\\_q")):toBe(true)
            expect(has(first, "一行目。")):toBe(true)
            expect(has(first, "\\x")):toBe(false)
            local second = request("OnPlayNext", { [0] = wait_id(first) })
            expect(has(second, "二行目。")):toBe(true)
            expect(has(second, "\\x")):toBe(false)
            expect(SAVE["既読スキップモード"]):toBe("入")

            local unread = request("OnPlayNext", { [0] = wait_id(second) })
            expect(has(unread, "三行目。")):toBe(true)
            expect(has(unread, "\\_q")):toBe(false)
            expect(has(unread, "\\x")):toBe(true)
            expect(SAVE["既読スキップモード"]):toBe("切")
        end)
    end)

    test("演劇のシーンが終わって反応を待っている間の押下は既読スキップモードを切にせず、既読の答えを飛ばす", function()
        with_skip({ OnPevWait = { ["1"] = true }, ["OnPevWait・OnMouseClick"] = { ["1"] = true } }, function()
            local stage = scene("OnPevWait", "演劇", function(act) say(act, "さくら", "どこかを押して。") end)
            local_scene(stage, "OnMouseClick", function(act)
                say(act, "さくら", "答えの一行目。")
                say(act, "さくら", "答えの二行目。")
            end)
            local prompt = request("OnPevWait")
            expect(has(prompt, "\\_q")):toBe(true)
            expect(request("OnPlayNext", { [0] = wait_id(prompt) })):toBe(NO_CONTENT)
            expect(STORE.play.mode):toBe("演劇")
            expect(STORE.play.wait):toBeNil()

            local answer = request("OnMouseClick", { [5] = "0" })
            expect(has(answer, "答えの一行目。")):toBe(true)
            expect(has(answer, "\\_q")):toBe(true)
            expect(has(answer, "\\x")):toBe(false)
            expect(SAVE["既読スキップモード"]):toBe("入")

            local unread = request("OnPlayNext", { [0] = wait_id(answer) })
            expect(has(unread, "答えの二行目。")):toBe(true)
            expect(has(unread, "\\x")):toBe(true)
            expect(SAVE["既読スキップモード"]):toBe("切")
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

    local function parallel_lines()
        return scene("OnPevStart", "演劇", function(act)
            say(act, "さくら", "\\![parallel,1]\\s[3]\\_w[300]")
            say(act, "さくら", "わっ、いつから。")
            say(act, "さくら", "次の行。")
        end)
    end

    test("パラレルの印の単語の行と次の行の 1 本は、出し直しで区間だけを縮め、台詞を残す", function()
        with_env(function()
            parallel_lines()
            local first = request("OnPevStart")
            expect(has(first, "\\_w[300]")):toBe(true)
            expect(has(first, "わっ、いつから。")):toBe(true)
            local res = second("")
            expect(has(res, "\\s[3]")):toBe(true)
            expect(has(res, "\\_w[300]")):toBe(false)
            expect(has(res, "わっ、いつから。")):toBe(true)
            expect(has(res, "parallel")):toBe(false)
        end)
    end)

    test("既読のパラレルの印の単語の行と次の行の 1 本は、既読スキップで区間だけを縮め、台詞を残す", function()
        with_env(function()
            local SAVE = require("pasta.save")
            local saved = SAVE["既読スキップモード"]
            parallel_lines()
            request("OnPevStart")
            SAVE["既読スキップモード"] = "入"
            local res = request("OnPevStart")
            SAVE["既読スキップモード"] = saved
            expect(has(res, "\\_q")):toBe(true)
            expect(has(res, "\\s[3]")):toBe(true)
            expect(has(res, "\\_w[300]")):toBe(false)
            expect(has(res, "わっ、いつから。")):toBe(true)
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

    test("演劇のクリック待ちの出し直しは既読の 1 本で、既読スキップモードを切にしない", function()
        with_env(function()
            local SAVE = require("pasta.save")
            local saved = SAVE["既読スキップモード"]
            local ok, err = pcall(function()
                two_lines()
                request("OnPevStart")
                SAVE["既読スキップモード"] = "入"
                expect(wait_id(second("")) ~= nil):toBe(true)
                expect(SAVE["既読スキップモード"]):toBe("入")
            end)
            SAVE["既読スキップモード"] = saved
            if not ok then error(err, 0) end
        end)
    end)

    test("既読スキップモードが入なら、演劇の出し直しは押さずに進む形で、設定の出し直しはクリック待ちのまま", function()
        with_env(function()
            local SAVE = require("pasta.save")
            local saved = SAVE["既読スキップモード"]
            local ok, err = pcall(function()
                two_lines()
                request("OnPevStart")
                SAVE["既読スキップモード"] = "入"
                local res = second("")
                expect(has(res, "一行目。そう。")):toBe(true)
                expect(has(res, "\\__v[disable]")):toBe(true)
                expect(has(res, "\\_q")):toBe(true)
                expect(has(res, "\\x")):toBe(false)
                expect(has(res, "\\__v\\![raise,OnPlayNext," .. wait_id(res) .. "]\\e")):toBe(true)
                expect(STORE.play.wait.id):toBe(wait_id(res))
                expect(SAVE["既読スキップモード"]):toBe("入")

                scene("OnPevSet", "設定", function(act)
                    say(act, "さくら", "設定の一行目。")
                    say(act, "さくら", "設定の二行目。")
                end)
                request("OnPevSet")
                local set = second("")
                expect(has(set, "設定の一行目。")):toBe(true)
                expect(has(set, "\\__v\\x\\![raise,OnPlayNext," .. wait_id(set) .. "]\\e")):toBe(true)
            end)
            SAVE["既読スキップモード"] = saved
            if not ok then error(err, 0) end
        end)
    end)

    test("待っている間にクリック待ちモードをオートにすると、出し直しは今の時間の形になり、クリックへ戻せばクリック待ち", function()
        with_env(function()
            local SAVE = require("pasta.save")
            local mode, time = SAVE["クリック待ちモード"], SAVE["クリック待ち時間"]
            local ok, err = pcall(function()
                two_lines()
                expect(has(request("OnPevStart"), "timerraise")):toBe(false)
                SAVE["クリック待ちモード"], SAVE["クリック待ち時間"] = "オート", 2000
                local res = second("")
                local id = res:match("timerraise,2000,1,OnPlayNext,(%d+)%]")
                expect(id ~= nil):toBe(true)
                expect(has(res, "\\![raise,OnPlayNext," .. tostring(id) .. "]\\e")):toBe(true)
                SAVE["クリック待ちモード"] = "クリック"
                local back = second("")
                expect(has(back, "timerraise")):toBe(false)
                expect(has(back, "\\__v\\x\\![raise,OnPlayNext," .. wait_id(back) .. "]\\e")):toBe(true)
            end)
            SAVE["クリック待ちモード"], SAVE["クリック待ち時間"] = mode, time
            if not ok then error(err, 0) end
        end)
    end)

    -- 戻る時の 1 本目（3 行目をまだ見せていない待ち）を返してから 3 行目を話す演劇
    local function return_first()
        local global
        global = scene("OnPevStart", "演劇", function(act)
            local here = { global = global, local_key = "__start__", scene_name = "OnPevStart" }
            coroutine.yield(FRAME.return_script(act, {}, here, 3))
            say(act, "さくら", "三行目。")
        end)
        return global
    end

    test("戻る時の 1 本目を待っている間の OnSecondChange は、何も返さず、既読にも数えず、既読スキップモードを切にしない", function()
        with_env(function()
            local SAVE = require("pasta.save")
            local read, mode = SAVE.pasta_read, SAVE["既読スキップモード"]
            local ok, err = pcall(function()
                SAVE.pasta_read = nil
                return_first()
                local first = request("OnPevStart")
                local id = wait_id(first)
                expect(has(first, "\\x")):toBe(false)
                expect(STORE.play.wait.id):toBe(id)
                SAVE["既読スキップモード"] = "入"
                expect(second("")):toBe(NO_CONTENT)
                expect(STORE.play.wait.id):toBe(id)
                expect(SAVE.pasta_read):toBeNil()
                expect(SAVE["既読スキップモード"]):toBe("入")
                expect(has(request("OnPlayNext", { [0] = id }), "三行目。")):toBe(true)
            end)
            SAVE.pasta_read, SAVE["既読スキップモード"] = read, mode
            if not ok then error(err, 0) end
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

describe("1 行ずつの走り方の自動のおしゃべり", function()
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

describe("設定の走り方・演劇中断・演劇再開", function()
    local EVENT = require("pasta.shiori.event")
    local FRAME = require("pasta.play_frame")
    local CUE = require("pasta.cue")
    local CUE_STATE = require("pasta.cue_state")
    local SAVE = require("pasta.save")

    local seek_probe
    PLAY.on_seek(function()
        if seek_probe then seek_probe() end
        return false
    end)

    local function wait_id(res)
        return res:match("OnPlayNext,(%d+)%]")
    end

    -- 辞書の途中の ＞演劇再開 と同じ呼び方
    local function stage_resume(act)
        act:call_restore(nil, "演劇再開", nil)
    end

    local function position_of(actor)
        local v = CUE_STATE.get(CUE_STATE.key_of(CUE.def("位置"), actor))
        return v and v.args[1]
    end

    -- 1 行目で曲と位置を置き、2 行目を残して待つ演劇
    local function stage_two()
        return scene("OnPevStart", "演劇", function(act)
            act:line()
            act:cue("曲", nil, { n = 1, "stage.ogg" })
            act:cue("位置", "さくら", { n = 2, "10", "20" })
            act:actor_proxy("さくら"):talk("一行目。")
            say(act, "さくら", "二行目。")
        end)
    end

    -- 曲・環境音・位置を変えてから ＞演劇再開 を呼ぶ設定
    local function setting_with_resume()
        return scene("OnPevSet", "設定", function(act)
            act:line()
            act:cue("曲", nil, { n = 1, "set.ogg" })
            act:cue("環境音", nil, { n = 1, "rain.ogg" })
            act:cue("位置", "さくら", { n = 2, "50", "60" })
            act:actor_proxy("さくら"):talk("設定です。")
            SAVE["pev_設定の値"] = "設定で変えた"
            stage_resume(act)
            say(act, "さくら", "ここは出ない。")
        end)
    end

    test("演劇の待ちの間にイベントで設定へ入ると演劇中断になり、＞演劇再開でその 1 本の時点の画面と音で出し直す", function()
        with_env(function()
            stage_two()
            setting_with_resume()
            local stage_id = wait_id(request("OnPevStart"))
            local stage_co = STORE.co_scene
            local set_res = request("OnPevSet")
            expect(has(set_res, "設定です。")):toBe(true)
            expect(STORE.play.mode):toBe("設定")
            expect(STORE.play.held.mode):toBe("演劇")
            expect(STORE.play.held.wait.id):toBe(stage_id)
            expect(STORE.play.held.co):toBe(stage_co)
            expect(STORE.co_scene ~= stage_co):toBe(true)
            expect(position_of("さくら")):toBe("50")

            local res = request("OnPlayNext", { [0] = wait_id(set_res) })
            local new_id = wait_id(res)
            expect(has(res, "一行目。")):toBe(true)
            expect(has(res, "ここは出ない。")):toBe(false)
            expect(res:find("\\_q\\__v[disable]", 1, true) ~= nil):toBe(true)
            expect(has(res, "\\![sound,loop,stage.ogg]")):toBe(true)
            expect(has(res, "\\![sound,stop,rain.ogg]")):toBe(true)
            expect(has(res, "--X=10")):toBe(true)
            expect(new_id ~= nil and new_id ~= stage_id):toBe(true)
            expect(STORE.play.mode):toBe("演劇")
            expect(STORE.play.held):toBeNil()
            expect(STORE.play.wait.id):toBe(new_id)
            expect(STORE.co_scene):toBe(stage_co)
            expect(CUE_STATE.get("曲@").args[1]):toBe("stage.ogg")
            expect(CUE_STATE.get("環境音@")):toBeNil()
            expect(position_of("さくら")):toBe("10")
            expect(SAVE["pev_設定の値"]):toBe("設定で変えた")
            SAVE["pev_設定の値"] = nil

            local after = request("OnPlayNext", { [0] = new_id })
            expect(has(after, "二行目。")):toBe(true)
        end)
    end)

    test("＞演劇再開で出し直した答えの行の間のクリックも、今のシーンのローカルを選ばず、進める", function()
        with_env(function()
            local stage = scene("OnPevWait", "演劇", function(act) say(act, "さくら", "どこかを押して。") end)
            local_scene(stage, "OnMouseClick", function(act)
                say(act, "さくら", "答えの一行目。")
                say(act, "さくら", "答えの二行目。")
            end)
            setting_with_resume()
            request("OnPevWait")
            expect(has(request("OnMouseClick", { [5] = "0" }), "答えの一行目。")):toBe(true)
            local set_res = request("OnPevSet")
            expect(has(request("OnPlayNext", { [0] = wait_id(set_res) }), "答えの一行目。")):toBe(true)
            local res = request("OnMouseClick", { [5] = "0" })
            expect(has(res, "答えの二行目。")):toBe(true)
            expect(has(res, "答えの一行目。")):toBe(false)
            SAVE["pev_設定の値"] = nil
        end)
    end)

    test("設定で既読スキップモードを入にして ＞演劇再開 すると、出し直しの 1 本も押さずに進み、次の既読の 1 本を飛ばす", function()
        with_env(function()
            local read, mode = SAVE.pasta_read, SAVE["既読スキップモード"]
            local ok, err = pcall(function()
                SAVE.pasta_read = { OnPevStart = { ["2"] = true } }
                scene("OnPevStart", "演劇", function(act)
                    say(act, "さくら", "一行目。")
                    say(act, "さくら", "二行目。")
                    say(act, "さくら", "三行目。")
                end)
                scene("OnPevSet", "設定", function(act)
                    act:call_restore(nil, "既読スキップモード", nil, "入")
                    say(act, "さくら", "飛ばすね。")
                    stage_resume(act)
                end)
                request("OnPevStart")
                local again = request("OnPlayNext", { [0] = wait_id(request("OnPevSet")) })
                expect(has(again, "一行目。")):toBe(true)
                expect(has(again, "\\__v[disable]")):toBe(true)
                expect(has(again, "\\_q")):toBe(true)
                expect(has(again, "\\x")):toBe(false)
                expect(has(again, "\\__v\\![raise,OnPlayNext," .. wait_id(again) .. "]\\e")):toBe(true)
                expect(SAVE["既読スキップモード"]):toBe("入")

                local skipped = request("OnPlayNext", { [0] = wait_id(again) })
                expect(has(skipped, "\\_q")):toBe(true)
                expect(has(skipped, "二行目。")):toBe(true)
                expect(has(skipped, "\\x")):toBe(false)

                local unread = request("OnPlayNext", { [0] = wait_id(skipped) })
                expect(has(unread, "三行目。")):toBe(true)
                expect(has(unread, "\\x")):toBe(true)
                expect(SAVE["既読スキップモード"]):toBe("切")
            end)
            SAVE.pasta_read, SAVE["既読スキップモード"] = read, mode
            if not ok then error(err, 0) end
        end)
    end)

    test("設定の 1 本を待っている間のクリックとキーは既読スキップモードを切にせず、演劇へ戻った後の押下は切にする", function()
        with_env(function()
            local read, mode = SAVE.pasta_read, SAVE["既読スキップモード"]
            local ok, err = pcall(function()
                SAVE.pasta_read = nil
                scene("OnPevStart", "演劇", function(act)
                    say(act, "さくら", "一行目。")
                    say(act, "さくら", "二行目。")
                end)
                scene("OnPevSet", "設定", function(act)
                    act:call_restore(nil, "既読スキップモード", nil, "入")
                    say(act, "さくら", "飛ばすね。")
                    say(act, "さくら", "ほんとに。")
                    stage_resume(act)
                end)
                request("OnPevStart")
                expect(has(request("OnPevSet"), "飛ばすね。")):toBe(true)
                expect(has(request("OnKeyPress", { [0] = "Return", [1] = "13" }), "ほんとに。")):toBe(true)
                expect(SAVE["既読スキップモード"]):toBe("入")
                local again = request("OnMouseClick", { [3] = "0", [4] = "Body", [5] = "0" })
                expect(has(again, "一行目。")):toBe(true)
                expect(has(again, "\\x")):toBe(false)
                expect(SAVE["既読スキップモード"]):toBe("入")
                expect(STORE.play.mode):toBe("演劇")
                request("OnMouseClick", { [3] = "0", [4] = "Body", [5] = "1" })
                expect(SAVE["既読スキップモード"]):toBe("切")
            end)
            SAVE.pasta_read, SAVE["既読スキップモード"] = read, mode
            if not ok then error(err, 0) end
        end)
    end)

    test("設定でクリック待ちモードを変えて ＞演劇再開 すると、出し直しの 1 本が今のモードの待ち方になる", function()
        with_env(function()
            local mode, time = SAVE["クリック待ちモード"], SAVE["クリック待ち時間"]
            local ok, err = pcall(function()
                scene("OnPevStart", "演劇", function(act)
                    say(act, "さくら", "一行目。")
                    say(act, "さくら", "二行目。")
                end)
                scene("OnPevAuto", "設定", function(act)
                    act:call_restore(nil, "クリック待ちモード", nil, "オート", "2000")
                    stage_resume(act)
                end)
                scene("OnPevClick", "設定", function(act)
                    act:call_restore(nil, "クリック待ちモード", nil, "クリック")
                    stage_resume(act)
                end)
                local first = request("OnPevStart")
                expect(has(first, "timerraise")):toBe(false)

                local auto = request("OnPevAuto")
                local id = auto:match("timerraise,2000,1,OnPlayNext,(%d+)%]")
                expect(has(auto, "一行目。")):toBe(true)
                expect(id ~= nil):toBe(true)
                expect(has(auto, "\\__v\\![timerraise,2000,1,OnPlayNext," .. tostring(id) .. "]\\x")):toBe(true)

                local click = request("OnPevClick")
                expect(has(click, "一行目。")):toBe(true)
                expect(has(click, "timerraise")):toBe(false)
                expect(has(click, "\\__v\\x\\![raise,OnPlayNext," .. wait_id(click) .. "]\\e")):toBe(true)
            end)
            SAVE["クリック待ちモード"], SAVE["クリック待ち時間"] = mode, time
            if not ok then error(err, 0) end
        end)
    end)

    test("戻る時の 1 本目を待っている間に設定へ入って ＞演劇再開 しても、まだ見せていない行を既読に数えない", function()
        with_env(function()
            local read, mode = SAVE.pasta_read, SAVE["既読スキップモード"]
            local ok, err = pcall(function()
                SAVE.pasta_read = nil
                local global
                global = scene("OnPevStart", "演劇", function(act)
                    local here = { global = global, local_key = "__start__", scene_name = "OnPevStart" }
                    coroutine.yield(FRAME.return_script(act, {}, here, 3))
                    say(act, "さくら", "三行目。")
                end)
                scene("OnPevSet", "設定", function(act)
                    act:call_restore(nil, "既読スキップモード", nil, "入")
                    say(act, "さくら", "飛ばすね。")
                    stage_resume(act)
                end)
                request("OnPevStart")
                local again = request("OnPlayNext", { [0] = wait_id(request("OnPevSet")) })
                expect(has(again, "\\x")):toBe(false)
                expect(SAVE.pasta_read):toBeNil()
                expect(SAVE["既読スキップモード"]):toBe("入")
                local third = request("OnPlayNext", { [0] = wait_id(again) })
                expect(has(third, "三行目。")):toBe(true)
                expect(has(third, "\\x")):toBe(true)
                expect(SAVE["既読スキップモード"]):toBe("切")
            end)
            SAVE.pasta_read, SAVE["既読スキップモード"] = read, mode
            if not ok then error(err, 0) end
        end)
    end)

    test("パラレルの印の単語の行と次の行の 1 本を待つ演劇は、＞演劇再開で台詞を残して出し直す", function()
        with_env(function()
            scene("OnPevStart", "演劇", function(act)
                say(act, "さくら", "\\![parallel,1]\\s[3]\\_w[300]")
                say(act, "さくら", "わっ、いつから。")
                say(act, "さくら", "次の行。")
            end)
            setting_with_resume()
            request("OnPevStart")
            local res = request("OnPlayNext", { [0] = wait_id(request("OnPevSet")) })
            expect(has(res, "\\s[3]")):toBe(true)
            expect(has(res, "\\_w[300]")):toBe(false)
            expect(has(res, "わっ、いつから。")):toBe(true)
            expect(has(res, "parallel")):toBe(false)
            SAVE["pev_設定の値"] = nil
        end)
    end)

    test("最後の行の時間付きのクリック待ちを待つ演劇は、＞演劇再開でも時間の待ちで出し直す", function()
        with_env(function()
            scene("OnPevStart", "演劇", function(act)
                say(act, "さくら", "一行目。")
                act:line()
                act:cue("クリック待ち", nil, { n = 1, "1500" })
                act:actor_proxy("さくら"):talk("二行目。")
            end)
            setting_with_resume()
            request("OnPlayNext", { [0] = wait_id(request("OnPevStart")) })
            local res = request("OnPlayNext", { [0] = wait_id(request("OnPevSet")) })
            expect(has(res, "二行目。")):toBe(true)
            expect(has(res, "\\_w[1500]\\![raise,OnPlayNext," .. wait_id(res) .. "]\\e")):toBe(true)
            expect(has(res, "timerraise")):toBe(false)
            SAVE["pev_設定の値"] = nil
        end)
    end)

    test("出し直しの 1 本が応答に入らなければ、画面と音と走り方を戻さない", function()
        with_env(function()
            stage_two()
            setting_with_resume()
            request("OnPevStart")
            local set_res = request("OnPevSet")
            local req = {
                id = "OnPlayNext", method = "get", version = 30, reference = { [0] = wait_id(set_res) },
                security_level = "local", dic = { ["X-Pasta-Time"] = "1" },
            }
            EVENT.fire(req)
            CUE_STATE.commit_returned(req, NO_CONTENT)
            PILLAR.commit_returned(req, NO_CONTENT)
            PLAY.commit_returned(req, NO_CONTENT)
            expect(STORE.play.mode):toBe("設定")
            expect(CUE_STATE.get("曲@").args[1]):toBe("set.ogg")
            expect(position_of("さくら")):toBe("50")
            SAVE["pev_設定の値"] = nil
        end)
    end)

    test("演劇から最後の行の ＞ で設定へ入った時は演劇中断にせず、＞演劇再開は演劇へ戻るだけ", function()
        with_env(function()
            local set = scene("設定画面", "設定", function(act)
                say(act, "さくら", "設定です。")
                stage_resume(act)
                say(act, "さくら", "設定の後。")
            end)
            scene("OnPevStart", "演劇", function(act)
                say(act, "さくら", "一行目。")
                return SCENE.get(set, "__start__")(act)
            end)
            local first = request("OnPevStart")
            expect(has(first, "一行目。")):toBe(true)
            local set_res = request("OnPlayNext", { [0] = wait_id(first) })
            expect(has(set_res, "設定です。")):toBe(true)
            expect(STORE.play.mode):toBe("設定")
            expect(STORE.play.held.mode):toBe("演劇")
            expect(STORE.play.held.wait):toBeNil()
            expect(STORE.play.held.co):toBeNil()

            local res = request("OnPlayNext", { [0] = wait_id(set_res) })
            expect(has(res, "設定の後。")):toBe(true)
            expect(has(res, "一行目。")):toBe(false)
            expect(has(res, "\\__v[disable]")):toBe(false)
            expect(STORE.play.mode):toBe("演劇")
            expect(STORE.play.held):toBeNil()
        end)
    end)

    test("演劇が待っていない時（トークから開いた設定）の ＞演劇再開 は、トークへ戻るだけで演劇の行を出さない", function()
        with_env(function()
            scene("OnPevSet", "設定", function(act)
                say(act, "さくら", "設定です。")
                stage_resume(act)
            end)
            local set_res = request("OnPevSet")
            expect(STORE.play.mode):toBe("設定")
            expect(STORE.play.held.mode):toBe("トーク")
            expect(STORE.play.held.wait):toBeNil()
            expect(request("OnPlayNext", { [0] = wait_id(set_res) })):toBe(NO_CONTENT)
            expect(STORE.play.mode):toBe("トーク")
            expect(STORE.play.held):toBeNil()
            expect(STORE.play.wait):toBeNil()
        end)
    end)

    test("設定から最後の行の ＞ で演劇のシーンへ飛ぶと、取っておいた演劇を捨てる", function()
        with_env(function()
            stage_two()
            local next_stage = scene("別の場面", "演劇", function(act) say(act, "さくら", "別の場面。") end)
            scene("OnPevSet", "設定", function(act)
                say(act, "さくら", "設定です。")
                return SCENE.get(next_stage, "__start__")(act)
            end)
            request("OnPevStart")
            local stage_co = STORE.co_scene
            local set_res = request("OnPevSet")
            expect(STORE.play.held.co):toBe(stage_co)
            local res = request("OnPlayNext", { [0] = wait_id(set_res) })
            expect(has(res, "別の場面。")):toBe(true)
            expect(has(res, "一行目。")):toBe(false)
            expect(STORE.play.mode):toBe("演劇")
            expect(STORE.play.held):toBeNil()
            expect(STORE.co_scene ~= stage_co):toBe(true)
        end)
    end)

    test("控えの在る待ちの ＞演劇再開 は、並び・表情・着せ替えを待っていた 1 本の始まりの状態で出し、変数は戻さない", function()
        with_env(function()
            require("pasta.checkpoint")._register()
            local function sakura(act, tags) act:sakura_script(act.actors["さくら"], tags) end
            scene("OnPevStart", "演劇", function(act)
                act:line()
                sakura(act, "\\s[5]")
                act:actor_proxy("さくら"):talk("一行目。")
                act:line()
                sakura(act, "\\![bind,帽子,麦わら,1]")
                act:actor_proxy("さくら"):talk("二行目。")
                say(act, "さくら", "三行目。")
            end)
            scene("OnPevSet", "設定", function(act)
                act:line()
                act:clear_spot()
                act:set_spot("うにゅう", 0)
                act:set_spot("さくら", 1)
                sakura(act, "\\s[9]\\![bind,眼鏡,丸,1]")
                act:actor_proxy("さくら"):talk("設定です。")
                SAVE["pev_設定の値"] = "設定で変えた"
                stage_resume(act)
            end)
            local first = request("OnPevStart")
            local second = request("OnPlayNext", { [0] = wait_id(first) })
            expect(has(second, "二行目。")):toBe(true)
            local cp = STORE.play.checkpoint
            expect(cp ~= nil and cp.line == 2):toBe(true)
            local set_res = request("OnPevSet")
            expect(STORE.actor_spots):toEqual({ ["うにゅう"] = 0, ["さくら"] = 1 })

            local res = request("OnPlayNext", { [0] = wait_id(set_res) })
            expect(has(res, "二行目。")):toBe(true)
            expect(has(res, "\\s[5]")):toBe(true)
            expect(has(res, "\\![bind-noevent,眼鏡,丸,0]")):toBe(true)
            expect(STORE.actor_spots):toEqual({ ["さくら"] = 0, ["うにゅう"] = 1 })
            expect(STORE.play.checkpoint):toBe(cp)
            expect(SAVE["pev_設定の値"]):toBe("設定で変えた")
            SAVE["pev_設定の値"] = nil

            local after = request("OnPlayNext", { [0] = wait_id(res) })
            expect(has(after, "三行目。")):toBe(true)
        end)
    end)

    test("頭出しの印の在る act の ＞演劇再開 は、走り方の確かめより前に何もせず戻る", function()
        with_env(function()
            local tokens
            scene("OnPevTalk", nil, function(act)
                say(act, "さくら", "前。")
                local n = #act.token
                act._play_seek = { cp = { line = 2 } }
                stage_resume(act)
                act._play_seek = nil
                tokens = #act.token - n
                say(act, "さくら", "後。")
            end)
            local res = request("OnPevTalk")
            expect(tokens):toBe(0)
            expect(has(res, "使い方の誤り")):toBe(false)
            expect(has(res, "後。")):toBe(true)
            expect(STORE.play.mode):toBe("トーク")
        end)
    end)

    test("設定でない時の ＞演劇再開 は使い方の誤りを今の出口で出し、続きは走る", function()
        with_env(function()
            scene("OnPevTalk", nil, function(act)
                say(act, "さくら", "前。")
                stage_resume(act)
                say(act, "さくら", "後。")
            end)
            local res = request("OnPevTalk")
            expect(has(res, "【使い方の誤り：＞演劇再開（演劇再開は設定の間だけ）】")):toBe(true)
            expect(has(res, "後。")):toBe(true)
            expect(STORE.play.mode):toBe("トーク")
        end)
    end)

    test("設定の行は目印の口を呼ばず、頭出しを聞かず、既読にしない（演劇の行は呼ぶ）", function()
        with_env(function()
            local heads, seeks = 0, 0
            SAVE.pasta_read = nil
            FRAME.on_head(function() heads = heads + 1 end)
            seek_probe = function() seeks = seeks + 1 end
            local ok, err = pcall(function()
                scene("OnPevSet", "設定", function(act)
                    say(act, "さくら", "設定一。")
                    say(act, "さくら", "設定二。")
                end)
                local res = request("OnPevSet")
                request("OnPlayNext", { [0] = wait_id(res) })
                expect(heads):toBe(0)
                expect(seeks):toBe(0)
                expect(SAVE.pasta_read == nil or SAVE.pasta_read["OnPevSet"] == nil):toBe(true)
                STORE.play.mode, STORE.play.here, STORE.play.wait = "トーク", nil, nil
                stage_two()
                request("OnPevStart")
                expect(heads > 0):toBe(true)
                expect(seeks > 0):toBe(true)
            end)
            seek_probe = nil
            FRAME._reset()
            SAVE.pasta_read = nil
            if not ok then error(err, 0) end
        end)
    end)

    -- ＠中断中の演劇（） と同じ呼び方。呼んで何かが変われば "変わった" を返す
    local function held_stage(act)
        local function state()
            local play = STORE.play
            return { play.mode, play.held or false, play.wait or false, play.here or false,
                act._play_mode or false, act._play_held_op or false,
                play.held and play.held.mode or false, play.held and play.held.wait or false }
        end
        local before = state()
        local value = require("pasta.global")["中断中の演劇"](act)
        for i, v in ipairs(state()) do
            if v ~= before[i] then return "変わった" end
        end
        return value
    end

    -- 最初のアクション行の前・後・その 1 本が確定した後の 3 回読む設定。next_scene が在れば最後の行の ＞ で移る
    local function reading_setting(written, seen, next_scene)
        return scene(written, "設定", function(act)
            seen[1] = tostring(held_stage(act))
            say(act, "さくら", written .. "の一行目。")
            seen[2] = tostring(held_stage(act))
            say(act, "さくら", written .. "の二行目。")
            seen[3] = tostring(held_stage(act))
            if next_scene then return SCENE.get(next_scene, "__start__")(act) end
        end)
    end

    local function advance()
        return request("OnPlayNext", { [0] = STORE.play.wait.id })
    end

    local YES, NO = "1/1/1", "nil/nil/nil"

    -- 開いた設定の 1 本目の応答から、次の 1 本へ進めて 3 回の答えを見る
    local function expect_answers(res, seen, answers)
        expect(has(res, "の一行目。")):toBe(true)
        expect(STORE.play.mode):toBe("設定")
        advance()
        expect(table.concat(seen, "/")):toBe(answers)
    end

    test("中断中の演劇は、日本語名と英名が同じ関数", function()
        local GLOBAL = require("pasta.global")
        expect(type(GLOBAL.held_stage)):toBe("function")
        expect(GLOBAL["中断中の演劇"]):toBe(GLOBAL.held_stage)
    end)

    test("中断中の演劇は、演劇の 1 本を待つ間にイベントで開いた設定で 1", function()
        with_env(function()
            local seen = {}
            stage_two()
            reading_setting("OnPevSet", seen)
            request("OnPevStart")
            expect_answers(request("OnPevSet"), seen, YES)
            expect(STORE.play.held.wait ~= nil):toBe(true)
        end)
    end)

    test("中断中の演劇は、演劇のシーンが終わって反応を待つ間にイベントで開いた設定で 1", function()
        with_env(function()
            local seen = {}
            stage_two()
            reading_setting("OnPevSet", seen)
            request("OnPevStart")
            advance()
            advance()
            expect(STORE.play.mode):toBe("演劇")
            expect(STORE.play.wait):toBeNil()
            expect_answers(request("OnPevSet"), seen, YES)
            expect(STORE.play.held.wait):toBeNil()
        end)
    end)

    test("中断中の演劇は、演劇の最後の行の ＞ で着いた設定で値なし", function()
        with_env(function()
            local seen = {}
            local set = reading_setting("設定画面", seen)
            scene("OnPevStart", "演劇", function(act)
                say(act, "さくら", "結末。")
                return SCENE.get(set, "__start__")(act)
            end)
            request("OnPevStart")
            expect_answers(advance(), seen, NO)
            expect(STORE.play.held.mode):toBe("演劇")
        end)
    end)

    test("中断中の演劇は、トークの走り方からイベントか ＞ で開いた設定で値なし", function()
        for _, event in ipairs({ "OnPevSet", "OnPevTalk" }) do
            with_env(function()
                local seen = {}
                local set = reading_setting("OnPevSet", seen)
                scene("OnPevTalk", nil, function(act) return SCENE.get(set, "__start__")(act) end)
                expect_answers(request(event), seen, NO)
                expect(STORE.play.held.mode):toBe("トーク")
            end)
        end
    end)

    test("中断中の演劇は、演劇のローカルシーンの反応から最後の行の ＞ で着いた設定で値なし", function()
        with_env(function()
            local seen = {}
            local stage = stage_two()
            local set = reading_setting("設定画面", seen)
            local_scene(stage, "OnKeyPress", function(act) return SCENE.get(set, "__start__")(act) end)
            request("OnPevStart")
            expect_answers(request("OnKeyPress", { [0] = "m" }), seen, NO)
            expect(STORE.play.held.mode):toBe("演劇")
        end)
    end)

    test("中断中の演劇は、演劇の選択肢から直に着いた設定で 1", function()
        with_env(function()
            local seen = {}
            scene("OnPevStart", "演劇", function(act)
                say(act, "さくら", "どうする？")
                act:choice("設定画面", "設定を開く")
            end)
            reading_setting("設定画面", seen)
            request("OnPevStart")
            expect(STORE.play.wait.kind):toBe("choice")
            expect_answers(request("OnChoiceSelectEx", { [0] = "設定を開く", [1] = "設定画面" }), seen, YES)
        end)
    end)

    test("中断中の演劇は、＞ と別のイベントで設定の間を移っても、同じ答えのまま", function()
        for _, case in ipairs({ { stage = true, answers = YES }, { stage = false, answers = NO } }) do
            with_env(function()
                local first, second, third = {}, {}, {}
                stage_two()
                local set2 = reading_setting("設定二枚目", second)
                reading_setting("OnPevSet", first, set2)
                reading_setting("OnPevOther", third)
                if case.stage then request("OnPevStart") end
                expect_answers(request("OnPevSet"), first, case.answers)
                local held = STORE.play.held
                expect(held.mode):toBe(case.stage and "演劇" or "トーク")
                expect_answers(advance(), second, case.answers)
                expect(STORE.play.held):toBe(held)
                expect_answers(request("OnPevOther"), third, case.answers)
                expect(STORE.play.held):toBe(held)
            end)
        end
    end)

    test("中断中の演劇は、設定から移った演劇の同じ act では値なしで、その演劇から開いた設定では 1", function()
        with_env(function()
            local first, moved, second = {}, {}, {}
            stage_two()
            local next_stage = scene("別の場面", "演劇", function(act)
                moved[1] = tostring(held_stage(act))
                moved.old_held = STORE.play.held
                say(act, "さくら", "別の場面。")
                moved[2] = tostring(held_stage(act))
                say(act, "さくら", "別の場面の続き。")
                moved[3] = tostring(held_stage(act))
            end)
            reading_setting("OnPevSet", first, next_stage)
            reading_setting("OnPevOther", second)
            request("OnPevStart")
            expect_answers(request("OnPevSet"), first, YES)
            expect(has(advance(), "別の場面。")):toBe(true)
            expect(moved.old_held ~= nil):toBe(true)
            expect(STORE.play.held):toBeNil()
            advance()
            expect(table.concat(moved, "/")):toBe(NO)
            local stage_wait = STORE.play.wait
            expect_answers(request("OnPevOther"), second, YES)
            expect(STORE.play.held.wait):toBe(stage_wait)
        end)
    end)

    test("中断中の演劇は、設定でないシーンでは値なしで、失敗の表記を出さず、何も変えない", function()
        for _, mode in ipairs({ "トーク", "演劇" }) do
            with_env(function()
                local seen = {}
                scene("OnPevRead", mode, function(act)
                    seen[1] = tostring(held_stage(act))
                    say(act, "さくら", "読んだ。")
                    seen[2] = tostring(held_stage(act))
                end)
                local held = { mode = "演劇", by_event = true }
                STORE.play.held = held
                local res = request("OnPevRead")
                expect(has(res, "読んだ。")):toBe(true)
                expect(has(res, "【")):toBe(false)
                expect(table.concat(seen, "/")):toBe("nil/nil")
                expect(STORE.play.mode):toBe(mode)
                expect(STORE.play.held):toBe(held)
            end)
        end
    end)
end)

describe("クリック待ちモードと既読スキップモードの呼び出し", function()
    local SAVE = require("pasta.save")

    local KEYS = { "クリック待ちモード", "クリック待ち時間", "既読スキップモード" }

    local function clean(fn)
        local saved = {}
        for _, k in ipairs(KEYS) do saved[k], SAVE[k] = SAVE[k], nil end
        local ok, err = pcall(fn)
        for _, k in ipairs(KEYS) do SAVE[k] = saved[k] end
        if not ok then error(err, 0) end
    end

    local calls = 0
    local function call(name, ...)
        local args = { n = select("#", ...), ... }
        calls = calls + 1
        local id = "OnPevCfg" .. calls
        scene(id, nil, function(act)
            act:call_restore(nil, name, nil, table.unpack(args, 1, args.n))
            say(act, "さくら", "後。")
        end)
        return request(id)
    end

    test("日本語名と英名が同じ関数", function()
        local GLOBAL = require("pasta.global")
        expect(GLOBAL["クリック待ちモード"]):toBe(GLOBAL.click_wait_mode)
        expect(GLOBAL["既読スキップモード"]):toBe(GLOBAL.read_skip_mode)
    end)

    test("オートと時間を覚え、次の演劇の 1 本が時間付きの形になる", function()
        clean(function()
            with_env(function()
                local res = call("クリック待ちモード", "オート", 3000)
                expect(has(res, "使い方の誤り")):toBe(false)
                expect(SAVE["クリック待ちモード"]):toBe("オート")
                expect(SAVE["クリック待ち時間"]):toBe(3000)
                scene("OnPevStart", "演劇", function(act)
                    say(act, "さくら", "一行目。")
                    say(act, "さくら", "二行目。")
                end)
                expect(has(request("OnPevStart"), "timerraise,3000,1,OnPlayNext,")):toBe(true)
            end)
        end)
    end)

    test("クリックに戻すと時間付きの形にならない。時間は覚えたまま", function()
        clean(function()
            with_env(function()
                call("クリック待ちモード", "オート", 3000)
                call("click_wait_mode", "クリック")
                expect(SAVE["クリック待ちモード"]):toBe("クリック")
                expect(SAVE["クリック待ち時間"]):toBe(3000)
                scene("OnPevStart", "演劇", function(act)
                    say(act, "さくら", "一行目。")
                    say(act, "さくら", "二行目。")
                end)
                expect(has(request("OnPevStart"), "timerraise")):toBe(false)
            end)
        end)
    end)

    test("時間を省くと覚えた時間を使う。覚えた時間が無ければ使い方の誤りでモードは変わらない", function()
        clean(function()
            with_env(function()
                local res = call("クリック待ちモード", "オート")
                expect(has(res, "【使い方の誤り：＞クリック待ちモード")):toBe(true)
                expect(has(res, "後。")):toBe(true)
                expect(SAVE["クリック待ちモード"]):toBeNil()
                SAVE["クリック待ち時間"] = 1500
                call("クリック待ちモード", "オート")
                expect(SAVE["クリック待ちモード"]):toBe("オート")
                expect(SAVE["クリック待ち時間"]):toBe(1500)
            end)
        end)
    end)

    test("値の誤りと時間の誤りは使い方の誤りで、何も変えない", function()
        clean(function()
            with_env(function()
                SAVE["クリック待ちモード"], SAVE["クリック待ち時間"] = "クリック", 2000
                for _, args in ipairs({
                    { "ふつう" }, { "オート", 0 }, { "オート", -5 }, { "オート", "あ" }, { "クリック", 100 }, {},
                }) do
                    local res = call("クリック待ちモード", table.unpack(args))
                    expect(has(res, "【使い方の誤り：＞クリック待ちモード")):toBe(true)
                    expect(SAVE["クリック待ちモード"]):toBe("クリック")
                    expect(SAVE["クリック待ち時間"]):toBe(2000)
                end
            end)
        end)
    end)

    test("既読スキップモードは 入 と 切 だけ。誤りは使い方の誤りで変えない", function()
        clean(function()
            with_env(function()
                call("既読スキップモード", "入")
                expect(SAVE["既読スキップモード"]):toBe("入")
                local res = call("read_skip_mode", "たぶん")
                expect(has(res, "【使い方の誤り：＞既読スキップモード")):toBe(true)
                expect(SAVE["既読スキップモード"]):toBe("入")
                call("read_skip_mode", "切")
                expect(SAVE["既読スキップモード"]):toBe("切")
            end)
        end)
    end)

    --- 引数 received を受け取ったシーンから、生成コードの形（書いた引数の数を attrs に入れ、後ろへ受け取った引数を付け足す）で呼ぶ
    local function call_from(received, name, ...)
        local written = { n = select("#", ...), ... }
        calls = calls + 1
        local inner = "PevCfgInner" .. calls
        scene(inner, nil, function(act, ...)
            local args = { ... }
            local list = { table.unpack(written, 1, written.n) }
            for i = 1, #args do list[written.n + i] = args[i] end
            act:call_restore(nil, name, { written = written.n }, table.unpack(list, 1, written.n + #args))
            say(act, "さくら", "後。")
        end)
        local id = "OnPevCfg" .. calls
        scene(id, nil, function(act)
            return act:call(nil, inner, {}, table.unpack(received))
        end)
        return request(id)
    end

    test("引数を受け取ったシーンから呼んでも、組み込みの命令は書いた引数だけを受け取る", function()
        clean(function()
            with_env(function()
                local res = call_from({ "タイトル" }, "クリック待ちモード", "クリック")
                expect(has(res, "使い方の誤り")):toBe(false)
                expect(has(res, "後。")):toBe(true)
                expect(SAVE["クリック待ちモード"]):toBe("クリック")

                SAVE["クリック待ち時間"] = 3000
                res = call_from({ "500" }, "クリック待ちモード", "オート")
                expect(has(res, "使い方の誤り")):toBe(false)
                expect(SAVE["クリック待ちモード"]):toBe("オート")
                expect(SAVE["クリック待ち時間"]):toBe(3000)

                res = call_from({ "入" }, "既読スキップモード")
                expect(has(res, "【使い方の誤り：＞既読スキップモード")):toBe(true)
                expect(SAVE["既読スキップモード"]):toBeNil()
            end)
        end)
    end)

    test("手書きの Lua から呼んだ組み込みの命令は、渡した引数をすべて受け取る", function()
        clean(function()
            with_env(function()
                local GLOBAL = require("pasta.global")
                GLOBAL.pev_wrapper = function(act, value)
                    return act:call(nil, "クリック待ちモード", nil, value)
                end
                local ok, err = pcall(function()
                    for _, body in ipairs({
                        function(act, ...)
                            local args = { ... }
                            act:call_restore(nil, "クリック待ちモード", nil, args[1])
                        end,
                        function(act, ...)
                            act:call_restore(nil, "pev_wrapper", { written = 0 }, ...)
                        end,
                    }) do
                        SAVE["クリック待ちモード"] = "オート"
                        calls = calls + 1
                        local id = "OnPevCfg" .. calls
                        local inner = scene("PevCfgInner" .. calls, nil, body)
                        scene(id, nil, function(act) return act:call(nil, defs[inner].written, {}, "クリック") end)
                        expect(has(request(id), "使い方の誤り")):toBe(false)
                        expect(SAVE["クリック待ちモード"]):toBe("クリック")
                    end
                end)
                GLOBAL.pev_wrapper = nil
                if not ok then error(err, 0) end
            end)
        end)
    end)

    test("ゴーストが GLOBAL に定めた関数とシーンは、今までどおり付け足した引数も受け取る", function()
        clean(function()
            with_env(function()
                local GLOBAL = require("pasta.global")
                local builtin = GLOBAL["既読スキップモード"]
                local got = {}
                local function record(key)
                    return function(_, ...) got[key] = { n = select("#", ...), ... } end
                end
                GLOBAL.pev_ghost_fn = record("fn")
                GLOBAL["既読スキップモード"] = record("override")
                scene("PevCfgTarget", nil, record("scene"))
                local ok, err = pcall(function()
                    call_from({ "タイトル" }, "pev_ghost_fn", "x")
                    call_from({ "タイトル" }, "既読スキップモード", "入")
                    call_from({ "タイトル" }, "PevCfgTarget", "x")
                end)
                GLOBAL.pev_ghost_fn, GLOBAL["既読スキップモード"] = nil, builtin
                if not ok then error(err, 0) end
                expect(got.fn.n):toBe(2)
                expect(got.fn[2]):toBe("タイトル")
                expect(got.override.n):toBe(2)
                expect(got.override[1]):toBe("入")
                expect(got.override[2]):toBe("タイトル")
                expect(got.scene.n):toBe(2)
                expect(got.scene[2]):toBe("タイトル")
                expect(SAVE["既読スキップモード"]):toBeNil()
            end)
        end)
    end)

    test("再起動（save の読み込み）で既読スキップモードは切に戻り、クリック待ちモードと時間は残る", function()
        local persistence = package.loaded["@pasta_persistence"]
        local loaded_save = package.loaded["pasta.save"]
        package.loaded["@pasta_persistence"] = {
            load = function()
                return { ["既読スキップモード"] = "入", ["クリック待ちモード"] = "オート", ["クリック待ち時間"] = 2500 }
            end,
        }
        package.loaded["pasta.save"] = nil
        local ok, err = pcall(function()
            local reloaded = require("pasta.save")
            expect(reloaded["既読スキップモード"]):toBe("切")
            expect(reloaded["クリック待ちモード"]):toBe("オート")
            expect(reloaded["クリック待ち時間"]):toBe(2500)
        end)
        package.loaded["@pasta_persistence"] = persistence
        package.loaded["pasta.save"] = loaded_save
        if not ok then error(err, 0) end
    end)

    test("保存に無ければ、読み込みで作者の読む予約の値は既定の値になる", function()
        local persistence = package.loaded["@pasta_persistence"]
        local loaded_save = package.loaded["pasta.save"]
        package.loaded["@pasta_persistence"] = { load = function() return {} end }
        package.loaded["pasta.save"] = nil
        local ok, err = pcall(function()
            local reloaded = require("pasta.save")
            expect(reloaded["クリック待ちモード"]):toBe("クリック")
            expect(reloaded["クリック待ち時間"]):toBe(3000)
            expect(reloaded["既読スキップモード"]):toBe("切")
            expect(reloaded.pasta_volume_music):toBe(100)
            expect(reloaded.pasta_volume_effect):toBe(100)
            expect(reloaded.pasta_volume_voice):toBe(100)
        end)
        package.loaded["@pasta_persistence"] = persistence
        package.loaded["pasta.save"] = loaded_save
        if not ok then error(err, 0) end
    end)
end)

describe("選択肢で選んだ枝へのローカル変数の引き継ぎ", function()
    local function second()
        return ENTRY.request({
            id = "OnSecondChange", method = "get", version = 30, reference = {},
            security_level = "local", status = "", dic = { ["X-Pasta-Time"] = "1" },
        })
    end

    local function wait_id(res)
        return res:match("OnPlayNext,(%d+)%]")
    end

    local function shown(act, ...)
        local v = act.var
        return string.format("開いた所=%s・引数=%s・ｒ１=%s・ｒ５=%s",
            tostring(v["開いた所"]), tostring((...)), tostring(v["ｒ１"]), tostring(v["ｒ５"]))
    end

    -- イベントのシーンが引数付きで画面のシーンへ飛び、画面がローカル変数を入れて選択肢を出す
    local function screen(mode, timeout)
        local global = scene("pev_画面", mode, function(act, from)
            act.var["開いた所"] = from
            say(act, "さくら", "どうする？")
            act:choice("枝", "はい")
            if timeout then act:choice_timeout(1000, "時間切れ") end
        end)
        for _, name in ipairs({ "枝", "時間切れ" }) do
            local_scene(global, name, function(act, ...) say(act, "さくら", name .. "・" .. shown(act, ...)) end)
        end
        scene("OnPevStart", mode, function(act)
            return SCENE.get(global, "__start__")(act, "タイトル")
        end)
        return global
    end

    local function select(global)
        return request("OnChoiceSelectEx", { [0] = "はい", [1] = "枝", [2] = global })
    end

    local CARRIED = "枝・開いた所=タイトル・引数=タイトル・ｒ１=枝・ｒ５=nil"

    test("トーク・演劇・設定のどの走り方でも、選んだ枝は出したシーンのローカル変数と引数で走る（Reference は今の要求の値）", function()
        for _, mode in ipairs({ false, "演劇", "設定" }) do
            with_env(function()
                local global = screen(mode or nil)
                local asked = request("OnPevStart", { [5] = "0" })
                expect(has(asked, "\\q[はい,枝")):toBe(true)
                expect(has(select(global), CARRIED)):toBe(true)
                expect(STORE.choice_carry):toBeNil()
            end)
        end
    end)

    test("時間切れの飛び先も、出したシーンのローカル変数と引数で走る", function()
        with_env(function()
            screen(nil, true)
            request("OnPevStart")
            local res = request("OnChoiceTimeout")
            expect(has(res, "時間切れ・開いた所=タイトル・引数=タイトル")):toBe(true)
        end)
    end)

    test("枝が出した次の選択肢の枝へも引き継ぐ", function()
        with_env(function()
            local global = scene("OnPevStart", nil, function(act)
                act.var["一つ目"] = "あ"
                say(act, "さくら", "一つ目。")
                act:choice("中", "中へ")
            end)
            local_scene(global, "中", function(act)
                act.var["二つ目"] = "い"
                say(act, "さくら", "二つ目。")
                act:choice("奥", "奥へ")
            end)
            local_scene(global, "奥", function(act)
                say(act, "さくら", tostring(act.var["一つ目"]) .. tostring(act.var["二つ目"]))
            end)
            request("OnPevStart")
            request("OnChoiceSelectEx", { [0] = "中へ", [1] = "中", [2] = global })
            expect(has(request("OnChoiceSelectEx", { [0] = "奥へ", [1] = "奥", [2] = global }), "あい")):toBe(true)
        end)
    end)

    test("選択肢を出した後に変えた変数の表は、枝へ届かない（出した時の写しを渡す）", function()
        with_env(function()
            local kept
            local global = screen(nil)
            scene("OnPevKeep", nil, function(act)
                kept = act.var
                return SCENE.get(global, "__start__")(act, "タイトル")
            end)
            request("OnPevKeep")
            kept["開いた所"] = "後から"
            expect(has(select(global), CARRIED)):toBe(true)
        end)
    end)

    test("別の出力を返した後は、前の選択肢のローカル変数を持ち越さない", function()
        with_env(function()
            local global = screen(nil)
            scene("OnPevOther", nil, function(act) say(act, "さくら", "別の話。") end)
            request("OnPevStart")
            request("OnPevOther")
            expect(STORE.choice_carry):toBeNil()
            expect(has(select(global), "枝・開いた所=nil・引数=nil")):toBe(true)
        end)
    end)

    test("途中の Call から戻った後に出した選択肢の枝は、呼んだ先でなく出したシーンの引数で走る", function()
        with_env(function()
            local global, prep
            global = scene("pev_画面", nil, function(act)
                act:restore_scene(SCENE.get(global, prep), act, "別")
                say(act, "さくら", "どうする？")
                act:choice("枝", "はい")
            end)
            prep = local_scene(global, "下ごしらえ", function() end)
            local_scene(global, "枝", function(act, ...) say(act, "さくら", "引数=" .. tostring((...))) end)
            scene("OnPevStart", nil, function(act)
                return SCENE.get(global, "__start__")(act, "タイトル")
            end)
            request("OnPevStart")
            expect(has(select(global), "引数=タイトル")):toBe(true)
        end)
    end)

    test("演劇の選択肢待ちを出し直しても、選んだ枝は出したシーンのローカル変数と引数で走る", function()
        with_env(function()
            local global = screen("演劇")
            request("OnPevStart")
            expect(has(second(), "\\q[はい,枝")):toBe(true)
            expect(has(select(global), CARRIED)):toBe(true)
        end)
    end)

    test("設定の選択肢が出た後に ＞演劇再開 で戻した演劇の選択肢も、演劇のシーンのローカル変数と引数で走る", function()
        with_env(function()
            local global = screen("演劇")
            local setting = scene("OnPevSet", "設定", function(act)
                act.var["開いた所"] = "メニュー"
                say(act, "さくら", "設定です。")
                act:choice("戻る", "戻る")
            end)
            local_scene(setting, "戻る", function(act)
                say(act, "さくら", "戻るよ。" .. tostring(act.var["開いた所"]))
                act:call_restore(nil, "演劇再開", nil)
            end)
            request("OnPevStart")
            request("OnPevSet")
            local back = request("OnChoiceSelectEx", { [0] = "戻る", [1] = "戻る", [2] = setting })
            expect(has(back, "戻るよ。メニュー")):toBe(true)
            local again = request("OnPlayNext", { [0] = wait_id(back) })
            expect(has(again, "\\q[はい,枝")):toBe(true)
            expect(has(select(global), CARRIED)):toBe(true)
        end)
    end)
end)

describe("リンクの飛び先へのローカル変数の引き継ぎ", function()
    local function link(act, display)
        act:line()
        act:actor_proxy("さくら"):talk("今日は")
        act:actor_proxy("さくら"):link("枝", display)
        act:actor_proxy("さくら"):talk("へ行こう。")
    end

    test("リンクを出した時のローカル変数と引数を、飛び先の名前で引ける", function()
        for _, mode in ipairs({ false, "演劇", "設定" }) do
            with_env(function()
                local kept
                local global = scene("pev_画面", mode or nil, function(act, from)
                    act.var["開いた所"] = from
                    kept = act.var
                    link(act, "公園")
                end)
                scene("OnPevStart", mode or nil, function(act)
                    return SCENE.get(global, "__start__")(act, "タイトル")
                end)
                expect(has(request("OnPevStart"), "\\_a[枝," .. global .. "]")):toBe(true)
                kept["開いた所"] = "後から"
                local carried = CHOICE_TIMEOUT.carried("枝")
                expect(carried.var["開いた所"]):toBe("タイトル")
                expect(carried.args[1]):toBe("タイトル")
                expect(CHOICE_TIMEOUT.carried("別の枝")):toBeNil()
            end)
        end
    end)

    test("同じ名前の選択肢とリンクが 1 本にあると、後の物の値になる", function()
        local function choice(act) act:choice("枝", "はい") end
        for _, emits in ipairs({ { link, choice }, { choice, link }, { link, link } }) do
            with_env(function()
                local global, first
                global = scene("OnPevStart", nil, function(act)
                    act:restore_scene(SCENE.get(global, first), act, "先")
                    return SCENE.get(global, defs[global].locals["後"])(act, "後")
                end)
                first = local_scene(global, "先", emits[1])
                local_scene(global, "後", emits[2])
                request("OnPevStart")
                expect(CHOICE_TIMEOUT.carried("枝").args[1]):toBe("後")
            end)
        end
    end)

    test("リンクの無いさくらスクリプトを返した後は引き継がない", function()
        with_env(function()
            scene("OnPevStart", nil, function(act) link(act, "公園") end)
            scene("OnPevOther", nil, function(act) say(act, "さくら", "別の話。") end)
            request("OnPevStart")
            expect(CHOICE_TIMEOUT.carried("枝") ~= nil):toBe(true)
            request("OnPevOther")
            expect(CHOICE_TIMEOUT.carried("枝")):toBeNil()
        end)
    end)

    test("演劇のリンクの 1 本を出し直しても、出した時の値を引ける", function()
        with_env(function()
            scene("OnPevStart", "演劇", function(act)
                act.var["開いた所"] = "庭"
                link(act, "公園")
            end)
            request("OnPevStart")
            STORE.choice_carry = nil
            local again = ENTRY.request({
                id = "OnSecondChange", method = "get", version = 30, reference = {},
                security_level = "local", status = "", dic = { ["X-Pasta-Time"] = "1" },
            })
            expect(has(again, "\\_a[枝,")):toBe(true)
            expect(CHOICE_TIMEOUT.carried("枝").var["開いた所"]):toBe("庭")
        end)
    end)
end)
