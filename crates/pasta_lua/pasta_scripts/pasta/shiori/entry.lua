--- @module pasta.shiori.entry
--- SHIORI/3.0 プロトコル エントリーポイント
---
--- グローバル SHIORI テーブルを定義し、load/request/unload 関数を提供します。
--- これらの関数は PastaShiori (Rust) から呼び出され、SHIORI プロトコルイベントを処理します。
---
--- イベント処理は EVENT モジュールに委譲され、リクエストIDに基づいて
--- 登録されたハンドラにディスパッチされます。

local EVENT = require "pasta.shiori.event"
local RES = require "pasta.shiori.res"
local STOP = require "pasta.shiori.stop"
local FAILURE = require "pasta.failure"
local CUE_STATE = require "pasta.cue_state"
local PILLAR = require "pasta.pillar"
local CHOICE_TIMEOUT = require "pasta.choice_timeout"

local GLOBAL = require("pasta.builtin").definer(require("pasta.global"))

function GLOBAL.close_ghost(act, ms)
    if type(ms) == "number" and ms >= 1 then
        act:wait(ms)
    end
    act:raw_script([=[\-]=])
    -- 1 行ずつの走り方でも、書いた行の 1 本の末尾で閉じる印（PLAY の区切りが見る）
    act.token[#act.token].close = true
end

-- 非ASCII識別子のドット記法は LuaJIT 拡張のため、標準 Lua パーサー
-- （luacheck）互換の等価なブラケット記法で定義する
GLOBAL["ゴースト終了"] = GLOBAL.close_ghost

--- 自動トークを止める。出力を積まない。止めていても何もしない（数えない）。
--- @param act ShioriAct|nil 使わない（Call の呼び方に合わせて受け取るだけ）
function GLOBAL.pause_auto_talk(act)
    require("pasta.store").auto_talk_paused = true
end

GLOBAL["自動トーク停止"] = GLOBAL.pause_auto_talk

--- 止めていれば解き、ディスパッチャの時計を決め直す。止めていなければ何もしない。
--- @param act ShioriAct|nil 時刻（act.req.date）が取れれば決め直しに使う
function GLOBAL.resume_auto_talk(act)
    local STORE = require("pasta.store")
    if not STORE.auto_talk_paused then
        return
    end
    STORE.auto_talk_paused = false
    require("pasta.shiori.event.virtual_dispatcher").restart_timers(act)
end

GLOBAL["自動トーク再開"] = GLOBAL.resume_auto_talk

SHIORI = SHIORI or {}

--- xpcall用エラーハンドラ
--- @param err any エラーオブジェクト
--- @return string|table|nil エラーメッセージの最初の行（FAILURE.raise の記録は文字列にせずそのまま）
local function error_handler(err)
    if type(err) == "string" then
        return err:match("^[^\n]+")
    end
    if FAILURE.is_raised(err) then return err end
    return nil
end

--- SHIORI load イベントを処理
--- ベースウェアによって SHIORI DLL がロードされた時に呼び出されます。
---
--- @param hinst integer DLL インスタンスハンドル（FFI 経路では常に 0）
--- @param load_dir string ロードディレクトリパス (ghost/master/)
--- @return boolean success 常に true
function SHIORI.load(hinst, load_dir)
    return true
end

--- SHIORI/3.0 リクエストを処理
--- ベースウェアからの各 SHIORI リクエストに対して呼び出されます。
---
--- イベントベースのディスパッチのため EVENT.fire() に委譲します。
--- req テーブルは Rust 側でパース済みで、以下のフィールドを含みます:
---
--- @param req table パース済み SHIORI リクエストテーブル
--- @field req.id string イベントID（例: "OnBoot", "OnSecondChange"）
--- @field req.method string メソッド（"get" または "notify"）
--- @field req.version integer プロトコルバージョン（SHIORI/3.0 は 30）
--- @field req.charset string 文字エンコーディング（例: "UTF-8"）
--- @field req.sender string 送信者識別子
--- @field req.reference table Reference 値の配列（0始まりインデックス）
--- @field req.dic table カスタムヘッダーの辞書
--- @return string SHIORI/3.0 形式のレスポンス
function SHIORI.request(req)
    -- 前の要求の控えを持ち越さない
    STOP.clear()
    local ok, result = xpcall(function()
        return EVENT.fire(req)
    end, error_handler)

    local response = result
    if not ok then
        -- 表記を出すなら表記付きの応答、出さない（設定・On で始まらない ID・組み立ての失敗）なら今の 500
        local reason = FAILURE.is_raised(result) and tostring(result) or result
        response = STOP.response({
            reason = reason,
            hold = STOP.take(),
            handler = STOP.take_handler(),
            err = result,
            fallback = req.id,
            warning = true,
            shown = type(req.id) == "string" and req.id:sub(1, 2) == "On",
        }) or RES.err(reason)
    end
    CUE_STATE.commit_returned(req, response)
    PILLAR.commit_returned(req, response)
    require("pasta.play").commit_returned(req, response)
    CHOICE_TIMEOUT.commit_returned(req, response)
    return response
end

--- SHIORI unload イベントを処理
--- ベースウェアによって SHIORI DLL がアンロードされる時に呼び出されます。
---
--- 何もしない（永続化データの保存は、Rust 側がランタイムを破棄するときに行う）。
function SHIORI.unload()
end

return SHIORI
