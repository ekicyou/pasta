--- @module pasta.play
--- 走り方（トーク・演劇・設定）を柱から受け取り、再生の状態を持つ

---@alias PlayMode "トーク"|"演劇"|"設定"

---@class PlayHere
---@field global string        グローバルシーンの登録名
---@field local_key string     ローカルの登録名（グローバル自身は "__start__"）
---@field scene_name string    書いた名前
---@field local_scene_name string|nil

---@class PlayHeld           演劇中断で取っておいた演劇
---@field mode PlayMode        設定へ入る前の走り方
---@field co thread|nil        演劇中断で取っておいた続き（演劇が待っていた時だけ）
---@field wait table|nil       演劇の待っていた 1 本
---@field here PlayHere|nil
---@field by_event boolean        イベントで設定へ着いたか（最後の行の ＞ で着いた時は偽）

local PLAY = {}

-- 読み直したモジュールを使うよう、呼ぶたびに引く
local function store() return require("pasta.store") end

PLAY.MODE = { TALK = "トーク", STAGE = "演劇", SETTING = "設定" }

local MODE_KEYS = { ["再生モード"] = true, play_mode = true }

local seek_receivers = {}
local stage_start_receivers = {}
local line_start_receivers = {}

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
    local before = act._play_mode
    local mode = declared_mode(notice.global, local_key)
    if mode ~= nil then act._play_mode = mode end
    if act._play_mode == PLAY.MODE.SETTING and before ~= PLAY.MODE.SETTING then
        local play = store().play
        -- 最後の行の ＞ で着いた時は act に前のシーンが在るので、演劇の待ちを取っておかない
        local by_event = act._play_here == nil
        local held = { mode = before or play.mode, here = act._play_here or play.here, by_event = by_event }
        if by_event and play.wait ~= nil then
            held.co, held.wait, held.here = store().co_scene, play.wait, play.here
        end
        act._play_held_op = held
    elseif act._play_mode ~= PLAY.MODE.SETTING then
        act._play_held_op = nil
    end
    act._play_here = {
        global = notice.global,
        local_key = local_key,
        scene_name = notice.scene_name,
        local_scene_name = notice.local_scene_name,
    }
    act._play_line = 0
end

--- 区切りの間のイベントのシーン。今のシーンのグローバルのローカル（絞らない）→ 再生モードが演劇か設定のグローバル。
--- ローカルシーンの行を待っている間は、今のシーンのローカルを選ばない（答えの途中で別の反応へ移さない）。
--- いつものイベントの道（how = "event"）は、act のメソッドと GLOBAL の関数を今の段の順（ローカルの後・グローバルの前）で見る
---@param act table 条件の評価に使う act
---@param name string
---@param how "event"|"exact"
---@return thread|nil
function PLAY.event_scene(act, name, how)
    local SCENE = require("pasta.scene")
    local play = store().play
    local here = play.here
    local wait_here = play.wait and play.wait.here
    local in_local = wait_here ~= nil and wait_here.local_key ~= "__start__"
    local found = here and not in_local and SCENE.search(name, here.global, act, how)
    if found then return SCENE.wrap(found.func) end
    if how == "event" then
        local fn = act[name]
        if type(fn) ~= "function" then fn = require("pasta.global")[name] end
        if fn ~= nil then
            return type(fn) == "function" and SCENE.wrap(fn) or nil
        end
    end
    found = SCENE.search(name, nil, act, how, true)
    return found and SCENE.wrap(found.func) or nil
end

local function frame() return require("pasta.play_frame") end

local CONTENT = {
    talk = true, sakura_script = true, choice = true, choice_timeout = true,
    surface = true, wait = true, newline = true, clear = true,
}

-- 列の最後の中身のトークンの位置（無ければ 0）。後ろのト書き・スポット・アクター無しの生の字は中身でない。
-- ＞ゴースト終了 の \- だけは、次の 1 本へ回すと閉じないので中身に数える
local function last_content(tokens)
    for i = #tokens, 1, -1 do
        local t = tokens[i]
        if CONTENT[t.type] or (t.type == "raw_script" and (t.actor ~= nil or t.close)) then return i end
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

