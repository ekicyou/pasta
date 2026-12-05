-- pasta.cue_state 残る命令の覚えた値・区分の音量・写しと置き直しのテスト
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

local STORE = require("pasta.store")
local SAVE = require("pasta.save")
local CUE_STATE = require("pasta.cue_state")

local function ok_response(value)
    return "SHIORI/3.0 200 OK\r\nCharset: UTF-8\r\nValue: " .. value .. "\r\n\r\n"
end

local function fresh()
    STORE.reset()
    CUE_STATE.commit_returned({ method = "get" }, nil)
    SAVE.pasta_volume_music = nil
    SAVE.pasta_volume_effect = nil
    SAVE.pasta_volume_voice = nil
end

local function music(name)
    return { ["曲@"] = { head = { "曲" }, args = { name } } }
end

describe("pasta.cue_state - 鍵", function()
    test("頭を , でつなぎ @ と対象を足す", function()
        expect(CUE_STATE.key_of({ head = { "a", "b" } }, "さくら", { "1" })):toBe("a,b@さくら")
        expect(CUE_STATE.key_of({ head = { "曲" }, known = "曲" }, nil, { "x.ogg" })):toBe("曲@")
    end)

    test("音量は区分を足す", function()
        expect(CUE_STATE.key_of({ head = { "音量" }, known = "音量" }, nil, { "曲", "50" })):toBe("音量@曲")
    end)
end)

describe("pasta.cue_state - 読み込みで空から", function()
    test("STORE は空の cue_state で始まり、reset で空に戻る", function()
        package.loaded["pasta.store"] = nil
        local store = require("pasta.store")
        expect(store.cue_state):toEqual({})
        store.cue_state["x@"] = { head = { "x" }, args = {} }
        store.reset()
        expect(store.cue_state):toEqual({})
        package.loaded["pasta.store"] = STORE
    end)

    test("確定した値が無ければ get は nil", function()
        fresh()
        expect(CUE_STATE.get("曲@")):toBeNil()
        expect(CUE_STATE.values()):toEqual({})
    end)
end)

describe("pasta.cue_state - 控えと確定", function()
    test("200 の本文に入った控えだけを確定する", function()
        fresh()
        CUE_STATE.stage("\\![sound,loop,a.ogg]", music("a.ogg"))
        CUE_STATE.stage("\\![sound,loop,b.ogg]", music("b.ogg"))
        CUE_STATE.commit_returned({ method = "get" }, ok_response("\\![sound,loop,a.ogg]\\e"))
        expect(CUE_STATE.get("曲@").args):toEqual({ "a.ogg" })
    end)

    test("NOTIFY では確定しない", function()
        fresh()
        CUE_STATE.stage("s1", music("a.ogg"))
        CUE_STATE.commit_returned({ method = "notify" }, ok_response("s1"))
        expect(CUE_STATE.get("曲@")):toBeNil()
    end)

    test("200 でない応答と本文に無い控えは確定しない", function()
        fresh()
        CUE_STATE.stage("s1", music("a.ogg"))
        CUE_STATE.commit_returned({ method = "get" }, "SHIORI/3.0 204 No Content\r\n\r\n")
        expect(CUE_STATE.get("曲@")):toBeNil()
        CUE_STATE.stage("s1", music("a.ogg"))
        CUE_STATE.commit_returned({ method = "get" }, ok_response("other"))
        expect(CUE_STATE.get("曲@")):toBeNil()
    end)

    test("控えはいつも空になる", function()
        fresh()
        CUE_STATE.stage("s1", music("a.ogg"))
        CUE_STATE.commit_returned({ method = "notify" }, ok_response("s1"))
        CUE_STATE.commit_returned({ method = "get" }, ok_response("s1"))
        expect(CUE_STATE.get("曲@")):toBeNil()
    end)

    test("確定した値は控えの表と別の写し", function()
        fresh()
        local pending = music("a.ogg")
        CUE_STATE.commit(pending)
        pending["曲@"].args[1] = "z.ogg"
        expect(CUE_STATE.get("曲@").args):toEqual({ "a.ogg" })
    end)
end)

