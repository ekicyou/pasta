# ギャップ分析: scene-exact-match

- 実施日: 2026-12-06（ワークツリー `claude/kiro-start-scene-exact-match-13874d`、base `9b17cdc3`）
- 入力: `requirements.md`（未承認・生成済み）、`brief.md`、steering（`product.md`・`tech.md`・`structure.md`・`grammar.md`）
- 方法: Grep/Glob/Read によるコードベースの調査。外部依存（pest・mlua・toml）は既存の使い方の範囲で足り、Web 調査は不要と判断した。

## 1. 分析の要約

- **部品はほぼ揃っている**: 完全一致の検索（`SceneTable::resolve_scene_id_exact`・`SearchContext::search_scene_exact`・別の `SceneCacheKey`）、条件と `＆優先`・`＆重み`・`＆順番` を通す `select_from_cache`、別名の置き換え、`unmet` の区別は、全部すでに完全一致の道でも動く。足りないのは「どの入口がどの比べ方を使うか」を運ぶ仕組みと、英大文字の規則の候補の集め方だけである。
- **欠けているもの**: (1) 文法 `＞＞` と AST の印、(2) 生成コードから `act:call` へ完全一致を運ぶ道、(3) `find_act_handler` の 2・5 段目の比べ方の切り替え、(4) `[scene] match` の読み込み（pasta.dll と `pasta_check` の 2 か所）とランタイムへの配線、(5) 英大文字の続きを外す候補の集め方と、その専用の順送りの鍵、(6) `pasta_check validate` の完全一致の飛び先の検査、(7) TextMate 文法の 1 行。
- **大きな制約**: イベントの受け口（`SCENE.co_exec`）と `＞` の Call は、今は同じ `act:find_scene` → `find_handler("scene", key)` → `SCENE.search` → `SEARCH:search_scene` を通る。英大文字の規則は受け口だけに当てる（R5.6）ので、この共通の道のどこかで「イベントの探し方」を分ける必要がある。
- **英大文字の規則で壊れる既存テストは無い**（4 章）。ただし `＞＞` を構文エラーの見本に使う LSP のテスト 4 本は、エラーの桁が 3→4 に動く見込みで、直しが要る。
- **要件の事実の誤り**: 時報は `OnHour` という名前では探していない（`時報HH`→`OnHourHH`→`時報その他`→`OnHourOther` の 4 つ）。R4.4・R5.2 の `OnHour`／`＊OnHour12` の例は実装と合わない（論点 1）。

## 2. 現状の調査

### 2.1 文法・AST・コード生成

| 資産 | 場所 | 現状 |
| ---- | ---- | ---- |
| Call の印 | `crates/pasta_dsl/src/parser/grammar.pest` L38 `gt`・L52 `call_marker = _{ gt }` | 全角 `＞`・半角 `>` を受ける無音の規則 |
| Call の規則 | 同 L198-199 `call_target_expr = { expr }`・`call_scene = { call_marker ~ (id \| call_target_expr) ~ s ~ call_args? }` | `＞＞名前` は 2 つ目の `＞` が id にも式にもならず構文エラー（`bare_string_test.rs` の `double_call_marker_is_error` が確かめている） |
| Call の行 | 同 L280 `call_scene_line`・L298 `local_scene_item` | Call は行としてだけ書ける（アクション行の中には書けない） |
| AST | `crates/pasta_dsl/src/parser/ast/action.rs` L104 `CallScene { target, args, span }` | 比べ方の欄は無い |
| パーサ | `crates/pasta_dsl/src/parser/parse_action.rs` L6 `parse_call_scene` | `Rule::id`・`Rule::call_target_expr`・`Rule::call_args` を拾う |
| コード生成 | `crates/pasta_lua/src/code_gen/element_gen.rs` L188 `generate_call_scene` | 末尾は `return act:call(SCENE.__global_name__, <key>, {}, <args>)`、途中は `act:call_restore(...)`。3 つ目の `{}`（`attrs`）は今は使われていない |
| `CallScene` の構造体リテラル | `parse_action.rs` L28、`element_gen_tests.rs` L219、`scope_gen_tests.rs` L48 | 欄を足すと、この 3 か所が直しの対象（ほかは `call.target`・`call.args` を読むだけ） |

### 2.2 ランタイムの検索の道（Lua）

| 資産 | 場所 | 現状 |
| ---- | ---- | ---- |
| 5 段の検索 | `crates/pasta_lua/pasta_scripts/pasta/act.lua` L390 `find_act_handler(self, mode, key, skip_methods)` | L1 `current_scene[key]`、L2 `search_dictionary(..., scene_name)`、L3 `self[key]`、L4 `GLOBAL[key]`、L5 `search_dictionary(..., nil)`。L2 で `unmet` でも L3〜L5 へ進む |
| 2・5 段目 | 同 L361 `search_dictionary` | scene/expr は `SCENE.search(key, scene_name, act)` |
| `act:find_scene` | 同 L696 | `find_handler("scene", key)` を返すだけ（公開 API。マニュアル `lua/script-api.md` L352） |
| `act:call` | 同 L711 | `find_handler("scene", key)`、`unmet` は `SCENE_UNMET` の止まるエラー、見つからなければ `SCENE_NOT_FOUND`（表記 `＞名前`） |
| `SCENE.search` | `pasta_scripts/pasta/scene.lua` L182 | `SEARCH:search_scene(name, gsn, var, save)` の前方一致だけ |
| `SCENE.co_exec` | 同 L232 | `act:find_scene` → 関数なら `SCENE.wrap`。`unmet` は捨てる（イベントは 204） |
| `SCENE.get_exact`・`co_exec_exact` | 同 L249・L278 | 完全一致の大域・ローカル。act のメソッドと `GLOBAL` は見ない |
| アクタープロキシ | `pasta_scripts/pasta/actor.lua` L131 `PROXY_IMPL.find_handler` | `mode` をそのまま `find_act_handler` へ渡す |

