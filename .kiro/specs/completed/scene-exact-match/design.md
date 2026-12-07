# Design Document: scene-exact-match

## Overview

**Purpose**: ゴースト作者が、呼びたいシーンだけを名前どおりに呼べるようにする。`＞＞名前` でいつも完全一致の Call を書け、`pasta.toml` の `[scene] match = "exact"` でゴースト全体のシーン探しを完全一致にでき、既定の前方一致のままでも SHIORI イベントの受け口が「イベント ID ＋ 半角英大文字」で続く別のイベントのシーンを拾わなくなる。

**Users**: 名前が前後で続く SHIORI イベント（`OnInstallComplete`／`OnInstallCompleteAll`、`OnMouseClick`／`OnMouseClickEx`）のシーンを書く作者と、番号で場面を呼ぶノベルの作者（`novel-talk-flow` は `match = "exact"` を入れるだけになる）。

**Impact**: シーンの比べ方を「呼び方の種類」から決める所を、Rust の `SearchContext` の 1 か所に集める。Lua の各入口は種類（無し・`"exact"`・`"event"`）を末尾の引数で運ぶだけにする。既定のモードでは、`SCENE.co_exec`（イベントの受け口）の候補から英大文字の続きを外すことだけが変わる（破壊的変更）。

### Goals
- `＞＞名前`（全角・半角の組み合わせ 4 通り）を、静的な名前・動的な Call・引数つきのすべてで受け、5 段の検索の 2・5 段目を完全一致にする。
- `[scene] match` を pasta.dll と `pasta_check` で同じ規則・同じ文言で読み、完全一致のモードで `＞`・受け口・OnTalk と時報・選択肢・`OnPastaCallFunction`・`＠シーン数`・Lua の前方一致の検索をそろえて完全一致にする。
- 既定のモードの受け口だけに英大文字の規則を当て、外すものが無い名前では今の順送りをそのまま保つ。
- 既存の部品（`select_from_cache`・`SceneCacheKey`・別名表・条件の述語・失敗表記）を迂回せずに使う。

### Non-Goals
- 単語 `＠` の完全一致、選択肢 `＠？` 専用の完全一致の書き方。
- 条件の書き方そのもの（`scene-condition-attributes`）、同じ名前の選び方（`scene-pick-modes`）、別名表の規則（`recommend-menu-scenes`）の変更。
- 完全一致の検索の部品の作り直し、もともと完全一致の入口（`co_exec_exact` の各所）の変更。
- `pasta_check` による英大文字の規則で外れるシーンの注意（6.7）。
- areka の変更（さくらスクリプトの出力は変わらない）。

## Boundary Commitments

### This Spec Owns
- DSL の `＞＞` の文法・AST の印（`CallScene.exact`）・生成コードでの運び方（`act:call` の 3 つ目の引数 `attrs` の `exact`）。
- シーンの比べ方の種類 `SceneMatch`（前方一致・完全一致・英大文字の続きを外した前方一致）と、その候補の集め方・順送りの鍵の選び方（`SceneTable`）。
- `[scene] match` の値の型 `SceneMatchMode` と、その誤りの文言（`pasta_core`）、pasta.dll と `pasta_check` の読み込み、ランタイムへの配線。
- 「呼び方の種類 × モード → 比べ方」の対応（`SearchContext` の 1 か所）と、Lua の検索の道（`find_act_handler`・`SCENE.search`・`SEARCH:search_scene`）で種類を運ぶ末尾の引数。
- `SCENE.co_exec` を「受け口の探し方」にすること（`act:find_scene` の約束は変えない）。
- `pasta_check validate` の `＞＞`・モードの飛び先の検査と `config-scene-match`、TextMate 文法の `＞＞`、マニュアルと生成スキルの references。

### Out of Boundary
- 条件の述語・`＆優先`・`unmet` の判定（`scene-condition-attributes` の部品をそのまま使う）。
- `select_from_cache` の中の選び方（重み・順番・選び方の注意）。鍵を渡すだけで中は触らない。
- 別名表の読み方と置き換えの規則。置き換えの後に比べ方を当てるだけ。
- 単語の検索（`search_word`）、`co_exec_exact`・`get_exact`・`search_local_scene_exact` の道、REG のハンドラの呼ばれ方。
- LSP の意味の色分けの仕組み（`call_scene` の span をそのまま使うので変更しない）。

### Allowed Dependencies
- 依存の向きは `pasta_core` → `pasta_dsl` → `pasta_lua`（Rust と `pasta_scripts`）→ `pasta_shiori`、`pasta_check` → `pasta_core`・`pasta_dsl`。逆向きの依存を作らない。
- `pasta_core` は `toml` に依存しない。設定の値は既存の `WrittenValue` で受ける。
- 新しい外部クレート・npm パッケージは足さない。

### Revalidation Triggers
- `SEARCH:search_scene` の 5 つ目の引数・`SCENE.search` の 4 つ目の引数・`find_handler` の 5 つ目の引数（`how`）の値の集合や意味を変えたとき（Lua の差し替えを書くテストと作者の Lua）。
- `act:call`／`act:call_restore` の `attrs.exact` の約束を変えたとき（生成コードとキャッシュ済みの Lua）。
- `SceneCacheKey` の構成や「外すものが無ければ前方一致の鍵」の規則を変えたとき（`scene-pick-modes` の順番の続き）。
- `[scene]` の表にキーを足すとき（`SceneSection` のプローブが pasta.dll と `pasta_check` の 2 か所にある）。
- `SCENE.co_exec` の探し方を変えたとき（`novel-talk-flow`・イベントの既定のハンドラを足す spec）。

## Architecture

### Existing Architecture Analysis

- Call（`＞`）とイベントの受け口（`SCENE.co_exec`）は、今は同じ `act:find_scene`／`act:call` → `find_handler("scene", key)` → `find_act_handler` → `search_dictionary` → `SCENE.search` → `SEARCH:search_scene` を通る。受け口の 7 か所（`no_entry`・`boot`・`sys_resume`・撫で・つつきの 9 段目・`OnChoiceSelectEx`・おすすめメニューのイベント・OnTalk と時報の `create_scene_thread`）は全部 `SCENE.co_exec` を呼ぶ。
- 選択肢の飛び先は `choice_select.lua` が `SCENE.search` を直接呼び、`OnPastaCallFunction` は `act:find_handler("scene", name)` を呼ぶ。
- Rust の `SearchContext::search_scene_by` が別名の置き換え・`sanitize_name`・`SceneTable` の解決・`warn_pick_fallback`・`unmet` の区別を 1 か所で行う。比べ方は `exact: bool` の 2 値。
- `SceneTable` は前方一致（`collect_scene_candidates`）と完全一致（`prefix_index.get`）を持ち、どちらも `select_from_cache` で選ぶ。順送りの鍵 `SceneCacheKey` は `exact: bool` で 2 つを分ける。
- `[scene]` は pasta.dll（`loader/config/sections.rs`）と `pasta_check`（`validate/config.rs`）の 2 つのプローブで読み、`alias` だけを見る。別名表は `RuntimeConfig` → `search::register`（VM の初期化）と `register_finalize_scene`（`finalize_scene` の作り直し）の 2 か所へ同じ表を渡す。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph LuaEntries
        CallGen[Generated act call]
        CoExec[SCENE co_exec]
        Choice[choice_select]
        ExtCall[OnPastaCallFunction]
        UserLua[Author Lua]
    end
    subgraph LuaSearchPath
        ActCall[act call]
        FindHandler[find_act_handler]
        SceneSearch[SCENE search]
    end
    subgraph RustSearch
        Ctx[SearchContext scene_match]
        Table[SceneTable resolve_scene_id_by]
        Select[select_from_cache]
    end
    subgraph Config
        Mode[SceneMatchMode]
        DllCfg[PastaConfig]
        CheckCfg[pasta_check config]
    end
    CallGen --> ActCall
    UserLua --> ActCall
    ActCall --> FindHandler
    CoExec --> FindHandler
    ExtCall --> FindHandler
    FindHandler --> SceneSearch
    Choice --> SceneSearch
    UserLua --> SceneSearch
    SceneSearch --> Ctx
    Ctx --> Table
    Table --> Select
    DllCfg --> Mode
    CheckCfg --> Mode
    DllCfg --> Ctx
