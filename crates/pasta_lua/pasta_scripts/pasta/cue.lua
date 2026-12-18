--- @module pasta.cue
--- ト書きの定義を引き、値を検査して cue のトークンを積む
---
--- 宿主に依らない層。タグへ直すのは pasta.shiori.cue_render が組み立ての中で行う。

local FAILURE = require("pasta.failure")
local TAG = require("pasta.shiori.tag")
local CUE_STATE = require("pasta.cue_state")

--- @class CueDef
--- @field name string
--- @field head string[]
--- @field remain boolean
--- @field known string|nil
--- @field target_rule "none"|"actor"|nil

--- @class CueToken
--- @field type "cue"
--- @field def CueDef
--- @field target string|nil
--- @field args string[]
--- @field force boolean|nil
--- @field quiet boolean|nil 出さずに値だけ置く

local CUE = {}

local INF = math.huge
local NON_NEGATIVE = { 0, INF }
local VOLUME_KINDS = { "曲", "効果音", "声" }
local TRANSITION_WAIT = { "待つ" }

--- pasta が意味を知る 12 個の決まり（pasta_core の KNOWN_CUES と同じ表）
CUE.KNOWN = {
    ["曲"] = { remain = true, target = "none", args = { kind = "names", min = 0, max = 1 },
        rule = "名前 0〜1 個" },
    ["環境音"] = { remain = true, target = "none", args = { kind = "names", min = 0 },
        rule = "名前 0 個以上" },
    ["効果音"] = { remain = false, target = "none", args = { kind = "names", min = 1, max = 1 },
        rule = "名前 1 個" },
    ["音量"] = { remain = true, target = "none", args = { kind = "volume" },
        rule = "区分（曲・効果音・声）と 0〜100 の数" },
    ["待つ"] = { remain = false, target = "none", args = { kind = "millis" },
        rule = "0 以上の数 1 個" },
    ["クリック待ち"] = { remain = false, target = "none", args = { kind = "millis_opt" },
        rule = "0 以上の数 0 個か 1 個" },
    ["位置"] = { remain = true, target = "actor", args = { kind = "numbers", counts = { 0, 2 } },
        rule = "数 0 個か 2 個" },
    ["重ね順"] = { remain = true, target = "actor", args = { kind = "numbers", counts = { 0, 1 } },
        rule = "数 0 個か 1 個" },
    ["大きさ"] = { remain = true, target = "actor", args = { kind = "numbers", counts = { 0, 1 }, range = NON_NEGATIVE },
        rule = "0 以上の数 0 個か 1 個" },
    ["透明度"] = { remain = true, target = "actor", args = { kind = "numbers", counts = { 0, 1 }, range = { 0, 100 } },
        rule = "0〜100 の数 0 個か 1 個" },
    ["舞台"] = { remain = true, target = "none", args = { kind = "choice", values = { "開く", "閉じる" }, optional = true },
        rule = "開く・閉じる のどちらか 0 個か 1 個" },
    ["転換"] = { remain = false, target = "none", args = { kind = "transition" },
        rule = "0 以上の数 1 個と、省ける 待つ" },
}

local aliases
local defs = {}
local push_hooks = {}
local built_hooks = {}
local formats = {}
CUE._formats = formats

local function copy_list(t)
    local out = {}
    for i, v in ipairs(t) do out[i] = v end
    return out
end

-- 読み込みで形は確かめ済みなので、配列の形を { tag, remain } へ揃えるだけ
local function alias_table()
    if aliases then return aliases end
    aliases = {}
    local raw = require("pasta.config").get("cue", "alias", nil)
    if type(raw) == "table" then
        for name, row in pairs(raw) do
            if type(row) == "table" and row.tag ~= nil then
                aliases[name] = { tag = copy_list(row.tag), remain = row.remain == true }
            elseif type(row) == "table" then
                aliases[name] = { tag = copy_list(row), remain = false }
            end
        end
    end
    return aliases