### 2.3 前方一致で探す入口（イベント・選択肢・外から）

| 入口 | 場所 | 呼び方 |
| ---- | ---- | ------ |
| シーン関数フォールバック | `shiori/event/init.lua` L216 `EVENT.no_entry` | `SCENE.co_exec(act, act.req.id)` |
| OnBoot の既定 | `shiori/event/boot.lua` L18 | 同上 |
| OnSysResume の既定 | `shiori/event/sys_resume.lua` L19 | 同上 |
| 撫で・つつきの 9 段目 | `shiori/event/mouse.lua` L128 `exec_event_scene` | 同上（1〜8 段目は L120 の `co_exec_exact`） |
| 明示の `＊OnChoiceSelectEx` | `shiori/event/choice_select.lua` L28 | `SCENE.co_exec(act, "OnChoiceSelectEx")` |
| 選択 ID の飛び先 | 同 L53・L56 | `SCENE.search(choice_id, scope, act)` → `SCENE.search(choice_id, nil, act)` |
| おすすめメニューのイベント | `shiori/event/recommend.lua` L281 | 項目が無いとき `SCENE.co_exec(act, act.req.id)`（L283 の項目のシーンは完全一致） |
| OnTalk・時報 | `shiori/event/virtual_dispatcher.lua` L126 `create_scene_thread` → `SCENE.co_exec`。OnTalk は L219、時報は L178 の候補 `{ "時報"..hh, "OnHour"..hh, "時報その他", "OnHourOther" }` を順に | 時報は **`OnHour` という名前では探さない** |
| `OnPastaCallFunction` | `shiori/event/external_control.lua` L45 | `act:find_handler("scene", name)`（`＞名前` と同じ道） |
| チェイントーク中断・`OnPastaScene` | `init.lua` L183・`scene_play.lua` L110 | もともと `co_exec_exact`（範囲外） |

### 2.4 Rust の検索の部品

| 資産 | 場所 | 現状 |
| ---- | ---- | ---- |
| 順送りの鍵 | `crates/pasta_core/src/registry/scene_table.rs` L38 `SceneCacheKey { module_name, search_key, exact: bool, owning_local }` | 前方一致と完全一致は別の鍵 |
| 前方一致 | 同 L174 `resolve_scene_id_unified` → L420 `collect_scene_candidates`（`prefix_index` の範囲を `starts_with` で取る） | |
| 完全一致 | 同 L194 `resolve_scene_id_exact`（`prefix_index.get(&key)`） | ローカルは `:{module}:{name}` |
| 選び方 | 同 L288 `select_from_cache` | 条件・`＆優先`・`＆重み`・`＆順番`。**同じ鍵の並びは候補の集合が違っても使い回す**（候補の一致を確かめない）。英大文字の規則で外した並びに前方一致の鍵を使うと、外したシーンが選ばれる（R5.5 の根拠） |
| SearchContext | `crates/pasta_lua/src/search/context.rs` L138 `search_scene`・L153 `search_scene_exact`・L178 `search_scene_by(name, gsn, exact, cond)` | 別名はグローバル検索の時だけ当て、`sanitize_name` で揃える。L205 で `warn_pick_fallback` |
| シーン数 | 同 L250 `count_scene`・L256 `count_scene_exact`・L261 `count_scene_by`（完全一致は `split_registered_name` で絞る独自の実装） | `pasta_scripts/pasta/global.lua` L55-58 で `シーン数`・`シーン数完全一致` |
| Lua への公開 | 同 L458 `search_scene_lua`・L496 以降（`search_scene`・`search_scene_exact`・`count_scene`・…） | 引数は `(name, gsn?, var?, save?)` |
| 照合用の名前 | `crates/pasta_core/src/registry/scene_registry.rs` L218 `sanitize_name` | Unicode の英数字と `_` 以外を `_` に。全角の英大文字は残る |

### 2.5 設定

| 資産 | 場所 | 現状 |
| ---- | ---- | ---- |
| `[scene]` のプローブ | `crates/pasta_lua/src/loader/config/sections.rs` L312 `SceneSection { alias }`・L318 `SceneProbe` | `alias` だけ。ほかのキーは `custom_fields` に書いたとおり残り、Lua の `@pasta_config` にも渡る |
| 読み込み | `crates/pasta_lua/src/loader/config/mod.rs` L80・L116 `parse_scene_aliases` | 意味の誤りは `serde::de::Error::custom` に行番号を足して読み込みエラー |
| ランタイムへの配線 | `PastaConfig.scene_aliases` → `RuntimeConfig.scene_aliases`（`runtime/mod.rs` L141）→ `factory.rs` L58・L82 → `finalize.rs` L289・L339 `register_finalize_scene` → `search::register` | 別名表と同じ道にモードを載せられる |
| トランスパイルのキャッシュ | `loader/cache.rs` L52 `alias_fingerprint`、`loader/mod.rs` L142 | 別名表は生成コードに効くので指紋に入る。モードは生成コードに効かない設計なら指紋は不要 |
| `pasta_check` の読み込み | `crates/pasta_check/src/validate/config.rs` L155・L160 `SceneProbe`/`SceneSection`（pasta.dll と別の写し）・L165 `read_aliases` | 別名表の誤りは pasta.dll と同じ選び方で報告。`match` は無い |

### 2.6 辞書の検査とエディタ

