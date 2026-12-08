-- pasta.play 走り方の状態・柱からの受け取り・区切る act の印・ID・口のテスト
--
-- STORE.scenes はスイート間で共有されるため、衝突しない接頭辞 "ply21_" を使う。
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

package.loaded["pasta.store"] = nil
package.loaded["pasta.word"] = nil
package.loaded["pasta.scene"] = nil
package.loaded["pasta.act"] = nil
package.loaded["pasta"] = nil
package.loaded["pasta.play"] = nil

local STORE = require("pasta.store")
local SCENE = require("pasta.scene")
local PILLAR = require("pasta.pillar")
local ACT = require("pasta.act")
local PLAY = require("pasta.play")

local function case(name, fn)
    test(name, function()
        PILLAR._reset()
        PLAY._register()
        STORE.play = { mode = "トーク", line = 0, seq = 0 }
        local ok, err = pcall(fn)
        PILLAR._reset()
        STORE.play = { mode = "トーク", line = 0, seq = 0 }
        if not ok then error(err, 0) end
    end)
end

local function decl(key, value)
    return { key = key, value = value }
end

-- 生成コードと同じ形のシーン関数（init_scene にローカルの登録名を渡す）を登録する
local function gen(global, local_key, items)
    local SCN = SCENE.create_global_table(global)
    local local_name = local_key ~= "__start__" and local_key or nil
    local fn = function(act)
        act:init_scene(SCN, global, local_name, local_key, {}, nil)
    end
    SCENE.register(global, local_key, fn)
    SCENE.set_attrs(SCN, local_key, items)
    return fn
end

describe("pasta.play - 状態", function()
    case("起動はトークで、N 行目と通し番号は 0、待ちと取っておいた演劇は無い", function()
        STORE.reset()
        expect(STORE.play):toEqual({ mode = "トーク", line = 0, seq = 0 })
        expect(STORE.play.wait):toBeNil()
        expect(STORE.play.held):toBeNil()
    end)

    case("リセットで初めに戻る", function()
        STORE.play.mode = "演劇"
        STORE.play.line = 4
        STORE.play.seq = 9
        STORE.play.wait = { id = "9" }
        STORE.play.held = { mode = "演劇" }
        STORE.play.here = { global = "x" }
        STORE.reset()
        expect(STORE.play):toEqual({ mode = "トーク", line = 0, seq = 0 })
    end)

    case("確定した走り方を聞く: 演劇と設定は真、トークは偽", function()
        expect(PLAY.stepping_now()):toBe(false)
        STORE.play.mode = "演劇"
        expect(PLAY.stepping_now()):toBe(true)
        STORE.play.mode = "設定"
        expect(PLAY.stepping_now()):toBe(true)
    end)
end)

