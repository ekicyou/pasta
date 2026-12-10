--- @module pasta
--- PASTA公開APIモジュール
---
--- トランスパイラー出力から呼び出される公開APIを提供する。
--- このモジュールはpasta言語ランタイムのエントリーポイントとなる。
--- 各機能モジュールへのリダイレクト点として設計されている。

local ACTOR = require("pasta.actor")
local SCENE = require("pasta.scene")
local WORD = require("pasta.word")

--- @class Pasta 公開APIモジュール
local PASTA = {}

--- アクターを作成または取得する
--- @see pasta.actor.get_or_create
--- @type fun(name: string): Actor
PASTA.create_actor = ACTOR.get_or_create

--- シーンを登録し、グローバルシーンテーブルを返す
--- @see pasta.scene.create_scene
--- @type fun(base_name: string, local_name?: string, scene_func?: function): SceneTable
PASTA.create_scene = SCENE.create_scene

--- シーンの属性を倉に書く（生成コードが create_scene の行に続けて呼ぶ）
--- @see pasta.scene.set_attrs
--- @type fun(scene_table: SceneTable, local_name: string, items: SceneAttrItem[])
PASTA.set_scene_attrs = SCENE.set_attrs

--- グローバル単語ビルダーを作成
--- @see pasta.word.create_word
--- @type fun(key: string): WordBuilder
PASTA.create_word = WORD.create_word

--- 算術・連結の被演算子の変換（生成コードが呼ぶ）。pasta.act の ACT.num・ACT.str と同一関数
---   PASTA.num(op, v, desc?) -> number : nil は 0、変換できない値は警告して 0
---   PASTA.str(v, desc?) -> string     : nil は ""、変換できない値は警告して ""
--- pasta.act は初めて参照したときに読み込む（この init.lua の読み込みで act.lua のロード順を変えない）
--- @see pasta.act.num
--- @see pasta.act.str
local ACT_REDIRECTS = { num = true, str = true }
setmetatable(PASTA, {
    __index = function(t, key)
        if not ACT_REDIRECTS[key] then return nil end
        local f = require("pasta.act")[key]
        rawset(t, key, f)
        return f
    end,
})

--- 欄を辿る（表の記法の生成コードが呼ぶ）。途中が表でないか、欄が無ければ nil
---
--- 数のキーは数で引き、無ければ同じ数字の文字列で引く。数字だけの文字列のキー（"01" など）は、
--- 数（1）で引き、無ければ書いたままの文字列で引く。ほかの文字列はそのまま引く。
--- キーが文字列でも数でもなければ nil。メタテーブルは通さない（rawget）
---@param base any
---@param ... string|number
---@return any
function PASTA.field(base, ...)
    local value = base
    for i = 1, select("#", ...) do
        if type(value) ~= "table" then return nil end
        local key = select(i, ...)
        local found
        if type(key) == "number" then
            found = rawget(value, key)
            if found == nil then found = rawget(value, tostring(key)) end
        elseif type(key) == "string" then
            if key:match("^%d+$") then found = rawget(value, tonumber(key)) end
            if found == nil then found = rawget(value, key) end
        else
            return nil
        end
        value = found
    end
    return value
end

--- シーン辞書を最終化する（スタブ実装）
---
--- scene_dic.lua から呼び出される。Rust側の register_finalize_scene() で上書きされる。
--- @return nil
function PASTA.finalize_scene()
end

return PASTA
