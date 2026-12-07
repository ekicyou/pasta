# 設計書: choice-condition-timeout

## Overview

**Purpose**: 選択肢の行に、シーンの宣言と同じ形の条件とフラグを書けるようにし、条件を満たさない選択肢をバルーンに出さない。`！select（ミリ秒、飛び先）` の 2 つ目の引数で時間切れの飛び先を書けるようにし、`OnChoiceTimeout` の既定の受け口がそのシーンを走らせる。`！select` と Lua の `act:choice_timeout` の時間はミリ秒に替える（破壊的変更）。

**Users**: pasta でゴーストを書く作者（ノベルゲームの作者、「ぱすた開発」・「emo2 開発」のゴースト）。分岐を Lua も if も使わずに台本の側で書く。

**Impact**: 文法（`choice_line`）・構文木（`ChoiceNode`）・パーサー（選択肢の行と `！select` の行）・生成（`generate_choice`・`generate_choice_timeout`）・Lua の実行時（`act:choice`・`act:choice_timeout`・組み立て・振り分け・新しい既定の受け口）・条件の評価の口（`scene_cond.rs`）・検査・LSP・VSCode の文法定義・見本・入門・マニュアル・ステアリングを変える。`！select` の数の意味だけが今のゴーストで変わる。

### Goals

- 選択肢の行の条件を、シーンの条件と同じ比べ方（Rust の 1 か所）で評価し、外れた選択肢を「書かなかったとき」と同じ出力にする。
- 時間切れの飛び先を、選択肢が選ばれたときと同じ関数で探して走らせる。SSP の確かめていない動き（Reference0 の中身・選択肢の無いスクリプトの時間切れ）に頼らない。
- ミリ秒化のほかに、条件も飛び先も書いていない辞書の出力と生成を変えない。

### Non-Goals

- 走り方（`＆再生モード`）・演劇の間の再生位置・進める・出し直し（`novel-talk-flow`）。
- 着いたときの柱（`scene-stage-attributes`）、ト書きを流すこと（`cue-command-runtime`）。
- 選択肢の出し方（改行・並べ方）、選ばれた後の探す順・条件漏れの扱いの変更。
- 小さい数の `！select` を知らせる検査。`pasta.toml` のトークの間隔の単位。
- Reference0 との突き合わせ（SSP の動きを確かめた後の別の話）。
- `act:choice` の第 3 引数（条件の項目）を作者向けの Lua API にすること。

## Boundary Commitments

### This Spec Owns

- 選択肢の行の条件とフラグの文法・構文木の欄・宣言を拒む構文エラーの文。
- `！select` の 2 つ目の引数の意味（時間切れの飛び先）と、名前でない物を拒む構文エラー。
- 選択肢の条件の評価の口（`@pasta_search` の `choice_conds_met`）と、そのログ（trace・warn）の形。
- 外した選択肢の扱い（積まない・出力ごとの「全部外れた」判定と失敗表記）。
- `choice_timeout` トークンの形（`ms`・`target`・`scope`）と、ミリ秒の組み立て（0 へ向けた切り捨て）。
- 選択肢の振り分けの関数 `CHOICE_ROUTE.route`（`OnChoiceSelectEx` から取り出し、`OnChoiceTimeout` と共有する）。
- 時間切れの飛び先の記憶（`pasta.choice_timeout`・`STORE.choice_timeout`）と、その控え・確定・取り出しの規則。
- `OnChoiceTimeout` の既定の受け口（`REG.OnChoiceTimeout`）。
- 検査の報告 `choice-timeout-target-missing` と、選択肢の行の条件の `cond-var-unassigned`、選択肢と時間切れの飛び先の一致テスト。
- 上の書き方に合わせた LSP・VSCode の色付け、見本・入門・マニュアル・文法ステアリングの記述、スキル references の再生成。

### Out of Boundary

- シーンの宣言の条件の意味（`scene-condition-attributes` が決めた規則を使うだけで変えない）。
- 選択肢の改行・並べ方・行の閉じ方・台詞の数え方の規則（`choice-line-layout`・`line-end-wait`）。
- 選ばれた後の探し方の規則そのもの（ローカル → グローバル、モード、条件漏れの扱い。関数へ移すが規則は変えない）。
- `＆再生モード`・演劇の間の分岐の扱い（`novel-talk-flow`）。アンカーの振り分け（`scene-anchor-link`。`CHOICE_ROUTE.route` を使ってよいが、この spec は呼ばない）。
- リリースノートの見どころの本文（`/release` が書く。この spec は申し送りを書くだけ）。

### Allowed Dependencies

- `pasta_dsl` の `attr` 規則・`parse_attr`・`syntax_error`・`CueArgToken`。
- `pasta_core::registry::{SceneAttr, CmpOp, SceneAttrValue}`（項目の型）。
- `pasta_lua` の `scene_cond.rs`（評価の芯）、`SearchContext` の UserData（Lua の口の置き場）。
- Lua の `pasta.scene`（`SCENE.search`・`SCENE.wrap`・`SCENE.co_exec`・`SCENE.get_global_table`）、`pasta.failure`（`FAILURE.raise`）、`pasta.store`、`pasta.cue_state`（`CUE_STATE.returned` の判定だけを借りる）。
- 依存の向き: `pasta_dsl` → `pasta_lua`（生成・評価の口）→ Lua の `pasta.act` → `pasta.shiori.*`。`pasta.choice_route` は `pasta.shiori` に依存しない。`pasta_check` は `pasta_dsl`・`pasta_core` だけに依存する（`pasta_lua` は一致テストの dev-dependency のまま）。

### Revalidation Triggers

- `CHOICE_ROUTE.route` の引数・戻り値・失敗表記の主語の形を変えたとき（`scene-anchor-link`・`novel-talk-flow` が使う）。
- `choice_timeout` トークンの欄（`ms`・`target`・`scope`）を変えたとき（`novel-talk-flow`・組み立て・文書）。
- `STORE.choice_timeout` の確定の規則（何を「中身のある別のさくらスクリプト」とするか）を変えたとき（`novel-talk-flow` の演劇の間の分岐）。
- 選択肢の行の文法（`choice_line`）を変えたとき（`scene-anchor-link` が同じ行を触る）。
- `scene_cond.rs` の評価の規則を変えたとき（シーンと選択肢の両方に効く）。

## Architecture

### Existing Architecture Analysis

- 条件は、文法の `attr_cond`・`attr_flag` → 構文木 `AttrBody::Cond`・`Flag` → 生成の項目 `{ key, op, value }`・`{ key }` → Rust の `SceneAttr` → `scene_cond.rs` の `evaluate`・`lookup` で評価する。シーンの候補でない「条件の並び」を Lua から評価する口だけが無い。
- `act:choice` は `choice` トークンを積むだけで、行の閉じ方（`find_line_ends`）と台詞の数え方（`BUILDER.speaks`）は積んだトークンから決まる。積まなければ「書かなかったとき」と同じになる。
- 「組み立てで控え、`SHIORI.request` の出口で返した応答に入った物だけ確定」の型が `cue_state.lua`・`pillar.lua` に在る（`entry.lua` の出口で `commit_returned`）。
- `OnChoiceSelectEx` の既定の受け口（`choice_select.lua`）が振り分けを持つ。`OnChoiceTimeout` の既定の受け口は無く、`EVENT.no_entry` が作者の `＊OnChoiceTimeout` を探すだけ。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Dsl
        Grammar[grammar choice_line]
        Parser[parse_choice_line and parse_cue_cmd_line]
    end
    subgraph CodeGen
        ScopeGen[scope_gen generate_choice and timeout]
    end
    subgraph RustRuntime
        SceneCond[scene_cond evaluation core]
        SearchApi[pasta_search choice_conds_met]
    end
    subgraph LuaCore
        Act[act choice and choice_timeout and build]
        Route[choice_route route]
        Memo[choice_timeout memo]
    end
    subgraph LuaShiori
        ShioriAct[shiori act build]
        Builder[sakura_builder]
        SelectEx[event choice_select]
        Timeout[event choice_timeout]
        Entry[shiori entry exit]
    end
    subgraph Check
        Refs[validate references]
        Conds[validate conditions]
    end
    Grammar --> Parser
    Parser --> ScopeGen
    Parser --> Refs
    Parser --> Conds
    ScopeGen --> Act
    Act --> SearchApi
    SearchApi --> SceneCond
    ShioriAct --> Act
    ShioriAct --> Builder
    ShioriAct --> Memo
    Entry --> Memo
    SelectEx --> Route
    Timeout --> Memo
    Timeout --> Route
