--- @module pasta.builtin
--- 組み込みの命令の印。pasta が GLOBAL に定めた関数を、ゴーストが定めた関数と見分ける。

local BUILTIN = {}

local marked = setmetatable({}, { __mode = "k" })

--- fn が pasta の定めた GLOBAL の関数か（同じ名前へゴーストが入れ直した関数は違う）
--- @param fn any
--- @return boolean
function BUILTIN.is(fn)
    return marked[fn] == true
end

--- GLOBAL へ書く窓口を返す。関数を書くと組み込みの印が付き、読むと GLOBAL の値が返る
--- @param GLOBAL table pasta.global の表
--- @return table
function BUILTIN.definer(GLOBAL)
    return setmetatable({}, {
        __index = GLOBAL,
        __newindex = function(_, key, value)
            if type(value) == "function" then marked[value] = true end
            GLOBAL[key] = value
        end,
    })
end

return BUILTIN
