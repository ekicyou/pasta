-- Actor word dictionary runtime tests
-- Runtime layer unit tests for actor word dictionary
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

-- Test word.lua module with actor word registry
describe("word module - actor registry", function()
    test("create_actor returns word builder", function()
        local word = require("pasta.word")
        local builder = word.create_actor("テスト太郎", "test_key")
        expect(builder):toBeTruthy()
        expect(type(builder)):toBe("table")
        expect(type(builder.entry)):toBe("function") -- WordBuilder has entry method
    end)

    test("create_actor registers actor in registry", function()
        local word = require("pasta.word")
        word.create_actor("テスト花子", "挨拶"):entry("こんにちは")
        local retrieved = require("pasta.store").actor_words["テスト花子"] -- actor_name, not key
        expect(retrieved):toBeTruthy()
        expect(retrieved["挨拶"]):toBeTruthy()
    end)

    test("pasta.store を読み直した後も新しい STORE に登録する", function()
        local word = require("pasta.word")
        package.loaded["pasta.store"] = nil
        word.create_actor("テスト次郎", "挨拶"):entry("やあ")
        expect(require("pasta.store").actor_words["テスト次郎"]):toBeTruthy()
    end)
end)
