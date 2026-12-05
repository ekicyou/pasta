-- pasta.shiori.tag（タグの引数を守る関数・数の表記・タグ全体）のテスト
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

local function tag()
    return require("pasta.shiori.tag")
end

describe("TAG.arg", function()
    test("特別な字のない文字列はそのまま", function()
        expect(tag().arg("abc")):toBe("abc")
    end)
    test("カンマを含むと引用符で囲む", function()
        expect(tag().arg("a,b")):toBe('"a,b"')
    end)
    test("] は \\] にエスケープ", function()
        expect(tag().arg("x]y")):toBe("x\\]y")
    end)
    test("引用符は二重にして囲む", function()
        expect(tag().arg('"q"')):toBe('"""q"""')
    end)
    test("\\ と % はエスケープ", function()
        expect(tag().arg("a\\b%c")):toBe("a\\\\b\\%c")
    end)
end)

describe("TAG.num", function()
    test("整数", function()
        expect(tag().num(42)):toBe("42")
        expect(tag().num(-3)):toBe("-3")
    end)
    test("整数の値の小数は整数の表記", function()
        expect(tag().num(10.0)):toBe("10")
        expect(tag().num(-0.0)):toBe("0")
    end)
    test("小数", function()
        expect(tag().num(1.5)):toBe("1.5")
        expect(tag().num(0.25)):toBe("0.25")
    end)
end)

describe("TAG.bang", function()
    test("各引数を守ってつなぐ", function()
        expect(tag().bang({ "set", "property", "a,b", "x]y" })):toBe('\\![set,property,"a,b",x\\]y]')
    end)
end)

local STORE
local SAVE = require("pasta.save")
local BASEWARE = require("pasta.baseware")

-- 別名表・定義の控え・形の登録は pasta.cue の中に在るので、別名表を差し替えた pasta.cue と
-- それを掴む cue_render をこのテストの間だけ読み直し、終われば元へ戻す
local function with_render(alias, fn)
    local saved = {
        cfg = package.loaded["pasta.config"],
        cue = package.loaded["pasta.cue"],
        render = package.loaded["pasta.shiori.cue_render"],
        bw_name = SAVE.pasta_baseware_name,
        bw_version = SAVE.pasta_baseware_version,
    }
    package.loaded["pasta.config"] = {
        get = function(section, key, default)
            if section == "cue" and key == "alias" then return alias end
            return default
        end,
    }
    package.loaded["pasta.cue"] = nil
    package.loaded["pasta.shiori.cue_render"] = nil
    STORE = require("pasta.store")
    STORE.reset()
    local ok, err = pcall(function()
        local CUE = require("pasta.cue")
        fn(require("pasta.shiori.cue_render"), CUE)
    end)
    package.loaded["pasta.config"] = saved.cfg
    package.loaded["pasta.cue"] = saved.cue
    package.loaded["pasta.shiori.cue_render"] = saved.render
    SAVE.pasta_baseware_name = saved.bw_name
    SAVE.pasta_baseware_version = saved.bw_version
    STORE.reset()
    if not ok then error(err, 0) end
end

local function cue(CUE, name, target, args, force)
    return { type = "cue", def = CUE.def(name), target = target, args = args or {}, force = force }
end

local function baseware(name)
    BASEWARE.observe({ id = "basewareversion", reference = { [0] = "1.0.0", name } })
end

describe("CUE_RENDER - 文脈", function()
    test("既定は瞬間の命令を出し、仮の値は空・字はまだ出していない・cue だけ", function()
        with_render(nil, function(R)
            expect(R.new()):toEqual({ instant = true, pending = {}, emitted = false, cue_only = true })
            expect(R.new({ instant = false }).instant):toBe(false)
        end)
    end)
end)

