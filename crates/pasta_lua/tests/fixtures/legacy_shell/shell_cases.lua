--- @module legacy_shell.shell_cases
--- 凍らせた旧版の組み立てを今の殻の上で読んだときの出力（殻の約束のテストの期待）
---
--- input() は BUILDER.build の 4 つの引数を毎回作り直して返す。

local CUE = require("pasta.cue")
local CUE_RENDER = require("pasta.shiori.cue_render")
local APPEARANCE = require("pasta.shiori.appearance")

local function group(actor, inner) return { type = "actor", actor = actor, tokens = inner } end
local function talk(actor, text, seams) return { type = "talk", actor = actor, text = text, seams = seams } end
local function sakura(actor, text) return { type = "sakura_script", actor = actor, text = text } end
local function cue(name, target, args)
    return { type = "cue", def = CUE.def(name), target = target, args = args }
end

return {
    {
        -- 計測（sakura_build_speed_test.rs）と同じ入力
        name = "speed_probe",
        input = function()
            local A = {
                name = "さくら", surface = 0,
                dressup = { ["帽子"] = { ["リボン"] = 1 }, ["服"] = { ["シャツ"] = 1 } },
                font = "\\f[color,255,0,128]",
            }
            local B = { name = "うにゅう", surface = 10 }
            return {
                { type = "spot", actor = A, spot = 0 },
                { type = "spot", actor = B, spot = 1 },
                group(A, {
                    { type = "surface", id = 5 },
                    talk(A, "こんにちは。きょうはとてもいいてんきですね。"),
                    sakura(A, "\\![bind,帽子,麦わら,1]"),
                    talk(A, "帽子をかえてみました。"),
                }),
                group(B, {
                    { type = "surface", id = 11 },
                    talk(B, "似合っとるな。\\cところで、きょうは何するんや？"),
                    cue("重ね順", "うにゅう", { "2" }),
                }),
                group(A, {
                    sakura(A, "\\![bind,服,シャツ,0]\\![bind,服,上着,1]"),
                    talk(A, "おでかけしようかと思って。"),
                    cue("演出", nil, { "a,b", "c]d" }),
                    { type = "surface", id = 6 },
                }),
                group(B, {
                    talk(B, "ほな、気ぃつけてな。"),
                    cue("重ね順", "さくら", { "3" }),
                }),
                group(A, {
                    talk(A, "いってきます！"),
                }),
            }, {}, { ["さくら"] = 0, ["うにゅう"] = 1 }, APPEARANCE.new()
        end,
        expected = "\\p[0]\\![bind-noevent,帽子,リボン,1]\\![bind-noevent,服,シャツ,1]\\f[color,255,0,128]\\s[5]こんにちは。\\_w[950]きょうはとてもいいてんきですね。\\_w[950]\\![bind,帽子,麦わら,1]帽子をかえてみました。\\_w[950]\\p[1]\\s[11]似合っとるな。\\_w[950]\\cところで、\\_w[450]きょうは何するんや？\\_w[450]\\![reset,zorder]\\![set,zorder,1,0]\\p[0]\\f[default]\\f[color,255,0,128]\\![bind,服,シャツ,0]\\![bind,服,上着,1]\\n[150]おでかけしようかと思って。\\_w[950]\\![演出,\"a,b\",c\\]d]\\s[6]\\p[1]\\n[150]ほな、\\_w[450]気ぃつけてな。\\_w[950]\\![reset,zorder]\\![set,zorder,0,1]\\p[0]\\f[default]\\f[color,255,0,128]\\n[150]いってきます！\\_w[450]\\e",
    },
    {
        name = "budoux_lines_choices",
        input = function()
            local A = { name = "うにゅう", surface = 10, budoux = { 12 } }
            return {
                group(A, {
                    talk(A, "きょうはいい天気ですね。散歩に行きましょうか。", { 37 }),
                    { type = "choice", display = "はい", target = "散歩", scope = "グローバル" },
                    { type = "choice", display = "い,い]え", target = "OnNo" },
                    { type = "choice_timeout", ms = 3000.7 },
                    talk(A, "\\c\\_?a\\n\\_?の\\\\あと"),
                }),
                { type = "clear_spot" },
                { type = "raw_script", text = "a\255\254\\![raise,\255]" },
            }, { line_newlines = 1.25, choice_newlines = 1.0, columns_out = {} }, { ["うにゅう"] = 1 }, nil
        end,
        expected = "\\p[1]\\s[10]きょうはいい\\n天気ですね。\\_w[950]\\n[125]散歩に\\n行きましょうか。\\_w[950]\\n[100]\\![*]\\q[はい,散歩,グローバル]\\n\\![*]\\q[い\\,い\\]え,OnNo]\\![set,choicetimeout,3000]\\c\\_?a\\n\\_?の\\\\あとa\255\254\\![raise,\255]\\e",
    },
    {
        name = "cue_context",
        input = function()
            local A = { name = "まゆら", script_wait_normal = 80, script_wait_period = 900 }
            local ctx = CUE_RENDER.new({ instant = false })
            ctx.pending["曲@"] = { head = { "曲" }, args = { "old.mp3" } }
            return {
                group(A, {
                    talk(A, "はじめます。"),
                    cue("曲", nil, { "bgm.mp3" }),
                    talk(A, "つづき、です。"),
                    cue("待つ", nil, { "300" }),
                    cue("位置", "だれか", { "1", "2" }),
                }),
            }, { cue = ctx, no_wait = false }, {}, nil
        end,
        expected = "\\p[0]は\\_w[30]じ\\_w[30]め\\_w[30]ま\\_w[30]す\\_w[30]。\\![sound,stop,old.mp3]\\![sound,loop,bgm.mp3]\\_w[850]つ\\_w[30]づ\\_w[30]き\\_w[30]、\\_w[450]で\\_w[30]す\\_w[30]。\\_w[850]【対象のアクターが割り当てに無い：だれか】\\e",
    },
}
