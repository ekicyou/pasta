--- @module pasta.scene
--- シーンレジストリモジュール
---
--- シーン関数の登録と検索を担当する。
--- グローバルシーン名（基本名・`_`・連番。例: メイン_1）とローカルシーン名（シーン関数名）の階層構造を管理する。
--- カウンタ管理機能により、同名シーンに対して一意な番号を自動割当する。

local STORE = require("pasta.store")
local WORD = require("pasta.word")

--- @class Scene モジュールテーブル
local SCENE = {}

--- シーンテーブル実装メタテーブル（create_word メソッドを提供）
--- @class SceneTable
--- @field __global_name__ string グローバルシーン名
--- @field [string] function 任意のシーン関数メソッド（__start__ 等）
local SCENE_TABLE_IMPL = {}

--- ローカル単語ビルダーを作成（scene:create_word("key") 形式）
--- @param self SceneTable シーンテーブル
--- @param key string 単語キー
--- @return WordBuilder ビルダーオブジェクト
function SCENE_TABLE_IMPL.create_word(self, key)
    local global_name = self.__global_name__
    return WORD.create_local(global_name, key)
end

--- シーンテーブルのメタテーブル
local scene_table_mt = {
    __index = SCENE_TABLE_IMPL
}

--- シーン検索結果のメタテーブル（__call で直接呼び出し可能）
--- @class SceneSearchResult
--- @field global_name string グローバルシーン名
--- @field local_name string ローカルシーン名
--- @field func function シーン関数
local scene_result_mt = {
    __call = function(self, ...)
        return self.func(...)
    end
}

--- カウンタを取得してインクリメント
--- @param base_name string ベース名
--- @return number カウンタ値（1から始まる連番）
function SCENE.get_or_increment_counter(base_name)
    local current = STORE.counters[base_name] or 0
    current = current + 1
    STORE.counters[base_name] = current
    return current
end

--- シーン登録
--- @param global_name string グローバルシーン名（基本名＋連番）
--- @param local_name string ローカルシーン名（シーン関数名）
--- @param scene_func function シーン関数
--- @return nil
function SCENE.register(global_name, local_name, scene_func)
    SCENE.create_global_table(global_name)[local_name] = scene_func
end

--- グローバルシーンテーブルを作成
--- @param global_name string グローバルシーン名
--- @return SceneTable グローバルシーンテーブル
function SCENE.create_global_table(global_name)
    if not STORE.scenes[global_name] then
        local scene_table = { __global_name__ = global_name }
        setmetatable(scene_table, scene_table_mt)
        STORE.scenes[global_name] = scene_table
    end
    return STORE.scenes[global_name]
end

--- グローバルシーンテーブルを取得
--- @param global_name string グローバルシーン名
--- @return SceneTable|nil グローバルシーンテーブル、またはnil
function SCENE.get_global_table(global_name)
    return STORE.scenes[global_name]
end

--- シーン関数を取得
--- @param global_name string グローバルシーン名
--- @param local_name string ローカルシーン名
--- @return function|nil シーン関数、またはnil
function SCENE.get(global_name, local_name)
    local global_table = STORE.scenes[global_name]
    if global_table then
        return global_table[local_name]
    end
    return nil
end

--- エントリーポイント（__start__）を取得
--- @param global_name string グローバルシーン名
--- @return function|nil __start__シーン関数、またはnil
function SCENE.get_start(global_name)
    return SCENE.get(global_name, "__start__")
end

--- @class SceneAttrItem
--- @field key string 宣言は名前、条件・フラグは "＄名前" / "＄＊名前"
--- @field op string|nil 条件だけ: ">=" "<=" ">" "<" "=" "!="
--- @field value number|string|nil 宣言と条件だけ
--- @field quoted boolean|nil 「」で囲んだ宣言の値だけ true（SCENE.attrs は写さない）

--- シーンの属性を倉に書く（生成コードが PASTA.set_scene_attrs として呼ぶ）
--- @param scene_table SceneTable PASTA.create_scene の戻り
--- @param local_name string "__start__" またはローカルの関数名（例: "選択肢_1"）
--- @param items SceneAttrItem[] 書いた順の項目
--- @return nil
function SCENE.set_attrs(scene_table, local_name, items)
    local global_name = scene_table.__global_name__
    local by_local = STORE.scene_attrs[global_name]
    if not by_local then
        by_local = {}
        STORE.scene_attrs[global_name] = by_local
    end
    by_local[local_name] = items
