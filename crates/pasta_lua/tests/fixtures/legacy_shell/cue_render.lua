--- @module pasta.shiori.cue_render
--- 組み立ての中で cue のトークンをタグの文字列にする

local TAG = require("pasta.shiori.tag")
local CUE = require("pasta.cue")
local BASEWARE = require("pasta.baseware")
local CUE_STATE = require("pasta.cue_state")
local FAILURE = require("pasta.failure")

--- @class CueRenderCtx
--- @field instant boolean
--- @field pending table<string, CueValue>
--- @field emitted boolean
--- @field cue_only boolean
--- @field cue_seen boolean

local CUE_RENDER = {}

local GATED_HEADS = { play = true, parallel = true }

local function copy_list(t)
    local out = {}
    for i, v in ipairs(t) do out[i] = v end
    return out
end

local function same_args(a, b)
    if #a ~= #b then return false end
    for i = 1, #a do
        if a[i] ~= b[i] then return false end
    end
    return true
end

local function set_of(list)
    local s = {}
    for _, v in ipairs(list) do s[v] = true end
    return s
end

local function same_set(a, b)
    local sa, sb = set_of(a), set_of(b)
    for v in pairs(sa) do
        if not sb[v] then return false end
    end
    for v in pairs(sb) do
        if not sa[v] then return false end
    end
    return true
end

-- 環境音は順を見ない集まりで比べる
local function same_value(known, a, b)
    if known == "環境音" then return same_set(a, b) end
    return same_args(a, b)
end