```

**Architecture Integration**:
- Selected pattern: 今ある層に足す（研究の案 B）。振り分けを関数に取り出し、記憶は `cue_state` と同じ顔の小さなモジュールにする。
- Domain boundaries: 条件の比べ方は Rust の `scene_cond.rs` だけが持つ。振り分けは `pasta.choice_route` だけが持つ。記憶は `pasta.choice_timeout` だけが読み書きする（`STORE.choice_timeout` を他から書かない）。
- Existing patterns preserved: 構文エラーは `pasta_dsl` で出す（検査と実行時の一致）、`REG.X = REG.X or function` の既定の受け口、出口での確定、`lua_specs/init.lua` の一覧。
- New components rationale: `choice_route`（2 つの受け口と下流が同じ規則を使う）、`choice_timeout`（記憶の状態を 1 か所に閉じる）、`shiori/event/choice_timeout.lua`（受け口は 1 イベント 1 ファイルの慣わし）。
- Steering compliance: マニュアルが文法の唯一の権威（同じ変更で直し、references を再生成）。コメントの規則（`.kiro` の参照を書かない）。x86・x64 の両方で同じテストを走らせる。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| パーサー | Pest 2.8.6（`grammar.pest`） | 選択肢の行の条件、`！select` の 2 つ目の引数の検査 | 新しい依存なし |
| Rust ランタイム | mlua 0.12（LuaJIT 2.1） | `choice_conds_met` の口 | `mlua::Integer` の幅は既存の写しで吸収 |
| Lua ランタイム | `pasta_scripts`（自己展開 zip） | 絞り込み・記憶・受け口 | 新しい Lua ファイル 3 つ。zip は自動で含む |
| 検査 | `pasta_check` | 新しい報告 1 種 | WASM でも動く核のまま |
| エディタ | `pasta_lsp`・TextMate 文法 | 色付け | マニュアルの色付けも同じ文法定義を読む |

## File Structure Plan

### Directory Structure（新しいファイル）

```
crates/pasta_lua/pasta_scripts/pasta/
├── choice_route.lua                 # 選択肢の振り分け（選ばれた・時間切れの名前をシーンへ）
├── choice_timeout.lua               # 時間切れの飛び先の記憶（stage・commit_returned・take）
└── shiori/event/choice_timeout.lua  # OnChoiceTimeout の既定の受け口
crates/pasta_lua/tests/
├── lua_specs/choice_route_test.lua      # 取り出した振り分けの関数の単体テスト（event が主語に入る・スコープの確かめ）
├── lua_specs/choice_timeout_test.lua    # 記憶の控え・確定・取り出しの単体テスト
└── choice_condition_timeout_e2e_test.rs # 辞書 → 絞り込み → ミリ秒 → OnChoiceTimeout の端から端
crates/pasta_dsl/tests/
└── choice_condition_parse_test.rs   # 選択肢の行の条件と ！select の 2 つ目の引数の読み取り・構文エラー
```

### Modified Files

文法・パーサー（`pasta_dsl`）
- `crates/pasta_dsl/src/parser/grammar.pest` — `choice_line` の見出しの後ろに `(s ~ attr+)?` を足す。
- `crates/pasta_dsl/src/parser/ast/scene.rs` — `ChoiceNode` に `conds: Vec<Attr>`。`PartialEq`・`Eq` の derive を外す（`Attr` が持たない。比較の使い道は無い）。
- `crates/pasta_dsl/src/parser/parse_scene.rs` — `parse_choice_line` が `attr` を `parse_attr` で読み、宣言を専用の文の構文エラーにする（`filename` を受ける）。`parse_cue_cmd_line` が `select` の 2 つ目の引数を検査する。
- `crates/pasta_dsl/src/partial.rs` — `shift_choice` で `conds` の span もずらす（`shift_attr` を使う）。
- `crates/pasta_dsl/tests/choice_line_test.rs` — 構造体の初期化と欄の比べ方の追従だけ。

生成（`pasta_lua/src/code_gen`）
- `scope_gen.rs` — `generate_choice` が条件のある行だけ第 3 引数を出す。`generate_choice_timeout` が 2 つ目の引数を文字列で渡す。条件の項目の字句（`append_set_scene_attrs` の Cond・Flag の 2 つの腕）を小さな関数に出して共有する。
- `scope_gen_tests.rs` — `ChoiceNode` の初期化に `conds: vec![]`、新しい生成の形のテスト。

評価の口（`pasta_lua/src`）
- `search/scene_cond.rs` — 評価の芯を「条件の並び・変数表・主語」を受ける関数へ寄せ、`cond_predicate` と新しい `choice_conds_met` から呼ぶ。`scene_attr_from_item` をここへ移す。
- `search/scene_cond_tests.rs` — 選択肢の口のテスト。
- `search/context.rs` — `SearchContext` の UserData に `choice_conds_met` を足す。
- `runtime/finalize.rs` — `scene_attr_from_item` を `scene_cond` から使う（中身は動かすだけ）。

Lua の実行時（`pasta_lua/pasta_scripts/pasta`）
- `act.lua` — `ACT_IMPL.choice(self, target, display, conds)`、`ACT_IMPL.choice_timeout(self, ms, target)`、`ACT_IMPL.build` の頭の「全部外れた」判定。
- `shiori/sakura_builder.lua` — `choice_timeout` の組み立てを `ms` の 0 へ向けた切り捨てに。`BUILDER.last_choice_timeout(token)` を足す（`BUILDER.speaks` と同じく組み分けた並びを走査する）。
- `shiori/act.lua` — `SHIORI_ACT_IMPL.build` で `CHOICE_TIMEOUT.stage` を呼ぶ。
- `shiori/event/choice_select.lua` — 振り分けを `CHOICE_ROUTE.route` の呼び出しに替える（明示シーンの優先と Reference の読み取りは残す）。
- `shiori/event/init.lua` — `require("pasta.shiori.event.choice_timeout")` の 1 行。
- `shiori/entry.lua` — 出口で `CHOICE_TIMEOUT.commit_returned(req, response)`。
- `store.lua` — `STORE.choice_timeout = nil` の欄と `STORE.reset` の 1 行。

検査（`pasta_check`）
- `src/validate/references.rs` — `！select` の 2 つ目の引数を、選択肢と同じ探し方（`On`・`script:` も探す）で見て `ChoiceTimeoutTargetMissing` を出す。
- `src/validate/conditions.rs` — `unassigned` が選択肢の行の `conds` も集める。
- `src/validate/report.rs` — `FindingKind::ChoiceTimeoutTargetMissing`（Warning）と `msg::choice_timeout_target_missing`。
- `tests/validate_parity_test.rs` — 選択肢と時間切れの飛び先の一致テスト。
- `tests/validate_report_test.rs`・`tests/validate_scenes_test.rs` — 種類の一覧・重さの表の追従、新しい報告のケース。

エディタ
- `crates/pasta_lsp/src/analysis/visit_action.rs` — 条件のある選択肢の行は条件ごとに `visit_attr`、無い行は今の `visit_choice_comment`。
- `crates/pasta_lsp/tests/semantic_token_test.rs` — 条件の色・行末のコメント。
- `editors/vscode/syntaxes/pasta.tmLanguage.json` — `#choice` の見出しの後ろを `#cond-attr` と行末のコメントで色付けする。
- `editors/vscode/src/test/tmGrammar.test.ts` — 選択肢の行の条件の期待値。

