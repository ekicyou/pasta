# Test Coverage Map

このドキュメントは、[SOUL.md](SOUL.md) で定義されたコア機能と、それを検証するテストの対応関係を示します。

**最終更新**: 2026-06-12（`review-improvement-loop` セル 3.64 — ループ成果の台帳同期・全件数を実測値へ更新）  
**総テスト数**: 2091テスト（Rust workspace 1956＋VSCode拡張 135・全パス ✅）

---

## 1. コアバリューのテストカバレッジ

| コアバリュー                            | 対応テスト                                                                             | 状態   | テスト数 |
| --------------------------------------- | -------------------------------------------------------------------------------------- | ------ | -------- |
| 日本語フレンドリー（全角キーワード）    | `transpiler_basic_test.rs`<br>`transpiler_comparison_test.rs`                          | ✅ 完了 | 24       |
| UNICODE識別子（日本語シーン名・変数名） | `japanese_identifier_test.rs`<br>`ucid_test.rs`                                        | ✅ 完了 | 2<br>3   |
| yield型エンジン（継続出力）             | `transpiler_basic_test.rs`<br>`global_chaintalk_*_test.lua`<br>`runtime_scene_test.rs`<br>`lua_specs/chain_talk_interrupt_test.lua`<br>`chain_talk_interrupt_test.rs` | ✅ 完了 | 13<br>37<br>3 |
| 宣言的フロー（Call制御）                | `transpiler_scene_test.rs`                                                             | ✅ 完了 | -        |

---

## 2. DSL文法機能のテストカバレッジ

### 2.1 Parser層テスト（文法解析）

| 機能                         | テストファイル                                 | 状態   | 説明                                            |
| ---------------------------- | ---------------------------------------------- | ------ | ----------------------------------------------- |
| グローバルシーン（＊）       | `transpiler_basic_test.rs`<br>`parser_test.rs` | ✅ 完了 | シーン定義パース                                |
| ローカルシーン（・）         | `transpiler_basic_test.rs`<br>`parser_test.rs` | ✅ 完了 | サブシーン定義                                  |
| アクター定義（％）           | `actor_code_block_test.rs`                     | ✅ 完了 | アクターコードブロック                          |
| 属性定義（＆）               | フィクスチャあり                               | 🔶 部分 | `transpiler2/attribute_inheritance.pasta`       |
| 単語定義（＠）               | `actor_word_dictionary_test.rs`                | ✅ 完了 | 単語定義・参照                                  |
| 複数キー単語定義（＠k1、k2） | `ast_test.rs`                                  | ✅ 完了 | 6テスト（2キー・3キー・半角カンマ・各スコープ） |
| 動的単語参照（＠＄）          | `dynamic_word_ref_test.rs`（pasta_dsl）<br>`partial_parse_test.rs` | ✅ 完了 | 区別・拒否（行と列）・AST 変換・部分パースの位置補正 |
| 変数定義（＄）               | フィクスチャあり                               | 🔶 部分 | `transpiler2/variable_scope.pasta`              |
| Call文（＞）                 | `transpiler_scene_test.rs`                     | ✅ 完了 | 制御フロー                                      |
| コメント行（＃）             | 暗黙的テスト                                   | 🔶 部分 | 明示的テストなし                                |
| アクション行（発言）         | `transpiler_basic_test.rs`                     | ✅ 完了 | キャラクター発言                                |
| Luaコードブロック            | `actor_code_block_test.rs`                     | ✅ 完了 | 関数定義                                        |
| バイトオフセット             | `span_byte_offset_test.rs`                     | ✅ 完了 | エラー位置特定                                  |
| さくらスクリプト記号タグ     | `sakura_symbol_tag_test.rs`                    | ✅ 完了 | `-+*?&` 5文字タグパース（7テスト）、SSP にそろえた読み方（名前 1 文字・数字付きの形・引数のエスケープと先頭の引用・`\%`・囲み・1 行の中だけで読む・単語の値）（paragraph-break-tag-only-talk） |
| キューコマンド行（！/!）     | `cue_cmd_test.rs`                              | ✅ 完了 | 63テスト（AST型・PEG文法・パース・推定）        |
| プロパティスコープ（＄％）   | `property_scope_test.rs`                       | ✅ 完了 | 16テスト（property-dsl-extension）              |
| 選択肢行（＠？）             | `choice_line_test.rs`                          | ✅ 完了 | 選択肢行パース（省略形・括弧形・半角対応）      |
| 動的コール（＞式）           | `dynamic_call_test.rs`                         | ✅ 完了 | 7テスト（CallTarget::Dynamic）                  |
| 式文（＄＝expr）             | `var_set_none_test.rs`                         | ✅ 完了 | 8テスト（名前なしVarSet）                       |
| ParseError 公開API           | `error_api_test.rs`                            | ✅ 完了 | 16テスト（コンストラクタ・Display・行列位置）   |
| 式AST（二項演算・括弧）      | `expr_parse_test.rs`                           | ✅ 完了 | 14テスト（左結合・全角数値・キーワード引数）    |
| 連結演算子（＆/&）           | `concat_parse_test.rs`                         | ✅ 完了 | 23テスト（全角半角・位置ごとの受理・属性/台詞の不変・パースエラーの切り分け）（string-concat-operator） |

### 2.2 Registry層テスト（シーン/単語テーブル）

