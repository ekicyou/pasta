--- @module pasta.act
--- アクションオブジェクトモジュール
---
--- トランスパイラー出力のシーン関数から第1引数として受け取るオブジェクト。
--- トークン蓄積、アクタープロキシ動的生成、シーン制御を担当する。

local ACTOR = require("pasta.actor")
local SCENE = require("pasta.scene")
local GLOBAL = require("pasta.global")
local BUILTIN = require("pasta.builtin")
local STORE = require("pasta.store")
local WORD = require("pasta.word")
local FAILURE = require("pasta.failure")
local PILLAR = require("pasta.pillar")
local PLAY = require("pasta.play")

-- ============================================================================
-- グループ化ローカル関数
-- ============================================================================

--- 話者のトークンか（talk・sakura_script・アクター付きの raw_script＝未登録アクターの目印）。
--- グループ化と actor_proxy の「直前の話者」の遡りが同じ判定を使う
--- @param token table トークン
--- @return boolean
local function is_speaker_token(token)
    local t = token.type
    return t == "talk" or t == "sakura_script" or (t == "raw_script" and token.actor ~= nil)
end

--- トークン配列をアクター切り替え境界でグループ化
--- @param tokens table[] フラットなトークン配列
--- @return table[] グループ化されたトークン配列
local function group_by_actor(tokens)
    if not tokens or #tokens == 0 then
        return {}
    end

    local result = {}
    local current_actor_token = nil -- 現在の type="actor" トークン
    local current_actor = nil       -- 現在のアクター（nilは未設定）

    for _, token in ipairs(tokens) do
        local t = token.type

        if t == "spot" then
            -- spot はグループを閉じない
            table.insert(result, token)
        elseif t == "clear_spot" then
            -- clear_spot は現在のグループを閉じる（後の発言・表示制御は新しいグループに入る）
            table.insert(result, token)
            current_actor_token = nil
            current_actor = nil
        elseif is_speaker_token(token) then
            local talk_actor = token.actor
            if current_actor_token == nil or talk_actor ~= current_actor then
                current_actor_token = {
                    type = "actor",
                    actor = talk_actor,
                    tokens = {}
                }
                table.insert(result, current_actor_token)
                current_actor = talk_actor
            end
            table.insert(current_actor_token.tokens, token)
        elseif t == "raw_script" then
            -- アクターグループ存在時はグループ内に追加、不在時はresultに直接追加
            if current_actor_token then
                table.insert(current_actor_token.tokens, token)
            else
                table.insert(result, token)
            end
        else
            -- 現在のグループが無い場合（出力の先頭や clear_spot の後で、発言より先に積まれた場合）は
            -- アクター nil（アクター未指定）のグループを開いて入れ、切替タグなしで積んだ位置に出す
            -- yield 直後の act:surface(…) など、1 回の出力の先頭に積むと起きる
            if not current_actor_token then
                current_actor_token = { type = "actor", actor = nil, tokens = {} }
                table.insert(result, current_actor_token)
                current_actor = nil
            end
            table.insert(current_actor_token.tokens, token)
        end
    end

    return result
end

--- 継ぎ目の位置に offset を足して dest へ加える（dest が nil なら新しい表を作る）
--- @param dest integer[]|nil
--- @param seams integer[]|nil
--- @param offset integer
--- @return integer[]|nil
local function add_seams(dest, seams, offset)
    if not seams then return dest end
    dest = dest or {}
    for _, p in ipairs(seams) do
        table.insert(dest, p + offset)
    end
    return dest
end

local PARALLEL_CLOSE = "\\![parallel,0]"

--- 開いたままのパラレルの区間を、字の終わり（単語の終わり）で閉じる。
--- 続く字とつなぐと区間の終わりが分からなくなるので、つなぐ前に呼ぶ
--- @param text string
--- @return string
local function close_parallel(text)
    local open
    for pos in text:gmatch("()\\!%[parallel,1%]") do open = pos end
    if open and not text:find(PARALLEL_CLOSE, open, true) then return text .. PARALLEL_CLOSE end
    return text
end