テストの期待値の追従（ミリ秒化）
- `crates/pasta_lua/tests/lua_specs/sakura_builder_test.lua`・`act_choice_test.lua`・`shiori_act_test.lua`、`crates/pasta_lua/tests/choice_timeout_transpile_test.rs`・`record_wiring_scope_test.rs`、`crates/pasta_shiori/tests/call_execution_correctness_e2e_test.rs`、ほか `choicetimeout`・`seconds` を固定しているテスト（grep で全部）。
- `crates/pasta_lua/tests/lua_specs/init.lua` — 新しい Lua テスト 2 本の行。
- `crates/pasta_lua/tests/shiori/mouse_event_test.rs` — `DEFAULT_HANDLER_EVENTS` に `OnChoiceTimeout`（一覧が既定の受け口を全部並べる前提なら）。

見本・入門・マニュアル・ステアリング・スキル
- `crates/pasta_sample_ghost/ghosts/hello-pasta/ghost/master/dic/09-choice.pasta`（CRLF のまま）・`crates/pasta_sample_ghost/STAGES.md`
- `book/src/getting-started/09-choice.md`（辞書の写しと逐語一致）
- `book/src/grammar/block-structure.md`・`grammar/index.md`・`lua/script-api.md`・`lua/patterns.md`・`lua/shiori-events.md`・`internals/talk-output.md`・`internals/transpiler.md`・`internals/execution-model.md`・`internals/shiori.md`・`internals/internal-modules.md`・`internals/registry-search.md`・`reference/pasta-toml.md`・`debug/validate.md`
- `.kiro/steering/grammar.md`
- `.claude/skills/pasta-ghost-authoring/references/`・`.claude/skills/pasta-lua-coding/references/`（`book/tools/gen-skill-refs.mjs` で再生成。手で書かない）
- `.kiro/steering/roadmap.md`（「次のリリースへの申し送り」。完了の作業で書く）

## System Flows

### 選択肢の絞り込みと出力

```mermaid
sequenceDiagram
    participant Scene as Scene fn
    participant Act as act
    participant Search as pasta_search
    participant Build as act build
    Scene->>Act: choice target display conds
    Act->>Search: choice_conds_met conds target var save
    Search-->>Act: false
    Act->>Act: mark dropped and push nothing
    Scene->>Act: choice target2 display2
    Act->>Act: push choice token
    Scene->>Build: build at yield or scene end
    Build->>Build: take dropped mark
    Build-->>Scene: tokens with choice so no failure
```

- 外した印があり、その出力に `choice` トークンが 1 つも無いときだけ `FAILURE.raise(SCENE_UNMET)` を投げる（要件 3）。印は `build` ごとに消すので、チェイントークで分かれた出力は別々に数える。

### 時間切れの飛び先

```mermaid
sequenceDiagram
    participant SSP
    participant Entry as SHIORI request
    participant ShioriAct as shiori act build
    participant Memo as choice_timeout memo
    participant Handler as OnChoiceTimeout handler
    participant Route as choice_route
    SSP->>Entry: GET OnTalk
    Entry->>ShioriAct: scene runs and builds
    ShioriAct->>Memo: stage script and last choice_timeout token
    Entry->>Memo: commit_returned req response
    Memo->>Memo: 200 and script returned so keep target and scope
    Entry-->>SSP: script with choices and choicetimeout
    SSP->>Entry: GET OnChoiceTimeout
    Entry->>Handler: fire
    Handler->>Memo: take
    Memo-->>Handler: target and scope
    Handler->>Route: route act target scope OnChoiceTimeout
    Route-->>Handler: coroutine or nil or raise unmet
    Entry->>Memo: commit_returned for this response
```

記憶の確定の規則（`CHOICE_TIMEOUT.commit_returned(req, response)`）:

