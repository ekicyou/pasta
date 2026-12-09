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
-- 組み立て中に差し込んだ着地（要求の出口で空にする）
local settled = {}
-- 組み立てた文字列に結んだ着地（要求の出口で空にする）
local staged = {}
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

local function call_receiver(act, item, ctx)
    local fn = registered[item.name]
    if fn == nil then return end
    act._call_depth = (act._call_depth or 0) + 1
    fn(act, item.args, ctx)
    act._call_depth = act._call_depth - 1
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
            call_receiver(act, item, ctx)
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
        call_receiver(act, { name = name }, ctx)
    end
    return true
end

local function notice_of(arrival, phase)
    return {
        phase = phase,
        id = arrival.id,
        global = arrival.global,
        local_key = arrival.local_key,
        scene_name = arrival.scene_name,
        local_scene_name = arrival.local_scene_name,
        args = arrival.args,
        act = arrival.act,
    }
end

local function is_notify(req)
    return type(req) == "table" and type(req.method) == "string" and req.method:lower() == "notify"
end

--- 着いた時の仮置き（init_scene から、深さ 0 のときだけ呼ばれる）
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
        fn(notice_of(arrival, "仮"))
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

local function action_between(act, from, to)
    if act._line_buf == act.token then
        for _, head in ipairs(act._line_heads) do
            if head >= from and head < to then return true end
        end
    end
    for i = from, to - 1 do
        if PILLAR.is_action_line(act.token[i]) then return true end
    end
    return false
end

