# 設計: scene-stage-attributes

## Overview

**Purpose**: シーンに「着いた」時に、そのシーンの階層（ファイル属性 → グローバル → ローカル）の柱（`＆名前：値`）を、着いた後の最初のアクション行の 1 本へ、ト書きとして自動で打つ。ゴーストの作者は、場面の曲・環境の音・走り方を、柱だけで決められる。

**Users**: ノベルゲームを書くゴーストの作者（柱を書く）と、後続の spec（`novel-talk-flow` は `＆再生モード` を登録した柱として載せ、着いた時の知らせを受ける。`novel-checkpoint-rollback` は知らせで控えを取り直し、ロードの口で柱を打ち直す）。

**Impact**: 今の pasta は柱を属性の倉にしまうだけで、さくらスクリプトに何も出さない。この設計は、新しい Lua のファイル `pasta/pillar.lua` に柱のすべてを置き、`act.lua`・`shiori/act.lua`・`shiori/entry.lua` には入口の数行だけを足す。生成コードは、`init_scene` にローカルの登録名と引数を渡す形と、属性の項目の「」の印の 2 点だけ変わる。柱として打つ名前を書いていない辞書の出力は 1 バイトも変わらない。

### Goals

- 着いた時の判定（イベント・最後の行の `＞` は着く。途中の行の `＞`・`＠` は着かない）を、`restore_scene` の深さ 1 つで行う。
- 柱を最初のアクション行の 1 本まで待ち、台詞を出さなかった流れでは打たない。
- 柱の出力を `cue-command-runtime` のト書きの口（`CUE.push`・`cue` のトークン・`CUE_RENDER`・`CUE_STATE`）にそのまま載せ、出力の形・同じ値の扱い・行末・確定の規則を同じ名前のト書きと揃える。
- 後続の spec 向けに、柱の登録の口・着いた時の知らせの口（2 段）・ロードの口を 1 つずつ持つ。
- `pasta_check validate` で柱の値を、ト書きの字面の引数と同じ検査で確かめる。

### Non-Goals

- ト書きの出力の形・別名表・残る命令の覚え方（`cue-command-runtime`）。
- 走り方の意味・1 本の区切り方（`novel-talk-flow`）、控えと戻る仕組み（`novel-checkpoint-rollback`）、シーンの頭の `！転換` が柱を包む並べ替え（`novel-areka-output`）。
- 文法とパーサーの、属性の値の数の読み方（`attr_value` の 1 か所。要件 14）のほかの変更。
- 柱に対象（アクター）を書く構文。

## Boundary Commitments

### This Spec Owns

- 着いた時の判定（`init_scene` と `restore_scene` の深さ）と、着いた時の控え（Arrival）。
- 柱の引き方（階層の重ね）・柱として打つ名前の絞り込み・柱の値の読み方（「なし」・並び・「」）。
- 柱を最初のアクション行の 1 本まで待つこと、差し込む位置、同じ名前の重ね、数えない流れの取り消し。
- 3 つの口の形: 柱の登録の口（`PILLAR.register`）、着いた時の知らせの口（`PILLAR.on_arrive`）、ロードの口（`PILLAR.apply`）。
- 要求の出口での、着いたことの確定と取り消し（`PILLAR.commit_returned`）。
- 生成コードの 2 点（`init_scene` の引数・属性の項目の `quoted` の欄）。
- `pasta_check validate` の柱の値の検査。
- マニュアルの属性の節・内部設計の節と、スキル references の再生成。

### Out of Boundary

- `cue` のトークンをタグにする形、同じ値なら出さない判定、仮の値と確定（`CUE_RENDER`・`CUE_STATE` の働き）。この spec は使うだけで、意味を変えない。
- 別名表の読み込みと検査、意味を知る 12 個の決まり（`CUE.KNOWN`・`KNOWN_CUES`）。
- `＆再生モード` の値と意味、「今のシーン」の持ち方（`novel-talk-flow`）。控えの中身と戻し方（`novel-checkpoint-rollback`）。
- シーンを選ぶ属性の働き（条件・優先・重み・順番）と、`SCENE.attrs` が返す形。
- 文法（`grammar.pest`）の `attr_value` のほかの規則、パーサーのほかの所、`element_gen.rs`。
- `sakura_builder.lua` と `cue.lua`（触らない）。

### Allowed Dependencies

- `pasta/pillar.lua` が読んでよい物: `pasta.cue`（`CUE.push`・`CUE.def`・`CUE.KNOWN`・`CUE.names`）、`pasta.cue_state`（`get`・`key_of`・`returned`）、`pasta.store`（`scene_attrs`・`co_scene`）、`pasta.scene`（`SCENE.get`）、`pasta.shiori.event.callback`（`pending`。要求の出口でだけ、遅延で読む）、`@pasta_log`。
- `pasta/pillar.lua` は `pasta.act`・`pasta.shiori.act`・`pasta.shiori.event`（`init.lua`）を読まない（循環を作らない）。
- 依存の向き: `store`・`cue_state`・`cue`・`scene` → `pillar` → `act` → `shiori.act` → `shiori.entry`。左から右へだけ読む。例外は `pasta.shiori.event.callback` の 1 つで、要求の出口（`commit_returned`）の中でだけ遅延で読む（`callback` は `pillar` を読まないので循環しない）。
- 先に入るこの spec は、後続の spec の関数を呼ばない。後続の spec が `PILLAR.register`・`PILLAR.on_arrive` に登録し、`PILLAR.apply` を呼ぶ。

### Revalidation Triggers

- `init_scene` の引数の並び（`init_scene(self, scene, scene_name, local_scene_name, local_key, args, line_map)`）を変える時: 生成・見本の期待値ファイル・手書きのテスト・`scene-exact-match`・`choice-condition-timeout` の `act.lua` の作業。
- 知らせ（`ArrivalNotice`）の欄・段の名前・出す時（要求の出口）を変える時: `novel-talk-flow`・`novel-checkpoint-rollback`。
- 登録の口の受け手の形（`fn(act, args, ctx)`）を変える時: `novel-talk-flow`。
- ロードの口の形と、止める物の選び方を変える時: `novel-checkpoint-rollback`・`novel-save-slots`。
- 属性の倉の項目の `quoted` の欄を変える時: 倉を読むほかの物（今は無い）。
- `CUE_STATE.returned`（返した応答かの判定）を変える時: `cue-command-runtime` の確定。

## Architecture

### Existing Architecture Analysis

