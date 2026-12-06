--- @module pasta.baseware
--- ベースウェアの名前と版を覚え、areka かどうかと版の比べを返す
---
--- basewareversion が届くたびに pasta.save の予約名 pasta_baseware_name・pasta_baseware_version へ上書きし、
--- 判定はいつも保存した値から読む。SHIORI を読み直してベースウェアが送り直さなくても同じ判定を返す。

local BASEWARE = {}

local function save()
    return require("pasta.save")
end

local function readable(s)
    return type(s) == "string" and s ~= "" and s or nil
end

--- "主.副.修正" を頭から読む。欠けた所は 0、読めなければ nil
local function parse(v)
    if type(v) ~= "string" then return nil end
    local major, rest = v:match("^(%d+)(.*)$")
    if not major then return nil end
    local minor, rest2 = rest:match("^%.(%d+)(.*)$")
    local patch = rest2 and rest2:match("^%.(%d+)")
    return { tonumber(major), tonumber(minor) or 0, tonumber(patch) or 0 }
end

--- ベースウェアの名前（basewareversion の Reference1）
--- @return string|nil
function BASEWARE.name()
    return readable(save().pasta_baseware_name)
end

--- ベースウェアの版（basewareversion の Reference0）。名前が読めない時は nil
--- @return string|nil
function BASEWARE.version()
    if not BASEWARE.name() then return nil end
    return readable(save().pasta_baseware_version)
end

--- ベースウェアが areka か（大小を区別しない。版は見ない）
--- @return boolean
function BASEWARE.is_areka()
    local name = BASEWARE.name()
    return name ~= nil and name:lower() == "areka"
end

--- ベースウェアの版が指定の版以上か。版が無い・読めない時は false
--- @param v string|number "1.2.3" か主の数
--- @param minor number|nil v が数の時の副
--- @param patch number|nil v が数の時の修正
--- @return boolean
function BASEWARE.at_least(v, minor, patch)
    local have = parse(BASEWARE.version())
    local want
    if type(v) == "number" then
        want = { v, minor or 0, patch or 0 }
    else
        want = parse(v)
    end
    if not have or not want then return false end
    for i = 1, 3 do
        if have[i] ~= want[i] then
            return have[i] > want[i]
        end
    end
    return true
end

--- basewareversion の名前と版を覚える。EVENT.fire の頭で呼ぶ
--- @param req table
function BASEWARE.observe(req)
    if req.id ~= "basewareversion" then return end
    local ref = req.reference or {}
    local s = save()
    s.pasta_baseware_version = ref[0]
    s.pasta_baseware_name = ref[1]
end

return BASEWARE
