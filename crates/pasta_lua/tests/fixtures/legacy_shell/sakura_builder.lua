--- @module pasta.shiori.sakura_builder
--- さくらスクリプトビルダーモジュール
---
--- グループ化されたトークン配列をさくらスクリプト文字列に変換するモジュール。
--- pasta.shiori.act の build() から呼び出される。

local BUILDER = {}

local SAKURA_SCRIPT = require "@pasta_sakura_script"
local log = require "@pasta_log"
local buf = require("string.buffer")
local APPEARANCE = require("pasta.shiori.appearance")
local STYLE = require("pasta.shiori.actor_style")
local FAILURE = require("pasta.failure")
local CUE_RENDER = require("pasta.shiori.cue_render")

--- \q[display,target] 内のデリミタ文字をエスケープ
--- @param s string エスケープ対象の文字列
--- @return string エスケープ済み文字列
local function escape_choice(s)
    s = s:gsub("\\", "\\\\")
    s = s:gsub("%]", "\\]")
    s = s:gsub(",", "\\,")
    return s
end

--- choiceトークンを \![*]\q[display,target(,scope)] へ変換する
--- scope（選択肢を出したグローバルシーン名）は OnChoiceSelectEx の Reference2 として戻る。
--- On・script: で始まる ID は SSP が第 3 引数以降を別の意味で使うため付けない。
--- @param inner table choiceトークン
--- @return string さくらスクリプト
local function choice_to_script(inner)
    local target = inner.target
    local s = "\\![*]\\q[" .. escape_choice(inner.display) .. "," .. escape_choice(target)
    if type(inner.scope) == "string"
        and target:sub(1, 2) ~= "On" and target:sub(1, 7) ~= "script:" then
        s = s .. "," .. escape_choice(inner.scope)
    end
    return s .. "]"
end

--- スポットタグを生成（SSP ukadoc準拠: 常に\p[ID]形式）
--- @param spot_id number スポットID番号
--- @return string スポットタグ
local function spot_to_tag(spot_id)
    return string.format("\\p[%d]", spot_id)
end

--- actor_spots の全エントリを個別 nil クリアする（テーブル再割り当てを回避）
--- @param actor_spots table<string, integer> アクターごとのスポット位置マップ（直接変更される）
local function clear_spots(actor_spots)
    for name in pairs(actor_spots) do
        actor_spots[name] = nil
    end
end

--- nil ならビルドローカルの空状態（BUILDER.build の複雑度を増やさないため外出し）
local function appearance_or_new(appearance)
    return appearance or APPEARANCE.new()
end

--- アクター切り替え時にスポットタグ `\p[spot]` を出力し、直後に外見の復旧タグを出力する。
--- スポット解決（未設定→0＋警告。未登録アクターは目印で報告済みなので警告しない）・`\p[spot]` 出力・復旧タグ出力・装いの出し入れのタグ出力のみを行い、
--- 段落区切り改行の判定・出力・保留（pending）はすべて呼び出し側（BUILDER.build ループ）が担う。
--- 復旧タグは talk 経路を通らないため has-text・pending に影響しない。
--- @param buffer table 出力バッファ（string.buffer）
--- @param actor_spots table<string, integer> アクターごとのスポット位置マップ
--- @param actor table 切り替え先アクター（非nil保証は呼び出し元）
--- @param appearance table 外見状態（直接変更される）
--- @param tokens table[] 切り替え先グループの内側トークン列（先頭タグ列の判定用）
--- @param style table 装いの状態（pasta.shiori.actor_style。直接変更される）。復旧タグの後に装いの出し入れのタグを出す
--- @return number spot 切り替え後のスポットID
local function emit_actor_switch(buffer, actor_spots, actor, appearance, tokens, style)
    local actor_name = actor.name
    local spot = actor_spots[actor_name]
    if spot == nil then
        spot = 0
        if actor_name and not FAILURE.is_unregistered_actor(actor) then
            log.warn(string.format("actor_spots fallback: '%s' -> spot=0", actor_name))
        end
    end

    buffer:put(spot_to_tag(spot))
    buffer:put(APPEARANCE.restore(appearance, actor, spot, tokens))
    buffer:put(STYLE.switch(style, actor, spot))
    return spot
end

--- 文字を表示するタグの名前
local CHAR_TAGS = { _u = true, _m = true, ["&"] = true }

--- 単位が字を表示するか（文字を表示するタグ、または中身のある囲み）
local function unit_shows_text(name, literal)
    return CHAR_TAGS[name] or (literal ~= nil and literal ~= "")
end

