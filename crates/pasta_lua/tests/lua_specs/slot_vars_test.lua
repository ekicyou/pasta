-- ============================================================================
-- pasta.slot_vars スロット変数の見分け・写す口・戻す口・TOML に書ける写しのテスト
-- ============================================================================

local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

--- 警告を記録するログを差し込み、読み直した SLOT_VARS で body を走らせる。
--- pasta.save の中身は走る前の状態へ戻す
--- @param body fun(SLOT_VARS: table, SAVE: table, warns: string[])
local function with_slot_vars(body)
    local saved_log = package.loaded["@pasta_log"]
    local saved_mod = package.loaded["pasta.slot_vars"]
    local SAVE = require("pasta.save")
    local before = {}
    for k, v in pairs(SAVE) do before[k] = v end
    local warns = {}
    local function nop() end
    package.loaded["@pasta_log"] = {
        trace = nop, debug = nop, info = nop, error = nop,
        warn = function(msg) warns[#warns + 1] = tostring(msg) end,
    }
    package.loaded["pasta.slot_vars"] = nil
    local ok, err = pcall(body, require("pasta.slot_vars"), SAVE, warns)
    package.loaded["@pasta_log"] = saved_log
    package.loaded["pasta.slot_vars"] = saved_mod
    for k in pairs(SAVE) do SAVE[k] = nil end
    for k, v in pairs(before) do SAVE[k] = v end
    if not ok then error(err, 0) end
end

local function count(t)
    local n = 0
    for _ in pairs(t) do n = n + 1 end
    return n
end

describe("SLOT_VARS.is_slot", function()
    test("「スロット」と slot_ で始まる名前だけがスロット変数", function()
        with_slot_vars(function(SV)
            expect(SV.is_slot("スロット好感度")):toBe(true)
            expect(SV.is_slot("スロット")):toBe(true)
            expect(SV.is_slot("slot_x")):toBe(true)
            expect(SV.is_slot("slot_")):toBe(true)
            expect(SV.is_slot("slots")):toBe(false)
            expect(SV.is_slot("slot")):toBe(false)
            expect(SV.is_slot("ｓｌｏｔ＿x")):toBe(false)
            expect(SV.is_slot("pasta_slots")):toBe(false)
            expect(SV.is_slot("好感度スロット")):toBe(false)
            expect(SV.is_slot(1)):toBe(false)
            expect(SV.is_slot(nil)):toBe(false)
        end)
    end)
end)

describe("SLOT_VARS.copy / restore", function()
    test("copy はスロット変数だけを写し、写しを変えても元が変わらない", function()
        with_slot_vars(function(SV, SAVE)
            SAVE["スロット好感度"] = 3
            SAVE.slot_flags = { seen = true, list = { 1, 2 } }
            SAVE["見た結末"] = "A"
            SAVE.pasta_slots = { x = 1 }
            local c = SV.copy()
            expect(c["スロット好感度"]):toBe(3)
            expect(c.slot_flags.seen):toBe(true)
            expect(c["見た結末"]):toBe(nil)
            expect(c.pasta_slots):toBe(nil)
            expect(c.slot_flags == SAVE.slot_flags):toBe(false)
            c.slot_flags.seen = false
            c.slot_flags.list[1] = 9
            expect(SAVE.slot_flags.seen):toBe(true)
            expect(SAVE.slot_flags.list[1]):toBe(1)
        end)
    end)

    test("restore は pasta.save を取り替えず、ほかの変数と pasta_ の名前を残す", function()
        with_slot_vars(function(SV, SAVE)
            SAVE["スロット好感度"] = 3
            SAVE.slot_old = "old"
            SAVE["見た結末"] = "A"
            SAVE.pasta_slots = { x = 1 }
            local snap = { slot_new = { a = 1 } }
            SV.restore(snap)
            expect(require("pasta.save")):toBe(SAVE)
            expect(SAVE["スロット好感度"]):toBe(nil)
            expect(SAVE.slot_old):toBe(nil)
            expect(SAVE.slot_new.a):toBe(1)
            expect(SAVE["見た結末"]):toBe("A")
            expect(SAVE.pasta_slots.x):toBe(1)
            SAVE.slot_new.a = 2
            expect(snap.slot_new.a):toBe(1)
        end)
    end)

    test("restore は写しの中のスロット変数でない名前を入れない", function()
        with_slot_vars(function(SV, SAVE)
            SV.restore({ slot_x = 1, other = 2, pasta_y = 3 })
            expect(SAVE.slot_x):toBe(1)
            expect(SAVE.other):toBe(nil)
            expect(SAVE.pasta_y):toBe(nil)
        end)
    end)

    test("空の写しで、スロット変数が全部消える", function()
        with_slot_vars(function(SV, SAVE)
            SAVE["スロットa"] = 1
            SAVE.slot_b = { 1 }
            SAVE.keep = true
            SV.restore({})
            for k in pairs(SAVE) do expect(SV.is_slot(k)):toBe(false) end
            expect(SAVE.keep):toBe(true)
        end)
    end)
end)

describe("SLOT_VARS.writable", function()
    test("文字列・数・真偽値・空の表・入れ子を写す", function()
        with_slot_vars(function(SV, _, warns)
            local w = SV.writable({ s = "x", n = 1.5, b = false, e = {}, arr = { { k = 1 }, "y" } }, "v")
            expect(w.s):toBe("x")
            expect(w.n):toBe(1.5)
            expect(w.b):toBe(false)
            expect(count(w.e)):toBe(0)
            expect(w.arr[1].k):toBe(1)
            expect(w.arr[2]):toBe("y")
            expect(#warns):toBe(0)
        end)
    end)

    test("書けない値そのものは nil", function()
        with_slot_vars(function(SV)
            expect(SV.writable(function() end, "f")):toBe(nil)
            expect(SV.writable(coroutine.create(function() end), "co")):toBe(nil)
            expect(SV.writable({ 1, nil, 3 }, "hole")):toBe(nil)
            expect(SV.writable({ 1, x = 2 }, "mixed")):toBe(nil)
            expect(SV.writable({ [0] = 1 }, "zero")):toBe(nil)
            expect(SV.writable({ [1.5] = 1 }, "frac")):toBe(nil)
            expect(SV.writable({ [true] = 1 }, "bool")):toBe(nil)
        end)
    end)

    test("キーのある表は書けない欄だけ外し、配列は 1 つでも書けなければ配列ごと外す", function()
        with_slot_vars(function(SV)
            local cyc = {}
            cyc.self = cyc
            local w = SV.writable({
                f = print,
                keep = 1,
                cyc = cyc,
                mixed = { 1, a = 2 },
                hole = { 1, nil, 3 },
                bad_arr = { 1, function() end },
                inner = { ok = "y", bad = print },
            }, "v")
            expect(w.keep):toBe(1)
            expect(w.f):toBe(nil)
            expect(w.mixed):toBe(nil)
            expect(w.hole):toBe(nil)
            expect(w.bad_arr):toBe(nil)
            expect(w.inner.ok):toBe("y")
            expect(w.inner.bad):toBe(nil)
            expect(count(w.cyc)):toBe(0)
        end)
    end)

    test("同じ表を 2 か所から指すのは巡りでなく、両方写す", function()
        with_slot_vars(function(SV)
            local shared = { a = 1 }
            local w = SV.writable({ x = shared, y = shared }, "v")
            expect(w.x.a):toBe(1)
            expect(w.y.a):toBe(1)
        end)
    end)

    test("28 段までは写し、29 段目の表は外す", function()
        with_slot_vars(function(SV)
            local function nest(n)
                local t = { leaf = true }
                for _ = 2, n do t = { c = t } end
                return t
            end
            expect(SV.writable(nest(28), "d")):toBeTruthy()
            local w = SV.writable(nest(29), "d")
            local t = w
            for _ = 1, 27 do t = t.c end
            expect(t.c):toBe(nil)
        end)
    end)

    test("外した道筋の警告は、起動の間に道筋ごと 1 回だけ", function()
        with_slot_vars(function(SV, _, warns)
            local v = { f = print, inner = { g = print }, arr = { 1, print } }
            SV.writable(v, "slot_x")
            expect(#warns):toBe(3)
            local joined = table.concat(warns, "\n")
            expect(joined:find("slot_x.f", 1, true) ~= nil):toBe(true)
            expect(joined:find("slot_x.inner.g", 1, true) ~= nil):toBe(true)
            expect(joined:find("slot_x.arr", 1, true) ~= nil):toBe(true)
            -- 配列ごと外す時は、中の要素の道筋を出さない
            expect(joined:find("slot_x.arr[2]", 1, true)):toBe(nil)
            SV.writable(v, "slot_x")
            expect(#warns):toBe(3)
        end)
    end)

    test("copy で外した欄の警告も 1 回だけ", function()
        with_slot_vars(function(SV, SAVE, warns)
            SAVE.slot_fn = print
            SV.copy()
            SV.copy()
            expect(#warns):toBe(1)
        end)
    end)
end)

describe("SLOT_VARS.copy_shared / restore_shared", function()
    test("スロット変数でも pasta_ でもない名前を写し、戻す（今在って写しに無い名前は消す）", function()
        with_slot_vars(function(SV, SAVE)
            SAVE["見た結末"] = { "A" }
            SAVE.count = 1
            SAVE.slot_x = 1
            SAVE.pasta_slots = { k = 1 }
            local s = SV.copy_shared()
            expect(s.slot_x):toBe(nil)
            expect(s.pasta_slots):toBe(nil)
            SAVE.count = 5
            SAVE["見た結末"][2] = "B"
            SAVE.added = true
            SAVE.slot_x = 2
            local pasta_tbl = SAVE.pasta_slots
            SV.restore_shared(s)
            expect(require("pasta.save")):toBe(SAVE)
            expect(SAVE.count):toBe(1)
            expect(#SAVE["見た結末"]):toBe(1)
            expect(SAVE.added):toBe(nil)
            expect(SAVE.slot_x):toBe(2)
            expect(SAVE.pasta_slots):toBe(pasta_tbl)
        end)
    end)

    test("写す時に何かを外した名前は、戻さず消さず元の参照のまま", function()
        with_slot_vars(function(SV, SAVE)
            local fn = function() end
            local partial = { ok = 1, bad = print }
            SAVE.fn = fn
            SAVE.partial = partial
            local s = SV.copy_shared()
            partial.ok = 2
            SV.restore_shared(s)
            expect(SAVE.fn):toBe(fn)
            expect(SAVE.partial):toBe(partial)
            expect(partial.ok):toBe(2)
        end)
    end)
end)