end

--- シーンの属性を書いた順の配列で返す（新しい配列と新しい項目の表。倉は書き換わらない）
--- @param global_name string グローバルの登録名（例: "会話_1"）
--- @param local_name string|nil ローカルの登録名（例: "選択肢_1"）。nil と "__start__" はグローバル自身
--- @return SceneAttrItem[]|nil 登録の無いシーンと文字列でない引数は nil、属性が無ければ {}
function SCENE.attrs(global_name, local_name)
    if local_name == nil then
        local_name = "__start__"
    end
    if type(global_name) ~= "string" or type(local_name) ~= "string" then
        return nil
    end
    if type(SCENE.get(global_name, local_name)) ~= "function" then
        return nil
    end
    local by_local = STORE.scene_attrs[global_name]
    local items = by_local and by_local[local_name] or {}
    local result = {}
    for i, item in ipairs(items) do
        result[i] = { key = item.key, op = item.op, value = item.value }
    end
    return result
end

--- 全シーン情報を取得
--- @return table {global_name: {local_name: func}} 形式のシーンレジストリ
function SCENE.get_all_scenes()
    return STORE.scenes
end

--- シーンを登録し、グローバルシーンテーブルを返す
---
--- カウンタ管理を使用してベース名から一意なグローバルシーン名を生成する。
--- 例: create_scene("メイン") → "メイン_1", 2回目 → "メイン_2"
---
--- @param base_name string ベース名（シーン名のベース）
--- @param local_name string|nil ローカルシーン名（シーン関数名）
--- @param scene_func function|nil シーン関数
--- @return SceneTable グローバルシーンテーブル
function SCENE.create_scene(base_name, local_name, scene_func)
    local counter = SCENE.get_or_increment_counter(base_name)
    local global_name = base_name .. "_" .. counter

    if scene_func and local_name then
        SCENE.register(global_name, local_name, scene_func)
    end
    return SCENE.create_global_table(global_name)
end

--- シーンを名前で検索（プレフィックス検索）
---
--- 指定された名前でシーンを検索し、見つかった場合は呼び出し可能な結果オブジェクトを返す。
--- global_scene_name が nil の場合はグローバル検索（__start__ を返す）、
--- 指定された場合はそのシーン内のローカル検索を行う。
---
--- @param name string 検索するシーン名
--- @param global_scene_name string|nil ローカル検索の場合のグローバルシーン名
--- @param act Act|nil 渡せば act.var・act.save で条件を評価する。nil なら条件を見ない
--- @param how nil|"exact"|"event" 呼び方の種類（nil はモードどおり、"event" は受け口の探し方）
--- @param staged boolean|nil 真ならグローバルを再生モードが演劇か設定のシーンだけに絞る（ローカルには効かない）
--- @return SceneSearchResult|nil 検索結果、またはnil
--- @return "unmet"|nil miss 結果が nil で、名前に合うシーンはあるが条件を満たす候補が無いとき "unmet"
function SCENE.search(name, global_scene_name, act, how, staged)
    if type(name) ~= "string" then
        return nil
    end

    -- @pasta_search を遅延ロード（初期化タイミング問題を回避）
    local SEARCH = require("@pasta_search")

    local global_name, local_name = SEARCH:search_scene(
        name, global_scene_name, act and act.var, act and act.save, how, staged)

    if not global_name then
        return nil, local_name
    end

    local func = SCENE.get(global_name, local_name)

    if not func then
        return nil
    end

    return setmetatable({
        global_name = global_name,
        local_name = local_name,
        func = func
    }, scene_result_mt)
end

--- シーン関数をコルーチンで包む（実行しない）。
---
--- 最初の resume で受けた act と残りの引数で fn を呼び、最後に PLAY.finish（区切らない act では act:build()）の結果を返す。
--- fn の戻り値は捨てる。
--- @param fn fun(act: Act, ...): any シーン関数
--- @return thread シーンコルーチン
function SCENE.wrap(fn)
    return coroutine.create(function(act, ...)
        fn(act, ...)
        return require("pasta.play").finish(act)
    end)