end

--- 名前から定義を引く（別名表・12 個・知らない名前は瞬間の命令で頭は名前そのもの）
--- @param name string
--- @return CueDef
function CUE.def(name)
    local def = defs[name]
    if def then return def end
    local known = CUE.KNOWN[name]
    local alias = alias_table()[name]
    if known then
        def = { name = name, head = { name }, remain = known.remain, known = name, target_rule = known.target }
    elseif alias then
        def = { name = name, head = copy_list(alias.tag), remain = alias.remain }
    else
        def = { name = name, head = { name }, remain = false }
    end
    defs[name] = def
    return def
end

local function number_in(v, range)
    local n = type(v) == "number" and v or (type(v) == "string" and tonumber(v)) or nil
    if n == nil then return false end
    return range == nil or (n >= range[1] and n <= range[2])
end

local function one_of(v, values)
    if type(v) ~= "string" then return false end
    for _, x in ipairs(values) do
        if x == v then return true end
    end
    return false
end

local function one_of_count(counts, n)
    for _, c in ipairs(counts) do
        if c == n then return true end
    end
    return false
end

local function all(a, n, pred)
    for i = 1, n do
        if not pred(a[i]) then return false end
    end
    return true
end

local ARGS_OK = {
    names = function(rule, _, n)
        return n >= rule.min and (rule.max == nil or n <= rule.max)
    end,
    volume = function(_, a, n)
        return n == 2 and one_of(a[1], VOLUME_KINDS) and number_in(a[2], { 0, 100 })
    end,
    millis = function(_, a, n)
        return n == 1 and number_in(a[1], NON_NEGATIVE)
    end,
    millis_opt = function(_, a, n)
        return n == 0 or (n == 1 and number_in(a[1], NON_NEGATIVE))
    end,
    numbers = function(rule, a, n)
        return one_of_count(rule.counts, n) and all(a, n, function(v) return number_in(v, rule.range) end)
    end,
    choice = function(rule, a, n)
        return (n == 1 or (rule.optional and n == 0)) and all(a, n, function(v) return one_of(v, rule.values) end)
    end,
    transition = function(_, a, n)
        return (n == 1 or n == 2) and number_in(a[1], NON_NEGATIVE) and (n == 1 or one_of(a[2], TRANSITION_WAIT))
    end,
}

--- 意味を知るト書きの対象の要否と引数を照らす。合えば nil、合わなければ説明
--- @param spec table CUE.KNOWN の 1 行
--- @param has_target boolean
--- @param args (string|number)[]
--- @param n integer
--- @return string|nil
local function check_known(spec, has_target, args, n)
    if spec.target == "none" and has_target then return "対象は書けない" end
    if spec.target == "actor" and not has_target then return "対象にアクターが要る" end
    if not ARGS_OK[spec.args.kind](spec.args, args, n) then return spec.rule end
    return nil
end

local function subject_of(ref, raw)
    if type(ref) == "string" then return FAILURE.var(ref) end
    if type(raw) == "table" and raw.cue_word ~= nil then return "＠" .. tostring(raw.cue_word) end
    return nil
end

-- 値を文字列か数にする。積まない時は報告（要るなら）して nil
local function check_value(act, name, v, ref, raw)
    local t = type(v)
    if t == "string" or t == "number" then return v end
    if v == nil and ref == false then return nil end
    if v == nil and type(ref) == "string" then
        FAILURE.report(act, {
            label = FAILURE.LABEL.UNDEFINED_VAR,
            subject = FAILURE.var(ref),
            warning = string.format("act:cue - undefined variable: cue='%s', var='%s'", name, ref),
        })
        return nil
    end
    FAILURE.report(act, {
        label = FAILURE.LABEL.NOT_STRING,
        subject = subject_of(ref, raw),
        detail = FAILURE.value_of(v),
        warning = string.format("act:cue - value is not a string or number: cue='%s', value=%s",
            name, FAILURE.kind_of(v)),
    })
    return nil
