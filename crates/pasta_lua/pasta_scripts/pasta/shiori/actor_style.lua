--- @module pasta.shiori.actor_style
--- アクターの装い（`actor.font`）の出し入れの殻（計算は `@pasta_sakura_script` の `_internal`）
---
--- 話者の切り替えで出す戻すタグ（`\f[default]`）と装いのタグを返し（switch）、
--- 内側のトークンの変換後の文字列で、引数の無い `\c`・`\x` の直後に装いを出し直す（through）。
--- いずれも引数で受け取ったビルドごとの状態テーブルをその場で更新する。
--- モジュール自身は状態を持たず、STORE を require せず、@pasta_* は `@pasta_sakura_script` だけを読む。

local INTERNAL = require("@pasta_sakura_script")._internal
    or error("@pasta_sakura_script に _internal が無い（替え玉には本物の _internal を入れる）")
local switch = INTERNAL.style_switch
local through = INTERNAL.style_through

local STYLE = {}

--- ビルドごとの空の装いの状態を生成する
--- @type fun(): table ActorStyleState { used, styled, any }
STYLE.new = INTERNAL.style_new

--- 話者の切り替えで出すタグ（`\p[spot]` と立ち絵の復旧の後に置く）
--- @param state table ActorStyleState（その場で更新する）
--- @param actor table 切り替え先アクター
--- @param spot integer 解決済みスポット
--- @return string 戻すタグと装いのタグ。何も要らなければ ""
function STYLE.switch(state, actor, spot)
    return switch(state, actor and actor.font, spot)
end

--- 内側のトークンを変換した文字列を、出力の前に通す
--- @param state table ActorStyleState（その場で更新する）
--- @param actor table|nil グループの話者（nil は話し手なしのグループ）
--- @param spot integer|nil 現在のスポット
--- @param s string 変換後の文字列
--- @return string 装いのあるアクターなら引数の無い `\c`・`\x` の直後に装いを差し込んだ文字列。それ以外は s
function STYLE.through(state, actor, spot, s)
    if not state.any or not actor then
        return s
    end
    return through(state, true, actor.font, spot, s)
end

return STYLE
