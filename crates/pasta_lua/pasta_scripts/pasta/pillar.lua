--- @module pasta.pillar
--- シーンの柱（＆名前：値）を階層から引き、打つ名前に絞って値を読む
---
--- 柱として打つ名前は、意味を知るト書き・別名表・登録された柱だけ。

--- @class PillarItem
--- @field name string
--- @field args (string|number)[]
--- @field registered boolean

local PILLAR = {}

-- 読み直したモジュールを使うよう、呼ぶたびに引く
local function cue() return require("pasta.cue") end
local function store() return require("pasta.store") end
local function scene() return require("pasta.scene") end

local DOLLAR = "＄"

--- 選び方の予約の 6 つ（pasta_core の PRIORITY_KEYS・WEIGHT_KEYS・ORDER_KEYS と同じ表）
--- @type table<string, true>
PILLAR.SELECT_KEYS = { ["優先"] = true, priority = true, ["重み"] = true, weight = true, ["順番"] = true, index = true }

local registered = {}
local arrive_receivers = {}
-- 未確定の着地を持つ act の集まり（要求の出口で見回る）。捨てた act の着地も取り消すため弱い表にしない
local open = {}
local next_id = 0

local function starts_with_dollar(name)
    return name:sub(1, #DOLLAR) == DOLLAR
end

local function is_alias(name)
    for _, alias in ipairs(cue().names().alias) do
        if alias == name then return true end
    end
    return false
end

local function is_pillar_name(name)
    return cue().KNOWN[name] ~= nil or registered[name] ~= nil or is_alias(name)
end

local function parse_value(value, quoted)
    if type(value) == "number" then return { value } end
    if type(value) ~= "string" then return {} end
    if quoted then
        if value == "" then return {} end
        return { value }
    end
    if value == "なし" then return {} end
    local args = {}
    for part in value:gsub("、", ","):gsub("，", ","):gmatch("[^,]+") do
        args[#args + 1] = part
    end
    return args
end

local function merge_decls(items, order, decls)
    for _, item in ipairs(items or {}) do
        local name = item.key
        if item.op == nil and type(name) == "string" and not starts_with_dollar(name) then
            if decls[name] == nil then order[#order + 1] = name end
            decls[name] = item
        end
    end
end

--- シーンの階層の柱の並び（登録に無ければ nil）
--- @param global string グローバルの登録名
--- @param local_key string|nil ローカルの登録名（nil は "__start__"）
--- @return PillarItem[]|nil
function PILLAR.collect(global, local_key)
    local_key = local_key or "__start__"
    if type(scene().get(global, local_key)) ~= "function" then return nil end
    local by_local = store().scene_attrs[global] or {}
    local order, decls = {}, {}
    merge_decls(by_local.__start__, order, decls)
    if local_key ~= "__start__" then
        merge_decls(by_local[local_key], order, decls)
    end
    local result = {}
    for _, name in ipairs(order) do
        if is_pillar_name(name) then
            local item = decls[name]
            result[#result + 1] = {
                name = name,
                args = parse_value(item.value, item.quoted),
                registered = registered[name] ~= nil,
            }
        end
    end
    return result
end

--- 柱を名前で登録する。予約の名前は拒んで偽、同じ名前の 2 度目は置き換えて警告する
--- @param name string
--- @param fn fun(act: table, args: (string|number)[]|nil, ctx: table)
--- @return boolean
function PILLAR.register(name, fn)
    local log = require("@pasta_log")
    if starts_with_dollar(name) or PILLAR.SELECT_KEYS[name] or cue().KNOWN[name] ~= nil or is_alias(name) then
        log.error(string.format("PILLAR.register - reserved name: name='%s'", name))
        return false
    end
    if registered[name] ~= nil then
        log.warn(string.format("PILLAR.register - replaced: name='%s'", name))
    end
    registered[name] = fn
    return true
end

-- 階層に無い残る命令のうち、覚えた値が在る物を引数なしで打って止める
local function stop_unwritten(act, written)
    local C = cue()
    local CUE_STATE = require("pasta.cue_state")
    local names = C.names()
    for _, list in ipairs({ names.known, names.alias }) do
        for _, name in ipairs(list) do
            local def = C.def(name)
            if not written[name] and def.remain and def.target_rule ~= "actor" and def.known ~= "音量" then
                local v = CUE_STATE.get(CUE_STATE.key_of(def, nil))
                if v and #v.args > 0 then C.push(act, name, nil, { n = 0 }) end
            end
        end
    end
end

--- ロードと巻き戻し: そのシーンの階層の柱を、今の 1 本へ打つ。シーンが登録に無ければ偽
--- @param act table
--- @param global string グローバルの登録名
--- @param local_key string|nil ローカルの登録名（nil は "__start__"）
--- @return boolean
function PILLAR.apply(act, global, local_key)
    local_key = local_key or "__start__"
    local items = PILLAR.collect(global, local_key)
    if items == nil then return false end
    local ctx = { load = true, global = global, local_key = local_key }
    local written = {}
    for _, item in ipairs(items) do
        written[item.name] = true
        if item.registered then
            registered[item.name](act, item.args, ctx)
        elseif cue().def(item.name).remain then
            cue().push(act, item.name, nil, item.args)
        end
    end
    stop_unwritten(act, written)
    local unwritten = {}
    for name in pairs(registered) do
        if not written[name] then unwritten[#unwritten + 1] = name end
    end
    table.sort(unwritten)
    for _, name in ipairs(unwritten) do
        registered[name](act, nil, ctx)
    end
    return true
end

local function is_notify(req)
    return type(req) == "table" and type(req.method) == "string" and req.method:lower() == "notify"
end

--- 着いた時の控え（init_scene から、深さ 0 のときだけ呼ばれる）
--- @param act table
--- @param scene_table table SCENE（__global_name__ を持つ）
--- @param scene_name string|nil
--- @param local_scene_name string|nil
--- @param local_key string ローカルの登録名（グローバル自身は "__start__"）
--- @param args table|nil
function PILLAR.arrive(act, scene_table, scene_name, local_scene_name, local_key, args)
    local global = scene_table and scene_table.__global_name__
    if type(global) ~= "string" or is_notify(act.req) then return end
    local pillars = PILLAR.collect(global, local_key) or {}
    if #pillars == 0 and #arrive_receivers == 0 then return end
    local co, is_main = coroutine.running()
    if is_main then co = nil end
    next_id = next_id + 1
    local arrival = {
        id = next_id,
        act = act,
        co = co,
        global = global,
        local_key = local_key,
        scene_name = scene_name,
        local_scene_name = local_scene_name,
        args = args or {},
        buf = act.token,
        at = #act.token + 1,
        pillars = pillars,
    }
    act._pillar = act._pillar or {}
    act._pillar[#act._pillar + 1] = arrival
    open[act] = true
    for _, fn in ipairs(arrive_receivers) do
        fn({
            phase = "仮",
            id = arrival.id,
            global = global,
            local_key = local_key,
            scene_name = scene_name,
            local_scene_name = local_scene_name,
            args = arrival.args,
            act = act,
        })
    end
end

local ACTION_KINDS = { talk = true, sakura_script = true, choice = true }

--- アクション行のトークンか（字の有無は見ない。アクター無しの生のスクリプトは数えない）
--- @param token table
--- @return boolean
function PILLAR.is_action_line(token)
    return ACTION_KINDS[token.type] == true or (token.type == "raw_script" and token.actor ~= nil)
end

--- トークン列の最後のアクション行の位置（無ければ nil）
--- @param act table
--- @return integer|nil
function PILLAR.last_action_at(act)
    local last = act._line_buf == act.token and act._line_at or nil
    for i = #act.token, (last or 0) + 1, -1 do
        if PILLAR.is_action_line(act.token[i]) then return i end
    end
    return last
end

--- 着いた時の知らせの受け手を足す（登録した順に呼ぶ）
--- @param fn fun(notice: table)
function PILLAR.on_arrive(fn)
    arrive_receivers[#arrive_receivers + 1] = fn
end

--- テスト用: 登録した柱・知らせの受け手・見回りの集まりを空に戻す
function PILLAR._reset()
    registered = {}
    arrive_receivers = {}
    open = {}
end

--- テスト用: 見回りの集まりに act が在るか
--- @param act table
--- @return boolean
function PILLAR._is_open(act)
    return open[act] == true
end

return PILLAR