```

**Architecture Integration**:
- **Selected pattern**: 方式 C（ギャップ分析 5 章）。比べ方の決定はモードを持つ `SearchContext` の 1 か所、Lua は呼び方の種類を末尾の引数で運ぶだけ、`act:find_scene` の約束は変えない。
- **Domain boundaries**: 文法と生成（`pasta_dsl`・`code_gen`）は「`＞＞` と書いた」事実だけを運ぶ。Lua は「どの入口から呼んだか」だけを運ぶ。Rust の `SearchContext` が「モードと種類から比べ方」を決め、`SceneTable` が「比べ方から候補と順送りの鍵」を決める。
- **Existing patterns preserved**: 別名表と同じ設定の配線（2 か所の登録へ同じ値）、`pasta_core` に置いた共通の型と文言を pasta.dll と `pasta_check` で使う形（`SceneAliasTable`・`CueAliasTable`）、末尾の引数を足すだけで既存の Lua の差し替えが動き続ける形。
- **New components rationale**: `SceneMatch` は 3 つの比べ方と順送りの鍵を 1 つの値で表す（`exact: bool` の置き換え）。`SceneMatchMode` は設定の 2 値と誤りの文言を 2 つのクレートで共有する。
- **Steering compliance**: 生成コードはモードに依らない（トランスパイルのキャッシュの指紋を変えない）。コードのコメントは spec を参照しない。x86・x64 で差の出る計算は無い（テストを幅で分けない）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 文法 | pest（既存） | `call_exact_marker` の規則 | 新しい依存なし |
| 検索・設定（Rust） | `pasta_core`・`pasta_lua`（mlua、LuaJIT） | `SceneMatch`・`SceneMatchMode`・`SearchContext` | `toml` は `pasta_lua`・`pasta_check` だけが使う |
| ランタイム（Lua） | `pasta_scripts`（LuaJIT 2.1） | 種類の受け渡し | 末尾の引数の追加だけ |
| 検査 | `pasta_check`（WASM 版を VS Code が使う） | 飛び先の検査・設定の誤り | R7.3 は同じ核で自動的にそろう |
| エディタ・マニュアル | TextMate 文法 1 本（VS Code・pasta-recipe・マニュアルの着色が共有） | `＞＞` の着色 | — |

## File Structure Plan

### Modified Files

**文法・AST・生成**
- `crates/pasta_dsl/src/parser/grammar.pest` — `call_exact_marker = { gt ~ gt }` を足し、`call_scene` の頭を `(call_exact_marker | call_marker)` にする。
- `crates/pasta_dsl/src/parser/ast/action.rs` — `CallScene` に `exact: bool` を足す。
- `crates/pasta_dsl/src/parser/parse_action.rs` — `Rule::call_exact_marker` で `exact = true`。
- `crates/pasta_lua/src/code_gen/element_gen.rs` — `generate_call_scene` の 3 つ目の引数を、`exact` なら `{exact = true}`、そうでなければ今の `{}` にする。
- `crates/pasta_lua/src/code_gen/element_gen_tests.rs`・`scope_gen_tests.rs` — `CallScene` の構造体リテラルに `exact: false` を足し、`＞＞` の生成のテストを足す。

**比べ方の部品（`pasta_core`）**
- `crates/pasta_core/src/registry/scene_table.rs` — `SceneMatch` を足し、`SceneCacheKey.exact: bool` を `how: SceneMatch` に置き換える。`collect_candidates_by`・`resolve_scene_id_by` を足し、`resolve_scene_id_unified`・`resolve_scene_id_exact` はそれへ委ねる（署名と挙動は変えない）。
- `crates/pasta_core/src/registry/scene_match_mode.rs`（新規） — `SceneMatchMode` と `SceneMatchError`（誤りの文言の唯一の出所）。
- `crates/pasta_core/src/registry/mod.rs`・`crates/pasta_core/src/lib.rs` — `SceneMatch`・`SceneMatchMode`・`SceneMatchError` を公開する。
- `crates/pasta_core/src/registry/scene_table_match_tests.rs`（新規） — 英大文字の規則と鍵の共有の単体テスト（既存の 3 本と同じく `scene_table.rs` から `#[path]` で読む子モジュール）。

**設定とランタイムへの配線（`pasta_lua`）**
- `crates/pasta_lua/src/loader/config/sections.rs` — `SceneSection` に `match` を `Option<toml::Spanned<toml::Value>>` で足す。
- `crates/pasta_lua/src/loader/config/mod.rs` — `PastaConfig.scene_match` と `parse_scene_match`（誤りは行番号つきの読み込みエラー）。
- `crates/pasta_lua/src/loader/mod.rs` — `RuntimeConfig` に `.with_scene_match(config.scene_match)` を渡す。
- `crates/pasta_lua/src/runtime/runtime_config.rs` — `scene_match` 欄と `with_scene_match`。
- `crates/pasta_lua/src/runtime/mod.rs`・`runtime/factory.rs`・`runtime/finalize.rs` — 別名表と同じく、VM の初期化と `finalize_scene` の 2 つの登録へ同じモードを渡す。
- `crates/pasta_lua/src/search/mod.rs` — `loader`・`register` にモードの引数を足す。
- `crates/pasta_lua/src/search/context.rs` — モードの欄、`scene_match`（種類×モード→比べ方）、`search_scene_by`・`count_scene_by` を `SceneMatch` で受ける、Lua の `search_scene` の 5 つ目の引数。

**Lua の検索の道（`pasta_scripts`）**
- `crates/pasta_lua/pasta_scripts/pasta/act.lua` — `search_dictionary`・`find_act_handler` に `how` を足し、`ACT_IMPL.call` が `attrs.exact` から `"exact"` を選び、失敗表記の主語を `＞＞名前` にする。
- `crates/pasta_lua/pasta_scripts/pasta/actor.lua` — `PROXY_IMPL.find_handler` が `how` を渡す。
- `crates/pasta_lua/pasta_scripts/pasta/scene.lua` — `SCENE.search` に `how` を足し、`SCENE.co_exec` は `act:find_handler("scene", name, nil, "event")` で探す。

**検査（`pasta_check`）**
- `crates/pasta_check/src/validate/config.rs` — `SceneSection` のプローブに `match`、`read_scene_match`、`GhostConfig.scene_match`。
- `crates/pasta_check/src/validate/report.rs` — `FindingKind::ConfigSceneMatch`（`config-scene-match`・誤り・飛び先の検査を省く理由「設定」）、`msg::config_scene_match`、`msg::call_target_missing` の `＞＞` の形。
- `crates/pasta_check/src/validate/references.rs` — 候補を `SceneMatch` で集め、`＞＞`・モードで比べ方を選ぶ。
- `crates/pasta_check/src/validate/mod.rs` — `references::check` へモードを渡す。

