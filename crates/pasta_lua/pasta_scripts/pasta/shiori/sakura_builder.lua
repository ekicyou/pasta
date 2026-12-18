--- @module pasta.shiori.sakura_builder
--- さくらスクリプトの組み立ての殻。計算は @pasta_sakura_script の _internal（Rust）にある

local SAKURA_SCRIPT = require("@pasta_sakura_script")
local INTERNAL = SAKURA_SCRIPT._internal
    or error("@pasta_sakura_script に _internal が無い（替え玉には本物の _internal を入れる）")
local ENV = require("pasta.shiori.build_env")
local build, refresh, finish = INTERNAL.build, ENV.refresh, ENV.finish

local BUILDER = {}

--- まとめたトークン列に、字のある台詞か選択肢があるか
--- @type fun(groups: table[]): boolean
BUILDER.speaks = INTERNAL.speaks

--- まとめたトークン列の最後の choice_timeout トークン。選択肢が 1 つも無ければ nil
--- @type fun(groups: table[]): table|nil
BUILDER.last_choice_timeout = INTERNAL.last_choice_timeout

--- @class BuildConfig
--- @field spot_newlines number|nil スポット変更時の改行量（デフォルト1.5）
--- @field choice_newlines number|nil 字の後の選択肢の前の改行量（デフォルト1.5）
--- @field after_choice_newlines number|nil 選択肢の後の改行幅（既定 1.0。N が 100 なら `\n`）
--- @field line_newlines number|nil 同じ話し手の行の頭の改行幅（nil・0 なら入れない）
--- @field columns_out table|nil 渡すと終わりの列の状態（スポット ID → BudouxColumn）を書き出す（テスト用。公開の API ではない）
--- @field cue CueRenderCtx|nil ト書きの組み立ての文脈（無ければ瞬間の命令を出す文脈を作る）
--- @field no_wait boolean|nil 真なら句読点の後の待ちと行末の待ちを出さない

--- グループ化されたトークン配列をさくらスクリプト文字列に変換
--- @param grouped_tokens table[] グループ化されたトークン配列
--- @param config BuildConfig|nil 設定
--- @param actor_spots table<string, integer>|nil アクターごとのスポット位置マップ（直接変更される）
--- @param appearance table|nil 外見状態（直接変更される。nil ならビルドローカルの空状態）
--- @return string さくらスクリプト文字列（\e終端）
function BUILDER.build(grouped_tokens, config, actor_spots, appearance)
    return finish(build(grouped_tokens, config, actor_spots, appearance, refresh(SAKURA_SCRIPT)))
end

return BUILDER
