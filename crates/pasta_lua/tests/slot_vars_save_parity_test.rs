//! 控えの写し（SLOT_VARS.writable）と保存ファイルの変換（@pasta_persistence の save → load）の一致の確認。

mod common;

use pasta_lua::loader::PersistenceConfig;
use pasta_lua::runtime::persistence;
use tempfile::TempDir;

const CHECK: &str = r#"
local SLOT_VARS = require("pasta.slot_vars")

local function same(a, b)
    if type(a) ~= type(b) then return false end
    if type(a) ~= "table" then return a == b end
    for k, v in next, a do
        if not same(v, b[k]) then return false end
    end
    for k in next, b do
        if a[k] == nil then return false end
    end
    return true
end

local function nest(levels)
    local t = {}
    for _ = 2, levels do t = { n = t } end
    return t
end

local cyclic = { name = "loop" }
cyclic.self = cyclic

local samples = {
    ["function"] = function() end,
    ["function in table"] = { keep = 1, fn = function() end },
    ["cyclic"] = cyclic,
    ["mixed"] = { 1, 2, name = "x" },
    ["hole"] = { 1, nil, 3 },
    ["hole in table"] = { keep = 1, list = { [1] = "a", [3] = "c" } },
    ["depth at limit"] = nest(28),
    ["depth over limit"] = nest(29),
    ["leading zero keys"] = { ["01"] = "a", ["02"] = "b" },
    ["number keys"] = { 10, 20, 30 },
    ["sparse number keys"] = { [2] = "b", [3] = "c" },
    ["empty nested"] = { a = {}, b = { c = {} } },
    ["scalars"] = { s = "文字", i = 3, f = 1.5, t = true, f2 = false },
    ["array of tables"] = { { a = 1 }, { a = 2 } },
    ["array with function"] = { 1, function() end },
}

local persistence = require("@pasta_persistence")
local bad = {}
for name, sample in pairs(samples) do
    local expected = SLOT_VARS.writable(sample, "sample")
    assert(persistence.save({ pasta_slots = { k = { slot = { v = sample } } } }))
    local loaded = persistence.load().pasta_slots.k.slot
    if not same(expected, loaded.v) then bad[#bad + 1] = name end
    local entry = SLOT_VARS.writable({ slot = { v = sample } }, "pasta_slots", -1)
    if not same(expected, entry.slot.v) then bad[#bad + 1] = name .. " (entry)" end
    local var = SLOT_VARS.writable({ v = sample }, "var", 0)
    if not same(expected, var.v) then bad[#bad + 1] = name .. " (var table)" end
end
if SLOT_VARS.writable(samples["depth at limit"], "sample") == nil then bad[#bad + 1] = "depth at limit dropped" end
table.sort(bad)
return table.concat(bad, ", ")
"#;

#[test]
fn slot_vars_writable_matches_persistence_roundtrip() {
    let lua = common::e2e_helpers::create_runtime_with_finalize().unwrap();
    let dir = TempDir::new().unwrap();
    let config = PersistenceConfig {
        obfuscate: false,
        file_path: "save.toml".to_string(),
        debug_mode: false,
    };
    let module = persistence::register(&lua, &config, dir.path()).unwrap();
    let loaded: mlua::Table = lua
        .globals()
        .get::<mlua::Table>("package")
        .unwrap()
        .get("loaded")
        .unwrap();
    loaded.set("@pasta_persistence", module).unwrap();

    let mismatched: String = lua.load(CHECK).eval().unwrap();
    assert_eq!(mismatched, "", "写しと保存ファイルで残る値が違うサンプル");
}

#[test]
fn slot_vars_writable_keeps_loaded_empty_array() {
    let lua = common::e2e_helpers::create_runtime_with_finalize().unwrap();
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("save.toml"), "e = []\n").unwrap();
    let config = PersistenceConfig {
        obfuscate: false,
        file_path: "save.toml".to_string(),
        debug_mode: false,
    };
    let module = persistence::register(&lua, &config, dir.path()).unwrap();
    let loaded: mlua::Table = lua
        .globals()
        .get::<mlua::Table>("package")
        .unwrap()
        .get("loaded")
        .unwrap();
    loaded.set("@pasta_persistence", module).unwrap();

    lua.load(
        r#"
        local SLOT_VARS = require("pasta.slot_vars")
        local persistence = require("@pasta_persistence")
        local copy = SLOT_VARS.writable({ e = persistence.load().e }, "var", 0)
        assert(persistence.save({ e = copy.e }))
        "#,
    )
    .exec()
    .unwrap();
    let text = std::fs::read_to_string(dir.path().join("save.toml")).unwrap();
    assert!(
        text.contains("e = []"),
        "空の配列が配列のまま残らない: {text}"
    );
}