**エディタ・マニュアル・スキル**
- `editors/vscode/syntaxes/pasta.tmLanguage.json` — `call` の印を `([＞>]{1,2})` にする。
- `editors/vscode/src/test/tmGrammar.test.ts`・`book/tools/highlight/highlight-html-test.mjs` — `＞＞` の着色のテスト。
- `book/src/grammar/call-jump.md`・`book/src/reference/pasta-toml.md`・`book/src/lua/shiori-events.md` — R8.1〜8.3 の本文。
- `book/src/grammar/markers.md`・`book/src/lua/modules/pasta-search.md`・`book/src/lua/script-api.md`・`book/src/debug/validate.md` — 印の表、`search_scene` の 5 つ目の引数とモード、`act:call` の `attrs.exact`・`find_scene` とモード、`config-scene-match`。
- `book/src/internals/internal-modules.md`・`book/src/internals/execution-model.md`・`book/src/internals/registry-search.md` — 内部設計パートの今の動きの記述（`SCENE.co_exec` は `act:find_scene` で探す、`SceneCacheKey` の `exact`、`search_scene` の引数）を、「`SCENE.co_exec` は受け口の探し方、`act:find_scene` は `＞` の探し方」と `SceneMatch` の鍵に合わせて書き直す。
- `.kiro/steering/grammar.md` — 印の早見表の Call の行に `＞＞` を足す。
- 生成スキルの `references/` — `book/tools/gen-skill-refs.mjs` で作り直す（手で書かない）。

**テスト**
- `crates/pasta_dsl/tests/exact_call_parse_test.rs`（新規） — `＞＞` の 4 つの印・静的・動的・引数・誤り。
- `crates/pasta_lsp/tests/diagnostics_test.rs` — `＞＞` だけの行の誤りの桁を 3→4 に直す（文は同じ。実験で確認済み）。
- `crates/pasta_lua/src/loader/config_tests.rs` — `[scene] match` の読み込みと誤り。
- `crates/pasta_lua/tests/search/scene_match_search_test.rs`（新規） — `SearchContext` のモード・種類・別名・条件・数。
- `crates/pasta_lua/tests/lua_specs/scene_match_test.lua`（新規）と `scene_registry_test.lua`（`SCENE.co_exec` の差し替えの act に `find_handler` を足す） — Lua の道の受け渡し。
- `crates/pasta_lua/tests/scene_exact_match_e2e_test.rs`（新規） — 辞書からの e2e（両モード）。
- `crates/pasta_check/tests/validate_exact_match_test.rs`（新規） — 検査。

## System Flows

```mermaid
sequenceDiagram
    participant Entry as Lua entry
    participant Act as find_act_handler
    participant Scene as SCENE search
    participant Ctx as SearchContext
    participant Table as SceneTable
    Entry->>Act: mode scene, key, how
    Act->>Act: L1 current scene
    Act->>Scene: L2 key, local scope, act, how
    Scene->>Ctx: search_scene name gsn var save how
    Ctx->>Ctx: scene_match from how and mode
    Ctx->>Table: resolve_scene_id_by key how cond
    Table-->>Ctx: id or NotFound or Unmet
    Ctx-->>Scene: names or nil or unmet
    Act->>Act: L3 method, L4 GLOBAL
    Act->>Scene: L5 key, global, act, how
```

**比べ方の対応**（`SearchContext::scene_match`。表の外の値は Lua のエラー）:

| `how`（Lua） | 入口 | モード `prefix` | モード `exact` |
|---|---|---|---|
| `nil` | `＞`・`act:call`・`act:find_scene`・`OnPastaCallFunction`・選択肢・`SCENE.search`・`SEARCH:search_scene`・`＠関数（）` の L2/L5・`count_scene` | `Prefix` | `Exact` |
| `"exact"` | `＞＞`（`attrs.exact`）・`search_scene_exact`・`count_scene_exact` | `Exact` | `Exact` |
| `"event"` | `SCENE.co_exec`（受け口 7 か所・OnTalk・時報 4 つの名前・作者の Lua からの呼び出し） | `PrefixNoUpper` | `Exact` |

**候補と鍵**（`SceneTable::resolve_scene_id_by`）:

```mermaid
flowchart TB
    Start[key and how] --> Kind{how}
    Kind -->|Prefix| P[prefix range]
    Kind -->|Exact| E[key equals]
    Kind -->|PrefixNoUpper| U[prefix range minus ASCII uppercase continuation]
    U --> Removed{any removed}
    Removed -->|no| PKey[cache key Prefix]
    Removed -->|yes| UKey[cache key PrefixNoUpper]
    P --> PKey
    E --> EKey[cache key Exact]
    PKey --> Sel[select_from_cache]
    UKey --> Sel
    EKey --> Sel
```

