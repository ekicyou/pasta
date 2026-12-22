--- @module pasta.shiori.act
--- SHIORI専用アクションオブジェクトモジュール
---
--- pasta.actを継承し、build()をオーバーライドしてさくらスクリプト文字列を生成する。
--- サーフェス切り替え、待機、改行、クリア等は親クラスから継承。

local ACT = require("pasta.act")
local BUILDER = require("pasta.shiori.sakura_builder")
local CALLBACK = require("pasta.shiori.event.callback")
local CHOICE_TIMEOUT = require("pasta.choice_timeout")
local CLOCK = require("pasta.shiori.clock")
local CONFIG = require("pasta.config")
local CUE = require("pasta.cue")
local CUE_RENDER = require("pasta.shiori.cue_render")
local CUE_STATE = require("pasta.cue_state")
local PILLAR = require("pasta.pillar")
local FRAME = require("pasta.play_frame")
local STORE = require("pasta.store")
local TAG = require("pasta.shiori.tag")

--- @class ShioriAct : Act SHIORI専用アクションオブジェクト
--- @field _spot_newlines number スポット切り替え時の改行数（デフォルト1.5）
--- @field _choice_newlines number 字の後の選択肢の前の改行幅（デフォルト1.5）
--- @field _after_choice_newlines number 選択肢の後の改行幅（デフォルト1.0）
--- @field _line_newlines number 同じ話し手の行の頭の改行幅（デフォルト0.0）
--- @field req ShioriRequest|nil SHIORIリクエストオブジェクト（読み取り専用として扱うこと）
--- @field _spoke boolean|nil この再開の間に組み立てた出力に台詞があったか（nil は組み立てていない、false は組み立てて台詞なし）
--- @field _on_speech (fun(act: table): table[]|nil)|nil 台詞を見つけたときに呼ぶ中断の流し方（割り込みのときだけ掛かる）
--- @field _interrupted boolean|nil この再開で中断の台詞を反応の代わりに出したか
--- @field cue_instant boolean|nil false なら組み立てで瞬間の命令を出さない（nil は出す）
--- @field _resume_req ShioriRequest|nil このシーンを最後に再開した要求（チェイントークの区切り・コールバックの応答・時間切れ）。get_property の期限の数え始め
local SHIORI_ACT = {}

--- SHIORI_ACT実装メタテーブル
local SHIORI_ACT_IMPL = {}

setmetatable(SHIORI_ACT_IMPL, { __index = ACT.IMPL })

function SHIORI_ACT_IMPL.__index(self, key)
    local method = rawget(SHIORI_ACT_IMPL, key)
    if method then return method end

    return ACT.IMPL.__index(self, key)
end

--- 継承用に実装メタテーブルを公開
SHIORI_ACT.IMPL = SHIORI_ACT_IMPL

--- 新規ShioriActを作成
--- @param actors table<string, Actor> 登録アクター
--- @param req ShioriRequest|nil SHIORIリクエストオブジェクト（任意）
--- @return ShioriAct アクションオブジェクト
---
--- req は SHIORI リクエストの情報を保持するテーブルです。
--- イベントハンドラ内で `act.req` を通じてリクエスト情報にアクセスできます。
--- **注意**: act.req は読み取り専用として扱ってください。変更は未定義動作となります。
function SHIORI_ACT.new(actors, req)
    local base = ACT.new(actors)
    base._spot_newlines = CONFIG.get("ghost", "spot_newlines", 1.5)
    base._choice_newlines = CONFIG.get("ghost", "choice_newlines", 1.5)
    base._after_choice_newlines = CONFIG.get("ghost", "after_choice_newlines", 1.0)
    -- アクターごとの値は読まない
    base._line_newlines = CONFIG.get("ghost", "line_newlines", 0.0)
    base.req = req
    return setmetatable(base, SHIORI_ACT_IMPL)
end

--- 演劇と設定の 1 本ではパラレルの印を消す（既読スキップでは区間を最後の表情だけに）
local function frame_tokens(frame, token)
    if frame and frame.mode ~= "トーク" then
        return FRAME.strip_parallel(token, frame.form ~= "normal")
    end
    return token
end

--- 台詞を出した 1 本か。区切りの間は字の無いアクション行（表情だけ）も数える
local function speaks(unit, token)
    if token ~= nil and unit and unit.mode ~= "トーク" then return unit.action ~= false end
    return token ~= nil and BUILDER.speaks(token)
end