end

local function as_text(v)
    if type(v) == "number" then return TAG.num(v) end
    return v
end

-- ＠名前 は対象が登録されたアクターならその辞書から、そうでなければシーンとグローバルから引く
local function arg_value(act, target, raw)
    if type(raw) ~= "table" or raw.cue_word == nil then return raw end
    if target ~= nil and act.actors and act.actors[target] then
        return act:actor_proxy(target):word(raw.cue_word)
    end
    return act:word(raw.cue_word)
end

-- 引数を値にした並び。積まない時は nil
local function resolve_args(act, name, target, argv, refs, n)
    local values = {}
    for i = 1, n do
        local v = check_value(act, name, arg_value(act, target, argv[i]), refs[i], argv[i])
        if v == nil then return nil end
        values[i] = v
    end
    return values
end

-- 意味を知る物の決まりに合うか。合わなければ報告して偽
local function fits_rule(act, def, target, values, n)
    local spec = def.known and CUE.KNOWN[def.known]
    local wrong = spec and check_known(spec, target ~= nil, values, n)
    if not wrong then return true end
    FAILURE.report(act, {
        label = FAILURE.LABEL.BAD_CUE_ARGS,
        subject = "！" .. def.name,
        detail = wrong,
        warning = string.format("act:cue - bad arguments: cue='%s'", def.name),
    })
    return false
end

