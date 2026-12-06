# 設計: cue-command-runtime（ト書きを流す）

## Overview

**Purpose**: `！select` 以外の `！` 行（ト書き）を、書いた順のまま、さくらスクリプトの `\![…]` として流す。日本語の名前をタグの頭へ直す別名表（`[cue.alias]`）、値を置く「残る命令」と覚えた値、pasta が意味を知る 12 個のト書き（音・待ち・アクターに付く値）、ベースウェアの判定、後続の spec が登録する口を足す。文法では、ト書きの対象と引数に変数を、式に「」なしの文字列を足す。

**Users**: ゴーストの作者（ノベルの台本を書く人）と、後続の spec（`scene-stage-attributes`・`novel-talk-flow`・`novel-areka-output`・`novel-checkpoint-rollback`）。

**Impact**: 今は捨てている `！` 行が出力を持つ。`！select` と、`！` 行を書いていない辞書の出力は 1 文字も変わらない。式の文法が広がるが、今読める辞書の読まれ方は変わらない。

### Goals

- `！名前＠対象（引数）` が、書いた位置で `\![頭…,対象,引数…]` になる（要件 1・2）。
- 残る命令は、覚えた値と同じなら出ない。覚えた値はベースウェアへ返す時にだけ改まる（要件 5）。
- 12 個の意味を知るト書きが、SSP と areka に同じ正典のタグで出る（要件 6〜8）。
- 台詞の見た目（改行・待ち・吹き出し・表情の復旧）が、ト書きを挟んでも変わらない（要件 9）。
- 別名表の誤りは、pasta.dll と `pasta_check` が同じ規則・同じ文言で報告する（要件 4・12）。

### Non-Goals

- `！select`（`choice-condition-timeout`）、柱（`scene-stage-attributes`）、ウィンドウモードの中の形・転換・舞台の開け閉め・曲のフェード・並び（`novel-areka-output`）、1 本の区切り方と末尾の形（`novel-talk-flow`）、控えと戻り方（`novel-checkpoint-rollback`）。
- `！` で束（シーン）を呼ぶ形。台詞の中に直に書いた `\![…]` の扱い（今のまま通す）。
- 既定の別名表の行（要件 4.3。持たない）。

## Boundary Commitments

### This Spec Owns

- `！` 行（`select` 以外）の文法の追加分（対象と引数の変数）、生成（`act:cue(…)`）、トークン（`type = "cue"`）、SHIORI の出力。
- 式の「」なしの文字列（`＞` の引数・名前付きの引数・代入の右辺）の文法と読み方。
- `[cue.alias]` の形・誤り・読み込み（`pasta_core` の 1 か所の規則）と、`pasta_check validate` の検査と一致テスト。
- 意味を知るト書き 12 個の定義（名前・区分・対象の要否・引数の決まり）。Rust と Lua の両方に持ち、一致テストで同じに保つ。
- 残る命令の覚えた値（`STORE.cue_state`）と、区分ごとの音量（予約グローバル変数 `＄＊pasta_volume_*`）。
- ベースウェアの判定（公開モジュール `pasta.baseware`）。
- 後続の spec の口（`CUE.on_push`・`CUE.on_built`・`CUE.define_format`・`CUE.names`・`CUE.values`・`CUE.snapshot_actor`・`CUE.restore_actor`・`CUE.push_actor_state`・`act.cue_marks`・`act.cue_instant`）。
- タグの引数を守る関数（`pasta/shiori/tag.lua`。`shiori/act.lua` から移す）。

### Out of Boundary

- `！select` の生成・出力・時間の単位。
- 柱の打ち方・着いた時の判定・ロードで柱を打つこと。
- `舞台`・`転換` のタグ（この spec では何も出さない。`novel-areka-output` が `CUE.define_format` で登録する）。
- `時間で次へ` を 1 本の末尾のタグにすること（この spec は `act.cue_marks.next_ms` に値を残すだけ）。
- 曲のフェード（SSP への瞬時の音量の形を含む）。
- 窓の今の位置をベースウェアから読むこと（要件 8.8）。
- アクター辞書の単語の引き方・表情と着せ替えの記録（`APPEARANCE`）。

### Allowed Dependencies

- Rust: `pasta_dsl`（文法・AST・`parser::is_id`）、`pasta_core`（別名表の型）、`pasta_lua` の生成と設定の読み込み、`pasta_check` の検査の段。`pasta_core` は `pasta_dsl` に依らない（今のまま）。名前の決まりは、呼び出し側が `pasta_dsl::parser::is_id` を渡す。
- Lua: `pasta.store`・`pasta.save`・`pasta.config`・`pasta.failure`・`pasta.act`（`ACT.IMPL` に 1 つ足すだけ）・`pasta.shiori.act`・`pasta.shiori.sakura_builder`・`pasta.shiori.event`（観測の 1 行だけ）。
- 依存の向き: `pasta.baseware`・`pasta.shiori.tag` ← `pasta.cue_state` ← `pasta.cue` ← `pasta.act`、`pasta.cue`・`pasta.cue_state`・`pasta.baseware`・`pasta.shiori.tag` ← `pasta.shiori.cue_render` ← `pasta.shiori.sakura_builder` ← `pasta.shiori.act`。`pasta.cue` と `pasta.cue_state` は `pasta.act` と SHIORI の層を require しない（宿主に依らない層）。逆向きの require は誤りとして扱う。
- 後続の spec の関数を呼ばない。後続の spec は、この spec の口へ登録する。

### Revalidation Triggers

- トークン `{type="cue"}` の欄・`act:cue` の引数の形・`ACT_METHODS` の名前。
- `CUE.define_format` に渡す `ctx` の欄、`CUE.on_push` の呼ばれる時と引数。
- 覚えた値の鍵の作り方・確定の時（返す時だけ・NOTIFY では確定しない）。
- `act.cue_marks`・`act.cue_instant` の名前と意味。
- `[cue.alias]` の形・誤りの文言・`FindingKind` の追加（`pasta_check` の出力・マニュアルの表・`wasmBridge.ts` の形の検査に効く）。
- 12 個の名前・区分・引数の決まり。
- `pasta.baseware` の関数・判定の材料（`basewareversion` と保存）。
- 予約グローバル変数 `＄＊pasta_volume_*`・`＄＊pasta_baseware_*` の名前。
- 式の「」なしの文字列の字の集まりと、書ける場所。

## Architecture

### Existing Architecture Analysis

- 生成: `scope_gen.rs` 328〜333 行の `！` の腕は、`select` だけを `act:choice_timeout` にし、ほかを捨てる。
- トークン: `act.lua` は話し手のトークン（`talk`・`sakura_script`・アクター付きの `raw_script`）で組を作り、ほかの種類は今の組に入れる（`group_by_actor` 30〜83 行）。連続する同じ話し手の `talk` は 1 つにまとめる（`merge_consecutive_talks` 102 行）。
- 組み立て: `sakura_builder.lua` の `BUILDER.build`（686〜809 行。複雑度 28 を `-- luacheck: ignore 561` で許している）。知らない種類は空文字列になる。`find_line_ends` は `talk`・`sakura_script`・`choice` の外を読み飛ばす。`tracking_buffer` の `put` は前の単独の `\` を守る。
- 返す所: `SHIORI_ACT_IMPL.build`（`shiori/act.lua` 64〜96 行）が、割り込みでトークン列を差し替えてから `BUILDER.build` を呼ぶ。NOTIFY の返事は Rust が捨てる（`pasta_shiori/src/actor/thread.rs` 136〜140 行）。
- 状態: `STORE` はランタイムごとに作り直す（SHIORI の読み直しで消える）。読み直しと再起動をまたぐのは `pasta.save`（`＄＊`）だけで、ランタイムを捨てる時に自動で保存する。`＄＊pasta_` で始まる名前は予約で、`pasta_talk_interval_min` などが使っている。
- 別名の前例: `[scene.alias]` は `pasta_core::SceneAliasTable::with_written` の 1 か所の規則を、ローダーと `pasta_check` が使う。

### Architecture Pattern & Boundary Map

ハイブリッド: Rust の側は今のファイルを広げ、Lua の本体は新しいファイルに置き、`act.lua`・`sakura_builder.lua`・`shiori/act.lua`・`event/init.lua` には入口だけを足す。

```mermaid
graph TB
    subgraph Rust
        Grammar[grammar pest] --> Parser[parse scene and action]
        Parser --> CodeGen[scope gen act cue]
        CueTable[pasta core CueAliasTable and KnownCue]
        CueTable --> Loader[loader config cue alias]
        CueTable --> Check[pasta check config and cues]
        Parser --> Check
        Parser --> Lsp[pasta lsp coloring]
    end
    subgraph LuaHostFree
        Act[act lua] --> Cue[cue lua]
        Cue --> CueState[cue state lua]
        CueState --> Save[pasta save]
    end
    subgraph LuaShiori
        ShioriAct[shiori act lua] --> Builder[sakura builder lua]
        Builder --> Render[cue render lua]
        Render --> Cue
        Render --> CueState
        Render --> Baseware[baseware lua]
        Render --> Tag[tag lua]
        Event[event init lua] --> Baseware
    end
    CodeGen --> Act
    Loader --> Cue
