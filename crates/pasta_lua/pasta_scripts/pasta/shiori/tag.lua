--- @module pasta.shiori.tag
--- さくらスクリプトのタグの引数を守る関数と、数の十進の表記

local TAG = {}

--- タグの引数を守る（`\`・`%`・`]` のエスケープ後、`,` か `"` があれば `"` で囲み中の `"` を二重にする）
--- @param s string
--- @return string
function TAG.arg(s)
    s = s:gsub("\\", "\\\\")
    s = s:gsub("%%", "\\%%")
    s = s:gsub("]", "\\]")
    if s:find('[,"]') then
        s = s:gsub('"', '""')
        s = '"' .. s .. '"'
    end
    return s
end

--- 数を十進の文字列にする（整数の値で絶対値が 2^53 より小さければ `%d`、ほかは tostring）
--- @param n number
--- @return string
function TAG.num(n)
    if n == math.floor(n) and math.abs(n) < 2 ^ 53 then
        return string.format("%d", n)
    end
    return tostring(n)
end

--- タグ全体（`\![` .. 各引数を守って "," でつないだ物 .. `]`）を組む
--- @param parts string[]
--- @return string
function TAG.bang(parts)
    local out = {}
    for i = 1, #parts do
        out[i] = TAG.arg(parts[i])
    end
    return "\\![" .. table.concat(out, ",") .. "]"
end

return TAG
