--- @module pasta.play
--- 走り方（トーク・演劇・設定）を柱から受け取り、再生の状態を持つ

---@alias PlayMode "トーク"|"演劇"|"設定"

---@class PlayHere
---@field global string        グローバルシーンの登録名
---@field local_key string     ローカルの登録名（グローバル自身は "__start__"）
---@field scene_name string    書いた名前
---@field local_scene_name string|nil

local PLAY = {}

-- 読み直したモジュールを使うよう、呼ぶたびに引く
local function store() return require("pasta.store") end

PLAY.MODE = { TALK = "トーク", STAGE = "演劇", SETTING = "設定" }

local MODE_KEYS = { ["再生モード"] = true, play_mode = true }

local seek_receivers = {}
local stage_start_receivers = {}

-- 階層（ファイル属性を含むグローバル → ローカル）で最後に宣言された再生モード
local function declared_mode(global, local_key)
    local by_local = store().scene_attrs[global] or {}
    local mode
    local keys = { "__start__" }
    if local_key ~= "__start__" then keys[2] = local_key end
    for _, key in ipairs(keys) do
        for _, item in ipairs(by_local[key] or {}) do
            if item.op == nil and MODE_KEYS[item.key] then mode = item.value end
        end
    end
    return mode
end

--- 区切る act に印を付ける（EVENT.drive と中断の act から）
---@param act table
function PLAY.drive(act)
    act._play_driven = true
    act._play_mode = act._play_mode or store().play.mode
end

--- 区切る act で、走り方が演劇か設定か
---@param act table
---@return boolean
function PLAY.stepping(act)
    return act._play_driven == true and act._play_mode ~= nil and act._play_mode ~= PLAY.MODE.TALK
end

--- 確定した走り方が演劇か設定か（門と探し方が見る）
---@return boolean
function PLAY.stepping_now()
    return store().play.mode ~= PLAY.MODE.TALK
end

--- 柱の着いた時の知らせの受け手（PILLAR.on_arrive に登録する）
---@param notice table PILLAR の知らせ（phase・global・local_key・scene_name・local_scene_name・act）
function PLAY.on_mode_arrive(notice)
    local act = notice.act
    if notice.phase ~= "仮" or type(act) ~= "table" then return end
    local local_key = notice.local_key or "__start__"
    local mode = declared_mode(notice.global, local_key)
    if mode ~= nil then act._play_mode = mode end
    act._play_here = {
        global = notice.global,
        local_key = local_key,
        scene_name = notice.scene_name,
        local_scene_name = notice.local_scene_name,
    }
    act._play_line = 0
end

--- 次の ID（十進の文字列）
---@return string
function PLAY.next_id()
    local play = store().play
    play.seq = play.seq + 1
    return tostring(play.seq)
end

--- 読込と巻き戻しの口: 階層に値が無ければ演劇
---@param declared PlayMode|nil
---@return PlayMode
function PLAY.mode_for_restore(declared)
    return declared or PLAY.MODE.STAGE
end

--- 頭出しの間かを聞く口（後の spec が登録する。真なら 1 本を捨てて先へ走る）
---@param fn fun(act: table, here: PlayHere, line: integer): boolean
function PLAY.on_seek(fn)
    seek_receivers[#seek_receivers + 1] = fn
end

--- 演劇が始まった知らせ（トークから演劇へ確定した時）
---@param fn fun(here: PlayHere)
function PLAY.on_stage_start(fn)
    stage_start_receivers[#stage_start_receivers + 1] = fn
end

--- 柱の着いた時の知らせに受け手を登録する（PILLAR._reset の後にテストが呼び直す）
function PLAY._register()
    require("pasta.pillar").on_arrive(PLAY.on_mode_arrive)
end

PLAY._register()

return PLAY
