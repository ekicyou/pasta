--- @module pasta.shiori.tag
--- さくらスクリプトのタグの引数を守る関数と数の表記（計算は `@pasta_sakura_script` の `_internal` にある）

local internal = require("@pasta_sakura_script")._internal
if not internal then
    error("@pasta_sakura_script に _internal が無い（替え玉には本物の _internal を入れる）")
end

local TAG = {}

--- @type fun(s: string): string
TAG.arg = internal.tag_arg

--- @type fun(n: number): string
TAG.num = internal.tag_num

--- @type fun(parts: string[]): string
TAG.bang = internal.tag_bang

return TAG
