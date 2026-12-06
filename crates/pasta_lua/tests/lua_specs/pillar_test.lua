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