describe("pasta.play - 柱からの受け取り", function()
    case("着いたシーンの再生モードが act に置かれ、今のシーンと N 行目が初めに戻る", function()
        local fn = gen("ply21_劇_1", "__start__", { decl("再生モード", "演劇") })
        local act = ACT.new({})
        act._play_line = 5
        fn(act)
        expect(act._play_mode):toBe("演劇")
        expect(act._play_line):toBe(0)
        expect(act._play_here.global):toBe("ply21_劇_1")
        expect(act._play_here.local_key):toBe("__start__")
        expect(act._play_here.scene_name):toBe("ply21_劇_1")
        expect(act._play_here.local_scene_name):toBeNil()
    end)

    case("英字の名前でも読み、階層の最後の宣言が勝つ", function()
        local SCN = SCENE.create_global_table("ply21_英_1")
        SCENE.register("ply21_英_1", "__start__", function() end)
        SCENE.set_attrs(SCN, "__start__", { decl("再生モード", "演劇"), decl("play_mode", "設定") })
        local fn = gen("ply21_英_1", "場面_1", { decl("play_mode", "設定"), decl("再生モード", "トーク") })
        local act = ACT.new({})
        fn(act)
        expect(act._play_mode):toBe("トーク")
        expect(act._play_here.local_key):toBe("場面_1")
        expect(act._play_here.local_scene_name):toBe("場面_1")

        local g = ACT.new({})
        gen("ply21_英_1", "__start__", { decl("再生モード", "演劇"), decl("play_mode", "設定") })(g)
        expect(g._play_mode):toBe("設定")
    end)

    case("値の無いシーンでは前の走り方が続き、今のシーンだけ替わる", function()
        local first = gen("ply21_前_1", "__start__", { decl("再生モード", "演劇") })
        local second = gen("ply21_後_1", "__start__", {})
        local act = ACT.new({})
        first(act)
        act._play_line = 3
        second(act)
        expect(act._play_mode):toBe("演劇")
        expect(act._play_line):toBe(0)
        expect(act._play_here.global):toBe("ply21_後_1")
    end)

    case("区切る act の印を付けると、確定した走り方から始まり、値の無いシーンでもそのまま", function()
        STORE.play.mode = "演劇"
        local act = ACT.new({})
        PLAY.drive(act)
        expect(act._play_driven):toBe(true)
        expect(act._play_mode):toBe("演劇")
        gen("ply21_無_1", "__start__", {})(act)
        expect(act._play_mode):toBe("演劇")
        expect(PLAY.stepping(act)):toBe(true)
    end)

    case("深さ 0 でない着地（途中の行の＞の先）では何も置かない", function()
        local fn = gen("ply21_深_1", "__start__", { decl("再生モード", "設定") })
        local act = ACT.new({})
        act._call_depth = 1
        fn(act)
        expect(act._play_mode):toBeNil()
        expect(act._play_here):toBeNil()
    end)

    case("確定と取り消しの知らせでは何もしない", function()
        gen("ply21_確_1", "__start__", { decl("再生モード", "演劇") })
        local act = ACT.new({})
        for _, phase in ipairs({ "確定", "取り消し" }) do
            PLAY.on_mode_arrive({ phase = phase, global = "ply21_確_1", local_key = "__start__", act = act })
        end
        expect(act._play_mode):toBeNil()
        expect(act._play_here):toBeNil()
    end)
end)

describe("pasta.play - 区切る act かを聞く", function()
    case("印の無い act は、走り方が演劇でも区切らない", function()
        local act = ACT.new({})
        act._play_mode = "演劇"
        expect(PLAY.stepping(act)):toBe(false)
    end)

    case("印の有る act でも、トークなら区切らない。設定なら区切る", function()
        local act = ACT.new({})
        PLAY.drive(act)
        expect(act._play_mode):toBe("トーク")
        expect(PLAY.stepping(act)):toBe(false)
        act._play_mode = "設定"
        expect(PLAY.stepping(act)):toBe(true)
    end)

    case("先に柱で置いた走り方は、印を付けても替わらない", function()
        local act = ACT.new({})
        act._play_mode = "設定"
        PLAY.drive(act)
        expect(act._play_mode):toBe("設定")
    end)
end)

describe("pasta.play - ID と口", function()
    case("次の ID は十進の文字列で、重ならない", function()
        local seen = {}
        for i = 1, 50 do
            local id = PLAY.next_id()
            expect(type(id)):toBe("string")
            expect(id):toBe(tostring(i))
            expect(seen[id]):toBeNil()
            seen[id] = true
        end
        expect(STORE.play.seq):toBe(50)
    end)

    case("読込と巻き戻しの口: 値が無ければ演劇、在ればその値", function()
        expect(PLAY.mode_for_restore(nil)):toBe("演劇")
        expect(PLAY.mode_for_restore("設定")):toBe("設定")
        expect(PLAY.mode_for_restore("トーク")):toBe("トーク")
    end)

    case("頭出しと演劇が始まった知らせの口は関数を受け取る", function()
        PLAY.on_seek(function() return false end)
        PLAY.on_stage_start(function() end)
        expect(PLAY.MODE):toEqual({ TALK = "トーク", STAGE = "演劇", SETTING = "設定" })
    end)
end)