- シーン関数は、頭で `act:init_scene(SCENE, 書いたグローバル名, 書いたローカル名|nil, 行の対応)` を呼ぶ。途中の行の `＞`（`call_restore`）・`＠単語`（`act:word`）・`＠関数`（`call_expr`）・`＠＊関数`（`global_fn`）は、どれも `ACT_IMPL.restore_scene` を通る。最後の行の `＞` は `return act:call(...)` で、`restore_scene` を通らない。イベント・選択肢・シーン再生は、新しい act で始まる。
- 出力は `ACT_IMPL.build`（素の組み立て。平らなトークン列を取り出してまとめる）を、`SHIORI_ACT_IMPL.build` が包んでさくらスクリプトにする。チェイントーク中断のシーン（`run_interrupt_scene`）とおすすめメニューのシーン（`run_menu`）は、素の組み立てだけを使う。
- ト書きは `CUE.push(act, 名前, 対象, 引数)` が検査して `act.token` の末尾へ `cue` のトークンを積む（合わなければ `FAILURE.report` が失敗の表記を `act.token` へ積む）。タグにするのは組み立ての中の `CUE_RENDER`、確定は要求の出口の `CUE_STATE.commit_returned`（NOTIFY でない 200 の本文に入った物だけ）。
- 属性は、生成コードの `PASTA.set_scene_attrs(SCENE, 関数名, { … })` で `STORE.scene_attrs[グローバルの登録名][関数名]` に入る。`__start__` の並びはファイル属性を含み、名前付きのローカルは自分の属性だけを持つ。生成で「」の有無が消える。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Gen[生成コード init_scene] --> ActInit[act.lua init_scene]
    ActRestore[act.lua restore_scene 深さ] --> ActInit
    ActInit -->|深さ 0| Arrive[PILLAR arrive]
    Arrive --> Collect[PILLAR collect 階層と値]
    Collect --> Store[STORE scene_attrs]
    Arrive -->|仮| Receivers[着いた時の受け手]
    ActBuild[act.lua build] --> Settle[PILLAR settle]
    Settle --> CuePush[CUE push]
    Settle --> Registered[登録された柱の受け手]
    ShioriBuild[shiori act build] --> ActBuild
    ShioriBuild --> Stage[PILLAR stage]
    Entry[shiori entry 要求の出口] --> Commit[PILLAR commit_returned]
    Commit -->|確定 または 取り消し| Receivers
    Commit --> Returned[CUE_STATE returned]
    Loader[後続 spec のロード] --> Apply[PILLAR apply]
    Apply --> Collect
    Apply --> CuePush
    Check[pasta_check cues] --> CheckLiteral[pasta_core check_literal]
```

**Architecture Integration**:

- **Selected pattern**: 新しい 1 ファイル（`pasta/pillar.lua`）に柱の責務をまとめ、既存のファイルには入口だけを置く。柱の出力は、今のト書きの口に載せる（作り直さない）。
- **Domain boundaries**: 着いた時の判定の材料（深さ・引数）は `act.lua`、判定の後のすべては `pillar.lua`、1 本と応答の対応付けは `shiori/act.lua`・`shiori/entry.lua` の入口。タグの形と確定は `cue-command-runtime` のまま。
- **Existing patterns preserved**: 受け手を足す口は `CUE.on_push`・`CUE.define_format` と同じ流儀（登録した順に呼ぶ・同じ名前の 2 度目は置き換えて警告）。確定は `CUE_STATE` と同じ「返した応答でだけ」。生成は行を足さず、同じ行に書く。
- **New components rationale**: `pillar.lua` 1 つだけ。登録・知らせ・ロード・待つ仕組みは、どれも同じ「階層を引いた柱の並び」を使うので、分けない。
- **Steering compliance**: マニュアルが文法の唯一の権威（同じ変更で直し、スキル references を再生成）。コメントは理由だけ（`.kiro` への参照を書かない）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| ランタイム | LuaJIT 2.1（mlua 0.12） | `pillar.lua` と入口 | 新しい依存なし。`debug` ライブラリは使わない（既定で読み込まない） |
| 生成 | Rust（`pasta_lua` の `scope_gen.rs`） | `init_scene` の引数・`quoted` の欄 | `fill_line_maps` は変えない |
| 検査 | Rust（`pasta_check`・`pasta_core::check_literal`） | 柱の値の静的な検査 | 新しい依存なし |
| 文書 | mdBook・`book/tools/gen-skill-refs.mjs` | マニュアルとスキル references | — |

## File Structure Plan

### Directory Structure

```
crates/pasta_lua/
├── pasta_scripts/pasta/
│   └── pillar.lua                  # 新規。柱の引き方・値の読み方・名前の絞り込み・着いた時の控えと差し込み・登録の口・知らせの口・ロードの口・要求の出口での確定と取り消し
└── tests/
    ├── scene_pillar_e2e_test.rs    # 新規。DSL から生成したシーンを SHIORI.request の出口まで通す結合テスト
    └── lua_specs/
        └── pillar_test.lua         # 新規。柱のテスト（sakura_builder_test.lua には足さない）
```

### Modified Files

- `crates/pasta_dsl/src/parser/grammar.pest` — `attr_value` の数の選択肢を「数の後に囲まない値の字が続かない時だけ」にする 1 か所（要件 14。例 `number_literal ~ !attr_string_char`）。パーサーのテストに `＆環境音：1、2`・`＆見出し：1話`・`＆待つ：500`・条件の属性の場合を足す。
- `crates/pasta_lua/pasta_scripts/pasta/act.lua` — `ACT_IMPL.line` で、アクション行の頭の位置（`self._line_buf = self.token`・`self._line_at = #self.token + 1`）と、今のトークン列の行の頭の一覧（`self._line_heads`。トークン列が替われば作り直す）を控える。`init_scene` に `local_key`・`args` を足し（`line_map` は最後のまま）、深さ 0 なら `PILLAR.arrive` を呼ぶ 1 行。`restore_scene` で `self._call_depth` を増やして戻す。`ACT_IMPL.build` の頭で `PILLAR.settle(self)` を呼ぶ 1 行。`local PILLAR = require("pasta.pillar")`。
- `crates/pasta_lua/pasta_scripts/pasta/shiori/act.lua` — `build` の頭で `PILLAR.mark()` を取り、返す前に `PILLAR.stage(self, script, mark)`。`cue_marks` を読む行を `ACT.IMPL.build` の後へ移す（柱の `時間で次へ` を同じ 1 本で読むため）。
- `crates/pasta_lua/pasta_scripts/pasta/shiori/entry.lua` — `CUE_STATE.commit_returned` の隣に `PILLAR.commit_returned(req, response)` の 1 行。
- `crates/pasta_lua/pasta_scripts/pasta/cue_state.lua` — 「返した応答に入ったか」の判定を `CUE_STATE.returned(req, response, script)` として外へ出し、`commit_returned` もそれを使う（判定を 2 か所に書かない）。
- `crates/pasta_lua/pasta_scripts/pasta/scene.lua` — `SceneAttrItem` の型の注記に `quoted` の欄を足す（働きは変えない。`SCENE.attrs` は今のまま 3 欄だけ写す）。
- `crates/pasta_lua/src/code_gen/scope_gen.rs` — `init_scene` の行に登録名（`__start__` を含む）と `args` を足す。宣言の値が「」で囲んだ文字列（`AttrValue::String`）なら項目に `quoted = true` を足す。
- 生成の形に合わせて直す物（1 つのタスクにまとめる）: `crates/pasta_lua/src/code_gen/scope_gen_tests.rs`、`crates/pasta_lua/tests/transpiler/*.rs`（`basic_test.rs`・`source_map_seam_test.rs` ほか）、`crates/pasta_lua/tests/transpiler/snapshots/*.snap`、`crates/pasta_lua/tests/fixtures/sample.generated.lua`・`sample.expected.lua`、`crates/pasta_shiori/tests/runtime_error_balloon_e2e_test.rs`（`init_scene` の形を照らす所があれば）、`init_scene` の 4 つ目に行の対応を渡している手書きの Lua テスト（`act_init_scene_global_record_test.lua`・`failure_sites_test.lua`・`shiori_entry_test.lua` など）。
- `crates/pasta_lua/tests/lua_specs/init.lua` — `pillar_test` の 1 行。
- `crates/pasta_check/src/validate/cues.rs` — 柱の値の検査（`check_pillars`）と値を引数の並びにする関数。`crates/pasta_check/src/validate/mod.rs` — 呼ぶ 1 行。`crates/pasta_check/tests/validate_cues_test.rs` — 柱の場合。
- `book/src/grammar/block-structure.md` — 属性の節に「柱」の小節を足し、545 行と 624 行の記述を改める。
- `book/src/internals/talk-output.md` — 「ト書きの出力」の後に「柱」の節。
- `book/src/internals/transpiler.md`（生成例の `init_scene` の行と「3 つの定数」の記述）・`book/src/internals/internal-modules.md`（`init_scene` のシグネチャと例・「第 4 引数」・属性の項目の `quoted` の欄）・`book/src/internals/loader.md`（`init_scene` の記述） — 生成の形の変更に合わせて直す。
- `.claude/skills/pasta-ghost-authoring/references/`・`.claude/skills/pasta-lua-coding/references/` — `node book/tools/gen-skill-refs.mjs` で再生成（手で編集しない）。

