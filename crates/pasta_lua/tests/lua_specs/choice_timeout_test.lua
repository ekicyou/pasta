-- ============================================================================
-- pasta.choice_timeout 時間切れの飛び先の記憶のテスト
-- ============================================================================

local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

describe("CHOICE_TIMEOUT", function()
    local CHOICE_TIMEOUT
    local STORE

    local function setup()
        package.loaded["pasta.choice_timeout"] = nil
        package.loaded["pasta.store"] = nil
        STORE = require("pasta.store")
        CHOICE_TIMEOUT = require("pasta.choice_timeout")
    end

    local function get(id)
        return { method = "get", id = id }
    end

    local function ok(script)
        return "SHIORI/3.0 200 OK\r\nValue: " .. script .. "\r\n\r\n"
    end

    local NO_CONTENT = "SHIORI/3.0 204 No Content\r\n\r\n"

    local function tok(target, scope)
        return { type = "choice_timeout", ms = 1000, target = target, scope = scope }
    end

    local function remember(target, scope)
        CHOICE_TIMEOUT.stage("\\0あ\\q[はい,はい]", tok(target, scope))
        CHOICE_TIMEOUT.commit_returned(get("OnTalk"), ok("\\0あ\\q[はい,はい]"))
    end

    test("200 で返した控えの飛び先とスコープを覚える", function()
        setup()
        remember("待ちくたびれ", "会話1")
        expect(STORE.choice_timeout.target):toBe("待ちくたびれ")
        expect(STORE.choice_timeout.scope):toBe("会話1")
    end)

    test("改行を含む控えも応答に入っていれば覚える", function()
        setup()
        CHOICE_TIMEOUT.stage("\\0あ\r\n\\q[はい,はい]", tok("待ち", "会話1"))
        CHOICE_TIMEOUT.commit_returned(get("OnTalk"), ok("\\0あ  \\q[はい,はい]"))
        expect(STORE.choice_timeout.target):toBe("待ち")
    end)

    test("別の 200 で消える", function()
        setup()
        remember("待ち", "会話1")
        CHOICE_TIMEOUT.commit_returned(get("OnTalk"), ok("\\0別の話"))
        expect(STORE.choice_timeout):toBe(nil)
    end)

    test("応答に入らなかった控えは確定しない", function()
        setup()
        CHOICE_TIMEOUT.stage("\\0捨てた", tok("待ち", "会話1"))
        CHOICE_TIMEOUT.commit_returned(get("OnTalk"), ok("\\0返した"))
        expect(STORE.choice_timeout):toBe(nil)
    end)

    test("204 では残る", function()
        setup()
        remember("待ち", "会話1")
        CHOICE_TIMEOUT.commit_returned(get("OnTalk"), NO_CONTENT)
        expect(STORE.choice_timeout.target):toBe("待ち")
    end)

    test("NOTIFY では残り、控えは捨てる", function()
        setup()
        remember("待ち", "会話1")
        CHOICE_TIMEOUT.stage("\\0通知", tok("別", "会話2"))
        CHOICE_TIMEOUT.commit_returned({ method = "notify", id = "OnTalk" }, ok("\\0通知"))
        expect(STORE.choice_timeout.target):toBe("待ち")
        CHOICE_TIMEOUT.commit_returned(get("OnTalk"), NO_CONTENT)
        expect(STORE.choice_timeout.target):toBe("待ち")
    end)

    test("On で始まらない要求の 200 では残り、控えは捨てる", function()
        setup()
        remember("待ち", "会話1")
        CHOICE_TIMEOUT.stage("メニューの値", tok("別", "会話2"))
        CHOICE_TIMEOUT.commit_returned(get("recommend_menu"), ok("メニューの値"))
        expect(STORE.choice_timeout.target):toBe("待ち")
        CHOICE_TIMEOUT.commit_returned(get("OnTalk"), NO_CONTENT)
        expect(STORE.choice_timeout.target):toBe("待ち")
    end)

    test("500 では残る", function()
        setup()
        remember("待ち", "会話1")
        CHOICE_TIMEOUT.commit_returned(get("OnTalk"), "SHIORI/3.0 500 Internal Server Error\r\n\r\n")
        expect(STORE.choice_timeout.target):toBe("待ち")
    end)

    test("選択のイベントで消える（204 でも）", function()
        for _, id in ipairs({ "OnChoiceSelect", "OnChoiceSelectEx" }) do
            setup()
            remember("待ち", "会話1")
            CHOICE_TIMEOUT.commit_returned(get(id), NO_CONTENT)
            expect(STORE.choice_timeout):toBe(nil)
        end
    end)

    test("選択のイベントの 200 は、その応答の控えで置き換える", function()
        setup()
        remember("待ち", "会話1")
        CHOICE_TIMEOUT.stage("\\0次\\q[a,a]", tok("次の待ち", "会話2"))
        CHOICE_TIMEOUT.commit_returned(get("OnChoiceSelectEx"), ok("\\0次\\q[a,a]"))
        expect(STORE.choice_timeout.target):toBe("次の待ち")
        expect(STORE.choice_timeout.scope):toBe("会話2")
    end)

    test("取り出すと消える", function()
        setup()
        remember("待ち", "会話1")
        local memo = CHOICE_TIMEOUT.take()
        expect(memo.target):toBe("待ち")
        expect(memo.scope):toBe("会話1")
        expect(STORE.choice_timeout):toBe(nil)
        expect(CHOICE_TIMEOUT.take()):toBe(nil)
    end)

    test("飛び先の無い最後の ！select で消える", function()
        setup()
        remember("待ち", "会話1")
        remember(nil, "会話1")
        expect(STORE.choice_timeout):toBe(nil)
    end)

    test("選択肢の無い出力は控えず、返したら消える", function()
        setup()
        remember("待ち", "会話1")
        CHOICE_TIMEOUT.stage("\\0選択肢なし", nil)
        CHOICE_TIMEOUT.commit_returned(get("OnTalk"), ok("\\0選択肢なし"))
        expect(STORE.choice_timeout):toBe(nil)
    end)

    test("控えは毎回の確定で空になる", function()
        setup()
        CHOICE_TIMEOUT.stage("\\0古い", tok("待ち", "会話1"))
        CHOICE_TIMEOUT.commit_returned(get("OnTalk"), NO_CONTENT)
        CHOICE_TIMEOUT.commit_returned(get("OnTalk"), ok("\\0古い"))
        expect(STORE.choice_timeout):toBe(nil)
    end)

    test("STORE.reset で消える", function()
        setup()
        remember("待ち", "会話1")
        STORE.reset()
        expect(STORE.choice_timeout):toBe(nil)
    end)

    local function carry(script, var, args)
        local choice = { type = "choice", target = "はい", var = var, args = args }
        local timeout = { type = "choice_timeout", ms = 1000, target = "待ち", scope = "会話1", var = var, args = args }
        CHOICE_TIMEOUT.stage(script, timeout, { choice })
        CHOICE_TIMEOUT.commit_returned(get("OnTalk"), ok(script))
    end

    test("200 で返した選択肢の、枝へ引き継ぐローカル変数と引数を飛び先ごとに覚える（時間切れの飛び先にも付ける）", function()
        setup()
        local var, args = { x = 1 }, { "a" }
        carry("\\0あ\\q[はい,はい]", var, args)
        expect(CHOICE_TIMEOUT.carried("はい").var):toBe(var)
        expect(CHOICE_TIMEOUT.carried("はい").args):toBe(args)
        expect(CHOICE_TIMEOUT.carried("いいえ")):toBe(nil)
        expect(STORE.choice_timeout.var):toBe(var)
        expect(STORE.choice_timeout.args):toBe(args)
    end)

    test("時間切れの飛び先の無い選択肢も、枝へ引き継ぐ値を覚える", function()
        setup()
        CHOICE_TIMEOUT.stage("\\0あ\\q[はい,はい]", nil, { { type = "choice", target = "はい", var = { x = 1 } } })
        CHOICE_TIMEOUT.commit_returned(get("OnTalk"), ok("\\0あ\\q[はい,はい]"))
        expect(CHOICE_TIMEOUT.carried("はい").var.x):toBe(1)
        expect(STORE.choice_timeout):toBe(nil)
    end)

    test("枝へ引き継ぐ値は、別の 200・選択と時間切れのイベント（204 でも）・取り出し・STORE.reset で消え、204 と NOTIFY では残る", function()
        local clears = {
            function() CHOICE_TIMEOUT.commit_returned(get("OnTalk"), ok("\\0別の話")) end,
            function() CHOICE_TIMEOUT.commit_returned(get("OnChoiceSelectEx"), NO_CONTENT) end,
            function() CHOICE_TIMEOUT.commit_returned(get("OnChoiceTimeout"), NO_CONTENT) end,
            function() CHOICE_TIMEOUT.take() end,
            function() STORE.reset() end,
        }
        for _, clear in ipairs(clears) do
            setup()
            carry("\\0あ\\q[はい,はい]", {}, {})
            clear()
            expect(STORE.choice_carry):toBe(nil)
        end
        setup()
        carry("\\0あ\\q[はい,はい]", {}, {})
        CHOICE_TIMEOUT.commit_returned(get("OnTalk"), NO_CONTENT)
        CHOICE_TIMEOUT.commit_returned({ method = "notify", id = "OnTalk" }, ok("\\0通知"))
        expect(CHOICE_TIMEOUT.carried("はい") ~= nil):toBe(true)
    end)
end)
