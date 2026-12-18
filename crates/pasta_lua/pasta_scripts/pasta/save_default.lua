--- @module pasta.save_default
--- グローバル変数の既定値（pasta の 5 つに pasta.toml の [save.default] を重ねた表）を値の無いキーへ入れる。
---
--- 入れ先は引数で受け、pasta.save を require しない（pasta.save の本体から呼ぶため）。
--- 既読スキップモードは毎回 切 にするので表に入れない（pasta.save が持つ）。

local DEFAULTS = {
    ["クリック待ちモード"] = "クリック",
    ["クリック待ち時間"] = 3000,
    pasta_volume_music = 100,
    pasta_volume_effect = 100,
    pasta_volume_voice = 100,
}

local ok, config = pcall(require, "@pasta_config")
local author = ok and type(config) == "table" and type(config.save) == "table" and config.save.default
if type(author) == "table" then
    for key, value in pairs(author) do DEFAULTS[key] = value end
end

local SAVE_DEFAULT = {}

--- target のキーのうち、値が nil で pred(key) が真（pred が nil なら全部）のものへ既定値を入れる
--- @param target table pasta.save の表か、スロットの写し cp.slot
--- @param pred fun(key: string): boolean|nil
function SAVE_DEFAULT.fill(target, pred)
    for key, value in pairs(DEFAULTS) do
        if target[key] == nil and (pred == nil or pred(key)) then
            target[key] = value
        end
    end
end

return SAVE_DEFAULT