## System Flows

### 着いてから確定まで

```mermaid
sequenceDiagram
    participant Scene as シーン関数
    participant Act as act.lua
    participant Pillar as pillar.lua
    participant Shiori as shiori act build
    participant Entry as entry.lua
    participant Recv as 受け手
    Scene->>Act: init_scene 登録名と引数
    Act->>Pillar: arrive 深さ 0 のときだけ
    Pillar->>Pillar: collect 階層を引いて柱を決める
    Pillar->>Recv: 仮
    Scene->>Act: 台詞やト書きを積む
    Shiori->>Pillar: mark
    Shiori->>Act: build
    Act->>Pillar: settle
    Pillar->>Pillar: アクション行が在れば位置へ差し込む
    Shiori->>Pillar: stage 組み立てた文字列
    Entry->>Pillar: commit_returned 要求と応答
    Pillar->>Recv: 確定 または 取り消し
```

- 位置は `act.token` の表そのもの（`buf`）と、着いた時の `#buf + 1`（`at`）で控える。`yield` は `act.token` を新しい表に替えるので、表が違えば前の 1 本から持ち越した着地とみなし、新しい 1 本の頭に入れる。`get_property` は元の表を戻すので、位置は保たれる。
- 確定は、組み立てた文字列が返した応答に入った時（`CUE_STATE` と同じ判定）。応答に入らなかった・NOTIFY・止まった流れは取り消す。

### 1 つの着地の状態

```mermaid
stateDiagram-v2
    [*] --> Pending: arrive で仮
    Pending --> Pending: アクション行の無い 1 本や区切り
    Pending --> Settled: settle で差し込む
    Settled --> Staged: stage で文字列に結ぶ
    Settled --> Cancelled: 文字列に結ばれずに要求が終わる
    Staged --> Confirmed: 返した応答に入った
    Staged --> Cancelled: 応答に入らない または 割り込みで差し替え
    Pending --> Cancelled: 要求の出口で流れが残っていない
    Confirmed --> [*]
    Cancelled --> [*]
```

- 「流れが残っている」は、着いたコルーチンが止まっていて、`STORE.co_scene` か `CALLBACK.pending` に在ること。チェイントークの続きとコールバックの待ちは残り、捨てた act・終わった流れ・メニューは残らない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1, 1.2 | イベントと最後の行の `＞` は着く | ActEntry, Pillar | `init_scene`・`PILLAR.arrive` | 着いてから確定まで |
| 1.3, 1.4, 1.5 | 途中の行の `＞`・`＠` とその先、戻りは着かない | ActEntry | `restore_scene` の深さ | — |
| 1.6, 1.7 | 再開・関数の先は着かない | ActEntry（何もしない） | — | — |
| 1.8 | Lua の `act:call` は着く・`act:call_restore` は着かない | ActEntry | 同上 | — |
| 2.1, 2.2 | 流れの最初のアクション行まで待つ・台詞なしで終われば取り消す | Pillar, ShioriActEntry, EntryHook | `settle`・`stage`・`commit_returned` | 1 つの着地の状態 |
| 2.3, 2.4 | 数えるのはアクター行と選択肢の行（字の有無に依らない） | Pillar | `is_action_line` | — |
| 2.5 | NOTIFY は数えない | Pillar | `arrive` | — |
| 2.6 | 柱だけで 204 を 200 にしない | Pillar | `settle`（アクション行の 1 本にだけ入れる） | — |
| 2.7 | 返った時だけ数える（メニュー・捨てた act・差し替えた割り込みは数えない） | Pillar, ShioriActEntry, EntryHook | `stage`・`commit_returned` | 1 つの着地の状態 |
| 3.1, 3.2 | 着いた位置に入れる | Pillar | `arrive`（`buf`・`at`）・`settle` | 着いてから確定まで |
| 3.3 | 1 度だけ打つ | Pillar | `settle`（済んだ着地を外す） | — |
| 3.4, 3.5 | 中継のシーン・同じ名前は後の位置と値 | Pillar | `settle` の組と重ね | — |
| 3.6, 3.7 | ト書きと同じ規則で出す | Pillar, CUE（既存） | `CUE.push`・`cue` のトークン | — |
| 4.1, 4.2, 4.3, 4.4, 4.5, 4.6 | 階層の重ね・登録名で引く | Pillar, Generator | `PILLAR.collect`・`init_scene` の `local_key` | — |
| 4.7 | 着いた時点の倉から読む | Pillar | `arrive` で `collect` | — |
| 4.8 | `SCENE.attrs` を変えない | Generator, SceneDoc | `quoted` の欄 | — |
| 5.1, 5.2, 5.3 | 打つ名前の絞り込み | Pillar | `is_pillar_name` | — |
| 5.4, 5.5 | 対象の要る名前と値の誤りは失敗の表記 | Pillar, CUE（既存） | `CUE.push` の検査 | — |
| 5.6 | 瞬間の命令も着くたびに打つ | Pillar | `settle` | — |
| 6.1, 6.2, 6.3, 6.4, 6.5, 6.6 | 値の読み方 | Pillar, Generator | `parse_value`・`quoted` | — |
| 7.1, 7.2, 7.3, 7.4 | 上書き・同じ値・戻さない | Pillar, CUE_RENDER（既存） | — | — |
| 8.1, 8.2, 8.3, 8.4, 8.5 | 登録の口 | Pillar | `PILLAR.register` | — |
| 9.1, 9.2, 9.3, 9.4, 9.5, 9.6 | 知らせの口（2 段） | Pillar, EntryHook | `PILLAR.on_arrive`・`commit_returned` | 着いてから確定まで |
| 10.1, 10.2, 10.3, 10.4, 10.5, 10.6, 10.7, 10.8 | ロードの口 | Pillar | `PILLAR.apply` | — |
| 11.1, 11.2, 11.3, 11.4 | 互換とテスト | 全体 | — | — |
| 12.1, 12.2, 12.3, 12.4, 12.5 | マニュアルとスキル references | Manual | — | — |
| 13.1, 13.2, 13.3, 13.4 | `pasta_check` の検査 | PillarCheck | `check_pillars` | — |
| 14.1, 14.2, 14.3, 14.4, 14.5, 14.6 | 数字で始まる属性の値 | Grammar, Manual | `attr_value` | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| Pillar（`pillar.lua`） | Lua ランタイム | 柱のすべて | 1.1, 1.2, 2.1〜2.7, 3.1〜3.7, 4.1〜4.7, 5.1〜5.6, 6.1〜6.5, 7.1〜7.4, 8.1〜8.5, 9.1〜9.6, 10.1〜10.8 | CUE (P0), CUE_STATE (P0), STORE (P0) | Service, Event, State |
| ActEntry（`act.lua`） | Lua ランタイム | 深さ・着地の材料・settle の入口 | 1.1〜1.8 | Pillar (P0) | Service |
| ShioriActEntry（`shiori/act.lua`） | SHIORI 層 | 1 本と文字列の対応付け | 2.1, 2.7, 3.6 | Pillar (P0) | Service |
| EntryHook（`shiori/entry.lua`）・`CUE_STATE.returned` | SHIORI 層 | 要求の出口での確定と取り消し | 2.1, 2.5, 2.7, 9.4 | Pillar (P0) | Service |
| Generator（`scope_gen.rs`） | 生成 | 登録名・引数・「」の印 | 4.4, 4.5, 4.8, 6.3, 6.6, 9.2 | — | — |
| PillarCheck（`pasta_check` の `cues.rs`） | 検査 | 柱の値の静的な検査 | 13.1〜13.4 | `check_literal` (P0) | Service |
| Grammar（`grammar.pest` の `attr_value`） | パーサー | 数字で始まる属性の値を囲まない文字列として読む | 14.1〜14.5 | — | — |
| Manual | 文書 | 属性の節・内部設計 | 12.1〜12.5 | gen-skill-refs (P1) | — |

