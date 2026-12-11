# Summary

[はじめに](introduction.md)
[ダウンロード](download.md)
[サンプルゴースト hello-pasta](hello-pasta.md)

# 入門 / チュートリアル

- [入門ガイド](getting-started/index.md)
  - [まず会ってみる](getting-started/hello.md)
  - [自分のゴーストを始める](getting-started/setup.md)
  - [1 段目：しゃべらせたい](getting-started/01-boot.md)
  - [2 段目：二人で掛け合いさせたい](getting-started/02-talk.md)
  - [3 段目：表情を変えたい](getting-started/03-face.md)
  - [4 段目：毎回ちがうことを言わせたい](getting-started/04-variety.md)
  - [5 段目：単語でちょこっと変えたい](getting-started/05-words.md)
  - [6 段目：時刻を知らせたい](getting-started/06-hour.md)
  - [7 段目：挨拶したい](getting-started/07-greeting.md)
  - [8 段目：触ったら反応してほしい](getting-started/08-touch.md)
  - [9 段目：選ばせたい](getting-started/09-choice.md)
  - [10 段目：覚えていてほしい](getting-started/10-save.md)
  - [11 段目：話を続けたい・分岐させたい](getting-started/11-jump.md)
  - [12 段目：もっと凝ったことをしたい](getting-started/12-lua.md)
  - [13 段目：季節の行事でしゃべらせたい](getting-started/13-calendar.md)
  - [14 段目：配布したい](getting-started/14-nar.md)
  - [付録：フォルダの中身と文字コード](getting-started/prerequisites.md)

# ノベルゲームの作り方

- [ノベルゲームの作り方](novel/index.md)
  - [見本を置いて動かす](novel/sample.md)
  - [演劇の走り方](novel/stage-lines.md)
  - [柱](novel/pillars.md)
  - [ト書き](novel/stage-directions.md)
  - [台詞](novel/dialogue.md)
  - [分岐](novel/branching.md)
  - [待つ場面](novel/waiting-scene.md)
  - [システム画面を写して使う](novel/system-screens.md)
  - [戻る物と戻らない物](novel/restore.md)
  - [配布する](novel/distribution.md)
  - [画面を組む人へ](novel/screen-builder.md)

# Pasta DSL 文法

- [文法リファレンス概要](grammar/index.md)
  - [キーワード・マーカー](grammar/markers.md)
  - [行とブロック構造](grammar/block-structure.md)
  - [アクション行](grammar/action-line.md)
  - [アクター辞書](grammar/actor-dictionary.md)
  - [さくらスクリプト](grammar/sakura-script.md)
  - [単語定義](grammar/words.md)
  - [変数・スコープ](grammar/variables.md)
  - [リテラル型](grammar/literals.md)
  - [Call（シーンの呼び出し）](grammar/call-jump.md)

# Lua API / コーディング

- [Lua マニュアル概要](lua/index.md)
  - [Lua の基礎](lua/basics.md)
  - [公開モジュール API](lua/modules/index.md)
    - [@pasta_search](lua/modules/pasta-search.md)
    - [@pasta_persistence](lua/modules/pasta-persistence.md)
    - [@pasta_config](lua/modules/pasta-config.md)
    - [@pasta_sakura_script](lua/modules/pasta-sakura-script.md)
    - [@enc](lua/modules/enc.md)
    - [@pasta_log](lua/modules/pasta-log.md)
    - [@toml](lua/modules/toml.md)
    - [pasta.baseware](lua/modules/pasta-baseware.md)
  - [SHIORI イベントとハンドラ](lua/shiori-events.md)
  - [スクリプト用ランタイム API](lua/script-api.md)
  - [scripts/ の記述パターン](lua/patterns.md)
  - [DSL と Lua の使い分け](lua/dsl-vs-lua.md)

# 編集ツールとデバッグ

- [編集ツールとデバッグの概要](debug/index.md)
  - [pasta-recipe で書く](debug/recipe.md)
  - [VS Code で書く](debug/vscode-setup.md)
  - [▶・リロード・保存変数](debug/dev-actions.md)
  - [うまく動かないとき](debug/troubleshooting.md)
  - [辞書を検査する（pasta_check validate）](debug/validate.md)

# リファレンス

- [起動シーケンスとモジュール解決](reference/startup.md)
- [pasta.toml リファレンス](reference/pasta-toml.md)
- [実行時の失敗の出力](reference/runtime-failures.md)
- [外部リンク集](reference/external-links.md)
- [シェルを自分の絵にする](reference/shell.md)
- [ベースウェアとの取り決め](reference/baseware-contract.md)

# 内部設計（コントリビュータ向け）

- [内部設計の概要](internals/index.md)
  - [トランスパイルパイプライン](internals/transpiler.md)
  - [シーン・単語レジストリとシーン検索](internals/registry-search.md)
  - [ランタイム実行モデル](internals/execution-model.md)
  - [Lua ランタイム内部モジュール](internals/internal-modules.md)
  - [ローダ自己展開とモジュール解決](internals/loader.md)
  - [SHIORI 層](internals/shiori.md)
  - [トーク出力とアピアランス](internals/talk-output.md)
  - [開発用のイベントとシーンマップ](internals/debug.md)
  - [ロギングとエンコーディング](internals/logging-encoding.md)

# 雑記

- [雑記](notes/index.md)
  - [cc-sdd で回す pasta の開発ワークフロー](notes/cc-sdd.md)
