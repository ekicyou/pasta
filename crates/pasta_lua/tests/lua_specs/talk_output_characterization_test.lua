-- 柱を書かない辞書のトークの出力を、今の応答の字のまま固める特性化テスト
local describe = require("lua_test.test").describe
local test = require("lua_test.test").test
local expect = require("lua_test.test").expect

-- 既定のハンドラを読み直すため、依存閉包を整合した同一インスタンス集合として一括新規ロードする
local RELOAD = {
    "pasta.shiori.entry",
    "pasta.shiori.event",
    "pasta.shiori.event.register",
    "pasta.shiori.event.callback",
    "pasta.shiori.event.boot",
    "pasta.shiori.event.choice_select",
    "pasta.shiori.event.choice_timeout",
    "pasta.shiori.event.second_change",
    "pasta.shiori.event.sys_resume",
    "pasta.shiori.event.mouse",
    "pasta.shiori.event.scene_play",
    "pasta.shiori.event.external_control",
    "pasta.shiori.event.virtual_dispatcher",
    "pasta.shiori.res",
    "pasta.shiori.stop",
    "pasta.shiori.act",
    "pasta.shiori.sakura_builder",
    "pasta.act",
    "pasta.actor",
    "pasta.scene",
    "pasta.word",
    "pasta.global",
    "pasta.store",
    "pasta.config",
    "pasta.save",
}
for _, name in ipairs(RELOAD) do
    package.loaded[name] = nil
end

local ENTRY = require("pasta.shiori.entry")
local CALLBACK = require("pasta.shiori.event.callback")
local DISPATCHER = require("pasta.shiori.event.virtual_dispatcher")
local MOUSE = require("pasta.shiori.event.mouse")
local CLOCK = require("pasta.shiori.clock")
local CHOICE_TIMEOUT = require("pasta.choice_timeout")
local SCENE = require("pasta.scene")
local STORE = require("pasta.store")
local SAVE = require("pasta.save")
local PILLAR = require("pasta.pillar")
local PLAY = require("pasta.play")

local PREFIX = "tkc_"

--- 書いた名前 → 登録名（大域）。シーンを作るたびに足す
local names = {}

--- 書いた名前で引く @pasta_search の代役（大域だけ。ローカルの探し方では見つからない）
local SEARCH = {
    search_scene_exact = function(_, name, scope)
        if scope == nil and names[name] then return names[name], "__start__" end
        return nil
    end,
    search_scene = function(_, name, scope)
        if scope == nil and names[name] then return names[name], "__start__" end
        return nil
    end,
}

--- 生成コードと同じ形で大域シーンを作る（柱は書かない）
--- @param written string 書いた名前
--- @param body fun(act: table) 本文
local function scene(written, body)
    local global = PREFIX .. written .. "_1"
    local SCN = SCENE.create_global_table(global)
    SCENE.register(global, "__start__", function(act, ...)
        act:init_scene(SCN, written, nil, "__start__", { ... }, nil)
        act:clear_spot()
        act:set_spot("さくら", 0)
        act:set_spot("うにゅう", 1)
        return body(act)
    end)
    names[written] = global
end

--- アクション行を 1 本積む
local function say(act, actor, text)
    act:line()
    act:actor_proxy(actor):talk(text)
end

local function reset_state()
    STORE.reset()
    CALLBACK.reset()
    DISPATCHER._reset()
    MOUSE._reset()
    CLOCK._reset()
    PILLAR._reset()
    PLAY._register()
    CHOICE_TIMEOUT.take()
    STORE.actors = {
        ["さくら"] = { name = "さくら", spot = 0 },
        ["うにゅう"] = { name = "うにゅう", spot = 1 },
    }
    SAVE.pasta_talk_interval_min = nil
    SAVE.pasta_talk_interval_max = nil
    names = {}
end

--- 状態を空にし、@pasta_search を代役にして fn を走らせ、必ず元に戻す
local function with_env(fn)
    local saved = package.loaded["@pasta_search"]
    package.loaded["@pasta_search"] = SEARCH
    reset_state()
    local ok, err = pcall(fn)
    reset_state()
    package.loaded["@pasta_search"] = saved
    if not ok then error(err, 0) end
end

--- 時計の上書き（X-Pasta-Time）を付けた日付を作る
local function date_at(unix, hour, ns)
    return {
        unix = unix, year = 2026, month = 12, day = 8, hour = hour or 15, min = 0, sec = 0,
        wday = 2, ns = ns or 0,
    }