### Lua ランタイム

#### Pillar（`crates/pasta_lua/pasta_scripts/pasta/pillar.lua`）

| Field | Detail |
|-------|--------|
| Intent | 着いたシーンの柱を決め、最初のアクション行の 1 本へ入れ、口を通して後続の spec に渡す |
| Requirements | 1.1, 1.2, 2.1〜2.7, 3.1〜3.7, 4.1〜4.7, 5.1〜5.6, 6.1〜6.5, 7.1〜7.4, 8.1〜8.5, 9.1〜9.6, 10.1〜10.8 |

**Responsibilities & Constraints**

- 柱の並びを、着いた時点の倉から引く（`collect`）。重ねる規則は属性の倉の「並びと重なり」と同じ（同じ名前は、値は後（ローカル）、位置は先）。
- 打つ名前を絞る: `CUE.KNOWN[名前]`・別名表の名前・登録された柱の名前だけ。`＄` で始まる項目・条件（`op` の在る項目）・フラグは入れない。選び方の予約の 6 つは 3 つのどれにも入らない（別名表と登録の口が予約を拒むため）ので、絞り込みの結果に出ない（5.2）。
- 柱の出力は `CUE.push` に任せる（検査・失敗の表記・`on_push`・`時間で次へ` の印もそのまま）。位置を指定するため、`act.token` を一時の表に差し替えてから `CUE.push` を呼び、出来たトークン列を位置へ差し込む。`cue.lua` は変えない。
- 登録された柱の受け手も、同じ差し替えの中で呼ぶ（受け手が積んだ物は柱の位置に入る）。受け手を呼ぶ間は `act._call_depth` を 1 増やす（受け手がシーンを呼んでも着かない）。
- 状態は 3 つだけ持つ: act ごとの未確定の着地の列（`act._pillar`）、組み立て中に差し込んだ着地の列（`settled`）、文字列に結んだ着地の列（`staged`）。要求の出口で `settled`・`staged` を空にする。登録の表と受け手の列はモジュールの中に持つ（`CUE` の受け手と同じ）。`STORE` には何も足さない。

**Dependencies**

- Inbound: `act.lua`（`arrive`・`settle`）、`shiori/act.lua`（`mark`・`stage`）、`shiori/entry.lua`（`commit_returned`）、後続の spec（`register`・`on_arrive`・`apply`） (P0)
- Outbound: `pasta.cue`（`push`・`def`・`KNOWN`・`names`）、`pasta.cue_state`（`get`・`key_of`・`returned`）、`pasta.store`（`scene_attrs`・`co_scene`）、`pasta.scene`（`get`）、`pasta.shiori.event.callback`（`pending`。遅延） (P0)
- External: `@pasta_log`（誤り・警告） (P2)

**Contracts**: Service [x] / API [ ] / Event [x] / Batch [ ] / State [x]

##### Service Interface

