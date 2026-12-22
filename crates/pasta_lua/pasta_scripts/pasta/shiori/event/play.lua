---@module pasta.shiori.event.play
--- 1 行ずつの走り方の続きのイベント（OnPlayNext）・進める・入力の観察
---
--- REG.OnPlayNext: Reference0 が待っているクリック待ちの ID と同じなら、待ちを消して続きを返す。
--- PLAY_EVENT.advance: どのシーンも拾わなかった左クリックと Enter・スペースで、クリック待ちを進める。
--- PLAY_EVENT.observe: 入力のイベントで既読スキップモードを切にし（設定の間と、演劇が反応を待っている間は切にしない）、選択肢のイベントで選択肢の待ちを消す。
--- GLOBAL.stage_resume（演劇再開）: 設定から、演劇中断で取っておいた演劇の待っていた 1 本へ戻す。
--- GLOBAL.held_stage（中断中の演劇）: 設定の場面で、演劇中断で取っておいた演劇があるかを返す。
--- GLOBAL.click_wait_mode（クリック待ちモード）・GLOBAL.read_skip_mode（既読スキップモード）: モードを変える呼び出し。
--- ゴーストが先に REG.OnPlayNext を登録していれば上書きしない。

local REG = require("pasta.shiori.event.register")
local STORE = require("pasta.store")
local GLOBAL = require("pasta.builtin").definer(require("pasta.global"))

local PLAY_EVENT = {}

local INPUT = { OnMouseClick = true, OnMouseDoubleClick = true, OnKeyPress = true }
local CHOICE = { OnChoiceSelect = true, OnChoiceSelectEx = true, OnChoiceTimeout = true }
local ADVANCE_KEY_NAME = { ["return"] = true, enter = true, space = true }
local ADVANCE_KEY_CODE = { ["13"] = true, ["32"] = true }

local function ref(req, i)
    local r = req.reference
    return r and r[i] ~= nil and tostring(r[i]) or nil
end

-- クリック待ちを消して続きを返す。進めた時は、続きの act に形 advance を付けさせる
local function resume_click(advanced)
    STORE.play.wait = nil
    local co = STORE.co_scene
    if advanced and co then
        local act = require("pasta.failure").act_of(co)
        if act then act._play_advance = true end
    end
    return co
end

--- 入力と選択肢のイベントを見る（EVENT.fire の頭から）。
--- 設定の間の入力は、読み方を選ぶ画面を進める押下なので、既読スキップモードを切にしない。
--- 演劇のシーンが終わって待つ 1 本の無い間の入力も、場面の反応を選ぶ押下なので、切にしない
---@param req table
function PLAY_EVENT.observe(req)
    local id = req and req.id
    if INPUT[id] then
        local play = STORE.play
        if play.mode == "設定" or (play.mode == "演劇" and play.wait == nil) then return end
        local save = require("pasta.save")
        if save["既読スキップモード"] == "入" then save["既読スキップモード"] = "切" end
    elseif CHOICE[id] then
        local wait = STORE.play.wait
        if wait and wait.kind == "choice" then STORE.play.wait = nil end
    end
end

--- 拾わなかった左クリックと進めるキーで、クリック待ちを進める（トークと選択肢待ちでは nil）
---@param act ShioriAct
---@return thread|nil
function PLAY_EVENT.advance(act)
    local wait = STORE.play.wait
    if wait == nil or wait.kind ~= "click" then return nil end
    local req = act.req
    if req.id == "OnMouseClick" then
        if ref(req, 5) ~= "0" then return nil end
    elseif req.id == "OnKeyPress" then
        local name = ref(req, 0)
        if not (ADVANCE_KEY_NAME[name and name:lower()] or ADVANCE_KEY_CODE[ref(req, 1)]) then return nil end
    else
        return nil
    end
    return resume_click(true)
end

--- 待っている 1 本が外から消された時の出し直し（OnSecondChange から）。
--- 待ちが在り、Status に talking も choosing も無ければ、出し直しの 1 本を返す。続きは進めない
---@param act ShioriAct
---@return string|nil
function PLAY_EVENT.reshow(act)
    local wait = STORE.play.wait
    if wait == nil or wait.raw == nil then return nil end
    local status = act.req and act.req.status or ""
    if status:find("talking", 1, true) or status:find("choosing", 1, true) then return nil end
    return (require("pasta.play_frame").reshow(wait, act.req))
end

