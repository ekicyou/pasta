-- pasta.pillar 柱の引き方・値の読み方・名前の絞り込み・登録の口のテスト
--
-- STORE.scenes はスイート間で共有されるため、衝突しない接頭辞 "pil91_" を使う。
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

-- 先行スイートの個別リロードで STORE の参照が分かれないよう、一括で読み直す（既存スイートと同じ規約）
package.loaded["pasta.store"] = nil
package.loaded["pasta.word"] = nil
package.loaded["pasta.scene"] = nil
package.loaded["pasta.act"] = nil
package.loaded["pasta"] = nil

local STORE = require("pasta.store")
local SCENE = require("pasta.scene")
local PILLAR = require("pasta.pillar")

local function case(name, fn)
    test(name, function()
        PILLAR._reset()
        local ok, err = pcall(fn)
        PILLAR._reset()
        if not ok then error(err, 0) end
    end)
end

-- 生成コードと同じ形で、関数と属性をシーンの登録へ置く
local function scene(global, by_local)
    for local_key, items in pairs(by_local) do
        SCENE.register(global, local_key, function() end)
        SCENE.set_attrs(SCENE.create_global_table(global), local_key, items)
    end
end

local function decl(key, value, quoted)
    return { key = key, value = value, quoted = quoted }
end