- 候補が 0 なら（外した後を含む）`SceneNotFound`。条件の述語には混ぜないので、外した結果は `unmet` にならない（5.4）。
- 「外すものが無ければ前方一致の鍵」: 候補の集合は読み込みの後に変わらないので、名前ごとに常に同じ鍵になる。外すものの無い名前（`OnTalk` に英大文字の続きが無い辞書など）は、今と同じく `＞OnTalk`・`＞会話` と順送りを共有する（9.3）。外したときだけ別の鍵なので、`＞` の前方一致と交互に起きても外したシーンは選ばれない（5.5）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | `＞＞名前` を完全一致の Call として読む | Grammar・CallAst・CallCodeGen | `call_exact_marker`・`CallScene.exact` | — |
| 1.2 | 全角・半角の 4 通り | Grammar | `gt ~ gt` | — |
| 1.3 | 静的・動的・引数 | Grammar・CallCodeGen | `call_scene` の後半は共通 | — |
| 1.4 | 途中・末尾、引数と値の扱いは `＞` と同じ | CallCodeGen・ActCall | `act:call`／`act:call_restore` の `attrs` | 比べ方の対応 |
| 1.5 | 名前の無い `＞＞` は構文エラー | Grammar | PEG の失敗（位置は 2 つ目の印の後ろ） | — |
| 1.6 | `＞＞＞` は構文エラー | Grammar | 同上 | — |
| 2.1 | 5 段の 2・5 段目を完全一致 | ActLookup・SceneSearchContext・SceneTableMatch | `how = "exact"` → `Exact` | シーケンス |
| 2.2 | 1・3・4 段目は今のまま | ActLookup | `find_act_handler` の L1/L3/L4 を変えない | — |
| 2.3 | 別名の置き換えの後に完全一致 | SceneSearchContext | `search_scene_by` の順（別名→揃え→比べ方） | — |
| 2.4 | シャッフル・重み・順番・注意のログ | SceneTableMatch | `select_from_cache`・`warn_pick_fallback` | 候補と鍵 |
| 2.5 | 順送りを前方一致と別に持つ | SceneTableMatch | `SceneCacheKey.how = Exact` | 候補と鍵 |
| 2.6 | 条件と `＆優先` | SceneSearchContext | `search_scene_lua` の述語をそのまま | — |
| 2.7 | 条件漏れは止まるエラー・主語 `＞＞名前` | ActCall | `SCENE_UNMET` の `subject` | — |
| 2.8 | 見つからないは失敗表記と警告・主語 `＞＞名前` | ActCall | `SCENE_NOT_FOUND` の `subject` | — |
| 2.9 | `＞＞` はモードに関係なく完全一致 | SceneSearchContext | `"exact"` はモードを見ない | 比べ方の対応 |
| 3.1 | `match = "exact"` で完全一致 | MatchModeConfig・ConfigWiring | `SceneMatchMode::from_written` | — |
| 3.2 | `"prefix"`・書かない・`[scene]` 無し・見出しだけは前方一致 | MatchModeConfig | `SceneMatchMode::default()` | — |
| 3.3 | 誤った値は読み込みのエラー（値・受けられる値・行番号） | MatchModeConfig | `SceneMatchError`・`; at [scene] match (line N)` | — |
| 3.4 | `[scene.alias]` の読み方を変えない | MatchModeConfig | プローブに欄を足すだけ | — |
| 3.5 | 読み込みで決めて変えない | ConfigWiring | 2 つの登録へ同じ値、生成コードに入れない | — |
| 4.1 | 完全一致のモードの `＞` | SceneSearchContext | `how = nil` → モード | 比べ方の対応 |
| 4.2 | `OnPastaCallFunction` | SceneSearchContext | `find_handler("scene", name)`（変更なし） | 比べ方の対応 |
| 4.3 | 受け口のすべて | SceneCoExec・SceneSearchContext | `how = "event"` → `Exact` | 比べ方の対応 |
| 4.4 | OnTalk と時報 4 つの名前 | SceneCoExec | `create_scene_thread` → `SCENE.co_exec` | — |
| 4.5 | 選択肢（ローカル→グローバル） | SceneSearchContext | `choice_select.lua` の `SCENE.search`（変更なし） | — |
| 4.6 | `＠シーン数` はモードに従い、`シーン数完全一致` は完全一致 | SceneSearchContext | `count_scene`・`count_scene_exact` | — |
| 4.7 | 単語 `＠` は変えない | — | `search_word` を触らない | — |
| 4.8 | もともと完全一致の所は変えない | — | `co_exec_exact` の道を触らない | — |
| 4.9 | 条件・優先・重み・順番と、各受け口の漏れの扱い | SceneSearchContext・SceneCoExec | 述語と `select_from_cache` をそのまま、`co_exec` は `unmet` を捨てる（今のまま） | — |
| 4.10 | Lua の前方一致の検索も完全一致、`search_scene_exact` はそのまま | SceneSearchContext | `how = nil` → モード | 比べ方の対応 |
| 5.1 | 既定のモードの受け口は英大文字の続きを外す | SceneCoExec・SceneTableMatch | `PrefixNoUpper` | 候補と鍵 |
| 5.2 | 英大文字でない続きは残す | SceneTableMatch | 続きの 1 文字目だけを見る | — |
| 5.3 | 照合用の名前で、半角 `A`〜`Z` だけ | SceneTableMatch | `char::is_ascii_uppercase`（揃えた後のキー） | — |
| 5.4 | 外して 0 件は「見つからない」 | SceneTableMatch | `SceneNotFound`（述語に混ぜない） | 候補と鍵 |
| 5.5 | 外したシーンを選ばない | SceneTableMatch | 外したときは `PrefixNoUpper` の鍵 | 候補と鍵 |
| 5.6 | `＞`・選択 ID・`OnPastaCallFunction` に当てない | SceneSearchContext | `how = nil` は `Prefix` | 比べ方の対応 |
| 5.7 | 続きのシーン自身は自分の ID で見つかる | SceneTableMatch | 等しいキーの続きは空で外れない | — |
| 5.8 | REG の呼ばれ方を変えない | — | `SCENE.co_exec` は REG に無いときだけ | — |
| 6.1 | `＞＞` の飛び先が無いと `call-target-missing`（`＞＞名前` の形） | CheckReferences・CheckReport | `msg::call_target_missing(key, exact)` | — |
| 6.2 | 組み込み・ローカル・グローバルにあれば注意しない | CheckReferences | `call_candidates` の順（今のまま） | — |
| 6.3 | 完全一致のモードの `＞` と選択肢 | CheckReferences・CheckConfig | `GhostConfig.scene_match` | — |
| 6.4 | 動的な `＞＞` は検査しない Call として数える | CheckReferences | 今の分岐のまま | — |
| 6.5 | `match` の誤りを pasta.dll と同じ内容で | CheckConfig・CheckReport | `SceneMatchError` の Display を共有 | — |
| 6.6 | `＞＞` を構文エラーにしない | Grammar | 同じ `pasta_dsl` を使う | — |
| 6.7 | 英大文字の規則で外れるシーンに注意を出さない | CheckReferences | 規則を検査に持ち込まない | — |
| 7.1 | 3 つの着色で `＞` の Call と同じ色 | TmGrammar | `([＞>]{1,2})` | — |
| 7.2 | VS Code で構文の診断なし・同じ意味の色 | Grammar・（LSP は変更なし） | `call_scene` の span | — |
| 7.3 | VS Code のゴースト検査が R6 と同じ | CheckReferences・CheckConfig | WASM 版の同じ核 | — |
| 8.1 | `call-jump.md` | ManualDocs | — | — |
| 8.2 | `pasta-toml.md` | ManualDocs | — | — |
| 8.3 | `shiori-events.md` の書き直し | ManualDocs | — | — |
| 8.4 | 生成スキルの references | ManualDocs | `gen-skill-refs.mjs` | — |
| 8.5 | 破壊的変更の記録 | ManualDocs・（完了の PR） | 件名の `!`（`release-notes.ps1` が振り分ける） | — |
| 9.1 | 前方一致のモードの `＞` は今のまま | SceneSearchContext・SceneTableMatch | `Prefix` と鍵は今と同じ | — |
| 9.2 | 前方一致のモードの選択肢は今のまま | 同上 | 同上 | — |
| 9.3 | 受け口は外すことのほかは今のまま | SceneTableMatch | 外すものが無ければ前方一致の鍵 | 候補と鍵 |
| 9.4 | 5 段の順と勝ち負けを変えない | ActLookup | 段の順を変えない | シーケンス |
| 9.5 | 前方一致のモードの `＠シーン数` は今のまま | SceneSearchContext | `count_scene` → `Prefix` | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| Grammar | `pasta_dsl` 文法 | `＞＞` を読む | 1.1, 1.2, 1.3, 1.5, 1.6, 6.6, 7.2 | pest (P0) | State |
| CallAst | `pasta_dsl` AST・パーサ | 完全一致の印を持つ | 1.1, 1.3 | Grammar (P0) | State |
| CallCodeGen | `pasta_lua` 生成 | 印を `attrs` で運ぶ | 1.1, 1.3, 1.4 | CallAst (P0) | Service |
| SceneTableMatch | `pasta_core` | 比べ方ごとの候補と鍵 | 2.4, 2.5, 5.1–5.5, 5.7, 9.1–9.3 | select_from_cache (P0) | Service, State |
| MatchModeConfig | `pasta_core`＋読み込み | モードの値と誤りの文言 | 3.1–3.4, 6.5 | WrittenValue (P1) | Service |
| ConfigWiring | `pasta_lua` 読み込み・ランタイム | モードを 2 つの登録へ渡す | 3.5 | MatchModeConfig (P0) | State |
| SceneSearchContext | `pasta_lua` 検索 | 種類×モード→比べ方 | 2.1, 2.3, 2.6, 2.9, 4.1–4.6, 4.9, 4.10, 5.6, 9.5 | SceneTableMatch (P0), 別名表 (P0) | Service |
| ActLookup | `pasta_scripts` act.lua・actor.lua | 種類を 5 段へ運ぶ | 2.1, 2.2, 9.4 | SceneSearchContext (P0) | Service |
| ActCall | `pasta_scripts` act.lua | `attrs.exact` と失敗表記 | 1.4, 2.7, 2.8 | ActLookup (P0), pasta.failure (P1) | Service |
| SceneCoExec | `pasta_scripts` scene.lua | 受け口の探し方 | 4.3, 4.4, 4.9, 5.1, 5.8 | ActLookup (P0) | Service |
| CheckConfig | `pasta_check` | モードの読み込みと誤り | 6.3, 6.5, 7.3 | MatchModeConfig (P0) | Service |
| CheckReferences | `pasta_check` | 比べ方を選んだ飛び先の検査 | 6.1–6.4, 6.7, 7.3 | SceneTableMatch (P0) | Service |
| CheckReport | `pasta_check` | 種類と文言 | 6.1, 6.5 | — | State |
| TmGrammar | エディタ | `＞＞` の着色 | 7.1 | — | — |
| ManualDocs | マニュアル・スキル | 使い方と破壊的変更 | 8.1–8.5 | gen-skill-refs (P1) | — |

