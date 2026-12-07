---@module pasta.shiori.event.choice_select
--- OnChoiceSelectEx デフォルトハンドラ
---
--- SSP が発火する OnChoiceSelectEx を受信し、選択IDでシーンを自動ルーティングする。
--- 明示的な ＊OnChoiceSelectEx シーンが存在すれば優先実行する。
--- マッチシーンが見つかればコルーチンを返し、見つからなければ nil を返す（204 委譲）。
--- 名前に合うシーンはあるが条件を満たす候補が無ければ止まるエラーを投げる（SCENE_UNMET）。
--- ゴースト開発者は REG.OnChoiceSelectEx を上書きしてカスタムハンドラを設定可能。

local REG = require("pasta.shiori.event.register")
local SCENE = require("pasta.scene")
local CHOICE_ROUTE = require("pasta.choice_route")

--- 選択IDの Reference インデックス
--- ukadoc 仕様: \q[title,id] → Reference0=title, Reference1=id
--- SSP 実装差異があれば定数変更で吸収する
local CHOICE_ID_REF_INDEX = 1
--- 選択肢を出したグローバルシーン名の Reference インデックス（\q[title,id,scope] → Reference2）
local CHOICE_SCOPE_REF_INDEX = 2

---OnChoiceSelectEx デフォルトハンドラ
---明示シーン優先 → 選択ID前方一致検索 → 非マッチ時 nil（204 委譲）
---@param act ShioriAct actオブジェクト（act.req でリクエスト情報にアクセス可能）
---@return thread|nil シーンコルーチン、またはnil
REG.OnChoiceSelectEx = REG.OnChoiceSelectEx or function(act)
    -- 明示的 ＊OnChoiceSelectEx シーンが存在すれば優先実行。イベントとして扱い、条件漏れなら次へ
    local explicit = SCENE.co_exec(act, "OnChoiceSelectEx", nil, nil)
    if explicit then
        return explicit
    end

    local ref = act.req.reference
    if not ref then
        return nil
    end
    local choice_id = ref[CHOICE_ID_REF_INDEX]
    if not choice_id or choice_id == "" then
        return nil
    end

    return CHOICE_ROUTE.route(act, choice_id, ref[CHOICE_SCOPE_REF_INDEX], "OnChoiceSelectEx")
end

return REG
