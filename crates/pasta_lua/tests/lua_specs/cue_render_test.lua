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