| 資産 | 場所 | 現状 |
| ---- | ---- | ---- |
| 飛び先の検査 | `crates/pasta_check/src/validate/references.rs` L16 `check`・L102 `call_candidates`（L2→組み込み→L5）・L143 `local_candidates`・L152 `global_candidates`（どちらも `collect_scene_candidates` の前方一致） | 完全一致で候補を集める公開の部品は `SceneTable` に無い（`prefix_index` は非公開） |
| 選択肢の検査 | 同 L71-91、L171 `not_scene_choice`（`On`・`script:` で始まる飛び先は見ない） | |
| 注意の文 | `crates/pasta_check/src/validate/report.rs` L571 `call_target_missing(key)` | 文は「Call の飛び先「{key}」が…」。`＞＞` の形を示すには文か key の渡し方を変える |
| おすすめ項目の検査 | `validate/recommend.rs` L66 `check_item`（`CallTarget::Static("おすすめ項目")` を見る） | `＞＞おすすめ項目` も同じに見る（target を読むだけなので変更不要） |
| LSP の着色 | `crates/pasta_lsp/src/analysis/visit_action.rs` L233 `visit_call_scene` | span 全体を `CALL` の 1 トークンにする。`＞＞` も構文が通れば変更不要 |
| VS Code のゴースト検査 | `editors/vscode/src/ghostValidator.ts` | `pasta_check` の核を WASM で呼ぶ。R7.3 は R6 を直せば自動で揃う |
| TextMate 文法 | `editors/vscode/syntaxes/pasta.tmLanguage.json` L226-247 `call`（`^(\s*)([＞>])(...)`） | 1 つ目の `＞` だけを印にし、2 つ目は `keyword.control` の名前に入る。**pasta-recipe（`editors/recipe/src/editor.ts` L14）とマニュアル（`book/tools/highlight/highlight-html.mjs` L26）は同じファイルを読む**ので、直しは 1 か所で 3 つの着色が揃う |

## 3. 要件と資産の対応

凡例: **Missing**＝無い、**Constraint**＝既存の作りから来る制約、**Unknown**＝設計で調べる。

| 要件 | 使える資産 | ギャップ |
| ---- | ---------- | -------- |
| R1.1-1.3 `＞＞` の書き方 | `gt`・`call_scene`・`parse_call_scene` | **Missing**: 2 つ目の印を拾う名前つき規則（例 `call_exact = { gt }`）と、AST の印（`CallScene` の欄か `CallTarget` とは別の bool） |
| R1.4 途中と末尾 | `generate_call_scene` の 2 形 | **Missing**: 完全一致を生成コードで運ぶ形（3 つ目の `attrs` に印を入れる／別のメソッド名にする。論点 4） |
| R1.5-1.6 構文エラー | PEG の自然な失敗 | **Constraint**: `＞＞` だけの行のエラー位置が 1 字後ろへ動く（4.2） |
| R2.1-2.3 5 段で比べ方だけ変える | `find_act_handler`・`search_dictionary`・`search_scene_exact`（別名・ローカルの `:{module}:{name}` 込み） | **Missing**: `find_act_handler` から 2・5 段目へ比べ方を運ぶ引数。**Constraint**: `find_handler` はインスタンスで上書きでき（`act_call_restore_test.lua` L364 など）、プロキシも同じ引数の並びで受ける |
| R2.4-2.6 選び方・順送り・条件 | `select_from_cache`、`SceneCacheKey.exact`、`search_scene_where` | 足りている（完全一致の道でも迂回しない） |
| R2.7-2.8 unmet・見つからない | `act:call` の `SCENE_UNMET`/`SCENE_NOT_FOUND` | **Missing**: 表記の主語を `＞＞名前` にする（今は `"＞" .. key` 固定） |
| R2.9 モードに関係なく完全一致 | — | 設計の決め方次第（`＞＞` の道はモードを見ない） |
| R3.1-3.5 `[scene] match` | 別名表と同じ読み込み・配線の道 | **Missing**: 値の型と誤りの文、pasta.dll と `pasta_check` の両方の読み込み。**Constraint**: `pasta_check` は別の写しで読むので、共通の部品（`pasta_core` に置く `SceneAliasTable` と同じやり方）が無いと文がずれる。**Unknown**: `[scene.alias]` の後ろに `match = ...` を書くと TOML では `scene.alias.match` になり、別名表の型の誤りとして出る（4.4） |
| R4.1-4.2 `＞`・`OnPastaCallFunction` | 両方とも `find_handler("scene", …)` | モードを SearchContext に持たせれば、どちらも自動で揃う（方式 A）。Lua で持つなら 2 か所に分岐 |
| R4.3 イベントの受け口 | 2.3 の 7 か所。うち 6 か所は `SCENE.co_exec` | **Missing**: 受け口だけの比べ方（モードが exact なら完全一致、prefix なら英大文字の規則つき前方一致）。**Constraint**: `act:find_scene` は公開 API で「`find_handler("scene", key)` と同じ」と約束している（論点 3） |
| R4.4 OnTalk・時報 | `create_scene_thread` → `co_exec` | **事実の誤り**: 時報は `OnHour` で探さない（論点 1） |
| R4.5 選択肢 | `choice_select.lua` L53・L56 の `SCENE.search` | モードを SearchContext に持たせれば自動。英大文字の規則は当てない（R5.6） |
| R4.6 `シーン数` | `count_scene_by` | **Missing**: モードで `count_scene` を完全一致に切り替える。完全一致の数え方は `resolve_scene_id_exact` と別の独自実装なので、共通化の余地あり |
| R4.7-4.9 単語・既存の完全一致・条件 | — | 変更なし（`search_word`・`co_exec_exact` を触らなければ満たす） |
| R5.1-5.3 英大文字の規則 | `collect_scene_candidates` の範囲走査 | **Missing**: 照合用の名前のキー `k` について `k[prefix.len()..]` の 1 文字目が `A`〜`Z` のものを除く集め方 |
| R5.4 外した後に 0 件 | `SceneTableError::SceneNotFound` | 集める段で外せば自然に「見つからない」になる。**Constraint**: 条件の述語（`CondFn`）に混ぜると `NoMatchingScene`＝`unmet` になる（brief の指摘どおり、混ぜない）。なおイベントの道（`co_exec`）は今も `unmet` を捨てて 204 にするので、イベント側の実害は無い |
| R5.5 外したシーンを選ばない | `SceneCacheKey` | **Missing**: 外した並び専用の鍵（`exact: bool` を 3 値にする等）。**Unknown**: 外すものが無い名前でも別の鍵にすると、`＞会話` と OnTalk の順送りが今は共有なのに別々になる（論点 6） |
| R5.6-5.8 当てない所 | — | 受け口だけに当てる設計なら満たす |
| R6.1-6.6 検査 | `references.rs`・`config.rs`・`report.rs` | **Missing**: 完全一致の候補を集める公開の部品、`＞＞` の印を見る分岐、モードの読み込み、`＞＞名前` の形の文 |
| R7.1-7.3 着色・診断 | TextMate 文法 1 本、LSP の `CALL` トークン、WASM の検査 | **Missing**: TextMate の `([＞>])` → `([＞>]{1,2})` 相当と、`editors/vscode/src/test/tmGrammar.test.ts`・`book/tools/highlight` のテスト |
| R8.1-8.5 マニュアル・スキル・破壊的変更 | `book/src/grammar/call-jump.md`（「前方一致によるターゲット解決」L93・「スコープ解決アルゴリズム」L158・「シーン名の別名」L364・「シーン数」L784）、`reference/pasta-toml.md` L711、`lua/shiori-events.md` L1264（と L54 の `SCENE.co_exec`）、`gen-skill-refs.mjs` | **Missing**: 本文。ほかに触れる候補: `grammar/markers.md`（印の表）、`lua/modules/pasta-search.md`（`search_scene` の挙動がモードで変わるなら）、`lua/script-api.md`（`find_scene`・`call`）、`internals/registry-search.md`・`internals/execution-model.md` L190、`debug/validate.md`、steering `grammar.md` の印の表。破壊的変更の記録は件名の `!` で `.github/scripts/release/release-notes.ps1` L104 が「⚠️ 動きが変わる変更」に振り分ける（仕組みは既にある） |
| R9.1-9.5 今の動きを保つ | — | 方式の選び方次第（R9.3 は論点 6 と関わる） |

