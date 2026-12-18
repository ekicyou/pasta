--- @module pasta.shiori.cue_render
--- cue の描画の殻。計算は @pasta_sakura_script の _internal（Rust）にある

local SAKURA_SCRIPT = require("@pasta_sakura_script")
local INTERNAL = SAKURA_SCRIPT._internal
    or error("@pasta_sakura_script に _internal が無い（替え玉には本物の _internal を入れる）")
local ENV = require("pasta.shiori.build_env")
local render, refresh, finish = INTERNAL.cue_render, ENV.refresh, ENV.finish

--- @class CueRenderCtx
--- @field instant boolean
--- @field pending table<string, CueValue>
--- @field emitted boolean
--- @field cue_only boolean
--- @field cue_seen boolean

local CUE_RENDER = {}

--- 1 回の組み立ての文脈を作る
--- @type fun(opts: { instant: boolean }|nil): CueRenderCtx
CUE_RENDER.new = INTERNAL.cue_new

--- cue のトークンをタグの文字列にする。出さない時は ""
--- @param ctx CueRenderCtx
--- @param token CueToken
--- @param spots table<string, integer>|nil アクター名 → スコープ
--- @param cur_spot integer|nil 今の吹き出し
--- @return string
function CUE_RENDER.render(ctx, token, spots, cur_spot)
    return finish(render(ctx, token, spots, cur_spot, refresh(SAKURA_SCRIPT)))
end

return CUE_RENDER