local function with_log(fn)
    local saved = package.loaded["@pasta_log"]
    local logs = { error = {}, warn = {} }
    local noop = function() end
    package.loaded["@pasta_log"] = {
        trace = noop, debug = noop, info = noop,
        warn = function(msg) logs.warn[#logs.warn + 1] = msg end,
        error = function(msg) logs.error[#logs.error + 1] = msg end,
    }
    local ok, err = pcall(fn, logs)
    package.loaded["@pasta_log"] = saved
    if not ok then error(err, 0) end
end

-- 別名表を差し替えて、pasta.cue と pasta.pillar を読み直す
local function with_alias(alias, fn)
    local saved_cfg = package.loaded["pasta.config"]
    local saved_cue, saved_pillar = package.loaded["pasta.cue"], package.loaded["pasta.pillar"]
    package.loaded["pasta.config"] = {
        get = function(section, key, default)
            if section == "cue" and key == "alias" then return alias end
            return default
        end,
    }
    package.loaded["pasta.cue"] = nil
    package.loaded["pasta.pillar"] = nil
    local ok, err = pcall(fn, require("pasta.pillar"))
    package.loaded["pasta.config"] = saved_cfg
    package.loaded["pasta.cue"], package.loaded["pasta.pillar"] = saved_cue, saved_pillar
    if not ok then error(err, 0) end
end

local function names_of(items)
    local out = {}
    for i, item in ipairs(items) do out[i] = item.name end
    return out
end

local function args_of(items, name)
    for _, item in ipairs(items) do
        if item.name == name then return item.args end
    end
    return nil
end

describe("pasta.pillar - 階層の重ね", function()
    case("グローバルはファイル属性を含む __start__ の宣言から引く", function()
        scene("pil91_教室_1", {
            __start__ = { decl("曲", "朝.ogg"), decl("環境音", "空調") },
        })
        expect(PILLAR.collect("pil91_教室_1", nil)):toEqual({
            { name = "曲", args = { "朝.ogg" }, registered = false },
            { name = "環境音", args = { "空調" }, registered = false },
        })
        expect(PILLAR.collect("pil91_教室_1", "__start__")):toEqual(PILLAR.collect("pil91_教室_1", nil))
    end)

    case("ローカルはグローバルに重ね、同じ名前は値をローカル・位置を先にする", function()
        scene("pil91_重ね_1", {
            __start__ = { decl("曲", "朝.ogg"), decl("環境音", "空調") },
            ["夕方_1"] = { decl("舞台", "教室"), decl("曲", "夕.ogg") },
        })
        local items = PILLAR.collect("pil91_重ね_1", "夕方_1")
        expect(names_of(items)):toEqual({ "曲", "環境音", "舞台" })
        expect(args_of(items, "曲")):toEqual({ "夕.ogg" })
    end)

    case("同じ名前のローカルが 2 つ在れば、引いた方のローカル自身の属性を使う", function()
        scene("pil91_同名_1", {
            __start__ = {},
            ["夕方_1"] = { decl("曲", "a.ogg") },
            ["夕方_2"] = { decl("曲", "b.ogg") },
        })
        expect(args_of(PILLAR.collect("pil91_同名_1", "夕方_2"), "曲")):toEqual({ "b.ogg" })
        expect(args_of(PILLAR.collect("pil91_同名_1", "夕方_1"), "曲")):toEqual({ "a.ogg" })
    end)

    case("名前なしの ＊ で始まるグローバルは自分の属性だけで、前のグローバルを受け継がない", function()
        -- 生成コードは、名前なしの ＊ を同じ名前の次の登録名にし、その位置のファイル属性だけを入れる
        scene("pil91_会話_1", { __start__ = { decl("曲", "a.ogg"), decl("環境音", "雨") } })
        scene("pil91_会話_2", { __start__ = { decl("曲", "b.ogg") } })
        expect(PILLAR.collect("pil91_会話_2", nil)):toEqual({
            { name = "曲", args = { "b.ogg" }, registered = false },
        })
    end)

    case("着いた時点の倉から読む（読み直した後は新しい属性）", function()
        scene("pil91_読み直し_1", { __start__ = { decl("曲", "a.ogg") } })
        expect(args_of(PILLAR.collect("pil91_読み直し_1", nil), "曲")):toEqual({ "a.ogg" })
        SCENE.set_attrs(SCENE.get_global_table("pil91_読み直し_1"), "__start__", { decl("曲", "b.ogg") })
        expect(args_of(PILLAR.collect("pil91_読み直し_1", nil), "曲")):toEqual({ "b.ogg" })
    end)

    case("属性の無いシーンは空、登録に無いシーンは nil", function()
        SCENE.register("pil91_空_1", "__start__", function() end)
        expect(PILLAR.collect("pil91_空_1", nil)):toEqual({})
        expect(PILLAR.collect("pil91_無い_1", nil)):toBeNil()
        expect(PILLAR.collect("pil91_空_1", "無い_1")):toBeNil()
    end)
end)

describe("pasta.pillar - 値の読み方", function()
    local function read(value, quoted)
        STORE.scene_attrs["pil91_値_1"] = nil
        scene("pil91_値_1", { __start__ = { decl("環境音", value, quoted) } })
        return PILLAR.collect("pil91_値_1", nil)[1].args
    end

    case("数は 1 つの数の引数", function()
        local args = read(500)
        expect(args):toEqual({ 500 })
        expect(type(args[1])):toBe("number")
    end)

    case("「」で囲んだ値は分けず「なし」とも読まない、空の「」は引数なし", function()
        expect(read("なし", true)):toEqual({ "なし" })
        expect(read("空調、遠い街", true)):toEqual({ "空調、遠い街" })
        expect(read("", true)):toEqual({})
    end)

    case("囲まない「なし」は引数なし", function()
        expect(read("なし")):toEqual({})
    end)

    case("囲まない値は 、 ， , で分け、空の要素を捨てる", function()
        expect(read("空調、遠い街")):toEqual({ "空調", "遠い街" })
        expect(read("a，b,c")):toEqual({ "a", "b", "c" })
        expect(read("、空調、、遠い街、")):toEqual({ "空調", "遠い街" })
        expect(read("空調")):toEqual({ "空調" })
    end)

    case("並びの数の字と数字で始まる並びは文字列のまま", function()
        expect(read("曲、50")):toEqual({ "曲", "50" })
        expect(read("1、2")):toEqual({ "1", "2" })
        expect(read("500、待つ")):toEqual({ "500", "待つ" })
        expect(read("1話")):toEqual({ "1話" })
    end)

    case("囲まない並びの中の「」は字のまま", function()
        expect(read("空調、「遠い、街」")):toEqual({ "空調", "「遠い", "街」" })
    end)

    case("SCENE.attrs は quoted を写さず、値は 1 つの文字列のまま", function()
        scene("pil91_写し_1", { __start__ = {
            decl("背景", "教室、夕方"), decl("曲", "なし", true),
        } })
        expect(SCENE.attrs("pil91_写し_1", nil)):toEqual({
            { key = "背景", value = "教室、夕方" },
            { key = "曲", value = "なし" },
        })
    end)
end)

describe("pasta.pillar - 打つ名前の絞り込み", function()
    case("意味を知る名前は打ち、ほかの名前・選び方の予約・条件・フラグは打たない", function()
        scene("pil91_絞り_1", { __start__ = {
            decl("見出し", "第一話"),
            decl("曲", "a.ogg"),
            decl("優先", 3), decl("priority", 1), decl("重み", 2),
            decl("weight", 2), decl("順番", 1), decl("index", 1),
            { key = "＄＊経験値", op = ">=", value = 500 },
            { key = "＄＊初回" },
            { key = "曲", op = "=", value = "x" },
            decl("天気", "晴れ"),
            decl("待つ", 500),
        } })
        expect(PILLAR.collect("pil91_絞り_1", nil)):toEqual({
            { name = "曲", args = { "a.ogg" }, registered = false },
            { name = "待つ", args = { 500 }, registered = false },
        })
    end)

    case("登録された柱は打つ名前になり、registered が真", function()
        scene("pil91_登録_1", { __start__ = { decl("再生モード", "自動"), decl("見出し", "x") } })
        expect(PILLAR.collect("pil91_登録_1", nil)):toEqual({})
        expect(PILLAR.register("再生モード", function() end)):toBe(true)
        expect(PILLAR.collect("pil91_登録_1", nil)):toEqual({
            { name = "再生モード", args = { "自動" }, registered = true },
        })
    end)

    case("別名表の名前は打つ名前になる", function()
        with_alias({ ["揺れ"] = { "quake" } }, function(P)
            scene("pil91_別名_1", { __start__ = { decl("揺れ", "1、2"), decl("見出し", "x") } })
            expect(P.collect("pil91_別名_1", nil)):toEqual({
                { name = "揺れ", args = { "1", "2" }, registered = false },
            })
        end)
    end)

    case("選び方の予約の表は 6 つ", function()
        expect(PILLAR.SELECT_KEYS):toEqual({
            ["優先"] = true, priority = true, ["重み"] = true, weight = true, ["順番"] = true, index = true,
        })
    end)
end)

describe("pasta.pillar - 登録の口", function()
    case("予約の名前は拒んで誤りを出す", function()
        with_alias({ ["揺れ"] = { "quake" } }, function(P)
            with_log(function(logs)
                local f = function() end
                for _, name in ipairs({ "＄＊モード", "優先", "index", "曲", "位置", "揺れ" }) do
                    expect(P.register(name, f)):toBe(false)
                end
                expect(#logs.error):toBe(6)
                expect(#logs.warn):toBe(0)
                scene("pil91_拒否_1", { __start__ = { decl("優先", 1), decl("見出し", "x") } })
                expect(P.collect("pil91_拒否_1", nil)):toEqual({})
            end)
        end)
    end)

    case("同じ名前の 2 度目は置き換えて警告を 1 行出す", function()
        with_log(function(logs)
            expect(PILLAR.register("再生モード", function() return 1 end)):toBe(true)
            expect(#logs.warn):toBe(0)
            expect(PILLAR.register("再生モード", function() return 2 end)):toBe(true)
            expect(#logs.warn):toBe(1)
            expect(#logs.error):toBe(0)
        end)
    end)

    case("_reset で登録を空に戻す", function()
        scene("pil91_戻す_1", { __start__ = { decl("再生モード", "自動") } })
        PILLAR.register("再生モード", function() end)
        expect(#PILLAR.collect("pil91_戻す_1", nil)):toBe(1)
        PILLAR._reset()
        expect(PILLAR.collect("pil91_戻す_1", nil)):toEqual({})
    end)
end)

describe("pasta.pillar - ロード", function()
    local function load(global, local_key, remembered)
        STORE.cue_state = remembered or {}
        local act = { token = {} }
        local ok, result = pcall(PILLAR.apply, act, global, local_key)
        STORE.cue_state = {}
        if not ok then error(result, 0) end
        return result, act.token
    end

    local function pushed(tokens)
        local out = {}
        for i, t in ipairs(tokens) do out[i] = { t.def.name, t.args } end
        return out
    end

    case("階層の残る命令だけを並びの順に打ち、瞬間の命令は打たない", function()
        scene("pil91_ロード_1", {
            __start__ = { decl("曲", "朝.ogg"), decl("効果音", "ドア"), decl("待つ", 500) },
            ["夕方_1"] = { decl("舞台", "開く"), decl("時間で次へ", 100), decl("転換", "フェード") },
        })
        local ok, tokens = load("pil91_ロード_1", "夕方_1")
        expect(ok):toBe(true)
        expect(pushed(tokens)):toEqual({ { "曲", { "朝.ogg" } }, { "舞台", { "開く" } } })
    end)

    case("別名表の瞬間の命令は打たず、残る命令は打つ", function()
        with_alias({ ["揺れ"] = { "quake" }, ["照明"] = { tag = { "light" }, remain = true } }, function(P)
            scene("pil91_ロード別名_1", { __start__ = { decl("揺れ", "1"), decl("照明", "暗い") } })
            local act = { token = {} }
            STORE.cue_state = {}
            expect(P.apply(act, "pil91_ロード別名_1", nil)):toBe(true)
            expect(pushed(act.token)):toEqual({ { "照明", { "暗い" } } })
        end)
    end)

    case("階層に無い残る命令は、覚えた値が在る時だけ名前の順に引数なしで打って止める", function()
        scene("pil91_ロード止め_1", { __start__ = { decl("曲", "朝.ogg") } })
        local _, tokens = load("pil91_ロード止め_1", nil, {
            ["曲@"] = { head = { "曲" }, args = { "前.ogg" } },
            ["舞台@"] = { head = { "舞台" }, args = { "開く" } },
            ["環境音@"] = { head = { "環境音" }, args = { "雨" } },
            ["音量@曲"] = { head = { "音量" }, args = { "曲", "50" } },
            ["位置@さくら"] = { head = { "位置" }, target = "さくら", args = { "1", "2" } },
        })
        local names = require("pasta.cue").names().known
        local expected = { { "曲", { "朝.ogg" } } }
        for _, name in ipairs(names) do
            if name == "環境音" or name == "舞台" then expected[#expected + 1] = { name, {} } end
        end
        expect(pushed(tokens)):toEqual(expected)
    end)

    case("覚えた値が「無い」なら止めない", function()
        scene("pil91_ロード無い_1", { __start__ = {} })
        local _, tokens = load("pil91_ロード無い_1", nil, {
            ["曲@"] = { head = { "曲" }, args = {} },
        })
        expect(tokens):toEqual({})
    end)

    case("別名表の残る命令も覚えた値が在れば止める", function()
        with_alias({ ["照明"] = { tag = { "light" }, remain = true }, ["揺れ"] = { "quake" } }, function(P)
            scene("pil91_ロード別名止め_1", { __start__ = {} })
            local act = { token = {} }
            STORE.cue_state = { ["light@"] = { head = { "light" }, args = { "暗い" } } }
            local ok, err = pcall(P.apply, act, "pil91_ロード別名止め_1", nil)
            STORE.cue_state = {}
            if not ok then error(err, 0) end
            expect(pushed(act.token)):toEqual({ { "照明", {} } })
        end)
    end)

    case("登録された柱はロードの印付きで受け手を呼び、階層に無ければ「書いていない」を渡す", function()
        scene("pil91_ロード登録_1", { __start__ = {}, ["夜_1"] = { decl("再生モード", "自動") } })
        local calls = {}
        local function receiver(tag)
            return function(act, args, ctx)
                calls[#calls + 1] = { tag = tag, act = act, args = args, ctx = ctx }
            end
        end
        PILLAR.register("再生モード", receiver("old"))
        with_log(function()
            PILLAR.register("再生モード", receiver("new"))
        end)
        PILLAR.register("文字送り", receiver("送り"))
        local act = { token = {} }
        expect(PILLAR.apply(act, "pil91_ロード登録_1", "夜_1")):toBe(true)
        expect(#calls):toBe(2)
        expect(calls[1].tag):toBe("new")
        expect(calls[1].act == act):toBe(true)
        expect(calls[1].args):toEqual({ "自動" })
        expect(calls[1].ctx):toEqual({ load = true, global = "pil91_ロード登録_1", local_key = "夜_1" })
        expect(calls[2].tag):toBe("送り")
        expect(calls[2].args):toBeNil()
        expect(calls[2].ctx.load):toBe(true)
    end)

    case("登録の無いシーンは何も打たず偽", function()
        PILLAR.register("再生モード", function() error("called") end)
        local act = { token = {} }
        expect(PILLAR.apply(act, "pil91_ロード無し_1", nil)):toBe(false)
        expect(act.token):toEqual({})
    end)

    case("毎回階層を引き直す（状況を保存しない）", function()
        scene("pil91_ロード再_1", { __start__ = { decl("曲", "a.ogg") } })
        local _, first = load("pil91_ロード再_1", nil)
        SCENE.set_attrs(SCENE.get_global_table("pil91_ロード再_1"), "__start__", { decl("曲", "b.ogg") })
        local _, second = load("pil91_ロード再_1", nil)
        expect(pushed(first)):toEqual({ { "曲", { "a.ogg" } } })
        expect(pushed(second)):toEqual({ { "曲", { "b.ogg" } } })
    end)
end)

local ACT = require("pasta.act")

-- 生成コードと同じ形のシーン関数（init_scene にローカルの登録名と引数を渡す）を登録する
local function gen(global, local_key, items, body)
    local SCN = SCENE.create_global_table(global)
    local local_name = local_key ~= "__start__" and local_key or nil
    local fn = function(act, ...)
        local args = { ... }
        act:init_scene(SCN, global, local_name, local_key, args, nil)
        return body(act, args)
    end
    SCENE.register(global, local_key, fn)
    SCENE.set_attrs(SCN, local_key, items)
    return fn
end

local function new_act(targets, req, actors)
    local act = ACT.new(actors or {})
    act.req = req
    act.find_handler = function(_, _, key) return targets[key] end
    return act
end

local function talk(act, text)
    act.token[#act.token + 1] = { type = "talk", text = text }
end

describe("pasta.pillar - 着いた時", function()
    local function notices()
        local got = {}
        PILLAR.on_arrive(function(n) got[#got + 1] = n end)
        return got
    end

    local function globals_of(list)
        local out = {}
        for i, a in ipairs(list or {}) do out[i] = a.global end
        return out
    end

    case("イベントで始まったシーンは着き、「仮」が最初の行より前の状態で届く", function()
        local got = {}
        PILLAR.on_arrive(function(n)
            got[#got + 1] = { n = n, tokens = #n.act.token, x = n.act.var.x }
        end)
        local fn = gen("pil91_着_1", "朝_1", { decl("曲", "朝.ogg") }, function(act)
            act.var.x = 1
            talk(act, "おはよう")
        end)
        local act = new_act({})
        fn(act, "引数")
        expect(#got):toBe(1)
        local n = got[1].n
        expect(got[1].tokens):toBe(0)
        expect(got[1].x):toBeNil()
        expect(n.phase):toBe("仮")
        expect(n.global):toBe("pil91_着_1")
        expect(n.local_key):toBe("朝_1")
        expect(n.scene_name):toBe("pil91_着_1")
        expect(n.local_scene_name):toBe("朝_1")
        expect(n.args):toEqual({ "引数" })
        expect(n.act == act):toBe(true)
        expect(#act._pillar):toBe(1)
        local a = act._pillar[1]
        expect(a.id):toBe(n.id)
        expect(a.buf == act.token):toBe(true)
        expect(a.at):toBe(1)
        expect(names_of(a.pillars)):toEqual({ "曲" })
        expect(PILLAR._is_open(act)):toBe(true)
    end)

    case("着地は通し番号と着いた時に動いていたコルーチンを持つ", function()
        local fn = gen("pil91_着co_1", "__start__", { decl("曲", "a.ogg") }, function() end)
        local act = new_act({})
        local co = coroutine.create(function() fn(act) end)
        coroutine.resume(co)
        fn(act)
        expect(act._pillar[1].co == co):toBe(true)
        expect(act._pillar[2].co == co):toBe(false)
        expect(act._pillar[2].id):toBe(act._pillar[1].id + 1)
    end)

    case("最後の行の ＞ の先は着き、着いた位置はそれまでのトークンの後", function()
        local got = notices()
        local targets = {}
        local a = gen("pil91_着末A_1", "__start__", { decl("曲", "a.ogg") }, function(act)
            talk(act, "前")
            return act:call(nil, "B", {})
        end)
        targets.B = gen("pil91_着末B_1", "__start__", { decl("曲", "b.ogg") }, function() end)
        local act = new_act(targets)
        a(act)
        expect(globals_of(act._pillar)):toEqual({ "pil91_着末A_1", "pil91_着末B_1" })
        expect(act._pillar[2].at):toBe(2)
        expect(#got):toBe(2)
        expect(got[2].phase):toBe("仮")
        expect(got[2].id):toBe(act._pillar[2].id)
    end)

    case("途中の行の ＞ の先とその先の最後の行の ＞ は着かず、戻っても着き直さない", function()
        local got = notices()
        local targets = {}
        local a = gen("pil91_着中A_1", "__start__", { decl("曲", "a.ogg") }, function(act)
            act:call_restore(nil, "B", {})
            talk(act, "戻った")
        end)
        targets.B = gen("pil91_着中B_1", "__start__", { decl("曲", "b.ogg") }, function(act)
            return act:call(nil, "C", {})
        end)
        targets.C = gen("pil91_着中C_1", "__start__", { decl("曲", "c.ogg") }, function() end)
        local act = new_act(targets)
        a(act)
        expect(globals_of(act._pillar)):toEqual({ "pil91_着中A_1" })
        expect(#got):toBe(1)
        expect(act._call_depth):toBe(0)
    end)

    case("＠関数・＠＊関数・＠単語の先のシーンは着かない", function()
        local got = notices()
        local targets = {}
        targets.F = gen("pil91_着関F_1", "__start__", { decl("曲", "f.ogg") }, function() end)
        local G = require("pasta.global")
        G["pil91_着関G"] = targets.F
        local ok, err = pcall(function()
            local act = new_act(targets)
            act:expr_fn("F")
            act:word("F")
            act:global_fn("pil91_着関G")
            expect(act._pillar):toBeNil()
            expect(#got):toBe(0)
        end)
        G["pil91_着関G"] = nil
        if not ok then error(err, 0) end
    end)

    case("＞ の飛び先が関数（init_scene を呼ばない・手書きの init_scene）なら着かない", function()
        local got = notices()
        local hand = SCENE.create_global_table("pil91_着手_1")
        SCENE.set_attrs(hand, "__start__", { decl("曲", "h.ogg") })
        local targets = {
            plain = function() end,
            hand = function(act) act:init_scene(hand) end,
        }
        local act = new_act(targets)
        act:call(nil, "plain", {})
        act:call(nil, "hand", {})
        expect(act._pillar):toBeNil()
        expect(#got):toBe(0)
    end)

    case("中断したシーンの再開では着き直さない", function()
        local got = notices()
        local fn = gen("pil91_着再_1", "__start__", { decl("曲", "a.ogg") }, function(act)
            talk(act, "1")
            coroutine.yield()
            talk(act, "2")
        end)
        local act = new_act({})
        local co = coroutine.create(function() fn(act) end)
        coroutine.resume(co)
        coroutine.resume(co)
        expect(coroutine.status(co)):toBe("dead")
        expect(#act._pillar):toBe(1)
        expect(#got):toBe(1)
    end)

    case("NOTIFY では着地も「仮」も無い", function()
        local got = notices()
        local fn = gen("pil91_着通_1", "__start__", { decl("曲", "a.ogg") }, function() end)
        local act = new_act({}, { method = "notify" })
        fn(act)
        expect(act._pillar):toBeNil()
        expect(PILLAR._is_open(act)):toBe(false)
        expect(#got):toBe(0)
    end)

    case("柱が 0 個で受け手も 0 なら控えず、受け手が在れば柱が 0 個でも控える", function()
        local fn = gen("pil91_着零_1", "__start__", { decl("天気", "晴れ") }, function() end)
        local act = new_act({})
        fn(act)
        expect(act._pillar):toBeNil()
        expect(PILLAR._is_open(act)):toBe(false)
        local got = notices()
        fn(act)
        expect(#act._pillar):toBe(1)
        expect(act._pillar[1].pillars):toEqual({})
        expect(#got):toBe(1)
    end)

    case("受け手は登録した順に呼ばれ、テスト用の口で受け手と見回りの集まりが空になる", function()
        local order = {}
        PILLAR.on_arrive(function() order[#order + 1] = "1" end)
        PILLAR.on_arrive(function() order[#order + 1] = "2" end)
        local fn = gen("pil91_着順_1", "__start__", {}, function() end)
        local act = new_act({})
        fn(act)
        expect(order):toEqual({ "1", "2" })
        PILLAR._reset()
        expect(PILLAR._is_open(act)):toBe(false)
        fn(new_act({}))
        expect(order):toEqual({ "1", "2" })
    end)
end)

describe("pasta.pillar - アクション行の見分け", function()
    local FAILURE = require("pasta.failure")

    local function cue_token(act)
        act.token[#act.token + 1] = { type = "cue", def = {}, args = {} }
    end

    case("表情だけのアクター行は、台詞のトークンが無くても行の頭がアクション行", function()
        local act = ACT.new({})
        cue_token(act)
        act:line()
        act:surface(5)
        expect(PILLAR.last_action_at(act)):toBe(2)
    end)

    case("選択肢の行はアクション行", function()
        local act = ACT.new({})
        cue_token(act)
        act:choice("先", "表示")
        act:wait(100)
        expect(PILLAR.last_action_at(act)):toBe(2)
    end)

    case("ト書きだけ・失敗の表記だけ・外見と待ちだけの 1 本はアクション行が無い", function()
        local act = ACT.new({})
        cue_token(act)
        FAILURE.report(act, { label = FAILURE.LABEL.UNDEFINED_VAR, subject = "x", warning = "w" })
        act:raw_script("tag")
        act:surface(1)
        act:wait(10)
        act:newline()
        expect(PILLAR.last_action_at(act)):toBeNil()
    end)

    case("字の無い台詞・さくらスクリプト・アクター付きの生のスクリプトは種類で数える", function()
        for _, tok in ipairs({
            { type = "talk", text = "" },
            { type = "sakura_script", text = "" },
            { type = "raw_script", text = "", actor = {} },
        }) do
            local act = ACT.new({})
            cue_token(act)
            act.token[#act.token + 1] = tok
            cue_token(act)
            expect(PILLAR.is_action_line(tok)):toBe(true)
            expect(PILLAR.last_action_at(act)):toBe(2)
        end
        expect(PILLAR.is_action_line({ type = "raw_script", text = "x" })):toBe(false)
        expect(PILLAR.is_action_line({ type = "cue" })):toBe(false)
    end)

    case("控えた行の頭と種類で見た位置の大きい方を取り、差し替えた前のトークン列の控えは見ない", function()
        local act = ACT.new({})
        act:line()
        act.token[#act.token + 1] = { type = "talk", text = "a" }
        cue_token(act)
        act.token[#act.token + 1] = { type = "talk", text = "b" }
        expect(PILLAR.last_action_at(act)):toBe(3)
        cue_token(act)
        act:line()
        expect(PILLAR.last_action_at(act)):toBe(5)
        act.token = {}
        cue_token(act)
        expect(PILLAR.last_action_at(act)):toBeNil()
    end)
end)

describe("pasta.pillar - 差し込み", function()
    local BUILDER = require("pasta.shiori.sakura_builder")
    local APPEARANCE = require("pasta.shiori.appearance")
    local CUE_RENDER = require("pasta.shiori.cue_render")

    local function sub(case_name, fn)
        case(case_name, function()
            STORE.cue_state = {}
            local ok, err = pcall(fn)
            STORE.cue_state = {}
            if not ok then error(err, 0) end
        end)
    end

    -- 組み立ての頭で差し込んだ後のトークン列（build は同じ表に差し込んでから取り出す）
    local function built(act)
        local tokens = act.token
        act:build()
        return tokens
    end

    local function shape(tokens)
        local out = {}
        for i, t in ipairs(tokens) do
            if t.type == "cue" then
                out[i] = "！" .. t.def.name .. "（" .. table.concat(t.args, "、") .. "）"
            elseif t.type == "talk" then
                out[i] = t.text
            else
                out[i] = t.type
            end
        end
        return out
    end

    sub("ト書きだけの 1 本では出さず、次のアクション行の 1 本の頭に入れる", function()
        local fn = gen("pil91_差持_1", "__start__", { decl("曲", "a.ogg") }, function(act)
            act:cue("合図")
        end)
        local act = new_act({})
        fn(act)
        expect(shape(built(act))):toEqual({ "！合図（）" })
        expect(#act._pillar):toBe(1)
        expect(PILLAR.mark()):toBe(0)
        act:cue("合図")
        talk(act, "台詞")
        expect(shape(built(act))):toEqual({ "！曲（a.ogg）", "！合図（）", "台詞" })
        expect(act._pillar):toBeNil()
        expect(PILLAR._is_open(act)):toBe(false)
        expect(PILLAR.mark()):toBe(1)
    end)

    sub("台詞なしで終わる流れでは出さず、柱だけで出力を作らない", function()
        local fn = gen("pil91_差無_1", "__start__", { decl("曲", "a.ogg") }, function() end)
        local act = new_act({})
        fn(act)
        expect(act:build()):toBeNil()
        expect(#act._pillar):toBe(1)
        expect(PILLAR.mark()):toBe(0)
    end)

    sub("着いた位置（前のシーンの台詞の後・着いたシーンのト書きの前）に入れる", function()
        local targets = {}
        local a = gen("pil91_差位A_1", "__start__", {}, function(act)
            talk(act, "前")
            return act:call(nil, "B", {})
        end)
        targets.B = gen("pil91_差位B_1", "__start__", { decl("曲", "b.ogg") }, function(act)
            act:cue("合図")
            talk(act, "後")
        end)
        local act = new_act(targets)
        a(act)
        expect(shape(built(act))):toEqual({ "前", "！曲（b.ogg）", "！合図（）", "後" })
    end)

    sub("台詞の無い中継のシーンは、同じ名前は後の値だけ・違う名前はそれぞれの位置", function()
        local targets = {}
        local a = gen("pil91_差中A_1", "__start__", { decl("曲", "a.ogg"), decl("環境音", "雨") }, function(act)
            act:cue("合図")
            return act:call(nil, "B", {})
        end)
        targets.B = gen("pil91_差中B_1", "__start__", { decl("曲", "b.ogg") }, function(act)
            talk(act, "台詞")
        end)
        local act = new_act(targets)
        a(act)
        expect(shape(built(act))):toEqual({ "！環境音（雨）", "！合図（）", "！曲（b.ogg）", "台詞" })
        expect(PILLAR.mark()):toBe(2)
    end)

    sub("前の 1 本から持ち越した着地も、同じ組の頭として重ねる", function()
        local targets = {}
        local a = gen("pil91_差組A_1", "__start__", { decl("曲", "a.ogg") }, function() end)
        targets.B = gen("pil91_差組B_1", "__start__", { decl("曲", "b.ogg") }, function(act)
            talk(act, "台詞")
        end)
        local act = new_act(targets)
        a(act)
        expect(shape(built(act))):toEqual({})
        act:call(nil, "B", {})
        expect(shape(built(act))):toEqual({ "！曲（b.ogg）", "台詞" })
    end)

    sub("アクション行を挟んだ着地はそれぞれの位置に入れ、最後のアクション行より後の着地は持ち越す", function()
        local targets = {}
        local a = gen("pil91_差挟A_1", "__start__", { decl("曲", "a.ogg") }, function(act)
            talk(act, "1")
            return act:call(nil, "B", {})
        end)
        targets.B = gen("pil91_差挟B_1", "__start__", { decl("曲", "b.ogg") }, function(act)
            talk(act, "2")
            return act:call(nil, "C", {})
        end)
        targets.C = gen("pil91_差挟C_1", "__start__", { decl("曲", "c.ogg") }, function() end)
        local act = new_act(targets)
        a(act)
        expect(shape(built(act))):toEqual({ "！曲（a.ogg）", "1", "！曲（b.ogg）", "2" })
        expect(#act._pillar):toBe(1)
        expect(act._pillar[1].global):toBe("pil91_差挟C_1")
        talk(act, "3")
        expect(shape(built(act))):toEqual({ "！曲（c.ogg）", "3" })
    end)

    sub("チェイントークの 2 本目には出さない", function()
        local fn = gen("pil91_差鎖_1", "__start__", { decl("曲", "a.ogg") }, function(act)
            talk(act, "1")
            act:yield()
            talk(act, "2")
        end)
        local act = new_act({})
        local co = coroutine.create(function() fn(act) end)
        coroutine.resume(co)
        coroutine.resume(co)
        expect(shape(built(act))):toEqual({ "2" })
        expect(act._pillar):toBeNil()
    end)

    sub("表情だけのアクター行の 1 本でも、行の頭の前に入れる", function()
        local fn = gen("pil91_差表_1", "__start__", { decl("曲", "a.ogg") }, function(act)
            act:cue("合図")
            act:line()
            act:surface(5)
        end)
        local act = new_act({})
        fn(act)
        expect(shape(built(act))):toEqual({ "！曲（a.ogg）", "！合図（）", "surface" })
    end)

    sub("流れの途中の表情だけのアクター行も、組の切れ目になる", function()
        local targets = {}
        local a = gen("pil91_差途A_1", "__start__", { decl("曲", "a.ogg") }, function(act)
            act:line()
            act:surface(5)
            return act:call(nil, "B", {})
        end)
        targets.B = gen("pil91_差途B_1", "__start__", { decl("曲", "b.ogg") }, function(act)
            act:line()
            talk(act, "台詞")
        end)
        local act = new_act(targets)
        a(act)
        expect(shape(built(act))):toEqual({ "！曲（a.ogg）", "surface", "！曲（b.ogg）", "台詞" })
    end)

    sub("瞬間の命令も着くたびに出す", function()
        local fn = gen("pil91_差瞬_1", "__start__", { decl("効果音", "ドア") }, function(act)
            talk(act, "台詞")
        end)
        local act = new_act({})
        fn(act)
        expect(shape(built(act))):toEqual({ "！効果音（ドア）", "台詞" })
        fn(act)
        expect(shape(built(act))):toEqual({ "！効果音（ドア）", "台詞" })
    end)

    sub("ト書きで後から変えられる（柱は戻さない）", function()
        local fn = gen("pil91_差後_1", "__start__", { decl("曲", "a.ogg") }, function(act)
            talk(act, "1")
            act:cue("曲", nil, { "b.ogg" })
            talk(act, "2")
        end)
        local act = new_act({})
        fn(act)
        expect(shape(built(act))):toEqual({ "！曲（a.ogg）", "1", "！曲（b.ogg）", "2" })
    end)

    sub("値の誤り・対象の要る名前は、ト書きと同じ失敗の表記を柱の位置に積む", function()
        local fn = gen("pil91_差誤_1", "__start__", {
            decl("音量", "曲、大"), decl("位置", "1、2"), decl("曲", "a.ogg"),
        }, function(act)
            talk(act, "台詞")
        end)
        local act = new_act({})
        with_log(function()
            fn(act)
            local tokens = built(act)
            expect(shape(tokens)):toEqual({ "raw_script", "raw_script", "！曲（a.ogg）", "台詞" })
            expect(tokens[1].text:find("！音量", 1, true) ~= nil):toBe(true)
            expect(tokens[2].text:find("！位置", 1, true) ~= nil):toBe(true)
        end)
    end)

    sub("登録された柱は並びの順に差し込みの時に呼び、受け手が積んだ物は柱の位置に入る", function()
        local seen = {}
        PILLAR.register("再生モード", function() error("old") end)
        with_log(function()
            PILLAR.register("再生モード", function(act, args, ctx)
                seen[#seen + 1] = { args = args, ctx = ctx, depth = act._call_depth }
                act:cue("合図", nil, args)
                act:call(nil, "X", {})
            end)
        end)
        local targets = {}
        targets.X = gen("pil91_差受X_1", "__start__", { decl("曲", "x.ogg") }, function() end)
        local fn = gen("pil91_差受_1", "朝_1", {
            decl("曲", "a.ogg"), decl("再生モード", "自動"), decl("環境音", "雨"),
        }, function(act)
            talk(act, "台詞")
        end)
        local act = new_act(targets)
        fn(act)
        expect(#seen):toBe(0)
        expect(shape(built(act))):toEqual({ "！曲（a.ogg）", "！合図（自動）", "！環境音（雨）", "台詞" })
        expect(#seen):toBe(1)
        expect(seen[1].args):toEqual({ "自動" })
        expect(seen[1].ctx):toEqual({
            load = false, global = "pil91_差受_1", local_key = "朝_1",
            scene_name = "pil91_差受_1", local_scene_name = "朝_1",
        })
        expect(seen[1].depth):toBe(1)
        expect(act._call_depth or 0):toBe(0)
        expect(act._pillar):toBeNil()
    end)

    sub("階層に無い名前には触らない", function()
        local fn = gen("pil91_差触_1", "__start__", { decl("環境音", "雨") }, function(act)
            talk(act, "台詞")
        end)
        STORE.cue_state["曲@"] = { head = { "曲" }, args = { "前.ogg" } }
        local act = new_act({})
        fn(act)
        expect(shape(built(act))):toEqual({ "！環境音（雨）", "台詞" })
    end)

    sub("_reset で差し込み済みの列を空にする", function()
        local fn = gen("pil91_差空_1", "__start__", { decl("曲", "a.ogg") }, function(act)
            talk(act, "台詞")
        end)
        local act = new_act({})
        fn(act)
        built(act)
        expect(PILLAR.mark()):toBe(1)
        PILLAR._reset()
        expect(PILLAR.mark()):toBe(0)
    end)

    describe("組み立てた文字列", function()
        local ACTORS = function()
            local a = { name = "さくら", spot = 0, script_wait_period_eol = 700 }
            local b = { name = "うにゅう", spot = 1, script_wait_period_eol = 700 }
            return { sakura = a, kero = b }
        end
        local SPOTS = { ["さくら"] = 0, ["うにゅう"] = 1 }

        local function render(prefix, items_b)
            local targets = {}
            local a = gen(prefix .. "A_1", "__start__", {}, function(act)
                act:line():talk(act.actors.sakura, "あ。")
                return act:call(nil, "B", {})
            end)
            targets.B = gen(prefix .. "B_1", "__start__", items_b, function(act)
                act:line():sakura_script(act.actors.sakura, "\\s[5]")
                act:line():talk(act.actors.sakura, "\\_w[500]い。")
                act:line():talk(act.actors.kero, "う。")
            end)
            local act = new_act(targets, nil, ACTORS())
            a(act)
            local config = { columns_out = {}, cue = CUE_RENDER.new({ instant = true }) }
            local appearance = APPEARANCE.new()
            local out = BUILDER.build(act:build(), config, SPOTS, appearance)
            return out, config.columns_out, appearance
        end

        sub("柱のトークンは行末の待ち・改行・外見の記録を変えない", function()
            local plain, plain_cols, plain_app = render("pil91_差文無", { decl("天気", "晴れ") })
            local mixed, mixed_cols, mixed_app = render("pil91_差文有", { decl("曲", "b.ogg") })
            local stripped, n = mixed:gsub("\\!%[sound,[^%]]*%]", "")
            expect(n):toBe(1)
            expect(stripped):toBe(plain)
            expect(mixed_cols):toEqual(plain_cols)
            expect(mixed_app):toEqual(plain_app)
        end)

        sub("覚えた値と同じ値の柱は何も出さない", function()
            STORE.cue_state["曲@"] = { head = { "曲" }, args = { "b.ogg" } }
            local same = render("pil91_差同有", { decl("曲", "b.ogg") })
            local plain = render("pil91_差同無", { decl("天気", "晴れ") })
            expect(same):toBe(plain)
        end)
    end)
end)