## 4. リスクの調査: 英大文字の規則で壊れる既存テスト

### 4.1 方法と結果

- テスト・フィクスチャ・マニュアルに出る `＊On…` のシーン名 175 種を集め、「片方がもう片方の前に一致し、続きの 1 文字目が `A`〜`Z`」の組を全部出した（`OnTest`→`OnTestSpeak` など 46 組）。
- 次に、テストのファイルごと（`pasta_shiori` は読むフィクスチャのフォルダの `.pasta` も合わせて）に、**発火するイベント ID**（`"OnX"`・`'OnX'`・`ID: OnX`）と**同じ辞書にあるシーン名**を突き合わせた。
- 当たったのは `crates/pasta_lua/tests/scene_pillar_e2e_test.rs` の `OnTest`→`OnTestSpeak` の 1 組だけで、**別の辞書の定数**だった（`＊OnTestSpeak` は `DIC_INTERRUPT` L151、`＊OnTest` は `DIC_WEATHER` L161・`DIC_PLAIN` L176。`OnTest` を発火する `dictionary_without_pillar_names_is_unchanged` L503-515 は後の 2 つだけを読む）。同じ辞書で衝突する組は無い。
- 依頼にあった `OnUnregCloseCallPlain` などの組（`crates/pasta_shiori/tests/fixtures/actor_proxy_act_delegation/dic/act_delegation.pasta`）は、`actor_proxy_act_delegation_e2e_test.rs` が全部フルネームで発火し、ほかのシーン名の前に一致する ID を発火しない。`OnClose` を発火するテスト（`tests/search/scene_search_test.rs` L449、`tests/shiori/event_dispatch_test.rs` L348、`tests/shiori/event_handler_test.rs` L295）は、`＊OnClose…` を持つ辞書を読まない。
- 時報（`OnHour15`）・OnTalk の辞書に英大文字の続きは無い（`scene_condition_e2e_test.rs` は `＊OnHour15` だけ）。
- `scene_alias_search_test.rs` L380-409 は `＞会話` の前方一致で `＊OnTalk朝` を拾うことを確かめるが、`＞` の Call で、続きは英大文字でもない（R5.6・R9.1 で変わらない）。
- サンプルゴースト・マニュアルの例の名前に、実在のイベントの英大文字の続き（`OnMouseClickEx` 型）は無い。

**結論**: 英大文字の規則（R5）で期待が変わる既存テストは見つからない。

### 4.2 規則とは別に、直しが要る見込みのテスト

| ファイル | テスト | 理由 |
| -------- | ------ | ---- |
| `crates/pasta_lsp/tests/diagnostics_test.rs` | `test_requirement_1_2_five_lines`（L29）・`test_crlf`（L35）・`test_last_line`（L52）・`test_last_line_without_newline`（L57） | `＞＞` だけの行を構文エラーの見本にし、位置（桁 3）と文（`expected id or call_target_expr`、L26）を確かめている。`＞＞` が正しい印になると、失敗の位置は 2 つ目の `＞` の後ろ（桁 4）へ動く見込み。文は同じ見込み。`test_matches_validate_ghost_syntax_finding`（L113-）は検査と LSP の一致を見るので、両方が同じに動けば通る |
| `crates/pasta_dsl/tests/bare_string_test.rs` L126 `double_call_marker_is_error` | — | `＞＞` だけはなお誤り（R1.5）なので通る。名前は実態に合わなくなる |
| `crates/pasta_check/tests/validate_parity_test.rs` L534 | `＊\n  ＞＞＞\n` を構文エラーの見本に使う | R1.6 で誤りのままなので通る見込み |
| `act_find_act_handler_test.lua` L27・`act_dynamic_ref_test.lua` L175・`chain_talk_interrupt_test.lua` L100 などの `@pasta_search` の差し替え、`SCENE.search` の差し替え（`act_find_scene_test.lua`・`choice_select_test.lua` など 16 ファイル） | — | 差し替えは `search_scene` と `SCENE.search(key, scope, attrs)` の形を前提にする。**新しいメソッド名**（`search_event_scene` など）へ回すと、差し替えに無いメソッドを呼んで落ちる。**末尾に引数を足す**形なら差し替えはそのまま動く（方式の選び方に効く） |

