# Product Steering
Memories of pasta twine together—now and then a knot, yet always a delight.

> **📖 プロジェクトビジョン・設計原則**: [SOUL.md](../../doc/SOUL.md) を参照してください。  
> このドキュメントは開発ロードマップと進捗管理に特化しています。

## プロジェクト概要
**pasta**は、「伺か」のようなデスクトップマスコットなどを実現するための対話スクリプトエンジンです。Pasta DSLをLuaにトランスパイルし、「ゴースト」基盤として機能します。

**ビジョン・コアバリュー・設計原則**: [SOUL.md](../../doc/SOUL.md) 参照

## 機能の優先順位

> 以下は初期の Phase 0〜4 の区分で、2026-06 までの記録。それ以降の進捗と現在の主題は [roadmap.md](roadmap.md)（Phase 1〜13）が正本。

### Phase 0: 一次設計の再構築 ✅ 完了
**最終更新**: 2026-01-30

- [x] 「パスタスクリプト」DSL設計の見直し → 言語仕様完成（現在は利用者マニュアル [`book/src/grammar/`](../../book/src/grammar/index.md) が権威）
- [x] ２パストランスパイル設計の再検討 → `pasta-lua-cache-transpiler` 完了
- [x] シーンジャンプテーブル設計の修正 → `scene-search-integration` 完了
- [x] 宣言的制御フロー（Call/Jump文）の再実装 → `act-impl-call` 完了

**完了仕様**: 232件（2026-12-19 時点・`.kiro/specs/completed/` に格納）

**主要成果**:
- ✅ **act-impl-call** - `ACT_IMPL.call` 4段階優先順位検索実装
- ✅ **event-handler-call-equivalence** - `act:find_scene()` 統合名前解決（イベント/call 経路1本化）
- ✅ **scene-search-integration** - `SCENE.search()` 動的シーン検索機能
- ✅ **pasta-transpiler-variable-expansion** - 変数スコープ管理（Local/Global）
- ✅ **remove-root-crate** - Pure Virtual Workspace化
- ✅ **pasta_search_module** - Rust/Lua間の辞書検索バインディング
- ✅ **shiori-entry** - SHIORI APIエントリポイント

**品質指標**: 950+ テスト全パス、リグレッション0件

### Phase 1: 基盤確立 ✅ 完了
**現状**: Phase 0の再構築により基盤確立完了

- [x] パーサー（pasta_core）- Pasta DSL解析
- [x] トランスパイラ（pasta_lua）- Lua コード生成
- [x] ランタイム（pasta_lua）- LuaJIT 2.1 実行環境（旧 Lua 5.5 から `luajit-migration` で移行済み）
- [x] SHIORI インターフェース（pasta_shiori）- DLL エクスポート

### Phase 2: コア機能拡張（進行中）🔄
**最終更新**: 2026-12-19（現行バージョン v0.6.6）