| 要求・応答 | 記憶 |
|---|---|
| NOTIFY | 変えない（控えは捨てる） |
| ID が `On` で始まらない要求（`recommend.lua` のメニューの値・`EVENT.no_entry` の同名シーンなど。`STOP.response` の `shown` と同じ判定） | 変えない（控えは捨てる。さくらスクリプトでない 200 で記憶を消さない） |
| `req.id` が `OnChoiceSelect`・`OnChoiceSelectEx` | 消す（選んだ後でその選択肢の時間切れは起きない。その後で、下の 200 の規則を当てる） |
| ID が `On` で始まる要求の、NOTIFY でない 200 | 応答に入った控え（`CUE_STATE.returned` で判定）の飛び先とスコープに置き換える。入った控えが無い、または飛び先が無ければ消す |
| 204・200 以外 | 変えない |

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 選択肢の行に条件・フラグ（1 つ以上） | ChoiceGrammar, ChoiceParser | `choice_line`・`ChoiceNode.conds` | — |
| 1.2 | 書き方はシーンの条件と同じ | ChoiceGrammar | `attr` 規則の再利用 | — |
| 1.3 | 宣言は専用の文の構文エラー | ChoiceParser | `syntax_error` | — |
| 1.4 | 条件の無い行は今のまま | ChoiceGrammar, ChoiceParser | 省略可の `(s ~ attr+)?` | — |
| 1.5 | 受け継がせない | ChoiceParser | `ChoiceNode.conds`（属性の畳みに入れない） | — |
| 2.1 | 実行時の値で評価・かつ | ActChoice, ChoiceCondApi | `choice_conds_met` | 絞り込み |
| 2.2 | `＄＊` は save・`＄` は act.var | ActChoice, ChoiceCondApi | `lookup` | 絞り込み |
| 2.3 | 比べ方・warn の文は同じ、欄は飛び先 | CondCore | `CondSubject` | — |
| 2.4 | 外した選択肢は書かなかったときと同じ | ActChoice | トークンを積まない | 絞り込み |
| 2.5 | 外した選択肢を trace に | CondCore | trace `Choice excluded by condition` | — |
| 2.6 | 飛び先の種類によらず同じ規則 | ActChoice | `choice_conds_met` は飛び先を見ない | — |
| 2.7 | 選ばれた後の振り分けは今のまま | ChoiceRoute, ChoiceSelectHandler | `CHOICE_ROUTE.route` | — |
| 3.1 | 全部外れたら条件漏れの失敗表記 | ActBuildGuard | `FAILURE.raise(SCENE_UNMET)` | 絞り込み |
| 3.2 | 条件の無い選択肢が出る・選択肢の無い出力は表記なし | ActBuildGuard | 印と `choice` の有無 | 絞り込み |
| 4.1 | 引数をそのままミリ秒で | TimeoutRender | `ms` | — |
| 4.2 | 小数は切り捨て（負は 0 へ向けて） | TimeoutRender | 0 へ向けた切り捨て | — |
| 4.3 | 引数なし・数でないは 0 | TimeoutGen, TimeoutRender | `nil` → 0 | — |
| 4.4 | 0・-1 はそのまま | TimeoutRender | — | — |
| 4.5 | 小さい数に注意を足さない | TimeoutRender, ValidateRefs | 何もしない | — |
| 4.6 | `pasta.toml` の間隔は変えない | — | 触らない | — |
| 4.7 | 出力の位置・行の閉じ方・台詞の数え方は変えない | TimeoutRender | トークンの位置のまま | — |
| 5.1 | 2 つ目の引数を飛び先として読む | TimeoutGen | `act:choice_timeout(ms, "名前")` | — |
| 5.2 | 2 つ目が無ければ飛び先なし | TimeoutGen | `act:choice_timeout(ms)` | — |
| 5.3 | 飛び先はバルーンに出ない | TimeoutRender | `target` を組み立てに使わない | — |
| 5.4 | 最後の `！select` を使う | TimeoutRender, ShioriActStage | `BUILDER.last_choice_timeout` | 時間切れ |
| 5.5 | 3 つ目以降・数でない 1 つ目は使わない | TimeoutGen | 今の生成のまま | — |
| 5.6 | 名前でない 2 つ目は誤り | CueParserSelect | `syntax_error` | — |
| 5.7 | `On`・`script:` もシーンの名前として探す | ChoiceRoute, ValidateRefs | `SCENE.search`（how=nil） | 時間切れ |
| 6.1 | 飛び先のシーンを走らせる | TimeoutHandler, ChoiceRoute | `REG.OnChoiceTimeout` | 時間切れ |
| 6.2 | 選択肢と同じ規則で探す | ChoiceRoute | `CHOICE_ROUTE.route` | 時間切れ |
| 6.3 | 条件漏れは失敗表記 | ChoiceRoute | `FAILURE.raise(SCENE_UNMET)` | 時間切れ |
| 6.4 | 名前に合うシーンが無ければ何も返さない | ChoiceRoute, TimeoutHandler | `nil` → 204 | 時間切れ |
| 6.5 | 飛び先とグローバルシーンを覚える | ChoiceTimeoutMemo | `stage`・`commit_returned`・`take` | 時間切れ |
| 6.6 | 別のさくらスクリプトを返したら忘れる | ChoiceTimeoutMemo | 確定の規則の表 | 時間切れ |
| 6.7 | 飛び先が無ければ今と同じ | TimeoutHandler | `SCENE.co_exec(act, "OnChoiceTimeout")` | — |
| 6.8 | 飛び先が作者の `＊OnChoiceTimeout` より先 | TimeoutHandler, Docs | 受け口の順番・マニュアル | — |
| 6.9 | `＆再生モード` を当てない | ChoiceRoute | 何も足さない | — |
| 6.10 | reload・終了をまたがない | ChoiceTimeoutMemo | `STORE.reset`・VM の作り直し | — |
| 7.1 | Lua の時間もミリ秒 | ActTimeout | `act:choice_timeout(ms, target?)` | — |
| 7.2 | Lua の飛び先も DSL と同じ | ActTimeout, ShioriActStage | 同じトークン | 時間切れ |
| 7.3 | 条件なしの `act:choice` は今のまま | ActChoice | 第 3 引数 `nil` | — |
| 8.1 | 書き間違いは構文エラーとして報告 | ChoiceParser, CueParserSelect | `pasta_dsl` の構文エラー → `Syntax` | — |
| 8.2 | 選択肢の条件にも `cond-var-unassigned` | ValidateConds | `unassigned` | — |
| 8.3 | `choice-timeout-target-missing` | ValidateRefs, ValidateReport | `FindingKind` | — |
| 8.4 | 時間の大小を検査しない | ValidateRefs | 何もしない | — |
| 8.5 | 一致テスト（条件の誤り・時間切れ・選択肢の飛び先） | ParityTests | `validate_parity_test.rs` | — |
| 8.6 | `debug/validate.md` | Docs | 表の行 | — |
| 9.1 | LSP の色 | LspChoice | `visit_attr` | — |
| 9.2 | VSCode の文法定義 | TmChoice | `#cond-attr` | — |
| 9.3 | 条件の無い行と `！select` の色を壊さない | LspChoice, TmChoice | 今の規則のまま | — |
| 10.1 | `09-choice.pasta` のミリ秒化（CRLF） | SampleTutorial | — | — |
| 10.2 | `STAGES.md` | SampleTutorial | — | — |
| 10.3 | 入門 9 章（逐語一致） | SampleTutorial | `tutorial-check.mjs` | — |
| 10.4 | マニュアルの `！select` の記述 | Docs | — | — |
| 10.5 | 選択肢行の条件の記述 | Docs | — | — |
| 10.6 | `OnChoiceTimeout` の既定の受け口の記述と一覧 | Docs | — | — |
| 10.7 | 文法ステアリング | Docs | — | — |
| 10.8 | references の再生成 | Docs | `gen-skill-refs.mjs` | — |
| 10.9 | 見本・入門に作例を足さない | SampleTutorial | 単位の直しだけ | — |
| 11.1 | 申し送り（前後の例・PR 番号） | ReleaseHandoff | `roadmap.md` | — |
| 11.2 | 破壊的変更と明記 | ReleaseHandoff | — | — |
| 11.3 | 見どころの候補 | ReleaseHandoff | — | — |
| 12.1 | ミリ秒化のほかに出力を変えない | ActChoice, TimeoutRender | — | — |
| 12.2 | 条件の無い選択肢の生成は今のまま | ChoiceGen | `act:choice("t", "d")` | — |
| 12.3 | 期待値を同じ変更で直す | Tests | — | — |
| 12.4 | 端から端のテスト | E2ETests | `choice_condition_timeout_e2e_test.rs` | 両方 |
| 12.5 | 2.4・3・5.6・6.3・6.4・6.6 のテスト | E2ETests, UnitTests | — | — |
| 12.6 | x86・x64 | Tests | 両方で同じテスト | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| ChoiceGrammar | pasta_dsl 文法 | 選択肢の行に `attr` を受ける | 1.1, 1.2, 1.4 | `attr` 規則 (P0) | State |
| ChoiceParser | pasta_dsl パーサー | `conds` を作り、宣言を拒む | 1.1, 1.3, 1.5, 8.1 | `parse_attr`・`syntax_error` (P0) | Service |
| CueParserSelect | pasta_dsl パーサー | `！select` の 2 つ目の引数を検査 | 5.6, 8.1 | `CueArgToken` (P0) | Service |
| ChoiceGen | pasta_lua 生成 | 条件のある選択肢だけ第 3 引数 | 1.1, 12.2 | 条件の項目の字句 (P0) | Service |
| TimeoutGen | pasta_lua 生成 | `act:choice_timeout(ms, "名前")` | 4.3, 5.1, 5.2, 5.5 | — | Service |
| CondCore | pasta_lua `scene_cond.rs` | 条件の並びの評価とログ | 2.3, 2.5 | `pasta_core::registry` (P0) | Service |
| ChoiceCondApi | pasta_lua `context.rs` | Lua の口 `choice_conds_met` | 2.1, 2.2 | CondCore (P0) | Service |
| ActChoice | Lua `act.lua` | 条件で外す・印を立てる | 2.1, 2.4, 2.6, 7.3, 12.1 | ChoiceCondApi (P0) | Service, State |
| ActBuildGuard | Lua `act.lua` | 出力ごとの「全部外れた」判定 | 3.1, 3.2 | FAILURE (P0) | Service |
| ActTimeout | Lua `act.lua` | `choice_timeout` トークン | 7.1, 7.2 | — | Service |
| TimeoutRender | Lua `sakura_builder.lua` | ミリ秒の組み立て・最後のトークンの取り出し | 4.1〜4.5, 4.7, 5.3, 5.4 | — | Service |
| ShioriActStage | Lua `shiori/act.lua` | 控えを渡す | 5.4, 7.2 | ChoiceTimeoutMemo (P0) | Service |
| ChoiceTimeoutMemo | Lua `choice_timeout.lua` | 飛び先の記憶 | 6.5, 6.6, 6.10 | STORE, CUE_STATE.returned (P0) | State |
| ChoiceRoute | Lua `choice_route.lua` | 名前を出したシーンから探して走らせる | 2.7, 5.7, 6.2〜6.4, 6.9 | SCENE, FAILURE, STORE (P0) | Service |
| ChoiceSelectHandler | Lua `shiori/event/choice_select.lua` | 今の `OnChoiceSelectEx` を route の上に | 2.7 | ChoiceRoute (P0) | Event |
| TimeoutHandler | Lua `shiori/event/choice_timeout.lua` | `OnChoiceTimeout` の既定の受け口 | 6.1, 6.4, 6.7, 6.8 | ChoiceTimeoutMemo, ChoiceRoute (P0) | Event |
| ValidateRefs | pasta_check `references.rs` | 時間切れの飛び先の検査 | 4.5, 5.7, 8.3, 8.4 | `local_candidates`・`global_candidates` (P0) | Batch |
| ValidateConds | pasta_check `conditions.rs` | 選択肢の条件の未代入 | 8.2 | — | Batch |
| ValidateReport | pasta_check `report.rs` | 新しい報告の種類と文 | 8.3 | — | State |
| ParityTests | pasta_check tests | 検査と実行時の一致 | 8.5 | pasta_lua (dev) (P1) | Batch |
| LspChoice | pasta_lsp | 条件の色 | 9.1, 9.3 | `visit_attr` (P1) | Service |
| TmChoice | VSCode 文法定義 | 条件の色 | 9.2, 9.3 | `#cond-attr` (P1) | State |
| SampleTutorial | 見本・入門 | ミリ秒の直し | 10.1〜10.3, 10.9 | `tutorial-check.mjs` (P1) | — |
| Docs | マニュアル・ステアリング・references | 文法の権威の追従 | 6.8, 8.6, 10.4〜10.8 | `gen-skill-refs.mjs` (P1) | — |
| ReleaseHandoff | `roadmap.md` | 破壊的変更の申し送り | 11.1〜11.3 | `/kiro-complete` (P2) | — |
| E2ETests・UnitTests・Tests | テスト | 端から端・単体・期待値の追従 | 12.3〜12.6 | — | Batch |