end

--- イベントを SHIORI.request で送り、応答の全文を返す
--- @param id string
--- @param opts table|nil reference / date / status
local function request(id, opts)
    opts = opts or {}
    return ENTRY.request({
        id = id, method = "get", version = 30, reference = opts.reference or {},
        security_level = "local", status = opts.status,
        date = opts.date, dic = { ["X-Pasta-Time"] = "1" },
    })
end

--- Value の値だけの 200 の応答
local function ok_value(value)
    return "SHIORI/3.0 200 OK\r\nCharset: UTF-8\r\nSender: Pasta\r\nSecurityLevel: local\r\nValue: "
        .. value .. "\r\n\r\n"
end

local NO_CONTENT = "SHIORI/3.0 204 No Content\r\nCharset: UTF-8\r\nSender: Pasta\r\nSecurityLevel: local\r\n\r\n"

--- 正時から 100 秒の時刻（ランダムトークが時報の猶予に掛からない）
local BASE = 1000000000 - (1000000000 % 3600) + 100

--- ランダムトークの間隔を 10 秒にし、最初の秒の合図で時計を決める
local function start_clock(at)
    SAVE.pasta_talk_interval_min = 10
    SAVE.pasta_talk_interval_max = 10
    expect(request("OnSecondChange", { date = date_at(at) })):toBe(NO_CONTENT)
end

--- 時計を決めた後、n 回目のランダムトークの時刻の秒の合図を送る
local function talk_tick(at, n)
    return request("OnSecondChange", { date = date_at(at + 10 * n) })
end

--- 前半と後半を ＞チェイントーク で区切ったランダムトーク
local function chain_dic()
    scene("OnTalk", function(act)
        say(act, "さくら", "前半です。")
        say(act, "うにゅう", "ほんで？")
        act:call(act.current_scene.__global_name__, "チェイントーク", {})
        say(act, "さくら", "後半です。")
    end)
end

describe("トークの出力の特性化 - イベント", function()
    test("イベント名のシーンは、2 人の台詞を今の字のまま返す", function()
        with_env(function()
            scene("OnTkcEvent", function(act)
                say(act, "さくら", "こんにちは、今日もいい天気だね。")
                say(act, "うにゅう", "せやな‥‥ほんまに。")
                say(act, "さくら", "うん！")
            end)
            expect(request("OnTkcEvent")):toBe(ok_value("\\p[0]こんにちは、今日もいい天気だね。\\p[1]せやな‥‥ほんまに。\\p[0]\\n[150]うん！\\e"))
        end)
    end)
end)

describe("トークの出力の特性化 - ランダムトークとチェイントーク", function()
    test("ランダムトークは秒の合図で 1 本返す", function()
        with_env(function()
            scene("OnTalk", function(act)
                say(act, "さくら", "ランダムトークだよ。")
                say(act, "うにゅう", "ふーん。")
            end)
            start_clock(BASE)
            expect(talk_tick(BASE, 1)):toBe(ok_value("\\p[0]ランダムトークだよ。\\p[1]ふーん。\\e"))
        end)
    end)

    test("チェイントークは前半を返し、次のランダムトークの時刻に後半を返す", function()
        with_env(function()
            chain_dic()
            start_clock(BASE)
            expect(talk_tick(BASE, 1)):toBe(ok_value("\\p[0]前半です。\\p[1]ほんで？\\e"))
            expect(type(STORE.co_scene)):toBe("thread")
            expect(talk_tick(BASE, 2)):toBe(ok_value("\\p[0]後半です。\\e"))
            expect(STORE.co_scene):toBeNil()
        end)
    end)

    test("待っている続きに台詞のあるイベントが割り込むと、＊チェイントーク中断の台詞に差し替えて続きを捨てる", function()
        with_env(function()
            chain_dic()
            scene("チェイントーク中断", function(act)
                say(act, "さくら", "あ、話の途中だったのに。")
            end)
            scene("OnTkcInterrupt", function(act)
                say(act, "うにゅう", "割り込みや。")
            end)
            start_clock(BASE)
            expect(talk_tick(BASE, 1)):toBe(ok_value("\\p[0]前半です。\\p[1]ほんで？\\e"))
            expect(request("OnTkcInterrupt")):toBe(ok_value("\\p[0]あ、話の途中だったのに。\\e"))
            expect(STORE.co_scene):toBeNil()
            expect(talk_tick(BASE, 2)):toBe(ok_value("\\p[0]前半です。\\p[1]ほんで？\\e"))
        end)
    end)
end)

