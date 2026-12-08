---@module pasta.shiori.event.play
--- 演劇と設定の間の続きのイベント（OnPlayNext）・進める・入力の観察
---
--- REG.OnPlayNext: Reference0 が待っているクリック待ちの ID と同じなら、待ちを消して続きを返す。
--- PLAY_EVENT.advance: どのシーンも拾わなかった左クリックと Enter・スペースで、クリック待ちを進める。
--- PLAY_EVENT.observe: 入力のイベントで既読スキップモードを切にし、選択肢のイベントで選択肢の待ちを消す。
--- ゴーストが先に REG.OnPlayNext を登録していれば上書きしない。

local REG = require("pasta.shiori.event.register")
local STORE = require("pasta.store")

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

--- 入力と選択肢のイベントを見る（EVENT.fire の頭から）
---@param req table
function PLAY_EVENT.observe(req)
    local id = req and req.id
    if INPUT[id] then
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

---OnPlayNext デフォルトハンドラ
---@param act ShioriAct
---@return thread|nil
REG.OnPlayNext = REG.OnPlayNext or function(act)
    local wait = STORE.play.wait
    if wait == nil or wait.kind ~= "click" or wait.id ~= ref(act.req, 0) then return nil end
    return resume_click(false)
end

return PLAY_EVENT