end

--- シーン実行コルーチンを作成してコルーチンを返す。
---
--- イベントの受け口の探し方（act:find_handler の how = "event"）でシーンを検索し、
--- 見つかった場合はシーン関数をコルーチンでラップして返す。見つからない・条件漏れのときは nil を返す。
--- 確定した走り方が演劇か設定の間は PLAY.event_scene で探す。
---
--- @param act Act アクションオブジェクト（find_handler による名前解決に使用）
--- @param name string 検索するシーン名
--- @param global_scene_name string|nil 未使用（互換性のため残す）
--- @param attrs table|nil 未使用（互換性のため残す）
--- @return thread|nil シーンコルーチン、またはnil
function SCENE.co_exec(act, name, global_scene_name, attrs)
    local PLAY = require("pasta.play")
    if PLAY.stepping_now() then
        return PLAY.event_scene(act, name, "event")
    end
    local fn = act:find_handler("scene", name, nil, "event")
    if type(fn) ~= "function" then
        return nil
    end
    return SCENE.wrap(fn)
end

--- 完全一致でシーンの関数を引く（実行しない）。
---
--- local_name が nil なら大域だけを探す。渡せば、その大域の中のローカルを書いた名前どおりに探す。
--- 今のシーン・act のメソッド・GLOBAL の関数は見ない。
---
--- @param name string 大域シーンの書いた名前（例: "つっつき反応女の子Head"）
--- @param local_name string|nil ローカルシーンの書いた名前
--- @return function|nil fn シーン関数。見つからなければ nil
--- @return "global"|"local"|nil miss fn が nil のとき、見つからなかった側
function SCENE.get_exact(name, local_name)
    local SEARCH = require("@pasta_search")
    local global_name, found_local, miss
    if local_name == nil then
        global_name, found_local = SEARCH:search_scene_exact(name, nil)
        miss = "global"
    else
        global_name, found_local = SEARCH:search_local_scene_exact(name, local_name)
        if not global_name then
            return nil, found_local
        end
        miss = "local"
    end
    if not global_name then
        return nil, miss
    end
    local fn = SCENE.get(global_name, found_local)
    if type(fn) ~= "function" then
        return nil, miss
    end
    return fn
end

--- 完全一致でシーンを探し、コルーチンを返す（実行しない）。引き方と 2 つ目の値は SCENE.get_exact と同じ。
---
--- @param name string 大域シーンの書いた名前
--- @param local_name string|nil ローカルシーンの書いた名前
--- @return thread|nil co シーンコルーチン。見つからなければ nil
--- @return "global"|"local"|nil miss co が nil のとき、見つからなかった側
function SCENE.co_exec_exact(name, local_name)
    local fn, miss = SCENE.get_exact(name, local_name)
    if not fn then
        return nil, miss
    end
    return SCENE.wrap(fn)
end

--- イベントの完全一致の道（近道など）でシーンを探し、コルーチンを返す（実行しない）。
---
--- トークの間は SCENE.co_exec_exact と同じ。演劇か設定の間は PLAY.event_scene で探す。
---
--- @param act Act 条件の評価に使う act
--- @param name string 大域シーンの書いた名前
--- @return thread|nil co シーンコルーチン。見つからなければ nil
--- @return "global"|nil miss トークの間に co が nil のとき "global"
function SCENE.co_exec_event_exact(act, name)
    local PLAY = require("pasta.play")
    if PLAY.stepping_now() then
        return PLAY.event_scene(act, name, "exact")
    end
    return SCENE.co_exec_exact(name)
end

--- 登録名の組（例: "会話_1", "__start__" / "会話_1", "挨拶_1"）からコルーチンを返す（実行しない）。
---
--- @param global_name string 大域シーンの登録名
--- @param local_name string ローカルシーンの登録名（大域そのものは "__start__"）
--- @return thread|nil シーンコルーチン。関数が引けなければ nil
function SCENE.co_exec_registered(global_name, local_name)
    local fn = SCENE.get(global_name, local_name)
    if type(fn) ~= "function" then
        return nil
    end
    return SCENE.wrap(fn)
end

return SCENE