### 文法・生成

#### Grammar / CallAst

| Field | Detail |
|-------|--------|
| Intent | `＞＞` を名前つきの規則で読み、AST に印を残す |
| Requirements | 1.1, 1.2, 1.3, 1.5, 1.6, 6.6, 7.2 |

**Responsibilities & Constraints**
- `call_exact_marker = { gt ~ gt }` を足し、`call_scene = { (call_exact_marker | call_marker) ~ (id | call_target_expr) ~ s ~ call_args? }` にする。順序つきの選択なので `＞名前` は `call_marker` に落ちる。2 つの印の間に空白は入れない（今の `＞ 名前` と同じく誤り）。
- `CallScene` に `pub exact: bool` を足す（`＞` は `false`）。
- 実験で確かめた失敗の位置と文（一時的に文法を変えて `pasta_dsl` で解析した）:

| 行 | 今 | 変更後 |
|---|---|---|
| `  ＞＞` | 2:4 `expected id or call_target_expr` | 2:5 同じ文 |
| `  ＞＞＞` | 2:4 同じ文 | 2:5 同じ文 |
| `  ＞` | 2:4 同じ文 | 2:4 同じ文（変わらない） |
| `  ＞ ＞名前` | 2:4 同じ文 | 2:4 同じ文 |

- `call_exact_marker` は失敗の位置より手前で試されるだけなので、文に現れない。

**Implementation Notes**
- Validation: `crates/pasta_lsp/tests/diagnostics_test.rs` の 4 本は桁 3→4 に直す（`test_first_line` と `test_matches_validate_ghost_syntax_finding` は変わらない）。`bare_string_test.rs` の `double_call_marker_is_error` はそのまま通る。
- Risks: 並走する `cue-command-runtime`・`choice-condition-timeout` も `grammar.pest` を触る（行が違うので衝突は小さい）。

#### CallCodeGen

| Field | Detail |
|-------|--------|
| Intent | `＞＞` を `act:call`／`act:call_restore` の 3 つ目の引数で運ぶ |
| Requirements | 1.1, 1.3, 1.4 |

**Contracts**: Service [x]

##### Service Interface
```text
末尾:  return act:call(SCENE.__global_name__, <key>, <attrs>, <args>)
途中:  act:call_restore(SCENE.__global_name__, <key>, <attrs>, <args>)
<attrs> = "{exact = true}"   … CallScene.exact
        = "{}"               … それ以外（今と同じ）
```
- Postconditions: `<key>`（静的な文字列・`act:call_key(…)`）と `<args>` の評価の順は今と同じ。`＞` の生成コードは 1 字も変わらない。
- Invariants: 生成コードはモードに依らない（トランスパイルのキャッシュの指紋を変えない）。

### 比べ方の部品（`pasta_core`）

#### SceneTableMatch

| Field | Detail |
|-------|--------|
| Intent | 比べ方ごとに候補を集め、順送りの鍵を決めて `select_from_cache` へ渡す |
| Requirements | 2.4, 2.5, 5.1, 5.2, 5.3, 5.4, 5.5, 5.7, 9.1, 9.2, 9.3 |

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
/// シーン名の比べ方
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SceneMatch {
    Prefix,
    Exact,
    /// 前方一致から、探すキーのすぐ後ろが半角英大文字のキーを除く
    PrefixNoUpper,
}

impl SceneTable {
    /// 読むだけ。巡回の控えも条件も通さない（検査と数で使う）
    pub fn collect_candidates_by(
        &self, module_name: &str, key: &str, how: SceneMatch,
    ) -> Result<Vec<SceneId>, SceneTableError>;

    /// 候補を集め、鍵を決めて 1 つ選ぶ
    pub fn resolve_scene_id_by(
        &mut self, module_name: &str, key: &str, how: SceneMatch, cond: Option<CondFn<'_>>,
    ) -> Result<SceneId, SceneTableError>;
}
```
- Preconditions: `key` は照合用の名前（`sanitize_name` 済み・別名の置き換え済み）。空なら `InvalidScene`（今と同じ）。
- 範囲: `module_name` が空ならグローバル（`:` で始まるキーを除く）、そうでなければ `:{module_name}:{key}` の配下だけ（今の 2 つの関数と同じ）。
- `PrefixNoUpper`: 前方一致の範囲のキー `k` について、`k[prefix.len()..]` の最初の文字が `is_ascii_uppercase` なら除く（`prefix` はローカルなら `:{module}:{key}`）。全角の英大文字は除かない。等しいキーは続きが空なので残る。
- Postconditions: 候補が 0（外した後を含む）なら `SceneNotFound`。条件を満たす候補が無ければ `NoMatchingScene`（今と同じ）。
- 鍵: `Prefix`→`Prefix`、`Exact`→`Exact`、`PrefixNoUpper` は 1 つでも除いたら `PrefixNoUpper`、除かなければ `Prefix`。
- 既存の `resolve_scene_id_unified`・`resolve_scene_id_exact`・`collect_scene_candidates` は署名も挙動も変えず、`*_by` へ委ねる。

##### State Management
- `SceneCacheKey { module_name, search_key, how: SceneMatch, owning_local }`（`exact: bool` の置き換え。`resolve_global_owning_local_exact` は `Exact`）。`last_orders` も同じ鍵。
- 読み込みの後に候補の集合は変わらないので、鍵の選び方は名前ごとに常に同じ（共有しても候補のずれは起きない）。

**Implementation Notes**
- Validation: 既存の `scene_table_*_tests.rs` は無修正で通ることを確かめる（鍵の置き換えの回帰）。
- Risks: `select_from_cache` は「同じ鍵なら候補の一致を確かめない」ので、鍵の規則を崩すと外したシーンが選ばれる。単体テストで交互の呼び出しを固定する。

#### MatchModeConfig

| Field | Detail |
|-------|--------|
| Intent | `[scene] match` の値と、誤りの文言の唯一の出所 |
| Requirements | 3.1, 3.2, 3.3, 3.4, 6.5 |

**Contracts**: Service [x]

##### Service Interface
```rust
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SceneMatchMode {
    #[default]
    Prefix,
    Exact,
}