| 機能                       | テストファイル                                                   | 状態   | 説明                        |
| -------------------------- | ---------------------------------------------------------------- | ------ | --------------------------- |
| シーン前方一致検索         | `search_module_test.rs`<br>`fallback_search_integration_test.rs` | ✅ 完了 | 前方一致+ランダム選択       |
| シーンサイクリングリセット | `scene_table_candidate_tests.rs`（`#[path]`テスト）              | ✅ 完了 | 循環リセット検証（4テスト） |
| 単語前方一致検索           | `search_module_test.rs`                                          | ✅ 完了 | 単語辞書検索                |
| 単語ランダム選択           | `search_module_test.rs`                                          | 🔶 部分 | ランダム性検証              |
| アクター単語辞書           | `actor_word_dictionary_test.rs`                                  | ✅ 完了 | アクタースコープ単語        |
| finalize_scene処理         | `finalize_scene_test.rs`                                         | ✅ 完了 | シーン初期化                |
| SCENE.search() API         | `scene_search_test.rs`                                           | ✅ 完了 | 14テスト                    |
| Registry境界回帰テスト     | `scene_registry.rs`<br>`word_registry.rs`<br>`scene_table_candidate_tests.rs`<br>`scene_table_resolve_filter_tests.rs`<br>`word_table_test.rs`<br>`random.rs`<br>`error.rs`（各内テスト） | ✅ 完了 | 38テスト（merge_from/register_global_raw/解決境界/セレクタ契約/エラー表示文言） |
| セレクタの指定列           | `random.rs`（インライン）<br>`scene_table_candidate_tests.rs`<br>`word_table_test.rs`<br>`tests/search/module_test.rs` | ✅ 完了 | 整数を候補の並びの位置として巡ごとに当てはめる（モックの並べ替え・シーン/単語の 2 巡目・Lua 結合 8。範囲外・重複・負の整数・既定への復帰）（search-selector-indices） |
| 記号を含む名前の照合       | `search/context_tests.rs`<br>`symbol_name_search_test.rs` | ✅ 完了 | 登録と検索が同じ照合規則を共有（単体8＋結合10。Call・SCENE.search・SHIORI応答・選択肢・アクター単語） |
| 登録名の形式と照合相手     | `scene_registry.rs`・`scene_table_candidate_tests.rs`・`finalize.rs`・`context.rs`・`scope_gen_tests.rs`・`scene_join_tests.rs`（インライン）<br>`runtime/scene_identity_format_test.rs`<br>`scene_identity_index_test.rs`<br>`lua_specs/kick_*_test.lua` | ✅ 完了 | 登録名 `名前_通し番号` の作成・分割の往復、通し番号を除いた検索キー、確定時の登録順、ローカルの通し番号の共有、定義元ファイルごとのデバッガ索引、キックの完全一致（scene-identity-format） |

### 2.3 Transpiler層テスト（Lua変換）

| 機能                   | テストファイル                                                                              | 状態   | 説明                               |
| ---------------------- | ------------------------------------------------------------------------------------------- | ------ | ---------------------------------- |
| 包括的制御フロー       | `transpiler_basic_test.rs`<br>`transpiler_comparison_test.rs`<br>`transpiler_scene_test.rs` | ✅ 完了 | 24テストケース（3ファイルに分割）  |
| 変数スコープ           | フィクスチャあり                                                                            | 🔶 部分 | Local/Global変数                   |
| Call/末尾Call最適化    | `transpiler_scene_test.rs`                                                                  | ✅ 完了 | 自動判定                           |
| CueCommandパススルー   | `cue_command_passthrough_test.rs`                                                           | ✅ 完了 | 5テスト（Lua変換スキップ検証）     |
| 複数キー単語登録       | `transpiler.rs`（インライン）                                                               | ✅ 完了 | 7テスト（登録・Lua出力・後方互換） |
| 動的単語参照（＠＄）   | `transpiler/dynamic_word_ref_test.rs`<br>`lua_specs/act_dynamic_ref_test.lua`<br>`runtime/syntax_test.rs`（E2E）<br>`pasta_lsp/tests/dynamic_ref_token_test.rs` | ✅ 完了 | 生成コード・スナップショット・マニュアル例の読み込み・キー解決と検索段・E2E・LSP トークン |
| 書き間違いの実行時安全性 | `transpiler/runtime_safety_test.rs`<br>`lua_specs/act_runtime_safety_test.lua`<br>`code_gen/element_gen_tests.rs`<br>`sakura_script/tokenizer_tests.rs`・`line_breaker_tests.rs`<br>`pasta_shiori/tests/codegen_runtime_safety_e2e_test.rs`（E2E） | ✅ 完了 | 未定義の `＠＊`・未登録アクター・act メンバー名のアクター・数値にできない算術・`\\` の生成形と実行（算術の組み直しが旧来の平らな式と同値である関門を含む）（dsl-codegen-runtime-safety） |
| 文字列の連結（＆）     | `code_gen/expr_gen_tests.rs`<br>`transpiler/runtime_safety_test.rs`<br>`transpiler/source_map_seam_test.rs`<br>`lua_specs/act_concat_test.lua`<br>`pasta_shiori/tests/codegen_runtime_safety_e2e_test.rs`（E2E） | ✅ 完了 | 3 段の組み直しの生成形・平らな Lua 式と同値の関門・行対応・`PASTA.str` の値ごとの扱いと警告（nil は黙って空文字列・演算は値なしを作らない）・SHIORI 経由で 500 にならないこと（string-concat-operator、expr-nil-coercion） |
| Call の生成形（途中／末尾 × 静的／動的） | `code_gen/element_gen_tests.rs`<br>`transpiler/scene_test.rs`<br>`transpiler/dynamic_call_test.rs`<br>`transpiler/record_wiring_element_test.rs`<br>`transpiler/snapshot_test.rs`・`final_regression_test.rs`（スナップショット） | ✅ 完了 | 途中の Call は `act:call_restore(…)`・末尾は `return act:call(…)`、動的コールのキーは `act:call_key(値[, 変数パス／関数の表記])`（`tostring` しない）。途中の Call の 1 行がその `.pasta` 行へ対応づくこと（call-execution-correctness） |
| エンコーディング       | `pasta_lua_encoding_test.rs`                                                                | ✅ 完了 | 文字エンコード                     |
| プロパティLua変換      | `property_scope_codegen_test.rs`                                                            | ✅ 完了 | 10テスト（property-dsl-extension） |
| プロパティトークン保全 | `property_token_preservation_test.rs`                                                       | ✅ 完了 | 3テスト（property-dsl-extension）  |
| 選択肢Lua変換          | `scope_gen.rs`                                                                              | ✅ 完了 | 選択肢行→act:choice()変換          |
| 選択肢タイムアウトLua変換 | `scope_gen.rs`                                                                           | ✅ 完了 | !select→act:choice_timeout()変換   |