## 5. 実装のアプローチ

### 方式 A: モードを Rust の SearchContext に持たせ、入口は「種類」だけを渡す（既存を広げる）

- `[scene] match` を `pasta_core` の小さな型（例: `SceneMatchMode { Prefix, Exact }` と、書いた値から作る関数と誤りの型）で読み、pasta.dll（`loader/config`）と `pasta_check`（`validate/config.rs`）の両方から使う。別名表と同じ道（`RuntimeConfig` → `finalize` → `search::register`）で SearchContext に渡す。
- SearchContext の検索に「呼び方の種類」を 1 つ足す（`＞` の Call／`＞＞`／イベントの受け口）。実際の比べ方は SearchContext が決める: Call はモードどおり、`＞＞` はいつも完全一致、受け口はモードが exact なら完全一致・prefix なら英大文字の規則つき前方一致。`count_scene` もモードに従う。
- Lua の側は種類を運ぶだけ: `find_act_handler` に種類（例: mode の値 `"scene_exact"`／`"scene_event"` か、末尾の引数）を足し、`search_dictionary` → `SCENE.search(key, scope, act, kind)` → `SEARCH:search_scene(name, gsn, var, save, kind)`。`act:call` は生成コードの印を見て種類を選ぶ。`SCENE.co_exec` は受け口の種類で探す。
- `SceneTable`: 英大文字の規則の集め方（`collect_scene_candidates` に除外の判定を足した版）と、鍵の 3 値目。完全一致の候補を集める公開の部品を足せば、`count_scene_by` と `pasta_check` の両方がそれを使える。
- ✅ `＞`・選択肢・`OnPastaCallFunction`・`シーン数`・ユーザーの Lua の `SEARCH:search_scene` が 1 か所の切り替えで揃う（「ある所だけ前方一致が残る」が起きにくい）。生成コードはモードに依らず、キャッシュの指紋も要らない
- ✅ 末尾の引数で運べば、既存の Lua のテストの差し替えは動き続ける
- ❌ 公開の `SEARCH:search_scene` の意味がモードで変わる（マニュアル `pasta-search.md` に書き足しが要る。論点 5）
- ❌ Rust と Lua の境（`SceneSearchArgs`）を広げる

### 方式 B: モードを Lua で読み、入口ごとに `search_scene`／`search_scene_exact` を選ぶ（新しい分岐を入口に置く）

- `@pasta_config` の `scene.match`（`custom_fields` に書いたとおり残る）を Lua で読み、`act.lua`・`choice_select.lua`・`virtual_dispatcher.lua`・`external_control.lua`・`global.lua` などで、前方一致と完全一致の関数を選び分ける。英大文字の規則だけは Rust に新しいメソッドが要る。
- ✅ Rust の変更が小さい（英大文字の規則と設定の検査だけ）
- ❌ 入口が 8 か所以上に散り、新しい入口を足すたびに忘れる余地がある（R4 の目的「全部が完全一致」に反しやすい）
- ❌ 値の検査は Rust で要るので、モードを 2 か所（Rust と Lua）で解釈する
- ❌ 新しいメソッド名を呼ぶので、既存のテストの差し替えに手が入る

### 方式 C: 組み合わせ

- モードの解釈と英大文字の規則は Rust（方式 A）、`＞＞` の印は生成コードから Lua の `act:call` が受けて種類に直し、受け口は `SCENE.co_exec` の中で種類を決める（`act:find_scene` の約束は変えない）。
- `pasta_check` は `SceneTable` の公開の部品（前方一致・完全一致・英大文字の規則の 3 つの集め方）を使い、モードは `pasta_core` の共通の型で読む。
- ✅ 方式 A の揃いやすさを保ちつつ、公開 API（`find_scene`）の約束を変えない
- ❌ 種類の名前と、どこで種類を決めるかの線引きを設計で決める必要がある

## 6. 工数とリスク

- **工数: M（3〜7 日）**。部品の大半はあり、新しい計算は英大文字の規則の集め方 1 つ。ただし文法・生成・Lua の検索の道・Rust の検索・設定 2 か所・検査・TextMate・マニュアル 3 章以上と横に広い。brief の見込み（9〜11 タスク）と合う。
- **リスク: 中**。検索の道はすべての Call とイベントが通る中心で、順送りの鍵の扱い（論点 6）を誤ると、選ばれる順が黙って変わる。テストの差し替えの形（4.2）にも気を付ける必要がある。新しい技術や外部連携は無い。

## 7. 設計への申し送り

### 推奨の向き（決定ではない）

- 方式 C（モードと英大文字の規則は Rust の SearchContext、Lua は種類を運ぶだけ、`find_scene` の約束は変えない）が、R4 の「全部が完全一致」と R5.6 の「`＞` の側に当てない」を一番少ない分岐で満たしやすい。
- 生成コードの完全一致の印は、brief の 2026-12-05 の再測定どおり 3 つ目の引数 `attrs`（今は未使用で `{}` を渡す）で運べば、`act:call`・`act:call_restore` の引数の並びを変えずに済む。
- 英大文字の規則は候補を集める段で外し、条件の述語に混ぜない。外した並びには専用の鍵を使う。

### 設計で調べること（Research Needed）

1. PEG で `call_scene` に名前つきの 2 つ目の印を足したときの、`＞＞` だけの行の失敗位置と文（4.2 のテストの直し方を決める）。2 つの印の間の空白（`＞ ＞名前`）をどう読むか。
2. `find_handler` の引数の足し方: mode の値を増やす（`"scene_exact"` など）か、末尾に種類を足すか。`PROXY_IMPL.find_handler`（`actor.lua` L131）と `find_actor_handler`、インスタンスの差し替え（`act_call_restore_test.lua` L364）との互換。
3. `SceneCacheKey` の 3 値目の入れ方と、外すものが無いときに前方一致の鍵を共有するか（論点 6）。候補の集合は読み込みの後に変わらないので、「外すものが無ければ前方一致の鍵」は名前ごとに常に同じ結果になり、安全に共有できる見込み。
4. `[scene]` の TOML の書き方の落とし穴（`[scene.alias]` の後ろに書いた `match` は `scene.alias.match` になる）を、誤りの文で分かるようにするか、マニュアルで先に示すか。
5. `pasta_check` の文 `call_target_missing` に `＞＞` の形を出す方法（key の前に印を付けて渡すか、文の関数を分けるか）と、モードが exact のときの `call-order-mixed` の候補（完全一致の候補で数える）。
6. `SceneTable` に完全一致の候補を集める公開の部品を足し、`count_scene_by` の独自の絞り込み（`split_registered_name`）をそれに寄せられるか。

