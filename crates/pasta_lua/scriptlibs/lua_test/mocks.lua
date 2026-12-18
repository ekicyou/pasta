--- Lua mock injection library for pasta backend modules.
--- Provides default stubs and install/reset API for test isolation.
local M = {}

-- Module names
local MODULES = {
    "@pasta_persistence",
    "@pasta_search",
    "@pasta_sakura_script",
    "@pasta_config",
    "@pasta_log",
}

local real_internal = nil
-- install() で入れた替え玉。その `_internal` を本物と取り違えない
local installed = setmetatable({}, { __mode = "k" })

local function grab_real_internal()
    local loaded = package.loaded["@pasta_sakura_script"]
    if type(loaded) == "table" and not installed[loaded] and loaded._internal ~= nil then
        real_internal = loaded._internal
    end
end

grab_real_internal()

-- Default stub factories

function M.make_persistence()
    return {
        load = function() return {} end,
        save = function(_data) return true end,
    }
end

function M.make_search()
    return setmetatable({}, {
        __index = function() return function() return nil end end,
    })
end

function M.make_sakura_script()
    return {
        talk_to_script = (real_internal and real_internal.talk_passthrough)
            or function(_actor, text) return text or "" end,
        break_lines = function(text, ...) return text or "" end,
        _internal = real_internal,
    }
end

function M.make_config()
    return {}
end

function M.make_log()
    local noop = function() end
    return {
        trace = noop,
        debug = noop,
        info = noop,
        warn = noop,
        error = noop,
    }
end

-- Map from short name to module name and factory
local FACTORY_MAP = {
    persistence = { name = "@pasta_persistence", factory = M.make_persistence },
    search = { name = "@pasta_search", factory = M.make_search },
    sakura_script = { name = "@pasta_sakura_script", factory = M.make_sakura_script },
    config = { name = "@pasta_config", factory = M.make_config },
    log = { name = "@pasta_log", factory = M.make_log },
}

--- Install all module stubs into package.loaded.
--- @param opts table|nil Optional table of custom stubs keyed by short name (e.g., { persistence = {...} })
function M.install(opts)
    grab_real_internal()
    opts = opts or {}
    if opts.sakura_script and opts.sakura_script._internal == nil then
        opts.sakura_script._internal = real_internal
    end
    for short, entry in pairs(FACTORY_MAP) do
        local stub = opts[short] or entry.factory()
        installed[stub] = true
        package.loaded[entry.name] = stub
    end
end

--- Reset all module stubs (set package.loaded entries to nil).
function M.reset()
    grab_real_internal()
    for _, name in ipairs(MODULES) do
        package.loaded[name] = nil
    end
end

return M
