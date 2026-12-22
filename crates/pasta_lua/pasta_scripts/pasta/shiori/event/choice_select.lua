---@module pasta.shiori.event.choice_select
--- 選択肢（OnChoiceSelectEx）とリンク（OnAnchorSelectEx）のクリックを飛び先へ送るデフォルトハンドラ
---
--- SSP が発火するイベントを受信し、選択ID（飛び先）でシーンを自動ルーティングする。
--- イベントと同じ名前の明示的なシーン（＊OnChoiceSelectEx・＊OnAnchorSelectEx）が存在すれば優先実行する。
--- マッチシーンが見つかればコルーチンを返し、見つからなければ nil を返す（204 委譲）。
--- 名前に合うシーンはあるが条件を満たす候補が無ければ止まるエラーを投げる（SCENE_UNMET）。
--- ゴースト開発者は REG.OnChoiceSelectEx・REG.OnAnchorSelectEx を上書きしてカスタムハンドラを設定可能。

local REG = require("pasta.shiori.event.register")
local SCENE = require("pasta.scene")
local CHOICE_ROUTE = require("pasta.choice_route")

--- 選択IDの Reference インデックス
--- ukadoc 仕様: \q[title,id] → Reference0=title, Reference1=id（\_a[id] のクリックも同じ並び）
--- SSP 実装差異があれば定数変更で吸収する
local CHOICE_ID_REF_INDEX = 1
--- 選択肢・リンクを出したグローバルシーン名の Reference インデックス（\q[title,id,scope]・\_a[id,scope] → Reference2）
local CHOICE_SCOPE_REF_INDEX = 2

---イベント名ごとのデフォルトハンドラを作る
---明示シーン優先 → 選択ID前方一致検索 → 非マッチ時 nil（204 委譲）
---@param event string イベント名（明示シーン名と失敗表記の主語の頭）
---@return fun(act: ShioriAct): thread|nil
local function select_handler(event)
    return function(act)
        -- 明示的なシーンが存在すれば優先実行。イベントとして扱い、条件漏れなら次へ
        local explicit = SCENE.co_exec(act, event, nil, nil)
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

        return CHOICE_ROUTE.route(act, choice_id, ref[CHOICE_SCOPE_REF_INDEX], event)
    end
end

REG.OnChoiceSelectEx = REG.OnChoiceSelectEx or select_handler("OnChoiceSelectEx")
REG.OnAnchorSelectEx = REG.OnAnchorSelectEx or select_handler("OnAnchorSelectEx")

return REG