--- グループ化トークン内の連続talkトークンを統合
--- @param grouped table[] グループ化されたトークン配列
--- @return table[] 統合済みトークン配列
local function merge_consecutive_talks(grouped)
    local result = {}

    for _, token in ipairs(grouped) do
        if token.type == "actor" then
            local merged_tokens = {}
            local pending_talk = nil

            for _, inner in ipairs(token.tokens) do
                if inner.type == "talk" then
                    if pending_talk then
                        pending_talk.text = close_parallel(pending_talk.text)
                        -- 連続talk: テキスト結合（継ぎ目は結合前の長さだけずらす）
                        pending_talk.seams = add_seams(pending_talk.seams, inner.seams, #pending_talk.text)
                        pending_talk.text = pending_talk.text .. inner.text
                    else
                        -- 新規talk開始（継ぎ目は写して持ち、元の表を書き換えない）
                        pending_talk = {
                            type = "talk",
                            actor = inner.actor,
                            text = inner.text,
                            seams = add_seams(nil, inner.seams, 0)
                        }
                    end
                else
                    if pending_talk then
                        table.insert(merged_tokens, pending_talk)
                        pending_talk = nil
                    end
                    table.insert(merged_tokens, inner)
                end
            end

            if pending_talk then
                table.insert(merged_tokens, pending_talk)
            end

            table.insert(result, {
                type = "actor",
                actor = token.actor,
                tokens = merged_tokens
            })
        else
            table.insert(result, token)
        end
    end

    return result
end

-- ============================================================================
-- Actクラス定義
-- ============================================================================

--- @class Act アクションオブジェクト
--- @field actors table<string, Actor> 登録アクター（名前→アクター）
--- @field save table 永続変数テーブル
--- @field app_ctx table アプリケーション実行中の汎用コンテキストデータ
--- @field var table アクションローカル変数
--- @field token table[] 構築中のスクリプトトークン
--- @field current_scene SceneTable|nil 現在のシーンテーブル
--- @field scene_name string|nil 実行中のグローバルシーンの書いた名前（エラーの表記用）
--- @field local_scene_name string|nil 実行中のローカルシーンの書いた名前（エラーの表記用）
--- @field line_map string|nil 実行中のシーンの行の対応（読み解かずに控えるだけ）
--- @field _args any[]|nil 実行中のシーンの引数（選択肢のトークンに控え、選ばれた枝へ渡す）
local ACT = {}

local ACT_IMPL = {}

--- __indexメタメソッド: メソッド検索とアクタープロキシ動的生成
--- @param self Act アクションオブジェクト
--- @param key string キー名
--- @return any メソッドまたはプロキシ
function ACT_IMPL.__index(self, key)
    local method = ACT_IMPL[key]
    if method then return method end

    local actor = self.actors[key]
    if actor then
        return ACTOR.create_proxy(actor, self)
    end

    return nil
end

--- 新規Actを作成
--- @param actors table<string, Actor> 登録アクター
--- @return Act アクションオブジェクト
function ACT.new(actors)
    local obj = {
        actors = actors or {},
        save = require("pasta.save"),
        app_ctx = STORE.app_ctx,
        var = {},
        token = {},
        current_scene = nil,
    }
    return setmetatable(obj, ACT_IMPL)
end

--- シーン初期化（トランスパイラー出力から呼び出し）
--- @param self Act アクションオブジェクト
--- @param scene SceneTable SCENEテーブル
--- @param scene_name string|nil グローバルシーンの書いた名前（無ければ nil）
--- @param local_scene_name string|nil ローカルシーンの書いた名前（無ければ nil）
--- @param local_key string|nil ローカルの登録名（グローバル自身は "__start__"。生成コードだけが渡す）
--- @param args table|nil シーン関数の引数
--- @param line_map string|nil 行の対応（読み解かずに控えるだけ）
--- @return table save 永続変数テーブル
--- @return table var アクションローカル変数テーブル
function ACT_IMPL.init_scene(self, scene, scene_name, local_scene_name, local_key, args, line_map)
    if scene.__global_name__ then
        STORE.last_global_scene = scene.__global_name__
    end
    self.current_scene = scene
    -- 書いた名前と行の対応はエラーの表記にだけ使う（出力・検索には使わない）
    self.scene_name = scene_name
    self.local_scene_name = local_scene_name
    self.line_map = line_map
    self._args = args
    -- 実行中のスレッドにこの act を対応させる（act を受け取らない ACT.num・ACT.str が引く）
    FAILURE.bind(self)
    if local_key ~= nil and (self._call_depth or 0) == 0 then
        PILLAR.arrive(self, scene, scene_name, local_scene_name, local_key, args)
    end
    return self.save, self.var
end

--- 立っている行の頭の印を取り出して消す（次に積む台詞の頭の継ぎ目にする）
--- @param self Act
--- @return integer[]|nil 継ぎ目の位置（印があれば { 1 }）
local function take_seam(self)
    if not self._seam_next then return nil end
    self._seam_next = nil
    return { 1 }
end

--- 行の頭の印（トランスパイラがアクション行と継続行の頭に出す）
--- 改行の設定によらず、次に積む台詞に継ぎ目を付ける。区切る act では、先に前のアクション行の 1 本を返して止まる
--- @param self Act アクションオブジェクト
--- @param continued boolean|nil 継続行なら true
--- @return Act self メソッドチェーン用
function ACT_IMPL.line(self, continued)
    PLAY.line(self, continued)
    self._seam_next = true
    if self._line_buf ~= self.token then self._line_heads = {} end
    self._line_buf = self.token
    self._line_at = #self.token + 1
    self._line_heads[#self._line_heads + 1] = self._line_at
    return self
end

--- 台詞と選択肢の表示の字に出す値を字にする。
--- nil は字にしない（変数参照由来なら値の無い変数の失敗表記を積む）。
--- 表は字にせず、文字列にできない値の失敗表記を積む。ほかは tostring する。
--- @param self Act アクションオブジェクト
--- @param text any 出す値
--- @param var_name string|nil 変数参照由来のとき変数パス（nil 時の報告用）
--- @return string|nil 字。出さないときは nil
local function shown_text(self, text, var_name)
    if text == nil then
        -- var_name の無い nil は内側の参照が報告済みなので黙る
        if var_name then
            FAILURE.report(self, {
                label = FAILURE.LABEL.UNDEFINED_VAR,
                subject = FAILURE.var(var_name),
                warning = string.format("act:talk - undefined variable: '%s'", var_name),
            })
        end
        return nil
    end
    if type(text) == "table" then
        FAILURE.report(self, {
            label = FAILURE.LABEL.NOT_STRING,
            subject = var_name and FAILURE.var(var_name) or nil,
            warning = string.format("act:talk - value is a table: '%s'", var_name or ""),
        })
        return nil
    end
    return tostring(text)
end

--- talkトークン蓄積
--- @param self Act アクションオブジェクト
--- @param actor Actor アクターオブジェクト
--- nil は空文字扱い（talk を積まない。変数参照由来なら値の無い変数の失敗表記を積む）。
--- 表は字を出さず、文字列にできない値の失敗表記を積む。ほかは tostring する。
--- @param text any 発話テキスト
--- @param var_name string|nil 変数参照由来のとき変数パス（nil 時の報告用）
--- @return Act self メソッドチェーン用
function ACT_IMPL.talk(self, actor, text, var_name)
    local shown = shown_text(self, text, var_name)
    if shown ~= nil then
        table.insert(self.token, { type = "talk", actor = actor, text = shown, seams = take_seam(self) })
    end
    return self
end

--- sakura_scriptトークン蓄積
--- @param self Act アクションオブジェクト
--- @param actor Actor アクターオブジェクト
--- @param text string さくらスクリプトタグ文字列
--- @return Act self メソッドチェーン用
function ACT_IMPL.sakura_script(self, actor, text)
    table.insert(self.token, { type = "sakura_script", actor = actor, text = text, seams = take_seam(self) })
    return self
end

--- raw_scriptトークン蓄積
--- @param self Act アクションオブジェクト
--- @param text string 生スクリプト文字列
--- @return Act self メソッドチェーン用
function ACT_IMPL.raw_script(self, text)
    table.insert(self.token, { type = "raw_script", text = text })
    return self
end

--- surfaceトークン蓄積
--- @param self Act アクションオブジェクト
--- @param id number|string サーフェスID
--- @return Act self メソッドチェーン用
function ACT_IMPL.surface(self, id)
    table.insert(self.token, { type = "surface", id = id })
    return self
end

--- waitトークン蓄積
--- @param self Act アクションオブジェクト
--- @param ms number 待機時間（ミリ秒）
--- @return Act self メソッドチェーン用
function ACT_IMPL.wait(self, ms)
    ms = math.max(0, math.floor(ms or 0))
    table.insert(self.token, { type = "wait", ms = ms })
    return self
end

--- newlineトークン蓄積
--- @param self Act アクションオブジェクト
--- @param n number|nil 改行回数（デフォルト1）
--- @return Act self メソッドチェーン用
function ACT_IMPL.newline(self, n)
    table.insert(self.token, { type = "newline", n = n or 1 })
    return self
end

--- clearトークン蓄積
--- @param self Act アクションオブジェクト
--- @return Act self メソッドチェーン用
function ACT_IMPL.clear(self)
    table.insert(self.token, { type = "clear" })
    return self
end

--- 選択肢トークン蓄積（構造化データのみ、さくらスクリプト非依存）
--- @param self Act アクションオブジェクト
--- @param target string 選択肢のジャンプ先
--- @param display string|function|nil 表示テキスト（nilの場合targetを使用）。
--- 関数は生成だけが渡す。条件を満たした後に呼び、返った部品 `{ 値, 変数パス }` の並びを talk と同じ規則で字にしてつなぐ
--- @param conds table|nil 生成だけが渡す条件の項目の並び。外れたら積まずに self._choice_unmet へ飛び先を控える
--- @return Act self メソッドチェーン用
function ACT_IMPL.choice(self, target, display, conds)
    if conds and not require("@pasta_search"):choice_conds_met(conds, target, self.var, self.save) then
        self._choice_unmet = self._choice_unmet or {}
        table.insert(self._choice_unmet, target)
        return self
    end
    if type(display) == "function" then
        local parts = display()
        for i, part in ipairs(parts) do
            parts[i] = shown_text(self, part[1], part[2]) or ""
        end
        display = table.concat(parts)
    end
    -- scope: 選択肢を出した時点の実行中のグローバルシーン名（シーンの外なら nil）
    local scope = self.current_scene and self.current_scene.__global_name__
    table.insert(self.token, {
        type = "choice", target = target, display = display or target, scope = scope, args = self._args,
    })
    return self
end

--- 選択肢タイムアウトトークン蓄積（構造化データのみ、さくらスクリプト非依存）
--- @param self Act アクションオブジェクト
--- @param ms number|nil タイムアウトのミリ秒（nilの場合は 0）
--- @param target string|nil 時間切れの飛び先のシーン名
--- @return Act self メソッドチェーン用
function ACT_IMPL.choice_timeout(self, ms, target)
    if target ~= nil and type(target) ~= "string" then
        error("act:choice_timeout: target must be a string", 2)
    end
    local scope = self.current_scene and self.current_scene.__global_name__
    table.insert(self.token, { type = "choice_timeout", ms = ms, target = target, scope = scope, args = self._args })
    return self
end

--- 辞書前方一致検索（find_act_handler の L2/L5 共通処理・モード別ディスパッチ）
---
--- word モードは SEARCH:search_word、scene/expr モードは SCENE.search を使用する。
--- SCENE.search はモジュールテーブル経由で呼び出す（テストでの差し替えを許容）。
---
--- @param SEARCH table @pasta_search モジュール
--- @param mode string "word" | "scene" | "expr"
--- @param key string 検索キー
--- @param scene_name string|nil ローカル検索時のシーン名（nil でグローバル検索）
--- @param act Act scene/expr モードで条件の評価に使う act
--- @param how nil|"exact"|"event" scene/expr モードで SCENE.search へ渡す呼び方の種類
--- @return any|nil 見つかったハンドラー、またはnil
--- @return "unmet"|nil miss scene/expr モードで条件漏れのとき "unmet"
local function search_dictionary(SEARCH, mode, key, scene_name, act, how)
    if mode == "word" then
        return SEARCH:search_word(key, scene_name)
    end
    local result, miss = SCENE.search(key, scene_name, act, how)
    if result then return result.func end
    return nil, miss
end

--- ハンドラーフォールバック検索コア（5段階）
---
--- 検索レベル:
--- L1: current_scene[key] 完全一致（全モード共通）
--- L2: ローカル辞書（word: 前方一致の search_word(key, scene_name)、scene/expr: how とモードどおりの SCENE.search(key, scene_name)）
--- L3: self[key] function型のみ（ACT_IMPL・SHIORI_ACT_IMPL の継承チェーン。全モード共通）
--- L4: GLOBAL[key] 完全一致（全モード共通）
--- L5: グローバル辞書（word: 前方一致の search_word(key, nil)、scene/expr: how とモードどおりの SCENE.search(key, nil)）
--- @pasta_search は呼び出し毎に pcall(require) で取得し、取得できないときは全モードで L2・L5 をスキップする
--- （scene/expr モードの SCENE.search も内部で @pasta_search を使う）
---
--- skip_methods（動的参照用）: 継承したメソッドに届かせない。L1 は rawget で表自身のフィールドだけを引き
--- （SCENE_TABLE_IMPL の create_word 等に一致させない）、L3 は探さない。L2・L4・L5 は同じ。
---
--- @param self Act アクションオブジェクト
--- @param mode string "word" | "scene" | "expr"
--- @param key string 検索キー
--- @param skip_methods boolean|nil true で継承したメソッドに届かせない。nil/false は既存どおり
--- @param how nil|"exact"|"event" L2・L5 のシーンの検索へ渡す呼び方の種類（nil はモードどおり）
--- @return any|nil 見つかったハンドラー（関数または値）、またはnil
--- @return "unmet"|nil miss どの段にも無く、L2・L5 のどちらかが条件漏れだったとき "unmet"
function ACT_IMPL.find_act_handler(self, mode, key, skip_methods, how)
    local ok, SEARCH = pcall(require, "@pasta_search")
    if not ok then SEARCH = nil end

    local scene = self.current_scene
    if scene then
        local value
        if skip_methods then value = rawget(scene, key) else value = scene[key] end
        if value ~= nil then return value end
    end

    -- 条件漏れ（unmet）でも L3〜L5 へ進む
    local scene_name = self.current_scene and self.current_scene.__global_name__
    local result, unmet
    if SEARCH and scene_name then
        result, unmet = search_dictionary(SEARCH, mode, key, scene_name, self, how)
        if result ~= nil then return result end
    end

    if not skip_methods then
        local method = self[key]
        if type(method) == "function" then
            return method
        end
    end

    if GLOBAL[key] ~= nil then
        return GLOBAL[key]
    end

    if SEARCH then
        local miss
        result, miss = search_dictionary(SEARCH, mode, key, nil, self, how)
        if result ~= nil then return result end
        unmet = unmet or miss
    end

    return nil, unmet
end

--- find_act_handler と同じ関数（呼ぶ側は self:find_handler で引くので、インスタンスでの上書きが効く）
ACT_IMPL.find_handler = ACT_IMPL.find_act_handler

--- 単語取得（find_handler + word ポストプロセス）
--- 検索順序は find_act_handler の5段階フォールバック（L1〜L5、word モード）
--- var_path があるとき（動的参照）は name を WORD.dynamic_key でキーにし、継承したメソッドに届かせずに検索する
--- ポストプロセス: handler=nil → 失敗の報告+nil、function → h(self)、その他 → tostring(h)
--- @param self Act アクションオブジェクト
--- @param name any 単語名。var_path があるときは参照変数の値
--- @param var_path string|nil 動的参照の変数パス。nil なら既存の挙動（空キーは警告なしで nil）
--- @return string|nil 見つかった単語、またはnil
function ACT_IMPL.word(self, name, var_path)
    local skip_methods = nil
    if var_path ~= nil then
        name = WORD.dynamic_key(name, var_path, "act:word", self)
        if name == nil then return nil end
        skip_methods = true
    elseif not name or name == "" then
        return nil
    end

    local handler = self:find_handler("word", name, skip_methods)
    if handler == nil then
        return FAILURE.report(self, {
            label = FAILURE.LABEL.WORD_NOT_FOUND,
            subject = "＠" .. tostring(name),
            warning = string.format("act:word - handler not found: key='%s', mode='word', via=act",
                tostring(name)),
        })
    end
    if type(handler) == "function" then
        return ACTOR.drop_self(self, self:restore_scene(handler, self))
    end
    return tostring(handler)
end

--- expr ポストプロセス（expr_fn・expr_fn_var 共通）: function → h(self, ...)、非function → 失敗の報告+nil
--- どちらの場合も「報告済み」の印（FAILURE.set_fn_failed）を書く（act:call_key が重ねて報告しないため）
--- @param self Act アクションオブジェクト
--- @param key string 関数名
--- @param skip_methods boolean|nil find_handler へ渡す
--- @param ... any 可変引数（ハンドラーに伝搬）
--- @return any ハンドラーの戻り値、またはnil
local function call_expr(self, key, skip_methods, ...)
    local handler = self:find_handler("expr", key, skip_methods)
    if type(handler) == "function" then
        return FAILURE.fn_succeeded(self, ACTOR.drop_self(self, self:restore_scene(handler, self, ...)))
    end
    FAILURE.set_fn_failed(self, true)
    return FAILURE.report(self, {
        label = FAILURE.LABEL.FN_NOT_FOUND,
        subject = "＠" .. tostring(key) .. "（）",
        warning = string.format("act:expr_fn - handler not found: key='%s', mode='expr', via=act",
            tostring(key)),
    })
end

--- expr関数呼び出し（find_handler + expr ポストプロセス）
--- find_handler("expr", key) でハンドラーを取得してポストプロセスを実行する。
--- ポストプロセス: function → h(self, ...) 可変引数を伝搬、非function → 失敗の報告+nil
--- @param self Act アクションオブジェクト
--- @param key string 関数名
--- @param ... any 可変引数（ハンドラーに伝搬）
--- @return any ハンドラーの戻り値、またはnil
function ACT_IMPL.expr_fn(self, key, ...)
    return call_expr(self, key, nil, ...)
end

--- 動的関数呼び出し（＠＄名前（…））
--- value を WORD.dynamic_key で関数名にし、継承したメソッドに届かせずに expr_fn と同じ検索・ポストプロセスを行う
--- @param self Act アクションオブジェクト
--- @param value any 参照変数の値
--- @param var_path string 参照変数の Lua パス（警告用）
--- @param ... any 可変引数（ハンドラーに伝搬）
--- @return any ハンドラーの戻り値、またはnil
function ACT_IMPL.expr_fn_var(self, value, var_path, ...)
    local key = WORD.dynamic_key(value, var_path, "act:expr_fn", self)
    if key == nil then
        FAILURE.set_fn_failed(self, true) -- dynamic_key が報告済み（call_key は重ねない）
        return nil
    end
    return call_expr(self, key, true, ...)
end

--- アクター名からプロキシを得る（アクション行の生成コードが呼ぶ）
--- 登録済み（self.actors[name]）なら act.名前 と同じプロキシを返す。名前を文字列で受けるため
--- act のメンバー名と同名のアクターでも __index を通らない。
--- 未登録なら名前だけのその場限りのアクター（{ name = name }・メタテーブルなし）のプロキシを返す。
--- 直前の話者（self.token を末尾から見て最初の話者のトークン＝talk／sakura_script／目印の actor。
--- アクターの無い失敗表記は飛ばす）が同じ未登録名ならそれを再利用し、
--- そうでなければ未登録の印を付けて、警告 1 行と目印（アクター付きの raw_script）を報告する。
--- 登録状態・立ち位置・act のフィールドには書かない
--- @param self Act アクションオブジェクト
--- @param name string アクター名
--- @return ActorProxy プロキシ（常に非 nil）
function ACT_IMPL.actor_proxy(self, name)
    local actor = self.actors[name]
    if actor then
        return ACTOR.create_proxy(actor, self)
    end
    for i = #self.token, 1, -1 do
        local t = self.token[i]
        if is_speaker_token(t) then
            if t.actor and t.actor.name == name then
                return ACTOR.create_proxy(t.actor, self)
            end
            break
        end
    end
    actor = { name = name }
    FAILURE.mark_unregistered_actor(actor)
    FAILURE.report(self, {
        label = FAILURE.LABEL.UNREGISTERED_ACTOR,
        subject = tostring(name),
        warning = string.format("act:actor_proxy - unregistered actor: name='%s'", tostring(name)),
        actor = actor,
    })
    return ACTOR.create_proxy(actor, self)
end

--- グローバル関数呼び出し（＠＊名前（…））
--- GLOBAL[name] が関数なら act を第1引数にして呼ぶ（中のエラーはそのまま伝わる）。
--- 無い・関数でないときは失敗を報告して nil（act:expr_fn と同じ）。どちらも「報告済み」の印を書く
--- @param self Act アクションオブジェクト
--- @param name string 関数名
--- @param ... any 関数に渡す引数
--- @return any ... 関数の戻り値すべて、または nil
function ACT_IMPL.global_fn(self, name, ...)
    local f = GLOBAL[name]
    if type(f) == "function" then
        return FAILURE.fn_succeeded(self, ACTOR.drop_self(self, self:restore_scene(f, self, ...)))
    end
    FAILURE.set_fn_failed(self, true)
    return FAILURE.report(self, {
        label = FAILURE.LABEL.FN_NOT_FOUND,
        subject = "＠＊" .. tostring(name) .. "（）",
        warning = string.format("act:global_fn - function not found: key='%s'", tostring(name)),
    })
end

--- 動的コールの「呼ばない」印（act:call_key が返し、act:call が検索せずに nil を返す）。外へ公開しない
local SKIP_CALL = {}

--- 被演算子・Call のキーの警告に出す値の表記。table 等は tostring しない（__tostring を呼ばないため）
--- @param v any
--- @return string
local function arith_value_text(v)
    local t = type(v)
    if t == "nil" then return "nil" end
    if t == "string" then return string.format("'%s' (string)", v) end
    if t == "boolean" then return string.format("%s (boolean)", tostring(v)) end
    return string.format("(%s)", t)
end

--- 算術の被演算子を数値にする（算術式の生成コードが PASTA.num として呼ぶ）。
--- number はそのまま、string は tonumber、nil は黙って 0、
--- それ以外は警告（act:arith - …）を 1 行と、実行中の act（FAILURE.running_act）へ表記を出して 0
--- （act が見つからなければログだけ）。メタメソッドは呼ばない。act のメソッドではない
--- @param op string 警告に出す演算子（"+" | "-" | "*" | "/" | "%"）
--- @param v any 被演算子
--- @param desc string|nil 警告に出す被演算子の説明（変数パス・関数名）
--- @return number
function ACT.num(op, v, desc)
    local t = type(v)
    if t == "number" then return v end
    local n = t == "string" and tonumber(v) or nil
    if n ~= nil then return n end
    if v ~= nil then
        local operand = desc and string.format("operand='%s', ", desc) or ""
        FAILURE.report(FAILURE.running_act(), {
            label = FAILURE.LABEL.NOT_NUMBER,
            subject = desc and FAILURE.fn(desc),
            detail = FAILURE.value_of(v),
            warning = string.format("act:arith - operand is not a number: op='%s', %svalue=%s",
                op, operand, arith_value_text(v)),
        })
    end
    return 0
end

--- 連結の被演算子を文字列にする（連結式の生成コードが PASTA.str として呼ぶ）。
--- string はそのまま、number は tostring（アクション行の表示と同じ表記）、nil は黙って空文字列、
--- それ以外は警告（act:concat - …）を 1 行と、実行中の act（FAILURE.running_act）へ表記を出して空文字列
--- （act が見つからなければログだけ）。メタメソッドは呼ばない。act のメソッドではない
--- @param v any 被演算子
--- @param desc string|nil 警告に出す被演算子の説明（変数パス・関数名）
--- @return string
function ACT.str(v, desc)
    local t = type(v)
    if t == "string" then return v end
    if t == "number" then return tostring(v) end
    if v ~= nil then
        local operand = desc and string.format("operand='%s', ", desc) or ""
        FAILURE.report(FAILURE.running_act(), {
            label = FAILURE.LABEL.NOT_STRING,
            subject = desc and FAILURE.fn(desc),
            detail = FAILURE.value_of(v),
            warning = string.format("act:concat - operand is not a string or number: op='&', %svalue=%s",
                operand, arith_value_text(v)),
        })
    end
    return ""
end

--- トークンが無いか、すべて文字の空の raw_script か（空なら真）
--- @param tokens table[]
--- @return boolean
local function is_all_empty_raw_script(tokens)
    for _, t in ipairs(tokens) do
        if t.type ~= "raw_script" or t.text ~= "" then return false end
    end
    return true
end

local function has_choice(tokens)
    for _, t in ipairs(tokens) do
        if t.type == "choice" then return true end
    end
    return false
end

--- 選択肢と時間切れのトークンに、今のローカル変数の写しを付ける（選ばれた枝が受け取る）
--- @param self Act
--- @param tokens table[]
local function attach_var(self, tokens)
    local var
    for _, t in ipairs(tokens) do
        if t.type == "choice" or t.type == "choice_timeout" then
            if var == nil then
                var = {}
                for k, v in pairs(self.var) do var[k] = v end
            end
            t.var = var
        end
    end
end

--- トークン取得とリセット（グループ化・統合済み）
--- @param self Act アクションオブジェクト
--- @return table[]|nil グループ化されたトークン配列、またはnil（トークン0件時・すべて空の raw_script の時）
function ACT_IMPL.build(self)
    local unmet = self._choice_unmet
    self._choice_unmet = nil
    if unmet and not has_choice(self.token) then
        FAILURE.raise({ label = FAILURE.LABEL.SCENE_UNMET, subject = "＠？" .. table.concat(unmet, "・") })
    end
    PILLAR.settle(self)
    local tokens = self.token
    self.token = {}
    attach_var(self, tokens)

    -- 出すものが無いときは nil を返す。
    -- 失敗表記を出さない設定で未登録アクターの空の目印だけが残ったときも含む
    if is_all_empty_raw_script(tokens) then
        return nil
    end

    local grouped = group_by_actor(tokens)

    local merged = merge_consecutive_talks(grouped)

    return merged
end

--- build()結果をyield
--- 自動トークを止めている間に呼ばれたら、警告を 1 行出して再開してから区切る。
--- 行ごとに区切る act（演劇と設定）では何もしない。
--- @param self Act アクションオブジェクト
--- @return Act self メソッドチェーン用
function ACT_IMPL.yield(self)
    if PLAY.stepping(self) then return self end
    if STORE.auto_talk_paused then
        -- ログはテストが差し替えるので呼んだ時点で引く
        require("@pasta_log").warn(
            "自動トーク停止の間にチェイントークが呼ばれたので、自動トークを再開しました。"
            .. "止めた区間の区切りには選択肢やイベントを使ってください。")
        GLOBAL.resume_auto_talk(self)
    end
    local resumed = coroutine.yield(PLAY.build_yield(self))
    -- 続きの get_property の期限は、再開した要求から数える（引数なしの再開では控えを変えない）
    if type(resumed) == "table" then
        self._resume_req = resumed.req
    end
    return self
end

--- シーン名前解決（find_handler への thin wrapper）
---
--- キーに対応するハンドラー関数を検索して返す（実行しない）。
--- find_handler("scene", key) に委譲する。
---
--- @param self Act アクションオブジェクト
--- @param key string 検索キー（シーン名/関数名）
--- @param global_scene_name string|nil 互換性のため残す（未使用）
--- @param attrs table|nil 属性テーブル（互換性のため残す・未使用）
--- @return function|nil 見つかったハンドラ関数、またはnil
function ACT_IMPL.find_scene(self, key, global_scene_name, attrs)
    return self:find_handler("scene", key)
end

--- シーン呼び出し（find_handler 委譲 + scene ポストプロセス）
---
--- トランスパイラ出力から呼び出され、キーに対応するハンドラーを検索して実行する。
--- find_handler("scene", key) でハンドラーを取得し、function なら直接呼ぶ。
--- pasta の定めた GLOBAL の関数（組み込みの命令）には、attrs.written があれば先頭のその数だけを渡す
--- （生成コードが後ろへ付け足した呼び出し元のシーンの引数を渡さない）。
---
--- @param self Act アクションオブジェクト
--- @param global_scene_name string|nil グローバルシーン名（互換性のため残す・未使用）
--- @param key string|table 検索キー、または act:call_key が返した「呼ばない」印（検索せず nil）
--- @param attrs table|nil exact が真なら完全一致の Call（＞＞）。written は DSL に書いた引数の数（生成コードが渡す）
--- @param ... any 可変長引数（ハンドラーに渡す）
--- @return any ハンドラーの戻り値、またはnil
function ACT_IMPL.call(self, global_scene_name, key, attrs, ...)
    if key == nil then
        return FAILURE.report(self, {
            label = FAILURE.LABEL.BAD_NAME,
            detail = "値なし",
            warning = "act:call - nil key (undefined variable?), skipping scene search",
        })
    end
    -- 「呼ばない」印: call_key が警告と失敗表記を出し済み
    if key == SKIP_CALL then
        return nil
    end

    local how = attrs and attrs.exact and "exact" or nil
    local handler, miss = self:find_handler("scene", key, nil, how)

    if type(handler) == "function" then
        local written = attrs and attrs.written
        if written and BUILTIN.is(handler) then
            return handler(self, table.unpack({ ... }, 1, written))
        end
        return handler(self, ...)
    end
    local subject = (how and "＞＞" or "＞") .. tostring(key)
    if miss == "unmet" then
        FAILURE.raise({ label = FAILURE.LABEL.SCENE_UNMET, subject = subject })
    end

    -- key は書いた名前（別名の置き換えは検索の中で行い、両名のログはそこで出す）
    return FAILURE.report(self, {
        label = FAILURE.LABEL.SCENE_NOT_FOUND,
        subject = subject,
        warning = string.format("act:call - handler not found: key='%s', mode='scene', via=act",
            tostring(key)),
    })
end

--- 動的コールの式の値を検索キーにする（生成コードが act:call / act:call_restore のキーに渡す）
---
--- 空でない文字列（"nil" を含む）はそのまま、数値は tostring。それ以外（nil・空文字列・真偽値・表など）は
--- 警告（var_path があれば WORD.dynamic_key と同じ文言、なければ被演算子の表記。値 nil で説明もなければ
--- 黙る。手書きの Lua から nil を渡したときだけ起きる）と失敗表記を出し、「呼ばない」印を返す。
--- desc があり、直前の関数の参照が見つからずに報告済み（FAILURE.take_fn_failed）なら黙って「呼ばない」印を返す
--- （生成コードは関数の参照を call_key の引数として直前に評価する）。
--- @param self Act アクションオブジェクト
--- @param value any 動的コールの式の値（生値）
--- @param var_path string|nil 式が変数参照 1 つのときの Lua パス（"var.x" / "save.x" / "args[1]"）
--- @param desc string|nil 式が関数呼び出し 1 つのときの表記（"@名前()" / "@*名前()" / "@$パス()"）
--- @return string|table 検索キー、または「呼ばない」印
function ACT_IMPL.call_key(self, value, var_path, desc)
    local t = type(value)
    if t == "number" then return tostring(value) end
    if t == "string" and value ~= "" then return value end
    -- 式が関数 1 つでその関数が見つからないとき、関数の参照が報告済みなので重ねない
    if desc ~= nil and var_path == nil and FAILURE.take_fn_failed(self) then return SKIP_CALL end
    if var_path then
        WORD.dynamic_key(value, var_path, "act:call", self) -- 報告だけ（キーにできないことは判定済み）
        return SKIP_CALL
    end
    local record = {
        label = FAILURE.LABEL.BAD_NAME,
        subject = desc and FAILURE.fn(desc),
        detail = FAILURE.kind_of(value),
    }
    if value ~= nil or desc ~= nil then
        local operand = desc and string.format("operand='%s', ", desc) or ""
        record.warning = string.format("act:call - key is not a string or number: %svalue=%s",
            operand, arith_value_text(value))
    end
    FAILURE.report(self, record)
    return SKIP_CALL
end

--- fn(...) を呼び、戻った後に実行中のシーン・書いた名前 2 つ・行の対応を呼び出し前の値へ戻し、fn の戻り値をすべて返す
--- fn がエラーで抜けたときは戻さない（止まった場所の欄を STOP が読む）。STORE.last_global_scene は触らない
--- @param self Act アクションオブジェクト
--- @param fn function 呼ぶ関数
--- @param ... any fn へ渡す引数
--- @return any ... fn の戻り値
function ACT_IMPL.restore_scene(self, fn, ...)
    local scene, scene_name, local_scene_name, line_map, args =
        self.current_scene, self.scene_name, self.local_scene_name, self.line_map, self._args
    self._call_depth = (self._call_depth or 0) + 1
    return (function(...)
        self._call_depth = self._call_depth - 1
        self.current_scene = scene
        self.scene_name, self.local_scene_name, self.line_map = scene_name, local_scene_name, line_map
        self._args = args
        return ...
    end)(fn(...))
end

--- act:call と同じ引数で呼び、戻った後に実行中のシーンを呼び出し前のものへ戻す
---
--- DSL の途中の Call 行が使う（末尾の Call は act:call のまま）。Lua からも呼べる。
--- 呼ばれた側がシーン・Lua の関数・見つからないのいずれでも戻す。STORE.last_global_scene は触らない。
--- 書いた名前 2 つと行の対応も呼び出し前のものへ戻す。
--- @param self Act アクションオブジェクト
--- @param global_scene_name string|nil 未使用（act:call と同じ）
--- @param key string|table 検索キー、または act:call_key が返した「呼ばない」印
--- @param attrs table|nil act:call へそのまま渡す
--- @param ... any 呼ばれた側へ渡す引数
--- @return any ... 呼ばれた側の戻り値
function ACT_IMPL.call_restore(self, global_scene_name, key, attrs, ...)
    return self:restore_scene(self.call, self, global_scene_name, key, attrs, ...)
end

--- 失敗表記を出す: 警告があればログへ出し、【text】（中身はエスケープ済み）を raw_script トークンとして積む
--- （pasta.failure の報告の出口を通る）
--- @param self Act アクションオブジェクト
--- @param text string 失敗表記の中身（【】はこの関数が付ける。タグとして働く文字は文字のまま出る）
--- @param warning string|nil ログに出す警告文。nil なら出さない
--- @return nil
function ACT_IMPL.failure(self, text, warning)
    return FAILURE.report(self, { label = text, warning = warning })
end

--- スポット設定トークン生成
--- @param self Act アクションオブジェクト
--- @param name string アクター名
--- @param number integer 位置
--- @return nil
function ACT_IMPL.set_spot(self, name, number)
    local actor = self.actors[name]
    if actor then
        table.insert(self.token, { type = "spot", actor = actor, spot = number })
    end
end

--- 全スポットクリアトークン生成
--- @param self Act アクションオブジェクト
--- @return nil
function ACT_IMPL.clear_spot(self)
    table.insert(self.token, { type = "clear_spot" })
end

ACT_IMPL.cue = require("pasta.cue").push

--- 継承用に実装メタテーブルを公開
ACT.IMPL = ACT_IMPL

return ACT