--- act:cue の本体。名前・対象・引数からトークンを積む（積めない時は失敗を報告して積まない）
--- @param act table
--- @param name string
--- @param target any
--- @param argv table|nil { n = 数, 引数… }。引数は値か { cue_word = 名前 }
--- @param refs table|nil 0 は対象、1.. は引数。文字列は変数の道、false は ＠名前
--- @return table act
function CUE.push(act, name, target, argv, refs)
    refs = refs or {}
    argv = argv or {}
    local def = CUE.def(name)

    if target ~= nil or refs[0] ~= nil then
        target = check_value(act, name, target, refs[0], target)
        if target == nil then return act end
        target = as_text(target)
    end

    local n = argv.n or #argv
    local values = resolve_args(act, name, target, argv, refs, n)
    if values == nil or not fits_rule(act, def, target, values, n) then return act end

    if def.known == "クリック待ち" then
        local marks = act.cue_marks or {}
        act.cue_marks = marks
        -- 打った順の並びも残す: 区切りが位置で前と後ろの 1 本へ分け直す（後の印が前の 1 本の印を消さない）
        local entry = { at = #act.token + 1 }
        marks[#marks + 1] = entry
        if n == 0 then
            marks.click_only = true
        else
            entry.ms = tonumber(values[1])
            marks.next_ms = entry.ms
            marks.next_ms_at = entry.at
        end
        return act
    end

    local args = {}
    for i = 1, n do args[i] = as_text(values[i]) end
    local token = { type = "cue", def = def, target = target, args = args }
    for _, fn in ipairs(push_hooks) do
        fn(act, token)
    end
    table.insert(act.token, token)
    return act
end

--- 積む直前の受け手を足す。fn(act, token) を登録した順に呼ぶ
--- @param fn function
function CUE.on_push(fn)
    push_hooks[#push_hooks + 1] = fn
end

--- 組み立てた 1 本の受け手を足す。fn(act, script, marks) --> script を登録した順に呼ぶ
--- @param fn function
function CUE.on_built(fn)
    built_hooks[#built_hooks + 1] = fn
end

--- 組み立てた 1 本を on_built の受け手へ順に通す。受け手が無ければそのまま返す
--- @param act table
--- @param script string|nil
--- @param marks table|nil
--- @return string|nil
function CUE.finish_built(act, script, marks)
    for _, fn in ipairs(built_hooks) do
        script = fn(act, script, marks)
    end
    return script
end

--- 意味を知る名前の出力の形を登録する。同じ名前の 2 度目は置き換えて警告する
--- @param name string
--- @param fn function
function CUE.define_format(name, fn)
    if formats[name] ~= nil then
        require("@pasta_log").warn(string.format("CUE.define_format - replaced: name='%s'", name))
    end
    formats[name] = fn
end

--- 登録した出力の形を引く
--- @param name string
--- @return function|nil
function CUE.format_of(name)
    return formats[name]
end

--- 意味を知る名前と別名表の名前の一覧（それぞれ並べ替え済み）
--- @return { known: string[], alias: string[] }
function CUE.names()
    local known, alias = {}, {}
    for name in pairs(CUE.KNOWN) do known[#known + 1] = name end
    for name in pairs(alias_table()) do alias[#alias + 1] = name end
    table.sort(known)
    table.sort(alias)
    return { known = known, alias = alias }
end

local function store() return require("pasta.store") end

--- 確定した値の深い写し
--- @return table<string, CueValue>
function CUE.values() return CUE_STATE.values() end

--- アクターに付く値だけの深い写し
--- @return table<string, CueValue>
function CUE.snapshot_actor() return CUE_STATE.snapshot_actor() end

--- アクターに付く値を消してから、渡された写しを置き直す
--- @param tbl table<string, CueValue>
function CUE.restore_actor(tbl) return CUE_STATE.restore_actor(tbl) end

local function remembered_args(name, actor)
    local v = CUE_STATE.get(CUE_STATE.key_of(CUE.def(name), actor))
    return v and copy_list(v.args) or {}
end

-- 割り当てのアクターをスコープ順に、続けて覚えた値だけのアクターを名前順に
local function default_actors()
    local spots, seen, list = store().actor_spots, {}, {}
    local function add(name)
        if name ~= nil and not seen[name] then
            seen[name] = true
            list[#list + 1] = name
        end
    end
    for name in pairs(spots) do add(name) end
    for _, v in pairs(CUE_STATE.snapshot_actor()) do add(v.target) end
    table.sort(list, function(a, b)
        local sa, sb = spots[a] or INF, spots[b] or INF
        if sa ~= sb then return sa < sb end
        return a < b
    end)
    return list
end

local function push_forced(act, name, target, args)
    table.insert(act.token, { type = "cue", def = CUE.def(name), target = target, args = args, force = true })
end

--- 覚えた値から、アクターに付く値をすべて書くトークンを同じ値でも出す印付きで積む
--- @param act table
--- @param actors string[]|nil 省けば割り当てのアクターと覚えた値のアクター
--- @param spots table<string, integer>|nil 組み立ての時の割り当て。渡すと全員の重ね順を覚えた値で置き直し、この割り当てで並べる
--- @return table act
function CUE.push_actor_state(act, actors, spots)
    actors = actors or default_actors()
    local zorder_target
    for _, actor in ipairs(actors) do
        local pos = remembered_args("位置", actor)
        if #pos > 0 then push_forced(act, "位置", actor, pos) end
        push_forced(act, "大きさ", actor, remembered_args("大きさ", actor))
        push_forced(act, "透明度", actor, remembered_args("透明度", actor))
        if spots then
            table.insert(act.token, { type = "cue", def = CUE.def("重ね順"), target = actor,
                args = remembered_args("重ね順", actor), force = true, quiet = true })
        end
        if zorder_target == nil and (spots or store().actor_spots)[actor] ~= nil then zorder_target = actor end
    end
    -- 重ね順の形は割り当ての全員を並べるので、割り当てに在る 1 人へ 1 度だけ積めば足りる
    zorder_target = zorder_target or actors[1]
    if zorder_target ~= nil then
        push_forced(act, "重ね順", zorder_target, remembered_args("重ね順", zorder_target))
    end
    return act
end

return CUE
