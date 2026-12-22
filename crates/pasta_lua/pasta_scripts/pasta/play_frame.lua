--- @module pasta.play_frame
--- 1 本の枠（頭と末尾の字・形の差し替えの口・パラレルの印）を組む

---@alias FrameKind "click"|"choice"|"none"
---@alias FrameForm "normal"|"read_skip"|"again"|"return"

---@class PlayFrame
---@field mode PlayMode
---@field kind FrameKind
---@field form FrameForm
---@field action boolean        アクション行を持つ 1 本か
---@field id string|nil         待つ 1 本の ID
---@field next_ms number|nil    `！クリック待ち（ミリ秒）` かオートの時間
---@field marks table|nil       その 1 本の ！クリック待ち の印（出し直しで待ち方を決め直す時に使う）
---@field skip boolean|nil      出し直しの 1 本を、既読スキップの形の末尾で出すか
---@field last boolean|nil      シーンの最後のアクション行の 1 本か
---@field here PlayHere|nil
---@field line integer|nil      N 行目
---@field read boolean|nil      組む前に既読だったか（演劇だけ）
---@field advance boolean|nil   進めた続きの最初の 1 本か（形 advance を足す）
---@field raw table[]|nil       待つ 1 本の素のトークン（パラレルの区間は縮めた物。出し直しで組み直す）
---@field head string[]         頭に足す字（on_head の受け手が足す）
---@field held_op PlayHeld|nil  確定で STORE.play.held に置く演劇中断
---@field resume PlayHeld|nil   演劇再開の 1 本（確定で外見と残る命令を待ちの写しへ戻す）
---@field checkpoint table|nil  その 1 本の始まりの控え（演劇の確定で STORE.play.checkpoint に置く）

local FRAME = {}

local function play() return require("pasta.play") end

local TALK, STAGE, SETTING = "トーク", "演劇", "設定"

local OPEN = "\\![parallel,1]"
local CLOSE = "\\![parallel,0]"
local TEXT_TYPES = { talk = true, sakura_script = true }

local forms = {}
local head_receivers = {}

local function raise(id)
    return "\\![raise,OnPlayNext," .. id .. "]"
end

-- 既定は SSP の形。どれも (末尾, 頭) を返す
local DEFAULT = {}

function DEFAULT.tail(frame)
    local head, tail = "", ""
    if frame.mode == SETTING then
        head, tail = "\\__v[disable]", "\\__v"
    end
    if frame.kind ~= "click" then return tail, head end
    if frame.next_ms and frame.last then
        -- 続きの無い 1 本は、時間のイベントの返事で \x を解けないので、時間の待ちにする
        tail = tail .. string.format("\\_w[%d]", math.floor(frame.next_ms))
    elseif frame.next_ms then
        tail = tail .. string.format("\\![timerraise,%d,1,OnPlayNext,%s]\\x\\![timerraise,0,1,OnPlayNext]",
            math.floor(frame.next_ms), frame.id)
    else
        tail = tail .. "\\x"
    end
    return tail .. raise(frame.id), head
end

function DEFAULT.read_skip(frame)
    return raise(frame.id), "\\_q"
end

-- SSP は拾わなかったクリックを受けて次の 1 本を返すだけ
function DEFAULT.advance()
    return "", ""
end

local function warn(msg)
    require("@pasta_log").warn(msg)
end

local function has_choice(tokens)
    for _, t in ipairs(tokens) do
        if t.type == "choice" then return true end
        if t.type == "actor" and t.tokens and has_choice(t.tokens) then return true end
    end
    return false
end

-- 印の時間 → 引数の無い印（時間を付けない）→ クリック待ちモードのオートの順
local function next_ms(act, marks)
    if marks and marks.next_ms then return marks.next_ms end
    if marks and marks.click_only then return nil end
    local save = act.save or require("pasta.save")
    if save["クリック待ちモード"] == "オート" then return tonumber(save["クリック待ち時間"]) end
    return nil
end

-- クリックを待つ 1 本の待ち方（出し直しの 1 本も、今のモードで決める）
local function click_wait(act, config, unit, frame)
    if frame.form == "again" then
        frame.marks = unit.marks
        -- 待っていた演劇の 1 本は、確定した時に既読になっている
        if frame.mode == STAGE then
            frame.read = true
            frame.skip = (act.save or require("pasta.save"))["既読スキップモード"] == "入"
        end
    else
        frame.marks = act.cue_marks
        if unit.form == "read_skip" and frame.mode == STAGE then
            frame.form = "read_skip"
            config.no_wait = true
            config.cue_instant = false
        end
    end
    if frame.form ~= "read_skip" and not frame.skip then frame.next_ms = next_ms(act, frame.marks) end
end