describe("CUE_RENDER - 既定の形", function()
    test("知らない名前は頭・対象・引数の順", function()
        with_render(nil, function(R, CUE)
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "bind", nil, { "閉じる", "赤", "1" }))):toBe("\\![bind,閉じる,赤,1]")
            expect(R.render(ctx, cue(CUE, "合図", "さくら", { "a" }))):toBe("\\![合図,さくら,a]")
            expect(ctx.emitted):toBe(true)
        end)
    end)

    test("引数が無ければ頭と対象だけ", function()
        with_render(nil, function(R, CUE)
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "合図"))):toBe("\\![合図]")
            expect(R.render(ctx, cue(CUE, "合図", "アクター:名前"))):toBe("\\![合図,アクター:名前]")
        end)
    end)

    test("別名表の名前は表の頭で出す", function()
        with_render({ ["揺れ"] = { "shake", "x" } }, function(R, CUE)
            expect(R.render(R.new(), cue(CUE, "揺れ", nil, { "3" }))):toBe("\\![shake,x,3]")
        end)
    end)

    test("引数と対象をエスケープ・引用する", function()
        with_render(nil, function(R, CUE)
            expect(R.render(R.new(), cue(CUE, "x", "a,b", { "x]y", '"q"' })))
                :toBe('\\![x,"a,b",x\\]y,"""q"""]')
        end)
    end)

    test("待つは今の待ちと同じ \\_w[ms]", function()
        with_render(nil, function(R, CUE)
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "待つ", nil, { "500" }))):toBe("\\_w[500]")
            expect(R.render(ctx, cue(CUE, "待つ", nil, { "1.5" }))):toBe("\\_w[1]")
        end)
    end)

    test("舞台・転換は登録が無ければ何も出さない", function()
        with_render(nil, function(R, CUE)
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "舞台", nil, { "開く" }))):toBe("")
            expect(R.render(ctx, cue(CUE, "転換", nil, { "500" }))):toBe("")
            expect(ctx.emitted):toBe(false)
        end)
    end)
end)

describe("CUE_RENDER - 同じ値の省略", function()
    local ALIAS = { bind = { tag = { "bind" }, remain = true } }

    test("この 1 本の仮の値と同じなら出さない", function()
        with_render(ALIAS, function(R, CUE)
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "bind", "さくら", { "1" }))):toBe("\\![bind,さくら,1]")
            expect(R.render(ctx, cue(CUE, "bind", "さくら", { "1" }))):toBe("")
            expect(R.render(ctx, cue(CUE, "bind", "さくら", { "2" }))):toBe("\\![bind,さくら,2]")
            expect(ctx.pending["bind@さくら"]):toEqual({ head = { "bind" }, target = "さくら", args = { "2" } })
        end)
    end)

    test("仮の値が無ければ確定した値と比べ、確定した値は変えない", function()
        with_render(ALIAS, function(R, CUE)
            STORE.cue_state["bind@さくら"] = { head = { "bind" }, target = "さくら", args = { "1" } }
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "bind", "さくら", { "1" }))):toBe("")
            expect(R.render(ctx, cue(CUE, "bind", "うにゅう", { "1" }))):toBe("\\![bind,うにゅう,1]")
            expect(STORE.cue_state["bind@さくら"].args):toEqual({ "1" })
            expect(STORE.cue_state["bind@うにゅう"]):toBeNil()
        end)
    end)

    test("全部書きの印があれば同じ値でも出す", function()
        with_render(ALIAS, function(R, CUE)
            local ctx = R.new()
            R.render(ctx, cue(CUE, "bind", nil, { "1" }))
            expect(R.render(ctx, cue(CUE, "bind", nil, { "1" }, true))):toBe("\\![bind,1]")
        end)
    end)

    test("引数なしは「無い」の値。覚えていなければ出し、「無い」同士なら出さない", function()
        with_render(ALIAS, function(R, CUE)
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "bind"))):toBe("\\![bind]")
            expect(ctx.pending["bind@"].args):toEqual({})
            expect(R.render(ctx, cue(CUE, "bind"))):toBe("")
            expect(R.render(ctx, cue(CUE, "bind", nil, { "1" }))):toBe("\\![bind,1]")
            expect(R.render(ctx, cue(CUE, "bind"))):toBe("\\![bind]")
        end)
    end)

    test("瞬間の命令は同じ値でも毎回出し、仮の値に入らない", function()
        with_render(nil, function(R, CUE)
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "合図", nil, { "1" }))):toBe("\\![合図,1]")
            expect(R.render(ctx, cue(CUE, "合図", nil, { "1" }))):toBe("\\![合図,1]")
            expect(ctx.pending):toEqual({})
        end)
    end)

    test("残る命令と同じタグを瞬間の命令で書いても覚えた値に入らない", function()
        with_render(ALIAS, function(R, CUE)
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "set", nil, { "alpha", "50" }))):toBe("\\![set,alpha,50]")
            expect(ctx.pending):toEqual({})
            expect(STORE.cue_state):toEqual({})
        end)
    end)