describe("トークの出力の特性化 - 時報", function()
    test("正時を過ぎた秒の合図で、時報の時のシーンを返す", function()
        with_env(function()
            scene("時報15", function(act)
                say(act, "さくら", "３時になったよ。")
                say(act, "うにゅう", "おやつの時間やな。")
            end)
            local hour = BASE - 100 + 3600
            start_clock(hour - 5)
            expect(request("OnSecondChange", { date = date_at(hour, 15) }))
                :toBe(ok_value("\\p[0]３時になったよ。\\p[1]おやつの時間やな。\\e"))
        end)
    end)
end)

describe("トークの出力の特性化 - つつきと撫での近道", function()
    test("つつきは部位の近道のシーンを返す", function()
        with_env(function()
            scene("つっつき反応Head", function(act)
                say(act, "さくら", "頭をつつかないで。")
            end)
            expect(request("OnMouseDoubleClick", {
                reference = { [3] = "0", [4] = "Head" }, date = date_at(BASE),
            })):toBe(ok_value("\\p[0]頭をつつかないで。\\e"))
        end)
    end)

    test("撫では 2 秒続いた移動で部位の近道のシーンを返す", function()
        with_env(function()
            scene("さわり反応Head", function(act)
                say(act, "さくら", "えへへ、くすぐったい。")
            end)
            local function move(at)
                return request("OnMouseMove", {
                    reference = { [3] = "0", [4] = "Head" }, date = date_at(at),
                })
            end
            expect(move(BASE)):toBe(NO_CONTENT)
            expect(move(BASE + 1)):toBe(NO_CONTENT)
            expect(move(BASE + 2)):toBe(ok_value("\\p[0]えへへ、くすぐったい。\\e"))
        end)
    end)
end)

describe("トークの出力の特性化 - 選択肢と時間切れ", function()
    local function choice_dic()
        scene("OnTkcChoice", function(act)
            say(act, "さくら", "どっちにする？")
            act:line()
            act:choice("右へ", "右に行く")
            act:line()
            act:choice("左へ", "左に行く")
            act:choice_timeout(5000, "迷った")
        end)
        scene("右へ", function(act)
            say(act, "さくら", "右に行こう。")
        end)
        scene("迷った", function(act)
            say(act, "うにゅう", "はよ決めや。")
        end)
    end

    test("選択肢は時間切れ付きの選択肢のスクリプトを返す", function()
        with_env(function()
            choice_dic()
            expect(request("OnTkcChoice")):toBe(ok_value("\\p[0]どっちにする？\\n[150]"
                .. "\\![*]\\q[右に行く,右へ,tkc_OnTkcChoice_1]\\n"
                .. "\\![*]\\q[左に行く,左へ,tkc_OnTkcChoice_1]"
                .. "\\![set,choicetimeout,5000]\\e"))
        end)
    end)

    test("選んだ選択肢の飛び先のシーンを返す", function()
        with_env(function()
            choice_dic()
            request("OnTkcChoice")
            expect(request("OnChoiceSelectEx", {
                reference = { [0] = "右に行く", [1] = "右へ", [2] = names["OnTkcChoice"] },
            })):toBe(ok_value("\\p[0]右に行こう。\\e"))
        end)
    end)

    test("時間切れは時間切れの飛び先のシーンを返す", function()
        with_env(function()
            choice_dic()
            request("OnTkcChoice")
            expect(request("OnChoiceTimeout")):toBe(ok_value("\\p[1]はよ決めや。\\e"))
        end)
    end)
end)

describe("トークの出力の特性化 - ！クリック待ち", function()
    test("！クリック待ち は字を足さず、台詞だけを返す", function()
        with_env(function()
            scene("OnTkcNext", function(act)
                say(act, "さくら", "少し待ってね。")
                act:cue("クリック待ち", nil, { n = 1, 3000 })
                say(act, "さくら", "続きだよ。")
            end)
            expect(request("OnTkcNext")):toBe(ok_value("\\p[0]少し待ってね。続きだよ。\\e"))
        end)
    end)
end)
