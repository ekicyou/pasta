--- @module pasta.store
--- データストアモジュール
---
--- 全てのランタイムデータを一元管理する。
--- 他のモジュールから require されるが、自身は他モジュールを require しない。
--- これにより循環参照を完全に回避する。
---
--- 注意: 永続化データ(save)は pasta.save モジュールが持つ。
--- act.save（act:init_scene の戻り値 save）から参照すること。

--- @class Store
--- @field actors table<string, Actor> アクターキャッシュ（名前→アクター）
--- @field actor_spots table<string, integer> アクターごとのスポット位置マップ（名前→スポットID）
--- @field scenes table<string, table> シーンレジストリ（グローバル名→{ローカル名→シーン関数}）
--- @field scene_attrs table<string, table<string, table[]>> シーンの属性（グローバルの登録名→{ローカルの登録名→項目[]}）
--- @field counters table<string, number> シーン名カウンタ（ベース名→カウンタ値）
--- @field global_words table<string, table> グローバル単語レジストリ（key → values[][]）
--- @field local_words table<string, table> ローカル単語レジストリ（scene_name → {key → values[][]}）
--- @field actor_words table<string, table> アクター単語レジストリ（actor_name → {key → values[][]}）
--- @field app_ctx table アプリケーション実行中の汎用コンテキストデータ
--- @field appearance table 外見状態（セッション常駐・非永続）
--- @field auto_talk_paused boolean 自動トークを止めている印（セッション常駐・非永続・既定 false）
--- @field co_preempt table<thread, true> 開発者が指名した再生（シーン再生）のコルーチンの印
--- @field cue_state table<string, CueValue> 残る命令の確定した値（セッション常駐・非永続）
--- @field choice_timeout ChoiceTimeoutMemo|nil 選択肢の時間切れの飛び先（pasta.choice_timeout だけが書く・非永続）
--- @field choice_carry table<string, table>|nil 最後に返した選択肢の飛び先 → 枝へ引き継ぐローカル変数と引数（pasta.choice_timeout だけが書く・非永続）
--- @field play table 再生の状態（走り方・今のシーン・N 行目・待っている 1 本・取っておいた演劇・確定した控え checkpoint・ID の通し番号。非永続）
local STORE = {}

--- アクターキャッシュ（名前→アクター）
--- @type table<string, Actor>
STORE.actors = {}

--- アクターごとのスポット位置マップ（名前→スポットID）
--- @type table<string, integer>
STORE.actor_spots = {}

--- シーンレジストリ（グローバル名→{ローカル名→シーン関数}）
--- @type table<string, table>
STORE.scenes = {}

--- シーンの属性（グローバルの登録名→{ローカルの登録名（グローバル自身は "__start__"）→項目[]}）
--- シーン表（STORE.scenes）とは別の表に置き、シーンの一覧に偽のシーンを出さない。
--- @type table<string, table<string, table[]>>
STORE.scene_attrs = {}

--- シーン名カウンタ（ベース名→カウンタ値）
--- @type table<string, number>
STORE.counters = {}

--- グローバル単語レジストリ（key → values[][]）
--- @type table<string, table>
STORE.global_words = {}

--- ローカル単語レジストリ（scene_name → {key → values[][]}）
--- @type table<string, table>
STORE.local_words = {}

--- アクター単語レジストリ（actor_name → {key → values[][]}）
--- @type table<string, table>
STORE.actor_words = {}

--- アプリケーション実行中の汎用コンテキストデータ
--- @type table
STORE.app_ctx = {}

--- 外見状態（アクター既知状態・スポット表示中状態・スポットの直前発話アクター・アクターの前回発話スポット）
--- セッション常駐のみ。pasta.save（永続化）には置かない。
--- @type table
STORE.appearance = { actors = {}, spots = {}, owners = {}, last_spots = {} }

--- 継続用コルーチン（OnTalkチェイントーク用）
--- @type thread|nil
STORE.co_scene = nil

--- 開発者が指名した再生（シーン再生）のコルーチンの印（コルーチン→true）
--- 印の付いたコルーチンが区切れば、止まっている続きをはっきり捨てる。
--- キーを弱い参照にするので、捨てたコルーチンは GC で消える。
--- @type table<thread, true>
STORE.co_preempt = setmetatable({}, { __mode = "k" })

--- 最後に実行したグローバルシーン名（選択肢コールバックルーティング用）
--- @type string|nil
STORE.last_global_scene = nil

--- 自動トーク（ランダムトーク・時報・チェイントークの続き）を止めている印（既定 false）
--- 回数は数えない真偽 1 つ。セッション常駐のみ。pasta.save（永続化）には置かない。
--- @type boolean
STORE.auto_talk_paused = false

--- 残る命令の確定した値（鍵→CueValue）。読み込みのたびに空から始める。
--- @type table<string, CueValue>
STORE.cue_state = {}

--- 再生の状態。保存しない
--- @type table
STORE.play = { mode = "トーク", line = 0, seq = 0 }

--- 全データをリセット
--- @return nil
function STORE.reset()
    -- 続きの参照を外すだけ（捨てたコルーチンは GC が回収する）
    STORE.co_scene = nil

    STORE.actors = {}
    STORE.actor_spots = {}
    STORE.scenes = {}
    STORE.scene_attrs = {}
    STORE.app_ctx = {}
    STORE.counters = {}
    STORE.global_words = {}
    STORE.local_words = {}
    STORE.actor_words = {}
    STORE.appearance = { actors = {}, spots = {}, owners = {}, last_spots = {} }
    STORE.last_global_scene = nil
    STORE.auto_talk_paused = false
    STORE.co_preempt = setmetatable({}, { __mode = "k" })
    STORE.cue_state = {}
    STORE.choice_timeout = nil
    STORE.choice_carry = nil
    STORE.play = { mode = "トーク", line = 0, seq = 0 }
end

-- @pasta_config は Rust 組み込みモジュールのため例外扱い（循環参照回避ポリシーの例外）
-- pcall で保護することで、@pasta_config が無い環境（単体テスト等）でも動作可能にする
local ok, CONFIG = pcall(require, "@pasta_config")
if ok and type(CONFIG.actor) == "table" then
    STORE.actors = CONFIG.actor

    -- actor.spot が数値のときだけ STORE.actor_spots に転送
    for name, actor in pairs(CONFIG.actor) do
        if type(actor) == "table" and type(actor.spot) == "number" then
            STORE.actor_spots[name] = actor.spot
        end
    end
end

return STORE
