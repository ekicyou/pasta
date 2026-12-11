--- @module pasta.save
--- 永続化データモジュール
---
--- 最初に require された時点で @pasta_persistence.load() により読み込まれ、セッションを跨いで保持される。
--- act.save（act:init_scene の戻り値 save）から参照可能。ランタイムの Drop 時に自動保存される。

local persistence = require("@pasta_persistence")

--- 永続化データをロードして返す
--- @return table 永続化データテーブル
local save = persistence.load()
-- 作者が ＄＊名前 で読む予約の値は、読み込みで必ず値を持たせる。既読スキップモードは起動ごとに切から
save["既読スキップモード"] = "切"
for key, value in pairs({
    ["クリック待ちモード"] = "クリック",
    ["クリック待ち時間"] = 3000,
    pasta_volume_music = 100,
    pasta_volume_effect = 100,
    pasta_volume_voice = 100,
}) do
    if save[key] == nil then save[key] = value end
end

return save
