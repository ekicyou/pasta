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
        music = SAVE.pasta_volume_music,
        effect = SAVE.pasta_volume_effect,
        voice = SAVE.pasta_volume_voice,
    }
    SAVE.pasta_volume_music, SAVE.pasta_volume_effect, SAVE.pasta_volume_voice = nil, nil, nil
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
    SAVE.pasta_volume_music, SAVE.pasta_volume_effect, SAVE.pasta_volume_voice = saved.music, saved.effect, saved.voice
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
            expect(R.new()):toEqual({
                instant = true, pending = {}, emitted = false, cue_only = true, cue_seen = false,
            })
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

describe("CUE_RENDER - 音", function()
    test("曲は前の曲を止めてから新しい曲をループで鳴らし、引数なしは止めるだけ", function()
        with_render(nil, function(R, CUE)
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "曲", nil, { "a.ogg" }))):toBe("\\![sound,loop,a.ogg]")
            expect(R.render(ctx, cue(CUE, "曲", nil, { "b,c.ogg" })))
                :toBe('\\![sound,stop,a.ogg]\\![sound,loop,"b,c.ogg"]')
            expect(R.render(ctx, cue(CUE, "曲"))):toBe('\\![sound,stop,"b,c.ogg"]')
            expect(R.render(ctx, cue(CUE, "曲"))):toBe("")
        end)
    end)

    test("曲は確定した値の曲を止める。覚えていなければ引数なしは何も出さない", function()
        with_render(nil, function(R, CUE)
            expect(R.render(R.new(), cue(CUE, "曲"))):toBe("")
            STORE.cue_state["曲@"] = { head = { "曲" }, args = { "x.ogg" } }
            expect(R.render(R.new(), cue(CUE, "曲", nil, { "y.ogg" })))
                :toBe("\\![sound,stop,x.ogg]\\![sound,loop,y.ogg]")
        end)
    end)

    test("環境音は減った名前を止め、増えた名前を鳴らし、両方に在る名前には何も出さない", function()
        with_render(nil, function(R, CUE)
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "環境音", nil, { "雨", "風" })))
                :toBe("\\![sound,loop,雨]\\![sound,loop,風]")
            expect(R.render(ctx, cue(CUE, "環境音", nil, { "風", "虫" })))
                :toBe("\\![sound,stop,雨]\\![sound,loop,虫]")
            expect(R.render(ctx, cue(CUE, "環境音"))):toBe("\\![sound,stop,風]\\![sound,stop,虫]")
        end)
    end)

    test("環境音は順を見ない集まりで比べる", function()
        with_render(nil, function(R, CUE)
            STORE.cue_state["環境音@"] = { head = { "環境音" }, args = { "雨", "風" } }
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "環境音", nil, { "風", "雨" }))):toBe("")
            expect(ctx.pending):toEqual({})
            expect(R.render(ctx, cue(CUE, "環境音", nil, { "風" }))):toBe("\\![sound,stop,雨]")
        end)
    end)

    test("効果音は 1 回鳴らし、同じ名前でも毎回出す", function()
        with_render(nil, function(R, CUE)
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "効果音", nil, { "雷.wav" }))):toBe("\\![sound,play,雷.wav]")
            expect(R.render(ctx, cue(CUE, "効果音", nil, { "雷.wav" }))):toBe("\\![sound,play,雷.wav]")
        end)
    end)

    test("区分の音量が 100 でなければ鳴らすタグの直後に音量を出す", function()
        with_render(nil, function(R, CUE)
            SAVE.pasta_volume_music = 50
            SAVE.pasta_volume_effect = 30
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "曲", nil, { "a" })))
                :toBe("\\![sound,loop,a]\\![sound,option,a,--volume=50]")
            expect(R.render(ctx, cue(CUE, "曲", nil, { "b" })))
                :toBe("\\![sound,stop,a]\\![sound,loop,b]\\![sound,option,b,--volume=50]")
            expect(R.render(ctx, cue(CUE, "効果音", nil, { "e" })))
                :toBe("\\![sound,play,e]\\![sound,option,e,--volume=30]")
            expect(R.render(ctx, cue(CUE, "環境音", nil, { "x" })))
                :toBe("\\![sound,loop,x]\\![sound,option,x,--volume=30]")
            expect(R.render(ctx, cue(CUE, "環境音"))):toBe("\\![sound,stop,x]")
            expect(R.render(ctx, cue(CUE, "曲"))):toBe("\\![sound,stop,b]")
        end)
    end)

    test("音量を変えると鳴っている曲・環境音へ新しい音量を出し、声は値を持つだけ", function()
        with_render(nil, function(R, CUE)
            STORE.cue_state["曲@"] = { head = { "曲" }, args = { "m" } }
            local ctx = R.new()
            R.render(ctx, cue(CUE, "環境音", nil, { "x", "y" }))
            expect(R.render(ctx, cue(CUE, "音量", nil, { "曲", "40" })))
                :toBe("\\![sound,option,m,--volume=40]")
            expect(R.render(ctx, cue(CUE, "音量", nil, { "効果音", "20" })))
                :toBe("\\![sound,option,x,--volume=20]\\![sound,option,y,--volume=20]")
            expect(R.render(ctx, cue(CUE, "音量", nil, { "曲", "100" })))
                :toBe("\\![sound,option,m,--volume=100]")
            expect(R.render(ctx, cue(CUE, "音量", nil, { "声", "10" }))):toBe("")
            expect(ctx.pending["音量@声"].args):toEqual({ "声", "10" })
            expect(ctx.pending["音量@曲"].args):toEqual({ "曲", "100" })
        end)
    end)

    test("鳴っている音が無ければ音量は何も出さず、仮の値だけ変える", function()
        with_render(nil, function(R, CUE)
            local ctx = R.new()
            R.render(ctx, cue(CUE, "曲", nil, { "a" }))
            R.render(ctx, cue(CUE, "曲"))
            expect(R.render(ctx, cue(CUE, "音量", nil, { "曲", "40" }))):toBe("")
            expect(R.render(ctx, cue(CUE, "音量", nil, { "効果音", "40" }))):toBe("")
            expect(ctx.emitted):toBe(true)
            expect(ctx.pending["音量@曲"].args):toEqual({ "曲", "40" })
        end)
    end)

    test("同じ 1 本で先に変えた音量を、保存した音量より先に見る", function()
        with_render(nil, function(R, CUE)
            SAVE.pasta_volume_music = 50
            local ctx = R.new()
            R.render(ctx, cue(CUE, "音量", nil, { "曲", "70" }))
            expect(R.render(ctx, cue(CUE, "曲", nil, { "a" })))
                :toBe("\\![sound,loop,a]\\![sound,option,a,--volume=70]")
            R.render(ctx, cue(CUE, "音量", nil, { "曲", "100" }))
            expect(R.render(ctx, cue(CUE, "曲", nil, { "b" }))):toBe("\\![sound,stop,a]\\![sound,loop,b]")
            expect(SAVE.pasta_volume_music):toBe(50)
        end)
    end)
