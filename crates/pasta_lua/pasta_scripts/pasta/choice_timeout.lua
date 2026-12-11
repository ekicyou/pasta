--- @module pasta.choice_timeout
--- 選択肢の時間切れの飛び先と、枝へ引き継ぐローカル変数・引数を、最後に返したさくらスクリプトの分だけ覚える
---
--- 確定した値は STORE.choice_timeout と STORE.choice_carry（読み込みで空・保存しない）。書くのはこのモジュールだけ。

local function store()
    return require("pasta.store")
end

local function cue_state()
    return require("pasta.cue_state")
end

--- @class ChoiceTimeoutMemo
--- @field target string 飛び先の名前（書いたまま）
--- @field scope string|nil ！select を実行したグローバルシーンの登録名
--- @field var table|nil 選択肢を出した時のローカル変数の写し
--- @field args any[]|nil ！select を実行したシーンの引数

local CHOICE_TIMEOUT = {}

--- @type { script: string, tok: table|nil, choices: table[] }[]
local staged = {}

local CHOICE_SELECT = { OnChoiceSelect = true, OnChoiceSelectEx = true }

--- 組み立てた 1 本と、その最後の choice_timeout トークン・choice トークンを仮置きする（どちらも無ければ仮置きしない）
--- @param script string
--- @param tok table|nil
--- @param choices table[]|nil
function CHOICE_TIMEOUT.stage(script, tok, choices)
    choices = choices or {}
    if tok == nil and #choices == 0 then return end
    staged[#staged + 1] = { script = script, tok = tok, choices = choices }
end

local function memo_of(tok)
    if tok == nil or tok.target == nil then return nil end
    return { target = tok.target, scope = tok.scope, var = tok.var, args = tok.args }
end

local function carry_of(choices)
    local carry
    for _, c in ipairs(choices) do
        carry = carry or {}
        carry[c.target] = { var = c.var, args = c.args }
    end
    return carry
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
    if CHOICE_SELECT[req.id] or req.id == "OnChoiceTimeout" then store().choice_carry = nil end
    if type(response) ~= "string" or response:match("^SHIORI/%S+ (%d+) ") ~= "200" then return end
    local memo, carry
    for _, s in ipairs(list) do
        if cue_state().returned(req, response, s.script) then
            memo, carry = memo_of(s.tok), carry_of(s.choices)
        end
    end
    store().choice_timeout = memo
    store().choice_carry = carry
end

--- 確定した記憶を取り出して消す（枝へ引き継ぐ値も消す）
--- @return ChoiceTimeoutMemo|nil
function CHOICE_TIMEOUT.take()
    local s = store()
    local memo = s.choice_timeout
    s.choice_timeout, s.choice_carry = nil, nil
    return memo
end

--- 最後に返した選択肢のうち、飛び先が id の物が引き継ぐローカル変数と引数
--- @param id string
--- @return { var: table|nil, args: any[]|nil }|nil
function CHOICE_TIMEOUT.carried(id)
    local carry = store().choice_carry
    return carry and carry[id]
end

return CHOICE_TIMEOUT
