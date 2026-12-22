---@module pasta.shiori.event.slot
--- スロットの保存・読込・消去・情報・保存数と、予約の表 pasta_slots
---
--- GLOBAL.slot_save（スロット保存）: いちばん新しい控えの写しと日時をスロットに置き、保存ファイルを 1 回書く。
--- GLOBAL.slot_load（スロット読込）: スロット変数を戻して値の無いものへ既定値を入れ、続きの場所が在ればスロットの写しの控えへ戻り、無ければ控えと取っておいた演劇を捨てる。
--- GLOBAL.slot_clear（スロット消去）: スロット変数を全部消して既定値を入れ、控えと取っておいた演劇を捨てる。保存したスロットには触れない。
--- GLOBAL.slot_info（スロット情報）: スロットの表題と日時の新しい表を返す。
--- GLOBAL.save_count（保存数）: 保存のあるスロットの数を返す。
--- スロットは pasta.save の pasta_slots に、文字列にそろえたスロットの名前をキーにして持つ。

local GLOBAL = require("pasta.builtin").definer(require("pasta.global"))
local SLOT_VARS = require("pasta.slot_vars")
local CHECKPOINT = require("pasta.checkpoint")
local STORE = require("pasta.store")

local TITLE_KEYS = { ["表題"] = true, title = true }

local function fill_defaults(target)
    require("pasta.save_default").fill(target, SLOT_VARS.is_slot)
end

local function report(act, label, subject, detail, warning)
    local FAILURE = require("pasta.failure")
    return FAILURE.report(act, {
        label = FAILURE.LABEL[label], subject = subject, detail = detail, warning = warning,
    })
end

-- 数は文字列へ、空でない文字列はそのまま。ほかは札を出して nil
local function slot_key(act, subject, slot)
    if type(slot) == "number" then return tostring(slot) end
    if type(slot) == "string" and slot ~= "" then return slot end
    local FAILURE = require("pasta.failure")
    return report(act, "BAD_NAME", subject, FAILURE.kind_of(slot),
        "SLOT - bad slot name: " .. subject .. " " .. FAILURE.quoted(slot))
end

-- 予約の表。表でなければ、読む時は空と見て、書く時は作り直す（どちらも警告する）
local function slots_table(for_write)
    local save = require("pasta.save")
    local slots = save.pasta_slots
    if type(slots) == "table" then return slots end
    if slots ~= nil then
        require("@pasta_log").warn("SLOT - pasta_slots is not a table: " .. type(slots))
    end
    if not for_write then return {} end
    save.pasta_slots = {}
    return save.pasta_slots
end

local function is_text(v) return type(v) == "string" end
local function is_table(v) return type(v) == "table" end

local function valid_here(here, line)
    return is_table(here) and is_text(here.global) and is_text(here.local_key) and is_text(here.scene_name)
        and type(line) == "number" and line >= 1 and line % 1 == 0
end

-- スロットの形が崩れていないか（欄の型で見分ける）
local function valid(entry)
    if not (is_table(entry) and is_table(entry.slot) and is_text(entry.saved)) then return false end
    if entry.here == nil then return true end
    local actors = entry.actors
    return valid_here(entry.here, entry.line) and is_table(entry.var) and is_table(entry.args)
        and (entry.arrived == nil or type(entry.arrived) == "boolean")
        and is_table(actors) and is_table(actors.spots) and is_table(actors.looks) and is_table(actors.cues)
end

local function saved_at(act)
    local req = act._resume_req or act.req
    local d = type(req) == "table" and require("pasta.shiori.clock").date(req) or nil
    if d == nil then d = os.date("*t") end
    return string.format("%04d/%02d/%02d %02d:%02d", d.year, d.month, d.day, d.hour, d.min)
end

-- 階層（ファイル属性を含むグローバル → ローカル）で最後に宣言された表題。無ければ書いた名前
local function title_of(here)
    if here == nil or type(require("pasta.scene").get(here.global, here.local_key)) ~= "function" then
        return nil
    end
    local by_local = require("pasta.store").scene_attrs[here.global] or {}
    local keys = { "__start__" }
    if here.local_key ~= "__start__" then keys[2] = here.local_key end
    local title
    for _, key in ipairs(keys) do
        for _, item in ipairs(by_local[key] or {}) do
            if item.op == nil and TITLE_KEYS[item.key] and item.value ~= nil then title = tostring(item.value) end
        end
    end
    return title or here.scene_name
end

