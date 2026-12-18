--- @module pasta.shiori.appearance
--- 外見状態（サーフェス・着せ替え）の観測・復旧の殻（計算は `@pasta_sakura_script` の `_internal`）
---
--- 出力済みさくらスクリプト文字列からサーフェス変更・スコープ切替タグを検出し（observe）、
--- アクター切替時の復旧タグ列を返す（restore）。
--- いずれも引数で受け取った状態テーブルをその場で更新する。
--- モジュール自身は状態を持たず、STORE を require せず、@pasta_* は `@pasta_sakura_script` だけを読む。
--- 出力文字列は読み取るのみで変更しない。

local INTERNAL = require("@pasta_sakura_script")._internal
    or error("@pasta_sakura_script に _internal が無い（替え玉には本物の _internal を入れる）")
local observe = INTERNAL.appearance_observe
local restore = INTERNAL.appearance_restore
local write_all = INTERNAL.appearance_write_all

local APPEARANCE = {}

--- 空の外見状態を生成する
--- @type fun(): table AppearanceState
APPEARANCE.new = INTERNAL.appearance_new

--- タグの読み取り（`_internal.tag_at` と同じ関数）
--- @type fun(s: string, i: integer): string|nil, string|nil, integer, string|nil
APPEARANCE.tag_at = INTERNAL.tag_at

--- 出力済み文字列を観測して状態へ反映する。text は変更しない。
--- @param state table AppearanceState
--- @param actor table|nil 発話アクター。nil はアクター未指定の生さくらスクリプト
--- @param spot integer|nil 発話アクターの解決済みスポット（actor が nil のとき不使用）
--- @param text string 出力した文字列
function APPEARANCE.observe(state, actor, spot, text)
    if not text:find("\\", 1, true) then
        return
    end
    local name
    if actor ~= nil then
        name = actor.name
    end
    observe(state, actor ~= nil, name, spot, text)
end

--- アクター切替時の復旧タグ列を返し、スポットの表示中状態を更新する。
--- @param state table AppearanceState
--- @param actor table 切替先アクター（name / surface / dressup を参照）
--- @param spot integer 解決済みスポットID
--- @param tokens table[] 切替先グループの内側トークン列（先頭タグ列の走査用・読み取りのみ）
--- @return string 復旧タグ列（復旧不要なら空文字列）
function APPEARANCE.restore(state, actor, spot, tokens)
    return restore(state, actor.name, actor.surface, actor.dressup, spot, tokens)
end

--- アクター 1 人の表情と着せ替えを全部書くタグ列（状態は変えない。組み立ての観測が進める）
---@param state table AppearanceState（今の画面の記録）
---@param actor table name・surface・dressup を読む
---@param spot integer そのアクターを置くスポット
---@param look table|nil 戻り先の記録（STORE.appearance.actors[name] の形。nil は既定）
---@return string
function APPEARANCE.write_all(state, actor, spot, look)
    return write_all(state, actor.surface, actor.dressup, spot, look)
end

return APPEARANCE