describe("pasta.cue_state - 区分の音量", function()
    test("無い・数でない・範囲の外は 100", function()
        fresh()
        expect(CUE_STATE.volume("曲")):toBe(100)
        SAVE.pasta_volume_effect = "50"
        expect(CUE_STATE.volume("効果音")):toBe(100)
        SAVE.pasta_volume_voice = 101
        expect(CUE_STATE.volume("声")):toBe(100)
        SAVE.pasta_volume_voice = -1
        expect(CUE_STATE.volume("声")):toBe(100)
        SAVE.pasta_volume_voice = 0 / 0
        expect(CUE_STATE.volume("声")):toBe(100)
        SAVE.pasta_volume_music = 0
        expect(CUE_STATE.volume("曲")):toBe(0)
        fresh()
    end)

    test("確定の時に予約グローバル変数へ書く", function()
        fresh()
        CUE_STATE.stage("v", {
            ["音量@曲"] = { head = { "音量" }, args = { "曲", "40" } },
            ["音量@声"] = { head = { "音量" }, args = { "声", "70" } },
        })
        expect(CUE_STATE.volume("曲")):toBe(100)
        CUE_STATE.commit_returned({ method = "get" }, ok_response("v"))
        expect(SAVE.pasta_volume_music):toBe(40)
        expect(SAVE.pasta_volume_voice):toBe(70)
        expect(CUE_STATE.volume("曲")):toBe(40)
        expect(CUE_STATE.volume("声")):toBe(70)
        expect(CUE_STATE.volume("効果音")):toBe(100)
        fresh()
    end)

    test("NOTIFY の音量は書かない", function()
        fresh()
        CUE_STATE.stage("v", { ["音量@曲"] = { head = { "音量" }, args = { "曲", "40" } } })
        CUE_STATE.commit_returned({ method = "notify" }, ok_response("v"))
        expect(SAVE.pasta_volume_music):toBeNil()
    end)
end)

describe("pasta.cue_state - 写しと置き直し", function()
    test("values は深い写し", function()
        fresh()
        CUE_STATE.commit(music("a.ogg"))
        local v = CUE_STATE.values()
        v["曲@"].args[1] = "z.ogg"
        expect(CUE_STATE.get("曲@").args):toEqual({ "a.ogg" })
    end)

    test("アクターに付く値だけを写し、置き直しで往復する", function()
        fresh()
        CUE_STATE.commit({
            ["曲@"] = { head = { "曲" }, args = { "a.ogg" } },
            ["透明度@さくら"] = { head = { "透明度" }, target = "さくら", args = { "50" }, actor = true },
            ["位置@うにゅう"] = { head = { "位置" }, target = "うにゅう", args = { "10", "20" }, actor = true },
        })
        local snap = CUE_STATE.snapshot_actor()
        expect(snap):toEqual({
            ["透明度@さくら"] = { head = { "透明度" }, target = "さくら", args = { "50" }, actor = true },
            ["位置@うにゅう"] = { head = { "位置" }, target = "うにゅう", args = { "10", "20" }, actor = true },
        })

        CUE_STATE.commit({
            ["透明度@さくら"] = { head = { "透明度" }, target = "さくら", args = { "80" }, actor = true },
            ["大きさ@さくら"] = { head = { "大きさ" }, target = "さくら", args = { "120" }, actor = true },
        })
        CUE_STATE.restore_actor(snap)
        snap["透明度@さくら"].args[1] = "0"

        expect(CUE_STATE.values()):toEqual({
            ["曲@"] = { head = { "曲" }, args = { "a.ogg" } },
            ["透明度@さくら"] = { head = { "透明度" }, target = "さくら", args = { "50" }, actor = true },
            ["位置@うにゅう"] = { head = { "位置" }, target = "うにゅう", args = { "10", "20" }, actor = true },
        })
        fresh()
    end)
end)