### pasta_dsl

#### ChoiceGrammar・ChoiceParser

| Field | Detail |
|-------|--------|
| Intent | 選択肢の行の見出しの後ろの条件とフラグを読み、宣言を専用の文の構文エラーにする |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 8.1 |

**Responsibilities & Constraints**
- 文法: `choice_line = { pad ~ word_marker ~ question_marker ~ id ~ choice_label? ~ (s ~ attr+)? ~ or_comment_eol }`。`attr` は宣言も受ける（専用の文にするため）。
- `parse_choice_line(pair, filename)` は `attr` を `parse_attr` で読み、`AttrBody::Decl` なら、その属性の開始位置で `syntax_error(filename, 位置, "選択肢の行には条件とフラグだけを書けます（宣言 ＆名前：値 は書けません）")` を返す。
- `conds` は選択肢の行のものだけ。ファイル属性・シーン属性の受け継ぎ（`merge_attrs`）に入れない。
- 条件を書いていない行は `conds` が空で、今と同じ構文木の値になる。

**Contracts**: Service [x] / State [x]

```rust
pub struct ChoiceNode {
    pub target: String,
    pub label: Option<String>,
    /// 条件とフラグだけ（AttrBody::Cond・Flag）。宣言は構文エラーで入らない
    pub conds: Vec<Attr>,
    pub span: Span,
}
pub(crate) fn parse_choice_line(pair: Pair<Rule>, filename: &str) -> Result<ChoiceNode, ParseError>;
```
- Postconditions: `conds` の要素はどれも `AttrBody::Cond` か `AttrBody::Flag`。

**Implementation Notes**
- Integration: `ChoiceNode` の `PartialEq`・`Eq` を外す。`scope_gen_tests.rs`・`choice_line_test.rs` の初期化に `conds: vec![]`。`partial.rs` の `shift_choice` は `conds` を `shift_attr` でずらす。
- Validation: `＠？手を振る「手を振ってみる」　＆＄＊数≧３`・`＠？帰る　＆＄フラグ`（見出しなし）・条件 2 つ・全角半角の演算子・`＆優先：1` の構文エラーの位置と文。
- Risks: `choice_label` の閉じの直後の `＆`（空白なし）も `s` が 0 個で受ける。意図どおり。

#### CueParserSelect

| Field | Detail |
|-------|--------|
| Intent | 名前が `select` のキューコマンド行の 2 つ目の引数が名前であることを確かめる |
| Requirements | 5.6, 8.1 |

- `parse_cue_cmd_line` の最後で、`command == "select"` かつ 2 つ目の引数が `CueArgToken::Ident` でも空でない `CueArgToken::StringLiteral` でもなければ、その引数の開始位置で `syntax_error` を返す（文: 「`！select` の 2 つ目の引数には時間切れの飛び先のシーンの名前を書きます」）。
- 引数の位置は `parse_cue_cmd_args` が読む `Pair` から取る（`CueArgToken` に span は足さない）。
- 1 つ目の引数と 3 つ目以降は検査しない（要件 5.5）。
- 空の `「」` も名前でない物として誤りにする。

### pasta_lua（生成）

#### ChoiceGen・TimeoutGen

| Field | Detail |
|-------|--------|
| Intent | 選択肢の行と `！select` の行の Lua を出す |
| Requirements | 1.1, 4.3, 5.1, 5.2, 5.5, 12.2 |

- 条件の無い選択肢の行: 今のまま `act:choice("t", "d")`。
- 条件のある行: `act:choice("手を振る", "手を振ってみる", { { key = "＄＊スロット訪ねた数", op = ">=", value = 3 } })`。項目の字句は `append_set_scene_attrs` の Cond・Flag の腕と同じ関数で作る（`{ key = …, op = "…", value = … }`・`{ key = … }`）。
- `！select`: 1 つ目は今の規則（整数・小数ならそのまま、ほかは `nil`）。2 つ目の引数があれば `act:choice_timeout(20000, "時間切れ")`、無ければ `act:choice_timeout(20000)`。2 つ目は `Ident`・`StringLiteral` の文字（パーサーが他を弾いている）。
- 行の対応（`record_span_since`）は今のまま 1 行。

### pasta_lua（評価の口）

#### CondCore・ChoiceCondApi

| Field | Detail |
|-------|--------|
| Intent | 条件の並びをシーンと同じ規則で評価し、主語に合わせたログを出す |
| Requirements | 2.1, 2.2, 2.3, 2.5 |