```lua
---@class PillarItem
---@field name string                 柱の名前（属性の名前）
---@field args (string|number)[]      読んだ引数（「なし」と空は {}）
---@field registered boolean          登録された柱なら真

---@class PillarCtx
---@field load boolean                ロードの口から呼んだ時だけ真
---@field global string               グローバルの登録名（例 "会話_1"）
---@field local_key string            ローカルの登録名（グローバル自身は "__start__"）
---@field scene_name string|nil       書いたグローバル名（ロードの口では nil）
---@field local_scene_name string|nil 書いたローカル名

---@alias PillarReceiver fun(act: table, args: (string|number)[]|nil, ctx: PillarCtx)
---@alias ArrivalReceiver fun(notice: ArrivalNotice)

--- 選び方の予約の 6 つ（pasta_core の PRIORITY_KEYS・WEIGHT_KEYS・ORDER_KEYS と同じ表。CUE.KNOWN と同じく Lua へ写す）
---@type table<string, true>
PILLAR.SELECT_KEYS = { ["優先"] = true, priority = true, ["重み"] = true, weight = true, ["順番"] = true, index = true }

--- 着いた時の控え（init_scene から、深さ 0 のときだけ呼ばれる）
---@param act table
---@param scene table SCENE（__global_name__ を持つ）
---@param scene_name string|nil
---@param local_scene_name string|nil
---@param local_key string 生成コードだけが渡す（手書きの Lua の `act:init_scene(SCENE)` は渡さないので、arrive は呼ばれない）
---@param args table|nil
function PILLAR.arrive(act, scene, scene_name, local_scene_name, local_key, args) end

--- 未確定の着地を、アクション行の在る 1 本へ差し込む（ACT_IMPL.build の頭から呼ばれる）
---@param act table
function PILLAR.settle(act) end

--- 組み立ての頭で取る印（settled の長さ）
---@return integer
function PILLAR.mark() end

--- 組み立てた文字列を、mark より後に差し込んだ着地に結ぶ
---@param act table
---@param script string|nil
---@param mark integer
function PILLAR.stage(act, script, mark) end

--- 要求の出口で、着地を確定か取り消しにし、受け手へ知らせる
---@param req table
---@param response string
function PILLAR.commit_returned(req, response) end

--- 柱を名前で登録する。拒んだら偽
---@param name string
---@param fn PillarReceiver
---@return boolean
function PILLAR.register(name, fn) end

--- 着いた時の知らせの受け手を足す（登録した順に呼ぶ）
---@param fn ArrivalReceiver
function PILLAR.on_arrive(fn) end

--- ロードと巻き戻し: そのシーンの階層の柱を、今の 1 本へ打つ。シーンが登録に無ければ偽
---@param act table
---@param global string グローバルの登録名
---@param local_key string|nil ローカルの登録名（nil は "__start__"）
---@return boolean
function PILLAR.apply(act, global, local_key) end

--- シーンの階層の柱の並び（登録に無ければ nil）
---@param global string
---@param local_key string|nil
---@return PillarItem[]|nil
function PILLAR.collect(global, local_key) end
```

- **arrive**: 前提 `scene.__global_name__` が文字列。NOTIFY の act（`act.req.method` が notify）・グローバルの登録名が無い act では何もしない（2.5）。柱が 0 個で知らせの受け手も 0 なら控えない（今の辞書の熱い道を軽く保つ。11.1）。控えたら知らせ「仮」を出す（9.4）。後条件: 着地が `act._pillar` の末尾に在る。
- **settle**: 着地の列が空ならすぐ戻る。`act.token` の最後のアクション行の位置を `L` とする。`buf ~= act.token`（前の 1 本から持ち越した）か `at <= L` の着地を差し込む。残りは持ち越す（2.2）。アクション行が無ければ何もしない（2.1・2.6）。差し込みの手順:
  1. 差し込む着地を、間にアクション行を挟まない続きごとに組にする（持ち越した着地は位置 1 で、同じ組の頭）。
  2. 組の中で、同じ名前の柱は、最後に着いた着地の物だけを残す（3.5）。
  3. 着いた順・柱の並びの順に、一時の表へトークンを作る（`CUE.push` と登録の受け手。8.3）。
  4. 位置の大きい方から `act.token` へ差し込む（位置がずれないように）。
  5. 済んだ着地を `act._pillar` から外し（3.3）、`settled` の末尾へ移す。
  - 階層に無い名前には触らない（止めない。7.1・10.4）。戻す仕組みも持たない（7.3）。
- **アクション行**: 生成コードがアクション行（と継続行）の頭に必ず出す `act:line()` が控えた位置（`act._line_buf`・`act._line_at`・`act._line_heads`）を正とし、Lua から直に積んだ物のために、トークンの種類（`talk`・`sakura_script`・`choice`、アクター付きの `raw_script`）も併せて見る（`is_action_line`）。`L` は、`act._line_buf == act.token` の時の `act._line_at` と、種類で見た最後の位置の大きい方。続きの着地の組の切れ目は、着いた位置の間に `act._line_heads` の頭か数えるトークンが在るかで見る（途中の表情だけのアクター行も切れ目になる。3.5）。テストと組み立ての補助に `PILLAR.is_action_line(token)`・`PILLAR.last_action_at(act)`・`PILLAR._is_open(act)` を公開する。字の有無を見ない（`さくら：＠表情（）` のように台詞のトークンを積まない行も数える。2.4）。`cue` のトークン・アクター無しの `raw_script`（失敗の表記・`get_property` のタグ）・`surface`・`wait` などは数えない（2.3）。
- **stage**: `mark` より後の `settled` を取り出す。`act._interrupted`（割り込みが中断のトークン列に差し替えた）なら、その中の `act` 自身の着地は文字列に結ばない（応答に出ないので、出口で取り消す）。残りに `script` を結んで `staged` へ移す。
- **commit_returned**: `staged` の着地は、`CUE_STATE.returned(req, response, script)` が真なら確定、偽なら取り消し。`settled` に残った着地（文字列に結ばれなかった物＝メニュー・素の組み立てだけの流れ）は取り消し。`act._pillar` に残った着地は、流れが残っていれば持ち越し、残っていなければ取り消す（2.1）。知らせは着いた順（`id` の順）に出す。最後に `settled`・`staged` を空にする。
- **register**（8.1・8.4・8.5）: 名前が `＄` で始まる・選び方の予約の 6 つ（`PILLAR.SELECT_KEYS`）・`CUE.KNOWN` の名前・別名表の名前なら、`@pasta_log` に誤りを出して偽を返す。同じ名前の 2 度目は置き換え、警告を出して真を返す。
- **apply**（10.1〜10.8）: `SCENE.get(global, local_key)` が関数でなければ何も打たずに偽（10.7）。`collect` の柱のうち、ト書きの名前は `CUE.def(名前).remain` が真の物だけ（10.8）、登録された柱は全部を、`ctx.load = true` で今の 1 本の末尾へ打つ（待たない・知らせない。9.5）。続けて、意味を知る名前と別名表の名前のうち、`remain` が真・対象の無い物（`target_rule ~= "actor"`）・`音量` でない物で、階層に無く、`CUE_STATE.get(CUE_STATE.key_of(def, nil))` の `args` が空でない物を、引数なしで打つ（止める。10.2）。止める物は `CUE.names()` の順（並べ替え済み）。登録された柱で階層に無い物は、受け手へ `args = nil` で知らせる（10.3）。柱で決まる状況は保存せず、毎回階層を引き直す（10.5）。ロードの前の値へ戻す働きは持たない（10.6）。

##### Event Contract（着いた時の知らせ）

```lua
---@class ArrivalNotice
---@field phase "仮"|"確定"|"取り消し"
---@field id integer                  着地ごとの通し番号（確定・取り消しは仮と同じ id）
---@field global string               グローバルの登録名
---@field local_key string            ローカルの登録名（グローバル自身は "__start__"）
---@field scene_name string|nil       書いたグローバル名
---@field local_scene_name string|nil 書いたローカル名
---@field args table                  シーンの引数（生成コードの args）
---@field act table                   着いた act
```

- 仮: `init_scene` の中、シーンの最初の行より前に出す（その時の `act.var`・`save` が着いた時の状態）。
- 確定・取り消し: 要求の出口（`SHIORI.request` の終わり）で、着いた順に出す。受け手の誤りは `pcall` で受けてログに出し、応答を変えない（応答は決まった後なので）。
- 出さない所: 途中の行の `＞` の先・再開・ロードの口（9.5）。NOTIFY（着いたと数えないことが着いた時に決まるため、仮も出さない）。
- 受け手が 0 なら何もしない。柱と出力は受け手の有無に依らない（9.6）。
- 受け手は複数の流れの知らせを混ぜて受ける（メニューのシーンの仮と取り消しが、続きの流れの間に来ることがある）。`id` で対にする。