-- 頭・対象・引数の順に並べたタグ。対象が無ければ欄を置かない
local function generic(c)
    local token = c.token
    local parts = copy_list(token.def.head)
    if token.target ~= nil then parts[#parts + 1] = token.target end
    for _, a in ipairs(token.args) do parts[#parts + 1] = a end
    return TAG.bang(parts)
end

local function nothing() return "" end

local function playing(c, key)
    local v = c.pending[key] or CUE_STATE.get(key)
    return v and v.args or {}
end

local function volume_of(c, category)
    local v = c.pending["音量@" .. category]
    local n = v and tonumber(v.args[2])
    if n then return n end
    return CUE_STATE.volume(category)
end

local function option(name, n)
    return TAG.bang({ "sound", "option", name, "--volume=" .. TAG.num(n) })
end

-- 鳴らすタグと、区分の音量が 100 でなければ直後の音量の指定
local function sound(c, verb, name, category)
    local n = volume_of(c, category)
    local out = TAG.bang({ "sound", verb, name })
    if n ~= 100 then out = out .. option(name, n) end
    return out
end

local VOLUME_TARGETS = { ["曲"] = "曲@", ["効果音"] = "環境音@" }

-- 対象のスコープへ移って出し、今の吹き出しが在ればそこへ戻る
local function at_spot(c, body)
    local spot = c.spots[c.token.target]
    if spot == c.cur_spot then return body end
    local out = string.format("\\p[%d]", spot) .. body
    if c.cur_spot ~= nil then out = out .. string.format("\\p[%d]", c.cur_spot) end
    return out
end

local function zorder_of(c, actor)
    if actor == c.token.target then return tonumber(c.token.args[1]) or 0 end
    local key = CUE_STATE.key_of(c.token.def, actor)
    local v = c.pending[key] or CUE_STATE.get(key)
    return v and tonumber(v.args[1]) or 0
end

-- 意味を知る名前ごとの既定の形。返す 2 つ目が真なら仮の値を変えない。無い名前は generic
local FORMS = {
    ["曲"] = function(c)
        local out = {}
        local old = c.prev and c.prev.args[1]
        if old then out[#out + 1] = TAG.bang({ "sound", "stop", old }) end
        local new = c.token.args[1]
        if new then out[#out + 1] = sound(c, "loop", new, "曲") end
        return table.concat(out)
    end,
    ["環境音"] = function(c)
        local old = c.prev and c.prev.args or {}
        local new = c.token.args
        local new_set, old_set = set_of(new), set_of(old)
        local out = {}
        for _, name in ipairs(old) do
            if not new_set[name] then out[#out + 1] = TAG.bang({ "sound", "stop", name }) end
        end
        for _, name in ipairs(new) do
            if not old_set[name] then out[#out + 1] = sound(c, "loop", name, "効果音") end
        end
        return table.concat(out)
    end,
    ["効果音"] = function(c)
        return sound(c, "play", c.token.args[1], "効果音")
    end,
    ["音量"] = function(c)
        local key = VOLUME_TARGETS[c.token.args[1]]
        if not key then return "" end
        local n = tonumber(c.token.args[2])
        local out = {}
        for _, name in ipairs(playing(c, key)) do
            out[#out + 1] = option(name, n)
        end
        return table.concat(out)
    end,
    ["待つ"] = function(c)
        return string.format("\\_w[%d]", math.max(0, math.floor(tonumber(c.token.args[1]) or 0)))
    end,
    ["位置"] = function(c)
        local x, y = c.token.args[1], c.token.args[2]
        if not x then return "" end
        return at_spot(c, TAG.bang({ "move", "--X=" .. x, "--Y=" .. y,
            "--base=screen", "--base-offset=left.top", "--move-offset=left.top" }))
    end,
    ["大きさ"] = function(c)
        return at_spot(c, TAG.bang({ "set", "scaling", c.token.args[1] or "100" }))
    end,
    ["透明度"] = function(c)
        return at_spot(c, TAG.bang({ "set", "alpha", c.token.args[1] or "100" }))
    end,
    ["重ね順"] = function(c)
        local list = {}
        for actor, spot in pairs(c.spots) do
            list[#list + 1] = { spot = spot, n = zorder_of(c, actor) }
        end
        table.sort(list, function(a, b)
            if a.n ~= b.n then return a.n > b.n end
            return a.spot < b.spot
        end)
        local parts = { "set", "zorder" }
        for _, e in ipairs(list) do parts[#parts + 1] = TAG.num(e.spot) end
        return "\\![reset,zorder]" .. (#list > 0 and TAG.bang(parts) or "")
    end,
    ["舞台"] = nothing,
    ["転換"] = nothing,
}

local NEEDS_SPOT = { ["位置"] = true, ["大きさ"] = true, ["透明度"] = true, ["重ね順"] = true }

local function no_spot(token)
    return FAILURE.notation({
        label = FAILURE.LABEL.CUE_NO_SPOT,
        subject = token.target,
        warning = string.format("act:cue - actor has no spot: cue='%s', actor='%s'",
            token.def.name, tostring(token.target)),
    }) or ""
end

--- 1 回の組み立ての文脈を作る
--- @param opts { instant: boolean }|nil
--- @return CueRenderCtx
function CUE_RENDER.new(opts)
    local instant = true
    if opts and opts.instant == false then instant = false end
    return { instant = instant, pending = {}, emitted = false, cue_only = true, cue_seen = false }
end

-- 登録された形が在ればそれに、無ければ既定の形にする。2 つ目が真なら仮の値を変えない
local function shape(token, prev, spots, cur_spot, pending)
    local c = { token = token, prev = prev, spots = spots or {}, cur_spot = cur_spot, pending = pending }
    if NEEDS_SPOT[token.def.known] and c.spots[token.target] == nil then
        -- 全部書きは割り当てに無いアクターの覚えた値も積むので、作者の誤りでなく黙って飛ばす
        return token.force and "" or no_spot(token), true
    end
    local form = FORMS[token.def.known] or generic
    local custom = token.def.known and CUE.format_of(token.def.known)
    if not custom then return form(c) end
    return (custom({
        token = token,
        prev = prev,
        baseware = BASEWARE,
        spots = c.spots,
        cur_spot = cur_spot,
        default = function() return (form(c)) end,
    }))
end

local function value_of(token)
    return {
        head = copy_list(token.def.head),
        target = token.target,
        args = copy_list(token.args),
        actor = token.def.target_rule == "actor" or nil,
    }
end

--- cue のトークンをタグの文字列にする。出さない時は ""
--- @param ctx CueRenderCtx
--- @param token CueToken
--- @param spots table<string, integer>|nil アクター名 → スコープ
--- @param cur_spot integer|nil 今の吹き出し
--- @return string
function CUE_RENDER.render(ctx, token, spots, cur_spot)
    local def = token.def
    if not def.remain and not ctx.instant then return "" end

    local key, prev
    if def.remain then
        key = CUE_STATE.key_of(def, token.target, token.args)
        if token.quiet then
            ctx.pending[key] = value_of(token)
            return ""
        end
        prev = ctx.pending[key] or CUE_STATE.get(key)
        if prev and not token.force and same_value(def.known, prev.args, token.args) then return "" end
    end

    local out, keep_value = shape(token, prev, spots, cur_spot, ctx.pending)
    if key and not keep_value then ctx.pending[key] = value_of(token) end

    if GATED_HEADS[def.head[1]] and not BASEWARE.is_areka() then return "" end
    out = out or ""
    if out ~= "" then ctx.emitted = true end
    return out
end

return CUE_RENDER
