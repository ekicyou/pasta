--- @module pasta.choice_route
--- 選択肢で選ばれた・時間切れになった名前を、出したシーンのローカル → グローバルの順に探し、出したシーンの続きとして走るシーンにする

local FAILURE = require("pasta.failure")

local CHOICE_ROUTE = {}

--- 選択肢の名前をシーンのコルーチンにする
--- @param act ShioriAct 条件の評価と最初の resume に使う
--- @param id string 探す名前
--- @param scope any 出したグローバルシーンの登録名（既知でなければ STORE.last_global_scene）
--- @param event string 失敗表記の主語の頭（"OnChoiceSelectEx"・"OnChoiceTimeout"）
--- @param carry { var: table|nil, args: any[]|nil }|nil 引き継ぐローカル変数と引数。省くと、最後に返した選択肢のうち飛び先が id の物
--- @return thread|nil 見つかればシーンのコルーチン、名前に合うシーンが無ければ nil
function CHOICE_ROUTE.route(act, id, scope, event, carry)
    -- 呼ぶたびに引くのは、pasta.scene・pasta.store を読み直したときに古い表を掴まないため
    local SCENE = require("pasta.scene")
    local STORE = require("pasta.store")
    -- 手書きの \q や Reference2 を返さないベースウェアでは scope が既知のグローバルシーン名にならない
    if not (type(scope) == "string" and SCENE.get_global_table(scope)) then
        scope = STORE.last_global_scene
    end
    carry = carry or require("pasta.choice_timeout").carried(id) or {}
    -- 枝の条件も、引き継いだローカル変数で見る
    if carry.var then require("pasta.shiori.act").carry_var(act, carry.var) end
    local result, miss = SCENE.search(id, scope, act)
    if not result then
        local global_miss
        result, global_miss = SCENE.search(id, nil, act)
        miss = miss or global_miss
    end
    if not result and miss == "unmet" then
        FAILURE.raise({ label = FAILURE.LABEL.SCENE_UNMET, subject = event .. " ＞" .. id })
    end
    if not result or type(result.func) ~= "function" then
        return nil
    end
    local fn, args = result.func, carry.args or {}
    -- act は EVENT.fire の初回 resume 時に渡される
    return SCENE.wrap(function(a) return fn(a, table.unpack(args)) end)
end

return CHOICE_ROUTE
