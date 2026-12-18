--- 凍らせた旧版の組み立て・cue の描画・話者のまとめと、今の版を同じ入力で走らせて比べる
---
--- 旧版は tests/fixtures/legacy_shell/ の写しを、移す前の見た目・装い・cue の描画の写しの上で読む。
--- 今の組み立ては、殻と同じ呼び方（build_env の refresh → _internal.build → finish）で Rust を呼ぶ。
--- 比べる関数は違いを文字列で返し、同じなら nil を返す。

local LC = {}

local found = package.searchpath("legacy_compare", package.path) -- luacheck: ignore 143
local DIR = found:match("^(.*)[/\\]lua_specs[/\\][^/\\]+$") .. "/fixtures/legacy_shell/"
LC.DIR = DIR

local function load_fixture(name)
    return assert(loadfile(DIR .. name))()
end
LC.load_fixture = load_fixture

local SWAPPED = { "pasta.shiori.appearance", "pasta.shiori.actor_style", "pasta.shiori.cue_render" }

-- 旧版が今の殻を掴むと、基準が今の版から独立しなくなる
local function load_legacy()
    local saved = {}
    for _, k in ipairs(SWAPPED) do saved[k] = package.loaded[k] end
    local ok, res = pcall(function()
        local L = {}
        L.appearance = load_fixture("appearance.lua")
        package.loaded["pasta.shiori.appearance"] = L.appearance
        L.style = load_fixture("actor_style.lua")
        package.loaded["pasta.shiori.actor_style"] = L.style
        L.cue_render = load_fixture("cue_render.lua")
        package.loaded["pasta.shiori.cue_render"] = L.cue_render
        L.builder = load_fixture("sakura_builder.lua")
        L.grouping = load_fixture("act_grouping.lua")
        return L
    end)
    for _, k in ipairs(SWAPPED) do package.loaded[k] = saved[k] end
    if not ok then error(res, 0) end
    return res
end

-- 旧版は読み込みの時の本物を掴むので、後でテストが替え玉を入れても旧版の台詞の変換と警告はここを通る
local SAKURA = require("@pasta_sakura_script")
local LOG = require("@pasta_log")
LC.legacy = load_legacy()

local function internal() return SAKURA._internal end

local function current_build(groups, config, actor_spots, appearance)
    local ENV = require("pasta.shiori.build_env")
    return ENV.finish(internal().build(groups, config, actor_spots, appearance,
        ENV.refresh(require("@pasta_sakura_script"))))
end

local function current_group(tokens)
    if internal().group then return internal().group(tokens) end
    local act = require("pasta.act").new({})
    act.token = tokens
    return act:build()
end

local function deep_copy(v)
    if type(v) ~= "table" then return v end
    local out = {}
    for k, x in pairs(v) do out[k] = deep_copy(x) end
    return out
end
LC.deep_copy = deep_copy

local function shallow_copy(t)
    if t == nil then return nil end
    local out = {}
    for k, v in pairs(t) do out[k] = v end
    return out
end

--- 2 つの値の最初の違いの場所。同じなら nil
local function diff(a, b, path)
    path = path or "$"
    if type(a) ~= type(b) then
        return string.format("%s: %s ~= %s", path, tostring(a), tostring(b))
    end
    if type(a) ~= "table" then
        if a == b or (a ~= a and b ~= b) then return nil end
        return string.format("%s: %q ~= %q", path, tostring(a), tostring(b))
    end
    for k, x in pairs(a) do
        local d = diff(x, b[k], path .. "." .. tostring(k))
        if d then return d end
    end
    for k, y in pairs(b) do
        if a[k] == nil then return string.format("%s.%s: nil ~= %s", path, tostring(k), tostring(y)) end
    end
    return nil
end
LC.diff = diff

