-- pasta.cue_state 覚えた値・音量・写しと置き直し、pasta.cue 定義・値の検査・積むことのテスト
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

    test("改行を含む控えも、応答で空白に替わった本文と照らして確定する", function()
        fresh()
        CUE_STATE.stage("\\![sound,loop,a.ogg]x\r\ny", music("a.ogg"))
        CUE_STATE.commit_returned({ method = "get" }, ok_response("\\![sound,loop,a.ogg]x  y\\e"))
        expect(CUE_STATE.get("曲@").args):toEqual({ "a.ogg" })
    end)

    test("空の文字列の控えは NOTIFY でない 200・204 の時に確定する", function()
        fresh()
        local no_content = "SHIORI/3.0 204 No Content\r\n\r\n"
        CUE_STATE.stage("", music("a.ogg"))
        CUE_STATE.commit_returned({ method = "notify" }, no_content)
        CUE_STATE.stage("", music("a.ogg"))
        CUE_STATE.commit_returned({ method = "notify" }, ok_response("x"))
        CUE_STATE.stage("", music("a.ogg"))
        CUE_STATE.commit_returned({ method = "get" }, "SHIORI/3.0 500 Internal Server Error\r\n\r\n")
        expect(CUE_STATE.get("曲@")):toBeNil()
        CUE_STATE.stage("", music("a.ogg"))
        CUE_STATE.commit_returned({ method = "get" }, no_content)
        expect(CUE_STATE.get("曲@").args):toEqual({ "a.ogg" })
        CUE_STATE.stage("", music("b.ogg"))
        CUE_STATE.commit_returned({ method = "get" }, ok_response("x"))
        expect(CUE_STATE.get("曲@").args):toEqual({ "b.ogg" })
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

describe("pasta.cue_state - 返した応答に入ったか", function()
    test("NOTIFY でない 200 の本文に入っていれば真（CR・LF は空白として比べる）", function()
        expect(CUE_STATE.returned({ method = "get" }, ok_response("a b"), "a\nb")):toBe(true)
    end)

    test("入っていない・200 でない・応答なしは偽", function()
        expect(CUE_STATE.returned({ method = "get" }, ok_response("x"), "s1")):toBe(false)
        expect(CUE_STATE.returned({ method = "get" }, "SHIORI/3.0 204 No Content\r\n\r\n", "s1")):toBe(false)
        expect(CUE_STATE.returned({ method = "get" }, nil, "s1")):toBe(false)
    end)

    test("NOTIFY は偽", function()
        expect(CUE_STATE.returned({ method = "notify" }, ok_response("s1"), "s1")):toBe(false)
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

-- pasta.cue 定義の引き方・値の検査・積むこと
local ACT = require("pasta.act")

local function with_cue(alias, fn)
    local saved_cfg, saved_cue = package.loaded["pasta.config"], package.loaded["pasta.cue"]
    local reads = 0
    package.loaded["pasta.config"] = {
        get = function(section, key, default)
            if section == "cue" and key == "alias" then
                reads = reads + 1
                return alias
            end
            return default
        end,
    }
    package.loaded["pasta.cue"] = nil
    local ok, err = pcall(function()
        fn(require("pasta.cue"), function() return reads end)
    end)
    package.loaded["pasta.config"], package.loaded["pasta.cue"] = saved_cfg, saved_cue
    if not ok then error(err, 0) end
end

local function new_act()
    local act = ACT.new({ ["さくら"] = { name = "さくら", ["薄さ"] = "30" } })
    act.current_scene = { ["薄さ"] = "80" }
    return act
end

local function cues(act)
    local out = {}
    for _, t in ipairs(act.token) do
        if t.type == "cue" then out[#out + 1] = t end
    end
    return out
end

local function notations(act)
    local out = {}
    for _, t in ipairs(act.token) do
        if t.type == "raw_script" then out[#out + 1] = t.text end
    end
    return out
end

describe("pasta.cue - 定義の引き方", function()
    test("12 個・別名表の 2 つの形・知らない名前", function()
        with_cue({ bind = { tag = { "bind", "x" }, remain = true }, ["揺れ"] = { "shake" } }, function(CUE)
            expect(CUE.def("位置")):toEqual({
                name = "位置", head = { "位置" }, remain = true, known = "位置", target_rule = "actor",
            })
            expect(CUE.def("効果音").remain):toBe(false)
            expect(CUE.def("bind")):toEqual({ name = "bind", head = { "bind", "x" }, remain = true })
            expect(CUE.def("揺れ")):toEqual({ name = "揺れ", head = { "shake" }, remain = false })
            expect(CUE.def("合図")):toEqual({ name = "合図", head = { "合図" }, remain = false })
        end)
    end)

    test("別名表は初めて引く時に 1 度だけ読む", function()
        with_cue({ ["揺れ"] = { "shake" } }, function(CUE, reads)
            CUE.def("揺れ")
            CUE.def("合図")
            CUE.def("位置")
            expect(reads()):toBe(1)
        end)
    end)

    test("12 個の決まりを持つ", function()
        local n = 0
        for _ in pairs(require("pasta.cue").KNOWN) do n = n + 1 end
        expect(n):toBe(12)
    end)
end)

describe("pasta.cue - 積む", function()
    test("act:cue で値を文字列にしたトークンを積み、継ぎ目の印を取らない", function()
        local act = new_act()
        act:line()
        act:cue("bind", nil, { n = 3, "閉じる", "赤", 1 })
        act:cue("位置", "さくら", { n = 2, 1200, 80.5 })
        local list = cues(act)
        expect(#list):toBe(2)
        expect(list[1].def.head):toEqual({ "bind" })
        expect(list[1].target):toBeNil()
        expect(list[1].args):toEqual({ "閉じる", "赤", "1" })
        expect(list[2].target):toBe("さくら")
        expect(list[2].args):toEqual({ "1200", "80.5" })
        expect(act._seam_next):toBe(true)
    end)

    test("値の無い変数は報告して積まない（対象も引数も）", function()
        local act = new_act()
        act:cue("位置", nil, { n = 2, 1, 2 }, { [0] = "args[1]" })
        act:cue("曲", nil, { n = 1, nil }, { [1] = "save.今の曲" })
        expect(#cues(act)):toBe(0)
        expect(notations(act)):toEqual({ "【値の無い変数：＄０】", "【値の無い変数：＄＊今の曲】" })
    end)

    test("表や関数の値は文字列でない失敗を報告して積まない", function()
        local act = new_act()
        act:cue("曲", nil, { n = 1, {} }, { [1] = "var.x" })
        act:cue("合図", function() end, { n = 0 }, { [0] = "var.y" })
        expect(#cues(act)):toBe(0)
        expect(notations(act)):toEqual({ "【文字列にできない値：＄x（表）】", "【文字列にできない値：＄y（関数）】" })
    end)

    test("＠名前が引けない時は単語の報告だけで積まない", function()
        local act = new_act()
        act:cue("合図", nil, { n = 1, { cue_word = "無い単語_cue_test" } }, { [1] = false })
        expect(#cues(act)):toBe(0)
        expect(notations(act)):toEqual({ "【単語が見つからない：＠無い単語_cue_test】" })
    end)

    test("＠名前は対象が登録されたアクターならアクターの辞書から、そうでなければシーンから引く", function()
        local act = new_act()
        act:cue("透明度", "さくら", { n = 1, { cue_word = "薄さ" } }, { [1] = false })
        act:cue("合図", nil, { n = 1, { cue_word = "薄さ" } }, { [1] = false })
        act:cue("合図", "知らない", { n = 1, { cue_word = "薄さ" } }, { [1] = false })
        local list = cues(act)
        expect(list[1].args):toEqual({ "30" })
        expect(list[2].args):toEqual({ "80" })
        expect(list[3].args):toEqual({ "80" })
    end)

    test("12 個の引数と対象の決まりに合わなければ報告して積まない", function()
        local act = new_act()
        act:cue("音量", nil, { n = 0 })
        act:cue("音量", nil, { n = 2, "曲", 101 })
        act:cue("位置", nil, { n = 2, 1, 2 })
        act:cue("曲", "さくら", { n = 1, "a.ogg" })
        act:cue("位置", "さくら", { n = 1, 1 })
        act:cue("透明度", "さくら", { n = 1, "濃い" })
        act:cue("舞台", nil, { n = 1, "半分" })
        act:cue("転換", nil, { n = 2, 500, "急ぐ" })
        act:cue("待つ", nil, { n = 1, -1 })
        expect(#cues(act)):toBe(0)
        expect(notations(act)):toEqual({
            "【ト書きの引数が合わない：！音量（区分（曲・効果音・声）と 0〜100 の数）】",
            "【ト書きの引数が合わない：！音量（区分（曲・効果音・声）と 0〜100 の数）】",
            "【ト書きの引数が合わない：！位置（対象にアクターが要る）】",
            "【ト書きの引数が合わない：！曲（対象は書けない）】",
            "【ト書きの引数が合わない：！位置（数 0 個か 2 個）】",
            "【ト書きの引数が合わない：！透明度（0〜100 の数 0 個か 1 個）】",
            "【ト書きの引数が合わない：！舞台（開く・閉じる のどちらか 0 個か 1 個）】",
            "【ト書きの引数が合わない：！転換（0 以上の数 1 個と、省ける 待つ）】",
            "【ト書きの引数が合わない：！待つ（0 以上の数 1 個）】",
        })
    end)

    test("決まりに合う 12 個は積み、時間は換算しない（数として読める文字列も数）", function()
        local act = new_act()
        act:cue("音量", nil, { n = 2, "効果音", "50" })
        act:cue("待つ", nil, { n = 1, 1500 })
        act:cue("転換", nil, { n = 2, 500, "待つ" })
        act:cue("環境音", nil, { n = 0 })
        act:cue("舞台", nil, { n = 1, "開く" })
        act:cue("大きさ", "さくら", { n = 0 })
        local list = cues(act)
        expect(#list):toBe(6)
        expect(list[2].args):toEqual({ "1500" })
        expect(#notations(act)):toBe(0)
    end)

    test("知らない名前と別名表の名前は引数を照らさない", function()
        local act = new_act()
        act:cue("揺れ", "さくら", { n = 3, "x", 1, "y" })
        expect(#cues(act)):toBe(1)
    end)

    test("クリック待ちは印に値と打った位置を残し、トークンを積まない", function()
        local act = new_act()
        act:raw_script("a")
        act:cue("クリック待ち", nil, { n = 1, "3000" })
        expect(#act.token):toBe(1)
        expect(act.cue_marks):toEqual({ { at = 2, ms = 3000 }, next_ms = 3000, next_ms_at = 2 })
    end)

    test("引数の無いクリック待ちは押されるまで待つ印を残す", function()
        local act = new_act()
        act:cue("クリック待ち", nil, { n = 0 })
        expect(#act.token):toBe(0)
        expect(act.cue_marks):toEqual({ { at = 1 }, click_only = true })
    end)

    test("クリック待ちの引数は 2 個だと積まれず、古い名前は知らないト書き", function()
        local act = new_act()
        act:cue("クリック待ち", nil, { n = 2, 1, 2 })
        expect(act.cue_marks):toBe(nil)
        act:cue("時間で次へ", nil, { n = 1, 10 })
        expect(act.cue_marks):toBe(nil)
        expect(#cues(act)):toBe(1)
    end)
end)

describe("pasta.cue - 積む直前の受け手", function()
    test("登録した順に、積む直前に呼ばれる", function()
        with_cue(nil, function(CUE)
            local seen = {}
            CUE.on_push(function(act, token)
                seen[#seen + 1] = { "a", #act.token, token.def.name }
            end)
            CUE.on_push(function(act)
                seen[#seen + 1] = { "b", #act.token }
                act:raw_script("|")
            end)
            local act = new_act()
            CUE.push(act, "効果音", nil, { n = 1, "雷" })
            CUE.push(act, "クリック待ち", nil, { n = 1, 10 })
            CUE.push(act, "効果音", nil, { n = 0 })
            expect(seen):toEqual({ { "a", 0, "効果音" }, { "b", 0 } })
            expect(act.token[1].type):toBe("raw_script")
            expect(act.token[2].type):toBe("cue")
        end)
    end)
end)

describe("pasta.cue - 後続の spec の口", function()
    test("names は意味を知る名前と別名表の名前を並べて返す", function()
        with_cue({ bind = { tag = { "bind" } }, ["揺れ"] = { "shake" } }, function(CUE)
            local names = CUE.names()
            expect(#names.known):toBe(12)
            expect(names.known[1] < names.known[2]):toBe(true)
            expect(names.alias):toEqual({ "bind", "揺れ" })
        end)
    end)

    test("values・snapshot_actor・restore_actor は覚えた値の口をそのまま公開する", function()
        fresh()
        local CUE = require("pasta.cue")
        CUE_STATE.commit({
            ["曲@"] = { head = { "曲" }, args = { "a.ogg" } },
            ["透明度@さくら"] = { head = { "透明度" }, target = "さくら", args = { "50" }, actor = true },
        })
        local v = CUE.values()
        v["曲@"].args[1] = "z.ogg"
        expect(CUE_STATE.get("曲@").args):toEqual({ "a.ogg" })

        local snap = CUE.snapshot_actor()
        CUE_STATE.commit({ ["透明度@さくら"] = { head = { "透明度" }, target = "さくら", args = { "80" }, actor = true } })
        CUE.restore_actor(snap)
        expect(CUE_STATE.get("透明度@さくら").args):toEqual({ "50" })
        expect(snap["透明度@さくら"].args):toEqual({ "50" })
        fresh()
    end)

    test("define_format で形を登録し、同じ名前の 2 度目は置き換えて警告を 1 行出す", function()
        local saved_log = package.loaded["@pasta_log"]
        local warns = {}
        local noop = function() end
        package.loaded["@pasta_log"] = {
            trace = noop, debug = noop, info = noop, error = noop,
            warn = function(msg) warns[#warns + 1] = msg end,
        }
        local ok, err = pcall(with_cue, nil, function(CUE)
            local f1 = function() return "1" end
            local f2 = function() return "2" end
            expect(CUE.format_of("舞台")):toBeNil()
            CUE.define_format("舞台", f1)
            expect(CUE.format_of("舞台")):toBe(f1)
            expect(#warns):toBe(0)
            CUE.define_format("舞台", f2)
            expect(CUE.format_of("舞台")):toBe(f2)
            expect(#warns):toBe(1)
        end)
        package.loaded["@pasta_log"] = saved_log
        if not ok then error(err, 0) end
    end)

    test("finish_built は on_built の受け手へ登録した順に通し、無ければそのまま返す", function()
        with_cue(nil, function(CUE)
            local act = new_act()
            expect(CUE.finish_built(act, "s", nil)):toBe("s")
            expect(CUE.finish_built(act, nil, nil)):toBeNil()
            local seen = {}
            CUE.on_built(function(a, script, marks)
                seen[#seen + 1] = { a == act, script, marks and marks.next_ms }
                return script .. "a"
            end)
            CUE.on_built(function(_, script) return script .. "b" end)
            expect(CUE.finish_built(act, "s", { next_ms = 3000 })):toBe("sab")
            expect(seen):toEqual({ { true, "s", 3000 } })
        end)
    end)

    test("push_actor_state は覚えた値から全部書きのトークンを force 付きで積む", function()
        fresh()
        STORE.actor_spots["さくら"] = 0
        STORE.actor_spots["うにゅう"] = 1
        CUE_STATE.commit({
            ["曲@"] = { head = { "曲" }, args = { "a.ogg" } },
            ["位置@うにゅう"] = { head = { "位置" }, target = "うにゅう", args = { "10", "20" }, actor = true },
            ["透明度@さくら"] = { head = { "透明度" }, target = "さくら", args = { "50" }, actor = true },
            ["大きさ@まゆら"] = { head = { "大きさ" }, target = "まゆら", args = { "80" }, actor = true },
            ["重ね順@うにゅう"] = { head = { "重ね順" }, target = "うにゅう", args = { "5" }, actor = true },
        })
        local CUE = require("pasta.cue")
        local act = new_act()
        expect(CUE.push_actor_state(act)):toBe(act)
        local got = {}
        for _, t in ipairs(cues(act)) do
            expect(t.force):toBe(true)
            got[#got + 1] = { t.def.name, t.target, t.args }
        end
        expect(got):toEqual({
            { "大きさ", "さくら", {} },
            { "透明度", "さくら", { "50" } },
            { "位置", "うにゅう", { "10", "20" } },
            { "大きさ", "うにゅう", {} },
            { "透明度", "うにゅう", {} },
            { "大きさ", "まゆら", { "80" } },
            { "透明度", "まゆら", {} },
            { "重ね順", "さくら", {} },
        })

        local act2 = new_act()
        CUE.push_actor_state(act2, { "うにゅう" })
        got = {}
        for _, t in ipairs(cues(act2)) do got[#got + 1] = { t.def.name, t.target, t.args } end
        expect(got):toEqual({
            { "位置", "うにゅう", { "10", "20" } },
            { "大きさ", "うにゅう", {} },
            { "透明度", "うにゅう", {} },
            { "重ね順", "うにゅう", { "5" } },
        })
        fresh()
    end)
end)