```

- 宿主に依らない層（`pasta.cue`・`pasta.cue_state`）は、ベースウェアとさくらスクリプトを知らない。トークンに名前・頭・区分・対象・引数を入れ、値の決まりを検査するだけである。
- ベースウェアとタグを知るのは `pasta.shiori.cue_render` だけである。
- 新しい部品の理由: `act.lua`（830 行）と `sakura_builder.lua`（811 行）を膨らませない。後続の 3 本が登録する口を 1 か所にまとめる。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 文法 | pest（今の版） | 対象と引数の変数・「」なしの文字列 | 新しい依存なし |
| 生成 | Rust（`pasta_lua` の code_gen） | `act:cue(…)` の 1 行 | `！select` の腕は触らない |
| 設定 | toml（今の版）・`pasta_core` | `[cue.alias]` の 1 か所の規則 | 生成のキャッシュに関わらない（実行時に引く） |
| 実行時 | LuaJIT 2.1（mlua） | トークン・覚えた値・タグ | `coroutine.close` 等の新しい機能は使わない |
| 検査 | `pasta_check`（今の版） | 別名表・名前の注意・引数の誤り | 一致テストで pasta.dll と同じに保つ |
| エディタ | LSP・VSCode の TextMate 文法 | 変数と「」なしの文字列の色 | マニュアルの色付けにも効く |

## File Structure Plan

### Directory Structure

```
crates/
├── pasta_core/src/registry/
│   └── cue_alias.rs            # 新: CueAliasTable・CueAliasError・KnownCue（12 個の名前と引数の決まり）
├── pasta_lua/pasta_scripts/pasta/
│   ├── cue.lua                 # 新: 定義を引く・act:cue の本体・値の検査・登録の口・名前の一覧
│   ├── cue_state.lua           # 新: 覚えた値（STORE.cue_state）・音量（＄＊pasta_volume_*）・写しと置き直し・確定
│   ├── baseware.lua            # 新: ベースウェアの判定（公開。require "pasta.baseware"）
│   └── shiori/
│       ├── tag.lua             # 新: タグの引数を守る escape と、数の十進の表記（shiori/act.lua から移す）
│       └── cue_render.lua      # 新: cue のトークンをタグへ直す（同じ値の省略・音・アクターに付く値・重ね順・差し替えの口）
├── pasta_lua/tests/lua_specs/
│   ├── cue_test.lua            # 新: 定義・検査・積む・登録の口・写しと置き直し
│   ├── cue_render_test.lua     # 新: タグの形・同じ値・音量・重ね順・\p の往復・play の絞り込み
│   ├── cue_builder_test.lua    # 新: 組み立ての中のト書き（台詞の出力が変わらない特性化・204・確定・NOTIFY）
│   └── baseware_test.lua       # 新: 判定・版の比べ方・保存からの復元・送り手の照合
├── pasta_lua/tests/transpiler/
│   └── cue_command_codegen_test.rs  # 新: 生成の形（変数・単語・数・対象）
├── pasta_dsl/tests/
│   ├── bare_string_test.rs     # 新: 「」なしの文字列の書ける所と書けない所
│   └── corpus_reading_test.rs  # 新: リポジトリの辞書が「」なしの文字列を 1 つも含まずに読めること
├── pasta_check/src/validate/
│   └── cues.rs                 # 新: ト書きの名前の注意と、意味を知るト書きの字面の引数の誤り
└── pasta_check/tests/
    └── validate_cues_test.rs   # 新: 名前の注意・字面の引数の誤り・別名表の誤りの報告
