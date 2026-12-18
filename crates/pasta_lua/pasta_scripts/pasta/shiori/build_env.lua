--- @module pasta.shiori.build_env
--- 組み立ての前に Rust へ渡す値を集め、Rust が返した警告とエラーの後始末をする

local ENV = {}

-- scripts/ に置いた古い pasta/cue.lua は CUE._formats を持たないので、この名前で CUE.format_of を引く
local KNOWN_NAMES = {
    "曲", "環境音", "効果音", "音量", "待つ", "クリック待ち",
    "位置", "重ね順", "大きさ", "透明度", "舞台", "転換",
}

local function formats_of(CUE)
    if CUE._formats then return CUE._formats end
    local t = {}
    for _, name in ipairs(KNOWN_NAMES) do t[name] = CUE.format_of(name) end
    return t
end

local env = { call = pcall }

--- 組み立て 1 回分の値を集める。返す表は毎回同じ表
--- @param sakura table @pasta_sakura_script
--- @return table
function ENV.refresh(sakura)
    -- テストがモジュールを読み直しても今の物を渡すよう、呼ぶたびに引く
    local FAILURE = require("pasta.failure")
    env.cue_state = require("pasta.store").cue_state
    env.save = require("pasta.save")
    env.baseware = require("pasta.baseware")
    env.balloon_warning = FAILURE.enabled()
    env.no_spot_label = FAILURE.LABEL.CUE_NO_SPOT
    env.formats = formats_of(require("pasta.cue"))
    env.unregistered = FAILURE._unregistered
    env.passthrough = sakura.talk_to_script == sakura._internal.talk_passthrough
    return env
end

--- 警告をログに出し、作者の関数のエラーを同じ値で投げ直し、出力を返す
--- @param out string|nil
--- @param warnings string[]|nil
--- @param err table|nil 1 番目に作者の関数が投げた値
--- @return string|nil
function ENV.finish(out, warnings, err)
    if warnings then
        local log = require("@pasta_log")
        for _, w in ipairs(warnings) do log.warn(w) end
    end
    if err then error(err[1], 0) end
    return out
end

return ENV