**完了仕様**:
- ✅ **release-workflow** - リリース手順（版の決定 → 版の更新の PR → リリースタグの push → リリース CI の結果の確認）。手順は `release` スキル（`/release`）へ移した
- ✅ **release-notes-highlights** - リリースの本文を、見どころ（`doc/release-notes/vX.Y.Z.md`）を Claudia の口調で紹介する文章にし、全件の詳しいリリースノートを Assets に添付する
- ✅ **pasta-cue-dsl-extension** - キューコマンド行(`!`)のDSLパース機能追加
- ✅ **release-workflow-dll-zip-fix** - リリースワークフローDLL ZIP修正
- ✅ **yield-continuation-token** - `＞チェイントーク` / `＞yield` 継続トーク機能（GLOBAL テーブル L3 登録）
- ✅ **lua55-manual-consistency** - Lua 5.5 リファレンスマニュアル日本語化整合性
  - マニュアル本体は独立リポジトリに移行: [ekicyou/lua55-manual-ja](https://github.com/ekicyou/lua55-manual-ja)
- ✅ **budoux-line-breaker** - BudouX日本語改行位置推定の統合
- ✅ **pasta-check** - `pasta_check` CLIツール（NAR生成・更新ファイル管理）
- ✅ **luajit-migration** - Lua 5.5からLuaJIT 2.1への移行

**SSPプロパティアクセス機能群**（トーク合成中の同期/非同期 SHIORI 通信基盤）:
- ✅ **property-write-helpers** - `act:set_property(name, value)` プロパティ書き込み
- ✅ **shiori-event-test-framework** - SHIORIイベントフロー試験基盤（Luaモック + 時刻注入 + 応答検証）
- ✅ **shiori-async-talk** - トーク中SHIORI非同期通信基盤 + `act:get_property(name)`
- ✅ **property-dsl-extension** - `＄％prop.path` スコープ修飾子によるプロパティアクセスDSL構文

**DSL/ランタイム拡張**:
- ✅ **choice-definition-dsl** - 選択肢定義DSL
- ✅ **handler-resolution-fallback** - ハンドラ名前解決フォールバック
- ✅ **ontalk-block-condition** - OnTalkブロック条件
- ✅ **scene-name-alias** - グローバルシーン名の別名表（pasta.toml `[scene.alias]`、既定 `OnTalk = ["会話"]`。完全一致 1 段で宣言と検索の両側に効く）
- ✅ **recommend-menu-scenes** - 右クリックメニューのおすすめ・ポータルを辞書のシーン（`＊おすすめメニュー` と `＞おすすめ項目`・`＞おすすめ区切り`）とボタンの名前の単語だけで書く。別名の既定表を 7 件にし、`[scene.alias]` を書いたキーだけ置き換える読み方に改めた

**ドキュメント整備**:
- ✅ **pasta-user-manual** - 利用者（ゴースト作者）向けマニュアル。Pasta DSL 文法・Lua API/コーディング・入門チュートリアルを mdBook 製の静的サイトへ統合し、GitHub Pages で公開（[https://ekicyou.github.io/pasta/](https://ekicyou.github.io/pasta/)）。日本語 bigram 検索を含む。マニュアル（`book/src/`）が利用者向け仕様の唯一の権威で、スキル references はマニュアル章から生成する（`gen-skill-refs.mjs`）

**VSCode 拡張・デバッグ基盤**（ゴースト作者の開発体験向上）:
- ✅ **pasta-vscode-extension** - VSCode 拡張本体（TypeScript + WASM 統合、`editors/vscode/`）
- ✅ **pasta-vscode-lua-highlight** - `.pasta` 内 Lua ブロックの自動シンタックスハイライト（injection grammar）
- ✅ **pasta-vscode-lua-debug** - VSCode Lua デバッグバックエンド（DAP 最小サブセット・`pasta_lua/src/debug/`・既定無効/ゼロコスト）
- ✅ **pasta-debug-break-coalesce** / **pasta-debug-lua-view-toggle** - ブレーク合体・Lua ビュー切替
- ✅ **debug-transport-hardening** - reload 再バインド失敗（WSAEADDRINUSE/10048）の根治
- ✅ **debug-startup-logging** - デバッグバックエンド起動時の info/warn 観測ログ
- ✅ **vscode-extension-release** / **vscode-trailing-newline** - 拡張リリース・末尾改行整備
- ✅ **debug-mcp-runtime** / **vscode-mcp-client** - DAP とキックを撤去し、開発の道具を SSP・areka の MCP へ移した（2026-11-03。上の DAP の部品は今は無い）
- ✅ **vscode-scene-outline-play** - 見出しの上の「▶ シーンを実行」と、グローバル ＞ ローカルの 2 階層のアウトライン（シーンの並びは `pasta_lsp` の解析結果の `scenes`。2026-11-12）

**保守性・基盤整備**:
- ✅ **oversized-file-decomposition** - 巨大 Rust ファイルを俯瞰可能サイズへ振る舞い不変分解（分解した時点で全ファイル < 600 行）
- ✅ **pasta-config-restructure** - `pasta.toml` をデフォルトプロファイルモデルへ再整理（記述負担軽減）
- ✅ **budouy-migration** - 分かち書きクレートを budoux → budouy へ移行
- ✅ **review-improvement-loop** - コードベース総合レビュー＆改善ループ完走（64 セル）
- ✅ **kiro-gitflow-worktree-pr** - kiro git 統合をワークツリー隔離 + PR ベース squash マージへ移行

**Phase 3（監査）: 脆弱性監査・コード簡素化 ✅ 完了**（全クレート対象、外部振る舞い不変）:
- ✅ **Wave 1**: `audit-pasta-core` / `audit-pasta-dsl` / `audit-pasta-lua` / `audit-pasta-shiori` / `audit-pasta-check` / `audit-pasta-lsp` / `audit-pasta-sample-ghost`
- ✅ **Wave 2**: `audit-dependency-supply-chain`（依存サプライチェーン監査・cargo-deny導入） / `audit-workspace-patterns`（クレート横断パターン統一）

**保留/評価中仕様**: なし（動的単語参照は `dynamic-word-reference` で完了、`ukagaka-desktop-mascot` は `completed/` へ移動済み）

### Phase 3: 高度機能（計画中）
- [x] シーン継続チェーン（`＞チェイントーク` / `＞yield`）— `.kiro/specs/completed/yield-continuation-token/`
- [x] 動的単語参照（`＠＄変数名`・`＠＄変数名（…）`） — `.kiro/specs/completed/dynamic-word-reference/`
- [ ] ランタイム拡充・使い勝手向上
- [ ] イベントハンドリングの拡充

### Phase 4: エコシステム統合（将来）
- [x] SHIORI.DLLとしてのコンパイル
- [ ] arekaへの投入（`ukagaka-desktop-mascot`メタ仕様）
- [ ] MCPまたはLLMとの連携

**現在地**: 現行バージョン v0.6.6（2026-12-04 リリース）。v0.6.6 では、▶ シーンを実行の前に SSP の `get_status` でゴーストが落ち着くのを待つようにし、ベースウェアとの取り決めの章（`novel-areka-contract`。取り決めの版 1 と areka への依頼書 7 通）をマニュアルに置いた。その前の v0.6.5（2026-11-26）には、行末の待ちを行の途中と別に字の種類ごとに設定する `line-end-wait` が、v0.6.4（2026-11-23）には「SHIORI をリロード」を「ゴーストをリロード」に置き換える直しが入った。その前の v0.6.3（2026-11-21）には、マニュアルを読む人の側から書き直す `manual-reader-first`（入門用のスターター `pasta-starter.nar` を配布物に足した）と、保存変数 `＄＊デバッグ` でデバッグを入れ切りする `shiori-debug-toggle` が入った。hello-pasta のネットワーク更新の置き場所は、最新 Release の nar そのままで、利用者に更新が届くのはリリースのときだけである（2026-11-21。開発者の方針）。その前の v0.6.2（2026-11-15 リリース）では、hello-pasta が SSP のネットワーク更新で最新になるようにし（`hello-pasta-network-update`）、pasta-recipe の窓の並びを好みに変えられるようにして説明動画を足した（`recipe-demo-video`）。その前の v0.6.1（2026-11-15）には、祝日と行事の日時変数（`date-var-calendar`）、時報の直後におしゃべりが続かない直し（`onhour-talk-recount`）、マニュアルのダウンロードのページ（`manual-download-page`）が入った。その前の v0.6.0（2026-11-14）には、VS Code を使わずに書けるエディタ `pasta-recipe`（x64・arm64）と、そこからゴーストを動かす操作（`pasta-recipe-dev-actions`）、VS Code 拡張の ▶ とアウトライン、ローカル変数に値を入れて始める再生、vsce 4 が入った。その前の v0.5.2（2026-11-07 リリース）は、VSCode の着色で Lua ブロックの閉じ柵より後ろが白くなる不具合を直した版。その前の v0.5.1（2026-11-06）には、同じ話し手が続く行の前に設定の幅で改行を入れる `actor-line-newlines` が入った。その前の v0.5.0（2026-11-05。主題は ponytail 監査の指摘の修正と属性関係の整備）には、ponytail の 8 本、シーンの属性の倉・条件・選び方（`＆重み`・`＆順番`）・シーンの数、DAP の撤去と MCP への移行が入った。その前の v0.4.4（2026-10-31 リリース）は、日時変数の `＄季節`・`＄節句` を足した緊急の版。その前の v0.4.3（2026-10-25 リリース）には、セーブの TOML 化（致命的な不具合の直し）、mlua 0.12 へ上げる 2 本（`mlua-stdlib-removal`・`mlua-0-12-upgrade`）、おすすめメニューをシーンで書く `recommend-menu-scenes`、作者のフォルダを消す不具合を直す `ponytail-check-release`、SHIORI3 互換モードで Windows 以外でも動かす `shiori4-v3-portable` が入った。その前の v0.4.2（2026-10-23 リリース）には、致命的でない不具合の 7 本（ゴーストから DLL の関数を FFI で呼ぶ・`pasta_check` の単体配布・シーンからの自動トークの停止と再開・MCP から指名したシーンの再生・外からの `＞名前` の呼び出しと変数の代入・`REG:register` によるハンドラの重ね・台詞を出さないイベントでチェイントークの続きが消えない直し）と、書記素クラスタ単位の自動ウェイトと改行、pasta のスキル 3 本を `pasta-skills.zip` にしてリリースに添える直しが入った。その前の v0.4.1（2026-10-18 リリース）には、辞書の検査の端のケース・入門ガイドと SSP のずれと、窓際のぱすたさんからの要望 2 本（アクターごとの表示の装い・縦書きのバルーンの列の扱い）が入った。その前の v0.4.0（2026-10-17 リリース。主題は「入門者にやさしく」）は、初めて辞書を書く人が迷わず進めて、書き間違えたときに原因が分かることを優先した版で、hello-pasta の新しいシェル、9 段目の選択肢の直し、撫で・つつきの反応のショートカット、実行時の失敗の出力の一本化、止まるエラーのバルーン表示、SSP を起動しない辞書の検査（`pasta_check validate`）、シェルの説明の章、入門ガイドの絵が入った。次は 0.7.0（範囲は [roadmap.md](roadmap.md) の「0.7.0 の範囲」。ノベルゲームの、今の SSP で動く分）。0.7.0 の分は、2026-12-08 までに、ト書きを実行時に流す `cue-command-runtime`、柱を場面に着いたときに打つ `scene-stage-attributes`、完全一致の場面選び `scene-exact-match`、選択肢の行の条件と時間切れの飛び先 `choice-condition-timeout`（`！select` をミリ秒にした互換の無い変更）が main に入った。2026-12-11 までに、残りの 3 本（ノベル向けの 1 行ずつの走り方 `novel-talk-flow`、控えからの再開とスロットのセーブ・ロード `novel-checkpoint-rollback`、見本のノベル `hello-novel` とマニュアルのノベルの部 `hello-novel-sample`）も入った。2026-12-18 に、さくらスクリプトの組み立てを Rust へ移す `appearance-in-rust`（組み立ての本体も含む。`sakura-build-in-rust` を取り込んだ）と、セーブ変数の既定値の `save-variable-defaults` を 0.7.0 に足した（開発者の決定）。2026-12-19 までに 2 本とも入り（組み立て 1 回が x86 で 2.20 倍・x64 で 2.53 倍速くなった。既定値は `pasta.toml` の `[save.default]` に書く）、0.7.0 の spec は 0 本になった。残りは 0.7.0 のリリースである。同じ日に、版に縛らない割り込みとして、main の CI で arm64 の pasta.dll のビルドを確かめる `pasta-dll-multiarch` も入った（配布物は変えていない）。リリースの CI 化と CI での初回リリース（v0.3.8）は完了した
