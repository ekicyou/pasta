--- @module pasta.checkpoint
--- 演劇の 1 本ごとの控えを取り、いちばん新しい控えを答え、控えへ戻る
---
--- 下書きは act の欄（_checkpoint・着いた時の引数 _checkpoint_args）、確定した控えは STORE.play.checkpoint に持つ。
--- 頭出しの間は act の印 _play_seek（{ cp = 控え }）1 つで決まる。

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

---@alias RestoreFailure "scene"|"line"|"mode"|"error"|"notify"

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

-- 穴のある配列は書けないので、最初の値なしの手前まで
local function leading(args)
    local out = {}
    for i = 1, #args do
        if args[i] == nil then break end
        out[i] = args[i]
    end
    return out
end

local function take(act, here, line)
    return {
        here = here and SLOT_VARS.writable(here, "here", 0),
        line = line,
        slot = SLOT_VARS.copy(),
        var = SLOT_VARS.writable(act.var or {}, "var", 0) or {},
        args = SLOT_VARS.writable(leading(act._checkpoint_args or {}), "args", 0) or {},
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
    return act._play_driven == true and act._play_mode == play().MODE.STAGE
end

-- 頭出しのコルーチンが止まる所で yield する印
local SEEK_STOP = {}

-- 着いたなら、続きのイベントで再開した要求を act に置いて先へ進む
---@param why RestoreFailure|nil 着いたなら nil
local function seek_stop(act, why)
    local resumed = coroutine.yield(SEEK_STOP, why)
    if type(resumed) == "table" then act._resume_req = resumed.req end
end

local function seek_arrive(act, notice)
    local s = act._play_seek
    local cp = s.cp
    s.arrivals = (s.arrivals or 0) + 1
    if s.arrivals > 1 then return seek_stop(act, "line") end
    if notice.scene_name ~= cp.here.scene_name or notice.local_scene_name ~= cp.here.local_scene_name then
        return seek_stop(act, "scene")
    end
    if act._play_mode ~= play().MODE.STAGE then return seek_stop(act, "mode") end
    if not cp.arrived then return end
    seek_stop(act)
    -- 取り消しの知らせと結ばないよう id は持たない（頭出しの着地は戻った時に捨てている）
    act._checkpoint = cp
    act._checkpoint_arrival = { draft = cp, unused = true }
end

local function on_arrive(notice)
    local act = notice.act
    if type(act) ~= "table" then return end
    if act._play_seek then
        if notice.phase == "仮" then seek_arrive(act, notice) end
        return
    end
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
    local s = act._play_seek
    if s then
        if s.cp.arrived or pending.line ~= s.cp.line then return end
        seek_stop(act)
        pending.checkpoint, act._checkpoint = s.cp, s.cp
        return
    end
    if pending.mode ~= play().MODE.STAGE then return end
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

---@param act table
---@param cp Checkpoint
local function push_tokens(act, cp)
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

-- 控えの並びに居ないアクターの外見の記録を、控えの値へ戻す（控えに無ければ記録も無くす）
---@param cp Checkpoint
local function restore_absent_looks(cp)
    local state = store().appearance
    if state == nil then return end
    local spots = cp.actors.spots or {}
    -- last_spots が残ると、続けて話していると見なされて復旧のタグが出ない
    for _, records in ipairs({ state.actors, state.last_spots }) do
        for name in pairs(records) do
            if spots[name] == nil then records[name] = nil end
        end
    end
    for name, look in pairs(SLOT_VARS.writable(cp.actors.looks or {}, "appearance") or {}) do
        if spots[name] == nil then state.actors[name] = look end
    end
end

--- 戻る時の画面（並び・表情・着せ替え・位置ほか）のトークンを act に積み、並びに居ないアクターの外見の記録を戻す。柱は積まない
---@param act table
---@param cp Checkpoint
function CHECKPOINT.push_screen(act, cp)
    push_tokens(act, cp)
    restore_absent_looks(cp)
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

-- 1 本目の yield が出口へ届くのは、EVENT.drive が再開するシーンのコルーチンだけ
local function misplaced(act)
    local co, main = coroutine.running()
    local req = act.req
    -- おすすめメニューと中断のシーンは、組み立てを act の欄で差し替えて走る
    return co == nil or main or act._play_driven ~= true or rawget(act, "build") ~= nil
        or (type(req) == "table" and type(req.method) == "string" and req.method:lower() == "notify")
end

local SEEK_LIMIT = 10000

-- 目当てのシーンのコルーチンを、控えのローカル変数と引数で、頭出しの印を付けて着いた所まで走らせる
local function seek(act, cp, co)
    local PLAY = play()
    local CALLBACK = require("pasta.shiori.event.callback")
    local b = require("pasta.shiori.act").new(act.actors, act.req)
    b.var = SLOT_VARS.writable(cp.var, "var", 0) or {}
    b._play_mode = PLAY.mode_for_restore(nil)
    PLAY.drive(b)
    b._play_seek = { cp = cp }
    local ok, mark, why = coroutine.resume(co, b, table.unpack(cp.args))
    local n = 0
    while ok and mark ~= SEEK_STOP and coroutine.status(co) == "suspended" do
        CALLBACK.discard_staged()
        n = n + 1
        if n > SEEK_LIMIT then return nil, "error", "seek yielded more than " .. SEEK_LIMIT .. " times" end
        ok, mark, why = coroutine.resume(co)
    end
    CALLBACK.discard_staged()
    if not ok then return nil, "error", tostring(mark) end
    if mark ~= SEEK_STOP then return nil, "line" end
    if why then return nil, why end
    return b
end

local function has_text(tokens)
    for _, t in ipairs(tokens) do
        if t.type == "talk" or t.type == "sakura_script" then return true end
    end
    return false
end

-- 頭出しで動いた変数を控えの値へ置き直し、前の控えと待っている物を捨てる
local function settle(act, b, cp, before)
    SLOT_VARS.restore(cp.slot)
    -- 生成コードはローカル変数の表を手元に持つので、表は取り替えない
    for k in pairs(b.var) do b.var[k] = nil end
    for k, v in pairs(SLOT_VARS.writable(cp.var, "var", 0) or {}) do b.var[k] = v end
    SLOT_VARS.restore_shared(before.shared)
    -- 頭出しの着地は捨てる（柱は 1 本目に積む）
    b._play_seek, b._pillar, b._checkpoint_args = nil, nil, cp.args
    CHECKPOINT.discard(act, "restore")
    require("pasta.shiori.event.callback").pending = {}
    require("pasta.choice_timeout").take()
    act._play_held_op, act._on_speech = nil, nil
end

--- 控えへ戻る。成功すると 1 本目を yield して戻らない（続きは目当てのシーンのコルーチン）。
--- 失敗はスロット変数・スロット変数でないグローバル変数・最後のグローバルシーンを戻して理由を返す。
--- "error" の時は 3 つ目にエラーの文言を返す
---@param act table 呼んだシーンの act（シーンのコルーチンの中で呼ぶ）
---@param cp Checkpoint
---@return nil
---@return RestoreFailure why
---@return string|nil message
function CHECKPOINT.restore(act, cp)
    if misplaced(act) then return nil, "notify" end
    local co = require("pasta.scene").co_exec_registered(cp.here.global, cp.here.local_key)
    if co == nil then return nil, "scene" end
    local PLAY = play()
    local talk = not PLAY.stepping(act)
    if not talk then PLAY.flush(act) end
    local s = store()
    local before = {
        slot = SLOT_VARS.copy(), shared = SLOT_VARS.copy_shared(), last_global_scene = s.last_global_scene,
    }
    SLOT_VARS.restore(cp.slot)
    local b, why, message = seek(act, cp, co)
    if b == nil then
        SLOT_VARS.restore(before.slot)
        SLOT_VARS.restore_shared(before.shared)
        s.last_global_scene = before.last_global_scene
        return nil, why, message
    end
    settle(act, b, cp, before)
    -- 前の字の後のクリック待ちは、失敗の時に残さないよう成功してから積む
    if talk and has_text(act.token) then act:raw_script("\\x") end
    push_tokens(act, cp)
    require("pasta.pillar").apply(act, cp.here.global, cp.here.local_key)
    local first = require("pasta.play_frame").return_script(act, {}, cp.here, cp.line, cp)
    -- 1 本目に入る前の台詞は読込の前の外見で出し、その観測も消すので、組み立ての後に戻す
    restore_absent_looks(cp)
    act._stage_resume = { co = co }
    coroutine.yield(first)
end

-- PLAY の受け手は消す口が無いので、同じ PLAY には 1 回だけ登録する
local line_start_play

--- 受け手を登録し直す（PILLAR._reset の後にテストが、PLAY._register の後に呼ぶ）
function CHECKPOINT._register()
    local PLAY = play()
    require("pasta.pillar").on_arrive(on_arrive)
    if line_start_play ~= PLAY then
        PLAY.on_seek(CHECKPOINT.seeking)
        PLAY.on_line_start(on_line_start)
        line_start_play = PLAY
    end
end

CHECKPOINT._register()

return CHECKPOINT
