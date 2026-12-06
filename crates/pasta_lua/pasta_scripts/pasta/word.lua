--- @module pasta.word
--- 単語レジストリモジュール
---
--- 単語定義の登録と取得を担当する。
--- グローバル単語、ローカル単語（シーンスコープ）、アクター単語の3種をサポート。
--- ビルダーパターンAPIで可変長引数・メソッドチェーンを提供する。

local function store()
    return require("pasta.store")
end
local FAILURE = require("pasta.failure")

--- @class Word モジュールテーブル
local WORD = {}

-------------------------------------------
-- WORD_BUILDER_IMPL - ビルダーパターン実装
-------------------------------------------

--- WordBuilderクラス実装メタテーブル
--- @class WordBuilder
--- @field _registry table 登録先レジストリテーブル
--- @field _key string 単語キー
local WORD_BUILDER_IMPL = {}
WORD_BUILDER_IMPL.__index = WORD_BUILDER_IMPL

--- 値を追加
--- @param self WordBuilder ビルダーオブジェクト
--- @param ... string 可変長引数で値を受け取る
--- @return WordBuilder メソッドチェーン用に自身を返す
function WORD_BUILDER_IMPL.entry(self, ...)
    local values = { ... }
    if #values > 0 then
        table.insert(self._registry[self._key], values)
    end
    return self
end

--- WordBuilderを生成
--- @param registry table 登録先レジストリ
--- @param key string 単語キー
--- @return WordBuilder ビルダーオブジェクト
local function create_builder(registry, key)
    if not registry[key] then
        registry[key] = {}
    end
    local builder = {
        _registry = registry,
        _key = key,
    }
    return setmetatable(builder, WORD_BUILDER_IMPL)
end

-------------------------------------------
-- 公開API
-------------------------------------------

--- グローバル単語ビルダーを作成
--- @param key string 単語キー
--- @return WordBuilder ビルダーオブジェクト
function WORD.create_global(key)
    return create_builder(store().global_words, key)
end

--- ローカル単語ビルダーを作成
--- @param scene_name string シーン名
--- @param key string 単語キー
--- @return WordBuilder ビルダーオブジェクト
function WORD.create_local(scene_name, key)
    local words = store().local_words
    if not words[scene_name] then
        words[scene_name] = {}
    end
    return create_builder(words[scene_name], key)
end

--- アクター単語ビルダーを作成
--- @param actor_name string アクター名
--- @param key string 単語キー
--- @return WordBuilder ビルダーオブジェクト
function WORD.create_actor(actor_name, key)
    local words = store().actor_words
    if not words[actor_name] then
        words[actor_name] = {}
    end
    return create_builder(words[actor_name], key)
end

--- 全単語情報を取得
--- @return table {global: {key: [[values]]}, local: {scene: {key: [[values]]}}, actor: {name: {key: [[values]]}}} 形式
function WORD.get_all_words()
    local STORE = store()
    return {
        global = STORE.global_words,
        ["local"] = STORE.local_words,
        actor = STORE.actor_words
    }
end

--- グローバル単語ビルダーを作成（公開API）
--- create_global のエイリアス
--- @param key string 単語キー
--- @return WordBuilder ビルダーオブジェクト
function WORD.create_word(key)
    return WORD.create_global(key)
end

-------------------------------------------
-- resolve_value - 共通値解決関数
-------------------------------------------

--- 値を解決（関数なら実行、配列なら最初の要素、その他はそのまま）
---
--- 旧来の検索パスで共通利用されていた汎用ユーティリティ。
--- pasta_scripts 内に呼び出し元はないが、外部ゴーストスクリプトからの利用面として維持する。
--- @param value any 検索結果
--- @param act Act アクションオブジェクト
--- @return any 解決後の値
function WORD.resolve_value(value, act)
    if value == nil then
        return nil
    elseif type(value) == "function" then
        return value(act)
    elseif type(value) == "table" then
        if #value > 0 then
            return value[1]
        end
        return nil
    else
        return tostring(value)
    end
end

-------------------------------------------
-- dynamic_key - 動的参照のキー解決
-------------------------------------------

--- 動的参照（＠＄名前・＠＄名前（…））の参照変数の値を検索キーに変換する。
--- 空でない文字列はそのまま、数値は変数展開と同じ tostring 表記にする（値を DSL として読み直さない）。
--- それ以外（nil・空文字列・真偽値・テーブル（__tostring 付きを含む）・関数・userdata・thread）は
--- 失敗として報告して nil を返す（act があれば失敗表記を積み、無ければログだけ）。
--- act・actor の両方から使うため、両者を require しないこのモジュールに置く。
--- @param value any 参照変数の値
--- @param var_path string 参照変数の Lua パス（"var.x" / "save.x" / "args[1]"）
--- @param via string 警告の接頭辞（"act:word" / "proxy:word" / "act:expr_fn" / "proxy:expr_fn" / "act:call"）
--- @param act Act|nil 失敗表記を積む act（省略時はログだけ）
--- @return string|nil 検索キー。nil のときは報告済み
function WORD.dynamic_key(value, var_path, via, act)
    local t = type(value)
    local warning
    if t == "number" then
        return tostring(value)
    elseif t == "string" then
        if value ~= "" then
            return value
        end
        warning = string.format("%s - empty variable: '%s'", via, var_path)
    elseif value == nil then
        warning = string.format("%s - undefined variable: '%s'", via, var_path)
    else
        warning = string.format("%s - unsupported value type: '%s' (%s)", via, var_path, t)
    end
    return FAILURE.report(act, {
        label = FAILURE.LABEL.BAD_NAME,
        subject = FAILURE.var(var_path),
        detail = FAILURE.kind_of(value),
        warning = warning,
    })
end

return WORD