## 8. 要件ディスカッションへの論点

1. **時報の探し方の事実の誤り（R4.4・R5.1・R5.2）**: 時報は `時報HH`→`OnHourHH`→`時報その他`→`OnHourOther` を順に探し、`OnHour` という名前では探さない（`virtual_dispatcher.lua` L178）。完全一致のモードでは各候補の名前と完全一致にし（`＊時報12朝` は `時報12` の候補にならない）、既定のモードの英大文字の規則も各候補の名前で当てる（`＊OnHour12Am` が外れる、`＊時報12_朝` は残る）、と書き直すのがよいか。R5.2 の例「`OnHour` の `＊OnHour12`」は、実装に無い探し方なので外すか置き換える。
2. **英大文字の規則の当て先に日本語の名前を含むか**: 時報の `時報HH`・`時報その他` はイベント ID ではないが、同じ `SCENE.co_exec` を通る。受け口の名前が何であっても受け口の探し方として規則を当てる（`＊時報その他Morning` も外れる）か、`On` で始まる名前だけに当てるか。前者が単純で、実害は見当たらない。
3. **`SCENE.co_exec` と `act:find_scene` の意味**: マニュアルは「`SCENE.co_exec(act, 名前)` はシーン関数フォールバックと同じ探し方」（`shiori-events.md` L54）と「`act:find_scene` は `find_handler("scene", key)` と同じ」（`script-api.md` L358）を約束している。英大文字の規則とモードを `co_exec` に当てる（作者が REG から `SCENE.co_exec(act, "なでられ")` を呼んだときも受け口と同じ探し方になる）か、`find_scene` に当てるか。`find_scene` は `＞` の側の約束なので、`co_exec` に当てる方が約束の文面を守りやすい。
4. **`＞＞` の印を生成コードでどう運ぶか**: `act:call` の 3 つ目の引数（今は未使用の `attrs`、生成は `{}`）に印を入れるか、新しいメソッド（`act:call_exact`・`act:call_restore_exact`）にするか。前者は引数の並びが変わらず、Lua から書く人も `act:call(nil, "名前", {exact = true})` のように使える。後者は名前で分かるが、公開 API が 2 つ増える。
5. **完全一致のモードで Lua の公開の検索を変えるか**: `SEARCH:search_scene`（`@pasta_search`）・`SCENE.search`・`act:call` を Lua から直接呼んだとき、モードが exact なら完全一致にするか。R4 の目的（辞書から書いた名前で探す所が全部完全一致）からは揃える方が自然だが、要件は Lua の API に触れていない。揃えないなら、`＞` の道だけでモードを見る必要がある。
6. **イベントと `＞` の順送りの共有（R5.5・R9.3）**: 今は OnTalk のイベントと `＞会話`（`＞OnTalk`）が同じ前方一致の順送りを共有している。英大文字の規則の道に別の鍵を使うと、外すシーンが無い名前でも順送りが別々になり、選ばれる順が今と変わる（R9.3「英大文字の続きを外すことのほかは今と同じ」に触れる）。外すものが無い名前では前方一致の鍵を共有する（候補は読み込み後に変わらないので安全）案と、いつも別の鍵にする単純な案のどちらにするか。
7. **`＞＞` の失敗表記の主語（R2.8）**: 見つからないときの `【シーンが見つからない：＞＞名前】`、条件漏れの `【条件に合うシーンが無い：＞＞名前（＊…）】` と、ログの警告の文（`act:call - handler not found: …`）にも完全一致だと分かる印を付けるか。モードが exact のときの `＞名前` の表記は `＞` のままでよいか。
8. **`OnChoiceSelect` の例の追加**: SSP は `OnChoiceSelectEx` に応答が無いと `OnChoiceSelect` を送る。今は `OnChoiceSelect` のフォールバックが `＊OnChoiceSelectEx` を前方一致で拾える。英大文字の規則でこれが無くなることを、マニュアルの外れる例に入れるか（R8.3）。
9. **`[scene] match` の書き方の落とし穴**: `[scene.alias]` の見出しの後ろに `match = "exact"` を書くと、TOML では別名表の行（`scene.alias.match`）になり、別名表の型の誤りとして読み込みに失敗する。R3.3 の誤りの文でこの場合を言い当てるか、マニュアルの書き方の例（`[scene]` を先に書く）で済ませるか。
10. **`pasta_check` で `＞＞` の飛び先が L3/L4 の組み込みの名前に当たるとき**: R6.2 は「組み込みの名前にあれば注意しない」。組み込みの一覧（`validate/builtins.rs`）は `＞` と同じでよいか（`＞＞チェイントーク` を許す）。今の要件どおりなら追加の作業は無い。

## 9. 要件ディスカッションでの振り分け（2026-12-06）