```

### Modified Files

- `crates/pasta_dsl/src/parser/grammar.pest` — `cue_cmd_scope` に変数の対象、`cue_arg` に変数の引数（先読み付き）。`string_bare` と、それを読む式の組（`expr_bare`・`call_args`・`key_arg_bare`・`positional_arg_bare`）。`call_scene` の引数と `set` の右辺を、その組へ替える。
- `crates/pasta_dsl/src/parser/ast/cue.rs` — `CueArgToken::Var { name, scope }`、`ScopedName.var: Option<VarScope>`。
- `crates/pasta_dsl/src/parser/parse_scene.rs` — 対象と引数の変数を読む。
- `crates/pasta_dsl/src/parser/parse_action.rs`・`parse_elements.rs` — `string_bare` を `Expr::String` に写す。新しい規則名を今の関数で読む（`call_scene` の引数・`set`）。
- `crates/pasta_dsl/src/partial.rs` — 確かめるだけ（引数に span を足さないので変わらない見込み）。
- `crates/pasta_dsl/tests/cue_cmd_grammar_test.rs`・`cue_cmd_parse_test.rs` — 変数の対象と引数、`＄１００円`・`＄％x` が今までどおり識別子であること。
- `crates/pasta_core/src/registry/mod.rs`・`src/lib.rs`・`src/error.rs` — `CueAliasTable`・`CueAliasError`・`KNOWN_CUES` を公開する。
- `crates/pasta_lua/src/code_gen/scope_gen.rs` — `！` の腕で `select` 以外を `generate_cue` へ。古いコメント（「dola 側で処理」）を消す。
- `crates/pasta_lua/src/code_gen/scope_gen_tests.rs`・`tests/transpiler/cue_command_passthrough_test.rs`・`tests/transpiler/choice_timeout_transpile_test.rs` — 「何も出さない」の期待を `act:cue` の期待へ書き直す。
- `crates/pasta_lua/src/loader/config/mod.rs`・`sections.rs` — `[cue.alias]` を `CueAliasTable` で確かめ、誤りを行番号付きで読み込みのエラーにする。表そのものは `@pasta_config.cue.alias` のまま Lua へ渡る。
- `crates/pasta_lua/tests/loader/`（`config_defaults_test.rs` ほか） — `[cue.alias]` の読み込みと誤りの文言。
- `crates/pasta_lua/pasta_scripts/pasta/act.lua` — `ACT_IMPL.cue = require("pasta.cue").push` の 1 行。
- `crates/pasta_lua/pasta_scripts/pasta/store.lua` — `STORE.cue_state` と `STORE.reset` の 1 行。
- `crates/pasta_lua/pasta_scripts/pasta/failure.lua` — ラベル 2 つ（`BAD_CUE_ARGS`・`CUE_NO_SPOT`）。
- `crates/pasta_lua/pasta_scripts/pasta/shiori/act.lua` — `escape_tag_arg` を `tag.lua` へ移して使う。`build` で cue の組み立ての状態を作り、返す時に確定し、ト書きだけで何も出なかった時に nil を返す。
- `crates/pasta_lua/pasta_scripts/pasta/shiori/sakura_builder.lua` — 組の中の `cue` の枝を 1 つ。
- `crates/pasta_lua/pasta_scripts/pasta/shiori/event/init.lua` — `EVENT.fire` の頭で `BASEWARE.observe(req)` の 1 行。
- `crates/pasta_lua/pasta_scripts/pasta/shiori/entry.lua` — `SHIORI.request` の出口で `CUE_STATE.commit_returned(req, response)` の 1 行。
- `crates/pasta_lua/tests/lua_specs/init.lua` — 新しいテストのファイル 4 つ。
- `crates/pasta_check/src/validate/config.rs` — `read_cue_aliases`。
- `crates/pasta_check/src/validate/report.rs` — `ConfigCueAlias`（誤り・省く理由 Config）・`CueUnknownName`（注意）・`CueBadArgs`（誤り）と文言。
- `crates/pasta_check/src/validate/builtins.rs` — `ACT_METHODS` に `cue`（29 個）。
- `crates/pasta_check/src/validate/mod.rs` — `cues::check` の段。
- `crates/pasta_check/tests/validate_parity_test.rs`・`validate_scenes_test.rs` — 別名表の一致・`stops_loading`・意味を知るト書きの名前の一致・`ACT_METHODS` の数。
- `crates/pasta_check/tests/validate_report_test.rs` — `FindingKind` の全種類の表に 3 つ足す。
- `crates/pasta_lsp/src/analysis/visit_action.rs` — 変数の対象と引数に変数の色。
- `editors/vscode/syntaxes/pasta.tmLanguage.json`・`editors/vscode/src/test/tmGrammar.test.ts` — `cue-arg-var`・対象の変数・式の「」なしの文字列。
- `book/src/grammar/block-structure.md`（キューコマンド行）・`book/src/grammar/variables.md`（式・予約グローバル変数）・`book/src/reference/pasta-toml.md`（`[cue]`）・`book/src/internals/talk-output.md`・`book/src/lua/modules/pasta-baseware.md`（新）と `book/src/SUMMARY.md`・`book/src/debug/validate.md`・`book/src/reference/runtime-failures.md` — 要件 13。
- `.claude/skills/*/references/` — `node book/tools/gen-skill-refs.mjs` で再生成する。

## System Flows

### 行から出力まで

```mermaid
sequenceDiagram
    participant Scene as シーン関数
    participant Cue as CUE push
    participant Hook as on push の受け手
    participant SAct as SHIORI act build
    participant Builder as BUILDER build
    participant Render as cue render
    participant State as cue state
    Scene->>Cue: act cue 名前 対象 引数 refs
    Cue->>Cue: 定義を引く 値を検査する
    Cue->>Hook: 積む直前に知らせる
    Cue->>Scene: cue のトークンを積む
    SAct->>Builder: 組み分けと割り込みの後
    Builder->>Render: 組の中の cue ごとに
    Render->>State: 仮の値と比べる 同じなら出さない
    Render-->>Builder: タグの文字列
    Builder-->>SAct: さくらスクリプト
    SAct->>State: 仮の値を script と組で控える
    Note over SAct,State: SHIORI.request の出口で 返した応答に入った script の分だけ確定する
```

- 値の検査（型・値の無い変数・引数の決まり）は積む時に行い、合わなければトークンを積まずに失敗を報告する。対象のアクターがスコープの割り当てに無いことは、組み立ての中でしか分からないので、組み立てで報告する。
- 同じ値の判定は組み立ての中で行う。比べる相手は「この 1 本で先に出した値（仮の値）」、無ければ「確定した値」である。割り込みで差し替えた列は `BUILDER.build` に届かないので、比べられも確定されもしない（要件 5.6）。
- 確定は `SHIORI.request` の出口（`shiori/entry.lua`）の 1 か所で行う。`SHIORI_ACT_IMPL.build` は仮の値を `{ script, pending }` として `CUE_STATE.stage` に控えるだけである。出口では、要求が NOTIFY でなく、応答が 200 で、その本文に控えた `script` が入っている物だけを確定し、控えを空にする。NOTIFY（5.7）・エラーの応答・`CALLBACK.sweep` が捨てた 2 つ目以降の候補・組み立てた後で捨てた 1 本（5.6）は、確定されない。ただし、タグを出さない値（声の音量）だけでト書きのほかに何も出さなかった 1 本は、仮の値を空の `script` で控え、NOTIFY でない 200・204 の応答の時に確定する（2026-12-06）。

### 残る命令の値の流れ

```mermaid
stateDiagram-v2
    [*] --> Empty: 読み込み
    Empty --> Pending: 組み立てで出す
    Pending --> Committed: 出口で返した応答に入っていた
    Pending --> Empty: NOTIFY または捨てた
    Committed --> Pending: 違う値を出す
    Committed --> Committed: 同じ値は出さない
```

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 書いた順に 1 本へ | CodeGen・Cue・Builder | `act:cue`・cue の枝 | 行から出力まで |
| 1.2 | 知らない名前は `\![名前,対象,引数]` | Render | `render` の既定の形 | — |
| 1.3 | 対象なしは欄を置かない | Render | `tag_of` | — |
| 1.4 | 引数なしは名前（と対象）だけ | Render | `tag_of` | — |
| 1.5 | 対象は書いた文字のまま | Parser・CodeGen・Render | `ScopedName` の連結 | — |
| 1.6 | 前後の字との位置 | Cue・Builder | トークンの順 | — |
| 1.7 | 書ける所のどこでも同じ | CodeGen | `generate_cue` | — |
| 1.8 | `！select` は変えない | CodeGen | `generate_choice_timeout` を触らない | — |
| 2.1 | `\`・`%`・`]` のエスケープ | Tag | `TAG.arg` | — |
| 2.2 | `,`・`"` の引用 | Tag | `TAG.arg` | — |
| 2.3 | 数の十進の表記 | CodeGen・Tag | Rust の数の書き方・`TAG.num` | — |
| 2.4 | 数字で始まる引数は「」の決まり | Manual | block-structure.md | — |
| 2.5 | 「」なしの数字始まりは構文エラー | Grammar | 今の `cue_arg` の順 | — |
| 2.6 | 時間はミリ秒・換算しない | Cue・Render | 定義に換算を持たない | — |
| 2.7 | 対象と引数の変数 | Grammar・Parser・CodeGen・Cue | `CueArgToken::Var`・`ScopedName.var` | — |
| 2.8 | 変数として読めない `＄` は字のまま | Grammar | 先読み付きの変数 | — |
| 2.9 | 表・関数の値は失敗 | Cue | `NOT_STRING` | — |
| 2.10 | 値の無い変数は失敗 | Cue | `UNDEFINED_VAR`・`refs` | — |
| 2.11 | `＠名前` は単語を引く | CodeGen・Cue | `act:word`・`refs` | — |
| 3.1 | 「」なしの文字列の字の集まり | Grammar | `string_bare` | — |
| 3.2 | `＞` の引数・名前付き・右辺 | Grammar・Parser | `call_args`・`set` | — |
| 3.3 | 今の式の読まれ方を変えない | Grammar | `term` の順の最後に置く | — |
| 3.4 | 数字始まりは文字列にしない | Grammar | `string_bare` の頭の禁止 | — |
| 3.5 | リポジトリの辞書の読まれ方の確認 | Tests | `corpus_reading_test.rs`・期待値ファイル | — |
| 3.6 | アクション行の `＠関数（…）` は読まない | Grammar | `fn_call` の `args` は今のまま | — |
| 4.1 | `[cue.alias]` の 2 つの形 | CueTable・Loader・Cue | `CueAliasTable`・`CUE.def` | — |
| 4.2 | 頭の並びで出す | Cue・Render | `def.head` | — |
| 4.3 | 既定の行を持たない | CueTable | 書いた行だけ | — |
| 4.4 | 形の誤りは読み込みエラー | CueTable・Loader | `CueAliasError` | — |
| 4.5 | 意味を知る名前・予約の名前は誤り | CueTable | `CueAliasError::Reserved` | — |
| 4.6 | 書けない名前は誤り | CueTable・Loader・Check | `is_name` に `is_id` を渡す | — |
| 4.7 | pasta.dll と pasta_check で同じ | CueTable・Check | 一致テスト | — |
| 5.1 | 残る・瞬間の区分 | Cue | `def.remain` | — |
| 5.2 | 頭と対象の組ごとに 1 つ覚える | CueState | `key_of` | 値の流れ |
| 5.3 | 同じ値は出さない | Render・CueState | `ctx.pending` と確定した値 | 値の流れ |
| 5.4 | 引数なしは「無い」 | Render | 各形の「無い」 | — |
| 5.5 | 瞬間の命令は毎回 | Render | — | — |
| 5.6 | 返す時に確定・捨てたら覚えない | SAct・CueState | `CUE_STATE.commit` | 値の流れ |
| 5.7 | NOTIFY では覚えない | SAct | `req.method` | 値の流れ |
| 5.8 | 読み込みで空から | CueState・Store | `STORE.cue_state` | 値の流れ |
| 5.9 | 出さなかったト書きだけなら 204 | SAct | `cue_only` と `emitted` | — |
| 5.10 | 直書きと `raw_script` は覚えない | Render | cue のトークンだけを見る | — |
| 6.1 | 12 個の名前 | CueTable・Cue | `KNOWN_CUES`・`CUE.KNOWN` | — |
| 6.2 | ウィンドウモードの外の正典の形 | Render | 既定の形 | — |
| 6.3 | 引数の決まり違いは失敗 | Cue | `BAD_CUE_ARGS` | — |
| 6.4 | areka でなければ `play`・`parallel` を出さない | Render・Baseware | `BASEWARE.is_areka` | — |
| 6.5 | areka では出す | Render | — | — |
| 6.6 | フェード等を含めない | Render | `舞台`・`転換` は空 | — |
| 7.1 | 曲の替え方 | Render | `sound,stop`・`sound,loop` | — |
| 7.2 | `！曲（）` は止めるだけ | Render | — | — |
| 7.3 | 環境音の差分 | Render | — | — |
| 7.4 | 効果音 | Render | `sound,play` | — |
| 7.5 | 名前とファイルを引かない | Render | 値のまま | — |
| 7.6 | 区分ごとの音量 | CueState | `CUE_STATE.volume` | — |
| 7.7 | `！音量` で変える | Cue・Render | — | — |
| 7.8 | 再起動の後も同じ | CueState | `＄＊pasta_volume_*` | — |
| 7.9 | 100 なら音量の指定を出さない | Render | — | — |
| 7.10 | 100 でなければ直後に `sound,option` | Render | — | — |
| 7.11 | 変えたら鳴っている音へ出す | Render | — | — |
| 7.12 | 区分と値の誤りは失敗 | Cue | `BAD_CUE_ARGS` | — |
| 7.13 | フェードを作らない | Render | — | — |
| 8.1 | 位置は `\![move]` | Render | `move` の形 | — |
| 8.2 | 大きさは `\![set,scaling]` | Render | — | — |
| 8.3 | 透明度は `\![set,alpha]` | Render | — | — |
| 8.4 | 重ね順は並べ順へ | Render・CueState | `zorder_tags` | — |
| 8.5 | アクターからスコープ | Render | `actor_spots` | — |
| 8.6 | 割り当てに無いアクターは失敗 | Render | `CUE_NO_SPOT` | — |
| 8.7 | 往復の後も同じ吹き出しと装い | Render・Builder | `\p` の往復 | — |
| 8.8 | 引数なしは既定へ | Render | — | — |
| 8.9 | 写しと置き直し | CueState | `snapshot_actor`・`restore_actor` | — |
| 8.10 | 全部書く 1 本の中身 | Cue | `push_actor_state` | — |
| 9.1 | 台詞と選択肢に数えない | Builder | `BUILDER.speaks` は変えない | — |
| 9.2 | 台詞の改行・待ちが同じ | Builder・Tests | 特性化テスト | — |
| 9.3 | 選択肢の前後が同じ | Builder | `spot_tail` を動かさない | — |
| 9.4 | 外見の記録に入れない | Builder | `APPEARANCE.observe` を通さない | — |
| 9.5 | ト書きだけの割り込みはチェインを残す | SAct | `speaks` が偽 | — |
| 9.6 | 単独の `\` に食われない | Builder | `buffer:put` | — |
| 10.1 | 名前と版を覚える | Baseware・Event | `BASEWARE.observe` | — |
| 10.2 | `areka` は版に依らず areka | Baseware | `is_areka` | — |
| 10.3 | 公開関数 | Baseware | `name`・`version`・`is_areka`・`at_least` | — |
| 10.4 | セマンティックバージョン | Baseware | `at_least` | — |
| 10.5 | 届かなければ areka でない | Baseware | — | — |
| 10.6 | イベントの扱いを変えない | Event | 観測だけ | — |
| 10.7 | マニュアルの Lua の章 | Manual | pasta-baseware.md | — |
| 10.8 | 読み直しの後も同じ判定 | Baseware | `＄＊pasta_baseware_*` | — |
| 11.1 | Lua から積む口 | Cue | `act:cue` | — |
| 11.2 | 積む直前の知らせ | Cue | `CUE.on_push` | 行から出力まで |
| 11.3 | 名前の一覧 | Cue | `CUE.names` | — |
| 11.4 | 覚えた値の読み出し | CueState | `CUE.values` | — |
| 11.5 | 出力の形の差し替え | Cue・Render | `CUE.define_format` | — |
| 11.6 | `時間で次へ` の印 | Cue | `act.cue_marks.next_ms` | — |
| 11.7 | 瞬間の命令を出さない組み立て | SAct・Render | `act.cue_instant` | — |
| 12.1 | 別名表の誤りを同じ規則で | Check・CueTable | `read_cue_aliases` | — |
| 12.2 | 省く理由に入れる | Check | `SkipReason::Config` | — |
| 12.3 | 一致テスト | Tests | `validate_parity_test.rs` | — |
| 12.4 | ト書きを未定義の呼び出しにしない | Check | `references.rs` は cue を見ない（今のまま）・`ACT_METHODS` | — |
| 12.5 | 非 ASCII の知らない名前の注意 | Check | `CueUnknownName` | — |
| 12.6 | 字面の引数の誤り | Check・CueTable | `CueBadArgs`・`KnownCue::check_literal` | — |
| 13.1〜13.10 | マニュアル・references・LSP・VSCode | Manual・Lsp・VSCode | 各章 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| Grammar・Parser | Rust 文法 | 変数の対象と引数・「」なしの文字列 | 2.5, 2.7, 2.8, 3.1〜3.4, 3.6 | pest (P0) | State |
| CodeGen | Rust 生成 | `！` 行を `act:cue` の 1 行に | 1.1, 1.5, 1.7, 1.8, 2.3, 2.7, 2.11 | Parser (P0) | Service |
| CueTable | `pasta_core` | 別名表と 12 個の決まりの 1 か所 | 4.1〜4.7, 6.1, 12.6 | なし | Service |
| Loader | Rust 設定 | `[cue.alias]` の誤りで読み込みを止める | 4.4〜4.7 | CueTable (P0) | Service |
| Cue | Lua 宿主に依らない | 定義・検査・積む・口 | 1.1, 2.6, 2.9〜2.11, 4.2, 5.1, 6.3, 7.12, 8.10, 11.1〜11.3, 11.5, 11.6 | CueState (P0)・FAILURE (P0) | Service |
| CueState | Lua 宿主に依らない | 覚えた値・音量・写し | 5.2, 5.6, 5.8, 7.6, 7.8, 8.9, 11.4 | STORE・save (P0) | State |
| Baseware | Lua 公開 | ベースウェアの判定 | 10.1〜10.8 | save (P1) | Service |
| Tag | Lua SHIORI | 引数の守りと数の表記 | 2.1〜2.3 | なし | Service |
| Render | Lua SHIORI | cue のトークンをタグへ | 1.2〜1.4, 5.3〜5.5, 5.10, 6.2, 6.4〜6.6, 7.1〜7.13, 8.1〜8.8, 11.5, 11.7 | Cue・CueState・Baseware・Tag (P0) | Service |
| BuilderHook | Lua SHIORI | 組み立てと返す所の入口 | 1.6, 5.6, 5.7, 5.9, 9.1〜9.6 | Render (P0) | State |
| Check | `pasta_check` | 別名表・名前・字面の引数 | 4.7, 12.1〜12.6 | CueTable (P0)・Parser (P0) | Service |
| Editors | LSP・VSCode | 色付け | 13.6, 13.7 | Parser (P1) | — |
| Manual | book | 文法・設定・内部・Lua・検査 | 2.4, 10.7, 13.1〜13.5, 13.8〜13.10 | — | — |

### Rust 文法と生成

#### Grammar・Parser

| Field | Detail |
|-------|--------|
| Intent | ト書きの対象と引数に変数を、式に「」なしの文字列を読ませる |
| Requirements | 2.5, 2.7, 2.8, 3.1, 3.2, 3.3, 3.4, 3.6 |

**Responsibilities & Constraints**

- ト書きの対象: `cue_cmd_scope = { at ~ ( cue_scope_var | cue_scoped_ident ) }`。`cue_scope_var` は `dyn_name` の後ろに先読み（`（`・`(`・空白・`＃`・`#`・行末）を置く。合わなければ今の `cue_scoped_ident` に落ちる。
- ト書きの引数: `cue_arg = _{ cue_arg_at_ref | cue_arg_var | number_literal | string_literal | cue_arg_id }`。`cue_arg_var` は `dyn_name` の後ろに先読み（`s ~ ( comma | rparen )`）を置く。`＄１００円`（`var_id` の後ろに字が続く）と `＄％x`（`dyn_name` に当たらない）は、今までどおり `cue_arg_id` で字のまま読む（2.8）。
- 「」なしの文字列（3.1・3.4）:

```pest
string_bare = @{
    !( digit | var_marker | word_marker | strfence )
    ~ ( !( space_chars | NEWLINE | comma_chars | paren_chars | strfence_chars
         | op_chars | "：" | ":" | "＝" | "=" | "＞" | ">" | "＜" | "<" | "＃" | "#" ) ~ ANY )+
}
```

  `comma_chars` は `、，,`、`paren_chars` は `（）()`、`strfence_chars` は `「」"`、`op_chars` は `＋－＊／％＆×÷` と半角の `+-*/%&`。実装では、今の規則（`comma`・`bin_op` の字・`kv_marker` など）を並べて書き、字を写し直さない。
- 書ける所（3.2・3.6）: 式の組をもう 1 つ作る。

```pest
expr_bare           = _{ term_bare ~ s ~ bin_bare* }
bin_bare            = _{ bin_op ~ s ~ term_bare ~ s }
term_bare           = _{ paren_expr_bare | fn_call | var_ref | number_literal | string_literal | string_bare }
paren_expr_bare     =  { lparen ~ s ~ expr_bare ~ s ~ rparen }
call_args           =  { lparen ~ s ~ (call_arg ~ (comma_sep ~ call_arg)*)? ~ s ~ rparen }
call_arg            = _{ key_arg_bare | positional_arg_bare }
key_arg_bare        =  { id ~ s ~ kv_marker ~ s ~ expr_bare }
positional_arg_bare =  { expr_bare }
call_scene          =  { call_marker ~ (id | call_target_expr) ~ s ~ call_args? }
set                 = _{ set_marker ~ s ~ ( expr_bare | word_ref | word_ref_dynamic ) }
```

  - `string_bare` は `term_bare` の最後に置く。今の式で読める物は、前の選び肢で先に当たるので、読まれ方は変わらない（3.3）。
  - `fn_call`（アクション行の `＠関数（…）` と、式の中の `＠関数（…）`）は今の `args`（`expr`）のままである。アクション行の `＠笑顔（にっこり）` は今までどおり「単語の参照＋地の文」と読む（3.6）。式の中に入れ子で書いた `＠関数（…）` の引数でも、「」なしの文字列は読まない（**仮定 A**。OPEN QUESTION 1）。
  - `call_target_expr`（`＞` の後ろの動的な飛び先）は今の `expr` のままである。
- AST: `string_bare` は `Expr::String` に写す（新しい種類を足さない）。生成・LSP の色・`pasta_check` の読み手は、今の `Expr::String` の扱いのまま動く。`paren_expr_bare`・`key_arg_bare`・`positional_arg_bare` は、今の `paren_expr`・`key_arg`・`positional_arg` を読む関数で読む（規則の名前を 2 つずつ受ける）。
- `ast/cue.rs`:

```rust
pub enum CueArgToken {
    Ident(String),
    StringLiteral(String),
    Integer(i64),
    Float(f64),
    AtRef(String),
    /// 変数（`＄名前`・`＄＊名前`・`＄０`）
    Var { name: String, scope: VarScope },
}
pub struct ScopedName {
    pub actor: Option<String>,
    pub name: String,
    /// Some なら、対象は変数で、`name` は変数の名前
    pub var: Option<VarScope>,
    pub span: Span,
}
```

**Implementation Notes**

- Validation: 2026-12-05 のギャップ分析は、`＞`・`＜`・`＃` を除いた字の集まりで、リポジトリの辞書・作例 466 個・Rust のテストの辞書 612 個の読まれ方が変わらないことを確かめた（research.md 1.1）。`＄x＝bgm/main.ogg` は `"bgm" ÷ "main.ogg"` になり、実行時の「数にできない値」の失敗になる。マニュアルに「」で囲む例として書く（13.2）。
- Risks: 構文エラーの文言の「expected …」の並びが増える。文言を丸ごと比べるテストは無い（research.md 1.1）。

#### CodeGen

| Field | Detail |
|-------|--------|
| Intent | `select` 以外の `！` 行を `act:cue(…)` の 1 行にする |
| Requirements | 1.1, 1.5, 1.7, 1.8, 2.3, 2.7, 2.11 |

**Contracts**: Service [x]

##### Service Interface（生成する Lua の形）

```lua
act:cue(name, target, argv, refs)
-- name:   string                  書いた名前
-- target: string|nil|any          対象。書いた文字（"さくら"・"アクター:名前"）か、変数の値
-- argv:   { n = integer, ... }    引数。n で数を持つ（値の無い変数で穴が空くため）
-- refs:   table<integer, string|false>|nil
--         0 は対象、1.. は引数。文字列は変数の道（失敗の報告に使う）、false は `＠名前`（引けない時は単語の側が報告済み）
```

| 書いた行 | 生成する Lua |
| -------- | ------------ |
| `！効果音（雷）` | `act:cue("効果音", nil, { n = 1, "雷" })` |
| `！bind（閉じる、赤、1）` | `act:cue("bind", nil, { n = 3, "閉じる", "赤", 1 })` |
| `！合図` | `act:cue("合図", nil, { n = 0 })` |
| `！位置＠さくら（１２００、８００）` | `act:cue("位置", "さくら", { n = 2, 1200, 800 })` |
| `！揺れ＠さくら:強` | `act:cue("揺れ", "さくら:強", { n = 0 })` |
| `！位置＠＄０（＄１、１００）` | `act:cue("位置", args[1], { n = 2, args[2], 100 }, { [0] = "args[1]", [1] = "args[2]" })` |
| `！曲（＄＊今の曲）` | `act:cue("曲", nil, { n = 1, save.今の曲 }, { [1] = "save.今の曲" })` |
| `！合図（＠名前）` | `act:cue("合図", nil, { n = 1, { cue_word = "名前" } }, { [1] = false })` |
| `！透明度＠うにゅう（＠薄さ）` | `act:cue("透明度", "うにゅう", { n = 1, { cue_word = "薄さ" } }, { [1] = false })` |
| `！select（１０）` | 今のまま `act:choice_timeout(10)` |

- 変数の道は `resolve_var_path`（`element_gen.rs` 32〜39 行）を使う。
- 数: `Integer` はそのまま、`Float` は `-0.0` を `0` にして Rust の `f64` の表示（指数の表記にならない）で書く。全角の数字は文法が数にした後なので、半角の十進になる（2.3）。
- 1 行の後に `record_span_since(before, cmd.span)` で行を結ぶ。`act:line()` は出さない（ト書きは継ぎ目の印を取らない）。

**Implementation Notes**

- Integration: `act:cue` は `ACT_METHODS`（`pasta_check`）に入る。名前 `cue` は `＞cue` の組み込みの飛び先にもなる（**仮定 B**。OPEN QUESTION 2）。
- Validation: 「何も出さない」を固定していた 3 か所（`scope_gen_tests.rs` の `non_select_cue_command_emits_nothing`・`cue_command_passthrough_test.rs`・`choice_timeout_transpile_test.rs` の `test_non_select_cue_commands_still_skipped`）を、`act:cue` の期待へ書き直す。見本ゴーストは `！select` しか書いていないので、見本の期待値ファイルは変わらない。

### pasta_core

#### CueTable（`registry/cue_alias.rs`）

| Field | Detail |
|-------|--------|
| Intent | `[cue.alias]` の形と、意味を知るト書き 12 個の決まりを 1 か所に持つ |
| Requirements | 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 6.1, 12.6 |

**Contracts**: Service [x]

##### Service Interface

```rust
pub struct CueAlias { pub tag: Vec<String>, pub remain: bool }
pub struct CueAliasTable { map: BTreeMap<String, CueAlias> }