--- 値を引き継ぐ選択肢のトークンとリンクの欄を、出てきた順に集める
local function choice_tokens(groups)
    local out = {}
    for _, token in ipairs(groups) do
        for _, inner in ipairs(token.type == "actor" and token.tokens or {}) do
            if inner.type == "choice" then out[#out + 1] = inner end
            for _, link in ipairs(inner.links or {}) do out[#out + 1] = link end
        end
    end
    return out
end

--- 確定は要求の出口で、返した応答に入った物だけ
local function stage_exits(script, silent, cue_ctx, token)
    if script then
        CUE_STATE.stage(script, cue_ctx.pending)
        CHOICE_TIMEOUT.stage(script, BUILDER.last_choice_timeout(token), choice_tokens(token))
    elseif silent and next(cue_ctx.pending) then
        -- タグを出さない値（声の音量）は画面と合わせる物が無いので、何も返さない応答でも確定する
        CUE_STATE.stage("", cue_ctx.pending)
    end
end

--- build()オーバーライド: さくらスクリプト生成
--- 親のbuild()でトークン取得＆リセット後、sakura_builderで変換
--- @param self ShioriAct アクションオブジェクト
--- @return string|nil さくらスクリプト文字列、またはnil（トークン0件時・出さなかったト書きだけの時）
function SHIORI_ACT_IMPL.build(self)
    if self._play_seek then
        ACT.IMPL.build(self)
        self._play_unit, self._play_tokens, self.cue_marks = nil, nil, nil
        return nil
    end
    local mark = PILLAR.mark()
    -- 出し直しは組み立て済みのトークン列をそのまま組み直す
    local token = self._play_tokens or ACT.IMPL.build(self)
    self._play_tokens = nil
    local config = {
        spot_newlines = self._spot_newlines,
        choice_newlines = self._choice_newlines,
        after_choice_newlines = self._after_choice_newlines,
        line_newlines = self._line_newlines,
    }
    -- 台詞の印: 同じ再開の中では一度立てたら落とさない
    local spoke = speaks(self._play_unit, token)
    self._spoke = self._spoke or spoke

    -- 割り込みが台詞を出すなら、中断のトークン列と、その 1 本の印と枠の元に差し替える（割り込んだ側の印は捨てる）
    local on_speech = self._on_speech
    if spoke and on_speech then
        -- 呼ぶ前に外す: 中断のシーンの組み立てから入れ子に呼ばせない
        self._on_speech = nil
        local head, head_marks, head_unit = on_speech(self)
        if head then
            token = head
            self._interrupted = true
            self.cue_marks = head_marks
            self._play_unit = head_unit or self._play_unit
        end
    end

    -- 柱のクリック待ちは素の組み立ての中で印を立てるので、枠も印も組み立ての後で読む
    local frame = FRAME.open(self, config, token)
    local marks = self.cue_marks
    self.cue_marks = nil

    if token == nil then
        return CUE.finish_built(self, nil, marks)
    end

    token = frame_tokens(frame, token)

    local cue_ctx = CUE_RENDER.new({ instant = self.cue_instant ~= false and config.cue_instant ~= false })
    config.cue = cue_ctx
    -- STORE.appearance が nil（旧ストア）ならビルダーがビルドローカル状態を使う
    local script = BUILDER.build(token, config, STORE.actor_spots, STORE.appearance)
    local silent = cue_ctx.cue_only and cue_ctx.cue_seen and not cue_ctx.emitted
    if silent then
        script = nil
    end

    script = CUE.finish_built(self, script, marks)
    script = FRAME.close(self, frame, script)
    require("pasta.play").stage(self, frame, script)
    PILLAR.stage(self, script, mark)
    stage_exits(script, silent, cue_ctx, token)
    return script
end

-- ============================================================================
-- 日時転記機能
-- ============================================================================

--- 曜日変換テーブル（wday 0-6 → 日本語/英語曜日名）
local WEEKDAYS_JA = { "日曜日", "月曜日", "火曜日", "水曜日", "木曜日", "金曜日", "土曜日" }
local WEEKDAYS_EN = { "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday" }

--- 季節テーブル（month 1-12 → 気象の区分）
local SEASONS_JA = { "冬", "冬", "春", "春", "春", "夏", "夏", "夏", "秋", "秋", "秋", "冬" }

--- 五節句テーブル（month*100+day → 名前）。ほかの日は「なし」（空だと「節句_」の前方一致で全節句が候補になる）
local SEKKU_JA = { [107] = "人日", [303] = "上巳", [505] = "端午", [707] = "七夕", [909] = "重陽" }

--- 祝日・行事を var へ転記（Rust の @pasta_calendar。呼び出しごとに取る。無ければ何もしない）
local function transfer_calendar_vars(var, date)
    local ok, CAL = pcall(require, "@pasta_calendar")
    if ok and date.year and date.month and date.day then
        var["祝日"] = CAL.holiday(date.year, date.month, date.day) or "なし"
        var["行事"] = CAL.event(date.year, date.month, date.day) or "なし"
    end
end

--- 12時間制変換
--- @param hour number 24時間制の時 (0-23)
--- @return string 午前/午後付き12時間制文字列
local function to_12hour_format(hour)
    if hour == 0 then
        return "深夜0時"
    elseif hour >= 1 and hour <= 11 then
        return string.format("午前%d時", hour)
    elseif hour == 12 then
        return "正午"
    else
        return string.format("午後%d時", hour - 12)
    end
end

--- 英語フィールド（数値型）の転記対象
--- 転記対象外: unix, ns, yday, ordinal, num_days_from_sunday
local DATE_NUM_FIELDS = { "year", "month", "day", "hour", "min", "sec", "wday" }

--- 日本語変数マッピング（文字列型）: { dateフィールド名, 単位サフィックス＝変数名 }
local DATE_JA_FIELDS = {
    { "year",  "年" },
    { "month", "月" },
    { "day",   "日" },
    { "hour",  "時" },
    { "min",   "分" },
    { "sec",   "秒" },
}

--- 日時フィールドを req.date から var へ転記
--- @param self ShioriAct アクションオブジェクト
--- @return ShioriAct self メソッドチェーン用
function SHIORI_ACT_IMPL.transfer_date_to_var(self)
    if not self.req or not self.req.date then
        return self
    end

    -- 仮想時刻のずれがあれば仮想の日付（ずれ 0 なら req.date そのもの）
    local date = CLOCK.date(self.req)

    for _, f in ipairs(DATE_NUM_FIELDS) do
        if date[f] then self.var[f] = date[f] end
    end

    -- 日本語変数マッピング（文字列型: 値＋単位サフィックス。例: 年=「2026年」）
    for _, m in ipairs(DATE_JA_FIELDS) do
        local f, suffix = m[1], m[2]
        if date[f] then self.var[suffix] = string.format("%d%s", date[f], suffix) end
    end

    if date.wday then
        self.var["曜日"] = WEEKDAYS_JA[date.wday + 1]
        self.var.week = WEEKDAYS_EN[date.wday + 1]
    end

    if date.hour then
        self.var["時１２"] = to_12hour_format(date.hour)
    end

    if date.month then
        self.var["季節"] = SEASONS_JA[date.month]
        if date.day then
            self.var["節句"] = SEKKU_JA[date.month * 100 + date.day] or "なし"
        end
    end

    transfer_calendar_vars(self.var, date)

    return self
end

-- ============================================================================
-- リクエスト転記機能
-- ============================================================================

--- 全角数字テーブル（0-9 → ０-９）
local FULLWIDTH_DIGITS = { "０", "１", "２", "３", "４", "５", "６", "７", "８", "９" }

--- リクエストフィールドを req から var へ転記
--- reference[0]〜[9] を全角キー（ｒ０〜ｒ９）と半角キー（r0〜r9）に転記し、
--- req.id / req.base_id を req_id / req_base_id に転記する。
--- @param self ShioriAct アクションオブジェクト
--- @return ShioriAct self メソッドチェーン用
function SHIORI_ACT_IMPL.transfer_req_to_var(self)
    if not self.req then
        return self
    end

    local ref = self.req.reference
    if ref then
        for i = 0, 9 do
            local val = ref[i]
            if val ~= nil then
                self.var["ｒ" .. FULLWIDTH_DIGITS[i + 1]] = val
                self.var["r" .. i] = val
            end
        end
    end

    if self.req.id then
        self.var.req_id = self.req.id
    end
    if self.req.base_id then
        self.var.req_base_id = self.req.base_id
    end

    return self
end

--- 選択肢を出したシーンのローカル変数を act に入れる（Reference・イベント名・日時は今の要求の値にする）。
--- act のメソッドにしない（メソッドは辞書の ＞名前 で呼べてしまう）
--- @param act ShioriAct アクションオブジェクト
--- @param var table 選択肢を出した時のローカル変数の写し
function SHIORI_ACT.carry_var(act, var)
    for k, v in pairs(var) do act.var[k] = v end
    for i = 0, 9 do
        act.var["ｒ" .. FULLWIDTH_DIGITS[i + 1]] = nil
        act.var["r" .. i] = nil
    end
    act.var.req_id, act.var.req_base_id = nil, nil
    SHIORI_ACT_IMPL.transfer_req_to_var(act)
    SHIORI_ACT_IMPL.transfer_date_to_var(act)
end

-- ============================================================================
-- SSPプロパティ書き込み
-- ============================================================================

--- SSPプロパティ書き込みタグ（\![set,property,name,value]）を蓄積
--- @param self ShioriAct アクションオブジェクト
--- @param name string プロパティ名（nil・空文字列は不可）
--- @param value any プロパティ値（nil の場合は "" として扱う）
--- @return ShioriAct self メソッドチェーン用
function SHIORI_ACT_IMPL.set_property(self, name, value)
    if name == nil or name == "" then
        error("set_property: name must not be nil or empty")
    end
    if value == nil then
        value = ""
    else
        value = tostring(value)
    end
    local escaped_name = TAG.arg(name)
    local escaped_value = TAG.arg(value)
    local tag = "\\![set,property," .. escaped_name .. "," .. escaped_value .. "]"
    table.insert(self.token, { type = "raw_script", text = tag })
    return self
end

--- get_property の第1引数を names 配列へ正規化し、各名前を検証する
--- @param name_or_names string|string[] プロパティ名または名前の配列
--- @return string[] names 正規化済み配列
--- @return number n 名前数
local function normalize_property_names(name_or_names)
    local names
    if type(name_or_names) == "string" then
        names = { name_or_names }
    elseif type(name_or_names) == "table" then
        names = name_or_names
    else
        error("get_property: first argument must be a property name (string) or array of names (table)")
    end
    local n = #names
    if n == 0 then error("get_property: at least one property name required") end
    for i = 1, n do
        local name = names[i]
        if name == nil or name == "" then
            error("get_property: name must not be nil or empty")
        end
    end
    return names, n
end

--- get_property の待ちの数え始め（なめらかな時計。req.date が無ければ OS の時計）
--- このシーンを最後に再開した要求（無ければ元の要求）の時刻から数える
--- @param self ShioriAct
--- @return number
local function wait_start(self)
    local req = self._resume_req or self.req
    return (req and CLOCK.steady(req)) or os.time()
end

--- SSPプロパティ読み取りタグ（\![get,property,{id},{names...}]）を蓄積し、yield で値を受け取る
--- @param self ShioriAct アクションオブジェクト
--- @param name_or_names string|string[] プロパティ名または名前の配列
--- @param timeout number|nil タイムアウト秒数（デフォルト 5）
--- @param timeout_message string|nil タイムアウト時のエラーメッセージ
--- @return any ... プロパティ値（多値返却）
function SHIORI_ACT_IMPL.get_property(self, name_or_names, timeout, timeout_message)
    local names, n = normalize_property_names(name_or_names)
    local co, is_main = coroutine.running()
    if is_main or co == nil then
        error("get_property: must be called inside a scene coroutine")
    end

    timeout = timeout or 5
    if timeout_message == nil then
        timeout_message = "callback timeout: get_property"
    end

    local event_id = CALLBACK.next_event_id()
    CALLBACK.stage_pending(event_id, wait_start(self) + timeout, timeout_message)

    local saved_tokens = self.token
    self.token = {}

    local parts = { "\\![get,property," .. event_id }
    for i = 1, n do
        parts[#parts + 1] = TAG.arg(names[i])
    end
    local tag = table.concat(parts, ",") .. "]"
    table.insert(self.token, { type = "raw_script", text = tag })

    -- by: 再開した要求（コールバックの応答・時間切れの掃引）。続けて呼ぶ期限はその時点から数える
    local refs, reason, by = coroutine.yield(self:build())
    if by then
        self._resume_req = by
    end

    -- トークンバッファ復元（成功・失敗いずれの経路でも）
    self.token = saved_tokens

    if reason then
        error(reason)
    end
    -- refs == nil（タイムアウト静黙経路）は空テーブル扱い
    refs = refs or {}
    local out = {}
    for i = 1, n do
        local v = refs[i]
        out[i] = (v == nil or v == "") and nil or v
    end
    return table.unpack(out, 1, n)
end

return SHIORI_ACT