-- 演劇の待っていた 1 本の時点の残る命令を書き、設定の場面で鳴らして残っている物を止める（音量は保存した値なので書かない）
local function push_cues(act, cues)
    local CUE = require("pasta.cue")
    local CUE_STATE = require("pasta.cue_state")
    local names = CUE.names()
    for _, list in ipairs({ names.known, names.alias }) do
        for _, name in ipairs(list) do
            local def = CUE.def(name)
            if def.remain and def.target_rule ~= "actor" and def.known ~= "音量" then
                local key = CUE_STATE.key_of(def, nil)
                local v, now = cues[key], CUE_STATE.get(key)
                if v and #v.args > 0 then
                    act.token[#act.token + 1] = { type = "cue", def = def, args = v.args }
                elseif now and #now.args > 0 then
                    act.token[#act.token + 1] = { type = "cue", def = def, args = {} }
                end
            end
        end
    end
end

--- 演劇再開: 設定の待っていた 1 本を先に返し、演劇中断で取っておいた演劇の待っていた 1 本を、
--- その時点の外見と残る命令で出し直しの形にして返す。変数は戻さない。
--- 演劇が待っていなかった時は、設定へ入る前の走り方へ戻るだけ
---@param act ShioriAct
function GLOBAL.stage_resume(act)
    local CHECKPOINT = require("pasta.checkpoint")
    if CHECKPOINT.seeking(act) then return end
    local PLAY = require("pasta.play")
    local mode = act._play_mode or STORE.play.mode
    if mode ~= PLAY.MODE.SETTING then
        local FAILURE = require("pasta.failure")
        return FAILURE.report(act, {
            label = FAILURE.LABEL.MISUSE,
            subject = "＞演劇再開",
            detail = "演劇再開は設定の間だけ",
            warning = "GLOBAL.stage_resume - not in setting: mode='" .. tostring(mode) .. "'",
        })
    end
    PLAY.flush(act)
    local held = act._play_held_op or STORE.play.held or { mode = PLAY.MODE.TALK }
    act._play_held_op = nil
    local wait = held.wait
    if wait == nil then
        act._play_mode = held.mode
        PLAY.stage_return(held)
        return
    end
    if STORE.play.checkpoint then
        CHECKPOINT.push_screen(act, STORE.play.checkpoint)
    else
        local CUE = require("pasta.cue")
        local now = CUE.snapshot_actor()
        CUE.restore_actor(wait.actors)
        CUE.push_actor_state(act)
        CUE.restore_actor(now)
    end
    if wait.here then require("pasta.pillar").apply(act, wait.here.global, wait.here.local_key) end
    push_cues(act, wait.cues or {})
    local tokens = require("pasta.act").IMPL.build(act) or {}
    for _, t in ipairs(wait.raw or {}) do tokens[#tokens + 1] = t end
    act._play_tokens = tokens
    act._play_unit = require("pasta.play_frame").again_unit(wait)
    act._play_unit.resume = held
    local script = act:build()
    act._stage_resume = held
    coroutine.yield(script)
end

GLOBAL["演劇再開"] = GLOBAL.stage_resume

--- 中断中の演劇: 設定の場面で、演劇中断で取っておいた演劇があれば 1（無い時と、設定の間でない時は nil）
---@param act ShioriAct
---@return integer|nil
function GLOBAL.held_stage(act)
    local MODE = require("pasta.play").MODE
    if (act._play_mode or STORE.play.mode) ~= MODE.SETTING then return nil end
    local held = act._play_held_op or STORE.play.held
    if held and held.mode == MODE.STAGE and held.by_event then return 1 end
    return nil
end

GLOBAL["中断中の演劇"] = GLOBAL.held_stage

local function misuse(act, subject, detail)
    local FAILURE = require("pasta.failure")
    return FAILURE.report(act, {
        label = FAILURE.LABEL.MISUSE,
        subject = subject,
        detail = detail,
        warning = "GLOBAL." .. subject .. " - " .. detail,
    })
end

--- クリック待ちモード: "オート"（2 つ目にミリ秒。省くと覚えている時間）か "クリック"。誤りは使い方の誤りでモードを変えない
---@param act ShioriAct
---@param value string
---@param ms number|string|nil
function GLOBAL.click_wait_mode(act, value, ms)
    local save = require("pasta.save")
    if value == "オート" then
        local time = ms == nil and tonumber(save["クリック待ち時間"]) or tonumber(ms)
        if time == nil or time <= 0 then
            return misuse(act, "＞クリック待ちモード", ms == nil and "オートの時間が無い" or "オートの時間はミリ秒の正の数")
        end
        save["クリック待ちモード"], save["クリック待ち時間"] = "オート", time
    elseif value == "クリック" and ms == nil then
        save["クリック待ちモード"] = "クリック"
    else
        return misuse(act, "＞クリック待ちモード", "値は オート か クリック")
    end
end

GLOBAL["クリック待ちモード"] = GLOBAL.click_wait_mode

--- 既読スキップモード: "入" か "切"。誤りは使い方の誤りでモードを変えない
---@param act ShioriAct
---@param value string
function GLOBAL.read_skip_mode(act, value)
    if value ~= "入" and value ~= "切" then
        return misuse(act, "＞既読スキップモード", "値は 入 か 切")
    end
    require("pasta.save")["既読スキップモード"] = value
end

GLOBAL["既読スキップモード"] = GLOBAL.read_skip_mode

---OnPlayNext デフォルトハンドラ
---@param act ShioriAct
---@return thread|nil
REG.OnPlayNext = REG.OnPlayNext or function(act)
    local wait = STORE.play.wait
    if wait == nil or wait.kind ~= "click" or wait.id ~= ref(act.req, 0) then return nil end
    return resume_click(false)
end

return PLAY_EVENT