end)

describe("CUE_RENDER - 瞬間の命令を出さない組み立て", function()
    test("瞬間の命令（待つを含む）は出さず、残る命令は出す", function()
        with_render({ bind = { tag = { "bind" }, remain = true } }, function(R, CUE)
            local ctx = R.new({ instant = false })
            expect(R.render(ctx, cue(CUE, "合図"))):toBe("")
            expect(R.render(ctx, cue(CUE, "待つ", nil, { "500" }))):toBe("")
            expect(R.render(ctx, cue(CUE, "効果音", nil, { "a.wav" }))):toBe("")
            expect(ctx.emitted):toBe(false)
            expect(R.render(ctx, cue(CUE, "bind", nil, { "1" }))):toBe("\\![bind,1]")
            expect(ctx.emitted):toBe(true)
        end)
    end)
end)

describe("CUE_RENDER - play・parallel", function()
    local ALIAS = { ["流す"] = { "play", "x" }, ["並べる"] = { tag = { "parallel" }, remain = true } }

    test("areka なら出す", function()
        with_render(ALIAS, function(R, CUE)
            baseware("areka")
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "流す", nil, { "1" }))):toBe("\\![play,x,1]")
            expect(R.render(ctx, cue(CUE, "並べる", nil, { "a" }))):toBe("\\![parallel,a]")
            expect(R.render(ctx, cue(CUE, "play"))):toBe("\\![play]")
        end)
    end)

    test("SSP では別名表の物も直に書いた物も出さず、残る命令の仮の値は持つ", function()
        with_render(ALIAS, function(R, CUE)
            baseware("SSP")
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "流す", nil, { "1" }))):toBe("")
            expect(R.render(ctx, cue(CUE, "parallel", nil, { "a" }))):toBe("")
            expect(R.render(ctx, cue(CUE, "並べる", nil, { "a" }))):toBe("")
            expect(ctx.pending["parallel@"].args):toEqual({ "a" })
            expect(ctx.emitted):toBe(false)
        end)
    end)
end)

describe("CUE_RENDER - 形の差し替え", function()
    test("登録された形に文脈を渡し、返った文字列を使う。default は既定の形", function()
        with_render(nil, function(R, CUE)
            baseware("areka")
            local seen
            CUE.define_format("待つ", function(c)
                seen = c
                return "[" .. c.default() .. "]"
            end)
            local spots = { ["さくら"] = 0 }
            local token = cue(CUE, "待つ", nil, { "300" })
            expect(R.render(R.new(), token, spots, 0)):toBe("[\\_w[300]]")
            expect(seen.token):toBe(token)
            expect(seen.prev):toBeNil()
            expect(seen.baseware):toBe(BASEWARE)
            expect(seen.baseware.is_areka()):toBe(true)
            expect(seen.spots):toBe(spots)
            expect(seen.cur_spot):toBe(0)
        end)
    end)

    test("登録が在れば舞台も出し、前の値を渡して仮の値を改める", function()
        with_render(nil, function(R, CUE)
            local prevs = {}
            CUE.define_format("舞台", function(c)
                prevs[#prevs + 1] = c.prev and c.prev.args[1] or "nil"
                return "<" .. c.token.args[1] .. ">" .. c.default()
            end)
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "舞台", nil, { "開く" }))):toBe("<開く>")
            expect(R.render(ctx, cue(CUE, "舞台", nil, { "開く" }))):toBe("")
            expect(R.render(ctx, cue(CUE, "舞台", nil, { "閉じる" }))):toBe("<閉じる>")
            expect(prevs):toEqual({ "nil", "開く" })
        end)
    end)

    test("知らない名前は登録を見ない", function()
        with_render(nil, function(R, CUE)
            CUE.define_format("合図", function() return "x" end)
            expect(R.render(R.new(), cue(CUE, "合図"))):toBe("\\![合図]")
        end)
    end)
end)