--- 見た目の記録の表のうち、呼び出しの前と同じ表のままかを見る所
local function identity_points(state)
    local points = {}
    local function add(path, get)
        local ref = get(state)
        if type(ref) == "table" then points[#points + 1] = { path = path, ref = ref, get = get } end
    end
    for _, k in ipairs({ "actors", "spots", "owners", "last_spots" }) do
        add(k, function(s) return s[k] end)
    end
    for n in pairs(state.spots or {}) do
        add("spots[" .. tostring(n) .. "]", function(s) return s.spots[n] end)
        add("spots[" .. tostring(n) .. "].binds", function(s) return (s.spots[n] or {}).binds end)
    end
    for name in pairs(state.actors or {}) do
        local function ac(s) return s.actors[name] or {} end
        add("actors[" .. name .. "]", function(s) return s.actors[name] end)
        add("actors[" .. name .. "].binds", function(s) return ac(s).binds end)
        add("actors[" .. name .. "].order", function(s) return ac(s).order end)
    end
    table.sort(points, function(x, y) return x.path < y.path end)
    return points
end

local function identity_pattern(state, points)
    local out = {}
    for _, p in ipairs(points) do
        out[#out + 1] = p.path .. (rawequal(p.get(state), p.ref) and "=same" or "=new")
    end
    return table.concat(out, ",")
end

-- 比べている間の入れ子の呼び出しは、入れ替えた関数でも比べない
local depth = 0

--- f を走らせ、成否・戻り値・出た警告の並びを返す
local function run(f, ...)
    local logs = { LOG }
    local now = package.loaded["@pasta_log"]
    if now and now ~= LOG then logs[2] = now end
    local origs = {}
    local warnings = {}
    for i, log in ipairs(logs) do
        origs[i] = log.warn
        log.warn = function(msg) warnings[#warnings + 1] = tostring(msg) end
    end
    depth = depth + 1
    local ok, value = pcall(f, ...)
    depth = depth - 1
    for i, log in ipairs(logs) do log.warn = origs[i] end
    return ok, value, warnings
end

local function first(...)
    for i = 1, select("#", ...) do
        local d = select(i, ...)
        if d then return d end
    end
    return nil
end

local function check(label, a, b)
    local d = diff(a, b)
    return d and (label .. " " .. d) or nil
end

--- warn_on_error が偽なら、エラーで終わったときの警告の並びは比べない
local function check_run(lok, lv, lw, cok, cv, cw, warn_on_error)
    if lok ~= cok then
        return string.format("error: legacy ok=%s (%s), current ok=%s (%s)",
            tostring(lok), tostring(lv), tostring(cok), tostring(cv))
    end
    if not lok and warn_on_error == false then return nil end
    return first(lok and check("value", lv, cv), check("warnings", lw, cw))
end

local function cue_state(ctx)
    if ctx == nil then return nil end
    return { pending = ctx.pending, emitted = ctx.emitted, cue_only = ctx.cue_only, cue_seen = ctx.cue_seen }
end

local function outcome_of(lok, lout, lw, cok, cout, cw)
    return { error = not lok and not cok, warned = #lw > 0 and #cw > 0,
        output = lok and cok and lout ~= "\\e" and cout ~= "\\e" }
end

--- 組み立てを比べる。書き換わる表は写してから旧版に渡し、元の表は今の版に渡す
function LC.compare_build(groups, config, actor_spots, appearance, current)
    local lconfig = config and shallow_copy(config)
    if lconfig then
        lconfig.cue = deep_copy(config.cue)
        lconfig.columns_out = config.columns_out and {}
    end
    local lspots = shallow_copy(actor_spots)
    local lapp = deep_copy(appearance)
    local lpoints = lapp and identity_points(lapp)
    local cpoints = appearance and identity_points(appearance)
    local cpending = config and config.cue and config.cue.pending

    local lok, lout, lw = run(LC.legacy.builder.build, groups, lconfig, lspots, lapp)
    local cok, cout, cw = run(current or current_build, groups, config, actor_spots, appearance)
    -- Rust は壊れたトークンの Lua のエラーで終わると、それまでの警告を返さない
    return first(
        check_run(lok, lout, lw, cok, cout, cw, false),
        check("actor_spots", lspots, actor_spots),
        check("appearance", lapp, appearance),
        lapp and check("appearance identity", identity_pattern(lapp, lpoints), identity_pattern(appearance, cpoints)),
        config and check("cue", cue_state(lconfig.cue), cue_state(config.cue)),
        cpending and not rawequal(config.cue.pending, cpending) and "cue pending: replaced" or nil,
        config and check("columns_out", lconfig.columns_out, config.columns_out)),
        outcome_of(lok, lout, lw, cok, cout, cw)
end

--- cue の描画を比べる（文脈は写して旧版に渡す）
function LC.compare_cue_render(ctx, token, spots, cur_spot, current)
    local lctx = deep_copy(ctx)
    local lok, lout, lw = run(LC.legacy.cue_render.render, lctx, token, spots, cur_spot)
    local cok, cout, cw = run(current or require("pasta.shiori.cue_render").render, ctx, token, spots, cur_spot)
    return first(check_run(lok, lout, lw, cok, cout, cw), check("ctx", lctx, ctx))
end

--- 入力の表とアクターを名前に置き換えた形（まとめの戻り値が元の表そのものかを比べるため）
local function normalize(v, ids)
    if type(v) ~= "table" then return v end
    if ids[v] then return ids[v] end
    local out = {}
    for k, x in pairs(v) do out[k] = normalize(x, ids) end
    return out
end

--- 話者のまとめ（group_by_actor と merge_consecutive_talks）を比べる。旧版の結果も返す
function LC.compare_group(tokens)
    local G = LC.legacy.grouping
    local lok, lres, lw = run(function() return G.merge_consecutive_talks(G.group_by_actor(tokens)) end)
    local cok, cres, cw = run(current_group, tokens)
    if cok and cres == nil and lok then
        -- 今の版の act:build はすべて空の raw_script のとき nil を返す（まとめの前の早い戻り）
        return nil, lres
    end
    local ids = {}
    for i, t in ipairs(tokens) do
        ids[t] = "<token " .. i .. ">"
        if type(t.actor) == "table" then ids[t.actor] = "<actor " .. tostring(t.actor.name) .. ">" end
    end
    return check_run(lok, normalize(lres, ids), lw, cok, normalize(cres, ids), cw), lres
end

--- 台詞があるかの判定を比べる
function LC.compare_speaks(groups)
    local lok, lv, lw = run(LC.legacy.builder.speaks, groups)
    return check_run(lok, lv, lw, run(internal().speaks, groups))
end

--- 最後の制限時間を比べる（返るトークンは元の表そのもの）
function LC.compare_last_choice_timeout(groups)
    local lok, lv, lw = run(LC.legacy.builder.last_choice_timeout, groups)
    local cok, cv, cw = run(internal().last_choice_timeout, groups)
    if lok ~= cok then return "last_choice_timeout: error mismatch" end
    if lok and not rawequal(lv, cv) then return "last_choice_timeout: different token" end
    return check("last_choice_timeout warnings", lw, cw)
end

--- _internal の build・group・cue_render を、旧版と比べてから本物の結果を返す関数に入れ替える
--- 殻は読み込みの時に _internal から関数を掴むので、殻を読む前に呼ぶ。返す表に比べた回数と違いを溜める
--- @return { count: integer, diffs: string[] }
function LC.swap_internal()
    local I = internal()
    local orig = { build = I.build, group = I.group, cue_render = I.cue_render }
    local stats = { count = 0, diffs = {} }

    local function compare(kind, env, f)
        local saved = SAKURA.talk_to_script
        if env and env.passthrough then SAKURA.talk_to_script = I.talk_passthrough end
        local ok, d = pcall(f)
        SAKURA.talk_to_script = saved
        if not ok then d = "compare failed: " .. tostring(d) end
        stats.count = stats.count + 1
        if d then stats.diffs[#stats.diffs + 1] = kind .. " " .. d end
    end

    -- 作者の描画の関数は 2 回呼ぶと数が変わるので、登録されている間は比べない
    local function skip(env) return depth > 0 or next(env.formats) ~= nil end

    -- 比べ方の current に渡す。本物を 1 回だけ走らせ、生の戻り値を r.out に残す
    local function current_of(name, env, r)
        return function(a, b, c, d)
            r.out = { pcall(orig[name], a, b, c, d, env) }
            if not r.out[1] then error(r.out[2], 0) end
            return require("pasta.shiori.build_env").finish(r.out[2], r.out[3], r.out[4])
        end
    end

    local function result(name, r, ...)
        local out = r.out or { pcall(orig[name], ...) }
        if not out[1] then error(out[2], 0) end
        return out[2], out[3], out[4]
    end

    I.build = function(groups, config, spots, app, env)
        if skip(env) then return orig.build(groups, config, spots, app, env) end
        local r = {}
        compare("build", env, function()
            return (LC.compare_build(groups, config, spots, app, current_of("build", env, r)))
        end)
        return result("build", r, groups, config, spots, app, env)
    end

    I.cue_render = function(ctx, token, spots, cur, env)
        if skip(env) then return orig.cue_render(ctx, token, spots, cur, env) end
        local r = {}
        compare("cue_render", env, function()
            return LC.compare_cue_render(ctx, token, spots, cur, current_of("cue_render", env, r))
        end)
        return result("cue_render", r, ctx, token, spots, cur, env)
    end

    I.group = function(tokens)
        if depth == 0 then compare("group", nil, function() return (LC.compare_group(tokens)) end) end
        return orig.group(tokens)
    end

    return stats
end

return LC