- **要件へ反映済み（自明な修正）**: 論点 1（時報は 4 つの名前それぞれで比べる。R4.4・R5.1・R5.2）、論点 7（条件漏れの表記も `＞＞名前`、完全一致のモードの `＞` は `＞` の表記のまま。R2.7・R2.8）、論点 8（`OnChoiceSelect` が `＊OnChoiceSelectEx` を拾わなくなる例。R5.1・R8.3）。論点 10 は R6.2 のとおりで作業なし。
- **設計フェーズで決める（`/kiro-design`）**:
  - 論点 3 の実装の置き場所（規則とモードを `SCENE.co_exec` の道に置くか、SearchContext の種類で運ぶか）。何に当てるかは要件ディスカッションで決める。
  - 論点 4（`＞＞` の印を `attrs` で運ぶか、新しいメソッドか）。
  - 論点 6（受け口と `＞` の順送りの鍵。R9.3「外すことのほかは今と同じ」と R5.5 を両方満たす形。外すものが無い名前では前方一致の鍵を共有する案が有力）。
  - 論点 9（`[scene.alias]` の後ろの `match` の落とし穴を、誤りの文で言い当てるかマニュアルで先に示すか）。
  - 7 章の「設計で調べること」1〜6。

## 10. 設計フェーズの調査と決定（2026-12-06・`/kiro-design`）

### Summary
- **Feature**: `scene-exact-match`
- **Discovery Scope**: Extension（既存の検索の道・設定の配線・検査を広げる。新しい外部依存なし。light discovery）
- **参照したもの**: `kiro-spec-design` の rules（design-principles・design-discovery-light・design-synthesis・design-review-gate）、テンプレート（design・research）、steering（`grammar.md` ほか）、上の 1〜9 章。外部の Web 調査は不要（pest・mlua・toml は既存の使い方の範囲）。
- **Key Findings**:
  - 受け口 7 か所と OnTalk・時報は全部 `SCENE.co_exec` を通るので、`co_exec` の 1 か所で「受け口の探し方」に切り替えられる。`act:find_scene` の約束は変えずに済む。
  - Lua の検索の道は、末尾に引数（`how`）を足すだけで種類を運べる。既存のテストの差し替え（`find_handler`・`SCENE.search`・`@pasta_search`）は余分な引数を無視するので動き続ける。例外は `scene_registry_test.lua` の `SCENE.co_exec` の差し替え（act の `find_scene` を差し替えている）だけ。
  - PEG の失敗の位置は実験で確かめた（下の Research Log）。

### Research Log

#### `＞＞` の文法と失敗の位置（7 章の 1）
- **Context**: LSP の診断テスト 4 本が `＞＞` だけの行を誤りの見本にし、桁と文を確かめている。
- **方法**: 一時的に `grammar.pest` を `call_exact_marker = { gt ~ gt }`・`call_scene = { (call_exact_marker | call_marker) ~ (id | call_target_expr) ~ s ~ call_args? }` に変え、`pasta_dsl` で解析して戻した（作業ツリーは元のまま）。
- **Findings**: `  ＞＞` と `  ＞＞＞` は 2:4→2:5（文は同じ `expected id or call_target_expr`）。`  ＞` と `  ＞ ＞名前` は 2:4 のまま同じ文。`＞＞名前`・`>>名前`・`＞>名前`・`＞＞「季節」＆＄月`・`＞＞紹介（「ぱすた」、3）` は通る。
- **Implications**: `diagnostics_test.rs` の 4 本は桁 3→4（0 始まり）に直すだけ。`call_exact_marker` を `gt?` のような省略可能の印にすると、`＞` だけの行の文に規則名が混ざるので、2 つの印をまとめた規則と順序つきの選択にする。

#### `find_handler` の引数の足し方（7 章の 2）
- **Findings**: `find_handler` をインスタンスで差し替えるテストは `function(self, mode, key, ...)`・`function(_, _, key)` の形で、末尾の引数を足しても動く。`PROXY_IMPL.find_handler` と `find_actor_handler` は `mode ~= "word"` なら何もしないので、`how` は act へそのまま渡すだけでよい。mode の値を増やす（`"scene_exact"`）と `find_actor_handler` や `search_dictionary` の `mode` の分岐に手が入るので採らない。

#### 順送りの鍵（7 章の 3・論点 6）
- **Findings**: `select_from_cache` は同じ鍵なら候補の一致を確かめない。候補の集合は読み込みの後に変わらないので、「除くものが無ければ前方一致の鍵、除いたら別の鍵」は名前ごとに常に同じ鍵になり、候補のずれは起きない。
- **Implications**: 9.3（外すことのほかは今と同じ。`＞会話` と OnTalk の順送りの共有を含む）と 5.5 を両方満たす。`SceneCacheKey.exact: bool` を `how: SceneMatch` に置き換える。テストは `SceneTable` の構造体リテラルで `cache: HashMap::new()` を書くだけなので、鍵の型の変更で直しは要らない。

#### TOML の落とし穴（7 章の 4・論点 9）
- **Findings**: `[scene.alias]` の後ろの `match = "exact"` は `scene.alias.match` になり、今の別名表のプローブ（`Vec<Spanned<String>>`）の型の誤りで読み込みが止まる。黙って前方一致になることは無い。
- **Implications**: 誤りの文で言い当てるには別名表のプローブの型を変える必要があり、変更が大きい。マニュアルの例を `[scene]` の `match` → `[scene.alias]` の順で示すのを推奨として、OPEN QUESTION に残す。

#### `pasta_check` の文と候補（7 章の 5・6）
- **Findings**: `call_target_missing(key)` の文は「Call の飛び先「{key}」」。`call-order-mixed` は候補の ID の並びだけを見るので、候補を比べ方で集め直せばそのまま使える。完全一致の候補を集める公開の部品は無い（`prefix_index` は非公開）。`count_scene_by` の完全一致は `split_registered_name` の独自の絞り込みで、`prefix_index.get(key)` と同じ結果になる。
- **Implications**: `SceneTable::collect_candidates_by(module, key, SceneMatch)` を公開し、`pasta_check` と `count_scene_by` の両方がそれを使う。文は `call_target_missing(key, exact)` で `＞＞{key}` を出す。

#### 設定の配線
- **Findings**: 別名表は `RuntimeConfig.scene_aliases` → VM の初期化の `search::register` と `register_finalize_scene` のクロージャの 2 か所へ渡る。`finalize_scene` は `SearchContext` を作り直すので、モードも同じ 2 か所へ渡さないと、`finalize_scene` の後にモードが失われる。
- **Implications**: `search::loader`・`search::register`・`finalize_scene_impl`・`register_finalize_scene` にモードの引数を足す（テストの呼び出しは機械的な直し）。`TranspilerConfig` とキャッシュの指紋は変えない。