--- 組み立ての前: 枠を決め、組み立ての設定（no_wait・cue_instant）を変える。
--- 枠の元は PLAY が組み立ての直前に置く act._play_unit（mode・here・line、省ける kind = "none"・form・action・read）で、
--- 1 回の組み立てで使い切る。置かれていない組み立て（get_property の一時の列など）には枠を付けない
---@param act table
---@param config table BUILDER.build に渡す設定
---@param tokens table[]|nil 組み立てるトークン列
---@return PlayFrame|nil
function FRAME.open(act, config, tokens)
    local unit = act._play_unit
    act._play_unit = nil
    if unit == nil or tokens == nil then return nil end
    local frame = {
        mode = unit.mode,
        kind = "none",
        form = "normal",
        action = unit.action ~= false,
        here = unit.here,
        line = unit.line,
        read = unit.read,
        advance = act._play_advance,
        last = unit.last,
        head = {},
        held_op = unit.held_op,
        resume = unit.resume,
        checkpoint = unit.checkpoint,
    }
    unit.frame = frame
    act._play_advance = nil
    if frame.mode == TALK or unit.kind == "none" then return frame end
    if unit.form == "return" then
        frame.kind, frame.form, frame.id = "click", "return", play().next_id()
        return frame
    end
    frame.raw = unit.raw or FRAME.strip_parallel(tokens, true)
    if unit.form == "again" then
        frame.form = "again"
        config.no_wait = true
        config.cue_instant = false
    end
    if has_choice(tokens) then
        frame.kind = "choice"
        return frame
    end
    frame.kind = "click"
    frame.id = play().next_id()
    click_wait(act, config, unit, frame)
    return frame
end

--- 形を引く（登録が無いか受け手が失敗したら SSP の形）
---@param name "tail"|"read_skip"|"advance"
---@param frame PlayFrame
---@return string tail
---@return string head
function FRAME.form(name, frame)
    local fn = forms[name]
    if fn then
        local ok, tail, head = pcall(fn, frame)
        if ok then return tail or "", head or "" end
        warn(string.format("FRAME.form - receiver failed: name='%s': %s", name, tostring(tail)))
    end
    return DEFAULT[name](frame)
end

local function ends(frame)
    if frame.form == "return" then return raise(frame.id), "" end
    local tail, head = FRAME.form((frame.form == "read_skip" or frame.skip) and "read_skip" or "tail", frame)
    if frame.form == "again" then
        if frame.mode ~= SETTING then head, tail = "\\__v[disable]" .. head, "\\__v" .. tail end
        -- 既読スキップの形の頭は、字を一度に出す字を自分で持つ
        if not frame.skip then head = "\\_q" .. head end
    end
    return tail, head
end

--- 組み立ての後: 頭と末尾（文字列の最後の \e の手前）を足した字を返す
---@param act table
---@param frame PlayFrame|nil
---@param script string|nil
---@return string|nil
function FRAME.close(act, frame, script)
    if script == nil or frame == nil or frame.mode == TALK then return script end
    -- 設定の行は記録しないので、目印の口を呼ばない
    if frame.mode ~= SETTING then
        for _, fn in ipairs(head_receivers) do
            local ok, err = pcall(fn, act, frame)
            if not ok then warn("FRAME.close - head receiver failed: " .. tostring(err)) end
        end
    end
    local tail, head = ends(frame)
    if frame.advance then
        local t, h = FRAME.form("advance", frame)
        head, tail = h .. head, tail .. t
    end
    local at = script:match("^.*()\\e") or #script + 1
    return head .. table.concat(frame.head) .. script:sub(1, at - 1) .. tail .. script:sub(at)
end

