--- @module pasta.checkpoint
--- 演劇の 1 本ごとの控えを取り、いちばん新しい控えを答える
---
--- 下書きは act の欄（_checkpoint・着いた時の引数 _checkpoint_args）、確定した控えは STORE.play.checkpoint に持つ。

---@class Checkpoint
---@field here PlayHere             再生位置のシーン（登録名と書いた名前）
---@field line integer              N 行目
---@field arrived boolean|nil       着いた時に取り直した控え（置く所が「着いた時」）
---@field slot table<string, any>   スロット変数
---@field var table<string, any>    ローカル変数
---@field args any[]                シーンの引数
---@field actors CheckpointActors

---@class CheckpointActors
---@field spots table<string, integer>   並び（STORE.actor_spots の写し）
---@field looks table<string, table>     表情と着せ替え（STORE.appearance.actors の写し）
---@field cues table<string, CueValue>   位置・重ね順・大きさ・透明度（CUE.snapshot_actor の写し）

local SLOT_VARS = require("pasta.slot_vars")

local CHECKPOINT = {}

-- 読み直したモジュールを使うよう、呼ぶたびに引く
local function store() return require("pasta.store") end
local function play() return require("pasta.play") end

local discard_receivers = {}

local function actors()
    local s = store()
    return {
        spots = SLOT_VARS.writable(s.actor_spots, "actor_spots") or {},
        looks = SLOT_VARS.writable((s.appearance or {}).actors or {}, "appearance") or {},
        cues = require("pasta.cue").snapshot_actor(),
    }
end

local function take(act, here, line)
    return {
        here = here and SLOT_VARS.writable(here, "here"),
        line = line,
        slot = SLOT_VARS.copy(),
        var = SLOT_VARS.writable(act.var or {}, "var") or {},
        args = SLOT_VARS.writable(act._checkpoint_args or {}, "args") or {},
        actors = actors(),
    }
end

-- 着いた時の下書きで、まだ 1 行目に使われていない物
local function unused_arrival(act)
    local a = act._checkpoint_arrival
    if a and a.unused and act._checkpoint == a.draft then return a end
    return nil
end

local function taking(act)
    return act._play_driven == true and act._play_mode == play().MODE.STAGE and act._play_seek == nil
end

local function on_arrive(notice)
    local act = notice.act
    if type(act) ~= "table" then return end
    if notice.phase == "仮" then
        if not taking(act) then return end
        local prev, prev_args = act._checkpoint, act._checkpoint_args
        act._checkpoint_args = notice.args
        local draft = take(act, act._play_here, 1)
        draft.arrived = true
        act._checkpoint = draft
        act._checkpoint_arrival = { id = notice.id, draft = draft, prev = prev, prev_args = prev_args, unused = true }
    elseif notice.phase == "取り消し" then
        local a = act._checkpoint_arrival
        if a == nil or a.id ~= notice.id then return end
        act._checkpoint_arrival = nil
        if act._checkpoint == a.draft then
            act._checkpoint, act._checkpoint_args = a.prev, a.prev_args
        end
    end
end

local function on_line_start(act, pending)
    if pending.mode ~= play().MODE.STAGE or act._play_seek ~= nil then return end
    local a = pending.line == 1 and unused_arrival(act)
    local cp
    if a then
        a.unused = false
        cp = a.draft
        cp.actors = actors()
    else
        cp = take(act, pending.here, pending.line)
    end
    pending.checkpoint, act._checkpoint = cp, cp
end

--- いちばん新しい控え（無ければ nil）
---@param act table
---@return Checkpoint|nil
function CHECKPOINT.latest(act)
    local a = unused_arrival(act)
    if a then a.draft.actors = actors() end
    local s = store()
    local MODE = play().MODE
    local mode = act._play_mode or s.play.mode
    if mode == MODE.STAGE then return act._checkpoint or s.play.checkpoint end
    if mode == MODE.SETTING then
        local held = act._play_held_op or s.play.held
        if held and held.mode == MODE.STAGE then return s.play.checkpoint end
    end
    return nil
end

-- スポットの順、同じスポットは名前の順
local function by_spot(spots)
    local list = {}
    for name in pairs(spots) do list[#list + 1] = name end
    table.sort(list, function(a, b)
        if spots[a] ~= spots[b] then return spots[a] < spots[b] end
        return a < b
    end)
    return list
end

-- 控えの並びのアクター、続けて今と控えの値だけのアクター（名前の順）
local function actors_of(spots, now, kept)
    local list, seen, rest = by_spot(spots), {}, {}
    for _, name in ipairs(list) do seen[name] = true end
    for _, cues in ipairs({ now, kept }) do
        for _, v in pairs(cues) do
            if v.target ~= nil and not seen[v.target] then
                seen[v.target] = true
                rest[#rest + 1] = v.target
            end
        end
    end
    for name in pairs(store().actor_spots) do
        if not seen[name] then
            seen[name] = true
            rest[#rest + 1] = name
        end
    end
    table.sort(rest)
    for _, name in ipairs(rest) do list[#list + 1] = name end
    return list
end

--- 戻る時の画面（並び・表情・着せ替え・位置ほか）のトークンを act に積む。柱は積まない
---@param act table
---@param cp Checkpoint
function CHECKPOINT.push_screen(act, cp)
    local APPEARANCE = require("pasta.shiori.appearance")
    local CUE = require("pasta.cue")
    local spots = cp.actors.spots or {}
    local looks = cp.actors.looks or {}
    local state = store().appearance or APPEARANCE.new()
    act:clear_spot()
    local order = by_spot(spots)
    for _, name in ipairs(order) do act:set_spot(name, spots[name]) end
    for _, name in ipairs(order) do
        local actor = act.actors[name]
        local tags = actor and APPEARANCE.write_all(state, actor, spots[name], looks[name]) or ""
        if tags ~= "" then act:sakura_script(actor, tags) end
    end
    local now = CUE.snapshot_actor()
    local kept = cp.actors.cues or {}
    local all = actors_of(spots, now, kept)
    CUE.restore_actor(kept)
    local ok, err = pcall(CUE.push_actor_state, act, all, spots)
    CUE.restore_actor(now)
    if not ok then error(err, 0) end
end

--- 控えを全部捨て、受け手へ知らせる
---@param act table|nil
---@param reason "clear"|"restore"
function CHECKPOINT.discard(act, reason)
    store().play.checkpoint = nil
    if act then
        act._checkpoint, act._checkpoint_arrival = nil, nil
        if act._play_pending then act._play_pending.checkpoint = nil end
    end
    for _, fn in ipairs(discard_receivers) do
        local ok, err = pcall(fn, reason)
        if not ok then
            require("@pasta_log").warn("CHECKPOINT - discard receiver failed: " .. tostring(err))
        end
    end
end

--- 控えを捨てる時の知らせ
---@param fn fun(reason: string)
function CHECKPOINT.on_discard(fn)
    discard_receivers[#discard_receivers + 1] = fn
end

--- 頭出しの間か
---@param act table
---@return boolean
function CHECKPOINT.seeking(act)
    return act._play_seek ~= nil
end

-- PLAY の受け手は消す口が無いので、同じ PLAY には 1 回だけ登録する
local line_start_play

--- 受け手を登録し直す（PILLAR._reset の後にテストが、PLAY._register の後に呼ぶ）
function CHECKPOINT._register()
    local PLAY = play()
    require("pasta.pillar").on_arrive(on_arrive)
    if line_start_play ~= PLAY then
        PLAY.on_line_start(on_line_start)
        line_start_play = PLAY
    end
end

CHECKPOINT._register()

return CHECKPOINT
