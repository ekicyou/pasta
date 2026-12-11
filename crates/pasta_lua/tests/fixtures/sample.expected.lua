local PASTA = require "pasta"
local GLOBAL = require "pasta.global"

do
    local ACTOR = PASTA.create_actor("さくら")
    ACTOR:create_word("通常"):entry([=[\s[0]]=], [=[\s[100]]=])
    ACTOR:create_word("照れ"):entry([=[\s[1]]=])
    ACTOR:create_word("驚き"):entry([=[\s[2]]=])
    ACTOR:create_word("ぐんにょり"):entry([=[\s[3]]=])
    ACTOR:create_word("怒り"):entry([=[\s[4]]=])
end

do
    local ACTOR = PASTA.create_actor("うにゅう")
    ACTOR:create_word("通常"):entry([=[\s[10]]=])
    ACTOR:create_word("刮目"):entry([=[\s[11]]=])
end

PASTA.create_word("挨拶"):entry("こんにちは", "やあ", "ハロー")
do
    local SCENE = PASTA.create_scene("メイン"); PASTA.set_scene_attrs(SCENE, "__start__", { { key = "天気", value = "晴れ" } })

    SCENE:create_word("場所"):entry("東京", "大阪", "京都")
    SCENE:create_word("天気"):entry("晴れ", "曇り", "雨")

    function SCENE.__start__(act, ...)
        local args = { ... }
        local save, var = act:init_scene(SCENE, "メイン", nil, "__start__", args, "sample.pasta|26:25,33:25,34:26,35:27,36:28,37:29,38:30,39:31")
        act:clear_spot()
        act:set_spot("さくら", 0)
        act:set_spot("うにゅう", 1)

        act:call_restore(SCENE.__global_name__, "グローバル単語呼び出し", {written = 0}, table.unpack(args))
        act:call_restore(SCENE.__global_name__, "ローカル単語呼び出し", {written = 0}, table.unpack(args))
        act:call_restore(SCENE.__global_name__, "会話分岐", {written = 0}, table.unpack(args))
        act:call_restore(SCENE.__global_name__, "変数代入", {written = 0}, table.unpack(args))
        act:call_restore(SCENE.__global_name__, "引数付き呼び出し", {written = 2}, var.カウンタ, save.グローバル, table.unpack(args))
        act:call_restore(SCENE.__global_name__, "グローバル関数呼び出し", {written = 0}, table.unpack(args))
        return act:call(SCENE.__global_name__, "共有プロパティ操作", {written = 0}, table.unpack(args))
    end

    function SCENE.グローバル単語呼び出し_1(act, ...)
        local args = { ... }
        local save, var = act:init_scene(SCENE, "メイン", "グローバル単語呼び出し", "グローバル単語呼び出し_1", args, "sample.pasta|42:32,46:33,47:33,48:33,49:33,50:34,51:34,52:34")

        act:line()
        act:actor_proxy("さくら"):talk(act:actor_proxy("さくら"):word("笑顔"))
        act:actor_proxy("さくら"):talk(act:actor_proxy("さくら"):word("挨拶"))
        act:actor_proxy("さくら"):talk("！")
        act:line()
        act:actor_proxy("うにゅう"):talk(act:actor_proxy("うにゅう"):word("通常"))
        act:actor_proxy("うにゅう"):talk("やふぅ。")
    end

    function SCENE.ローカル単語呼び出し_1(act, ...)
        local args = { ... }
        local save, var = act:init_scene(SCENE, "メイン", "ローカル単語呼び出し", "ローカル単語呼び出し_1", args, "sample.pasta|55:36,59:37,60:37,61:37,62:37,63:38,64:38,65:38")

        act:line()
        act:actor_proxy("さくら"):talk(act:actor_proxy("さくら"):word("通常"))
        act:actor_proxy("さくら"):talk(act:actor_proxy("さくら"):word("場所"))
        act:actor_proxy("さくら"):talk("の天気は？")
        act:line()
        act:actor_proxy("うにゅう"):talk(act:actor_proxy("うにゅう"):word("天気"))
        act:actor_proxy("うにゅう"):talk("らしいで。")
    end

    function SCENE.会話分岐_1(act, ...)
        local args = { ... }
        local save, var = act:init_scene(SCENE, "メイン", "会話分岐", "会話分岐_1", args, "sample.pasta|68:40,72:41,73:41,74:42,75:42")

        act:line()
        act:actor_proxy("さくら"):talk("ローカル分岐１だよ。")
        act:line()
        act:actor_proxy("うにゅう"):talk("ちっぽけやね。")
    end

    function SCENE.会話分岐_2(act, ...)
        local args = { ... }
        local save, var = act:init_scene(SCENE, "メイン", "会話分岐", "会話分岐_2", args, "sample.pasta|78:44,82:45,83:45,84:46,85:46,86:47,87:47,88:47")

        act:line()
        act:actor_proxy("さくら"):talk("ローカル分岐２だよ。")
        act:line()
        act:actor_proxy("うにゅう"):talk("もっと飛べる、ワイは飛べるんや！")
        act:line()
        act:actor_proxy("さくら"):talk(act:actor_proxy("さくら"):word("ぐんにょり"))
        act:actor_proxy("さくら"):talk("なんでだよ。")
    end

    function SCENE.変数代入_1(act, ...)
        local args = { ... }
        local save, var = act:init_scene(SCENE, "メイン", "変数代入", "変数代入_1", args, "sample.pasta|91:49,95:50,96:50,97:50,98:51,99:51,100:52,101:53,102:54")

        act:line()
        act:actor_proxy("さくら"):talk(act:actor_proxy("さくら"):word("通常"))
        act:actor_proxy("さくら"):talk("変数を代入。")
        act:line()
        act:actor_proxy("うにゅう"):talk("中身は内緒や。")
        var.カウンタ = 10
        save.グローバル = act:expr_fn("関数", (2 + 1))
        var.場所 = act:word("場所")
    end

    function SCENE.引数付き呼び出し_1(act, ...)
        local args = { ... }
        local save, var = act:init_scene(SCENE, "メイン", "引数付き呼び出し", "引数付き呼び出し_1", args, "sample.pasta|105:56,109:57,110:57,111:57,112:57,113:58,114:58,115:58,116:58")

        act:line()
        act:actor_proxy("さくら"):talk("第１引数は")
        act:actor_proxy("さくら"):talk(args[1], "args[1]")
        act:actor_proxy("さくら"):talk("だよ。")
        act:line()
        act:actor_proxy("うにゅう"):talk("第２引数は")
        act:actor_proxy("うにゅう"):talk(args[2], "args[2]")
        act:actor_proxy("うにゅう"):talk("やね。")
    end

    function SCENE.グローバル関数呼び出し_1(act, ...)
        local args = { ... }
        local save, var = act:init_scene(SCENE, "メイン", "グローバル関数呼び出し", "グローバル関数呼び出し_1", args, "sample.pasta|119:60,123:61,124:61,125:61,126:62,127:63,128:64,129:65,130:65,131:65")

        act:line()
        act:actor_proxy("さくら"):talk((act:global_fn("グローバル関数", "グローバル")))
        act:actor_proxy("さくら"):talk("　を呼んだよ。")
        var.結果 = act:global_fn("グローバル関数", "代入テスト")
        act:global_fn("グローバル関数", "式文テスト")
        act:expr_fn("関数", 42)
        act:line()
        act:actor_proxy("うにゅう"):talk("ローカルもいけるで")
        act:actor_proxy("うにゅう"):talk((act:actor_proxy("うにゅう"):expr_fn("関数", 1)))
    end

    function SCENE.共有プロパティ操作_1(act, ...)
        local args = { ... }
        local save, var = act:init_scene(SCENE, "メイン", "共有プロパティ操作", "共有プロパティ操作_1", args, "sample.pasta|134:67,138:68,139:69,140:70,141:71,142:71,143:71,144:71,145:71,146:72,147:72,148:72,149:72")

        act:set_property("system.name", "テストゴースト")
        var.ゴースト名 = act:get_property("currentghost.name")
        save.幅 = act:get_property("currentghost.balloon.scope(0).validwidth.initial")
        act:line()
        act:actor_proxy("さくら"):talk(act:actor_proxy("さくら"):word("通常"))
        act:actor_proxy("さくら"):talk("名前は")
        act:actor_proxy("さくら"):talk(tostring(act:get_property("currentghost.name")))
        act:actor_proxy("さくら"):talk("です。")
        act:line()
        act:actor_proxy("うにゅう"):talk("幅は")
        act:actor_proxy("うにゅう"):talk(var.ゴースト名, "var.ゴースト名")
        act:actor_proxy("うにゅう"):talk("だって。")
    end
end

do
    local SCENE = PASTA.create_scene("会話分岐"); PASTA.set_scene_attrs(SCENE, "__start__", { { key = "天気", value = "晴れ" } })

    function SCENE.__start__(act, ...)
        local args = { ... }
        local save, var = act:init_scene(SCENE, "会話分岐", nil, "__start__", args, "sample.pasta|156:75,160:75,161:75,162:76,163:76")

        act:line()
        act:actor_proxy("さくら"):talk("グローバルの分岐に飛んできた。")
        act:line()
        act:actor_proxy("うにゅう"):talk("世界取れるで。")
    end
end
