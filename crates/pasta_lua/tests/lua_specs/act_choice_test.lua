-- act:choice / act:choice_timeout トークン蓄積テスト
-- 選択肢トークン蓄積メソッド
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

local function create_mock_actors()
    return {
        sakura = { name = "さくら", spot = 0 },
    }
end

-- ============================================================================
-- act:choice
-- ============================================================================

describe("ACT - choice()", function()
    test("target と display を指定して構造化トークンを蓄積する", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())

        act:choice("target_scene", "表示テキスト")

        expect(#act.token):toBe(1)
        expect(act.token[1].type):toBe("choice")
        expect(act.token[1].target):toBe("target_scene")
        expect(act.token[1].display):toBe("表示テキスト")
    end)

    test("display が nil の場合 target を display として使用する", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())

        act:choice("target_scene", nil)

        expect(#act.token):toBe(1)
        expect(act.token[1].type):toBe("choice")
        expect(act.token[1].target):toBe("target_scene")
        expect(act.token[1].display):toBe("target_scene")
    end)

    test("display 省略時も target を display として使用する", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())

        act:choice("some_target")

        expect(act.token[1].display):toBe("some_target")
    end)

    test("さくらスクリプト文字列を含まず構造化データのみ保持する", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())

        act:choice("jump_here", "選んでね")

        local token = act.token[1]
        -- type, target, display 以外のフィールドが存在しないことを確認
        local field_count = 0
        for _ in pairs(token) do field_count = field_count + 1 end
        expect(field_count):toBe(3)
        -- さくらスクリプトタグ（\q[...]等）が含まれていないことを確認
        expect(type(token.target)):toBe("string")
        expect(type(token.display)):toBe("string")
    end)

    test("メソッドチェーン用に self を返す", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())

        local returned = act:choice("target", "display")

        expect(returned):toBe(act)
    end)

    test("複数回呼び出しでトークンが順番に蓄積される", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())

        act:choice("t1", "d1")
        act:choice("t2", "d2")

        expect(#act.token):toBe(2)
        expect(act.token[1].target):toBe("t1")
        expect(act.token[2].target):toBe("t2")
    end)
end)

-- ============================================================================
-- 選択肢トークンに出したシーンを載せる
-- ============================================================================

describe("ACT - choice() の scope", function()
    test("シーンの中では実行中のグローバルシーン名を scope に記録する", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())
        act:init_scene({ __global_name__ = "メイン" })

        act:choice("target_scene", "表示")

        expect(act.token[1].scope):toBe("メイン")
    end)

    test("シーン文脈が戻されたら戻った先のグローバルシーン名を記録する", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())
        local caller = { __global_name__ = "呼び出し元" }
        act:init_scene(caller)
        act:restore_scene(function()
            act:init_scene({ __global_name__ = "呼ばれた側" })
            act:choice("t1", "d1")
        end)

        act:choice("t2", "d2")

        expect(act.token[1].scope):toBe("呼ばれた側")
        expect(act.token[2].scope):toBe("呼び出し元")
    end)

    test("シーンの外では scope を記録しない", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())

        act:choice("target_scene", "表示")

        expect(act.token[1].scope):toBe(nil)
    end)
end)

-- ============================================================================
-- 条件つきの選択肢（評価の口は代役。実物の評価は scene_condition_e2e_test.rs）
-- ============================================================================

local MET = { met = true }
local UNMET = { met = false }