### 2.4 Runtime層テスト（実行エンジン）

| 機能                                  | テストファイル                                                    | 状態   | 説明                                                             |
| ------------------------------------- | ----------------------------------------------------------------- | ------ | ---------------------------------------------------------------- |
| Luaスクリプトローダー                 | `loader_startup_test.rs`<br>`loader_lifecycle_test.rs`            | ✅ 完了 | スクリプト読み込み（2ファイルに分割）                            |
| TOMLモジュール（`@toml`）             | `toml_module_test.rs`                                             | ✅ 完了 | 5テスト（decode）                                                |
| Lua単体テスト実行                     | `lua_unittest_runner.rs`                                          | ✅ 完了 | Luaテストランナー                                                |
| STORE.save/CTX注入                    | `store_save_test.lua`                                             | ✅ 完了 | 10テスト（永続変数・参照同一性）                                 |
| STORE コルーチン連携                  | `store_coroutine_test.lua`                                        | ✅ 完了 | 7テスト                                                          |
| STORE 直前グローバルシーン記録        | `store_last_global_scene_test.lua`                                | ✅ 完了 | 3テスト                                                          |
| 永続化仕様（save/load 劣化動作）      | `persistence_spec.lua`                                            | ✅ 完了 | 12テスト                                                         |
| 秒変化スレッド                        | `second_change_thread_test.lua`                                   | ✅ 完了 | 3テスト                                                          |
| RES OK レスポンス生成                 | `res_ok_test.lua`                                                 | ✅ 完了 | 7テスト                                                          |
| CONFIG.actor→STORE.actors初期化       | `config_actors_initialization_test.rs`                            | ✅ 完了 | 8テスト（pasta.tomlアクター設定）                                |
| SHIORIレスポンスビルダー              | `shiori_res_test.rs`                                              | ✅ 完了 | 14テスト                                                         |
| SHIORIイベントディスパッチ            | `shiori_event_dispatch_test.rs`<br>`shiori_event_handler_test.rs` | ✅ 完了 | 27テスト（2ファイルに分割）                                      |
| SHIORI_ACT さくらスクリプト生成       | `shiori_act_test.lua`                                             | ✅ 完了 | 61テスト（ファイル全体実測。act-token-grouping-fix のバイト比較 13 件を含む） |
| ACT トークンバッファ（親クラス）      | `act_test.lua`                                                    | ✅ 完了 | 37テスト（act-token-buffer-refactor、未登録アクターの set_spot 無視を追加）                            |
| ACT トークングループ化                | `act_grouping_test.lua`                                           | ✅ 完了 | 29テスト（actor-talk-grouping、sakura_script grouping、act-token-grouping-fix のグループの開閉 4 件） |
| sakura_builder トークン変換           | `sakura_builder_test.lua`                                         | ✅ 完了 | 121テスト（ファイル全体実測 — スポット/sakura_script/choice/string-buffer 系、選択肢の行の配置を含む） |
| RuntimeConfig libs配列                | `runtime_test.rs`（外部化）                                       | ✅ 完了 | 17テスト（外部化済み）                                           |
| LuaConfig TOML設定                    | `loader_config_test.rs`（外部化）                                 | ✅ 完了 | 6テスト（外部化済み）                                            |
| さくらスクリプトウェイト挿入          | `sakura_script_basic_test.rs`<br>`sakura_script_output_test.rs`   | ✅ 完了 | 22テスト（2ファイルに分割）                                      |
| さくらスクリプト記号タグトークナイズ  | `tokenizer_tests.rs`                                              | ✅ 完了 | 6テスト（`-+*?&` タグ認識）                                      |
| タグの読み取りの 3 か所の一致         | `sakura_script/conformance_test.rs`<br>`tokenizer_tests.rs` 内 `test_tag_pattern_table` | ✅ 完了 | 38 事例の表を Rust・Lua（`APPEARANCE.tag_at`）・DSL の 3 つに通す＋正規表現の表 31 事例（paragraph-break-tag-only-talk） |
| タグ・エスケープ・囲みとウェイト・改行 | `sakura_script/edge_case_test.rs`<br>`sakura_script/budoux_test.rs` | ✅ 完了 | タグ直後の字のウェイト・`\%`/囲み/引数の中に何も入らない・単位にならない `\` の直後にウェイトを入れない（paragraph-break-tag-only-talk） |
| 書記素クラスタ単位のウェイト・改行   | `sakura_script/grapheme_test.rs`                                  | ✅ 完了 | 絵文字・結合文字の途中にウェイトも改行も入らない・`chars_*` の判定・budoux の幅・特性化テスト（talk-grapheme-clusters） |
| 段落区切りの字の判定                  | `sakura_builder_test.lua`<br>`shiori_act_test.lua`<br>`appearance_test.lua` | ✅ 完了 | 申し送り (a)(b)・字の境界 28 件・保留中の改行・スクリプト API 経路、外見の観測の正確な名前の判定と囲み（paragraph-break-tag-only-talk） |
| EVENT.fire コルーチン対応             | `event_coroutine_test.lua`                                        | ✅ 完了 | 17テスト（resume_until_valid含む、callback-resume-unification追加1） |
| resume_until_valid nil yieldスキップ  | `event_coroutine_test.lua`                                        | ✅ 完了 | 6テスト（coroutine-resume-loop）                                 |
| CALLBACK モジュール（非同期通信基盤） | `callback_module_test.lua`                                        | ✅ 完了 | 34テスト（shiori-async-talk、callback-resume-unification追加13） |
| コールバック再開・掃引・戻り値の入口回帰 | `shiori_entry_test.lua`                                           | ✅ 完了 | 17テスト（callback-resume-unification）                          |
| get_property バリデーション・タグ発行 | `get_property_test.lua`                                           | ✅ 完了 | 18テスト（shiori-async-talk）                                    |
| set_property バリデーション・反映     | `set_property_test.lua`                                           | ✅ 完了 | 18テスト                                                         |
| REQ→変数転記                          | `transfer_req_to_var_test.lua`                                    | ✅ 完了 | 8テスト                                                          |
| プロキシハンドラ解決                  | `proxy_find_handler_test.lua`                                     | ✅ 完了 | 12テスト                                                         |
| scripts検索パス優先順位               | `loader_startup_test.rs`                                          | ✅ 完了 | 2テスト（lua-module-path-resolution）                            |
| main.lua初期化順序                    | `loader_lifecycle_test.rs`                                        | ✅ 完了 | 2テスト（lua-module-path-resolution）                            |
| scene_dic require化                   | `loader_lifecycle_test.rs`                                        | ✅ 完了 | 3テスト（lua-module-path-resolution）                            |
| lua_requireヘルパー関数               | `runtime_test.rs`（外部化）                                       | ✅ 完了 | 3テスト（lua-module-path-resolution）                            |
| GLOBAL チェイントーク関数登録         | `global_chaintalk_call_test.lua`                                  | ✅ 完了 | 2テスト（yield-continuation-token・ファイル計 6 = 登録 2＋L3解決 4） |
| GLOBAL L3解決 + yield動作             | `global_chaintalk_call_test.lua`                                  | ✅ 完了 | 4テスト（yield-continuation-token）                              |
| act:find_scene 5段階フォールバック    | `act_find_scene_test.lua`                                         | ✅ 完了 | 13テスト（event-handler-call-equivalence）                       |
| GLOBAL フォールバック統合             | `global_fallback_integration_test.lua`                            | ✅ 完了 | 7テスト（event-handler-call-equivalence）                        |
| EVENT.fire チェイントーク統合         | `global_chaintalk_integration_test.lua`                           | ✅ 完了 | 5テスト（yield-continuation-token）                              |
| @pasta_log ログブリッジ               | `log_module_test.rs`<br>`log_integration_test.rs`                 | ✅ 完了 | 24+7テスト（lua-logging）                                        |
| PastaLuaRuntime 公開 API・@pasta_log 境界 | `runtime_api_test.rs`                                         | ✅ 完了 | 20+2+2テスト（review-improvement-loop 3.16〜3.18 — exec_file/exec_named/register_module/@pasta_config 変換・深さゲート回帰・深さ境界ペア） |
| @pasta_log スタックレベル検証         | `log_stack_level_test.rs`                                         | ✅ 完了 | 2テスト（lua-logging）                                           |
| スポット位置永続化（STORE連携）       | `persist_spot_position_test.lua`                                  | ✅ 完了 | 8テスト（persist-spot-position）                                 |
| sakura_builder スポット処理           | `sakura_builder_test.lua`                                         | ✅ 完了 | スポット切替検証（上記 121 テストに含む）                         |
| sakura_builder sakura_script処理      | `sakura_builder_test.lua`                                         | ✅ 完了 | act-sakura-script-method 検証（上記 121 テストに含む）            |
| 選択肢さくらスクリプト変換            | `sakura_builder_test.lua`                                         | ✅ 完了 | choice/choice_timeoutトークン→\q[],\![set,choicetimeout]変換（上記 121 テストに含む） |
| Action::SakuraScript アクター紐付け   | `snapshot_test.rs`                                                | ✅ 完了 | 1スナップショット（act-sakura-script-method）                    |
| Luaパススルー（init.*拒否）           | `lua_passthrough_test.rs`                                         | ✅ 完了 | 2テスト（lua-passthrough）                                       |
| Luaパススルー（.lua検出・コピー）     | `lua_passthrough_test.rs`                                         | ✅ 完了 | 3テスト（lua-passthrough）                                       |
| Luaパススルー（モジュール名衝突）     | `lua_passthrough_test.rs`                                         | ✅ 完了 | 2テスト（lua-passthrough）                                       |
| Luaパススルー（パススルー処理）       | `lua_passthrough_test.rs`                                         | ✅ 完了 | 2テスト（lua-passthrough）                                       |
| Luaパススルー（インクリメンタル）     | `lua_passthrough_test.rs`                                         | ✅ 完了 | 1テスト（lua-passthrough）                                       |
| Luaパススルー（孤立キャッシュ）       | `lua_passthrough_test.rs`                                         | ✅ 完了 | 2テスト（lua-passthrough）                                       |
| トランスパイル失敗中止                | `lua_passthrough_test.rs`                                         | ✅ 完了 | 2テスト（load-error-logging）                                    |
| ログファイル名固定（Rotation::NEVER） | `logger_tests.rs`                                                 | ✅ 完了 | 1テスト（load-error-logging）                                    |
| load失敗→requestエラー伝搬            | `shiori_request_tests.rs`                                         | ✅ 完了 | 1テスト（load-error-logging）                                    |
| 非同期コールバック統合（SHIORI層）    | `async_callback_simple_test.rs` / `async_callback_chain_test.rs`  | ✅ 完了 | 13テスト（shiori-async-talk、property-dsl-extension追加2テスト、callback-resume-unification追加1） |
| OnChoiceSelectEx 自動ルーティング     | `choice_select_test.lua`（Luaテストスイート）                     | ✅ 完了 | 選択肢コールバック→シーン自動解決（Reference2 を最初の探索範囲に使い、不明・無しは直前のグローバルシーンへ。call-execution-correctness 追加3） |
| Call の文脈の復元・失敗表記・動的キー | `act_call_restore_test.lua`                                       | ✅ 完了 | 46テスト（`act:restore_scene`・`act:call_restore`・`act:failure` とさくらスクリプトまでの出力（スコープ切替をはさむ位置と段落区切りの改行の位置を含む。失敗表記にウェイトが入らないこと）・`act:call_key` の値ごとの判定・`act:call` の失敗の分岐・式の関数呼び出し／`＠＊関数`／単語の関数ハンドラの後に 4 つの欄が呼ぶ前の値へ戻ること・5 つの道の後の行のエラーの表記・`ACTOR.drop_self` で ACT の段とプロキシの段の関数が act やどのプロキシを返しても空になること）（call-execution-correctness） |
| 選択肢の探索範囲（`\q` 第 3 引数）   | `act_choice_test.lua`<br>`sakura_builder_test.lua`                | ✅ 完了 | 3＋5テスト（選択肢トークンに出したグローバルシーン名を載せる・`\q[表示,ジャンプ先,探索範囲]` の出力とエスケープ・On／script: では付けない）（call-execution-correctness） |
| 選択肢の行の配置と `choice_newlines`   | `sakura_builder_test.lua`<br>`shiori_act_test.lua`<br>`loader/config_defaults_test.rs`<br>`loader/startup_test.rs` | ✅ 完了 | 15＋2＋Rust 側（選択肢の前後の区切りの完全一致・`act:choice`・台詞に書いた `\c` を消去に数える・既定値の 3 者一致・`pasta.toml` の値が出力へ届く）（choice-line-layout） |
| 台詞の中のリンク（`＠？シーン名「表示」` → `\_a`） | `link_parse_test.rs`（pasta_dsl）<br>`link_token_test.rs`（pasta_lsp）<br>`transpiler/link_run_test.rs`<br>`link_e2e_test.rs`<br>`link_test.lua`<br>`choice_select_test.lua`<br>`validate_scenes_test.rs`（pasta_check） | ✅ 完了 | 書ける形と書けない形・色・改行と待ちと表示の字・クリックから飛び先のシーンまで・飛び先が無いときの 204・演劇と設定の間のクリック・飛び先の検査（scene-anchor-link） |
| 1 行ずつの走り方（区切り・枠・続きのイベント） | `play_state_test.lua`<br>`play_split_test.lua`<br>`play_frame_test.lua`<br>`play_event_test.lua`<br>`scene_play_event_test.rs`<br>`validate_parity_test.rs`<br>`slot_event_test.lua`<br>`validate_scenes_test.rs` | ✅ 完了 | 走り方の決まり方・アクション行ごとの区切り・枠と既読・出し直し・演劇中断と `＞演劇再開`・イベントのシーンの探し方・進める・クリック待ちモードと既読スキップモード・組み込みの名前の一致・`＠中断中の演劇（）` と `＠保存数（）` の値・スロットの消去と控えの無い読込で演劇を捨てる・式で読む書き方を検査が指摘しないこと（novel-talk-flow、novel-state-reads） |

### 2.5 解析器テスト（pasta_lsp・WASM の解析器）

| 機能                             | テストファイル                | 状態   | 説明                                              |
| -------------------------------- | ----------------------------- | ------ | ------------------------------------------------- |
| セマンティックトークン識別       | `semantic_token_test.rs`      | ✅ 完了 | 25テスト（17トークンタイプ・行末のコメント）      |
| Luaコードブロック codeBlock フェンス限定化 | `code_block_token_test.rs` | ✅ 完了 | 7テスト（pasta-vscode-lua-highlight・開始/終了フェンス行のみ出力・本文行非出力・無回帰・凡例不変ガード） |
| 全角/半角マーカー同等認識        | `fullwidth_halfwidth_test.rs` | ✅ 完了 | 5テスト                                           |
| 日本語識別子トークン化           | `japanese_identifier_test.rs` | ✅ 完了 | 5テスト                                           |
| UTF-8→UTF-16位置変換             | `utf16_conversion_test.rs`    | ✅ 完了 | 12テスト（サロゲートペア含む）                    |
| 構文の診断                       | `diagnostics_test.rs`         | ✅ 完了 | 12テスト（保存時の検査と同じ位置・文の 1 件・連結を含む式） |
| 二項演算の連鎖トークン           | `binary_chain_token_test.rs`  | ✅ 完了 | 13テスト（左から1回走査・文字列内/＄＊/×÷・連結・属性の DECORATOR 不変） |
| 部分パーストークン提供           | `partial_token_test.rs`       | ✅ 完了 | 7テスト（解けない塊のほかの色を残す）             |
| キューコマンドトークン生成       | `cue_command_token_test.rs`   | ✅ 完了 | 10テスト（4形式・全角半角・引数種別・混在・診断） |
| 部分パースAPI                    | `partial_parse_test.rs`       | ✅ 完了 | 14テスト（pasta_dslクレート）                     |
| AnalysisEngine                   | `analysis_test.rs`（外部化）  | ✅ 完了 | 15テスト（コメント走査・改行正規化含む）          |
| 変数代入行トークン生成           | `var_set_token_test.rs`       | ✅ 完了 | 10テスト（マーカー/名前/演算子/RHS 各種・スコープ） |
| 解析エンジン no-panic 境界       | `analyze_robustness_test.rs`  | ✅ 完了 | 1テスト（敵対的入力コーパス 40 種）               |
| 変数代入行の多バイト文字         | `var_set_multibyte_panic_test.rs` | ✅ 完了 | 3テスト（panic しない）                       |
| 動的な単語参照・関数呼び出し     | `dynamic_ref_token_test.rs`   | ✅ 完了 | 8テスト                                           |
| 凡例の一致                       | `legend_sync_test.rs`         | ✅ 完了 | 2テスト（拡張の凡例と同じ順）                     |
| 位置の無い誤り・桁の切り詰め     | `analysis/mod.rs`（インライン） | ✅ 完了 | 2テスト                                         |

### 2.7 VSCode拡張テスト（pasta-vscode-extension）

| 機能                              | テストファイル                                | 状態   | 説明                                                       |
| --------------------------------- | --------------------------------------------- | ------ | ---------------------------------------------------------- |
| TextMate文法（全角/半角マーカー） | `editors/vscode/src/test/tmGrammar.test.ts`   | ✅ 完了 | 27テスト（9構文×全角半角+アクション行ほか）、タグ・`\%`・囲みの色分け 4 件（paragraph-break-tag-only-talk） |
| デバッグアダプタファクトリ        | `editors/vscode/src/test/debugAdapterFactory.test.ts` | ✅ 完了 | 16テスト（attach 解決・ポート既定値）             |
| ソース表示トグル                  | `editors/vscode/src/test/sourcePresentationToggle.test.ts` | ✅ 完了 | 17テスト                                     |
| VSCodeモジュール直接テスト        | `editors/vscode/src/test/vscodeModules.test.ts` | ✅ 完了 | 45テスト（esbuild --alias:vscode モックで実モジュール検証。旧 wasmBridge.test.ts / integration.test.ts は 3.57 で本テストへ統合・削除済み） |
| E2E/ビルド検証                    | `editors/vscode/src/test/e2e.test.ts`         | ✅ 完了 | 30テスト（マニフェスト・文法・ビルド構成・フォールバック） |
| WASM transport Rustテスト         | `crates/pasta_lsp/src/transport.rs`           | ✅ 完了 | 2テスト（`wasm_analyze` の JSON 形状・ゴースト検査の入出力の形） |

### 2.6 統合テスト（E2E）

| 機能                          | テストファイル                                                                                      | 状態   | 説明                                                                                                       |
| ----------------------------- | --------------------------------------------------------------------------------------------------- | ------ | ---------------------------------------------------------------------------------------------------------- |
| SHIORI.DLL インターフェース   | `shiori_lifecycle_test.rs`                                                                          | ✅ 完了 | 5テスト全パス                                                                                              |
| SHIORI リクエスト処理         | `lua_request_date_test.rs` / `lua_request_parse_test.rs`                                                                               | ✅ 完了 | 29テスト（X-Pasta-Time時刻注入 5・review-improvement-loop 3.35/3.37 エラーパス＋スタック安全追加分含む）   |
| ShioriTestEnv統合テスト       | `shiori_test_env_test.rs`<br>`common/response.rs`                                                   | ✅ 完了 | 5+9テスト（ShioriTestEnv E2E・ShioriResponseパーサー）                                                     |
| Runtime E2E                   | `runtime_scene_test.rs`<br>`runtime_syntax_test.rs`                                                 | ✅ 完了 | 16テスト（2ファイルに分割）                                                                                |
| Finalize Scene                | `finalize_scene_test.rs`                                                                            | ✅ 完了 | 14テスト                                                                                                   |
| ローカルシーン call E2E       | `local_scene_call_test.rs`                                                                          | ✅ 完了 | 3テスト（finalize経路・重複・前方一致）                                                                    |
| Virtual Event Dispatcher      | `virtual_event_dispatch_test.rs`<br>`virtual_event_config_test.rs`<br>`virtual_dispatcher_spec.lua`<br>`virtual_dispatcher_thread_test.lua` | ✅ 完了 | Rust 16+15テスト（2ファイルに分割）＋Lua spec 44テスト＋スレッド 7テスト<br>おしゃべり頻度SAVE永続化（SAVE>toml>default, floor/clamp/Inf guard）含む |
| Sample Ghost Integration      | `shiori_sample_ghost_test.rs`                                                                       | ✅ 完了 | 2テスト（hello-pasta実ゴースト使用）                                                                       |
| Sample Ghost スクリプト整合性 | `scripts.rs::test_script_expression_names_defined_in_actors`                                        | ✅ 完了 | 1テスト（表情名↔辞書定義一致検証）                                                                         |
| Sample Ghost 構成検証         | `integration_test.rs::test_pasta_toml_content`<br>`integration_test.rs::test_ukadoc_files`          | ✅ 完了 | 2テスト（install.txt・descript.txt 2つ・pasta.toml を読んで中身を確認）                                    |
| Sample Ghost 画像構造検証     | `integration_test.rs::test_generated_images_structure`                                              | ✅ 完了 | 1テスト（shell/master/*.png 18枚＋surfaces.txt）                                                           |
| チェイントーク E2E            | `runtime_scene_test.rs`                                                                             | ✅ 完了 | 2テスト（yield-continuation-token Pasta→Lua→実行）                                                         |
| Call の実行の正しさ E2E       | `call_execution_correctness_e2e_test.rs`<br>`fixtures/call_execution_correctness/dic/`（`characterization`・`mid_call_context`・`choice_scope`・`failed_call`・`basic`） | ✅ 完了 | 36テスト（現行挙動の特性化・途中の Call から戻った後の文脈（入れ子・チェイントーク再開・Lua／`GLOBAL`／act のメソッドのターゲット・動的参照）・選択肢の探索範囲・失敗した Call の失敗表記と警告）（call-execution-correctness） |
| 1 行ずつの走り方 E2E | `novel_talk_flow_e2e_test.rs` | ✅ 完了 | 5テスト（辞書から SHIORI の応答までの全文・OnPlayNext で 1 本ずつ・設定から `＞演劇再開`・クリック待ちモード・状態の読みで選択肢と移り先が変わることを前方一致と完全一致の両方で）（novel-talk-flow、novel-state-reads追加1） |

---

## 3. Phase 0完了基準との対応

[SOUL.md Section 6.6](SOUL.md#66-phase-0完了基準definition-of-done) のDoD項目とテストの対応：

| DoD項目                             | 対応テスト                    | 状態                           |
| ----------------------------------- | ----------------------------- | ------------------------------ |
| SPECIFICATION.md 全マーカー定義完了 | -                             | ✅ ドキュメント                 |
| 全角/半角対応表の完全性             | -                             | ✅ ドキュメント                 |
| cargo test pasta_core 100%パス      | 全pasta_coreテスト            | ✅ 105テスト                    |
| cargo test pasta_dsl 100%パス       | 全pasta_dslテスト             | ✅ 239テスト                    |
| cargo test pasta_lua 100%パス       | 全pasta_luaテスト             | ✅ 1240テスト                   |
| cargo test pasta_shiori 100%パス    | 全pasta_shioriテスト          | ✅ 157テスト                    |
| comprehensive_control_flow検証      | `transpiler_snapshot_test.rs` | ✅ 8スナップショット            |
| スナップショットテスト整備          | insta crate                   | ✅ 実装済み                     |
| 最適化レベルの文書化                | [内部設計: トランスパイル](https://ekicyou.github.io/pasta/internals/transpiler.html#生成時最適化) | ✅ 完了                         |
| ドキュメント整合性検証              | -                             | ✅ 本セッションで検証           |
| TEST_COVERAGE.md作成                | -                             | ✅ 本ドキュメント               |
| 未テスト領域の特定                  | -                             | ✅ 本ドキュメント Section 4参照 |
| シーンテーブル設計レビュー          | SCENE_TABLE_REVIEW.md         | ✅ 完了                         |
| Call文の実装                        | `transpiler_scene_test.rs`    | ✅ 完了                         |
| リグレッションテスト整備            | 全483テスト                   | ✅ 完了                         |

---

## 4. 未テスト領域・改善点

### 4.1 明示的テストが不足している領域

| 機能                                | 現状                   | 推奨アクション                                 |
| ----------------------------------- | ---------------------- | ---------------------------------------------- |
| コメント行（＃）パース              | ✅ 明示的テスト追加済み | `test_comment_line_explicit_parse()`           |
| 属性定義（＆）の継承                | ✅ 明示的テスト追加済み | `test_attribute_inheritance()`                 |
| 変数スコープ（Local/Global/System） | ✅ 明示的テスト追加済み | `test_variable_scope_complete()`               |
| 単語ランダム選択の検証              | ✅ 明示的テスト追加済み | `test_word_random_selection_and_replacement()` |
| エラーメッセージの具体性            | ✅ 明示的テスト追加済み | `test_error_message_specificity()`             |

### 4.2 Golden Test（スナップショットテスト）未整備

現在、`comprehensive_control_flow.pasta` に対応する `.rn` ファイルが存在しますが、これはrune時代の遺物です。Lua出力に対するスナップショットテストが必要です。

**推奨**: `insta` crateを使用したスナップショットテスト導入

### 4.3 pasta_shiori テスト状況 ✅ 解決済み

以下5テストが修正完了：

- ✅ `test_shiori_load_sets_globals`
- ✅ `test_shiori_request_calls_pasta_scene`
- ✅ `test_shiori_request_increments_counter`
- ✅ `test_shiori_unload_creates_marker`
- ✅ `test_shiori_lifecycle_lua_execution_verified`

**修正内容**: 
- `pasta_lua/pasta_scripts/pasta/`から完全なLuaモジュールセットを`pasta_shiori/tests/support/scripts/pasta/`にコピー
- `copy_fixture_to_temp()`のコピー順序を修正（サポートファイル→フィクスチャの順）

---

## 5. テストカバレッジサマリー

| クレート     | テスト数  | パス      | 失敗  | カバレッジ評価                                             |
| ------------ | --------- | --------- | ----- | ---------------------------------------------------------- |
| pasta_check  | 65        | 65        | 0     | 優秀（review-improvement-loop 3.42/3.43 で CLI 終了コード・リリース検証 34テスト追加 31→65） |
| pasta_dsl    | 239       | 239       | 0     | 優秀（cue_cmd 63テスト含む、review-improvement-loop で ParseError API・式 AST 33テスト追加） |
| pasta_core   | 105       | 105       | 0     | ⭐⭐⭐⭐⭐ 優秀（review-improvement-loop で境界回帰38テスト追加） |
| pasta_lua    | 1240      | 1240      | 0     | 優秀（cue_command_passthrough 5テスト・mocks 8テスト含む、review-improvement-loop で code_gen 直接ユニット31・enc-log-search 38・FFI 長ガード回帰2・loader-core 27＋junction 回帰1・loader-io 21＋ハードニング回帰4・runtime API 28＋log 深さゲート回帰2＋境界ペア2・sakura_script エッジケース21・debug-core 未到達経路14＋Content-Length 上限ガード回帰1・debug-dap/breakpoints 劣化経路10・scopes frameId オーバーフロー飽和回帰1・debug-hook/inspect 未到達経路10・debug-session stop_loop ルーティング/純粋判定12＋scopes 飽和回帰1・debug-source_map 未到達経路11＋stale 残留是正回帰1・debug-wiring 未到達経路13テスト追加 1240/0） |
| pasta_lsp    | 139       | 139       | 0     | ⭐⭐⭐⭐⭐ 優秀（review-improvement-loop 3.40 で var_set トークン・コメント走査ほか18テスト追加 92→110、3.41 で逆転 range ハードニング回帰＋敵対的入力コーパス2テスト追加 110→112、pasta-vscode-lua-highlight で codeBlock フェンス限定化6テスト追加 112→118、ponytail-editor-tooling で言語サーバの層とそのテストを消し WASM の解析器にした — 2026-11-03 実測 139） |
| pasta_shiori | 157       | 157       | 0     | ⭐⭐⭐⭐⭐ 優秀（ShioriTestEnv・X-Pasta-Time、review-improvement-loop 3.35/3.37 で windows.rs FFI 層・エラーパス・HGLOBAL リーク回帰・スタック安全 37 テスト追加 120→157） |
| pasta_sample_ghost | 38  | 38        | 0     | 優秀（review-improvement-loop 3.44/3.45 でスクリプト整合・画像構造ほか追加。Rust 実測 38/0） |
| pasta-vscode | 141       | 141       | 0     | ⭐⭐⭐⭐⭐ 優秀（tmGrammar 33[pasta-vscode-lua-highlight 注入着色6テスト追加 27→33]＋debugAdapterFactory 16＋sourcePresentationToggle 17＋vscodeModules 45＋e2e 30 — npm run test 実測） |
| **合計**     | **2103**  | **2103**  | **0** | **100%パス率（Rust workspace 1962＋vscode 141 — 2026-06-13 実測。Lua spec 598 件は lua_unittest_runner 経由で workspace 数値に内包）** |

---

## 6. CI/CD テスト環境

### GitHub Actions ワークフロー

| ワークフロー | ファイル                      | トリガー     | 説明                       |
| ------------ | ----------------------------- | ------------ | -------------------------- |
| Build        | `.github/workflows/build.yml` | push/PR/手動 | x86/x64/arm64 DLL ビルド・テスト |

### ビルドマトリックス

| ターゲット               | アーキテクチャ | テスト実行           | アーティファクト |
| ------------------------ | -------------- | -------------------- | ---------------- |
| `i686-pc-windows-msvc`   | x86            | ✅ `cargo test --all` | `pasta-dll-x86`  |
| `x86_64-pc-windows-msvc` | x64            | ✅ `cargo test --all` | `pasta-dll-x64`  |
| `aarch64-pc-windows-msvc` | arm64         | ❌ ビルドのみ         | `pasta-dll-arm64` |

### CI検証項目

- **YAML構文**: GitHub Actions による自動検証
- **ビルド成功**: 両アーキテクチャで pasta.dll 生成
- **テスト全パス**: x64 環境で全テスト実行
- **アーティファクト保存**: 7日間保持
- **リリースの補助スクリプト**: job `release-scripts` が `.github/scripts/release/release-scripts-test.ps1` を実行する（一時の git リポジトリで `release-notes.ps1`・`verify-tag.ps1`・定型コマンド D を動かす 9 項目。手元でも `pwsh -NoProfile -File` の 1 行で動く）（release-notes-highlights）

---

## 7. 次のステップ

### Phase 0完了 ✅

全DoD項目を達成しました：

1. ~~**優先度 High**: pasta_shiori 5テスト失敗の修正~~ ✅ 完了
2. ~~**優先度 High**: Golden Test（スナップショットテスト）整備~~ ✅ 完了（8スナップショット）
3. ~~**優先度 Medium**: 最適化レベルの文書化~~ ✅ 完了（[内部設計: トランスパイルパイプライン](https://ekicyou.github.io/pasta/internals/transpiler.html#生成時最適化)）
4. ~~**優先度 Medium**: シーンテーブル設計レビュー~~ ✅ 完了（SCENE_TABLE_REVIEW.md）

### Phase 1に向けて

- 属性フィルタリング機能の実装
- comprehensive_control_flow.pastaの文法更新
- パフォーマンスベンチマーク

### 保守・拡張

- 新規テスト追加時は本ドキュメントを更新
- 四半期ごとにテストカバレッジレビュー実施
- Phase 1以降の機能追加時は対応するテストを先に作成（Test-First）

---

**参照**:
- [SOUL.md](SOUL.md) - プロジェクトの憲法
- [.kiro/specs/completed/soul-document/gap-analysis.md](../.kiro/specs/completed/soul-document/gap-analysis.md) - ギャップ分析レポート