/// 書いた 1 行（ローダーと pasta_check が toml から作る）
pub enum WrittenCueAlias {
    Array(Vec<WrittenValue>),
    Table { tag: Option<WrittenValue>, remain: Option<WrittenValue> },
    Other(&'static str),            // 配列でも表でもない値の型の名前
}
pub enum WrittenValue { Str(String), Bool(bool), Array(Vec<WrittenValue>), Other(&'static str) }

impl CueAliasTable {
    pub fn empty() -> Self;
    pub fn from_written<'a, I>(rows: I, is_name: impl Fn(&str) -> bool)
        -> Result<Self, CueAliasError>
    where I: IntoIterator<Item = (&'a str, WrittenCueAlias)>;
    pub fn get(&self, name: &str) -> Option<&CueAlias>;
    pub fn contains(&self, name: &str) -> bool;
}

pub enum CueAliasError {
    NotArrayOrTable { name: String, found: &'static str },
    TagNotStringArray { name: String },
    EmptyTag { name: String },
    EmptyHead { name: String },
    EmptyName,
    RemainNotBool { name: String },
    MissingTag { name: String },
    Reserved { name: String },      // 意味を知る 12 個・select・＄ で始まる名前・選び方の予約の 6 つ
    BadName { name: String },       // ！行の名前として書けない
}

pub struct KnownCue {
    pub name: &'static str,
    pub remain: bool,
    pub target: TargetRule,          // None（書けない）・Actor（要る）
    pub args: ArgRule,
}
pub enum TargetRule { None, Actor }
pub enum ArgRule {
    Names { min: usize, max: Option<usize> },     // 曲 0..1・環境音 0..・効果音 1
    Volume,                                        // 区分（曲・効果音・声）と 0〜100 の数
    Millis,                                        // 0 以上の数 1 つ
    Numbers { counts: &'static [usize], range: Option<(f64, f64)> }, // 位置 0|2・重ね順 0|1 など
    Choice { values: &'static [&'static str], optional: bool },     // 舞台 開く|閉じる
    Transition,                                    // ミリ秒と、省ける「待つ」
}
pub const KNOWN_CUES: [KnownCue; 12];

/// 字面だけの引数（変数・単語を含まない時）を決まりと照らす。合えば None
pub fn check_literal(cue: &KnownCue, has_target: bool, args: &[LiteralArg]) -> Option<CueArgError>;
pub enum LiteralArg { Str(String), Num(f64) }
```

- Preconditions: `is_name` は呼び出し側が `pasta_dsl::parser::is_id` を渡す（`pasta_core` は文法を持たないため）。
- Postconditions: 返る表は、書いた行だけを持つ（既定の行は無い。4.3）。配列の形は `remain = false`。
- Invariants: 誤りの文言は `Display` の 1 か所で作る。ローダーと `pasta_check` は、行番号を足すだけで、文言を作り直さない（4.7・12.1）。

12 個の決まり（Lua の `CUE.KNOWN` も同じ表を持ち、一致テストで比べる）:

| 名前 | 区分 | 対象 | 引数の決まり |
| ---- | ---- | ---- | ------------ |
| 曲 | 残る | 書けない | 名前 0〜1 個（0 個は「無い」） |
| 環境音 | 残る | 書けない | 名前 0 個以上 |
| 効果音 | 瞬間 | 書けない | 名前 1 個 |
| 音量 | 残る | 書けない | 区分（曲・効果音・声）と 0〜100 の数 |
| 待つ | 瞬間 | 書けない | 0 以上の数 1 個 |
| 時間で次へ | 瞬間 | 書けない | 0 以上の数 1 個 |
| 位置 | 残る | 要る | 数 0 個か 2 個 |
| 重ね順 | 残る | 要る | 数 0 個か 1 個 |
| 大きさ | 残る | 要る | 0 以上の数 0 個か 1 個 |
| 透明度 | 残る | 要る | 0〜100 の数 0 個か 1 個 |
| 舞台 | 残る | 書けない | `開く`・`閉じる` のどちらか 0 個か 1 個 |
| 転換 | 瞬間 | 書けない | 0 以上の数 1 個と、省ける `待つ` |

- 「数」は、数の値か、数として読める文字列（`tonumber` が読める半角の表記）である。
- `音量` を引数なしで書くのは、区分が無いので引数の誤りとする（**仮定 C**。OPEN QUESTION 9）。

#### Loader（`loader/config/mod.rs`・`sections.rs`）

- `parse` の中で、`parse_scene_aliases` の隣に `parse_cue_aliases` を置く。`CueProbe { cue: Option<CueSection> }`、`CueSection { alias: Option<BTreeMap<String, toml::Spanned<toml::Value>>> }` で読み、`WrittenCueAlias` に写して `CueAliasTable::from_written(rows, pasta_dsl::parser::is_id)` を呼ぶ。
- 誤りは `"{e}; at [cue.alias] {名前} (line N)"` の形で読み込みのエラーにする（`[scene.alias]` と同じ形。4.4）。
- `[cue]` の表そのものは `custom_fields` に残り、Lua は `@pasta_config.cue.alias` で読む。読み込みで確かめた後なので、Lua は形を確かめ直さない。
- 別名は実行時に引く。生成のキャッシュの指紋に入れない（別名表を書き換えても、生成し直さずに効く）。

### Lua 宿主に依らない層

#### Cue（`pasta/cue.lua`）

| Field | Detail |
|-------|--------|
| Intent | 名前から定義を引き、値を検査し、cue のトークンを積む。後続の spec の口を持つ |
| Requirements | 1.1, 2.6, 2.9, 2.10, 2.11, 4.2, 5.1, 6.3, 7.12, 8.10, 11.1, 11.2, 11.3, 11.5, 11.6 |

**Contracts**: Service [x] / State [x]

##### Service Interface

```lua
--- @class CueDef
--- @field name string            書いた名前
--- @field head string[]          タグの頭（別名表の tag。無ければ { name }）
--- @field remain boolean         残る命令か
--- @field known string|nil       意味を知る 12 個なら、その名前
--- @field target_rule "none"|"actor"|nil   意味を知る物だけ

--- @class CueToken
--- @field type "cue"
--- @field def CueDef
--- @field target string|nil      対象（文字にした値）
--- @field args string[]          引数（文字にした値。書いた順）
--- @field force boolean|nil      同じ値でも出す（全部書きの 1 本）

CUE.KNOWN                                   --> table<string, KnownCueSpec>  -- 12 個の決まり（Rust の KNOWN_CUES と同じ）
CUE.def(name)                               --> CueDef
CUE.push(act, name, target, argv, refs)     --> act   -- act:cue の本体（11.1）
CUE.on_push(fn)                             --> nil   -- fn(act, token)。積む直前に、登録した順に呼ぶ（11.2）
CUE.define_format(name, fn)                 --> nil   -- 意味を知る名前の出力の形を差し替える（11.5）
CUE.format_of(name)                         --> function|nil
CUE.names()                                 --> { known = string[], alias = string[] }  -- 11.3
CUE.values()                                --> table<string, CueValue>  -- 確定した値の写し（11.4。CUE_STATE.values へ渡す）
CUE.snapshot_actor()                        --> table                    -- 8.9
CUE.restore_actor(tbl)                      --> nil                      -- 8.9
CUE.push_actor_state(act, actors)           --> act   -- 8.10。actors を省けば STORE.actor_spots の名前と覚えた値のアクター
```

**`CUE.push` の手順**

1. `def = CUE.def(name)`。別名表は `@pasta_config.cue.alias` を初めて引く時に 1 度だけ形を揃える（配列 → `{ tag, remain = false }`）。
2. 対象を値にしてから、引数を `refs` を見ながら値にする。
   - `＠名前` の引数（`{ cue_word = 名前 }`）: 対象の値が登録されたアクターの名前なら `act:actor_proxy(対象):word(名前)`（アクターの辞書 → シーン → グローバル。アクション行の話し手と同じ順）、対象が無いかアクターでなければ `act:word(名前)`（シーン → グローバル）で引く（2.11。設計ディスカッション 2026-12-05）。
   - 値が `nil`: `refs[i]` が文字列なら `FAILURE.report(act, { label = UNDEFINED_VAR, subject = FAILURE.var(refs[i]) })`、`false`（`＠名前`）なら報告しない（単語の側が報告済み）。どちらも、トークンを積まずに返す（2.10・2.11）。
   - 値が文字列でも数でもない: `NOT_STRING` を報告し、積まない（2.9）。
   - 数は `TAG.num` で十進の文字列にする。文字列はそのまま。
3. 意味を知る物なら、対象の要否と引数の決まりを照らす。合わなければ `BAD_CUE_ARGS`（引数の決まり・対象の要否。detail に名前と決まり）を報告し、積まない（6.3・7.12）。
4. `時間で次へ` なら `act.cue_marks.next_ms = 数` を書き、トークンを積まない（11.6）。
5. `on_push` の受け手を順に呼ぶ（11.2）。受け手は act に手を入れてよい（1 本を区切るなど）。
6. `{ type = "cue", def, target, args }` を `act.token` に積む。継ぎ目の印（`_seam_next`）は取らない。

- `act.cue_marks` は act を作る時は無く、`CUE.push` が初めて書く時に作る。`SHIORI_ACT_IMPL.build` が頭で取り出して消し、`CUE.on_built` の受け手へ渡す（BuilderHook の節）。トークンが空の 1 本（`！時間で次へ` だけの区切り）でも、印は次の 1 本へ漏れない。
- `CUE.on_built(fn)`: `fn(act, script, marks) --> script`。`SHIORI_ACT_IMPL.build` の終わりに、登録した順に呼び、返った文字列を次の受け手へ渡す。`marks` は取り出した `act.cue_marks`（無ければ nil）。`novel-talk-flow` が、`時間で次へ` の値を 1 本の末尾の形にする口である（11.6）。受け手が無ければ `script` をそのまま返す。
- `CUE.push_actor_state`: 渡されたアクターごとに、位置（覚えている時だけ）・大きさ・透明度（覚えていなければ既定）と、最後に 1 度だけ重ね順のトークンを、`force = true` を付けて積む。ベースウェアで分けない（8.10）。

#### CueState（`pasta/cue_state.lua`）

| Field | Detail |
|-------|--------|
| Intent | 残る命令の確定した値と、区分ごとの音量を持つ |
| Requirements | 5.2, 5.6, 5.8, 7.6, 7.8, 8.9, 11.4 |

**Contracts**: State [x]

##### State Management

```lua
--- STORE.cue_state: table<string, CueValue>   -- 読み込みで空（5.8）
--- @class CueValue
--- @field head string[]
--- @field target string|nil
--- @field args string[]           -- 「無い」は空の配列
--- @field actor boolean|nil       -- 位置・重ね順・大きさ・透明度

CUE_STATE.key_of(def, target, args)   --> string   -- 頭を "," でつなぎ、"@" と対象を足す。音量は区分も足す（"音量@曲"）
CUE_STATE.get(key)                    --> CueValue|nil
CUE_STATE.stage(script, pending)      --> nil      -- 組み立てた 1 本の仮の値を控える（1 回の要求の間）
CUE_STATE.commit_returned(req, response) --> nil   -- 出口で呼ぶ。NOTIFY でなく 200 の本文に入った script の控えだけを確定し、音量を ＄＊pasta_volume_* へ書く。控えはいつも空にする
CUE_STATE.commit(pending)             --> nil      -- 仮の値をまとめて確定する（commit_returned の中身）
CUE_STATE.values()                    --> table    -- 深い写し
CUE_STATE.snapshot_actor()            --> table    -- actor が真の物の深い写し
CUE_STATE.restore_actor(tbl)          --> nil      -- actor が真の物を消してから写し入れる
CUE_STATE.volume(category)            --> number   -- "曲"|"効果音"|"声"。＄＊pasta_volume_* か 100
```

- 音量は `pasta.save` の予約名 `pasta_volume_music`・`pasta_volume_effect`・`pasta_volume_voice`（0〜100。無い・数でない・範囲の外は 100）に置く。`pasta.save` はランタイムを捨てる時に自動で保存されるので、再起動の後も同じ値で始まる（7.8）。マニュアルの予約グローバル変数の表に足す。
- `！音量` の「覚えた値」（同じ値なら出さない比べ）は `STORE.cue_state` にあり、読み込みで空から始まる。音量そのもの（`--volume` に使う値）は保存した値である。このため、起動した後の最初の `！音量` は必ず実行される（5.8 と 7.8 を両立させる）。

### Lua 公開

#### Baseware（`pasta/baseware.lua`）

| Field | Detail |
|-------|--------|
| Intent | ベースウェアの名前と版を覚え、areka かどうかと版の比べを返す |
| Requirements | 10.1, 10.2, 10.3, 10.4, 10.5, 10.6, 10.8 |

**Contracts**: Service [x]

##### Service Interface

```lua
local BASEWARE = require("pasta.baseware")
BASEWARE.name()             --> string|nil    -- basewareversion の Reference1
BASEWARE.version()          --> string|nil    -- basewareversion の Reference0
BASEWARE.is_areka()         --> boolean       -- 名前が "areka"（大小を区別しない）。版を見ない
BASEWARE.at_least(v)        --> boolean       -- v は "1.2.3" か (1, 2, 3)。版が無い・読めない時は false
BASEWARE.observe(req)       --> nil           -- EVENT.fire の頭で呼ぶ（内部）
```

- `observe`: `req.id == "basewareversion"` の時、Reference0・Reference1 を覚え、`pasta.save` の予約名 `pasta_baseware_name`・`pasta_baseware_version` にも書く。イベントの扱いは変えない（同じ名前のシーン・ハンドラは今までどおり呼ばれる。10.6）。
- 読み直し（10.8）: 読み込みの時は保存した値から始める。SHIORI を読み直してベースウェアが `basewareversion` を送り直さなくても、同じ判定を返す。
- `Sender` とは照らさない。`basewareversion` が届くたびに名前と版を上書きする。`basewareversion` は起動のたびに最初の方で届く NOTIFY（正典）なので、保存した値を別のベースウェアで使い続けることは、話し出す前に上書きされて起きない。areka の `Sender` の綴りという決まっていない前提に頼らない（設計ディスカッション 2026-12-05）。
- 実機の確認（実装のタスク）: SSP が SHIORI の読み直しの後に `basewareversion` を送り直すか。送り直さなくても保存した値で判定を保つ（10.8）。
- 版の比べ方（10.4）: 頭から `数.数.数` を読み、欠けた所は 0。読めない版は `at_least` が偽。
- 名前が読めない（空・文字列でない）時は「届いていない」と同じに扱う（10.5）。

### Lua SHIORI の層

#### Tag（`pasta/shiori/tag.lua`）

```lua
TAG.arg(s)     --> string   -- `\`→`\\`・`%`→`\%`・`]`→`\]`。その後に `,` か `"` が在れば `"` で囲み、中の `"` を `""` に（2.1・2.2）
TAG.num(n)     --> string   -- 整数の値で絶対値が 2^53 より小さければ "%d"、ほかは tostring（2.3）
TAG.bang(parts)--> string   -- `\![` .. 各 TAG.arg を "," でつないだ物 .. `]`
```

- `shiori/act.lua` の `escape_tag_arg` を移す。`set_property`・`get_property` は `TAG.arg` を使う（出力は変わらない）。
- `TAG.num` の指数の表記は、整数でない大きな数・小さな数に限る（字面の数は生成で十進の表記になるので当たらない）。

#### Render（`pasta/shiori/cue_render.lua`）

| Field | Detail |
|-------|--------|
| Intent | 組み立ての中で、cue のトークンをタグの文字列にする |
| Requirements | 1.2, 1.3, 1.4, 5.3, 5.4, 5.5, 5.10, 6.2, 6.4, 6.5, 6.6, 7.1〜7.13, 8.1〜8.8, 11.5, 11.7 |

**Contracts**: Service [x] / State [x]

##### Service Interface

```lua
--- @class CueRenderCtx            -- 1 回の組み立てごとに 1 つ
--- @field instant boolean          -- 偽なら瞬間の命令を出さない（11.7）
--- @field pending table<string, CueValue>   -- この 1 本で出した値（仮の値）
--- @field emitted boolean          -- 1 つでも字を出したか（5.9 の判定に使う）
--- @field cue_only boolean         -- ここまでのトークンが cue だけか

CUE_RENDER.new(opts)                                    --> CueRenderCtx  -- opts = { instant = boolean }
CUE_RENDER.render(ctx, token, spots, cur_spot)          --> string
-- spots: table<string, integer>（アクター名 → スコープ）。cur_spot: integer|nil（今の吹き出し）
```

**`render` の手順**

1. 瞬間の命令で `ctx.instant` が偽なら `""`（`待つ` を含む。11.7）。
2. 残る命令なら、鍵（`CUE_STATE.key_of`）で `ctx.pending[key]` か `CUE_STATE.get(key)` と比べる。同じ値で `token.force` が無ければ `""`（5.3）。違えば `prev` を持って次へ進む。`ctx.pending[key]` を新しい値にするのは、出す形が決まった後（対象のスコープが引けた後）である。`CUE_NO_SPOT` で出さない時は、仮の値を変えない（8.6）。
3. 意味を知る名前で `CUE.format_of(name)` に登録が在れば、その関数に `ctx2 = { token, prev, baseware = BASEWARE, spots, cur_spot, default = function() return 既定の形 end }` を渡し、返った文字列を使う（11.5）。
4. 既定の形（下の表）を作る。
5. 頭が `play` か `parallel` で、`BASEWARE.is_areka()` が偽なら `""`（6.4。値は 2 で仮の値になっている）。
6. 出す文字列が空でなければ `ctx.emitted = true`。

既定の形（SSP と areka に同じ。6.2）:

| 名前 | 出力 |
| ---- | ---- |
| 知らない名前・別名表の名前 | `\![頭…,対象,引数…]`。対象が無ければ欄を置かない、引数が無ければ頭（と対象）だけ（1.2〜1.4・4.2・5.4） |
| 曲 | `prev` が在れば `\![sound,stop,prev]`、新しい名前が在れば `\![sound,loop,新]` と、曲の音量が 100 でなければ `\![sound,option,新,--volume=音量]`（7.1・7.2・7.9・7.10） |
| 環境音 | `prev` に在って新しい並びに無い名前ごとに `\![sound,stop,名]`、増えた名前ごとに `\![sound,loop,名]`（と効果音の音量の `sound,option`）。並びの比べは順を見ない（7.3） |
| 効果音 | `\![sound,play,名]`（と効果音の音量の `sound,option`）（7.4） |
| 音量 | 区分の音量を仮の値にし、区分が曲なら鳴っている曲、効果音なら鳴っている環境音の名前ごとに `\![sound,option,名,--volume=値]`。声は何も出さない（7.7・7.11） |
| 待つ | `\_w[ms]`（今の `wait` と同じ形） |
| 時間で次へ | 積まれない（`CUE.push` が印にする） |
| 位置 | `\![move,--X=横,--Y=縦,--base=screen,--base-offset=left.top,--move-offset=left.top]`。引数なしは出さず、仮の値を「無い」にする（8.1・8.8。**仮定 E**） |
| 重ね順 | 仮の値を変えた後、`spots` のアクターを覚えた数（仮の値・確定した値・無ければ 0）の大きい順、同じ数ならスコープの小さい順に並べ、`\![reset,zorder]\![set,zorder,s1,s2,…]`。引数なしは 0 に戻す（8.4・8.8） |
| 大きさ | `\![set,scaling,n]`。引数なしは 100（8.2・8.8） |
| 透明度 | `\![set,alpha,n]`。引数なしは 100（8.3・8.8） |
| 舞台・転換 | `""`（登録が在れば、その形。6.6） |

- 音の名前は値のまま渡す（7.5）。フェードは作らない（7.13）。
- 音量は、この 1 本で先に出した `！音量` の仮の値を先に見て、無ければ `CUE_STATE.volume` を使う（同じ 1 本の中で音量を変えた後の音にも効く）。
- アクターに付く値（位置・大きさ・透明度・重ね順）の対象のスコープは `spots[対象]` で引く（8.5）。無ければ `FAILURE.notation({ label = CUE_NO_SPOT, subject = 対象 })` を返し、仮の値を変えない（8.6）。全部書き（`token.force`）のトークンで対象が割り当てに無い時は、表記を出さずに黙って飛ばし（`""`）、仮の値を変えない。
- スコープの往復（8.7）: 対象のスコープが `cur_spot` と同じなら `\p` を出さない。違えば `\p[対象]` を前に、`\p[cur_spot]` を後ろに付ける。`cur_spot` が nil（1 本の頭で、まだ話し手が無い）なら戻さない（次の台詞で `emit_actor_switch` が `\p` を出す）。装いは出し直さない（**仮定 F**。OPEN QUESTION 5）。重ね順は `\p` を要らない。

#### BuilderHook（`sakura_builder.lua`・`shiori/act.lua` の入口）

| Field | Detail |
|-------|--------|
| Intent | cue のトークンを組み立てに通し、返す時に値を確定する |
| Requirements | 1.6, 5.6, 5.7, 5.9, 9.1, 9.2, 9.3, 9.4, 9.5, 9.6, 11.7 |

**Contracts**: State [x]

- `BUILDER.build(grouped, config, spots, appearance)`: `config.cue`（`CueRenderCtx`）が無ければ `CUE_RENDER.new({ instant = true })` を作る（確定はしない）。組の中のトークンの分岐に 1 つ足す。

```lua
elseif inner.type == "cue" then
    buffer:put(CUE_RENDER.render(cue_ctx, inner, actor_spots, last_spot))
```

  - `put` で足す（単独の `\` に食わせない。9.6）。`put_break` を通さない。`APPEARANCE.observe`・`STYLE.through` を通さない（9.4）。列の状態・`spot_tail`・`spot_has_text`・`pending_break` を動かさない（9.2・9.3）。`find_line_ends` は cue を読み飛ばす（今のまま）。`BUILDER.speaks` は cue を数えない（今のまま。9.1・9.5）。
  - `cue_ctx.cue_only` は、組の中でも最上位（`raw_script`）でも、cue でないトークンを 1 つでも見たら偽にする。割り当て（`spot`・`clear_spot`）は崩さない。cue を 1 つも見ていない時（`cue_seen` が偽）は 204 にしない（要件 5.9。2026-12-06 タスク 7.1 の手直しで改めた）。
  - `BUILDER.build` の複雑度は 28 から 29 になる。`-- luacheck: ignore 561` のままにする（分割は特性化テストの後の別の仕事で、この spec では入れない）。
- `SHIORI_ACT_IMPL.build`:

手順は「印を取り出す → 空なら nil → 組み立て → 5.9 → 確定 → `on_built`」の順に固める。

```lua
local marks = self.cue_marks; self.cue_marks = nil            -- 頭で取り出す（11.6）
local token = ACT.IMPL.build(self)
if token == nil then return CUE.finish_built(self, nil, marks) end
-- （今の割り込みの差し替え）
local cue_ctx = CUE_RENDER.new({ instant = self.cue_instant ~= false })
local script = BUILDER.build(token, { ..., cue = cue_ctx }, STORE.actor_spots, STORE.appearance)
if cue_ctx.cue_only and not cue_ctx.emitted then script = nil end   -- 5.9（204）
script = CUE.finish_built(self, script, marks)                 -- on_built の受け手を順に通す
if script then CUE_STATE.stage(script, cue_ctx.pending) end    -- 確定は出口で（5.6・5.7）
return script
```

- `SHIORI.request`（`shiori/entry.lua`）の出口に `CUE_STATE.commit_returned(req, response)` の 1 行を足す。`req` は今の要求そのものなので、NOTIFY で始まって GET で続くシーン（チェイントーク）でも、GET で返した値だけが確定する。`CALLBACK.sweep` が捨てた候補の値は、本文に入らないので確定しない。
- 本文に入っているかは、控えた `script` の文字列が応答の本文に含まれるかで見る（`on_built` の後の文字列を控えるので、出口の本文と同じ形である）。

  - 割り込みで差し替えた列は、差し替えの後に `BUILDER.build` へ渡るので、捨てた側の cue は比べられも確定されもしない（5.6）。
  - `act.cue_instant` は後続の spec が立てる（既定は nil で、瞬間の命令を出す）。
- ト書きで `talk` のまとめが切れること（9.2）: cue のトークンは `merge_consecutive_talks` のまとめを切り、同じ話し手の台詞が 2 つのトークンに分かれる。今もアクション行の中の `\![…]`（`sakura_script`）で同じ分かれ方が起きている。分かれても、列の状態・行末（`find_line_ends` が組全体で探す）・継ぎ目は組の中で続くので、出力は同じになる見込みである。**この見込みを特性化テストで先に確かめる**（`cue_builder_test.lua`。台詞だけの出力と、間に cue を挟んで cue の出力を取り除いた出力が一致すること。BudouX の改行・自動の待ち・行末の待ち・縦書きの列・継ぎ目の改行・選択肢の前後を含む）。一致しない型が見つかれば、`merge_consecutive_talks` で cue を挟んだ `talk` の継ぎ目を保つ直しをこの spec で入れる。

### pasta_check

#### Check（`validate/config.rs`・`validate/cues.rs`・`report.rs`・`builtins.rs`）

| Field | Detail |
|-------|--------|
| Intent | 別名表の誤り・知らない日本語の名前・字面の引数の誤りを、起動する前に知らせる |
| Requirements | 4.7, 12.1, 12.2, 12.3, 12.4, 12.5, 12.6 |

**Contracts**: Service [x]

| `FindingKind` | code | 区分 | 省く理由 | 内容 |
| ------------- | ---- | ---- | -------- | ---- |
| `ConfigCueAlias` | `config-cue-alias` | 誤り | Config（12.2） | `CueAliasError` の文言＋`[cue.alias] 名前 (line N)` |
| `CueUnknownName` | `cue-unknown-name` | 注意 | なし | 別名表にも 12 個にも無い名前で、ASCII でない字を含む（12.5） |
| `CueBadArgs` | `cue-bad-args` | 誤り | なし | 意味を知るト書きの、変数と `＠名前` を含まない引数が決まりに合わない（12.6） |

- `read_cue_aliases` は `read_aliases` と同じ形で、`CueAliasTable::from_written(rows, pasta_dsl::parser::is_id)` を呼ぶ。
- `cues::check(parsed, cue_aliases)` は、構文の段の後、飛び先の検査より前に走る（辞書の中身の一部が読めなくても、読めたファイルだけを見る）。別名表に誤りが在る時は、名前の注意を出さない（表が分からないため）。
- `ACT_METHODS` に `cue` を足し 29 個にする。`validate_scenes_test.rs` の数と、`validate_parity_test.rs` の `builtin_names_match_runtime` が合わせて変わる。
- 12.4: `references.rs` は cue を見ない（今のまま）。生成の `act:cue` は Call でないので、未定義の呼び出しにならない。
- 一致テスト（12.3）: `stops_loading` に `ConfigCueAlias` を足し、`load_failure_matches_errors` に別名表の正しい表・形の誤り・予約の名前・書けない名前の材料を足す。12 個の名前と決まりが Rust（`KNOWN_CUES`）と Lua（`CUE.KNOWN`）で同じことを、字面の引数の材料で両方に通して比べる（`CueBadArgs` の有無と、実行時の `BAD_CUE_ARGS` の有無）。

### エディタとマニュアル

#### Editors（summary）

- LSP（`visit_action.rs`）: `ScopedName.var` が在れば対象の span に変数の色、`CueArgToken::Var` は字を探して変数の色（13.6）。「」なしの文字列は `Expr::String` なので、今の `visit_expr.rs` が文字列の色を付ける。
- VSCode: `cue-arg-var`（`＄名前`・`＄＊名前`・`＄数字` の後ろが区切りか閉じ括弧）を `cue-arg-ident` の前に、対象の変数の形を `cue-command` の対象の捕まえに足す。式の「」なしの文字列は、`variable` の右辺と `call` の引数に `patterns` を足し、`cue-arg-string` と同じ種類で色付けする（13.7。**仮定 G**。OPEN QUESTION 8）。`tmGrammar.test.ts` の「代入の右辺は 1 つの種類」の固定（464〜468 行）は、文字列の部分だけ種類が変わる形へ書き直す。マニュアルの色付け（`highlight-html.mjs`）と自己テスト（`scope-map-test.mjs`・`highlight-html-test.mjs`）を通す。

#### Manual（summary）

| 章 | 書くこと | 要件 |
| -- | -------- | ---- |
| `grammar/block-structure.md` キューコマンド行 | 流れること・出力の形・エスケープと引用・変数・`＠名前`・ミリ秒・数字で始まる引数は「」・残る命令と瞬間の命令・12 個の表・外見の記録に入らないこと（表情と着せ替えはアクション行の表情の単語で）・以前の版では捨てていた（変更点）。`!emote@普通(normal)  # 何もしない` の作例を直す | 2.4, 13.1, 13.8, 13.9 |
| `grammar/variables.md` 式 | 「」なしの文字列の書ける所と条件・「」で囲む時（`＄x＝「bgm/main.ogg」`）。予約グローバル変数の表に `pasta_volume_*`・`pasta_baseware_*` | 13.2 |
| `reference/pasta-toml.md` | `[cue]` の `alias`（2 つの書き方・既定の行が無い・誤り） | 13.3 |
| `internals/talk-output.md` | トークンの表に `cue`。台詞・改行・外見の記録に数えない。同じ値の省略と確定の時 | 13.4 |
| `lua/modules/pasta-baseware.md`（新）・`SUMMARY.md`・`lua/script-api.md` | `pasta.baseware` の関数。`act:cue` | 10.7 |
| `debug/validate.md` | 報告の表に 3 つ | 13.10 |
| `reference/runtime-failures.md` | `BAD_CUE_ARGS`・`CUE_NO_SPOT` の表記 | 2.9, 6.3, 8.6 |
| スキル references | `node book/tools/gen-skill-refs.mjs` で再生成し、`--check` を通す | 13.5 |

## Data Models

| 名前 | 置き場 | 形 | 寿命 |
| ---- | ------ | -- | ---- |
| cue のトークン | `act.token[]` | `{ type="cue", def, target, args, force? }` | 1 回の組み立てまで |
| `時間で次へ` の印 | `act.cue_marks` | `{ next_ms = number }` | `SHIORI_ACT_IMPL.build` の終わりまで |
| 瞬間の命令を出さない指定 | `act.cue_instant` | `false|nil` | 後続の spec が決める |
| 仮の値 | `CueRenderCtx.pending` | `table<鍵, CueValue>` | 1 回の組み立て |
| 確定した値 | `STORE.cue_state` | `table<鍵, CueValue>` | ゴーストを読み込んでいる間（読み直しで空） |
| 区分の音量 | `save.pasta_volume_music`・`_effect`・`_voice` | `number`（0〜100） | 再起動をまたぐ |
| ベースウェア | `save.pasta_baseware_name`・`_version` | `string` | 読み直しと再起動をまたぐ |
| 別名表 | `@pasta_config.cue.alias` | `table<名前, string[] | {tag=string[], remain=boolean}>` | 読み込み |
| 出力の形の登録 | `pasta.cue` の局所の表 | `table<名前, function>` | ランタイム |

- 鍵: `頭1,頭2,…@対象`（対象が無ければ `@` の後ろは空）。`音量` は `音量@区分`。12 個の頭は名前そのもの（`{ "曲" }` など）とする。
- 比べ方: `args` の並びが同じ（`環境音` は集まりとして同じ）なら同じ値。

## Error Handling

| 場面 | 扱い | 要件 |
| ---- | ---- | ---- |
| 別名表の誤り | 読み込みのエラー（pasta.dll は読み込みで止まる）。`pasta_check` は `config-cue-alias` の誤り | 4.4〜4.7, 12.1 |
| 対象・引数の変数に値が無い | 積まない。`UNDEFINED_VAR` | 2.10 |
| `＠名前` が引けない | 積まない。報告は単語の側の `WORD_NOT_FOUND` の 1 回だけ | 2.11 |
| 値が表・関数など | 積まない。`NOT_STRING` | 2.9 |
| 意味を知るト書きの引数・対象の要否が決まりに合わない | 積まない。`BAD_CUE_ARGS`（新） | 6.3, 7.12 |
| 対象のアクターがスコープの割り当てに無い | その位置に失敗の表記を出し、タグを出さない。`CUE_NO_SPOT`（新）。ログの警告も今の `FAILURE` の出し方のまま | 8.6 |
| `CUE.define_format` の関数がエラーを投げた | そのまま伝える（止まるエラーの今の流儀） | 11.5 |
| 同じ名前を `define_format` で 2 回 | 後の登録で置き換え、警告を 1 行 | 11.5 |

- 失敗の表記は `FAILURE.report`（積む時）と `FAILURE.notation`（組み立ての中）で出す。`[logging] balloon_warning` が偽なら、表記は出ずログの警告だけになる（今のまま）。

## Testing Strategy

### Unit Tests

- 文法（`cue_cmd_grammar_test.rs`・`cue_cmd_parse_test.rs`）: `＠＄０`・`（＄１）`・`（＄＊名前）` が変数になる。`（＄１００円）`・`（＄％x）`・`＠＄０ｘ` は今までどおり字。`＠アクター:名前` は `actor` と `name` のまま（2.7, 2.8, 1.5）。
- 文法（`bare_string_test.rs`）: `＞消えて現れる（さくら、いちばん前）`・`＞x（場所：屋上）`・`＄＊席＝いちばん前` が文字列。`＄x＝あ＃コメント` はコメント、`＞＞` は今までどおりエラー、`＄x＝0１教室` はエラー、`さくら：＠笑顔（にっこり）おはよう` は単語＋地の文（3.1〜3.4, 3.6）。
- `CueAliasTable`（`pasta_core`）: 2 つの形・`remain` を省く・既定の行が無い・誤りの 9 種と文言（4.1, 4.3〜4.6）。`check_literal` の 12 個の境目（12.6）。
- `cue_test.lua`: 定義の引き方（別名・12 個・知らない名前）、値の無い変数・表の値・`＠名前` の引けない時の報告と積まないこと、引数の決まりの誤り、`時間で次へ` の印、`on_push` が積む直前に呼ばれること、`names`・`values`・写しと置き直し・全部書きのトークン（2.9〜2.11, 6.3, 7.12, 8.9, 8.10, 11.1〜11.4, 11.6）。
- `cue_render_test.lua`: 既定の形の表の各行、エスケープと引用（`a,b`・`x]y`・`"q"`）、数の表記、同じ値の省略（仮の値・確定した値）、「無い」の形、音量 100 と 100 でない時、音量を変えた時の鳴っている音への `option`、重ね順の並べ方（同じ数・覚えていないアクター）、`\p` の往復と 1 本の頭、割り当てに無いアクター、areka と SSP での `play`・`parallel`、`define_format` の差し替えと `default`、瞬間の命令を出さない組み立て（1.2〜1.4, 2.1〜2.3, 5.3〜5.5, 6.4〜6.6, 7.1〜7.11, 8.1〜8.8, 11.5, 11.7）。
- `baseware_test.lua`: `basewareversion` から名前と版、`areka` の大小、届く前と読めない名前、`at_least` の境目、保存からの復元（読み直し）、`basewareversion` が届くたびの上書き（10.1〜10.5, 10.8）。

### Integration Tests

- 生成（`cue_command_codegen_test.rs`）: CodeGen の表の各行と、`！select` が今のままであること・ローカルシーンとグローバルシーンの頭で同じ形であること（1.1, 1.7, 1.8, 2.3, 2.7, 2.11）。
- 組み立て（`cue_builder_test.lua`）: 特性化（9.2 の一致。上の BuilderHook の節）、選択肢の前後（9.3）、外見の記録が変わらないこと（9.4）、単独の `\` の後（9.6）、ト書きだけで同じ値なら nil（5.9）、NOTIFY では確定しないこと・NOTIFY で始まり GET で続くチェイントークでは GET の分を確定すること（5.7）、割り込みで差し替えた列と `CALLBACK.sweep` が捨てた候補の値を覚えないこと（5.6）、ト書きだけの割り込みでチェインが残ること（9.5）。
- 読み込み（`pasta_lua/tests/loader/`）: `[cue.alias]` の誤りで読み込みが止まり、文言に表・名前・行が入ること（4.4〜4.6）。読み込むたびに覚えた値が空であること（5.8）。
- 検査（`validate_parity_test.rs`・新しい `validate_cues_test.rs`）: 別名表の誤りの一致、`config-cue-alias` が省く理由に入ること、名前の注意（日本語の知らない名前は注意・英字は出ない）、字面の引数の誤り、12 個の決まりの Rust と Lua の一致（4.7, 12.1〜12.6）。

### Regression（3.5）

- `corpus_reading_test.rs`: リポジトリの `*.pasta`（見本ゴースト・テストの材料）を全部読み、構文の成否が変わらず、`string_bare` に当たった所が 1 つも無いことを確かめる。
- 見本ゴーストの生成の期待値ファイル（`sample.expected.lua` ほか）が変わらないこと。
- LSP の `diagnostics_test.rs`（`＞＞` の材料）が今のまま通ること。

## Supporting References

### 出るさくらスクリプトの例（SSP と areka に同じ）

```pasta
＊鐘
    ％さくら、うにゅう
    さくら：おはよう。
    ！効果音（「se_bell.wav」）
    ！透明度＠うにゅう（５０）
    さくら：鐘だね。
```

`\p[0]おはよう。（今の待ちと改行）\![sound,play,se_bell.wav]\p[1]\![set,alpha,50]\p[0]鐘だね。\e`

- 透明度の対象のうにゅうはスコープ 1 で、今の吹き出しは 0 なので、`\p[1]` で移って `\p[0]` で戻る。
- 次の 1 本で同じ `！透明度＠うにゅう（５０）` を書いても、覚えた値と同じなので出ない。

## 設計ディスカッションで決めたこと（2026-12-05。全議題を推奨案で確定）

本文の **仮定 A〜G** は、下のとおり確定した。

| 番号 | 議題 | 決定 |
| ---- | ---- | ---- |
| 1（A） | 式の中に入れ子で書いた `＠関数（…）` の引数 | 「」なしの文字列を読まない。`＠関数（…）` の引数は、どこに書いても今の式のまま |
| 2（B） | act に足すメソッドの名前 | `cue`（`ACT_METHODS` が 29 個になり、`＞cue` は組み込みの飛び先に当たる） |
| 3（D） | ベースウェアの判定を読み直しの後も保つ材料 | `＄＊pasta_baseware_name`・`_version` に保存し、`basewareversion` が届くたびに上書きする。`Sender` とは照らさない。SSP が読み直しの後に送り直すかは実機で確かめる |
| 4（E） | `！位置` のタグ | `\![move,--X=,--Y=,--base=screen,--base-offset=left.top,--move-offset=left.top]`（`moveasync` でない。時間は付けない）。SSP の実機で確かめる |
| 5（F） | スコープの往復の後に装いを出し直すか | 出し直さない。SSP の実機で確かめ、崩れれば出し直す |
| 6 | 同じ値の比べと 204 の判定の場所 | 組み立ての中で比べ、cue だけの 1 本で何も出なければ nil |
| 7 | 区分の音量の置き場 | 予約グローバル変数 `＄＊pasta_volume_music`・`_effect`・`_voice` |
| 8（G） | VSCode で「」なしの文字列に付ける種類 | `cue-arg-string` と同じ種類。代入の右辺と `＞` の引数の固定のテストを書き直す |
| 9（C） | `！音量（）`（引数なし） | 引数の誤り（`BAD_CUE_ARGS`） |
| 10 | 新しい失敗のラベル | `BAD_CUE_ARGS`（ト書きの引数が合わない）・`CUE_NO_SPOT`（対象のアクターが割り当てに無い） |
| 11 | ト書きの引数の `＠名前` を引く所 | 対象の値が登録されたアクターなら、そのアクターの辞書 → シーン → グローバル。対象が無いかアクターでなければ、シーン → グローバル |
| 12 | 返さなかった応答の値 | 確定を `SHIORI.request` の出口の 1 か所へ移し、返した応答に入った 1 本の値だけを確定する。`CALLBACK.sweep` が捨てた候補・NOTIFY・エラーの応答は覚えない。タグを出さない値（声の音量）だけの 1 本は、NOTIFY でない 200・204 の応答で確定する |

2026-12-06（開発者の判断）: 全部書きで割り当てに無いアクターは黙って飛ばす。作者が書いたト書きは今までどおり失敗（`CUE_NO_SPOT`）として出す。

2026-12-06（実装の判断）: タグを出さない値（今は声の音量）は画面と合わせる物が無いので、「返した時に確定する」の外に置く。ト書きだけで何も出さなかった 1 本の仮の値に違う値が在れば、204 はそのままに、空の文字列で控え、NOTIFY でない 200・204 の応答の出口で確定する（`！音量（声、n）` の値と保存を失わないため。7.7・7.8）。同じ要求でほかの 1 本が 200 を返しても、何も出さなかった 1 本は捨てた候補ではないので確定する。