**Contracts**: Service [x]

```rust
/// ログの主語
pub(crate) enum CondSubject<'a> {
    /// 候補のシーン（name は探した名前、scene は fn_name）
    Scene { name: &'a str, scene: &'a str },
    /// 選択肢の行（target は飛び先）
    Choice { target: &'a str },
}

/// 書いた順に見て最初の外れで止める（かつ）。宣言は飛ばす
fn conds_met(attrs: &[SceneAttr], var: Option<&Table>, save: Option<&Table>, subject: CondSubject) -> bool;

/// Lua の口の中身。conds は生成の項目の並び
pub(crate) fn choice_conds_met(conds: &Table, target: &str, var: Option<&Table>, save: Option<&Table>) -> mlua::Result<bool>;

pub(crate) fn scene_attr_from_item(item: &Table) -> Option<SceneAttr>; // finalize.rs から移す
```

Lua の口（`@pasta_search`）:

| メソッド | 引数 | 戻り | 誤り |
|---|---|---|---|
| `SEARCH:choice_conds_met(conds, target, var, save)` | `conds`: 項目の表の並び、`target`: 文字列、`var`・`save`: 表か nil | `boolean` | 項目を `SceneAttr` へ写せない（生成の誤り）ときは Lua のエラー `invalid choice condition item` |

- ログ（`target: "pasta_lua::search"`）:
  - シーン: 今のまま（trace `Scene candidate excluded by condition`・warn `Condition compares a non-number with an ordering operator; treated as unmet`、欄 `name`・`scene`・`cond`・`value`）。
  - 選択肢: trace `Choice excluded by condition`、warn はシーンと同じ文。欄は `choice`（飛び先）・`cond`・`value`。
- `cond_predicate` は `conds_met(&scene.attributes, …, CondSubject::Scene { … })` を呼ぶだけになる（振る舞いは変えない。`scene_cond_tests.rs` の今のテストが特性化テスト）。
- x86 と x64: 値の写しは今の `scene_attr_from_item`（`i64::from(mlua::Integer)`）をそのまま使う。

### Lua の実行時

#### ActChoice・ActBuildGuard・ActTimeout（`act.lua`）

| Field | Detail |
|-------|--------|
| Intent | 外した選択肢を積まず、出力ごとに「全部外れた」を判定し、時間切れのトークンを積む |
| Requirements | 2.1, 2.4, 2.6, 3.1, 3.2, 7.1, 7.2, 7.3, 12.1 |

**Contracts**: Service [x] / State [x]

```lua
--- conds は生成だけが渡す内部の形（作者向けの API として文書に載せない）
--- @param conds table|nil { {key=string, op=string?, value=any?}, ... }
function ACT_IMPL.choice(self, target, display, conds) end
--- @param ms number|nil ミリ秒（nil・数でない値は 0 として組み立てる）
--- @param target string|nil 時間切れの飛び先
function ACT_IMPL.choice_timeout(self, ms, target) end
```

- `choice`: `conds` が nil なら今のまま。`conds` があれば `SEARCH:choice_conds_met(conds, target, self.var, self.save)` を呼び、偽なら積まずに、外した印の並び `self._choice_unmet`（無ければ作る）の末尾に `target` を足して `self` を返す。
- `choice_timeout`: `{ type = "choice_timeout", ms = ms, target = target, scope = scope }` を積む。`target` が文字列でも nil でもなければ Lua のエラー（`act:choice_timeout: target must be a string`）。
- `build` の頭（`PILLAR.settle` の前）: `self._choice_unmet` を取り出して消す。印があり、`self.token` に `choice` が 1 つも無ければ `FAILURE.raise({ label = FAILURE.LABEL.SCENE_UNMET, subject = 主語 })`。主語は、外した選択肢の飛び先を書いた順に `＠？` を頭に付けて `・` でつないだ文字（例 `＠？手を振る・帰る`）。止まった場所は今の仕組み（`STOP.subject`）が括弧で足すので、表記は `【条件に合うシーンが無い：＠？手を振る・帰る（＊放課後）】` になる。
- 不変: 外した選択肢は `self.token` に何も残さない（行の閉じ方・台詞の数え方・`_spoke` は書かなかったときと同じ）。

#### TimeoutRender（`sakura_builder.lua`）

| Field | Detail |
|-------|--------|
| Intent | `choice_timeout` をミリ秒のタグにし、1 回の出力の最後のトークンを取り出す |
| Requirements | 4.1, 4.2, 4.3, 4.4, 4.5, 4.7, 5.3, 5.4 |

- 組み立て: `ms` が数なら 0 へ向けて切り捨てた整数（-1.5 → -1・-0.5 → 0。0 と -1 は正典で意味が決まった値）、数でなければ 0。文字にするのは `string.format("%d", ms)`（LuaJIT の `..` は -0 を `-0`、大きな数を `1e+15` と書くため）。`"\\![set,choicetimeout," .. ms .. "]"`。`target`・`scope` は出さない。位置・行の閉じ方・台詞の数え方の扱いは今のまま（`choice_timeout` はどちらにも数えない）。
- `BUILDER.last_choice_timeout(token) -> table|nil`: `BUILDER.speaks` と同じく組み分けた並びを走査し、同じ出力に `choice` トークンが 1 つ以上あるときだけ、最後の `choice_timeout` トークンを返す（選択肢の無い出力は nil。全部外れて止まった出力も、`STOP.response` が組み立て直す出力も選択肢を持たないので控えない。SSP が選択肢の無いスクリプトで `OnChoiceTimeout` を起こすかに頼らない）。

#### ShioriActStage（`shiori/act.lua`）

- `SHIORI_ACT_IMPL.build` で、組み立てた `script` が文字列のとき `CHOICE_TIMEOUT.stage(script, BUILDER.last_choice_timeout(token))` を呼ぶ（`CUE_STATE.stage` の隣）。`token` は割り込みで差し替えた後の、実際に組み立てた並び。

#### ChoiceTimeoutMemo（`pasta/choice_timeout.lua`）

| Field | Detail |
|-------|--------|
| Intent | 時間切れの飛び先とスコープを、pasta が最後に返した中身のあるさくらスクリプトの分だけ覚える |
| Requirements | 5.4, 6.5, 6.6, 6.10 |

**Contracts**: State [x]

```lua
--- @class ChoiceTimeoutMemo
--- @field target string 飛び先の名前（書いたまま）
--- @field scope string|nil ！select を実行したグローバルシーンの登録名

--- @param script string 組み立てた 1 本
--- @param tok table|nil その 1 本の最後の choice_timeout トークン
function CHOICE_TIMEOUT.stage(script, tok) end
--- @param req table
--- @param response string|nil
function CHOICE_TIMEOUT.commit_returned(req, response) end
--- @return ChoiceTimeoutMemo|nil 取り出して消す
function CHOICE_TIMEOUT.take() end
```

- State model: 控え（モジュールの局所の並び。毎回の `commit_returned` で空にする）と、確定した値 `STORE.choice_timeout`（`ChoiceTimeoutMemo|nil`）。
- 確定の規則は「System Flows」の表のとおり。応答に入ったかは `CUE_STATE.returned(req, response, script)` で判定する（CR・LF を空白にして比べる）。
- Persistence: 保存しない。`STORE.reset` が nil にする（reload・終了をまたがない）。
- Concurrency: アクタースレッドの 1 本の Lua VM の中だけで読み書きする。

#### ChoiceRoute（`pasta/choice_route.lua`）

