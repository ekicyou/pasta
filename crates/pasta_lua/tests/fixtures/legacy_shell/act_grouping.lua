--- @module legacy_shell.act_grouping
--- 移す前の pasta.act の話者のまとめの局所関数の写し（旧版との照合の基準）

--- 話者のトークンか（talk・sakura_script・アクター付きの raw_script＝未登録アクターの目印）。
--- グループ化と actor_proxy の「直前の話者」の遡りが同じ判定を使う
--- @param token table トークン
--- @return boolean
local function is_speaker_token(token)
    local t = token.type
    return t == "talk" or t == "sakura_script" or (t == "raw_script" and token.actor ~= nil)
end

--- トークン配列をアクター切り替え境界でグループ化
--- @param tokens table[] フラットなトークン配列
--- @return table[] グループ化されたトークン配列
local function group_by_actor(tokens)
    if not tokens or #tokens == 0 then
        return {}
    end

    local result = {}
    local current_actor_token = nil -- 現在の type="actor" トークン
    local current_actor = nil       -- 現在のアクター（nilは未設定）

    for _, token in ipairs(tokens) do
        local t = token.type

        if t == "spot" then
            -- spot はグループを閉じない
            table.insert(result, token)
        elseif t == "clear_spot" then
            -- clear_spot は現在のグループを閉じる（後の発言・表示制御は新しいグループに入る）
            table.insert(result, token)
            current_actor_token = nil
            current_actor = nil
        elseif is_speaker_token(token) then
            local talk_actor = token.actor
            if current_actor_token == nil or talk_actor ~= current_actor then
                current_actor_token = {
                    type = "actor",
                    actor = talk_actor,
                    tokens = {}
                }
                table.insert(result, current_actor_token)
                current_actor = talk_actor
            end
            table.insert(current_actor_token.tokens, token)
        elseif t == "raw_script" then
            -- アクターグループ存在時はグループ内に追加、不在時はresultに直接追加
            if current_actor_token then
                table.insert(current_actor_token.tokens, token)
            else
                table.insert(result, token)
            end
        else
            -- 現在のグループが無い場合（出力の先頭や clear_spot の後で、発言より先に積まれた場合）は
            -- アクター nil（アクター未指定）のグループを開いて入れ、切替タグなしで積んだ位置に出す
            -- yield 直後の act:surface(…) など、1 回の出力の先頭に積むと起きる
            if not current_actor_token then
                current_actor_token = { type = "actor", actor = nil, tokens = {} }
                table.insert(result, current_actor_token)
                current_actor = nil
            end
            table.insert(current_actor_token.tokens, token)
        end
    end

    return result
end

--- 継ぎ目の位置に offset を足して dest へ加える（dest が nil なら新しい表を作る）
--- @param dest integer[]|nil
--- @param seams integer[]|nil
--- @param offset integer
--- @return integer[]|nil
local function add_seams(dest, seams, offset)
    if not seams then return dest end
    dest = dest or {}
    for _, p in ipairs(seams) do
        table.insert(dest, p + offset)
    end
    return dest
end

local PARALLEL_CLOSE = "\\![parallel,0]"

--- 開いたままのパラレルの区間を、字の終わり（単語の終わり）で閉じる。
--- 続く字とつなぐと区間の終わりが分からなくなるので、つなぐ前に呼ぶ
--- @param text string
--- @return string
local function close_parallel(text)
    local open
    for pos in text:gmatch("()\\!%[parallel,1%]") do open = pos end
    if open and not text:find(PARALLEL_CLOSE, open, true) then return text .. PARALLEL_CLOSE end
    return text
end

--- グループ化トークン内の連続talkトークンを統合
--- @param grouped table[] グループ化されたトークン配列
--- @return table[] 統合済みトークン配列
local function merge_consecutive_talks(grouped)
    local result = {}

    for _, token in ipairs(grouped) do
        if token.type == "actor" then
            local merged_tokens = {}
            local pending_talk = nil

            for _, inner in ipairs(token.tokens) do
                if inner.type == "talk" then
                    if pending_talk then
                        pending_talk.text = close_parallel(pending_talk.text)
                        -- 連続talk: テキスト結合（継ぎ目は結合前の長さだけずらす）
                        pending_talk.seams = add_seams(pending_talk.seams, inner.seams, #pending_talk.text)
                        pending_talk.text = pending_talk.text .. inner.text
                    else
                        -- 新規talk開始（継ぎ目は写して持ち、元の表を書き換えない）
                        pending_talk = {
                            type = "talk",
                            actor = inner.actor,
                            text = inner.text,
                            seams = add_seams(nil, inner.seams, 0)
                        }
                    end
                else
                    if pending_talk then
                        table.insert(merged_tokens, pending_talk)
                        pending_talk = nil
                    end
                    table.insert(merged_tokens, inner)
                end
            end

            if pending_talk then
                table.insert(merged_tokens, pending_talk)
            end

            table.insert(result, {
                type = "actor",
                actor = token.actor,
                tokens = merged_tokens
            })
        else
            table.insert(result, token)
        end
    end

    return result
end

return {
    is_speaker_token = is_speaker_token,
    group_by_actor = group_by_actor,
    add_seams = add_seams,
    close_parallel = close_parallel,
    merge_consecutive_talks = merge_consecutive_talks,
}
