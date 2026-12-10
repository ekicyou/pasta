--- @module pasta.choice_timeout
--- 選択肢の時間切れの飛び先を、最後に返したさくらスクリプトの分だけ覚える
---
--- 確定した値は STORE.choice_timeout（読み込みで空・保存しない）。書くのはこのモジュールだけ。

local function store()
    return require("pasta.store")
end

local function cue_state()
    return require("pasta.cue_state")
end

--- @class ChoiceTimeoutMemo
--- @field target string 飛び先の名前（書いたまま）
--- @field scope string|nil ！select を実行したグローバルシーンの登録名

local CHOICE_TIMEOUT = {}

--- @type { script: string, tok: table }[]
local staged = {}

local CHOICE_SELECT = { OnChoiceSelect = true, OnChoiceSelectEx = true }

--- 組み立てた 1 本と、その最後の choice_timeout トークンを仮置きする（トークンが無ければ仮置きしない）
--- @param script string
--- @param tok table|nil
function CHOICE_TIMEOUT.stage(script, tok)
    if tok == nil then return end
    staged[#staged + 1] = { script = script, tok = tok }
end

--- 要求の出口で記憶を確定する。仮置きはいつも空にする
--- @param req table
--- @param response string|nil
function CHOICE_TIMEOUT.commit_returned(req, response)
    local list = staged
    staged = {}
    if type(req) ~= "table" or type(req.method) ~= "string" or req.method:lower() == "notify" then return end
    if type(req.id) ~= "string" or req.id:sub(1, 2) ~= "On" then return end
    if CHOICE_SELECT[req.id] then store().choice_timeout = nil end
    if type(response) ~= "string" or response:match("^SHIORI/%S+ (%d+) ") ~= "200" then return end
    local memo
    for _, s in ipairs(list) do
        if cue_state().returned(req, response, s.script) then
            memo = s.tok.target and { target = s.tok.target, scope = s.tok.scope } or nil
        end
    end
    store().choice_timeout = memo
end

--- 確定した記憶を取り出して消す
--- @return ChoiceTimeoutMemo|nil
function CHOICE_TIMEOUT.take()
    local memo = store().choice_timeout
    store().choice_timeout = nil
    return memo
end

return CHOICE_TIMEOUT