-- mark の始めと終わりの位置。`\\` の後ろは字なので、`\` は次の 1 字と組で読み飛ばす
local function find_mark(text, mark)
    local at = text:find("\\", 1, true)
    while at do
        if text:sub(at, at + #mark - 1) == mark then return at, at + #mark - 1 end
        at = text:find("\\", at + 2, true)
    end
end

--- パラレルの印が tokens[from..] の talk と sakura_script の本文に在るか（まとまりの中も見る）
---@param tokens table[]
---@param from integer|nil
---@return boolean
function FRAME.has_parallel(tokens, from)
    for i = from or 1, #tokens do
        local t = tokens[i]
        if t.type == "actor" and t.tokens and FRAME.has_parallel(t.tokens, 1) then return true end
        if TEXT_TYPES[t.type] and t.text ~= nil and find_mark(tostring(t.text), OPEN) then return true end
    end
    return false
end

local function remove_marks(text)
    return (text:gsub("(\\.)([^\\]*)", function(head, rest)
        local after = head == "\\!" and rest:match("^%[parallel,[01]%](.*)$")
        return after or nil
    end))
end

local function last_surface(section)
    local last = ""
    for pos, head in section:gmatch("()(\\.)") do
        if head == "\\s" then last = section:match("^\\s%b[]", pos) or section:match("^\\s%d", pos) or last end
    end
    return last
end

-- 区間は開く印から閉じる印まで（無ければ本文の終わりまで）
local function collapse(text)
    local i, j = find_mark(text, OPEN)
    if not i then return remove_marks(text) end
    local rest = text:sub(j + 1)
    local k, l = find_mark(rest, CLOSE)
    local section = k and rest:sub(1, k - 1) or rest
    local after = k and rest:sub(l + 1) or ""
    return remove_marks(text:sub(1, i - 1)) .. last_surface(section) .. collapse(after)
end

local function copy(t)
    local c = {}
    for k, v in pairs(t) do c[k] = v end
    return c
end

--- パラレルの印を消した列を返す（元の列は変えない）。collapse なら区間を中の最後の \s[n] だけにする
---@param tokens table[]
---@param collapse_section boolean
---@return table[]
function FRAME.strip_parallel(tokens, collapse_section)
    local out = {}
    for i, t in ipairs(tokens) do
        if t.type == "actor" and t.tokens then
            t = copy(t)
            t.tokens = FRAME.strip_parallel(t.tokens, collapse_section)
        elseif TEXT_TYPES[t.type] and type(t.text) == "string" and t.text:find("\\![parallel,", 1, true) then
            t = copy(t)
            t.text = collapse_section and collapse(t.text) or remove_marks(t.text)
        end
        out[i] = t
    end
    return out
end

--- 待っている 1 本を組み直す枠の元（出し直しと演劇再開が使う）。
--- 素のトークンの無い待ちは戻る時の 1 本目で、N 行目をまだ見せていないので、同じ形で組み直す
---@param wait PlayWait
---@return table
function FRAME.again_unit(wait)
    return {
        mode = wait.mode, here = wait.here, line = wait.line, kind = wait.kind,
        form = wait.raw and "again" or "return", raw = wait.raw, marks = wait.marks, last = wait.last,
    }
end

--- 出し直しの 1 本（待っている 1 本の時点のアクター状態を全部書き、素のトークンを新しい ID で組み直す）。
--- 仮置きは PLAY.stage に入り、応答に入った時の確定で新しい ID が待ちになる
---@param wait PlayWait
---@param req table|nil
---@return string|nil script
---@return PlayFrame|nil frame
function FRAME.reshow(wait, req)
    local STORE = require("pasta.store")
    local CUE = require("pasta.cue")
    local now = CUE.snapshot_actor()
    CUE.restore_actor(wait.actors or {})
    local state = CUE.push_actor_state({ token = {} }).token
    CUE.restore_actor(now)
    local tokens = {}
    if #state > 0 then tokens[1] = { type = "actor", tokens = state } end
    for _, t in ipairs(wait.raw or {}) do tokens[#tokens + 1] = t end
    local act = require("pasta.shiori.act").new(STORE.actors, req)
    local unit = FRAME.again_unit(wait)
    act._play_tokens = tokens
    act._play_unit = unit
    local script = act:build()
    return script, unit.frame
end

--- 戻る時の 1 本目（字も \x も無く、末尾で raise を打つ）。中身は呼び手が渡す
---@param act table
---@param tokens table[] 積むトークン
---@param here PlayHere
---@param line integer
---@param checkpoint table|nil 確定で STORE.play.checkpoint に置く控え
---@return string
function FRAME.return_script(act, tokens, here, line, checkpoint)
    for _, t in ipairs(tokens) do act.token[#act.token + 1] = t end
    local unit = { mode = STAGE, here = here, line = line, form = "return", checkpoint = checkpoint }
    act._play_unit = unit
    local script = act:build()
    if script ~= nil then return script end
    -- 書く物が無くても続きのイベントは要る（値なしを返すと、出口が呼んだコルーチンを再開してしまう）
    local frame = unit.frame
    if frame == nil then
        act._play_unit = unit
        frame = FRAME.open(act, {}, {})
    end
    script = FRAME.close(act, frame, "\\e")
    play().stage(act, frame, script)
    return script
end

--- 形の差し替えの口。fn(frame) は (末尾, 頭) を返す
---@param name "tail"|"read_skip"|"advance"
---@param fn fun(frame: PlayFrame): string, string|nil
function FRAME.define_form(name, fn)
    if DEFAULT[name] == nil then
        error(string.format("FRAME.define_form: unknown form '%s'", tostring(name)), 2)
    end
    forms[name] = fn
end

--- 枠の頭の口（ふつう・既読スキップ・出し直しの 1 本に同じに渡る。設定の 1 本には渡らない）。fn は frame.head に字を足す
---@param fn fun(act: table, frame: PlayFrame)
function FRAME.on_head(fn)
    head_receivers[#head_receivers + 1] = fn
end

--- 登録した口を消す（テストの準備だけが呼ぶ）
function FRAME._reset()
    forms = {}
    head_receivers = {}
end

return FRAME