| Field | Detail |
|-------|--------|
| Intent | 選ばれた・時間切れになった名前を、出したグローバルシーンのローカル → グローバルの順に探し、コルーチンにする |
| Requirements | 2.7, 5.7, 6.2, 6.3, 6.4, 6.9 |

**Contracts**: Service [x]

```lua
--- @param act ShioriAct 条件の評価と最初の resume に使う
--- @param id string 探す名前
--- @param scope any 出したグローバルシーンの登録名（既知でなければ STORE.last_global_scene）
--- @param event string 失敗表記の主語の頭（"OnChoiceSelectEx"・"OnChoiceTimeout"）
--- @return thread|nil 見つかればシーンのコルーチン、名前に合うシーンが無ければ nil
function CHOICE_ROUTE.route(act, id, scope, event) end
```

- 手順は今の `choice_select.lua` 49〜67 行と同じ: スコープの確かめ → `SCENE.search(id, scope, act)` → 無ければ `SCENE.search(id, nil, act)` → どちらも無く条件漏れなら `FAILURE.raise({ label = SCENE_UNMET, subject = event .. " ＞" .. id })` → 無ければ nil → あれば `SCENE.wrap(result.func)`。
- `SCENE.search` の `how` は nil（`[scene] match` のモードどおり）。`On`・`script:` で始まる名前も同じく探す。`＆再生モード` の絞り込みは無い。
- Postconditions: `OnChoiceSelectEx` の今の応答（条件漏れの文 `OnChoiceSelectEx ＞名前` を含む）を変えない。

#### ChoiceSelectHandler・TimeoutHandler

**Contracts**: Event [x]

- `OnChoiceSelectEx`（変える所だけ）: 明示の `＊OnChoiceSelectEx` を先に試す・Reference1 の選択 ID・Reference2 のスコープを読むのは今のまま。振り分けを `CHOICE_ROUTE.route(act, choice_id, ref[2], "OnChoiceSelectEx")` に替える。
- `OnChoiceTimeout`（新しい）: `REG.OnChoiceTimeout = REG.OnChoiceTimeout or function(act) … end`。
  1. `local memo = CHOICE_TIMEOUT.take()`。
  2. `memo` があれば `return CHOICE_ROUTE.route(act, memo.target, memo.scope, "OnChoiceTimeout")`（見つからなければ nil。作者の `＊OnChoiceTimeout` へは落ちない。要件 6.4）。
  3. 無ければ `return SCENE.co_exec(act, "OnChoiceTimeout", nil, nil)`（今の `EVENT.no_entry` と同じ。要件 6.7）。
- 順番: 鎖（`REG:register`）で `OnChoiceTimeout` を受けた作者の関数は既定より先に走る（今の `EVENT.fire` のまま）。作者が `scripts/` で `REG.OnChoiceTimeout` を置けば既定は使われない。`＊OnChoiceTimeout` のシーンは飛び先の無い時間切れの受け皿（要件 6.8。`OnChoiceSelectEx` と順番が逆であることをマニュアルに書く）。
- Delivery: GET。Reference0 は読まない。

### pasta_check

#### ValidateRefs・ValidateConds・ValidateReport

| Field | Detail |
|-------|--------|
| Intent | 時間切れの飛び先と選択肢の条件を、実行時と同じ判定で報告する |
| Requirements | 4.5, 5.7, 8.1, 8.2, 8.3, 8.4 |

- `references.rs`: `LocalSceneItem::CueCommand(cmd) if cmd.command == "select"` で 2 つ目の引数（`Ident`・`StringLiteral`）を取り、`local_candidates(&model.table, &global.registered, name, mode.for_call(false))` → `global_candidates(...)` の両方が見つからなければ `FindingKind::ChoiceTimeoutTargetMissing`。`not_scene_choice` は当てない（`On`・`script:` も探す）。位置は `！` の列（`col_after_indent`）。
- `conditions.rs`: `unassigned` の `written` に、ローカルシーンの項目の `LocalSceneItem::Choice(c)` の `c.conds` を足す。
- `report.rs`: `ChoiceTimeoutTargetMissing`（`choice-timeout-target-missing`、`Severity::Warning`。宣言の順は `ChoiceTargetMissing` の直後）。文 `msg::choice_timeout_target_missing(name)`: 「`！select` の時間切れの飛び先「{name}」が辞書のシーンにありません（Lua で定義・振り分けていれば問題ありません）」。
- 時間の大小・小さい数には何も出さない。

#### ParityTests（`validate_parity_test.rs`）

- (f3) 選択肢と時間切れの飛び先: グローバルシーンごとに `＠？名前` と `！select（１０００、名前）` を並べた辞書を検査と `PastaLoader::load` の両方に通す。実行時は `require('pasta.choice_route').route(act, 名前, 登録名, 'OnChoiceSelectEx') ~= nil` を、検査は該当行の `choice-target-missing`・`choice-timeout-target-missing` の有無を比べる（ローカル・グローバル・前方一致・別名・別のグローバルの配下・`On` で始まる名前は時間切れだけ）。
- 選択肢の行の条件の誤り（宣言・書き間違い）と `！select` の 2 つ目の誤りは、今の `load_failure_matches_errors` の表に行を足す（読み込みの失敗と `Syntax` の一致）。

### エディタ

#### LspChoice・TmChoice（summary）

- LSP: `LocalSceneItem::Choice` で、`conds` が空なら今の `visit_choice_comment`、あれば条件ごとに `visit_attr`（`DECORATOR`。行末のコメントは最後の属性の後ろで `visit_attr` が積む）。二重に積まない。
- VSCode: `#choice` の正規表現を `^(\s*)([＠@][？?])(名前)?(「[^」]*」)?(.*)$` にし、5 番目の捕まえに `patterns: [#cond-attr, #line-end-comment]` を当てる。宣言（構文エラー）には属性の色を付けない。`！select` の行は今の `#cue-command` のまま。

## Data Models

### Logical Data Model

| 物 | 形 | 持ち主 | 寿命 |
|---|---|---|---|
| `ChoiceNode.conds` | `Vec<Attr>`（Cond・Flag だけ） | pasta_dsl | 構文木 |
| 条件の項目（生成） | `{ key = "＄＊名前", op = ">=", value = 3 }`・`{ key = "＄名前" }` | 生成 | Lua のソース |
| `choice` トークン | `{ type, target, display, scope }`（今のまま） | `act.lua` | 1 回の出力 |
| `choice_timeout` トークン | `{ type = "choice_timeout", ms = number|nil, target = string|nil, scope = string|nil }`（`seconds` は無くなる） | `act.lua` | 1 回の出力 |
| act の外した印 | `self._choice_unmet = { 飛び先, … }`（書いた順） | `act.lua` | 次の `build` まで |
| 控え | `{ script, target, scope }[]` | `pasta.choice_timeout` | 1 回の要求 |
| `STORE.choice_timeout` | `ChoiceTimeoutMemo|nil` | `pasta.choice_timeout` | 次の確定・取り出し・reload まで |

## Error Handling

