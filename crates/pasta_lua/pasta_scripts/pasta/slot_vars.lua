--- @module pasta.slot_vars
--- スロット変数の見分け・写す口・戻す口・TOML に書ける写し
---
--- 写しの物差しは @pasta_persistence の save（Lua の値 → TOML の値）と同じ分類にする。
--- どの口も pasta.save の表を取り替えず、pasta_ で始まる名前に触れない。

local SLOT_VARS = {}

-- 保存ファイルの 32 段から、スロットの入れ物（pasta.save → pasta_slots → キー → slot）の 4 段を引いた
local MAX_DEPTH = 28

local SLOT_JA = "スロット"

--- 起動の間に警告した道筋
--- @type table<string, boolean>
local warned = {}

-- copy_shared の写しで、写す時に何かを外した名前を持つ欄（文字列でないので変数の名前と重ならない）
local SKIPPED = {}

local function save() return require("pasta.save") end

--- @param name any
--- @return boolean
function SLOT_VARS.is_slot(name)
    if type(name) ~= "string" then return false end
    return name:sub(1, #SLOT_JA) == SLOT_JA or name:sub(1, 5) == "slot_"
end

local function is_reserved(name)
    return name:sub(1, 6) == "pasta_"
end

local function positive_int(k)
    return type(k) == "number" and k >= 1 and k == math.floor(k) and k < 2 ^ 63
end

local convert

--- @return integer|nil, integer, integer, string|nil
local function count_keys(t)
    local strings, ints, max_int = 0, 0, 0
    for k in next, t do
        if type(k) == "string" then
            strings = strings + 1
        elseif positive_int(k) then
            ints = ints + 1
            if k > max_int then max_int = k end
        else
            return nil, 0, 0, "non-string key (" .. type(k) .. ")"
        end
    end
    return strings, ints, max_int
end

local function convert_empty(t)
    -- 空の表の [] と {} は、Lua から見えない配列の印だけが分ける
    local ok, persistence = pcall(require, "@pasta_persistence")
    if ok and type(persistence) == "table" and persistence.empty_like then return persistence.empty_like(t) end
    return {}
end

local function convert_named(t, depth, ancestors, path, dropped)
    local out = {}
    for k, v in next, t do
        local key_path = path .. "." .. k
        local mark = #dropped
        local c, reason = convert(v, depth + 1, ancestors, key_path, dropped)
        if c ~= nil then
            out[k] = c
        else
            for i = #dropped, mark + 1, -1 do dropped[i] = nil end
            dropped[#dropped + 1] = { path = key_path, reason = reason }
        end
    end
    return out
end

local function convert_array(t, n, depth, ancestors, path, dropped)
    local out = {}
    for i = 1, n do
        local c, reason = convert(rawget(t, i), depth + 1, ancestors, path .. "[" .. i .. "]", dropped)
        if c == nil then return nil, reason end
        out[i] = c
    end
    return out
end

--- @return table|nil, string|nil
local function convert_table(t, depth, ancestors, path, dropped)
    local strings, ints, max_int, bad_key = count_keys(t)
    if strings == nil then return nil, bad_key end
    if strings > 0 and ints > 0 then return nil, "table mixes array items and named keys" end
    if strings == 0 and ints == 0 then return convert_empty(t) end
    if strings > 0 then return convert_named(t, depth, ancestors, path, dropped) end
    if max_int ~= ints then return nil, "hole in array" end
    return convert_array(t, ints, depth, ancestors, path, dropped)
end

--- @return any, string|nil
convert = function(value, depth, ancestors, path, dropped)
    local ty = type(value)
    if ty == "string" or ty == "number" or ty == "boolean" then return value end
    if ty ~= "table" then return nil, "unsupported value type (" .. ty .. ")" end
    if ancestors[value] then return nil, "recursive table" end
    if depth > MAX_DEPTH then return nil, "nested deeper than " .. MAX_DEPTH .. " levels" end
    ancestors[value] = true
    local out, reason = convert_table(value, depth, ancestors, path, dropped)
    ancestors[value] = nil
    return out, reason
end

--- 写しと、何かを外したかを返す。外した道筋は 1 回だけ警告する
--- @return any, boolean
local function writable_root(value, where, depth)
    local dropped = {}
    local out, reason = convert(value, depth or 1, {}, where, dropped)
    if out == nil then dropped = { { path = where, reason = reason } } end
    for _, d in ipairs(dropped) do
        if not warned[d.path] then
            warned[d.path] = true
            require("@pasta_log").warn(string.format("SLOT_VARS - dropped unwritable value: %s (%s)", d.path, d.reason))
        end
    end
    return out, #dropped > 0
end

--- 値の、TOML に書ける深い写し。書けない値は nil（where は警告に出す道筋）
--- 段は変数そのものを 1 と数える。変数を入れた表を渡す時は、その表の段を depth に渡す
--- （変数の表は 0、控え全体は -1）
--- @param value any
--- @param where string
--- @param depth integer|nil
--- @return any
function SLOT_VARS.writable(value, where, depth)
    return (writable_root(value, where, depth))
end

local function names(pred)
    local list = {}
    for k in next, save() do
        if type(k) == "string" and pred(k) then list[#list + 1] = k end
    end
    return list
end

local function is_shared(k)
    return not SLOT_VARS.is_slot(k) and not is_reserved(k)
end

--- 今のスロット変数だけの深い写し
--- @return table<string, any>
function SLOT_VARS.copy()
    local s, out = save(), {}
    for _, k in ipairs(names(SLOT_VARS.is_slot)) do out[k] = SLOT_VARS.writable(s[k], k) end
    return out
end

--- スロット変数を全部消してから写しを入れる（pasta.save の表は取り替えない）
--- @param values table<string, any>
function SLOT_VARS.restore(values)
    local s = save()
    for _, k in ipairs(names(SLOT_VARS.is_slot)) do s[k] = nil end
    for k, v in next, values do
        if SLOT_VARS.is_slot(k) then s[k] = SLOT_VARS.writable(v, k) end
    end
end

--- スロット変数でも pasta_ で始まる名前でもないグローバル変数の深い写し（頭出しの前に取る）
--- @return table<string, any>
function SLOT_VARS.copy_shared()
    local s, out, skipped = save(), {}, {}
    for _, k in ipairs(names(is_shared)) do
        local c, lost = writable_root(s[k], k)
        if lost then skipped[k] = true else out[k] = c end
    end
    out[SKIPPED] = skipped
    return out
end

--- copy_shared の写しへ戻す（今在って写しに無い名前は消す）
--- @param values table<string, any>
function SLOT_VARS.restore_shared(values)
    local s, skipped = save(), values[SKIPPED] or {}
    for _, k in ipairs(names(is_shared)) do
        if not skipped[k] and values[k] == nil then s[k] = nil end
    end
    for k, v in next, values do
        if type(k) == "string" and is_shared(k) then s[k] = SLOT_VARS.writable(v, k) end
    end
end

return SLOT_VARS