local function save() return require("pasta.save") end

local READ_SKIP_MODE = "既読スキップモード"

-- 書いた名前で数えるので、同名のシーンは同じ鍵になる
local function read_key(here)
    if here == nil or here.scene_name == nil then return nil end
    if here.local_scene_name then return here.scene_name .. "・" .. here.local_scene_name end
    return here.scene_name
end

local function is_read(here, line)
    local key, read = read_key(here), save().pasta_read
    return key ~= nil and read ~= nil and read[key] ~= nil and read[key][tostring(line)] == true
end

local function mark_read(here, line)
    local key = read_key(here)
    if key == nil then return end
    local s = save()
    s.pasta_read = s.pasta_read or {}
    s.pasta_read[key] = s.pasta_read[key] or {}
    s.pasta_read[key][tostring(line)] = true
end

local function unit_of(p, kind, action)
    local unit = {
        mode = p.mode, here = p.here, line = p.line, kind = kind, action = action, held_op = p.held_op,
        checkpoint = p.checkpoint,
    }
    if p.mode == PLAY.MODE.STAGE then
        unit.read = is_read(p.here, p.line)
        if unit.read and save()[READ_SKIP_MODE] == "入" then unit.form = "read_skip" end
    end
    return unit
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
    if p.mode == PLAY.MODE.SETTING then return false end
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

local function notify_line_start(act, p)
    for _, fn in ipairs(line_start_receivers) do
        local ok, err = pcall(fn, act, p)
        if not ok then
            require("@pasta_log").warn("PLAY - line start receiver failed: " .. tostring(err))
        end
    end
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
            held_op = act._play_held_op,
        }
        notify_line_start(act, act._play_pending)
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
    local unit = unit_of(p)
    unit.last = true
    local script = build_front(act, unit, last_content(act.token))
    if seeking(act, p) then script = nil end
    if #act.token == 0 then return script end
    if script ~= nil then stop(act, script) end
    return build_unit(act, unit_of(p, "none", false))
end

--- 待っている 1 本があれば今すぐ区切って返す（演劇再開の頭）
---@param act table
function PLAY.flush(act)
    local p = act._play_pending
    if not (act._play_driven and p and p.buf == act.token and stepping_mode(p.mode)) then return end
    act._play_pending = nil
    local script = build_front(act, unit_of(p), last_content(act.token))
    if not seeking(act, p) then stop(act, script) end
end

--- ＞yield で返す 1 本を組む（ACT_IMPL.yield から）。区切る act ではアクション行の 1 本の枠を付ける
---@param act table
---@return any
function PLAY.build_yield(act)
    local p = act._play_pending
    if act._play_driven and p and p.buf == act.token then return build_unit(act, unit_of(p)) end
    return act:build()
end

local staged = {}