##### State Management

- `act._call_depth: integer|nil` — `restore_scene` の入れ子の数。nil と 0 は同じ。エラーで抜けた時は戻さない（その act とコルーチンは捨てられる。今の `restore_scene` が場所の欄を戻さないのと同じ）。
- `act._pillar: Arrival[]|nil` — その act の未確定の着地（着いた順）。
- モジュールの `settled`・`staged`（要求の中だけ）、`open`（未確定の着地を持つ act の集まり。出口で見回る）。
- 並行: 1 つの Lua の中で 1 要求ずつ動くので、鍵は要らない。

**Implementation Notes**

- Integration: `act.token` の差し替えは `CUE.push`・受け手の呼び出しの間だけ。戻すのは `pcall` で包まず、誤りはそのまま上へ（ト書きの誤りと同じ道）。
- Validation: 値は倉の項目から読む（`STORE.scene_attrs[global][key]` の `key`・`op`・`value`・`quoted`）。`SCENE.attrs` は `quoted` を写さないので使わない。
- Risks: 柱の値の読み方を Lua（ランタイム）と Rust（`pasta_check`）の 2 か所に書く。同じ例の表で両方をテストする。生成コードのキャッシュは版で消えるので、同じ版のまま開発すると古い生成コード（行の対応が 4 つ目）が残り得る。実装とテストの前にキャッシュを消す。

#### ActEntry（`crates/pasta_lua/pasta_scripts/pasta/act.lua`）

| Field | Detail |
|-------|--------|
| Intent | 着いた時の判定の材料（深さ）と、柱の入口 2 つ |
| Requirements | 1.1〜1.8 |

- `ACT_IMPL.init_scene(self, scene, scene_name, local_scene_name, local_key, args, line_map)`: 今の働き（`STORE.last_global_scene`・場所の欄・`FAILURE.bind`）の後に、`local_key ~= nil` かつ `(self._call_depth or 0) == 0` なら `PILLAR.arrive(self, scene, scene_name, local_scene_name, local_key, args)`。
- `ACT_IMPL.restore_scene`: `fn` を呼ぶ前に `_call_depth` を 1 増やし、戻った時（場所の欄を戻す所）に 1 減らす。途中の行の `＞`・`＠単語`・`＠関数`・`＠＊関数` は、どれもここを通るので着かない（1.3）。その先の最後の行の `＞` も深さが残るので着かない（1.4）。戻っても `init_scene` を呼ばないので打ち直さない（1.5）。
- `ACT_IMPL.build`: 頭で `PILLAR.settle(self)`。素の組み立てを使う中断のシーン・メニューも、ここを通る。
- 何もしない所: 再開（`init_scene` を呼ばない。1.6）、`＞` の先が関数（`init_scene` を持たないか、マニュアルの定型どおり手書きの `act:init_scene(SCENE)` を呼んでも `local_key` が無いので着かない。1.7）、Lua の `act:call`（深さを変えない＝最後の行の `＞` と同じ）と `act:call_restore`（深さを増やす＝途中の行の `＞` と同じ。1.8）。

#### ShioriActEntry（`crates/pasta_lua/pasta_scripts/pasta/shiori/act.lua`）

| Field | Detail |
|-------|--------|
| Intent | 差し込んだ柱を、組み立てた 1 本の文字列に結ぶ |
| Requirements | 2.1, 2.7, 3.6 |

- `SHIORI_ACT_IMPL.build`: 頭で `local mark = PILLAR.mark()`。`ACT.IMPL.build(self)` の後で `cue_marks` を読む（柱の `＆時間で次へ` は settle の中で印を立てるため）。`script` が決まった後（`CUE.finish_built` の後）に `PILLAR.stage(self, script, mark)`。
- 割り込みの差し替え（`_on_speech`）は今のまま。中断のシーンの着地は、その組み立ての中（`mark` より後）で差し込まれるので、外の文字列に結ばれる。

#### EntryHook（`crates/pasta_lua/pasta_scripts/pasta/shiori/entry.lua`）と `CUE_STATE.returned`

| Field | Detail |
|-------|--------|
| Intent | 要求の出口で、柱の着地をト書きの値と同じ判定で確定する |
| Requirements | 2.1, 2.5, 2.7, 9.4 |

```lua
--- NOTIFY でない 200 の応答に、組み立てた文字列が入ったか（CR・LF は空白として比べる）
---@param req table
---@param response string|nil
---@param script string
---@return boolean
function CUE_STATE.returned(req, response, script) end
```

- `SHIORI.request` の終わりで `CUE_STATE.commit_returned(req, response)` の後に `PILLAR.commit_returned(req, response)`。
- `CUE_STATE.commit_returned` は、空でない文字列の判定に `CUE_STATE.returned` を使うよう書き換える（空の文字列の扱いは今のまま）。

### 生成

#### Generator（`crates/pasta_lua/src/code_gen/scope_gen.rs`）

| Field | Detail |
|-------|--------|
| Intent | ローカルの登録名・引数・「」の印を、実行時に届ける |
| Requirements | 4.4, 4.5, 4.8, 6.3, 6.6, 9.2 |

- `init_scene` の行: `local save, var = act:init_scene(SCENE, "書いたグローバル名", "書いたローカル名"|nil, "登録名", args)`。登録名は `function SCENE.<登録名>` と同じ文字列（`__start__` を含む）。行の対応は、今のとおり整形の後に `fill_line_maps` が最後の `)` の前へ足すので、引数の最後になる（`fill_line_maps` は変えない）。
- `act.lua` の `init_scene` の引数の並びと、生成の形は同じタスクで変える（古い生成コードは行の対応を 4 つ目に渡すので、片方だけでは登録名と取り違える）。
- 属性の項目: 宣言（`AttrBody::Decl`）の値が `AttrValue::String`（「」で囲んだ文字列）なら `{ key = …, value = …, quoted = true }`。ほかは今のまま。条件・フラグには足さない。`SCENE.attrs` は 3 欄だけ写すので、返す形と値は変わらない（4.8・6.6）。
- 例:

```lua
function SCENE.夕方_1(act, ...)
    local args = { ... }
    local save, var = act:init_scene(SCENE, "教室", "夕方", "夕方_1", args, "dic/a.pasta|12:4,13:5")
```

```lua
local SCENE = PASTA.create_scene("教室"); PASTA.set_scene_attrs(SCENE, "__start__", { { key = "曲", value = "なし", quoted = true } })
```

### 検査

#### PillarCheck（`crates/pasta_check/src/validate/cues.rs`）

| Field | Detail |
|-------|--------|
| Intent | 柱の値を、ト書きの字面の引数と同じ検査で確かめる |
| Requirements | 13.1, 13.2, 13.3, 13.4 |

