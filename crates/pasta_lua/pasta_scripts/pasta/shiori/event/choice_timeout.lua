---@module pasta.shiori.event.choice_timeout
--- OnChoiceTimeout デフォルトハンドラ
---
--- 最後に返した選択肢に時間切れの飛び先があれば、その名前のシーンを出したグローバルシーンのローカル → グローバルの順に探して走らせる。
--- 名前に合うシーンが無ければ nil を返す（204 委譲。作者の ＊OnChoiceTimeout へは落ちない）。
--- 飛び先が無ければ作者の ＊OnChoiceTimeout シーンを探す。
--- ゴースト開発者は REG.OnChoiceTimeout を上書きしてカスタムハンドラを設定可能。

local REG = require("pasta.shiori.event.register")
local SCENE = require("pasta.scene")
local CHOICE_ROUTE = require("pasta.choice_route")
local CHOICE_TIMEOUT = require("pasta.choice_timeout")

---@param act ShioriAct
---@return thread|nil
REG.OnChoiceTimeout = REG.OnChoiceTimeout or function(act)
    local memo = CHOICE_TIMEOUT.take()
    if memo then
        return CHOICE_ROUTE.route(act, memo.target, memo.scope, "OnChoiceTimeout", memo)
    end
    return SCENE.co_exec(act, "OnChoiceTimeout", nil, nil)
end

return REG
