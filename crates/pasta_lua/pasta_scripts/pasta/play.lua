--- @module pasta.play
--- 走り方（トーク・演劇・設定）を柱から受け取り、再生の状態を持つ

---@alias PlayMode "トーク"|"演劇"|"設定"

---@class PlayHere
---@field global string        グローバルシーンの登録名
---@field local_key string     ローカルの登録名（グローバル自身は "__start__"）
---@field scene_name string    書いた名前
---@field local_scene_name string|nil

local PLAY = {}

-- 読み直したモジュールを使うよう、呼ぶたびに引く
local function store() return require("pasta.store") end

PLAY.MODE = { TALK = "トーク", STAGE = "演劇", SETTING = "設定" }

local MODE_KEYS = { ["再生モード"] = true, play_mode = true }

local seek_receivers = {}
local stage_start_receivers = {}

-- 階層（ファイル属性を含むグローバル → ローカル）で最後に宣言された再生モード
local function declared_mode(global, local_key)
    local by_local = store().scene_attrs[global] or {}
    local mode
    local keys = { "__start__" }
    if local_key ~= "__start__" then keys[2] = local_key end
    for _, key in ipairs(keys) do
        for _, item in ipairs(by_local[key] or {}) do
            if item.op == nil and MODE_KEYS[item.key] then mode = item.value end
        end
    end
    return mode
end

--- 区切る act に印を付ける（EVENT.drive と中断の act から）
---@param act table
function PLAY.drive(act)
    act._play_driven = true
    act._play_mode = act._play_mode or store().play.mode
end

local function stepping_mode(mode)
    return mode ~= nil and mode ~= PLAY.MODE.TALK
end

--- 区切る act で、走り方（か、まだ返していない 1 本の走り方）が演劇か設定か
---@param act table
---@return boolean
function PLAY.stepping(act)
    if act._play_driven ~= true then return false end
    local p = act._play_pending
    return stepping_mode(act._play_mode) or (p ~= nil and p.buf == act.token and stepping_mode(p.mode))
end

--- 確定した走り方が演劇か設定か（門と探し方が見る）
---@return boolean
function PLAY.stepping_now()
    return store().play.mode ~= PLAY.MODE.TALK
end

--- 柱の着いた時の知らせの受け手（PILLAR.on_arrive に登録する）
---@param notice table PILLAR の知らせ（phase・global・local_key・scene_name・local_scene_name・act）
function PLAY.on_mode_arrive(notice)
    local act = notice.act
    if notice.phase ~= "仮" or type(act) ~= "table" then return end
    local local_key = notice.local_key or "__start__"
    local mode = declared_mode(notice.global, local_key)
    if mode ~= nil then act._play_mode = mode end
    act._play_here = {
        global = notice.global,
        local_key = local_key,
        scene_name = notice.scene_name,
        local_scene_name = notice.local_scene_name,
    }
    act._play_line = 0
end

local function frame() return require("pasta.play_frame") end

local CONTENT = {
    talk = true, sakura_script = true, choice = true, choice_timeout = true,
    surface = true, wait = true, newline = true, clear = true,
}

-- 列の最後の中身のトークンの位置（無ければ 0）。後ろのト書き・スポット・アクター無しの生の字は中身でない
local function last_content(tokens)
    for i = #tokens, 1, -1 do
        local t = tokens[i]
        if CONTENT[t.type] or (t.type == "raw_script" and t.actor ~= nil) then return i end
    end
    return 0
end

local function replay(entries, offset)
    if #entries == 0 then return nil end
    local marks = {}
    for i, e in ipairs(entries) do
        local m = { at = e.at - offset, ms = e.ms }
        marks[i] = m
        if m.ms then
            marks.next_ms, marks.next_ms_at = m.ms, m.at
        else
            marks.click_only = true
        end
    end
    return marks
end