impl SceneMatchMode {
    /// "prefix" と "exact" だけ（大文字・小文字を区別する）
    pub fn from_written(value: &WrittenValue) -> Result<Self, SceneMatchError>;
    /// Call・選択肢の比べ方（exact は ＞＞）。pasta.dll と pasta_check の両方がここを呼ぶ
    pub fn for_call(self, exact: bool) -> SceneMatch;
    /// 受け口の比べ方（Prefix なら PrefixNoUpper、Exact なら Exact）
    pub fn for_event(self) -> SceneMatch;
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("[scene] match は \"prefix\" か \"exact\" で書いてください: {found}が書かれています")]
pub struct SceneMatchError { pub found: String }
```
- `found`: 文字列なら `"Exact"` のように引用符つき、そのほかは型の名前（整数・浮動小数点数・真偽値・配列・表・日時）。型の名前の対応表は `pasta_lua` と `pasta_check` に 1 つずつ既にあるので、3 つ目の写しを作らない置き方を実装のタスクで決める。
- pasta.dll は `"{e}; at [scene] match (line {n})"` の読み込みエラー（別名表と同じ形の位置の付け方）。`pasta_check` は同じ Display を `config-scene-match` の文にし、行を Finding の行に入れる。
- `match` を書かないとき（`[scene]` が無い・見出しだけ・`alias` だけ）は `Prefix`。`alias` の読み方は変えない。

**Implementation Notes**
- TOML の落とし穴: `[scene.alias]` の後ろに書いた `match = "exact"` は `scene.alias.match` になり、今の別名表の型の誤りとして読み込みが止まる（黙って前方一致にはならない）。マニュアルの例は `[scene]` の `match` を `[scene.alias]` より先に書く形で示す（OPEN QUESTION 4）。

### 設定の配線（`pasta_lua`）

#### ConfigWiring

| Field | Detail |
|-------|--------|
| Intent | 読んだモードを、VM の初期化と `finalize_scene` の 2 つの `@pasta_search` の登録へ同じ値で渡す |
| Requirements | 3.5 |

**Contracts**: State [x]

##### State Management
- `PastaConfig.scene_match: SceneMatchMode`（`parse_scene_match` が `SceneSection.match` から作る）→ `loader/mod.rs` で `RuntimeConfig::with_scene_match` → `PastaLuaRuntime` の初期化の `search::register(lua, scenes, words, aliases, mode)` と、`register_finalize_scene(lua, aliases, mode)` のクロージャ。
- `RuntimeConfig` の既定は `Prefix`（`new`・`full`・`minimal`・`from_libs`）。
- 変える署名: `search::loader`・`search::register`・`finalize_scene_impl`・`register_finalize_scene` にモードの引数を足す。テストの呼び出し（`e2e_helpers.rs`・`finalize_scene_test.rs`・`scene_search_test.rs` など）は `SceneMatchMode::default()` を渡す機械的な直し。
- `TranspilerConfig` とトランスパイルのキャッシュの指紋は変えない（生成コードがモードに依らない）。

### 検索（`pasta_lua` の Rust）

#### SceneSearchContext

| Field | Detail |
|-------|--------|
| Intent | 呼び方の種類とモードから比べ方を決める唯一の所 |
| Requirements | 2.1, 2.3, 2.6, 2.9, 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.9, 4.10, 5.6, 9.5 |

**Contracts**: Service [x]

##### Service Interface
```rust
impl SearchContext {
    pub fn with_match_mode(self, mode: SceneMatchMode) -> Self;

    /// how: None = ＞ と同じ（モードどおり）、"exact" = いつも完全一致、
    /// "event" = 受け口（prefix なら PrefixNoUpper、exact なら Exact）
    fn scene_match(&self, how: Option<&str>) -> Result<SceneMatch, SearchError>;