--- 組み立てた 1 本を出口の確定まで仮置きする（FRAME.close から）
---@param act table
---@param unit PlayFrame|nil 枠（FRAME.open の戻り）
---@param script string|nil
function PLAY.stage(act, unit, script)
    -- 空の 1 本は返した応答に入ったと判定されてしまうので仮置きしない
    if unit == nil or type(script) ~= "string" or script == "" then return end
    staged[#staged + 1] = { unit = unit, script = script }
end

--- 演劇が待っていなかった時の演劇再開を、出口の確定まで仮置きする（返す 1 本が無いので必ず確定する）
---@param held PlayHeld
function PLAY.stage_return(held)
    staged[#staged + 1] = { held = held }
end

local function notify_stage_start(here)
    for _, fn in ipairs(stage_start_receivers) do
        local ok, err = pcall(fn, here)
        if not ok then
            require("@pasta_log").warn("PLAY - stage start receiver failed: " .. tostring(err))
        end
    end
end

local function leave_setting(req, before, mode)
    local play = store().play
    if mode == PLAY.MODE.TALK and before ~= PLAY.MODE.TALK then
        play.held = nil
        require("pasta.shiori.event.virtual_dispatcher").restart_timers({ req = req })
    elseif before == PLAY.MODE.SETTING and mode ~= PLAY.MODE.SETTING then
        play.held = nil
    end
end

local function confirm_read(unit)
    -- 戻る時の 1 本目は N 行目をまだ見せていないので、既読にも未読にも数えない
    local shown = unit.form ~= "return"
    if shown and unit.mode == PLAY.MODE.STAGE and unit.kind == "click" then mark_read(unit.here, unit.line) end
    if shown and unit.kind == "click" and unit.mode == PLAY.MODE.STAGE and not unit.read then
        local s = save()
        if s[READ_SKIP_MODE] == "入" then s[READ_SKIP_MODE] = "切" end
    end
end

local function confirm(req, unit)
    local play = store().play
    local before = play.mode
    if unit.resume then
        local CUE_STATE = require("pasta.cue_state")
        CUE_STATE.restore_actor(unit.resume.wait.actors)
        CUE_STATE.restore_cues(unit.resume.wait.cues)
    end
    play.mode, play.here, play.line = unit.mode, unit.here, unit.line
    if unit.kind == "none" then
        play.wait = nil
    else
        -- 残る命令はこの要求の確定の後なので、その 1 本の時点の値になる
        local CUE_STATE = require("pasta.cue_state")
        play.wait = {
            id = unit.id,
            kind = unit.kind,
            raw = unit.raw,
            marks = unit.marks,
            last = unit.last,
            actors = CUE_STATE.snapshot(true),
            cues = CUE_STATE.snapshot(false),
            here = unit.here,
            line = unit.line,
            mode = unit.mode,
        }
    end
    if unit.mode == PLAY.MODE.STAGE and (unit.checkpoint ~= nil or before == PLAY.MODE.TALK) then
        play.checkpoint = unit.checkpoint
    end
    confirm_read(unit)
    leave_setting(req, before, unit.mode)
    if unit.held_op then play.held = unit.held_op end
    if unit.mode == PLAY.MODE.STAGE and before == PLAY.MODE.TALK then
        notify_stage_start(unit.here)
    end
end

local function confirm_return(req, held)
    local play = store().play
    local before = play.mode
    play.mode, play.here, play.wait = held.mode, held.here, nil
    leave_setting(req, before, held.mode)
    play.held = nil
end

--- 要求の出口で、仮置きした 1 本が応答に入っていれば状態を確定する。入らなかった仮置きは捨てる
---@param req table
---@param response string|nil
function PLAY.commit_returned(req, response)
    local list = staged
    staged = {}
    local CUE_STATE = require("pasta.cue_state")
    for _, s in ipairs(list) do
        if s.held then
            confirm_return(req, s.held)
        elseif s.unit.action and CUE_STATE.returned(req, response, s.script) then
            confirm(req, s.unit)
        end
    end
end

--- EVENT.drive の最後。演劇再開なら取っておいた続きを続きへ戻す
---@param scene_act table|nil
function PLAY.after_drive(scene_act)
    local held = scene_act and scene_act._stage_resume
    if held == nil then return end
    scene_act._stage_resume = nil
    local co = held.co
    if co and coroutine.status(co) ~= "suspended" then co = nil end
    store().co_scene = co
end

--- 続きがエラーで止まった（待ちと仮置きを捨て、その act の枠を止める）
---@param scene_act table|nil
function PLAY.abort(scene_act)
    staged = {}
    store().play.wait = nil
    if scene_act then
        scene_act._play_driven = nil
        scene_act._play_pending = nil
    end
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

--- 頭出しの間かを聞く口（真なら 1 本を捨てて先へ走る）
---@param fn fun(act: table, here: PlayHere, line: integer): boolean
function PLAY.on_seek(fn)
    seek_receivers[#seek_receivers + 1] = fn
end

--- 新しい 1 本の持ち物を作った直後の知らせ（パラレルで前の 1 本に続く行では呼ばない）。
--- 受け手は pending.checkpoint に控えを置ける。受け手の中の yield は、行の頭で止まる
---@param fn fun(act: table, pending: table)
function PLAY.on_line_start(fn)
    line_start_receivers[#line_start_receivers + 1] = fn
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

--- 仮置きを空にする（テスト用）
function PLAY._reset()
    staged = {}
end

PLAY._register()

return PLAY