end)

describe("CUE_RENDER - アクターに付く値", function()
    local SPOTS = { ["さくら"] = 0, ["うにゅう"] = 1 }
    local MOVE_TAIL = ",--base=screen,--base-offset=left.top,--move-offset=left.top]"

    test("位置は画面の座標のまま move、大きさは scaling、透明度は alpha で出す", function()
        with_render(nil, function(R, CUE)
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "位置", "さくら", { "1200", "-8" }), SPOTS, 0))
                :toBe("\\![move,--X=1200,--Y=-8" .. MOVE_TAIL)
            expect(R.render(ctx, cue(CUE, "大きさ", "さくら", { "150" }), SPOTS, 0)):toBe("\\![set,scaling,150]")
            expect(R.render(ctx, cue(CUE, "透明度", "さくら", { "50" }), SPOTS, 0)):toBe("\\![set,alpha,50]")
            expect(ctx.pending["位置@さくら"])
                :toEqual({ head = { "位置" }, target = "さくら", args = { "1200", "-8" }, actor = true })
        end)
    end)

    test("引数なしは大きさと透明度を 100 に戻し、位置はタグを出さずに「無い」にする", function()
        with_render(nil, function(R, CUE)
            local ctx = R.new()
            R.render(ctx, cue(CUE, "位置", "さくら", { "1", "2" }), SPOTS, 0)
            expect(R.render(ctx, cue(CUE, "位置", "さくら"), SPOTS, 0)):toBe("")
            expect(ctx.pending["位置@さくら"].args):toEqual({})
            STORE.cue_state["大きさ@さくら"] = { head = { "大きさ" }, target = "さくら", args = { "50" } }
            expect(R.render(ctx, cue(CUE, "大きさ", "さくら"), SPOTS, 0)):toBe("\\![set,scaling,100]")
            expect(R.render(ctx, cue(CUE, "透明度", "さくら"), SPOTS, 0)):toBe("\\![set,alpha,100]")
        end)
    end)

    test("今の吹き出しと違うスコープへは \\p で移って戻り、1 本の頭では戻さない", function()
        with_render(nil, function(R, CUE)
            local ctx = R.new()
            expect(R.render(ctx, cue(CUE, "透明度", "うにゅう", { "50" }), SPOTS, 0))
                :toBe("\\p[1]\\![set,alpha,50]\\p[0]")
            expect(R.render(ctx, cue(CUE, "大きさ", "うにゅう", { "80" }), SPOTS, nil))
                :toBe("\\p[1]\\![set,scaling,80]")
            expect(R.render(ctx, cue(CUE, "位置", "さくら", { "0", "0" }), SPOTS, 1))
                :toBe("\\p[0]\\![move,--X=0,--Y=0" .. MOVE_TAIL .. "\\p[1]")
        end)
    end)

    test("割り当てに無いアクターは失敗の表記を出し、タグを出さず、仮の値も変えない", function()
        with_render(nil, function(R, CUE)
            local FAILURE = require("pasta.failure")
            local expected = FAILURE.format(FAILURE.LABEL.CUE_NO_SPOT, "ちび")
            local ctx = R.new()
            for _, name in ipairs({ "位置", "大きさ", "透明度", "重ね順" }) do
                local args = name == "位置" and { "1", "2" } or { "50" }
                expect(R.render(ctx, cue(CUE, name, "ちび", args), SPOTS, 0)):toBe(expected)
            end
            expect(ctx.pending):toEqual({})
        end)
    end)

    test("全部書きで割り当てに無いアクターは黙って飛ばし、仮の値も変えない", function()
        with_render(nil, function(R, CUE)
            local ctx = R.new()
            for _, name in ipairs({ "位置", "大きさ", "透明度", "重ね順" }) do
                local args = name == "位置" and { "1", "2" } or { "50" }
                expect(R.render(ctx, cue(CUE, name, "ちび", args, true), SPOTS, 0)):toBe("")
            end
            expect(ctx.pending):toEqual({})
            expect(ctx.emitted):toBe(false)
        end)
    end)

    test("push_actor_state で割り当てに無いアクターだけなら何も出さない", function()
        with_render(nil, function(R, CUE)
            STORE.cue_state["大きさ@ちび"] = { head = { "大きさ" }, target = "ちび", args = { "50" } }
            local act = { token = {} }
            CUE.push_actor_state(act, { "ちび" })
            expect(#act.token > 0):toBe(true)
            local ctx = R.new()
            for _, token in ipairs(act.token) do
                expect(R.render(ctx, token, SPOTS, 0)):toBe("")
            end
            expect(ctx.pending):toEqual({})
        end)
    end)

    test("重ね順は覚えた数の大きい順、同じならスコープの小さい順に並べ、\\p を要らない", function()
        with_render(nil, function(R, CUE)
            local spots = { ["さくら"] = 0, ["うにゅう"] = 1, ["ちび"] = 2, ["まろ"] = 3 }
            STORE.cue_state["重ね順@ちび"] = { head = { "重ね順" }, target = "ちび", args = { "-5" } }
            STORE.cue_state["重ね順@さくら"] = { head = { "重ね順" }, target = "さくら", args = { "3" } }
            local ctx = R.new()
            ctx.pending["重ね順@うにゅう"] = { head = { "重ね順" }, target = "うにゅう", args = { "3" } }
            expect(R.render(ctx, cue(CUE, "重ね順", "まろ", { "10" }), spots, 1))
                :toBe("\\![reset,zorder]\\![set,zorder,3,0,1,2]")
            expect(ctx.pending["重ね順@まろ"].args):toEqual({ "10" })
            expect(R.render(ctx, cue(CUE, "重ね順", "まろ"), spots, 1))
                :toBe("\\![reset,zorder]\\![set,zorder,0,1,3,2]")
            expect(ctx.pending["重ね順@まろ"].args):toEqual({})
        end)
    end)
end)