--- スロット保存: 前の 1 本を先に返してから、いちばん新しい控えの写しと日時をスロットに置き、保存ファイルを 1 回書く
---@param act ShioriAct
---@param slot number|string
function GLOBAL.slot_save(act, slot)
    if CHECKPOINT.seeking(act) then return end
    local key = slot_key(act, "＞スロット保存", slot)
    if key == nil then return end
    require("pasta.play").flush(act)
    local cp = CHECKPOINT.latest(act)
    local entry = cp and SLOT_VARS.writable(cp, "pasta_slots", -1) or { slot = SLOT_VARS.copy() }
    entry.saved = saved_at(act)
    slots_table(true)[key] = entry
    local ok, err = require("@pasta_persistence").save(require("pasta.save"))
    if not ok then
        report(act, "SLOT", "＞スロット保存", "保存ファイルを書けない",
            "GLOBAL.slot_save - cannot write save file: " .. tostring(err))
    end
end

GLOBAL["スロット保存"] = GLOBAL.slot_save

-- 控えと、演劇中断で取っておいた演劇を捨てる（組み立て中の 1 本にも、捨てた演劇を置き直させない）
local function discard_stage(act)
    CHECKPOINT.discard(act, "clear")
    STORE.play.held = nil
    act._play_held_op = nil
    if act._play_pending then act._play_pending.held_op = nil end
end

-- 戻れなかった理由 → 札・詳細・警告の頭
local LOAD_FAILURE = {
    scene = { "SCENE_NOT_FOUND", nil, "scene not found" },
    line = { "SLOT", "その行に着かない", "line not reached" },
    mode = { "SLOT", "その行に着かない", "line not reached in stage mode" },
    error = { "SLOT", "途中でエラー", "error while seeking" },
    notify = { "MISUSE", "シーンの中から呼ぶ", "not in a scene coroutine" },
}

--- スロット読込: スロット変数を戻し、続きの場所が在ればスロットの写しの控えへ戻る（成功すると戻らない）
---@param act ShioriAct
---@param slot number|string
function GLOBAL.slot_load(act, slot)
    if CHECKPOINT.seeking(act) then return end
    local subject = "＞スロット読込"
    local key = slot_key(act, subject, slot)
    if key == nil then return end
    local entry = slots_table(false)[key]
    if entry == nil or not valid(entry) then
        local detail = entry == nil and "保存が無い" or "形が崩れている"
        report(act, "SLOT", subject, detail, "GLOBAL.slot_load - " .. detail .. ": " .. key)
        return
    end
    if entry.here == nil then
        SLOT_VARS.restore(entry.slot)
        fill_defaults(require("pasta.save"))
        discard_stage(act)
        return
    end
    local cp = SLOT_VARS.writable(entry, "pasta_slots", -1)
    fill_defaults(cp.slot)
    local _, why, message = CHECKPOINT.restore(act, cp)
    local f = LOAD_FAILURE[why] or LOAD_FAILURE.error
    local warning = string.format("GLOBAL.slot_load - %s: slot=%s scene=%s line=%s", f[3], key,
        cp.here.global, tostring(cp.line))
    if message then warning = warning .. ": " .. message end
    report(act, f[1], subject, f[2], warning)
end

GLOBAL["スロット読込"] = GLOBAL.slot_load

--- スロット消去: スロット変数を全部消して既定値を入れ、控えと取っておいた演劇を捨てる（保存したスロットは変えない）
---@param act ShioriAct
function GLOBAL.slot_clear(act)
    if CHECKPOINT.seeking(act) then return end
    SLOT_VARS.restore({})
    fill_defaults(require("pasta.save"))
    discard_stage(act)
end

GLOBAL["スロット消去"] = GLOBAL.slot_clear

--- スロット情報: 表題と日時の新しい表（保存が無いか形が崩れていれば nil）
---@param act ShioriAct
---@param slot number|string
---@return { ["表題"]: string|nil, title: string|nil, ["日時"]: string, datetime: string }|nil
function GLOBAL.slot_info(act, slot)
    local key = slot_key(act, "＠スロット情報", slot)
    if key == nil then return nil end
    local entry = slots_table(false)[key]
    if not valid(entry) then return nil end
    local title = title_of(entry.here)
    return { ["表題"] = title, title = title, ["日時"] = entry.saved, datetime = entry.saved }
end

GLOBAL["スロット情報"] = GLOBAL.slot_info

--- 保存数: 保存のあるスロットの数（自動保存と名前のスロットも 1 つと数え、形の崩れたスロットは数えない）
---@return integer
function GLOBAL.save_count()
    local n = 0
    for _, entry in pairs(slots_table(false)) do
        if valid(entry) then n = n + 1 end
    end
    return n
end

GLOBAL["保存数"] = GLOBAL.save_count