local calls = {}
local STUB_SEARCH = {
    choice_conds_met = function(_, conds, target, var, save)
        calls[#calls + 1] = { conds = conds, target = target, var = var, save = save }
        return conds.met
    end,
}

--- 前のスイートの差し替えに左右されないよう、テストの間だけ評価の口を代役にする
local function case(name, body)
    test(name, function()
        local saved = package.loaded["@pasta_search"]
        package.loaded["@pasta_search"] = STUB_SEARCH
        calls = {}
        local ok, err = pcall(body)
        package.loaded["@pasta_search"] = saved
        if not ok then error(err, 0) end
    end)
end

local function new_act()
    return require("pasta.act").new(create_mock_actors())
end

local function raised_by_build(act)
    local ok, err = pcall(act.build, act)
    expect(ok):toBe(false)
    expect(require("pasta.failure").is_raised(err)):toBe(true)
    return err
end

describe("ACT - choice() の条件", function()
    case("条件に合えば今までどおり積む", function()
        local act = new_act()
        act:choice("手を振る", "手を振ってみる", MET)
        expect(#act.token):toBe(1)
        expect(act.token[1].target):toBe("手を振る")
        expect(act._choice_unmet):toBe(nil)
    end)

    case("条件に外れたら積まずに外した飛び先を書いた順に控え、self を返す", function()
        local act = new_act()
        local returned = act:choice("手を振る", "手を振ってみる", UNMET)
        act:choice("帰る", nil, UNMET)
        expect(returned):toBe(act)
        expect(#act.token):toBe(0)
        expect(#act._choice_unmet):toBe(2)
        expect(act._choice_unmet[1]):toBe("手を振る")
        expect(act._choice_unmet[2]):toBe("帰る")
    end)

    case("評価の口へ条件・飛び先・act.var・act.save を渡す", function()
        local act = new_act()
        act:choice("a", nil, MET)
        expect(#calls):toBe(1)
        expect(calls[1].conds):toBe(MET)
        expect(calls[1].target):toBe("a")
        expect(calls[1].var):toBe(act.var)
        expect(calls[1].save):toBe(act.save)
    end)

    case("条件の無い選択肢は評価しない", function()
        local act = new_act()
        act:choice("a", "表示")
        expect(#calls):toBe(0)
        expect(#act.token):toBe(1)
    end)
end)

describe("ACT - build() の選択肢の条件漏れ", function()
    case("全部外れた出力は条件漏れで止める（主語は外した飛び先を書いた順に）", function()
        local act = new_act()
        act:talk({ name = "さくら" }, "どうする？")
        act:choice("手を振る", nil, UNMET)
        act:choice("帰る", nil, UNMET)
        local err = raised_by_build(act)
        local FAILURE = require("pasta.failure")
        expect(err.label):toBe(FAILURE.LABEL.SCENE_UNMET)
        expect(err.subject):toBe("＠？手を振る・帰る")
        expect(act._choice_unmet):toBe(nil)
    end)

    case("条件の無い選択肢が残れば止めない", function()
        local act = new_act()
        act:choice("手を振る", nil, UNMET)
        act:choice("帰る", "帰る")
        local tokens = act:build()
        expect(tokens ~= nil):toBe(true)
        expect(act._choice_unmet):toBe(nil)
    end)

    case("選択肢の無い出力では止めない", function()
        local act = new_act()
        act:talk({ name = "さくら" }, "こんにちは")
        expect(act:build() ~= nil):toBe(true)
    end)

    case("チェイントークで分かれた出力は build ごとに数える", function()
        local act = new_act()
        act:choice("a", nil, UNMET)
        act:choice("b", nil, MET)
        expect(act:build() ~= nil):toBe(true)

        act:talk({ name = "さくら" }, "続き")
        expect(act:build() ~= nil):toBe(true)

        act:choice("c", nil, UNMET)
        local err = raised_by_build(act)
        expect(err.subject):toBe("＠？c")
    end)
end)

describe("SHIORI_ACT - 外した選択肢は書かなかったときと同じ", function()
    local function run(with_dropped)
        local act = require("pasta.shiori.act").new(create_mock_actors())
        local sakura = act.actors.sakura
        act:line()
        act:talk(sakura, "どうする？")
        act:choice("残る", "残る")
        if with_dropped then act:choice("手を振る", "手を振ってみる", UNMET) end
        act:choice("帰る", "帰る")
        act:line()
        act:talk(sakura, "またね")
        return act:build(), act._spoke
    end

    case("行の閉じ方と台詞の数え方が変わらない", function()
        local script_a, spoke_a = run(true)
        local script_b, spoke_b = run(false)
        expect(script_a):toBe(script_b)
        expect(spoke_a):toBe(spoke_b)
    end)

    case("台詞の数え方（BUILDER.speaks）も変わらない", function()
        local BUILDER = require("pasta.shiori.sakura_builder")
        local function speaks(with_dropped)
            local act = new_act()
            act:choice("残る", "残る")
            if with_dropped then act:choice("手を振る", nil, UNMET) end
            return BUILDER.speaks(act:build())
        end
        expect(speaks(true)):toBe(speaks(false))
    end)
end)

-- ============================================================================
-- act:choice_timeout
-- ============================================================================

describe("ACT - choice_timeout()", function()
    test("ミリ秒と飛び先とシーン名をトークンに積む", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())
        act:init_scene({ __global_name__ = "メイン" })

        act:choice_timeout(20000, "時間切れ")

        expect(#act.token):toBe(1)
        local token = act.token[1]
        expect(token.type):toBe("choice_timeout")
        expect(token.ms):toBe(20000)
        expect(token.target):toBe("時間切れ")
        expect(token.scope):toBe("メイン")
        expect(token.seconds):toBe(nil)
    end)

    test("ミリ秒も飛び先も nil ならそのまま nil を保持し、シーンの外では scope も nil", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())

        act:choice_timeout(nil)

        expect(#act.token):toBe(1)
        expect(act.token[1].type):toBe("choice_timeout")
        expect(act.token[1].ms):toBe(nil)
        expect(act.token[1].target):toBe(nil)
        expect(act.token[1].scope):toBe(nil)
    end)

    test("飛び先が文字列でも nil でもなければ Lua のエラー", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())

        for _, bad in ipairs({ 1, true, {} }) do
            local ok, err = pcall(act.choice_timeout, act, 10, bad)
            expect(ok):toBe(false)
            expect(tostring(err):find("act:choice_timeout: target must be a string", 1, true)):toBeTruthy()
        end
        expect(#act.token):toBe(0)
    end)

    test("メソッドチェーン用に self を返す", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())

        local returned = act:choice_timeout(5)

        expect(returned):toBe(act)
    end)
end)

-- ============================================================================
-- choice + choice_timeout 混合
-- ============================================================================

describe("ACT - choice と choice_timeout の混合", function()
    test("choice と choice_timeout を混合して蓄積できる", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())

        act:choice("option_a", "選択肢A")
        act:choice("option_b", "選択肢B")
        act:choice_timeout(10)

        expect(#act.token):toBe(3)
        expect(act.token[1].type):toBe("choice")
        expect(act.token[2].type):toBe("choice")
        expect(act.token[3].type):toBe("choice_timeout")
    end)
end)

-- ============================================================================
-- 表示の字を出す時に組み立てる
-- ============================================================================

describe("ACT - choice() の表示の字の組み立て", function()
    test("部品の関数を渡すと、値を台詞と同じ規則で字にしてつなぐ", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())

        act:choice("t", function() return { { "１　" }, { "題", "var.題" }, { 3 }, { false } } end)

        expect(#act.token):toBe(1)
        expect(act.token[1].display):toBe("１　題3false")
    end)

    test("値の無い変数は空として出し、失敗表記を選択肢の前に積む", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())

        act:choice("t", function() return { { "a" }, { nil, "var.無い" }, { "b" } } end)

        expect(act.token[#act.token].type):toBe("choice")
        expect(act.token[#act.token].display):toBe("ab")
        expect(#act.token):toBe(2)
    end)

    test("内側が報告済みの nil（変数の場所なし）は黙って空にする", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())

        act:choice("t", function() return { { "a" }, { nil } } end)

        expect(#act.token):toBe(1)
        expect(act.token[1].display):toBe("a")
    end)

    test("条件で外れた選択肢は部品の関数を呼ばない", function()
        local ACT = require("pasta.act")
        local act = ACT.new(create_mock_actors())
        local called = false

        act:choice("t", function() called = true; return {} end, { { key = "＄無い" } })

        expect(called):toBe(false)
        expect(#act.token):toBe(0)
    end)

    test("値の , と ] は \\q の引数の中で逃がす", function()
        local ACT = require("pasta.act")
        local BUILDER = require("pasta.shiori.sakura_builder")
        local act = ACT.new(create_mock_actors())
        act:talk(act.actors.sakura, "どれ？")

        act:choice("t", function() return { { "1 " }, { "a,b]c", "var.題" } } end)

        local script = BUILDER.build(act:build(), {})
        expect(script:find("\\q[1 a\\,b\\]c,t]", 1, true) ~= nil):toBe(true)
    end)
end)
