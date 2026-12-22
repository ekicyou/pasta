-- lua_specs エントリーポイント
-- このファイルから各テストスイートを require して実行する
--
-- 新しいテストを追加する場合：
--   1. lua_specs/ に *_test.lua ファイルを作成
--   2. 下記の specs テーブルにモジュール名を追加

local specs = {
    "actor_word_test",                   -- actor word dictionary tests
    "store_save_test",                   -- store save table tests
    "persistence_spec",                  -- store save persistence tests
    "act_impl_call_test",                -- ACT_IMPL.call 4段階検索テスト
    "act_test",                          -- pasta.act トークンバッファリファクタリング tests
    "act_grouping_test",                 -- pasta.act グループ化機能 tests
    "sakura_builder_test",               -- pasta.shiori.sakura_builder トークン変換テスト
    -- 本物の @pasta_sakura_script を使うので mocks_test（reset で消す）より前に置く
    "line_newlines_test",                -- 行の頭の印と継ぎ目・組み立ての行の改行のテスト
    "line_end_wait_test",                -- 行末と作者の待ちの判定のテスト
    "shiori_act_test",                   -- pasta.shiori.act さくらスクリプトビルダーテスト
    "play_frame_test",                   -- pasta.play_frame 1 本の枠（頭と末尾）の SSP の形・既読スキップ・パラレルの印・口のテスト
    "play_split_test",                   -- pasta.play アクション行ごとの区切り・シーンの終わり・柱と印の持ち越し・N 行目のテスト
    "virtual_dispatcher_spec",           -- OnTalk/OnHour virtual event dispatcher tests
    "store_coroutine_test",              -- STORE.co_scene coroutine management tests
    "event_coroutine_test",              -- EVENT.fire coroutine support tests
    "virtual_dispatcher_thread_test",    -- virtual_dispatcher thread return tests
    "event_no_entry_test",               -- EVENT.no_entry thread return tests
    "second_change_thread_test",         -- OnSecondChange thread passthrough tests
    "res_ok_test",                       -- RES.ok nil/empty string handling tests
    "integration_coroutine_test",        -- E2E chain talk and error handling tests
    "act_build_early_return_test",       -- ACT:build() / SHIORI_ACT:build() 早期リターンテスト
    "global_chaintalk_call_test",        -- GLOBAL チェイントーク関数登録・L3解決テスト
    "global_chaintalk_integration_test", -- GLOBAL チェイントーク EVENT.fire 統合テスト
    "persist_spot_position_test",        -- スポット位置継続保持テスト
    "transfer_req_to_var_test",          -- transfer_req_to_var req→var展開テスト
    "act_method_fallback_test",          -- ACT_IMPL.call Level 4 actメソッドフォールバックテスト
    "act_find_scene_test",               -- ACT_IMPL.find_scene 5段階フォールバック検索テスト
    "global_fallback_integration_test",  -- GLOBAL フォールバック統合テスト & DSL+GLOBAL 優先順位テスト
    "act_find_act_handler_test",         -- ACT_IMPL.find_act_handler / find_handler フォールバック検索テスト
    "proxy_find_handler_test",           -- PROXY_IMPL.find_actor_handler / find_handler 検索テスト
    "set_property_test",                 -- ACT_IMPL.set_property テスト（TAG.arg 経由のエスケープ）
    "cue_render_test",                   -- pasta.shiori.tag タグの引数の守り・数の表記、pasta.shiori.cue_render 既定の形・省略・差し替えのテスト
    "cue_builder_test",                  -- 組み立てに cue を通しても台詞の出力・外見の記録が変わらないことのテスト
    "shell_contract_test",                -- Rust へ移す殻の約束（不正なバイト列・巻き戻しの控え・tag_at の戻り値の数・組み立てと cue の描画）の特性化テスト
    "mocks_test",                        -- lua_test.mocks install/reset/custom stub テスト
    "callback_module_test",              -- CALLBACK.try_route / sweep テスト
    "get_property_test",                 -- get_property バリデーション・タグ発行テスト
    "store_last_global_scene_test",      -- STORE.last_global_scene フィールドテスト
    "act_choice_test",                   -- act:choice / act:choice_timeout トークン蓄積テスト
    "act_init_scene_global_record_test",  -- init_scene グローバルシーン名記録テスト
    "choice_select_test",                 -- OnChoiceSelectEx 自動ルーティングハンドラテスト
    "choice_route_test",                  -- pasta.choice_route 選択肢の振り分け（失敗表記の主語・スコープ・名前の探し方）テスト
    "choice_timeout_test",                -- pasta.choice_timeout 時間切れの飛び先の記憶（控え・確定・取り出し）テスト
    "config_get_test",                    -- pasta.config PASTA_CONFIG.get テスト
    "scene_registry_test",                -- pasta.scene レジストリ・search ガード・co_exec テスト
    "word_builder_test",                  -- pasta.word ビルダー境界・resolve_value テスト
    "actor_module_test",                  -- pasta.actor キャッシュ・ビルダー・プロキシ後処理テスト
    "config_actor_init_test",             -- CONFIG.actor 由来初期化（spot 転送・name 補完）テスト
    "act_word_expr_test",                 -- pasta.act word/expr_fn 後処理・call nil ガードテスト
    "pasta_init_test",                    -- PASTA 公開 API リダイレクト・GLOBAL エイリアステスト
    "shiori_entry_test",                  -- pasta.shiori.entry 統合テスト
    "virtual_dispatcher_pause_gate_test", -- 止める門・restart_timers テスト
    "mouse_test",                         -- event.mouse 候補の名前・アクター名テスト
    "mouse_pause_test",                   -- 止めている間のつつき・撫での既定ハンドラテスト
    "auto_talk_pause_test",               -- 自動トークの停止・再開と別名のテスト
    "store_appearance_test",              -- STORE.appearance 外見状態のセッション常駐テスト
    "appearance_test",                    -- pasta.shiori.appearance タグ走査・サーフェス観測テスト
    "act_dynamic_ref_test",               -- 動的参照のキー解決・警告テスト
    "act_runtime_safety_test",            -- 生成コードが呼ぶ存在確認付き act メソッドのテスト
    "actor_proxy_act_delegation_test",    -- プロキシが呼ぶ関数の第 1 引数（置き場所で決まる）と戻り値の正規化テスト
    "act_concat_test",                    -- PASTA.str 連結の被演算子の文字列化・警告テスト
    "act_call_restore_test",              -- 途中の Call の文脈復元・失敗表記テスト
    "failure_sites_test",                 -- 実行時の失敗 14 か所の現行の挙動の特性化テスト
    "failure_test",                       -- pasta.failure 失敗の報告の唯一の出口の単体テスト
    "stop_test",                          -- pasta.shiori.stop 止まるエラーの場所の見分け・エラー文の整えテスト
    "virtual_clock_test",                 -- pasta.shiori.clock 仮想時刻のずれ・合図・読み取り・時刻と日付の表テスト
    "event_clock_hook_test",              -- EVENT.fire 入口の時計のフック（合図と返事を見せる）テスト
    "actor_style_test",                   -- pasta.shiori.actor_style 装いの出し入れ・出し直し・素通しテスト
    "scene_play_event_test",              -- co_exec_exact・co_exec_registered・既定のハンドラのテスト
    "chain_talk_interrupt_test",          -- 続きの決まり・台詞の判定・はっきり捨てる印・予約の確かめ・中断の台詞のテスト
    "external_control_event_test",        -- 外からの操作のイベントの既定のハンドラのテスト
    "reg_handler_chain_test",             -- REG:register で重ねたハンドラ（鎖）のテスト
    "recommend_menu_test",                -- おすすめメニューの組み込みと既定のハンドラのテスト
    "scene_attrs_test",                   -- SCENE.attrs・set_attrs・STORE.scene_attrs のテスト
    "scene_condition_test",               -- イベントの act の自動転記・条件漏れの扱いのテスト
    "act_exact_call_test",                -- 完全一致の Call（＞＞）の呼び方の種類を検索へ運ぶテスト
    "sys_resume_event_test",              -- OnSysResume スリープ明けのおしゃべり
    "cue_test",                           -- pasta.cue_state 覚えた値・音量・写しと置き直し、pasta.cue 定義・検査・積むことのテスト
    "baseware_test",                      -- pasta.baseware 名前と版・areka の判定・版の比べ・保存からの復元のテスト
    "pillar_test",                        -- pasta.pillar 柱の引き方・値の読み方・名前の絞り込み・登録の口のテスト
    "talk_output_characterization_test",  -- 柱を書かない辞書のトークの出力（イベント・チェイントーク・中断・近道・時報・選択肢・時間切れ）の特性化テスト
    "play_state_test",                    -- pasta.play 走り方の状態・柱からの受け取り・区切る act の印・ID・口のテスト
    "play_event_test",                    -- 1 行ずつの走り方のイベントのシーンの探し方・選ばれたシーンの続きのテスト
    "slot_vars_test",                     -- pasta.slot_vars スロット変数の見分け・写す口・戻す口・TOML に書ける写しのテスト
    "table_field_test",                   -- PASTA.field 欄の辿り方と、台詞に表を出した時の失敗の表記のテスト
    "checkpoint_test",                    -- pasta.checkpoint 控えの取り方・着いた時の取り直しと取り消し・いちばん新しい控え・捨てる口のテスト
    "slot_event_test",                    -- pasta.shiori.event.slot スロットの保存・消去・情報と予約の表のテスト
    "tag_test",                           -- pasta.shiori.tag 数の表記・引数の守り・タグ全体の現行の出力の特性化テスト
    "save_default_test",                  -- pasta.save_default 実際の既定値の表（pasta の 5 つ＋作者の表）と値の無いキーへの入れ方のテスト
    "link_test",                          -- act:link 台詞の中のリンクのトークン・失敗・出力のテスト
    -- 将来のテストスイートをここに追加
    -- "code_generator_test",
    -- "context_test",
}

print("=====================================")
print("Running Lua test suites...")
print("=====================================")

local passed = 0
local failed = 0

for _, spec_name in ipairs(specs) do
    print(string.format("\n[SUITE] %s", spec_name))
    local ok, err = pcall(function()
        require(spec_name)
    end)
    if ok then
        passed = passed + 1
        print(string.format("  ✅ %s loaded successfully", spec_name))
    else
        failed = failed + 1
        print(string.format("  ❌ %s failed: %s", spec_name, tostring(err)))
    end
end

print("\n=====================================")
print(string.format("Test suites: %d passed, %d failed", passed, failed))
print("=====================================")

if failed > 0 then
    error(string.format("%d test suite(s) failed", failed))
end
