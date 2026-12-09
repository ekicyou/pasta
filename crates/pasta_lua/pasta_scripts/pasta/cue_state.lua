--- @module pasta.cue_state
--- 残る命令の確定した値と区分ごとの音量を持つ
---
--- 確定した値は STORE.cue_state（読み込みで空）、音量は pasta.save の予約名 pasta_volume_* に置く。
--- 組み立てた 1 本の仮の値は stage で仮置きし、要求の出口の commit_returned で返した物だけを確定する。

local function store()
    return require("pasta.store")
end

local function save()
    return require("pasta.save")
end

--- @class CueValue
--- @field head string[]
--- @field target string|nil
--- @field args string[]           「無い」は空の配列
--- @field actor boolean|nil       位置・重ね順・大きさ・透明度

local CUE_STATE = {}

local VOLUME_KEYS = {
    ["曲"] = "pasta_volume_music",
    ["効果音"] = "pasta_volume_effect",
    ["声"] = "pasta_volume_voice",
}

--- @type { script: string, pending: table<string, CueValue> }[]
local staged = {}

local function deep_copy(v)
    if type(v) ~= "table" then return v end
    local t = {}
    for k, x in pairs(v) do
        t[k] = deep_copy(x)
    end
    return t
end

local function valid_volume(n)
    return type(n) == "number" and n >= 0 and n <= 100
end

--- 頭と対象（音量は区分）から鍵を作る
--- @param def CueDef
--- @param target string|nil
--- @param args string[]
--- @return string
function CUE_STATE.key_of(def, target, args)
    if def.known == "音量" then
        return "音量@" .. tostring(args[1] or "")
    end
    return table.concat(def.head, ",") .. "@" .. (target or "")
end

--- 確定した値を引く
--- @param key string
--- @return CueValue|nil
function CUE_STATE.get(key)
    return store().cue_state[key]
end

--- 組み立てた 1 本の仮の値を、返す文字列と組で仮置きする
--- @param script string
--- @param pending table<string, CueValue>
function CUE_STATE.stage(script, pending)
    staged[#staged + 1] = { script = script, pending = pending }
end

--- 仮の値をまとめて確定し、音量は予約グローバル変数へも書く
--- @param pending table<string, CueValue>
function CUE_STATE.commit(pending)
    for key, value in pairs(pending) do
        store().cue_state[key] = deep_copy(value)
        local save_key = key:sub(1, #"音量@") == "音量@" and VOLUME_KEYS[value.args[1]]
        local n = save_key and tonumber(value.args[2])
        if valid_volume(n) then
            save()[save_key] = n
        end
    end
end

local function is_notify(req)
    return type(req) ~= "table" or type(req.method) ~= "string" or req.method:lower() == "notify"
end

local function status_of(response)
    return type(response) == "string" and response:match("^SHIORI/%S+ (%d+) ")
end

--- NOTIFY でない 200 の応答に、組み立てた文字列が入ったか（CR・LF は空白として比べる）
--- @param req table
--- @param response string|nil
--- @param script string
--- @return boolean
function CUE_STATE.returned(req, response, script)
    if is_notify(req) or status_of(response) ~= "200" or type(script) ~= "string" then return false end
    -- RES.build は Value の CR・LF を空白にする
    return response:find((script:gsub("[\r\n]", " ")), 1, true) ~= nil
end

--- 要求の出口で、NOTIFY でなく 200 の本文に入った仮置きだけを確定する。仮置きはいつも空にする
--- 空の文字列の仮置き（タグを出さない値だけの 1 本）は、NOTIFY でない 200・204 の応答の時に確定する
--- @param req table
--- @param response string|nil
function CUE_STATE.commit_returned(req, response)
    local list = staged
    staged = {}
    if is_notify(req) then return end
    local status = status_of(response)
    for _, s in ipairs(list) do
        if s.script == "" then
            if status == "200" or status == "204" then CUE_STATE.commit(s.pending) end
        elseif CUE_STATE.returned(req, response, s.script) then
            CUE_STATE.commit(s.pending)
        end
    end
end

--- 確定した値の深い写し
--- @return table<string, CueValue>
function CUE_STATE.values()
    return deep_copy(store().cue_state)
end

--- アクターに付く値だけの深い写し
--- @return table<string, CueValue>
function CUE_STATE.snapshot_actor()
    return CUE_STATE.snapshot(true)
end

--- 確定した値のうち、アクターに付く物（actor が真）か付かない物（偽）の写し
--- @param actor boolean
--- @return table<string, CueValue>
function CUE_STATE.snapshot(actor)
    local t = {}
    for key, value in pairs(store().cue_state) do
        if (value.actor and true or false) == actor then
            t[key] = deep_copy(value)
        end
    end
    return t
end

--- アクターに付く値を消してから、渡された写しを置き直す
--- @param tbl table<string, CueValue>
function CUE_STATE.restore_actor(tbl)
    for key, value in pairs(store().cue_state) do
        if value.actor then
            store().cue_state[key] = nil
        end
    end
    for key, value in pairs(tbl or {}) do
        store().cue_state[key] = deep_copy(value)
    end
end

local function is_volume(key)
    return key:sub(1, #"音量@") == "音量@"
end

--- アクターに付かない値を消してから、渡された写しを置き直す。音量は保存した値なので触らない
--- @param tbl table<string, CueValue>
function CUE_STATE.restore_cues(tbl)
    for key, value in pairs(store().cue_state) do
        if not value.actor and not is_volume(key) then
            store().cue_state[key] = nil
        end
    end
    for key, value in pairs(tbl or {}) do
        if not value.actor and not is_volume(key) then
            store().cue_state[key] = deep_copy(value)
        end
    end
end

--- 区分（曲・効果音・声）の音量。無い・数でない・範囲の外は 100
--- @param category string
--- @return number
function CUE_STATE.volume(category)
    local key = VOLUME_KEYS[category]
    local n = key and save()[key]
    if valid_volume(n) then return n end
    return 100
end

return CUE_STATE