```rust
/// 柱として打つ名前（意味を知る 12 個）の属性の値を、同じ名前のト書きの字面の引数と同じ検査で照らす。
pub(crate) fn check_pillars(parsed: &[(String, PastaFile)], texts: &[(String, FileText)]) -> Vec<Finding>;

/// 柱の値を引数の並びにする（ランタイムの読み方と同じ）。
fn pillar_args(value: &AttrValue) -> Vec<LiteralArg>;
```

- 見る属性: `FileItem::FileAttr`、`GlobalSceneScope::attrs`、各 `LocalSceneScope::attrs` の宣言のうち、名前が `KNOWN_CUES` に在る物。書いた位置ごとに 1 回（受け継ぎ後の並びは使わない。ファイル属性を重ねて報告しない）。
- 照らし方: `check_literal(known, false, &pillar_args(value))`。対象は書けないので `has_target = false`（位置・重ね順・大きさ・透明度は `TargetRequired` になる）。
- 報告: `FindingKind::CueBadArgs`（ト書きと同じ重さと種類）、文言は柱向けの `msg::pillar_bad_args(name, &e)`（「柱「＆位置」の値が…」）、行は属性の `span.start_line`、列はト書きと同じ `col_after_indent`。
- 見ない物: 別名表の名前（決まりが無い。ト書きでも引数を検査しない）・登録された柱（実行時に決まる）・ほかの名前の属性（13.3）。柱の名前を書いていない辞書の結果は変わらない（13.4）。
- `mod.rs` の `cues::check` の隣で `findings.extend(cues::check_pillars(&parsed, &texts))`。

### 文書

#### Manual

- `book/src/grammar/block-structure.md` の「属性」に小節「柱」を足す: 柱として打たれる名前（意味を知るト書き・別名表・登録された柱）、着く時と着かない時、台詞を出さなかったイベント、階層の重ね、「なし」・値の並び・「」で囲む時（例付き）、上書きで戻さないこと、ロードと巻き戻しで打ち直されること、柱として打つ名前を属性に書いた辞書は出力が変わること（12.1・12.4）。545 行の「そのほかの属性は、今のところシーンの選択・出力を変えない。」を改める。624 行の値の型の表は「倉の値は 1 つ。柱として打つ時は並びとして読む」に改める（12.2）。
- `book/src/internals/talk-output.md` の「ト書きの出力」の後に「柱」の節: 着いた時の判定（深さ）、最初の 1 本まで待つこと、確定と取り消し、3 つの口（12.3）。
- `book/src/internals/transpiler.md`・`internal-modules.md`・`loader.md` の `init_scene` の引数の記述と生成例を、新しい形（登録名・`args`・行の対応が最後）に直し、属性の項目の `quoted` の欄を `internal-modules.md` に書く（12.3）。
- 同じ変更で `node book/tools/gen-skill-refs.mjs` を実行してスキル references を再生成する（12.5）。

## Data Models

### Domain Model

- **Arrival**（着地）: 1 回の「着いた」。act ごとに着いた順の列で持ち、状態は Pending → Settled → Staged → Confirmed、またはどこからでも Cancelled（「1 つの着地の状態」の図）。
- **PillarItem**（柱）: 名前と読んだ引数。着いた時点で `collect` が決める。
- **不変条件**: 1 つの着地の柱は、1 回だけ差し込む。差し込む 1 本には、着いた位置より後にアクション行が在る。確定と取り消しは、1 つの着地につきどちらか 1 回で、仮と同じ `id` で出す。

```lua
---@class Arrival
---@field id integer
---@field act table
---@field co thread|nil           着いた時に動いていたコルーチン（流れが残るかを見る）
---@field global string
---@field local_key string
---@field scene_name string|nil
---@field local_scene_name string|nil
---@field args table
---@field buf table               着いた時の act.token（表そのもの）
---@field at integer              着いた時の #buf + 1
---@field pillars PillarItem[]
---@field script string|nil       stage で結んだ文字列
```

### 柱の並びの引き方（`collect`）

1. `items_g = STORE.scene_attrs[global]["__start__"]`（ファイル属性を含む）。`local_key` が `__start__` でなければ `items_l = STORE.scene_attrs[global][local_key]`。
2. 宣言だけ（`op` が無く、名前が `＄` で始まらない）を、`items_g` → `items_l` の順に読む。同じ名前は、位置を最初の物に置き、値を後の物で上書きする（4.3）。
3. 打つ名前だけを残す（5.1〜5.3）。
4. 値を読む（下の表）。

### 値の読み方（`parse_value`。Lua と Rust で同じ）

| 倉の値 | 例 | 引数 |
|--------|----|------|
| 数 | `＆待つ：500` | `{ 500 }`（6.4） |
| 「」で囲んだ文字列（`quoted`） | `＆曲：「なし」` | `{ "なし" }`（6.3） |
| 「」で囲んだ空 | `＆曲：「」` | `{}`（6.5） |
| 囲まない「なし」 | `＆曲：なし` | `{}`（6.1） |
| 囲まない文字列 | `＆環境音：空調、遠い街` | `{ "空調", "遠い街" }`（6.2。区切りは `、`・`，`・`,`。空の要素は捨てる） |
| 囲まない文字列（区切りあり・数の字を含む） | `＆音量：曲、50` | `{ "曲", "50" }`（数の字は文字列のまま。決まりの検査は `tonumber` で読む） |
| 数字で始まる囲まない文字列 | `＆環境音：1、2`・`＆転換：500、待つ` | `{ "1", "2" }`・`{ "500", "待つ" }`（要件 14 の文法の直しで読める） |

- 数で始まる並び（`＆環境音：1、2`・`＆転換：500、待つ`）は、今の文法では構文の誤りになる（確かめ済み）。`attr_value` の 1 か所を直して読めるようにする（要件 14）。
- 囲まない並びの中の「」（`＆環境音：空調、「遠い、街」`）は字のまま扱う（並びを分ける時に特別扱いしない）。区切りの字を含む値は、値全体を「」で囲んで 1 つの引数にする。

## Error Handling

### Error Strategy

- 柱の値の誤り（対象の要る名前・数でない値・数の過不足・音量の区分）: `CUE.push` が今のト書きと同じ失敗の表記を、柱の位置（差し込む 1 本）へ積み、柱は積まない（5.4・5.5）。台詞を出さなかった流れでは差し込まないので、表記も出ない。
- 登録の口の誤り: 予約の名前は `@pasta_log` に誤りを出して偽、同じ名前の 2 度目は警告して置き換える（8.4・8.5）。
- ロードの口に登録の無いシーン: 偽を返し、何も打たない（10.7）。
- 知らせの受け手の誤り: 仮と登録された柱の受け手はシーンの中で呼ぶので、誤りはシーンの誤りとして上へ（止まる表記）。確定・取り消しは応答が決まった後なので、`pcall` で受けて `@pasta_log` に誤りを出す。
- 静的な検査: `pasta_check validate` が `CueBadArgs` を、ト書きと同じ重さで報告する（13.2）。