#### `＠関数（）` の L2/L5
- **Findings**: `call_expr`（`＠関数（）`）は `find_handler("expr", key, skip_methods)` で、L2/L5 は `SCENE.search` を通る。`how` を渡さなければモードどおりになる。
- **Implications**: 4.10（Lua の前方一致の検索もモードに従う）の帰結として完全一致のモードで完全一致になる。要件は単語 `＠` だけを外しているので、関数の呼び出しの扱いを OPEN QUESTION に残す。

### Architecture Pattern Evaluation

| Option | Description | Strengths | Risks / Limitations | Notes |
|--------|-------------|-----------|---------------------|-------|
| A | モードと比べ方を Rust、Lua は種類を運ぶ（`find_scene` にも当てる） | 1 か所で揃う | `find_scene` の約束が変わる | — |
| B | Lua でモードを読み、入口ごとに関数を選ぶ | Rust の変更が小さい | 入口が 8 か所以上に散る、モードの解釈が 2 か所 | 不採用 |
| C | A のうち受け口の種類は `SCENE.co_exec` で決め、`find_scene` の約束は変えない | 揃いやすさと公開 API の約束の両立 | 種類の名前を公開の引数にする | **採用** |

### Design Decisions

#### Decision: 比べ方の決定を `SearchContext::scene_match` の 1 か所に置く
- **Context**: 4 の「全部が完全一致」と 5.6 の「`＞` の側に当てない」を、入口を足すたびに忘れない形で満たす。
- **Selected Approach**: Lua は `how`（`nil`・`"exact"`・`"event"`）を運ぶだけ。`SearchContext` がモードと合わせて `SceneMatch` を決める。
- **Trade-offs**: `SEARCH:search_scene` の意味がモードで変わる（4.10 で決めたとおり）。`"event"` を公開の引数の値にする（OPEN QUESTION 2）。

#### Decision: `＞＞` は `attrs.exact` で運ぶ（論点 4）
- **Alternatives**: (1) 3 つ目の引数 `attrs` に `{exact = true}`、(2) 新しいメソッド `act:call_exact`・`act:call_restore_exact`。
- **Selected Approach**: (1)。`attrs` は今は未使用で生成は `{}` を渡しているので、引数の並びが変わらず、`act:call_restore` は `attrs` をそのまま `act:call` へ渡すので変更が要らない。Lua から書く作者も `act:call(nil, "名前", {exact = true})` と書ける。
- **Trade-offs**: 名前で完全一致だと分からない。公開 API は増えない（OPEN QUESTION 1）。

#### Decision: 英大文字の規則は候補を集める段で外し、外したときだけ別の鍵
- **Rationale**: 条件の述語に混ぜると `unmet` になり、Call の道では止まるエラーになる（brief の指摘）。鍵の共有は上の Research Log のとおり安全。

#### Decision: 汎化（synthesis）
- **Generalization**: 3 つの比べ方を `SceneMatch` 1 つの値にし、候補の集め方・鍵・`pasta_check`・数え方が同じ値を使う。既存の `resolve_scene_id_unified`・`resolve_scene_id_exact`・`collect_scene_candidates` は委ねる形で残し、呼び出し元を変えない。
- **Build vs Adopt**: すべて既存の部品（`select_from_cache`・別名表・条件の述語・失敗表記・`WrittenValue`）を使う。新しい依存は無い。
- **Simplification**: 「呼び方の種類」を Rust の型にしない（Lua の文字列を `scene_match` で直接 `SceneMatch` に直す）。モード（2 値・設定の型と文言）と比べ方（3 値・検索の型）だけを型にする。生成コードはモードに依らないので、キャッシュの指紋に手を入れない。

### Risks & Mitigations
- 鍵の規則を崩すと、外したシーンや今の順送りが黙って変わる — `SceneTable` の単体テストで交互の呼び出しを固定し、既存のテストを無修正で通す。
- `SCENE.co_exec` を変えると、受け口の全部が同時に変わる — 既定のモードで外すものが無い名前は今と同じ鍵・同じ候補になることを e2e で確かめる。
- 並走する spec（`cue-command-runtime`・`choice-condition-timeout`・`scene-stage-attributes`）とファイルが重なる — 同じウェーブに置かない。
- `SEARCH:search_scene` の意味がモードで変わる — マニュアル `pasta-search.md` に書く。

### OPEN QUESTIONS（設計ディスカッションへ）
1. `＞＞` の運び方: `attrs` の `{exact = true}`（仮定）か、新しいメソッドか。
2. 公開の引数の値 `"event"`（`SEARCH:search_scene` の 5 つ目・`SCENE.search` の 4 つ目）をマニュアルに載せるか（仮定: 載せる）。
3. 完全一致のモードで `＠関数（）` のシーンへの L2/L5 も完全一致にするか（仮定: する。4.10 の帰結）。
4. `[scene.alias]` の後ろの `match` の落とし穴を、マニュアルの例の順だけで知らせるか（仮定: マニュアルだけ。今も読み込みエラーで止まる）。
5. `pasta_check` の文の形「Call の飛び先「＞＞名前」」でよいか（仮定: よい）。
6. `config-scene-match` を、飛び先の検査を省く理由「設定」に入れるか（仮定: 入れる。別名表の誤りと同じ）。

### 設計ディスカッションでの決着（2026-12-07）
- 1 は `attrs` の `{exact = true}` で確定。新しいメソッドは公開の関数と説明・差し替えが倍になるので採らない。
- 2 は `nil`／`"exact"`／`"event"` の 3 つとも公開で確定。`"event"` は「イベントの受け口と同じ探し方」と定義する。
- 3〜6 は仮定どおり、自明として閉じた（design.md の Open Questions / Risks）。