--- テキストに字が 1 文字以上あるか。
--- `\` 以外の文字・エスケープ・単位にならない `\`・字を表示する単位があれば真
--- @param s string
--- @return boolean
local function has_text(s)
    local pos = 1
    while pos <= #s do
        if s:sub(pos, pos) ~= "\\" then
            return true
        end
        local name, _, next_pos, literal = APPEARANCE.tag_at(s, pos)
        if not name or unit_shows_text(name, literal) then
            return true
        end
        pos = next_pos
    end
    return false
end

--- テキスト中のタグと囲みに字を表示するものがあるか（タグ以外の文字とエスケープは数えない）
--- @param s string
--- @return boolean
local function script_shows_text(s)
    local pos = 1
    while true do
        local i = s:find("\\", pos, true)
        if not i then
            return false
        end
        local name, _, next_pos, literal = APPEARANCE.tag_at(s, i)
        if name and unit_shows_text(name, literal) then
            return true
        end
        pos = next_pos
    end
end

--- 内側トークンが字を出すか。判定は talk_to_script の前のテキストに対して行う
--- @param inner table 内側トークン
--- @return boolean
local function emits_text(inner)
    if inner.text == nil then
        return false
    end
    local text = tostring(inner.text) -- 数値などは talk_to_script と同じく文字列として読む
    if inner.type == "talk" then
        return has_text(text)
    elseif inner.type == "sakura_script" then
        return script_shows_text(text)
    end
    return false -- それ以外の型は字を出さない
end

--- テキストの中の、引数の無い `\c` の場所（字の判定と同じく APPEARANCE.tag_at で読む。
--- エスケープと囲みの中はタグとして読まない）
--- @param s string
--- @return integer|nil first 最初の `\c` の位置（無ければ nil）
--- @return integer|nil after 最後の `\c` の直後の位置
local function clear_span(s)
    local first, after
    local pos = 1
    while true do
        local i = s:find("\\", pos, true)
        if not i then
            return first, after
        end
        local name, arg, next_pos = APPEARANCE.tag_at(s, i)
        if name == "c" and arg == nil then
            first = first or i
            after = next_pos
        end
        pos = next_pos
    end
end

--- 内側トークンの字と、台詞に書いた `\c`（吹き出しの消去）を読む。
--- `\c` を読むのは talk・sakura_script のテキストだけ（raw_script・選択肢の表示は読まない）
--- @param inner table 内側トークン
--- @return boolean lead 最初の `\c` より前に字があるか（`\c` が無ければ emits_text と同じ）
--- @return boolean cleared 引数の無い `\c` があるか
--- @return boolean trail 最後の `\c` より後ろに字があるか
local function text_parts(inner)
    local t = inner.type
    if inner.text == nil or (t ~= "talk" and t ~= "sakura_script") then
        return false, false, false
    end
    local text = tostring(inner.text)
    local first, after = clear_span(text)
    if not first then
        return emits_text(inner), false, false
    end
    return emits_text({ type = t, text = text:sub(1, first - 1) }), true,
        emits_text({ type = t, text = text:sub(after) })
end

--- 列の状態（BudouxColumn）。talk_to_script が 3 つ目の引数として読み書きする
--- @param columns table<integer, table> スポット ID → 列の状態（1 回の出力の中だけ持つ）
--- @param spot integer
--- @return table 列の状態（無ければ 1 列目・字数 0・budoux の並びで作る）
local function column_at(columns, spot)
    local column = columns[spot]
    if column == nil then
        column = { line = 1, width = 0, jump = false }
        columns[spot] = column
    end
    return column
end

--- 次の列へ n 列進める（Rust の ColumnMove::Next の写し。片方だけ直さない）。
--- 行の状態（Lua だけの欄 joinable・line_pending）は区切れにする
local function next_column(column, n)
    column.line = column.line + n
    column.width = 0
    column.joinable = nil
    column.line_pending = nil
end

--- 最初の列へ戻す（Rust の ColumnMove::First の写し。片方だけ直さない）
local function first_column(column)
    column.line = 1
    column.width = 0
    column.jump = false
    column.joinable = nil
    column.line_pending = nil
end

--- 列は動かさず、行の状態だけを区切れにする（話し手の切り替え。列がまだ無ければ何もしない）
--- @param column table|nil 列の状態
local function break_line(column)
    if column ~= nil then
        column.joinable = nil
        column.line_pending = nil
    end
end

--- 単位が列をどう動かすか（Rust の line_breaker.rs の column_move の写し。片方だけ直さない）
--- @param name string|nil APPEARANCE.tag_at の名前
--- @param arg string|nil 引数
--- @return "next"|"first"|"jump"|nil 次（\n・\n[…]）・最初（\c）・飛ぶ（\_l[…]）。動かない単位は nil
local function column_move(name, arg)
    if name == "n" then
        return "next"
    elseif name == "c" and arg == nil then
        return "first"
    elseif name == "_l" and arg ~= nil then
        return "jump"
    end
    return nil
end

--- 文字列が単位にならない `\` で終わるか（APPEARANCE.tag_at と同じ読み方。エスケープ・囲みは除く）
--- @param s string
--- @return boolean
local function ends_with_lone_backslash(s)
    if s:byte(-1) ~= 92 then -- 92 は `\`。ほとんどの出力はここで終わる
        return false
    end
    local pos = 1
    while true do
        local i = s:find("\\", pos, true)
        if not i then
            return false
        end
        local name, _, next_pos = APPEARANCE.tag_at(s, i)
        if name == nil and next_pos == i + 1 and i == #s then
            return true
        end
        pos = next_pos
    end
end

--- 出力バッファを包み、最後に足した片が単位にならない `\` で終わるか（lone）を覚える。
--- put は pasta が出す片を足す。片が `\` で始まり、直前の出力が単独の `\` で終わっていれば、
--- `\` を 1 つ足してエスケープの `\\` にしてから足す（片の頭のタグが前の `\` とつながって `\\` に化けるのを防ぐ）。
--- put_raw は作者が書いた片（作者が書いた頭のままの台詞・raw_script）を、守らずにそのまま足す。
--- 空の片は lone を変えない
--- @param inner table 出力バッファ（string.buffer）
--- @return table
local function tracking_buffer(inner)
    local b = { lone = false }
    function b:put_raw(s)
        if s ~= "" then
            inner:put(s)
            self.lone = ends_with_lone_backslash(s)
        end
        return self
    end
    function b:put(s)
        if self.lone and s:byte(1) == 92 then -- 92 は `\`
            inner:put("\\")
            self.lone = false -- 足した後の末尾はエスケープ。続く片は自分の頭から読む
        end
        return self:put_raw(s)
    end
    function b:tostring()
        return inner:tostring()
    end
    return b
end

--- テスト用の内部の表（公開の API ではない。マニュアルに載せない）
BUILDER._internal = {
    next_column = next_column,
    first_column = first_column,
    column_move = column_move,
    tracking_buffer = tracking_buffer,
}

-- 台詞の間のト書きの置き場。字に数えず列も動かさないタグなので、BudouX・待ち・行末の判定を素通りする
local CUE_SLOT = "\\![\31cue,%d]"
local CUE_SLOT_PATTERN = "\\!%[\31cue,(%d+)%]"

--- 台詞 last・ト書き held・台詞 inner を、置き場を挟んだ 1 つの台詞の写しにする
local function join_talk(last, held, inner)
    local text, cues, seams = tostring(last.text), {}, {}
    for i, c in ipairs(last.cues or {}) do cues[i] = c end
    for i, p in ipairs(last.seams or {}) do seams[i] = p end
    for _, c in ipairs(held) do
        cues[#cues + 1] = c
        text = text .. CUE_SLOT:format(#cues)
    end
    for _, p in ipairs(inner.seams or {}) do
        seams[#seams + 1] = p + #text
    end
    return {
        type = "talk",
        actor = last.actor,
        text = text .. tostring(inner.text),
        seams = (last.seams or inner.seams) and seams or nil,
        cues = cues,
    }
end

--- ト書きを挟んでつなげる台詞か（空や単独の `\` で終わる台詞は、置き場のタグが化けるのでつながない）
local function joinable_talk(token)
    if token == nil or token.type ~= "talk" then
        return false
    end
    local text = tostring(token.text)
    return text ~= "" and not ends_with_lone_backslash(text)
end

--- 台詞・ト書き…・台詞の並びを、ト書きの置き場を挟んだ 1 つの台詞につなぐ。
--- ト書きで台詞を分けると BudouX の語と列が変わるため、台詞は 1 つのまま変換する
--- @param tokens table[] まとまりの内側トークン（merge_consecutive_talks の後）
--- @return table[] つないだ並び（つないだ台詞は写しで、cues にト書きを置き場の順に持つ）
local function join_cue_talks(tokens)
    local out, held = {}, {}
    local function flush()
        for _, c in ipairs(held) do
            out[#out + 1] = c
        end
        held = {}
    end
    for _, inner in ipairs(tokens) do
        local last = out[#out]
        if inner.type == "cue" and joinable_talk(last) then
            held[#held + 1] = inner
        elseif inner.type == "talk" and #held > 0 then
            out[#out] = join_talk(last, held, inner)
            held = {}
        else
            flush()
            out[#out + 1] = inner
        end
    end
    flush()
    return out
end
BUILDER._internal.join_cue_talks = join_cue_talks

--- 幅つきの改行のタグ。spot_newlines と choice_newlines の両方がこれを使う
--- @param ratio number 行の高さに対する倍率
--- @return string `\n[N]`（N は ratio を 100 倍して小数点以下を切り捨てた整数）
local function newline_tag(ratio)
    return string.format("\\n[%d]", math.floor(ratio * 100))
end

--- 選択肢の後の改行のタグ。N が 100 なら今と同じ `\n`、それ以外は newline_tag と同じ `\n[N]`
--- @param ratio number 行の高さに対する倍率（after_choice_newlines）
--- @return string
local function plain_newline_tag(ratio)
    local tag = newline_tag(ratio)
    if tag == "\\n[100]" then
        return "\\n"
    end
    return tag
end

--- 行の改行のタグ（line_newlines）。N が 0 以下なら ""（入れない）、それ以外は plain_newline_tag と同じ
--- @param ratio number 行の高さに対する倍率
--- @return string
local function line_newline_tag(ratio)
    if math.floor(ratio * 100) <= 0 then
        return ""
    end
    return plain_newline_tag(ratio)
end
BUILDER._internal.line_newline_tag = line_newline_tag

--- 台詞の位置 pos から単位を 1 つ読む（読み方は has_text・script_shows_text と同じ）
--- @param text string
--- @param pos integer
--- @param stop integer タグ以外の字の並びをここで止める（次の継ぎ目の位置）
--- @param is_talk boolean talk なら真（タグ以外の字・単位にならない `\` も見える字に数える）
--- @return integer next_pos 単位の直後の位置
--- @return boolean visible 見える字か
--- @return boolean moves 列を動かす単位か（column_move が「次」「最初」「飛ぶ」のどれか）
local function read_unit(text, pos, stop, is_talk)
    if text:byte(pos) ~= 92 then -- 92 は `\`
        local i = text:find("\\", pos, true) or (#text + 1)
        return math.min(i, stop), is_talk, false
    end
    local name, arg, next_pos, literal = APPEARANCE.tag_at(text, pos)
    if name == nil then
        return next_pos, is_talk, false
    end
    return next_pos, unit_shows_text(name, literal) == true, column_move(name, arg) ~= nil
end
BUILDER._internal.read_unit = read_unit

--- 継ぎ目の並びに位置 pos があるか
local function has_seam(seams, pos)
    for _, p in ipairs(seams or {}) do
        if p == pos then
            return true
        end
    end
    return false
end

--- 位置 pos の単位が引数のある `\_w[…]` か
local function author_wait_at(text, pos)
    if text:byte(pos) ~= 92 then -- 92 は `\`
        return false
    end
    local name, arg = APPEARANCE.tag_at(text, pos)
    return name == "_w" and arg ~= nil
end

--- 位置 pos から続くト書きの置き場を飛ばした位置
local function skip_cue_slots(text, pos)
    while true do
        local _, e = text:find("^" .. CUE_SLOT_PATTERN, pos)
        if e == nil then
            return pos
        end
        pos = e + 1
    end
end

--- 行末の単位（トークン k の pos で終わる）のすぐ後ろに作者の `\_w[…]` が続くか（ト書きは飛ばして見る）。
--- テキストの終わりなら、次のトークンが継ぎ目の無い sakura_script のときだけその頭を見る
local function author_wait_after(tokens, k, pos)
    local inner = tokens[k]
    local text = tostring(inner.text)
    local after = skip_cue_slots(text, pos + 1)
    if has_seam(inner.seams, pos + 1) or has_seam(inner.seams, after) then
        return false
    end
    if after <= #text then
        return author_wait_at(text, after)
    end
    local j = k + 1
    while tokens[j] ~= nil and tokens[j].type == "cue" do
        j = j + 1
    end
    local nxt = tokens[j]
    return nxt ~= nil and nxt.type == "sakura_script" and nxt.text ~= nil
        and not has_seam(nxt.seams, 1) and author_wait_at(tostring(nxt.text), 1)
end

--- 行を閉じる。最後の見える単位 last があれば、その終わりを行末として ends に記録する
--- @return nil 閉じた後の last
local function close_line(ends, tokens, last)
    if last ~= nil then
        local list = ends[last.k] or {}
        ends[last.k] = list
        list[#list + 1] = { pos = last.pos, author_wait = author_wait_after(tokens, last.k, last.pos) }
    end
    return nil
end

--- トークン k のテキストを単位ごとに読み、継ぎ目で行を閉じる（継ぎ目の扱いは join_lines と同じ）
--- @return table|nil last まだ閉じていない行の最後の見える単位 { k, pos }
local function walk_text(ends, tokens, k, last)
    local inner = tokens[k]
    local text = tostring(inner.text)
    local seams = inner.seams or {}
    local is_talk = inner.type == "talk"
    local s, pos = 1, 1
    while pos <= #text do
        while seams[s] and seams[s] <= pos do
            last = close_line(ends, tokens, last)
            s = s + 1
        end
        local next_pos, visible = read_unit(text, pos, seams[s] or (#text + 1), is_talk)
        if visible then
            last = { k = k, pos = next_pos - 1 }
        end
        pos = next_pos
    end
    if seams[s] then -- テキストの終わり（#text + 1）の継ぎ目
        last = close_line(ends, tokens, last)
    end
    return last
end

--- まとまりの内側トークン列から、トークンごとの行末を求める
--- @param tokens table[] まとまりの内側トークン（結合済み）
--- @return table<integer, table[]> トークンの添字 → { pos = 元のテキストの行末の字の最後のバイト, author_wait = 真偽 } の並び
local function find_line_ends(tokens)
    local ends, last = {}, nil
    for k, inner in ipairs(tokens) do
        local t = inner.type
        if (t == "talk" or t == "sakura_script") and inner.text ~= nil then
            last = walk_text(ends, tokens, k, last)
        elseif t == "choice" then
            last = close_line(ends, tokens, last)
        end
    end
    close_line(ends, tokens, last)
    return ends
end
BUILDER._internal.find_line_ends = find_line_ends

--- 継ぎ目に達したときの行の状態。保留のまま来たら（字の無い行の後）その位置に改行を出し、保留は立てたまま
--- @param column table 列の状態
--- @param out string[] 差し込んだテキストの片
--- @param tag string 改行のタグ
local function reach_seam(column, out, tag)
    if column.line_pending then
        out[#out + 1] = tag
    else
        column.line_pending = column.joinable
    end
end

--- 読んだ単位で行の状態を動かす。保留のまま見える字に来たら、その字の直前に改行を出す
--- @param column table 列の状態
--- @param out string[] 差し込んだテキストの片
--- @param tag string 改行のタグ
--- @param visible boolean
--- @param moves boolean
local function step_unit(column, out, tag, visible, moves)
    if visible then
        if column.line_pending then
            out[#out + 1] = tag
            column.line_pending = nil
        end
        column.joinable = true
    elseif moves then
        column.line_pending = nil
        column.joinable = nil
    end
end

--- 行末の位置を、差し込んだ片の分だけずらした新しい並びにする
--- @param ends table[] 元のテキストの行末
--- @param pieces table[] 差し込んだ片 { pos = 元の位置（この字の前に入った）, len = バイト数 }
--- @return table[]
local function shift_ends(ends, pieces)
    local out = {}
    for i, e in ipairs(ends) do
        local pos = e.pos
        for _, p in ipairs(pieces) do
            if p.pos <= e.pos then
                pos = pos + p.len
            end
        end
        out[i] = { pos = pos, author_wait = e.author_wait }
    end
    return out
end

--- 台詞に行の改行を差し込み、行末の位置を差し込んだ後のテキストの位置に写す（line_newlines が nil・0 なら台詞を読まない）
--- @param inner table talk・sakura_script のトークン（seams: 行の頭のバイト位置の昇順）
--- @param column table 話し手のスポットの列の状態（joinable・line_pending を読み書きする）
--- @param ratio number|nil config.line_newlines
--- @param ends table[]|nil 元のテキストの行末 { pos, author_wait }
--- @return any text 変換に渡すテキスト（差し込まなければ inner.text をそのまま返す）
--- @return table[]|nil ends 写した行末（差し込まなければ受け取ったまま）
local function join_lines(inner, column, ratio, ends)
    if ratio == nil or ratio == 0 or inner.text == nil then
        return inner.text, ends
    end
    local tag = line_newline_tag(ratio)
    local text = tostring(inner.text)
    local seams = inner.seams or {}
    local is_talk = inner.type == "talk"
    local out, pieces, k, pos = {}, {}, 1, 1
    local function note(n)
        for _ = n + 1, #out do
            pieces[#pieces + 1] = { pos = pos, len = #tag }
        end
    end
    while pos <= #text do
        -- 単位の途中に落ちた継ぎ目は、その単位の後で達したとみなす
        while seams[k] and seams[k] <= pos do
            local n = #out
            reach_seam(column, out, tag)
            note(n)
            k = k + 1
        end
        local next_pos, visible, moves = read_unit(text, pos, seams[k] or (#text + 1), is_talk)
        local n = #out
        step_unit(column, out, tag, visible, moves)
        note(n)
        out[#out + 1] = text:sub(pos, next_pos - 1)
        pos = next_pos
    end
    for _ = k, #seams do -- テキストの終わり（#text + 1）の継ぎ目
        reach_seam(column, out, tag)
    end
    local s = table.concat(out)
    if s == text then
        return inner.text, ends
    end
    return s, ends and shift_ends(ends, pieces)
end
BUILDER._internal.join_lines = join_lines

-- 行末の無いトークンに渡す。nil を渡すと talk_to_script は最後の見える字を行末とみなす
local NO_LINE_ENDS = {}

--- 区切りを出して 1 列進める。区切りを出す所はすべてここを通す
--- @param buffer table tracking_buffer
--- @param column table 列の状態
--- @param tag string 区切りのタグ（"" なら出さず、列も動かさない）
local function put_break(buffer, column, tag)
    if tag == "" then
        return
    end
    buffer:put(tag)
    next_column(column, 1)
end

--- 選択肢の制限時間のミリ秒を 0 へ向けて切り捨てた整数にする（数でない・NaN・無限は 0）
--- @param ms any
--- @return integer
local function timeout_ms(ms)
    if type(ms) ~= "number" or ms ~= ms or ms == math.huge or ms == -math.huge then
        return 0
    end
    return ms >= 0 and math.floor(ms) or math.ceil(ms)
end

-- 1 回の組み立ての間だけ talk_to_script へ渡す設定（BUILDER.build の頭で毎回決め直す）
local talk_opts = nil
local NO_WAIT = { no_wait = true }

--- actorグループ内の単一トークンをさくらスクリプト文字列へ変換する
--- @param actor table|nil グループの発言アクター
--- @param inner table グループ内トークン
--- @param column table 話し手のスポットの列の状態（talk・sakura_script・newline・clear が動かす）
--- @param line_newlines number|nil 行の改行の幅（config.line_newlines）
--- @param ends table[]|nil このトークンの元のテキストの行末（find_line_ends。nil なら行末なし）
--- @return string 変換結果（下記以外の型のトークンは空文字列）
local function inner_token_to_string(actor, inner, column, line_newlines, ends)
    local inner_type = inner.type

    if inner_type == "talk" or inner_type == "sakura_script" then
        local text, mapped = join_lines(inner, column, line_newlines, ends or NO_LINE_ENDS)
        return SAKURA_SCRIPT.talk_to_script(actor, text, column, mapped, talk_opts)
    elseif inner_type == "surface" then
        return string.format("\\s[%s]", tostring(inner.id))
    elseif inner_type == "wait" then
        return string.format("\\_w[%d]", inner.ms)
    elseif inner_type == "newline" then
        next_column(column, inner.n)
        return string.rep("\\n", inner.n)
    elseif inner_type == "clear" then
        first_column(column)
        return "\\c"
    elseif inner_type == "raw_script" then
        return inner.text
    elseif inner_type == "choice" then
        return choice_to_script(inner)
    elseif inner_type == "choice_timeout" then
        return string.format("\\![set,choicetimeout,%d]", timeout_ms(inner.ms))
    end
    return ""
end

--- 変換の出力の頭が作者の書いたものか（前の単独の `\` を守らない所）。
--- raw_script と、出力の頭の 2 バイトがテキストの頭と同じ台詞（作者が書いた頭のタグ）。
--- talk_to_script が台詞の頭に改行を入れたときは頭が違うので、pasta が出す片として守る
--- @param inner table 内側トークン
--- @param s string 変換の出力
--- @return boolean
local function head_written_by_author(inner, s)
    local t = inner.type
    if t == "raw_script" then
        return true
    end
    return (t == "talk" or t == "sakura_script") and s:sub(1, 2) == tostring(inner.text):sub(1, 2)
end

--- actorグループ内の単一トークンをさくらスクリプトへ変換して出力し、外見状態に観測させる
--- @param buffer table 出力バッファ（string.buffer）
--- @param actor table|nil グループの発言アクター
--- @param inner table グループ内トークン
--- @param appearance table 外見状態（直接変更される）
--- @param spot integer|nil 現在スコープの解決済みスポットID
--- @param column table 話し手のスポットの列の状態
--- @param style table 装いの状態（直接変更される）。変換後の文字列を出力の前に STYLE.through に通す
--- @param line_newlines number|nil 行の改行の幅（config.line_newlines）
--- @param ends table[]|nil このトークンの元のテキストの行末
--- @param render_cue function ト書きのトークンをタグの文字列にする（台詞の中の置き場に出す）
local function emit_inner_token(buffer, actor, inner, appearance, spot, column, style, line_newlines, ends, render_cue)
    local s = inner_token_to_string(actor, inner, column, line_newlines, ends)
    -- 頭が作者の書いたものかは、装いを差し込む前の出力で決める
    local by_author = head_written_by_author(inner, s)
    s = STYLE.through(style, actor, spot, s)
    -- ト書きの出力は外見の記録に入れない
    local observed = s
    if inner.cues then
        observed = s:gsub(CUE_SLOT_PATTERN, "")
        s = s:gsub(CUE_SLOT_PATTERN, function(n)
            local cue = inner.cues[tonumber(n)]
            return cue and render_cue(cue) or ""
        end)
    end
    -- pasta が出したタグ（頭の改行・`\c`・表情・ウェイトなど）を、前の出力の単独の `\` に食わせない
    if by_author then
        buffer:put_raw(s)
    else
        buffer:put(s)
    end
    -- raw_script はアクター未指定の生さくらスクリプトとして観測する
    local speaker = actor
    if inner.type == "raw_script" then
        speaker = nil
    end
    APPEARANCE.observe(appearance, speaker, spot, observed)
end

--- 選択肢の直前に出す区切り
--- @param tail "text"|"choice"|nil その吹き出しに最後に表示したもの
--- @param choice_newlines number 字の後の選択肢の前の改行幅
--- @param after_choice_newlines number 選択肢の後の改行幅
--- @return string 空文字列（最初の選択肢）、`\n[N]`（字の後）、選択肢の後の区切りのどれか
local function choice_break(tail, choice_newlines, after_choice_newlines)
    if tail == "text" then
        return newline_tag(choice_newlines)
    elseif tail == "choice" then
        return plain_newline_tag(after_choice_newlines)
    end
    return ""
end

--- @class BuildConfig
--- @field spot_newlines number|nil スポット変更時の改行量（デフォルト1.5）
--- @field choice_newlines number|nil 字の後の選択肢の前の改行量（デフォルト1.5）
--- @field after_choice_newlines number|nil 選択肢の後の改行幅（既定 1.0。N が 100 なら `\n`）
--- @field line_newlines number|nil 同じ話し手の行の頭の改行幅（nil・0 なら入れない）
--- @field columns_out table|nil 渡すと終わりの列の状態（スポット ID → BudouxColumn）を書き出す（テスト用。公開の API ではない）
--- @field cue CueRenderCtx|nil ト書きの組み立ての文脈（無ければ瞬間の命令を出す文脈を作る）
--- @field no_wait boolean|nil 真なら句読点の後の待ちと行末の待ちを出さない

--- 終わりの列の状態を columns_out に書き出す（無ければ何もしない。今までどおり捨てる）
--- @param out table|nil
--- @param columns table<integer, table>
local function export_columns(out, columns)
    for spot, column in pairs(out and columns or {}) do
        out[spot] = column
    end
end

--- まとめたトークン列に、字のある台詞か選択肢があるか。
--- 台詞は talk のトークンで、テキストに字が出るもの（has_text。組み立ての段落の区切りと同じ判定）。
--- 表情の単語（字が \s[5] だけの talk）・空の talk・sakura_script・raw_script（失敗の表記を含む）・
--- surface・wait・newline・clear・choice_timeout・spot・clear_spot は数えない
--- @param groups table[] グループ化されたトークン配列（ACT_IMPL.build の戻り値）
--- @return boolean
function BUILDER.speaks(groups)
    for _, token in ipairs(groups) do
        -- talk と choice はアクターのグループの中にだけ入る
        for _, inner in ipairs(token.type == "actor" and token.tokens or {}) do
            if inner.type == "choice" or (inner.type == "talk" and emits_text(inner)) then
                return true
            end
        end
    end
    return false
end

--- まとめたトークン列の最後の choice_timeout トークン。選択肢が 1 つも無ければ nil
--- @param groups table[] グループ化されたトークン配列（ACT_IMPL.build の戻り値）
--- @return table|nil
function BUILDER.last_choice_timeout(groups)
    local has_choice, last = false, nil
    for _, token in ipairs(groups) do
        for _, inner in ipairs(token.type == "actor" and token.tokens or {}) do
            if inner.type == "choice" then
                has_choice = true
            elseif inner.type == "choice_timeout" then
                last = inner
            end
        end
    end
    return has_choice and last or nil
end

--- 組み立ての文脈（無ければ瞬間の命令を出す文脈を作る）
local function cue_ctx_of(config)
    return config.cue or CUE_RENDER.new({ instant = true })
end

-- 割り当ての行は何も出さないので、ト書きだけの 1 本を 204 にする妨げにしない
local NOT_OUTPUT = { spot = true, clear_spot = true }

--- cue と割り当てでないトークンを 1 つでも見たら「cue だけ」を偽にし、cue を見たら印を立てる（まとまりは中のトークンを見る）
local function note_cue_only(ctx, token)
    for _, inner in ipairs(token.type == "actor" and token.tokens or { token }) do
        if inner.type == "cue" then
            ctx.cue_seen = true
        elseif not NOT_OUTPUT[inner.type] then
            ctx.cue_only = false
        end
    end
end

--- グループ化されたトークン配列をさくらスクリプト文字列に変換
--- @param grouped_tokens table[] グループ化されたトークン配列
--- @param config BuildConfig|nil 設定
--- @param input_actor_spots table<string, integer>|nil アクターごとのスポット位置マップ（直接変更される）
--- @param appearance table|nil 外見状態（直接変更される。nil ならビルドローカルの空状態）
--- @return string さくらスクリプト文字列（\e終端）
-- ponytail: トークン種別の分岐が集まるため複雑度 29 > 15 を許容。分割はリファクタ時に（特性化テスト先行）。
function BUILDER.build(grouped_tokens, config, input_actor_spots, appearance) -- luacheck: ignore 561
    config = config or {}
    local spot_newlines = config.spot_newlines or 1.5
    local choice_newlines = config.choice_newlines or 1.5
    local after_choice_newlines = config.after_choice_newlines or 1.0
    local line_newlines = config.line_newlines
    talk_opts = config.no_wait and NO_WAIT or nil
    local buffer = tracking_buffer(buf.new())

    local actor_spots = input_actor_spots or {}
    -- 外見状態も直接変更する（nilの場合はビルドローカル。clear_spot では破棄しない）
    appearance = appearance_or_new(appearance)
    -- 装いの状態はビルドごとに作り、次のビルドへ持ち越さない
    local style = STYLE.new()
    -- ビルドローカル状態機械（完全遅延方式）
    local last_actor = nil    -- 最後に発言したActor
    local last_spot = nil     -- 最後のスポットID（＝現在スコープ）
    -- 解決済みスポットIDごとに、同一ビルド内で字を出すトークン（emits_text）を出力済みか。
    -- 段落区切り改行の判定材料（「バルーンに既にテキストがあるか」の意味論）。
    local spot_has_text = {}  -- table<integer, boolean>
    -- 現在スコープ（last_spot）に対する段落区切り改行の保留フラグ。
    -- 切替のたびに破棄→切替先の has-text で再評価されるため単一 boolean で表現できる。
    local pending_break = false
    -- スポットIDごとに、その吹き出しに最後に表示したもの（"text"・"choice"。無ければ未表示）。
    -- 選択肢の前と、選択肢の後の字の前の区切りの判定材料。
    -- 話し手なしのグループの中（last_spot が nil の間）はスポット 0 として数える。
    local spot_tail = {}      -- table<integer, "text"|"choice">
    -- スポットごとの列の状態（BudouxColumn）。talk_to_script に渡し、区切りで進める。出力ごとに作って捨てる
    local columns = {}        -- table<integer, BudouxColumn>
    local cue_ctx = cue_ctx_of(config)
    local function render_cue(inner)
        return CUE_RENDER.render(cue_ctx, inner, actor_spots, last_spot)
    end

    for _, token in ipairs(grouped_tokens) do
        local t = token.type
        note_cue_only(cue_ctx, token)

        if t == "spot" then
            if token.actor and token.actor.name then
                actor_spots[token.actor.name] = token.spot
            end
        elseif t == "clear_spot" then
            -- has-text 全体・最後に表示したもの全体と pending もリセットする
            clear_spots(actor_spots)
            last_actor = nil
            last_spot = nil
            spot_has_text = {}
            spot_tail = {}
            columns = {}
            pending_break = false
        elseif t == "actor" then
            local actor = token.actor

            if actor and last_actor ~= actor then
                -- 切替先スポットの has-text で pending を再評価する（旧 pending は暗黙破棄）。
                -- 先出し版の last_spot ~= spot / last_spot == spot ガードは復活させない。
                local spot = emit_actor_switch(buffer, actor_spots, actor, appearance, token.tokens, style)
                pending_break = (spot_has_text[spot] == true)
                -- 切り替えは行の状態の区切れ（字の無い行の継ぎ目で spot_newlines と重ねない）
                break_line(columns[spot])
                last_spot = spot
                last_actor = actor
            end

            local tail_spot = last_spot or 0 -- 話し手なしのグループはスポット 0 の吹き出しに出る
            local column = column_at(columns, tail_spot) -- グループの話し手のスポットの列の状態
            local tokens = join_cue_talks(token.tokens)
            local ends = find_line_ends(tokens)
            for k, inner in ipairs(tokens) do
                -- lead: 字を出すトークンか（台詞に書いた `\c` があれば、最初の `\c` より前の字だけを見る）
                local lead, cleared, trail = text_parts(inner)
                if inner.type == "cue" then
                    -- 改行の段・外見の記録・装い・列・選択肢の前後の状態を通さない
                    buffer:put(render_cue(inner))
                elseif inner.type == "clear" then
                    -- 現在スポットの has-text を偽へリセットし pending を破棄する。
                    -- クリアで区切るべき先行テキストが消えるため、後続テキスト直前に改行を出さない。
                    -- 最後に表示したものも消す（消した吹き出しの最初の選択肢を区切らない）。
                    emit_inner_token(buffer, actor, inner, appearance, last_spot, column, style, line_newlines, ends[k],
                        render_cue)
                    pending_break = false
                    if last_spot ~= nil then
                        spot_has_text[last_spot] = false
                    end
                    spot_tail[tail_spot] = nil
                elseif inner.type == "choice" then
                    -- 選択肢。直前に区切り（字の後は choice_newlines、選択肢の後は after_choice_newlines の幅）を出す。
                    -- 字には数えない（has-text・pending 不変。保留は次の字の直前で出る）。
                    put_break(buffer, column,
                        choice_break(spot_tail[tail_spot], choice_newlines, after_choice_newlines))
                    spot_tail[tail_spot] = "choice"
                    emit_inner_token(buffer, actor, inner, appearance, last_spot, column, style, line_newlines, ends[k],
                        render_cue)
                elseif lead then
                    -- 字を出すトークン（字のある talk・字を表示する sakura_script）。
                    -- 改行 → has-text 設定 → 本文 の順を厳守。
                    -- 区切りは 1 つだけ出す（保留があればそれだけ。無くて選択肢の後なら after_choice_newlines の幅）。
                    if pending_break then
                        put_break(buffer, column, newline_tag(spot_newlines))
                        pending_break = false
                    elseif spot_tail[tail_spot] == "choice" then
                        put_break(buffer, column, plain_newline_tag(after_choice_newlines))
                    end
                    if last_spot ~= nil then
                        spot_has_text[last_spot] = true
                    end
                    spot_tail[tail_spot] = "text"
                    emit_inner_token(buffer, actor, inner, appearance, last_spot, column, style, line_newlines, ends[k],
                        render_cue)
                else
                    -- 字の無い talk・字を表示しない sakura_script・surface・wait・newline・
                    -- choice_timeout・raw_script。変換出力のみ（has-text・pending・最後に表示したもの不変）。
                    emit_inner_token(buffer, actor, inner, appearance, last_spot, column, style, line_newlines, ends[k],
                        render_cue)
                end
                if cleared then
                    -- 台詞に書いた `\c`（字のある・無いどちらのトークンにも当てる）。
                    -- clear のトークンと同じに状態を戻す。最後の `\c` より後ろの字は、
                    -- 消した吹き出しの最初の字として記録する（区切りは出さない）。
                    pending_break = false
                    if last_spot ~= nil then
                        spot_has_text[last_spot] = trail
                    end
                    spot_tail[tail_spot] = trail and "text" or nil
                end
            end
        elseif t == "raw_script" then
            buffer:put_raw(token.text)
            APPEARANCE.observe(appearance, nil, nil, token.text)
        end
    end

    -- 未フラッシュの pending は出力せず破棄してから `\e` を付与。
    export_columns(config.columns_out, columns)
    buffer:put("\\e")
    return buffer:tostring()
end

return BUILDER