### Monitoring

- 新しい記録は足さない。誤りと警告は `@pasta_log` の今の道に出す。

## Testing Strategy

新しいテストは `crates/pasta_lua/tests/lua_specs/pillar_test.lua`（`init.lua` に 1 行）・`crates/pasta_lua/tests/scene_pillar_e2e_test.rs`（DSL を生成コードに変えて通す結合テスト。Lua のテストの中では DSL を変換できないため）と、`pasta_check` の `validate_cues_test.rs` に置く。`sakura_builder_test.lua` には足さない。知らせの確定と取り消しは要求の出口で出るので、`SHIORI.request`（`shiori.entry`）を通すか、`PILLAR.commit_returned` を直に呼んで確かめる。

### Unit Tests（`pillar_test.lua`）

1. `collect`: ファイル属性・グローバル・ローカルの重ね（同じ名前は値がローカル・位置が先）、同名ローカル 2 つでは走った方の属性、名前なしの `＊` は前の属性を受け継がない（4.1〜4.6）。
2. 値の読み方: 表の各行（「なし」・「」・空・並び・数・空の要素）と、`SCENE.attrs` が `quoted` を返さず値が 1 つの文字列のままであること（6.1〜6.6・4.8）。
3. 名前の絞り込み: 12 個・別名表・登録された柱だけ。`＆見出し`・`＆優先`・条件・フラグは打たない（5.1〜5.3）。
4. `register`: 予約の名前（`＄`・6 つ・12 個・別名）を拒んで誤り、同じ名前の 2 度目は警告して置き換え（8.4・8.5）。
5. `apply`: 階層の残る命令と登録された柱だけを打ち、瞬間の命令を打たない。階層に無い曲・環境音・舞台・別名表の残る命令は、覚えた値が在る時だけ止める。登録された柱で無い物は `nil` で知らせる。登録の無いシーンは偽（10.1〜10.8）。

### Integration Tests（`scene_pillar_e2e_test.rs` と `pillar_test.lua`。生成したシーンと組み立てを通す）

1. 着く・着かない: イベント・最後の行の `＞`（深さ 0）は柱が出る。途中の行の `＞`・`＠関数` の先と、その先の最後の行の `＞` では出ない。戻っても打ち直さない。Lua の `act:call`／`act:call_restore` が DSL の 2 つと同じ（1.1〜1.8）。
2. 最初のアクション行まで待つ: ト書きだけの 1 本では出ず、次のアクション行の 1 本の頭に入る。表情だけのアクター行・選択肢の行でも出る。台詞なしで終わる流れでは出ず、204 のまま（2.1〜2.4・2.6）。
3. 位置と重ね: 着いた位置（前のシーンの台詞の後・そのシーンのト書きの前）に入る。台詞の無い中継のシーンを通った時、同じ名前は後のシーンの値だけ・違う名前はそれぞれの位置（3.1〜3.5）。チェイントークの 2 本目には出ない（3.3）。
4. ト書きと同じ規則: 同じ値なら何も出さない、上書きで書いていない物に触らない、ト書きで後から変えられる、柱のトークンが行末・改行・外見の記録を変えない（3.6・3.7・7.1〜7.4）。
5. 知らせ: 仮は最初の行より前の状態で来る。返した応答で確定、台詞なしの流れ・NOTIFY・メニューのシーン・差し替えた割り込みは取り消し（NOTIFY は仮も無い）。チェイントークの続きをまたいで次の要求で確定。受け手の順は登録した順。途中の行の `＞` の先・再開・ロードでは出ない（9.1〜9.6・2.5・2.7）。
6. 中断のシーン（チェイントーク中断）の柱が外の 1 本に入り、確定すること（2.7）。

### 互換（11.1〜11.3）

1. 今の Rust と Lua のテスト一式、見本の期待値ファイル（`init_scene` の行だけが変わる）、見本ゴーストの出力が通ること。
2. 柱の名前を書いていない属性（`＆天気：晴れ`）だけのシーンで、組み立てた文字列が変更の前と同じであること（受け手の有無の両方。9.6・11.1）。
3. シーンを選ぶ属性（条件・優先・重み・順番）の今のテストが変わらず通ること（11.2）。

### 静的な検査（`validate_cues_test.rs`）

1. `＆位置：右`（対象が要る）・`＆音量：曲、大`（数でない）・`＆曲：甲、乙`（数の過不足）を、ト書きと同じ種類と行で報告する（13.1・13.2）。
2. `＆曲：なし`・`＆曲：「なし」`・`＆環境音：空調、遠い街`・`＆待つ：500` は報告しない。別名表の名前・`＆見出し` は検査しない（13.3）。
3. 柱の名前の無い辞書の検査結果が変わらない（13.4）。ランタイムと同じ値の例の表を使う。

## 決まったこと（2026-12-06 の設計ディスカッション。全議題を推奨案で確定）

1. **アクション行の見分け方**: `act:line()` が控えた位置を正とし、トークンの種類と併せて見る（「Pillar」の settle）。
2. **確定の入口**: 要求の出口（`shiori/entry.lua`）に `PILLAR.commit_returned` の 1 行を足す。確定は `CUE_STATE` と同じ「返した応答に入った時」。
3. **割り込み**: 実際に返った方（`チェイントーク中断` のシーン）を着いたと数え、出力を差し替えられた割り込みのシーンは取り消す（要件 2.7 の文言も直した）。
4. **数字で始まる値**: 文法の `attr_value` を 1 か所直して読めるようにする（要件 14 を足した）。マニュアルに回避の書き方は載せない。
5. **囲まない並びの中の「」**: 字のまま扱う。区切りの字を含む値は、値全体を「」で囲む。
6. **登録された柱の受け手を呼ぶ時**: 差し込みの時に呼ぶ。受け手は渡された値を「この 1 本の仮の値」として扱い、残す状態は「確定」の知らせで改める。
7. **`pasta_check` の文言**: 重さと種類はト書きと同じ（`CueBadArgs`）、文言は柱向け（`msg::pillar_bad_args`）（要件 13.2 の文言も直した）。
8. **細かい仮定**: すべて設計のまま採る。
   - 並びの空の要素は捨てる。
   - `init_scene` は登録名と `args` を行の対応の前に足す（`fill_line_maps` は変えない）。
   - メニューと捨てた act の「仮」は出してから取り消し、受け手は `id` で対にする。
   - ロードの口は確定した値だけを見る。
   - 変更点は属性の節の 1 文とリリースの見どころに書く。
   - 「確定」「取り消し」の受け手の誤りは `pcall` で受けてログに出す。

## Performance & Scalability

- `init_scene` は深さ 0 のときだけ `arrive` へ進む（単語の展開は `restore_scene` を通るので深さ 1 以上で、何もしない）。柱が 0 個で知らせの受け手も 0 なら控えない。
- `settle` は着地が無ければすぐ戻る。在る時だけ、その 1 本のトークンを 1 回なめる。
- 要求の出口の見回りは、未確定の着地を持つ act だけを見る。