| 場面 | 種類 | 出し方 |
|---|---|---|
| 選択肢の行に宣言 | 読み込みの構文エラー | `syntax_error`（属性の位置・専用の文）。検査は `Syntax`（誤り） |
| 条件の書き間違い | 読み込みの構文エラー | pest の一般のエラー（今の宣言の行と同じ）。検査は `Syntax` |
| `！select` の 2 つ目が名前でない | 読み込みの構文エラー | `syntax_error`（引数の位置）。検査は `Syntax` |
| 出力の選択肢が全部外れた | 実行時の止まる失敗 | `FAILURE.raise(SCENE_UNMET)`。今の条件漏れと同じ表記とログ |
| 時間切れの飛び先が条件漏れ | 実行時の止まる失敗 | `CHOICE_ROUTE.route` の `FAILURE.raise(SCENE_UNMET, "OnChoiceTimeout ＞名前")` |
| 時間切れの飛び先が無い | 何も返さない | 204 |
| 数でない値の大小比較 | 注意 | warn のログ（シーンと同じ文）。その条件は満たさない |
| 生成の誤りで項目を写せない | Lua のエラー | `invalid choice condition item`（作者の書き方からは起きない） |

## Testing Strategy

### Unit Tests

- `choice_condition_parse_test.rs`: 条件 1 つ・2 つ・フラグ・見出しなし・全角半角の演算子と `＄＊`／`＄` で `conds` の中身。`＆優先：1` が専用の文と属性の列の構文エラーになる（1.1〜1.4）。`！select（２００００、時間切れ）`・`！select（２００００、「時間切れ」）` は通り、`！select（２００００、３）`・`＄x`・`＠名前`・`「」` は 2 つ目の位置の構文エラー（5.1・5.6）。
- `scope_gen_tests.rs`: 条件の無い選択肢の生成が今と同じ文字列（12.2）、条件のある行の第 3 引数、`act:choice_timeout(20000, "時間切れ")`・`act:choice_timeout(nil)`（4.3・5.1・5.2）。
- `scene_cond_tests.rs`: `choice_conds_met` がシーンの条件と同じ値で同じ結果（数と文字列・nil・真偽値・数でない値の大小で warn）を返し、ログの欄が `choice`（2.3・2.5）。今のシーンのテストは変えずに通る（特性化）。
- 特性化: 取り出しの前に、今ある `choice_select_test.lua` に今の `OnChoiceSelectEx` の振る舞い（Reference2 の有無・ローカル優先・条件漏れの文・204）を足して固定し、取り出し後も同じに通す。`choice_route_test.lua`: 取り出した関数で `event` が主語に入る（2.7・6.2〜6.4）。
- `choice_timeout_test.lua`: 控え → 200 で確定・別の 200 で消える・204 と NOTIFY と `On` で始まらない要求の 200 で残る・選択のイベントで消える・`take` で消える・飛び先の無い最後の `！select` で消える・選択肢の無い出力は控えない（5.4・6.6）。
- `sakura_builder_test.lua`・`act_choice_test.lua`: `ms` の組み立て（20000・10・10.9 → 10・-1.5 → -1・-0.5 → 0・0・-1・nil・文字列 → 0）、外した選択肢で行の閉じ方と `BUILDER.speaks` が変わらない（2.4・4.1〜4.4）。

### Integration Tests

- `choice_condition_timeout_e2e_test.rs`（`PastaLoader` と SHIORI の要求）:
  1. 変数で条件を満たす・満たさない選択肢が出る・出ない。同じシーンの前の行で入れた `＄名前` が効く（2.1・2.2）。
  2. 外した選択肢の後ろの行の閉じ方と、チェイントークの中断の判定が書かなかったときと同じ（2.4）。
  3. 全部外れた出力で `【条件に合うシーンが無い：…】`、条件の無い選択肢が残る・選択肢の無い出力では出ない（3.1・3.2）。
  4. `！select（２００００、時間切れ）` の出力が `\![set,choicetimeout,20000]` で飛び先が出ない。続く `OnChoiceTimeout` で `・時間切れ` が走る（ローカル優先・グローバル・前方一致）（4.1・5.3・6.1・6.2）。
  5. 時間切れの飛び先が条件漏れで失敗表記、名前が無ければ 204（6.3・6.4）。
  6. 選択肢を返した後で別の中身のある応答を返すと、次の `OnChoiceTimeout` は飛び先を走らせず `＊OnChoiceTimeout` へ（6.6・6.7）。飛び先と `＊OnChoiceTimeout` の両方があれば飛び先（6.8）。
  7. Lua の `act:choice_timeout(20000, "時間切れ")` が DSL と同じ（7.1・7.2）。
- `validate_parity_test.rs`: 「ParityTests」のとおり（8.5）。
- `validate_report_test.rs`・`validate_scenes_test.rs`: `choice-timeout-target-missing` の重さ・位置・文、選択肢の条件の `cond-var-unassigned`、時間の大小で何も出ない（8.2〜8.4）。
- `semantic_token_test.rs`・`tmGrammar.test.ts`: 条件の色・条件の無い行と `！select` の色が今のまま（9.1〜9.3）。

### 文書と見本の検査

- `book/tools/tutorial-check.mjs`（辞書と入門の写しの逐語一致）、hello-pasta の辞書が CRLF のまま（`.gitattributes`）、`book/tools/gen-skill-refs.mjs` の再生成で差分が無いこと、マニュアルの色付けの自己テスト（10.1〜10.3・10.8）。

### x86・x64

- 新しいテストはどれも両方のターゲットで走らせる。値は `i32` に収まる範囲（20000 など）で書き、期待値が分かれる所が出たら `cfg(target_pointer_width)` で期待値を分ける（省かない）（12.6）。

## Migration Strategy

- 破壊的変更は `！select` と `act:choice_timeout` の数の意味だけ（秒 → ミリ秒）。今の `！select（１０）` は 10 ミリ秒になる。追従は辞書の数を 1000 倍にするだけ。
- 同じ変更で見本・入門・マニュアルを直す。完了の作業（`/kiro-complete`）で、`.kiro/steering/roadmap.md` の「次のリリースへの申し送り」に、`v{最新の版}` の後の 1 項目として、破壊的変更であること・前後の例（`！select（１０）` → `！select（１００００）`、`act:choice_timeout(10)` → `act:choice_timeout(10000)`）・PR の番号・見どころの候補（選択肢の行の条件・時間切れの飛び先）を書く（11.1〜11.3）。
- 進め方: 特性化テストを先に置き、1 抽出 = 1 検証 = 1 コミット（振り分けの取り出し・`scene_cond.rs` の芯の寄せ・`scene_attr_from_item` の移動は、それぞれ振る舞いを変えないコミットにする）。

## 設計ディスカッションで閉じた事（2026-12-07）

- 時間切れの記憶を変えるのは、ID が `On` で始まる要求だけ（さくらスクリプトでない 200 で消さない）。
- 控えるのは、同じ出力に選択肢がある `！select` だけ（選択肢の無い出力の飛び先は覚えない。マニュアルに「時間切れの飛び先は選択肢と一緒に使う」と書く）。
- `OnChoiceSelect`・`OnChoiceSelectEx` が届いたら記憶を消す。
- 負の小数は 0 へ向けて切り捨て、`string.format("%d")` で文字にする。
- 選択肢の trace の文は `Choice excluded by condition`。`！select` の 2 つ目の空の `「」` は誤り。Lua の `act:choice_timeout` の飛び先が文字列でも nil でもなければ Lua のエラー。VSCode では宣言に属性の色を付けない。
- 振り分けの取り出しの特性化テストは、今ある `choice_select_test.lua` に置く。
- 選択肢が全部外れたときの失敗表記の主語は、外した選択肢の飛び先を `＠？` 付きで `・` でつないだ文字（`【条件に合うシーンが無い：＠？手を振る・帰る（＊放課後）】`）。通し番号の付いた登録名は見せない。