local function split_ready(act, last)
    local ready, keep = {}, {}
    for _, arrival in ipairs(act._pillar) do
        if arrival.buf ~= act.token then
            ready[#ready + 1] = { arrival = arrival, pos = 1 }
        elseif arrival.at <= last then
            ready[#ready + 1] = { arrival = arrival, pos = arrival.at }
        else
            keep[#keep + 1] = arrival
        end
    end
    return ready, keep
end

-- 間にアクション行を挟まない続きの組の中で、同じ名前は最後に着いた着地の柱だけを残す
local function pick_items(act, ready)
    local seen = {}
    for i = #ready, 1, -1 do
        local entry = ready[i]
        local nxt = ready[i + 1]
        if nxt and action_between(act, entry.pos, nxt.pos) then seen = {} end
        entry.items = {}
        for _, item in ipairs(entry.arrival.pillars) do
            if not seen[item.name] then entry.items[#entry.items + 1] = item end
        end
        for _, item in ipairs(entry.arrival.pillars) do seen[item.name] = true end
    end
end

-- 柱のトークンを一時の表に積んで返す（失敗の表記も同じ表に入る）
local function make_tokens(act, entry)
    local a = entry.arrival
    local ctx = {
        load = false, global = a.global, local_key = a.local_key,
        scene_name = a.scene_name, local_scene_name = a.local_scene_name,
    }
    local saved = act.token
    act.token = {}
    for _, item in ipairs(entry.items) do
        if item.registered then
            call_receiver(act, item, ctx)
        else
            cue().push(act, item.name, nil, item.args)
        end
    end
    local tokens = act.token
    act.token = saved
    return tokens
end

--- 未確定の着地を、アクション行の在る 1 本の着いた位置へ差し込む（ACT_IMPL.build の頭から呼ばれる）
--- @param act table
function PILLAR.settle(act)
    if act._pillar == nil then return end
    local last = PILLAR.last_action_at(act)
    if last == nil then return end
    local ready, keep = split_ready(act, last)
    if #ready == 0 then return end
    pick_items(act, ready)
    for _, entry in ipairs(ready) do
        entry.tokens = make_tokens(act, entry)
    end
    -- 位置がずれないよう大きい方から。同じ位置は後に着いた方を先に入れて、着いた順に並べる
    for i = #ready, 1, -1 do
        local entry = ready[i]
        for k, token in ipairs(entry.tokens) do
            table.insert(act.token, entry.pos + k - 1, token)
        end
    end
    if #keep > 0 then
        act._pillar = keep
    else
        act._pillar = nil
        open[act] = nil
    end
    for _, entry in ipairs(ready) do
        settled[#settled + 1] = entry.arrival
    end
end

--- 区切りの所: 今の列で at より後ろに着いた着地を外して返す（前の 1 本の組み立てに差し込ませない）
--- @param act table
--- @param at integer
--- @return table[] 外した着地
function PILLAR.cut(act, at)
    local cut, keep = {}, {}
    for _, arrival in ipairs(act._pillar or {}) do
        if arrival.buf == act.token and arrival.at > at then
            cut[#cut + 1] = arrival
        else
            keep[#keep + 1] = arrival
        end
    end
    act._pillar = #keep > 0 and keep or nil
    return cut
end

--- 外した着地を、後ろの列 buf の位置（offset だけ前へずらす）で結び直す
--- @param act table
--- @param cut table[] PILLAR.cut が返した着地
--- @param buf table 後ろの列
--- @param offset integer
function PILLAR.rejoin(act, cut, buf, offset)
    if #cut == 0 then return end
    act._pillar = act._pillar or {}
    for _, arrival in ipairs(cut) do
        arrival.buf = buf
        arrival.at = arrival.at - offset
        act._pillar[#act._pillar + 1] = arrival
    end
    open[act] = true
end

--- 組み立ての頭で取る印（差し込み済みの列の長さ）
--- @return integer
function PILLAR.mark()
    return #settled
end

--- 組み立てた文字列を、印より後に差し込んだ着地に結ぶ（割り込みが差し替えた act 自身の着地は結ばない）
--- @param act table
--- @param script string|nil
--- @param mark integer
function PILLAR.stage(act, script, mark)
    -- 空の 1 本は返した応答に入ったと判定されてしまうので結ばない
    if type(script) ~= "string" or script == "" then return end
    local unbound = {}
    for i = mark + 1, #settled do
        local arrival = settled[i]
        if act._interrupted and arrival.act == act then
            unbound[#unbound + 1] = arrival
        else
            arrival.script = script
            staged[#staged + 1] = arrival
        end
        settled[i] = nil
    end
    for _, arrival in ipairs(unbound) do
        settled[#settled + 1] = arrival
    end
end

local function flow_remains(co)
    if co == nil or coroutine.status(co) ~= "suspended" then return false end
    if store().co_scene == co then return true end
    for _, entry in pairs(require("pasta.shiori.event.callback").pending) do
        if entry.co == co then return true end
    end
    return false
end

-- 流れの残らない未確定の着地を取り消しへ回し、残る物は持ち越す
local function sweep_open(done)
    for act in pairs(open) do
        local keep = {}
        for _, arrival in ipairs(act._pillar or {}) do
            if flow_remains(arrival.co) then
                keep[#keep + 1] = arrival
            else
                done[#done + 1] = { arrival = arrival, phase = "取り消し" }
            end
        end
        if #keep > 0 then
            act._pillar = keep
        else
            act._pillar = nil
            open[act] = nil
        end
    end
end

local function notify(arrival, phase)
    local notice = notice_of(arrival, phase)
    for _, fn in ipairs(arrive_receivers) do
        local ok, err = pcall(fn, notice)
        if not ok then
            require("@pasta_log").error(string.format("PILLAR.commit_returned - receiver failed: %s", tostring(err)))
        end
    end
end

--- 要求の出口で、着地を確定か取り消しにし、受け手へ着いた順に知らせる
--- @param req table
--- @param response string|nil
function PILLAR.commit_returned(req, response)
    local CUE_STATE = require("pasta.cue_state")
    local done = {}
    for _, arrival in ipairs(staged) do
        local returned = CUE_STATE.returned(req, response, arrival.script)
        done[#done + 1] = { arrival = arrival, phase = returned and "確定" or "取り消し" }
    end
    for _, arrival in ipairs(settled) do
        done[#done + 1] = { arrival = arrival, phase = "取り消し" }
    end
    staged, settled = {}, {}
    sweep_open(done)
    table.sort(done, function(a, b) return a.arrival.id < b.arrival.id end)
    for _, d in ipairs(done) do
        notify(d.arrival, d.phase)
    end
end

--- 着いた時の知らせの受け手を足す（登録した順に呼ぶ）
--- @param fn fun(notice: table)
function PILLAR.on_arrive(fn)
    arrive_receivers[#arrive_receivers + 1] = fn
end

--- テスト用: 登録した柱・知らせの受け手・見回りの集まり・差し込み済みと結んだ列を空に戻す
function PILLAR._reset()
    registered = {}
    arrive_receivers = {}
    open = {}
    settled = {}
    staged = {}
end

--- テスト用: 見回りの集まりに act が在るか
--- @param act table
--- @return boolean
function PILLAR._is_open(act)
    return open[act] == true
end

return PILLAR