-- ！クリック待ち の印を、打った位置が k までの前と、後ろ（位置を k だけ前へずらす）に分ける
local function split_marks(marks, k)
    if marks == nil or #marks == 0 then return marks, nil end
    local front, rear = {}, {}
    for _, e in ipairs(marks) do
        if e.at > k then rear[#rear + 1] = e else front[#front + 1] = e end
    end
    return replay(front, 0), replay(rear, k)
end

local function unit_of(p, kind, action)
    return { mode = p.mode, here = p.here, line = p.line, kind = kind, action = action }
end

local function build_unit(act, unit)
    act._play_unit = unit
    local script = act:build()
    act._play_unit = nil
    return script
end

-- 列を k までの前と後ろに分け、前を unit の枠で組む。後ろ（着地と印も）は次の 1 本の列になる
local function build_front(act, unit, k)
    local tokens = act.token
    local rear = {}
    for i = k + 1, #tokens do rear[#rear + 1] = tokens[i] end
    for i = #tokens, k + 1, -1 do tokens[i] = nil end
    local arrivals = require("pasta.pillar").cut(act, k)
    local front_marks, rear_marks = split_marks(act.cue_marks, k)
    act.cue_marks = front_marks
    local script = build_unit(act, unit)
    act.token = rear
    act.cue_marks = rear_marks
    require("pasta.pillar").rejoin(act, arrivals, rear, k)
    return script
end

local function seeking(act, p)
    for _, fn in ipairs(seek_receivers) do
        local ok, yes = pcall(fn, act, p.here, p.line)
        if not ok then
            require("@pasta_log").warn("PLAY - seek receiver failed: " .. tostring(yes))
        elseif yes then
            return true
        end
    end
    return false
end

local function stop(act, script)
    local resumed = coroutine.yield(script)
    if type(resumed) == "table" then
        act._resume_req = resumed.req
    end
end

--- 行の頭（ACT_IMPL.line の頭から）。前のアクション行の 1 本を最後の中身のトークンまでで切って止まる。
--- 1 本の走り方・今のシーン・N 行目はその 1 本の持ち物から読む（最後の行の ＞ で着いた先の値を付けない）
---@param act table
---@param continued boolean|nil 継続行
function PLAY.line(act, continued)
    if continued or not act._play_driven then return end
    local p = act._play_pending
    if p and p.buf ~= act.token then
        -- 演劇か設定の 1 本の列は区切りでしか替わらないので、違えば get_property などの一時の列
        if stepping_mode(p.mode) then return end
        p = nil
    end
    local parallel = false
    if p and stepping_mode(p.mode) then
        parallel = frame().has_parallel(act.token, p.at)
        if not parallel then
            local script = build_front(act, unit_of(p), last_content(act.token))
            if not seeking(act, p) then stop(act, script) end
        end
    end
    act._play_line = (act._play_line or 0) + 1
    local at = #act.token + 1
    if parallel then
        p.at = at
    else
        act._play_pending = {
            mode = act._play_mode, here = act._play_here, line = act._play_line, at = at, buf = act.token,
        }
    end
end

--- シーンの終わり（SCENE.wrap の最後）。後ろにアクション行の無い残りは、前を返して止まった後に待たない 1 本で返す
---@param act table
---@return any
function PLAY.finish(act)
    if not act._play_driven then return act:build() end
    local p = act._play_pending
    act._play_pending = nil
    if p and p.buf ~= act.token then p = nil end
    if p == nil then
        return build_unit(act, {
            mode = act._play_mode, here = act._play_here, line = act._play_line, kind = "none", action = false,
        })
    end
    if not stepping_mode(p.mode) then return build_unit(act, unit_of(p)) end
    if frame().has_parallel(act.token, p.at) then return build_unit(act, unit_of(p, "none")) end
    local script = build_front(act, unit_of(p), last_content(act.token))
    if seeking(act, p) then script = nil end
    if #act.token == 0 then return script end
    if script ~= nil then stop(act, script) end
    return build_unit(act, unit_of(p, "none", false))
end

--- 次の ID（十進の文字列）
---@return string
function PLAY.next_id()
    local play = store().play
    play.seq = play.seq + 1
    return tostring(play.seq)
end

--- 読込と巻き戻しの口: 階層に値が無ければ演劇
---@param declared PlayMode|nil
---@return PlayMode
function PLAY.mode_for_restore(declared)
    return declared or PLAY.MODE.STAGE
end

--- 頭出しの間かを聞く口（後の spec が登録する。真なら 1 本を捨てて先へ走る）
---@param fn fun(act: table, here: PlayHere, line: integer): boolean
function PLAY.on_seek(fn)
    seek_receivers[#seek_receivers + 1] = fn
end

--- 演劇が始まった知らせ（トークから演劇へ確定した時）
---@param fn fun(here: PlayHere)
function PLAY.on_stage_start(fn)
    stage_start_receivers[#stage_start_receivers + 1] = fn
end

--- 柱の着いた時の知らせに受け手を登録する（PILLAR._reset の後にテストが呼び直す）
function PLAY._register()
    require("pasta.pillar").on_arrive(PLAY.on_mode_arrive)
end

PLAY._register()

return PLAY