    pub fn search_scene(&mut self, name: &str, gsn: Option<&str>)
        -> Result<Option<(String, String)>, SearchError>;      // モードどおり
    pub fn search_scene_exact(&mut self, name: &str, gsn: Option<&str>)
        -> Result<Option<(String, String)>, SearchError>;      // いつも Exact
    pub fn search_scene_where(&mut self, name: &str, gsn: Option<&str>,
        how: SceneMatch, cond: CondFn<'_>) -> Result<SceneLookup, SearchError>;
    pub fn count_scene(&self, name: &str) -> Result<usize, SearchError>;        // モードどおり
    pub fn count_scene_exact(&self, name: &str) -> Result<usize, SearchError>;  // いつも Exact
}
```
```text
Lua:
SEARCH:search_scene(name, gsn?, var?, save?, how?)
  -> global_name, local_name | nil | nil, "unmet"
  how: nil | "exact" | "event"（ほかの値は Lua のエラー "invalid scene match kind"）
SEARCH:search_scene_exact(name, gsn?, var?, save?)   … 変わらない
SEARCH:count_scene(name) / count_scene_exact(name)   … 上の Rust と同じ
```
- `search_scene_by(name, gsn, how: SceneMatch, cond)` の順は今のまま: グローバルなら別名の置き換え → `sanitize_name` → `resolve_scene_id_by` → `warn_pick_fallback` → `Found`／`Unmet`／`NotFound`（置き換えて見つからなければ今の警告）。
- `count_scene_by(name, how)` は `collect_candidates_by("", key, how)` の数（完全一致の数え方の独自の絞り込み `split_registered_name` はやめ、`prefix_index` の等しいキーに寄せる。結果は同じ）。
- `scene_match` は `how` の文字列を読んで `SceneMatchMode::for_call`／`for_event` を呼ぶだけで、対応の表を自分では持たない（`pasta_check` と写しを作らない）。
- Invariants: `"exact"` はモードを見ない（2.9）。`nil` は受け口の規則を当てない（5.6）。条件の述語は比べ方に関係なく同じ形で渡す（2.6・4.9）。

**Implementation Notes**
- Integration: 引数の型 `SceneSearchArgs` は `search_scene_exact` 用に 4 つのまま残し、`search_scene` は 5 つ目に `Option<String>` を足した型で受ける。
- Risks: `SEARCH:search_scene` は作者の Lua から呼べる公開の API で、完全一致のモードでは意味が変わる（4.10 で決めたとおり。マニュアル `pasta-search.md` に書く）。

### Lua の検索の道（`pasta_scripts`）

#### ActLookup

| Field | Detail |
|-------|--------|
| Intent | 呼び方の種類を、5 段の 2・5 段目へ末尾の引数で運ぶ |
| Requirements | 2.1, 2.2, 9.4 |

**Contracts**: Service [x]

##### Service Interface
```lua
---@param how nil|"exact"|"event"
function ACT_IMPL.find_act_handler(self, mode, key, skip_methods, how) end
ACT_IMPL.find_handler = ACT_IMPL.find_act_handler
function PROXY_IMPL.find_handler(self, mode, key, skip_methods, how) end -- act へそのまま渡す
local function search_dictionary(SEARCH, mode, key, scene_name, act, how) end
-- scene/expr: SCENE.search(key, scene_name, act, how)、word: 今のまま
```
- L1・L3・L4 と段の順、L2 の `unmet` で L3〜L5 へ進むことは変えない（2.2・9.4）。
- `expr` モード（`＠関数（）` の L2/L5）は `how` を渡さないので、モードどおりになる（OPEN QUESTION 3）。
- 引数を末尾に足すので、`find_handler` をインスタンスで差し替えるテストや、`SCENE.search`・`@pasta_search` の差し替えはそのまま動く。

#### ActCall

| Field | Detail |
|-------|--------|
| Intent | `attrs.exact` を `how = "exact"` に直し、失敗表記の主語を書いた形にする |
| Requirements | 1.4, 2.7, 2.8 |

**Contracts**: Service [x]

##### Service Interface
```lua
---@param attrs table|nil { exact = true } なら完全一致の Call（＞＞）。ほかの欄は読まない
function ACT_IMPL.call(self, global_scene_name, key, attrs, ...) end
function ACT_IMPL.call_restore(self, global_scene_name, key, attrs, ...) end -- attrs を call へ渡す（今のまま）
function ACT_IMPL.find_scene(self, key, global_scene_name, attrs) end       -- 変えない（find_handler("scene", key)）
```
- `local how = attrs and attrs.exact and "exact" or nil`、`self:find_handler("scene", key, nil, how)`。
- 主語: `(how and "＞＞" or "＞") .. tostring(key)`。完全一致のモードの `＞名前` は `＞名前` のまま（2.8）。警告の文（`act:call - handler not found: …`）は変えない。
- `key == nil`・「呼ばない」印・関数の呼び出し・`restore_scene` の扱いは `＞` と同じ（1.4）。

#### SceneCoExec

| Field | Detail |
|-------|--------|
| Intent | `SCENE.co_exec` を受け口の探し方にする |
| Requirements | 4.3, 4.4, 4.9, 5.1, 5.8 |

**Contracts**: Service [x]

##### Service Interface
```lua
function SCENE.search(name, global_scene_name, act, how) end -- how は SEARCH:search_scene へ
function SCENE.co_exec(act, name, global_scene_name, attrs) end
-- act:find_handler("scene", name, nil, "event") が関数ならコルーチンに包む。そうでなければ nil
```
- 受け口 7 か所と OnTalk・時報 4 つの名前は全部 `SCENE.co_exec` を通るので、呼ぶ側は変えない。作者が REG から呼ぶ `SCENE.co_exec` も同じ探し方になる（要件ディスカッションの結論 1）。
- `unmet` は今どおり捨てる（イベントは見つからないと同じ扱い）。REG にハンドラがあるイベントはここを通らない（5.8）。
- `scene_registry_test.lua` の `SCENE.co_exec` の差し替えの act は `find_scene` でなく `find_handler` を持つ形に直す。

### 検査（`pasta_check`）

#### CheckConfig / CheckReport

| Field | Detail |
|-------|--------|
| Intent | `[scene] match` を pasta.dll と同じ規則と文言で読み、誤りを報告する |
| Requirements | 6.3, 6.5, 7.3 |

**Contracts**: Service [x] / State [x]

- `SceneSection` のプローブに `#[serde(rename = "match")] r#match: Option<Spanned<toml::Value>>` を足し、`read_scene_match(text) -> Result<SceneMatchMode, Vec<Finding>>`。誤りは `FindingKind::ConfigSceneMatch`（code `config-scene-match`・誤り）、文は `SceneMatchError` の Display、行は `match` の値の行。
- `GhostConfig.scene_match`（誤りのときは既定の `Prefix`）。
- `skip_reasons` で `ConfigSceneMatch` を「設定」に入れる（pasta.dll が読み込めない設定のまま飛び先を検査しない。別名表の誤りと同じ）。
- `msg::call_target_missing(key, exact)`: `exact` なら `Call の飛び先「＞＞{key}」が…`、そうでなければ今の文。
- `validate_report_test.rs` の `expected` の網羅の表に 1 行足す（足さないと compile で落ちる作り）。

#### CheckReferences

| Field | Detail |
|-------|--------|
| Intent | 比べ方を選んで飛び先の候補を集める |
| Requirements | 6.1, 6.2, 6.3, 6.4, 6.7, 7.3 |

**Contracts**: Service [x]

```rust
pub(crate) fn check(model: &SceneModel, aliases: &SceneAliasTable, mode: SceneMatchMode,
    parsed: &[(String, PastaFile)], texts: &[(String, FileText)]) -> (Vec<Finding>, usize);
fn local_candidates(table: &SceneTable, registered: &str, key: &str, how: SceneMatch) -> Result<Vec<SceneId>, SceneTableError>;
fn global_candidates(table: &SceneTable, aliases: &SceneAliasTable, key: &str, how: SceneMatch) -> Result<Vec<SceneId>, SceneTableError>;
```
- Call: `how = mode.for_call(call.exact)`（pasta.dll と同じ `SceneMatchMode` の対応を呼ぶ）。順（L2→組み込み→L5）と `call-order-mixed` の判定は今のまま、候補だけが比べ方で変わる。
- 選択肢: `how = mode.for_call(false)`。`On`・`script:` で始まる飛び先を見ないのは今のまま。
- 英大文字の規則（`PrefixNoUpper`）は検査に持ち込まない（6.7）。動的な Call の数え方は今の分岐のまま（6.4）。

### エディタ・マニュアル

#### TmGrammar（summary）
- `call` の `match` の `([＞>])` を `([＞>]{1,2})` にする。捕捉 3 の名前の部分の後ろ読み `(?<=[＞>])` は 2 つ目の印の後ろで効くので変えない。VS Code・pasta-recipe・マニュアルの着色が同じファイルを読むので 1 か所で 7.1 を満たす。LSP は `call_scene` の span 全体を `CALL` にするので変更しない（7.2）。

#### ManualDocs（summary）
- `call-jump.md`: 「Call の基本」に `＞＞` の書き方、「前方一致によるターゲット解決」「スコープ解決アルゴリズム」に比べ方だけが変わること、別名・条件・選び方・順送りが別であること、`＞インストール完了` と `＞＞インストール完了` の違いの例、失敗表記の `＞＞名前`、「シーン数・シーン数完全一致」にモード（8.1）。
- `pasta-toml.md`: `[scene]` の `match` の値・既定・完全一致になる範囲（`＞`・受け口・OnTalk と時報・選択肢・`OnPastaCallFunction`・`＠シーン数`・Lua の前方一致の検索）・誤りの扱い・`[scene.alias]` より先に書く例（8.2）。
- `shiori-events.md`: 「イベント名で始まる名前のシーンも候補になる」を、英大文字の規則（外れる例 `＊OnInstallCompleteAll`・`＊OnMouseClickEx`・`＊OnTalkMorning`・`＊OnHour12Am`・`OnChoiceSelect` が `＊OnChoiceSelectEx` を拾わない、残る例 `＊OnBoot朝`・`＊OnTalk_ギャル`・`＊OnTalk・Morning`・`＊OnTalkＭｏｒｎｉｎｇ`）と完全一致のモードの扱いに書き直す。`SCENE.co_exec` の説明も同じ探し方にそろえる（8.3）。
- そのほか: `markers.md`（印の表）、`pasta-search.md`（`search_scene` の 5 つ目の引数・モード）、`script-api.md`（`act:call` の `attrs.exact`、`find_scene` はモードどおり、`find_handler`／`find_act_handler` の `how`）、内部設計パート（`internal-modules.md`・`execution-model.md`・`registry-search.md`。`co_exec` と `find_scene` の探し方の分かれ目、順送りの鍵）、`debug/validate.md`（`config-scene-match` と「設定」の省く理由）、steering `grammar.md` の早見表。
- 生成スキル: `node book/tools/gen-skill-refs.mjs` で作り直す（8.4）。
- 破壊的変更（8.5）: 完了の PR の件名に `!` を付ける（`release-notes.ps1` が「動きが変わる変更」に振り分ける）。直し方（`＊OnTalk_Morning` のように英大文字以外で続ける、`＞＞` やモードを使う）は `shiori-events.md` に書く。

## Data Models

### Domain Model
- **SceneMatch**（値）: 比べ方。`SceneCacheKey` の一部で、名前ごとの順送りを分ける。
- **SceneMatchMode**（値）: ゴースト全体の設定。読み込みで決まり、`SearchContext` が持つ。読み直すまで変わらない。
- **how**（Lua の文字列）: 入口が運ぶ呼び方の種類。`SearchContext::scene_match` だけが解釈する。
- 不変条件: 「同じ `(module, key, how)` の鍵 ⇔ 同じ候補の集合」。`PrefixNoUpper` で何も除かない名前は `Prefix` の鍵を使うことで、この不変条件を保ったまま今の順送りを共有する。

## Error Handling

### Error Strategy
| 状況 | 扱い | 出所 |
|---|---|---|
| `[scene] match` の値が誤り（`"Exact"`・数・表など） | 読み込みのエラーで止める。値・受けられる値・行番号 | `SceneMatchError`（pasta.dll）、`config-scene-match`（`pasta_check`） |
| `[scene.alias]` の後ろに `match` を書いた | 今の別名表の型の誤りとして止まる | 既存 |
| `＞＞名前` が名前に合うが条件に全部漏れた | 止まるエラー「条件に合うシーンが無い：＞＞名前」 | `ACT_IMPL.call`（`SCENE_UNMET`） |
| `＞＞名前` がどの段にも無い | 失敗表記「シーンが見つからない：＞＞名前」と警告、トークは続く | `ACT_IMPL.call`（`SCENE_NOT_FOUND`） |
| 受け口で英大文字の規則により 0 件 | 見つからないと同じ（イベントは今のシーンが無いときと同じ応答） | `SceneTable`（`SceneNotFound`） |
| `SEARCH:search_scene` に知らない `how` | Lua のエラー（作者の書き間違いを黙らせない） | `SearchContext::scene_match` |

### Monitoring
- 選び方の注意（`warn_pick_fallback`）と別名の置き換えの警告は、どの比べ方でも今の 1 か所で出る。読み込みのログにモードを `debug` で 1 行出す。

## Testing Strategy

### Unit Tests
- `SceneTable::resolve_scene_id_by(PrefixNoUpper)`: `OnInstallComplete` が `OnInstallCompleteAll` を除き `OnInstallComplete` を選ぶ、`OnBoot` が `OnBoot朝` を残す、`OnTalk` が `OnTalk_Morning`・`OnTalkＭｏｒｎｉｎｇ` を残し `OnTalkMorning` を除く、`時報12` が `時報12Morning` を除く、ローカルの範囲でも同じ（5.1–5.3・5.7）。
- 外して 0 件は `SceneNotFound`（`NoMatchingScene` でない）（5.4）。
- 鍵: 除くものが無い名前は `Prefix` と交互に呼んで同じ並びを進める、除いた名前は `Prefix` と交互に呼んでも除いたシーンを返さない（5.5・9.3）。既存の `scene_table_*_tests.rs` が無修正で通る（9.1）。
- `SceneMatchMode::from_written`: `"prefix"`・`"exact"`、`"Exact"`・`"EXACT"`・整数・真偽値・配列で `SceneMatchError` とその文（3.1–3.3）。
- パーサ: `＞＞`・`>>`・`＞>`・`>＞` × 静的・`＞＞「季節」＆＄月`・`＞＞＄次の場面`・`＞＞紹介（「ぱすた」、3）` で `exact = true`、`＞名前` で `false`、`＞＞`・`＞＞＞` は誤り（1.1–1.3・1.5・1.6）。生成: 末尾と途中で `{exact = true}`、`＞` は今のまま（1.4）。

### Integration Tests
- `PastaConfig` の読み込み: `match` 無し・見出しだけ・`"prefix"`・`"exact"`・誤り（行番号を含む文）、`alias` と同居しても別名表が変わらない（3.2–3.4）。
- `SearchContext`（モード×`how`）: `search_scene` が `exact` モードで `第1章` から `第10章` を選ばない、`search_scene_exact` はモードに依らない、`"event"` が prefix で `PrefixNoUpper`・exact で `Exact`、知らない `how` がエラー、`＞＞会話` 相当（別名→完全一致）が `OnTalk` と `会話` を選び `OnTalk朝` を選ばない、条件漏れが `unmet`、`count_scene` がモードに従い `count_scene_exact` が従わない（2.1・2.3・2.6・2.9・4.6・4.10・9.5）。
- Lua の道（`scene_match_test.lua`）: `act:call(nil, k, {exact = true})` が `find_handler` に `"exact"` を渡す、主語が `＞＞k`（見つからない・条件漏れ）、`act:call(nil, k, {})` が `nil` を渡す、`SCENE.co_exec` が `"event"` を渡す、`PROXY_IMPL.find_handler` が `how` を渡す、`act:find_scene` が `how` を渡さない（1.4・2.7・2.8・4.3）。
- `finalize_scene` の後もモードが保たれる（`exact` モードのゴーストで `finalize_scene` 後に `＞` が完全一致）（3.5）。

### E2E Tests（辞書から SHIORI まで）
- 既定のモード: `＊OnInstallComplete`・`＊OnInstallCompleteAll` の辞書で `OnInstallComplete` を何度送っても `OnInstallComplete` のシーンだけが出る、`OnInstallCompleteAll` は自分のシーンを出す、`＊OnInstallCompleteAll` だけの辞書では `OnInstallComplete` は今の「シーンが無い」と同じ応答、`＊OnTalk`・`＊OnTalkMorning` の辞書で OnTalk が `OnTalkMorning` を選ばない、`＞OnInstallComplete` の Call は今どおり両方を候補にする（5.1・5.4・5.6・5.7・9.1・9.3）。
- `＞＞`: `＞＞インストール完了` が `＊インストール完了All` を選ばない、途中と末尾、動的、引数つき、別名（`＞＞会話`）、見つからない表記、条件漏れの止まるエラー（1.4・2.1・2.3・2.7・2.8）。
- `match = "exact"`: `＞第1章` が `＊第10章` を選ばない、`＊OnBoot朝` が `OnBoot` の候補にならない、撫で・つつきの 9 段目（`OnMouseDoubleClick` で `＊OnMouseDoubleClick頭` を選ばない）、`＊時報12朝` が時報の候補にならない、選択肢の飛び先が完全一致、`OnPastaCallFunction` が完全一致、`＠シーン数` が完全一致の数（4.1–4.6）。
- 着色: `tmGrammar.test.ts` で `＞＞名前`・`>>名前` の印と名前が `＞名前` と同じスコープ、`highlight-html-test.mjs` で同じ着色（7.1）。LSP: `＞＞名前` を含む辞書で診断が 0（7.2）。
- 検査: `＞＞名前` で `＊名前All` だけのとき `call-target-missing`（`＞＞名前` の文）、`＊名前` があれば無し、組み込みの名前は無し、`exact` モードの `＞` と選択肢の検査、動的な `＞＞` の数、`match` の誤りの `config-scene-match`（pasta.dll の文と同じ）と飛び先の検査の省略、`＊OnMouseClickEx` に注意を出さない（6.1–6.7）。

## Migration Strategy

- 既定のモードの受け口の英大文字の規則は破壊的変更（8.5）。影響は「`＊OnTalkMorning` のように英大文字を続けて書いた変化のシーン」だけで、既存のテスト・サンプルゴースト・マニュアルの例に当たるものは無い（ギャップ分析 4 章）。直し方は `＊OnTalk_Morning`・`＊OnTalk・Morning` に改名するか、`＞＞`・`match = "exact"` を使う。
- トランスパイルのキャッシュは作り直し不要（`＞` の生成コードは変わらず、`＞＞` は新しい書き方）。
- 並走する spec とファイルが重なる: `cue-command-runtime`・`choice-condition-timeout`（`grammar.pest`・`act.lua`・`choice_select.lua`・`references.rs`・TextMate 文法）、`scene-stage-attributes`（`act.lua` の別の関数）。同じウェーブに置かない。

## Open Questions / Risks

未決の点は無い。設計ディスカッション（2026-12-07）で次の 2 件を推奨案で確定した。

1. **`＞＞` の運び方**: `act:call`／`act:call_restore` の `attrs` に `{exact = true}` を入れる。引数の並び・`＞` の生成コード・トランスパイルのキャッシュが変わらず、シーンの途中の Call にも同じ形で届く。新しいメソッド `act:call_exact`・`act:call_restore_exact` は、公開の関数と説明・差し替えが倍になるので採らない。
2. **公開の引数 `how` の値**: `SEARCH:search_scene` の 5 つ目・`SCENE.search` の 4 つ目・`find_handler`／`find_act_handler` の 5 つ目の `how` に `nil`／`"exact"`／`"event"` を受け、3 つともマニュアルに載せる。`"event"` は「イベントの受け口（`SCENE.co_exec`）と同じ探し方」と定義する。公開の関数の署名に見えている値を隠すと作者を迷わせ、作者が自分の Lua で受け口と同じ探し方を再現できるため。

自明として閉じた点（2026-12-06）:
- 完全一致のモードの `＠関数（）` のシーンへの L2/L5 は、モードどおり完全一致（要件ディスカッションの結論 2「名前で探す所は全部そろえる」の帰結。単語 `＠` だけが範囲外）。
- `[scene.alias]` の後ろに書いた `match` は、今も別名表の型の誤りで読み込みが止まり黙って通らないので、マニュアルの例を `[scene]` の `match` → `[scene.alias]` の順で示すだけにする。
- `pasta_check` の文は「Call の飛び先「＞＞名前」が辞書のシーンにありません…」の形。
- `config-scene-match` は、別名表の誤りと同じく飛び先の検査を省く理由「設定」に入れる。
