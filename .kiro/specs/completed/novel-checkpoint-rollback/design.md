# 設計: novel-checkpoint-rollback

## Overview

**Purpose**: 演劇の 1 本ごとに「その 1 本の始まりの状態の写し（控え）」を持ち、スロットへの保存と、スロットからの読込（頭出し → 控えを置く → 2 本返す）を、場面から呼ぶ組み込みの関数で書けるようにする。あわせて、関数が返した表の欄を DSL から読む「表の記法」（`＾`）を足す。

**Users**: pasta でノベルゲームを書くゴースト作者が、セーブ画面・章の頭の自動保存・「つづきから」を、Lua を書かずに DSL だけで作る。読み手は、保存した行から同じ状態で読み直す。

**Impact**: 今の pasta は、グローバル変数の表（`pasta.save`）を終了時に `save.toml` へ書くだけで、過去の時点へ戻る仕組みが無い。この spec は、新しい Lua のモジュール 3 つ（`pasta/slot_vars.lua`・`pasta/checkpoint.lua`・`pasta/shiori/event/slot.lua`）を足し、`novel-talk-flow` が置いたファイルに小さな口を足し、パーサー・変換器・条件の評価に表の記法を足す。演劇を使わないゴーストでは、新しい物はどれも走らない。

### Goals

- 演劇の 1 本ごとの控え（再生位置・スロット変数・ローカル変数・アクター状態）を取り、確定を `novel-talk-flow` の出口の確定にそろえる。
- 戻り方を 1 つにする（読込も、後に入る巻き戻しも `CHECKPOINT.restore` を通る）。読込の失敗は、状態を元へ戻してから知らせる。
- `スロット保存`・`スロット読込`・`スロット消去`・`スロット情報` を、今の保存の仕組み（`pasta.save` と `@pasta_persistence.save`）の上に作る。Rust の保存の口（`load`・`save`）と保存ファイルの形は変えない（空の表の印を引き継ぐ `empty_like` だけを足す）。
- 表の記法 `＄変数＾キー`・`＠関数（…）＾キー` を、パーサー・変換器・条件・検査・LSP・色付けで同じ形として扱う。
- 「出口の確定まで仮に持つ」意味の「控える」を「仮置き」に言い換える。

### Non-Goals

- 目印・控えの列と数・巻き戻しのイベント（`novel-backlog-rollback`）。
- areka だけへ出す形と、舞台を閉じた時の記録の扱い（`novel-areka-output`）。
- 乱数と候補の並べ替えの位置を戻すこと。保存したスロットを消す口。スロットの中の変数を 1 つ読む関数。全部のスロットを返す一覧の関数。
- 表への代入・表を作る書き方・繰り返し。キーに「」の文字列と式を書くこと。
- 自動保存・クイック保存の専用の仕組み。スロットごとの別ファイル。スロットの形の版の印。

## Boundary Commitments

### This Spec Owns

- 控えの形（`Checkpoint`）と、取る時機・捨てる時機・「いちばん新しい控え」の決め方（`pasta/checkpoint.lua`）。
- 戻り方（頭出し・控えを置く・1 本目の画面・続きの置き換え）と、頭出しの間かどうかの答え。
- スロット変数の決まり（名前の頭）と、写す口・戻す口・TOML に書ける写しの物差し（`pasta/slot_vars.lua`）。
- 予約の表 `pasta_slots` の形と、4 つの組み込みの関数（`pasta/shiori/event/slot.lua`）。属性 `＆表題`／`title` の読み方。
- 表の記法の文法・AST・変換結果・実行時の欄の読み方（`PASTA.field`）・条件の中の道筋の読み方。
- アクター 1 人の表情と着せ替えを全部書くタグ列（`APPEARANCE.write_all`）。
- 失敗の札 `SLOT`（「スロットを使えない」）。
- この spec が `novel-talk-flow` のファイルへ足す口（下の「足す口」）の形。

### Out of Boundary

- 1 本の枠・ID の系列・待っている 1 本・演劇中断と演劇再開の走り・出し直しの形（`novel-talk-flow`。この spec は口を足し、登録して読むだけ）。
- 柱の集め方・ロードの口の中身（`PILLAR.apply`。`scene-stage-attributes`）。残る命令の値の持ち方と形（`cue-command-runtime`。この spec は `cue.lua` の `CUE.push_actor_state` に省ける第 3 引数と、`cue_render.lua` の字を出さないトークン `quiet` を足す。どちらも省けば今のまま）。
- `lifecycle.rs`・保存ファイルの形・難読化・終了時の保存。`persistence.rs` は `@pasta_persistence.empty_like` を足すだけで、`load`・`save` は変えない。
- `pasta_sample_ghost`・リリースの席（`release.yml`・`release.ps1`・`.claude/skills/release/`）。
- セーブ画面の見た目（見本は `hello-novel-sample`）。

### Allowed Dependencies

- `pasta.store`・`pasta.save`・`@pasta_persistence`（`save` だけ）・`@pasta_log`。
- `pasta.play`（`on_seek`・`mode_for_restore`・`flush`・`drive`・この spec が足す `on_line_start`）・`pasta.play_frame`（`return_script`）。
- `pasta.pillar`（`on_arrive`・`apply`）・`pasta.cue`（`snapshot_actor`・`restore_actor`・`push_actor_state`）・`pasta.shiori.appearance`・`pasta.scene`（`get`・`co_exec_registered`）・`pasta.shiori.clock`（`date`）・`pasta.failure`。
- `pasta.shiori.act`（頭出しの act を作る）・`pasta.shiori.event.callback`（`discard_staged`・`pending`）・`pasta.choice_timeout`（`take`）。`checkpoint` は、この 3 つを関数の中で引く（`pillar.lua`・`play_frame.lua` と同じ流儀で、読み込みの輪を作らない）。
- 向き: `store` → `save`・`slot_vars` → `cue`・`appearance`・`pillar`・`play`・`play_frame` → `checkpoint` → `shiori/event/slot`。`shiori/event/play.lua`（演劇再開）は、関数の中で `pasta.checkpoint` を引く。`shiori/act.lua` は `checkpoint` を読み込まない（act の欄 `_play_seek` を見るだけ）。
- この spec は `novel-backlog-rollback` の関数を呼ばない。後の spec は `FRAME.on_head`（枠の `checkpoint` を読む）・`CHECKPOINT.restore`・`CHECKPOINT.on_discard`・`PLAY.on_stage_start` に登録する。

### Revalidation Triggers

- `Checkpoint` の欄・`pasta_slots` の形が変わる（`novel-backlog-rollback`・`hello-novel-sample` が読む）。
- `CHECKPOINT.restore`・`latest`・`on_discard`、`PLAY.on_line_start`、枠の `checkpoint` の欄、`STORE.play.checkpoint` の形か呼ぶ時が変わる。
- 頭出しの印（`act._play_seek`）の意味か、組み立てが頭出しの間に何もしない決まりが変わる。
- 表の記法の文法（`＾` の後に読む物）・`PASTA.field` の引き方・条件のキーの文字列の形が変わる。
- この spec は `novel-talk-flow` の Revalidation Triggers（`STORE.play` の欄・口の呼ぶ時）に当たる変更を入れる。`novel-talk-flow` の Lua のテストと e2e を全部通すことを、実装の関門にする。
- この spec は `cue-command-runtime` の持ち物（`cue.lua`・`shiori/cue_render.lua`）に、今の呼び方を変えない足し算（`CUE.push_actor_state` の第 3 引数 `spots`・トークンの `quiet`）を入れる。`CUE.push_actor_state` の引数かトークンの欄が変わったら、戻る時の画面を確かめ直す。

## Architecture

### Existing Architecture Analysis

- シーン 1 つは Lua の関数 1 つで、走りかけはコルーチンである。コルーチンは Lua の `coroutine.create` で作り、`EVENT.drive` が Lua の `coroutine.resume` で再開する。シーンの呼び出しの鎖（`SCENE.wrap` → シーン関数 → `ACT_IMPL.line` → `PLAY.line` → 受け手）に Rust の関数の枠は無い。
- `PLAY.line` は行の頭で前の 1 本を組み（`build_front`）、`on_seek` の受け手へ頭出しかを聞き、違えば `coroutine.yield` で止まる。再開の後で新しい 1 本の持ち物（`_play_pending`）を作る。この時点で、外見の記録（`STORE.appearance`）と残る命令の値（`STORE.cue_state`）は、前の 1 本まで進んでいる。
- 出口（`shiori/entry.lua`）は、返した応答に入った 1 本だけを確定する（`PLAY.commit_returned` → `confirm`）。
- 外見の記録と割り当て（`STORE.actor_spots`）は、`BUILDER.build` の中でその場で書き換わる。残る命令の値・着いた時の知らせ・選択肢の時間切れは、組み立てで仮置きし、出口で確定する。
- `pasta.save` は `@pasta_persistence.load()` の表そのもので、終了時に Rust が書く。Lua から呼べる口は `load` と `save(data)` だけ。書けない値は、そのキーだけ外して警告する。表は「文字列のキーだけ」か「1 から穴の無い配列」のどちらかで、混ぜた表は丸ごと書けない。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph NewModules
        SlotEvent[slot functions]
        Checkpoint[checkpoint]
        SlotVars[slot vars]
    end
    subgraph TalkFlow
        Play[play]
        Frame[play frame]
        StageResume[stage resume]
        ShioriAct[shiori act build]
    end
    subgraph Existing
        Pillar[pillar]
        Cue[cue]
        Appearance[appearance]
        Save[save and persistence]
        Scene[scene]
    end
    SlotEvent --> Checkpoint
    SlotEvent --> SlotVars
    SlotEvent --> Save
    Checkpoint --> SlotVars
    Checkpoint --> Play
    Checkpoint --> Frame
    Checkpoint --> Pillar
    Checkpoint --> Cue
    Checkpoint --> Appearance
    Checkpoint --> Scene
    StageResume --> Checkpoint
    Play --> ShioriAct
```

**Architecture Integration**:

- 選んだ形: ギャップ分析の案 C（新しいモジュール＋今のファイルへ小さな口）。案 B（登録だけ）では、控えを 1 本に結んで出口の確定まで運べない。
- 持ち分: 控えと戻り方は `checkpoint.lua`、変数の写しは `slot_vars.lua`、作者が書く関数は `shiori/event/slot.lua`。`novel-talk-flow` のファイルには、時機を知らせる口と、欄を 1 つ運ぶ行だけを足す。
- 守る形: 出口の確定（返した応答に入った物だけ）・登録して知らせを受ける形・失敗の報告の出口（`FAILURE.report`）・組み込みの関数を `GLOBAL` に日本語と英字で置く形。
- 新しい部品の理由: `slot_vars` は、控えとスロットの両方が同じ写しの物差しを使うため。`checkpoint` は、後の spec が列を足す置き場所を `novel-talk-flow` のファイルにしないため。
- 並べて作れる境目: 表の記法（パーサー・変換器・`PASTA.field`・条件）は、控えとスロットのコードと同じファイルに触れない。`スロット情報` の値を読む所でだけつながる。要件（2026-12-09 の決定）がこの spec に入れると決めた物なので、分けずに、タスクの上で並べて作る。
- steering: 保存の書式は TOML（`toml-serialization`）。新しいクレートも npm も足さない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| DSL | pest の文法（`grammar.pest`） | 表の記法の規則 `fields` | 新しい依存なし |
| 変換器 | `pasta_lua` の `code_gen` | 欄を読む式を `PASTA.field(…)` に出す | 表の記法を使わない辞書の出力は変わらない |
| 実行時 | LuaJIT 2.1（mlua 0.12.2・`luajit52`） | 控え・戻り方・スロット | `pcall` の中の `yield` を使う（下の B-2 で確かめた） |
| 保存 | `@pasta_persistence.save`（TOML） | `スロット保存` の書き出し | `save` は変えない。空の表の印を引き継ぐ `empty_like` を足す |
| 条件 | `search/scene_cond.rs`・`pasta_core::registry` | 条件のキーの道筋を辿る | `SceneAttr` は変えない。キーを割る `split_cond_key` は `pasta_core` に置く |

## File Structure Plan

### Directory Structure

```
crates/pasta_lua/pasta_scripts/pasta/
├── slot_vars.lua              # 新: スロット変数の見分け・写す口・戻す口・TOML に書ける写し
├── checkpoint.lua             # 新: 控え・いちばん新しい控え・戻り方（頭出し）・戻る時の画面
└── shiori/event/slot.lua      # 新: スロット保存・読込・消去・情報（GLOBAL の 8 つの名前）と pasta_slots
crates/pasta_lua/tests/
├── lua_specs/slot_vars_test.lua       # 新
├── lua_specs/checkpoint_test.lua      # 新
├── lua_specs/slot_event_test.lua      # 新
├── lua_specs/table_field_test.lua     # 新: PASTA.field と台詞の表の表記
└── novel_checkpoint_e2e_test.rs       # 新: .pasta から SHIORI の応答まで（保存 → 読込 → 2 本）
```

### Modified Files

Lua（`crates/pasta_lua/pasta_scripts/pasta/`）:

- `play.lua` — `PLAY.on_line_start`（1 本の持ち物を作った直後の受け手）を足す。`unit_of` が `checkpoint` を写し、`confirm` が演劇の 1 本の `checkpoint` を `STORE.play.checkpoint` に置く。形 `return` の 1 本は既読にしない。
- `play_frame.lua` — `FRAME.open` が unit の `checkpoint` を枠へ写す。`FRAME.return_script` が 5 つ目の引数（省ける `checkpoint`）を unit に置く。
- `shiori/act.lua` — 頭出しの印の付いた act の `build` は、トークンを捨てて `nil` を返す。
- `shiori/event/play.lua` — `GLOBAL.stage_resume` が、頭出しの間は何もせずに戻る。待っていた 1 本の始まりのアクター状態を `CHECKPOINT.push_screen` で書く。
- `shiori/event/init.lua` — `require("pasta.shiori.event.slot")` を足す（一致テストが読み込みの後の `GLOBAL` を数えるため）。
- `shiori/appearance.lua` — `APPEARANCE.write_all`（アクター 1 人の表情と着せ替えを全部書くタグ列）を足す。
- `act.lua` — `ACT_IMPL.talk` が表を受けたら「文字列にできない値」を出す。
- `init.lua` — `PASTA.field` を足す。
- `failure.lua` — 札 `SLOT` を足す。
- `store.lua` — `STORE.play` の注記に `checkpoint` を足す（初期値は無い）。
- `cue.lua` — `CUE.push_actor_state(act, actors, spots)` に省ける第 3 引数を足す（下の「戻る時の画面」）。
- `shiori/cue_render.lua` — `quiet` のトークンは、字を出さずに値を `ctx.pending` に置くだけにする。
- 言い換え（コメントだけ）: `play.lua`・`play_frame.lua`・`pillar.lua`・`cue_state.lua`・`choice_timeout.lua`・`shiori/act.lua`・`shiori/event/init.lua` の、仮置きの意味の「控える」（`shiori/entry.lua`・`shiori/event/callback.lua`・`shiori/event/recommend.lua` の「控え」は覚えておくだけの意味なので、触っていない）。

Rust:

- `crates/pasta_dsl/src/parser/grammar.pest`・`ast/action.rs`・`ast/cue.rs`・`parse_action.rs`・`parse_elements.rs`・`partial.rs` — 規則 `fields` と、変数・関数・条件・ト書きの引数の AST に欄の道筋を足す。
- `crates/pasta_lua/src/code_gen/element_gen.rs`・`expr_gen.rs`・`scope_gen.rs` — 道筋のある参照を `PASTA.field(…)` に出す。条件のキーの文字列に道筋を付ける。
- `crates/pasta_core/src/registry/scene_types.rs`・`registry/mod.rs` — 条件のキーを「頭の変数」と「段の並び」に割る `split_cond_key`（`pasta_check` の wasm 版からも使うため `pasta_core` に置く）。
- `crates/pasta_lua/src/search/scene_cond.rs`・`search/mod.rs` — `lookup` が道筋を辿る。`split_cond_key` を `pasta_lua::search` から出し直す。数のキーの変数を文字列で引き直す字は `number_text`（Lua の `tostring` と同じ `%.14g`）。
- `crates/pasta_lua/src/runtime/persistence.rs` — `@pasta_persistence.empty_like(t)`（`save` が `t` と同じに `[]` で書く空の表）を足す。`load`・`save` は変えない。
- `crates/pasta_check/src/validate/builtins.rs`（`GLOBAL_NAMES` 22 → 30）・`transpile_rules.rs`・`conditions.rs` — 新しい名前と、道筋の中の変数の参照。条件のキーは、道筋を割ってから変数として見る。`references.rs`・`recommend.rs` は道筋の中の変数を辿る所が無く、触っていない。
- `crates/pasta_lsp/src/analysis/visit_expr.rs`・`text_utils.rs` — 道筋の字句。`visit_action.rs`・`visit_scope.rs`・`token_types.rs` は触っていない。
- テスト: `pasta_dsl` のパーサーのテスト、`pasta_lua` の変換器のテストと `scene_cond` のテスト、`crates/pasta_check/tests/validate_conditions_test.rs`・`validate_scenes_test.rs`、`pasta_lsp` のテスト（`binary_chain_token_test.rs`）、`crates/pasta_lua/tests/slot_vars_save_parity_test.rs`（物差しの一致）。`validate_parity_test.rs` は今のまま通る（`GLOBAL_NAMES` だけを足した）。

色付けと文書:

- `editors/vscode/syntaxes/pasta.tmLanguage.json`、`book/tools/highlight/tokenizer-test.mjs`・`highlight-html-test.mjs`。
- `book/src/grammar/variables.md`（表の記法・スロット変数）・`book/src/grammar/call-jump.md`（4 つの関数・`＆表題`・「つづきから」）・`book/src/grammar/block-structure.md`（`＄＊スロット訪ねた数` の例の見直し）・`book/src/reference/runtime-failures.md`（札 `SLOT`・表の表記）・`book/src/internals/talk-output.md`・`execution-model.md`・`internal-modules.md`・`shiori.md`（控えと戻り方・仮置きの言い換え）・`book/src/lua/script-api.md`（`pasta.slot_vars`）・`book/src/lua/modules/pasta-persistence.md`（`empty_like`）・`book/src/internals/transpiler.md`・`registry-search.md`（表の道筋）。
- `.claude/skills/pasta-ghost-authoring/references/`・`.claude/skills/pasta-lua-coding/references/` — `book/tools/gen-skill-refs.mjs` で再生成する。

## System Flows

### 控えを取る・確定する

```mermaid
stateDiagram-v2
    [*] --> Draft: arrive or line start in stage mode
    Draft --> Draft: next line start replaces
    Draft --> Dropped: arrival cancelled
    Draft --> Confirmed: unit returned in response
    Confirmed --> Confirmed: next unit confirmed
    Confirmed --> [*]: slot clear or restore or shutdown
    Dropped --> [*]
```

- 下書き（Draft）は act に付く（`act._checkpoint`）。確定した控え（Confirmed）は `STORE.play.checkpoint` の 1 つだけである。
- 着いた時の下書きは、着いた知らせが取り消しになったら、その act の前の下書きへ戻る。確定した控えには触れない。
- 1 行目の 1 本は、着いた時の下書きをそのまま使う（変数と再生位置は着いた時のまま。アクター状態だけ、その 1 本の組み立てに入る時に取り直す）。2 行目から後は、行の頭で新しく取る。

### 読込（頭出し → 控えを置く → 2 本返す）

```mermaid
sequenceDiagram
    participant BW as Baseware
    participant EV as EVENT drive
    participant A as Caller scene coroutine
    participant CP as CHECKPOINT restore
    participant B as Target scene coroutine
    BW->>EV: event that runs slot load
    EV->>A: resume
    A->>CP: slot load after slot checks
    CP->>CP: copy globals and slot vars then place checkpoint vars
    CP->>B: resume with seek mark
    B-->>CP: reached line N or failed
    alt failed
        CP->>CP: put globals and slot vars back
        CP-->>A: failure notation and scene goes on
    else reached
        CP->>CP: place vars and discard old checkpoints
        CP-->>EV: yield first unit from A
        EV-->>BW: 200 first unit with raise OnPlayNext
        BW->>EV: OnPlayNext
        EV->>B: resume as normal play
        B-->>EV: line N
        EV-->>BW: 200 second unit
    end
```

- 頭出しは、読込の要求の中で走る（ギャップ分析の (i)）。だから、シーンが無い・N 行目に着かない、は 1 本目を返す前に分かる。
- 目当てのコルーチン B が止まる所は 2 つ。着いた時に取り直した控えなら「着いた知らせ（仮）の受け手の中」、そうでなければ「N 行目の `on_line_start` の受け手の中」。どちらも受け手の中で `coroutine.yield` する。
- 成功したら、呼んだコルーチン A は 1 本目を `yield` して終わる（再開されない）。続きは、演劇再開と同じ欄（`act._stage_resume = { co = B }`）で B に置き換わる。

## Requirements Traceability

| 要件 | 要約 | 部品 | 口・流れ |
|------|------|------|----------|
| 1.1 | 演劇の 1 本の始まりで控えを取る | Checkpoint・PLAY | `PLAY.on_line_start` の受け手 |
| 1.2 | 控えの中身 | Checkpoint | `Checkpoint` の欄 |
| 1.3 | アクター状態（並び・表情・値） | Checkpoint | `actors.spots`・`looks`・`cues` |
| 1.4 | 入れない物 | Checkpoint | `Checkpoint` に欄を持たない |
| 1.5 | N 行目はそのまま写す | Checkpoint | `pending.line` を写す |
| 1.6 | 切り離した写し | SlotVars | `SLOT_VARS.writable` の深い写し |
| 1.7 | 書けない値を外して警告 | SlotVars | `SLOT_VARS.writable` |
| 2.1 | 着いた時に取り直す | Checkpoint | `PILLAR.on_arrive` の「仮」 |
| 2.2 | 取り消しで前の控えを残す | Checkpoint | 「取り消し」で下書きを戻す |
| 2.3 | 途中の `＞` は着いたと数えない | 既存 | `_call_depth`（変えない） |
| 2.4 | 1 本の途中で着いた 1 本の控え | Checkpoint | 1 行目は着いた時の下書きを使う |
| 3.1 | 設定とトークでは取らない | Checkpoint | 受け手が走り方を見る |
| 3.2 | 演劇の 1 本でない応答で動かさない | PLAY | `confirm` だけが `STORE.play.checkpoint` を書く。`PLAY.abort` は触れない |
| 3.3 | 確定をそろえる | PLAY・FRAME | unit → 枠 → `confirm` |
| 3.4 | 届かなかった応答は確定する | PLAY | 今の `commit_returned` のまま |
| 3.5 | 待っている間の書き換えで変えない | Checkpoint | 写しを持つ |
| 4.1 | 演劇の間は今の 1 本の控え | Checkpoint | `CHECKPOINT.latest` |
| 4.2 | 設定の間は取っておいた演劇の控え | Checkpoint | `CHECKPOINT.latest` |
| 4.3 | トークと、演劇の無い設定は「無い」 | Checkpoint | `CHECKPOINT.latest` |
| 4.4 | 走り方から決める | Checkpoint | `CHECKPOINT.latest` |
| 4.5 | 1 つだけ持てば足りる | Checkpoint・PLAY | `STORE.play.checkpoint` |
| 5.1 | 頭出し | Checkpoint・ShioriAct | 読込の流れ・`act._play_seek` |
| 5.2 | 着いた所で控えを置く | Checkpoint | 止まる所 2 つ・置く手順 |
| 5.3 | 控えの変数を置いてから始める | Checkpoint | `restore` の手順 3 |
| 5.4 | スロット変数の戻し方 | SlotVars | `SLOT_VARS.restore` |
| 5.5 | 1 本目 | Checkpoint・FRAME | `push_screen`＋`FRAME.return_script` |
| 5.6 | 2 本目 | 既存 | `OnPlayNext` の受け口が B を再開 |
| 5.7 | 戻った先は演劇 | Checkpoint | `PLAY.mode_for_restore`・着いた後の走り方の確かめ |
| 5.8 | 続きを置き換える | Checkpoint・PLAY | `act._stage_resume`（`PLAY.after_drive` が今も読む）・`CALLBACK.pending`・`CHOICE_TIMEOUT.take` |
| 5.9 | 抽選をやり直す | Checkpoint | 何も覚えない |
| 5.10 | 2 本目はふつうの再生 | Checkpoint | 止まる所で印を外す |
| 6.1 | 区切りの口へ答える | Checkpoint | `PLAY.on_seek` の受け手 |
| 6.2 | 4 つの関数と演劇再開は何もしない | SlotEvent・StageResume | 頭の印の確かめ |
| 6.3 | 控え・既読を動かさない | Checkpoint・PLAY | 受け手が印を見る。既読は確定でだけ付く |
| 6.4 | チェイントーク中断を走らせない | ShioriAct | 頭出しの `build` は何もしない |
| 6.5 | ベースウェアへ出さない | ShioriAct | 頭出しの `build` は `nil` |
| 6.6 | 作者の Lua とほかの組み込みは走る | Checkpoint | 止めない |
| 6.7 | スロット変数でないグローバル変数を戻す | Checkpoint・SlotVars | `SLOT_VARS.copy_shared`・`restore_shared` |
| 7.1 | アクター状態を全部書く | Checkpoint・Appearance・Cue | `push_screen` |
| 7.2 | 控えに無い部品を 0 で打つ | Appearance | `APPEARANCE.write_all` |
| 7.3 | 控えに無い値を既定へ戻す | Checkpoint・Cue | `CUE.push_actor_state`。位置は戻せない（マニュアル） |
| 7.4 | 階層の柱を打つ | 既存 | `PILLAR.apply` |
| 7.5 | 階層に無い残る物を止める | 既存 | `PILLAR.apply` |
| 7.6 | 記録を画面にそろえる | Checkpoint | 画面はトークンで書き、組み立てと出口の確定が記録を進める |
| 7.7 | 演劇再開の出し直し | StageResume | `push_screen(act, STORE.play.checkpoint)` |
| 8.1 | 演劇の始まりで捨てる | PLAY | 確定した控えは 1 つだけで、トークから演劇へ入る 1 本の確定は、控えの有無にかかわらず前の控えを置き換える（読み込んだ控えは、その 1 本目の物なので残る）。列を持つ後の spec は `PLAY.on_stage_start` に自分で登録する |
| 8.2 | 読込で前の控えを捨てる | Checkpoint | `restore` の成功の手順 |
| 8.3 | 消去で捨てる | SlotEvent | `CHECKPOINT.discard` |
| 8.4 | 終了で捨てる | 既存 | `STORE.play` は保存しない |
| 9.1 | スロット変数の名前 | SlotVars | `SLOT_VARS.is_slot` |
| 9.2 | 種類も文法も足さない | SlotVars | 名前で見分けるだけ |
| 9.3 | ほかの変数と予約の名前は入れない | SlotVars | `copy` は `is_slot` だけ |
| 9.4 | 写す口と戻す口 | SlotVars | `copy`・`restore` |
| 9.5 | 表を取り替えない | SlotVars | キーを消して入れ直す |
| 9.6 | 空の写しで全部消す | SlotVars | `restore({})` |
| 10.1 | 保存 | SlotEvent | `GLOBAL.slot_save`（前の 1 本を `PLAY.flush` で先に返してから） |
| 10.2 | 控えが無い時 | SlotEvent | `here` の無いスロット |
| 10.3 | その場で 1 回書く | SlotEvent | `@pasta_persistence.save(save)` |
| 10.4 | 日時は pasta の時計 | SlotEvent | `CLOCK.date` |
| 10.5 | 書かない物 | SlotEvent | スロットの形 |
| 10.6 | 書けない時 | SlotEvent | 札 `SLOT` |
| 11.1 | 読込 | SlotEvent・Checkpoint | `GLOBAL.slot_load` → `restore` |
| 11.2 | 残りを走らせない | Checkpoint | A は `yield` して終わる |
| 11.3 | 続きの場所の無いスロット | SlotEvent | 変数だけ戻して先へ |
| 11.4 | スロットが無い | SlotEvent | 札 `SLOT` |
| 11.5 | 形が崩れている | SlotEvent | 形の確かめ・札 `SLOT` |
| 11.6 | シーンが無い・名前が違う | Checkpoint | `SCENE.get`・着いた知らせの書いた名前 |
| 11.7 | N 行目に着かない | Checkpoint | 頭出しの結果 |
| 11.8 | 変える前に確かめる | Checkpoint | 写し → 頭出し → 失敗なら戻す |
| 11.9 | 古いスロットを約束しない | Checkpoint | 登録名で引く |
| 11.10 | どの走り方からも呼べる | SlotEvent・Checkpoint | 走り方ごとの前の字の扱い |
| 11.11 | トークで前の字を先に見せる | Checkpoint | 同じ 1 本に `\x` を挟む |
| 12.1 | 消去 | SlotEvent | `GLOBAL.slot_clear` |
| 12.2 | 保存したスロットは変えない | SlotEvent | `pasta_slots` に触れない |
| 12.3 | 飛ばない | SlotEvent | 戻るだけ |
| 13.1 | 表題を属性から導く | SlotEvent | `title_of` |
| 13.2 | 表題を保存しない | SlotEvent・既存 | スロットの形。`＆表題` は柱の名前でない |
| 13.3 | `スロット情報` | SlotEvent | `GLOBAL.slot_info` |
| 13.4 | 日時は文字列 | SlotEvent | `saved` |
| 13.5 | 保存の無いスロットは値なし | SlotEvent | `nil` を返す |
| 13.6 | 続きの場所が無ければ表題は値なし | SlotEvent | `title_of` |
| 13.7 | 読むだけ | SlotEvent | 新しい表を返す |
| 13.8 | 「つづきから」の書き方 | 文書 | `call-jump.md` |
| 13.9 | 変数を 1 つ読む関数は作らない | — | 作らない |
| 14.1 | 予約の表 | SlotEvent | `save.pasta_slots` |
| 14.2 | スロットの名前 | SlotEvent | `slot_key` |
| 14.3 | 名前にならない値 | SlotEvent | 札 `BAD_NAME` |
| 14.4 | 専用の仕組みを作らない | — | 作らない |
| 14.5 | 保存の形を変えない | 既存 | Rust を変えない |
| 14.6 | 予約の表が表でない | SlotEvent | `slots_table` |
| 15.1 | 演劇を使わないゴーストは変わらない | Checkpoint・PLAY | 受け手は走り方が演劇の時だけ働く |
| 15.2 | 控えはメモリだけ | Checkpoint | `STORE.play`・act の欄 |
| 15.3 | 文法は表の記法だけ足す | 表の記法 | 規則 `fields` |
| 16.1 | 検査の名前 | pasta_check | `GLOBAL_NAMES`・一致テスト |
| 16.2 | マニュアル | 文書 | 上の文書の一覧 |
| 16.3 | 戻った時に起きること | 文書 | `call-jump.md` |
| 16.4 | スキル references | 文書 | `gen-skill-refs.mjs` |
| 16.5 | 後の spec が登録できる形 | Checkpoint・FRAME | `restore`・`on_discard`・枠の `checkpoint` |
| 16.6 | サンプルとリリースを変えない | — | 触らない |
| 16.7 | 表の記法を同じ形で扱う | 表の記法・pasta_check・LSP・色付け | 下の「表の記法」 |
| 16.8 | 「控える」を「仮置き」に | 言い換え | コメントとマニュアル |
| 17.1 | 記法と書ける所 | 表の記法 | `fields` を付ける規則 |
| 17.2 | 直後が名前・数字・`＄` の時だけ | 表の記法 | `fields` が合わなければ字 |
| 17.3 | 欄の名前の終わり | 表の記法 | `id` の決まり |
| 17.4 | キーは名前・数・変数 | 表の記法 | `field_key` |
| 17.5 | 数のキーの引き方 | 表の記法 | `PASTA.field`・`scene_cond` |
| 17.6 | 変数と `＾` の間に空白を許さない | 表の記法 | `fields` は空白の前 |
| 17.7 | 続けて読む・キーに変数 | 表の記法 | `fields` の繰り返し |
| 17.8 | 欄が無ければ値なし | 表の記法 | `PASTA.field`・失敗の表記の道筋 |
| 17.9 | 表そのものは「文字列にできない値」 | 表の記法 | `ACT_IMPL.talk` |
| 17.10 | ほかの式の値と同じに扱う | 表の記法 | 式の項・条件のキー |
| 17.11 | 読むだけ | 表の記法 | 代入の左辺には付けない |
| 17.12 | マニュアル | 文書 | `variables.md` |

## Components and Interfaces

| Component | Layer | Intent | Req | 依存（P0/P1） | Contracts |
|-----------|-------|--------|-----|---------------|-----------|
| SlotVars | Lua 実行時 | スロット変数の見分けと写し | 1.6, 1.7, 5.4, 6.7, 9.1–9.6 | `pasta.save`（P0） | Service |
| Checkpoint | Lua 実行時 | 控え・戻り方・戻る時の画面 | 1–8, 11.6–11.11, 15, 16.5 | PLAY・FRAME・PILLAR・CUE・APPEARANCE・SlotVars（P0） | Service, State |
| SlotEvent | Lua 実行時 | 4 つの関数と `pasta_slots` | 10–14 | Checkpoint・SlotVars・`@pasta_persistence`・CLOCK（P0） | Service, State |
| PLAY・FRAME の足す口 | Lua 実行時 | 時機の知らせと欄の運び | 1.1, 3.2, 3.3, 4.5, 5.8 | — | Service, State |
| StageResume の変更 | Lua 実行時 | 演劇再開の画面と頭出し | 6.2, 7.7 | Checkpoint（P1） | Service |
| ShioriAct の変更 | Lua 実行時 | 頭出しの間は組み立てない | 6.4, 6.5 | — | Service |
| Appearance の足す口 | Lua 実行時 | 表情と着せ替えの全部書き | 7.1, 7.2 | — | Service |
| 表の記法 | DSL・変換器・実行時 | 欄を読む記法 | 15.3, 16.7, 17 | pest・`code_gen`・`scene_cond`（P0） | Service |
| 検査・LSP・色付け | ツール | 名前と記法を同じ形で扱う | 16.1, 16.7 | 表の記法の AST（P0） | — |
| 文書と言い換え | 文書 | マニュアル・references・仮置き | 13.8, 16.2–16.4, 16.8, 17.12 | — | — |

### Lua 実行時

#### SlotVars（`pasta/slot_vars.lua`）

| Field | Detail |
|-------|--------|
| Intent | スロット変数を名前で見分け、TOML に書ける深い写しを作り、表を取り替えずに戻す |
| Requirements | 1.6, 1.7, 5.4, 6.7, 9.1, 9.2, 9.3, 9.4, 9.5, 9.6 |

**Responsibilities & Constraints**

- スロット変数は、名前が「スロット」か `slot_`（下線まで）で始まるグローバル変数である。全角の英字の `ｓｌｏｔ＿` は別の名前で、スロット変数でない（変換器は名前を半角へそろえない）。
- `pasta_` で始まる名前は、どの口でも写さず、消さず、戻さない。
- 写しの物差しは `persistence.rs` の `convert` と同じ分類にする: 文字列・数・真偽値は写す。表は「文字列のキーだけ」（書けない値のキーだけ外す）か「1 から穴の無い配列」（1 つでも書けなければ配列ごと外す）。関数・userdata・スレッド・混ぜた表・巡る表・段の深すぎる表（控えの中で 28 段。保存ファイルの 32 段からスロットの入れ物の 4 段を引く）は外す。
- 外したキーの警告は、同じ道筋では起動の間に 1 回だけ出す（1 本ごとに繰り返さない）。
- UTF-8 でない文字列は Lua では見分けない（保存の時に Rust が外して警告する）。

##### Service Interface

```lua
---@class SlotVars
local SLOT_VARS = {}

---@param name any
---@return boolean
function SLOT_VARS.is_slot(name) end

--- 値の、TOML に書ける深い写し。書けない値は nil（where は警告に出す道筋）
--- depth は value の段（省けば 1＝変数そのもの。変数を入れた表は 0、控え全体は -1）
---@param value any
---@param where string
---@param depth integer|nil
---@return any
function SLOT_VARS.writable(value, where, depth) end

--- 今のスロット変数だけの深い写し
---@return table<string, any>
function SLOT_VARS.copy() end

--- スロット変数を全部消してから写しを入れる（pasta.save の表は取り替えない）
---@param values table<string, any>
function SLOT_VARS.restore(values) end

--- スロット変数でも pasta_ で始まる名前でもないグローバル変数の深い写し（頭出しの前に取る）
---@return table<string, any>
function SLOT_VARS.copy_shared() end

--- copy_shared の写しへ戻す（今在って写しに無い名前は消す）
---@param values table<string, any>
function SLOT_VARS.restore_shared(values) end
```

- Postconditions: `restore`・`restore_shared` の後も、`require("pasta.save")` が返す表は同じ表である。
- 段の数え方: 段の上限は保存ファイルの入れ子に合わせる。スロットの entry 全体は `depth = -1`、控えの `here`・`var`・`args` の表は `0` から数える。
- 空の表は `@pasta_persistence.empty_like(t)` で写し、読み込んだ空の配列（`[]`）を写しても `[]` のまま書かれる。
- Invariants: どの口も `pasta_` で始まる名前に触れない。

**Implementation Notes**

- Validation: `SLOT_VARS.writable` が残した値と、`@pasta_persistence.save` → `load` で残る値が同じであることを、見本の値（関数・巡る表・混ぜた表・穴のある配列・深い表）で照らす。
- Risks: `copy_shared` は関数などの書けない値を写せない。写す時に何かを外した名前（値そのものが書けない・表の中の欄を外した）は、`restore_shared` で戻さず消さず、元の参照のまま残す。

#### Checkpoint（`pasta/checkpoint.lua`）

| Field | Detail |
|-------|--------|
| Intent | 控えを取り・確定の欄へ運び・いちばん新しい控えを答え・控えへ戻る |
| Requirements | 1.1–1.5, 2.1, 2.2, 2.4, 3.1, 3.5, 4.1–4.5, 5.1–5.3, 5.5, 5.7–5.10, 6.1, 6.3, 6.6, 6.7, 7.1, 7.3, 7.6, 8.1, 8.2, 11.6–11.11, 15.1, 15.2, 16.5 |

**Responsibilities & Constraints**

- 控えを取るのは、区切る act（`act._play_driven`）で、走り方が演劇の時だけ。頭出しの印の付いた act では取らない。
- 下書きは act の欄（`act._checkpoint`・着いた時の引数 `act._checkpoint_args`）に持つ。確定した控えは `STORE.play.checkpoint`（書くのは `PLAY` の `confirm` と、この部品の `discard`）。
- 控えへ戻る道は `CHECKPOINT.restore` 1 つ。成功すると 1 本目を `yield` して、呼んだ側へ戻らない。
- 頭出しの間かどうかは、act の印（`act._play_seek`）1 つで決める。`PLAY.on_seek` に登録した受け手は、この印が在れば真を返す（区切りの 1 本を捨てて先へ走らせる）。
- 頭出しの間に pasta が外へ書く道は、組み立てを止めることで塞ぐ（外見の記録・割り当て・残る命令・着いた時の知らせ・続きの決まりの欄は動かない）。作者の Lua の外への働きと、抽選の位置は戻さない。

**Dependencies**

- Inbound: SlotEvent — `latest`・`restore`・`discard`（P0）。StageResume — `push_screen`（P1）。`novel-backlog-rollback` — `restore`・`on_discard`（後で）。
- Outbound: PLAY（`on_line_start`・`on_seek`・`flush`・`drive`・`mode_for_restore`）・FRAME（`return_script`）・PILLAR（`on_arrive`・`apply`）・CUE・APPEARANCE・SCENE・SlotVars（P0）。

**Contracts**: Service [x] / State [x]

##### Service Interface

```lua
---@class Checkpoint
---@field here PlayHere             再生位置のシーン（登録名と書いた名前）
---@field line integer              N 行目
---@field arrived boolean|nil       着いた時に取り直した控え（置く所が「着いた時」）
---@field slot table<string, any>   スロット変数
---@field var table<string, any>    ローカル変数
---@field args any[]                シーンの引数
---@field actors CheckpointActors

---@class CheckpointActors
---@field spots table<string, integer>   並び（STORE.actor_spots の写し）
---@field looks table<string, table>     表情と着せ替え（STORE.appearance.actors の写し）
---@field cues table<string, CueValue>   位置・重ね順・大きさ・透明度（CUE.snapshot_actor の写し）

---@alias RestoreFailure "scene"|"line"|"mode"|"error"|"notify"

local CHECKPOINT = {}

--- いちばん新しい控え（無ければ nil）
---@param act table
---@return Checkpoint|nil
function CHECKPOINT.latest(act) end

--- 控えへ戻る。成功すると 1 本目を yield して戻らない。失敗は何も変えずに理由を返す
--- "error" の時は 3 つ目にエラーの文言を返す（失敗の警告に出す）
---@param act table 呼んだシーンの act（シーンのコルーチンの中で呼ぶ）
---@param cp Checkpoint
---@return nil
---@return RestoreFailure why
---@return string|nil message
function CHECKPOINT.restore(act, cp) end

--- 戻る時の画面（並び・表情・着せ替え・位置ほか）のトークンを act に積む。柱は積まない
---@param act table
---@param cp Checkpoint
function CHECKPOINT.push_screen(act, cp) end

--- 控えを全部捨て、受け手へ知らせる
---@param act table|nil
---@param reason "clear"|"restore"
function CHECKPOINT.discard(act, reason) end

--- 控えを捨てる時の知らせ
---@param fn fun(reason: string)
function CHECKPOINT.on_discard(fn) end

--- 頭出しの間か
---@param act table
---@return boolean
function CHECKPOINT.seeking(act) end

--- 受け手を登録し直す（PILLAR._reset の後にテストが、PLAY._register の後に呼ぶ）
function CHECKPOINT._register() end
```

**控えを取る決まり**

- 着いた知らせ「仮」（`notice.act` が区切る act で、`PLAY.on_mode_arrive` の後の走り方が演劇）: 控えを取り（`line = 1`・`arrived = true`・変数とアクター状態は今の値・`args` は知らせの引数）、act の下書きにする。前の下書きと知らせの `id` を act に覚える。
- 着いた知らせ「取り消し」: その `id` の下書きが今の下書きなら、前の下書きへ戻す。
- `PLAY.on_line_start(act, pending)`（`pending.mode` が演劇）: `pending.line == 1` で、着いた時の下書きがまだ 1 行目に使われていなければ、その下書きの `actors` だけを取り直して使う。それ以外は新しく取る。どちらも `pending.checkpoint` と `act._checkpoint` に置く。
- `CHECKPOINT.latest(act)`: 着いた時の下書きがまだ 1 行目に使われていなければ、その `actors` を今の値で取り直してから答える。走り方は `act._play_mode or STORE.play.mode`。演劇なら `act._checkpoint or STORE.play.checkpoint`。設定なら、演劇中断で取っておいた演劇（`act._play_held_op or STORE.play.held` の `mode` が演劇）が在る時だけ `STORE.play.checkpoint`。ほかは `nil`。
- `discard`: `STORE.play.checkpoint`・act の下書き・`act._play_pending.checkpoint` を消し、`on_discard` の受け手へ知らせる。

**戻り方（`CHECKPOINT.restore` の手順）**

1. シーンのコルーチンの外・NOTIFY の要求・`EVENT.drive` が再開していないコルーチン（おすすめメニューのシーン・`＊チェイントーク中断` のシーン。1 本目の `yield` が出口へ届かない）なら `"notify"` を返す。`SCENE.get(cp.here.global, cp.here.local_key)` が無ければ `"scene"` を返す。
2. 走り方が演劇か設定なら `PLAY.flush(act)`（同じ 1 本の前の字を先に返して止まる。`＞演劇再開` と同じ）。トークの前の字の `\x` は、失敗で残さないよう成功の後（手順 7）で積む。
3. `before = { slot = SLOT_VARS.copy(), shared = SLOT_VARS.copy_shared(), last_global_scene = STORE.last_global_scene }` を取る（`last_global_scene` は B の頭で `build` の外から書き換わる。おすすめメニューの黙った走りと同じに覚えて戻す）。`SLOT_VARS.restore(cp.slot)`。新しい act B を作り、`B.var` に控えのローカル変数を入れ、`PLAY.drive(B)`・`B._play_mode = PLAY.mode_for_restore(nil)`・`B._play_seek = { cp = cp }` を置く。
4. `SCENE.co_exec_registered` のコルーチン B を、`B` と控えの引数で再開する。B が印（着いた・失敗）を `yield` するまで繰り返し再開する（ほかの `yield` は捨てて引数なしで再開する。10000 回で失敗）。再開のたびに `CALLBACK.discard_staged()` を呼ぶ。止まった所で `pending.checkpoint` と `B._checkpoint` に `cp` を置く。
   - B の最初の着いた知らせで、書いた名前（グローバルとローカル）が控えと違えば `"scene"`、着いた後の走り方が演劇でなければ `"mode"`。
   - `cp.arrived` なら、最初の着いた知らせの受け手の中で止まる（着いた）。
   - そうでなければ、`on_line_start` で `pending.line == cp.line` の時に止まる（着いた）。その前にシーンが終わる・別のシーンに着く（2 度目の着いた知らせ）なら `"line"`。エラーで終われば `"error"` とエラーの文言。
5. 失敗: `SLOT_VARS.restore(before.slot)`・`SLOT_VARS.restore_shared(before.shared)`・`STORE.last_global_scene = before.last_global_scene` で戻し、理由を返す。
6. 成功（settle）: `SLOT_VARS.restore(cp.slot)`・`B.var` の中身を控えのローカル変数に入れ直す（表は取り替えない）・`SLOT_VARS.restore_shared(before.shared)`・`B._play_seek = nil`・`B._pillar = nil`（頭出しの着地を柱の判定に残さない）。`CHECKPOINT.discard(act, "restore")`。`CALLBACK.pending` を空にし、`CHOICE_TIMEOUT.take()` で時間切れの飛び先を消す。`act._play_held_op = nil`・`act._on_speech = nil`。
7. トークで前の字が在れば `\x` を積む（1 本目と同じ応答に入る）。`push_screen(act, cp)` と `PILLAR.apply(act, cp.here.global, cp.here.local_key)` を積み、`FRAME.return_script(act, {}, cp.here, cp.line, cp)` で 1 本目を組む（5 つ目の引数が枠の `checkpoint` になり、確定で `STORE.play.checkpoint` に入る）。`act._stage_resume = { co = B のコルーチン }`（`PLAY.after_drive` が今も読む欄）。`coroutine.yield(1 本目)`。1 本目は、書く物が何も無い控え（表情も値も柱も今と同じ）でも、続きのイベントを付けた文字列として必ず返す（値なしを返すと、出口が呼んだコルーチンを再開してしまうため。`FRAME.return_script` の形 `return` の 1 本で守る）。
8. 続きのイベントで B が再開される。受け手は再開した要求を `B._resume_req` に置き、止まった所から先へ進む（着いた時の下書きか、N 行目の控えとして `cp` をそのまま使う）。着いた時の控えは 1 行目で `cp.actors` を取り直す（渡した `cp` を書き換える）ので、`スロット読込` はスロットの写しを渡す。

**戻る時の画面（`push_screen` が積むトークン）**

- `clear_spot` と、控えの並びの `spot`（今の割り当てを控えの並びに置き換える）。
- 並びのアクターごと（スポットの順）に、`APPEARANCE.write_all` のタグ列を、そのアクターの話者のトークンとして積む。外見の記録は、組み立ての中の今の観測で進む（記録を直に書き換えない）。
- `CUE.snapshot_actor()` を取り、`CUE.restore_actor(cp.actors.cues)` → `CUE.push_actor_state(act, 今と控えのアクターの和, cp.actors.spots)` → `CUE.restore_actor(今)`。今は値が在って控えに無い大きさ・透明度は 100、重ね順は既定で書かれる。位置は SSP の正典に既定へ戻すタグが無いので書かない。
- 重ね順は割り当ての全員を 1 つのタグに並べるので、控えの値で書くには、和の全員の重ね順をその場で置き直す必要がある。`CUE.push_actor_state(act, actors, spots)` は第 3 引数を渡すと、各アクターの重ね順を `quiet` のトークン（`cue_render` が字を出さずに値を `ctx.pending` に置く）で積み、重ね順のタグを出す 1 人を `spots` から選ぶ。`spots` を渡さない呼び方（`stage_resume`・`FRAME.reshow`）は今のまま。

##### State Management

- State model: 下書き（act ごと）・確定した控え（`STORE.play.checkpoint` 1 つ）・頭出しの印（`act._play_seek`）。
- Persistence & consistency: どれも保存しない。`STORE.reset()` で消える。
- Concurrency strategy: 1 つの要求の中で、頭出しのコルーチンは 1 つだけ。頭出しの間に `スロット読込` は何もしないので、入れ子にならない。

**Implementation Notes**

- Integration: 受け手の登録は `PLAY._register()` の後（`PLAY.on_mode_arrive` が先に走り方と今のシーンを置く）。
- Validation: 「要件の導入の例」（第一章の 3 行・好感度 3 → 4）を、そのまま Lua のテストと e2e にする。
- Risks: 読込が失敗しても、頭出しで走った作者の Lua の外への働きと抽選の位置は戻らない（マニュアルに書く）。頭出しの中の `act:get_property` は、待たずに値なしで戻る。

#### SlotEvent（`pasta/shiori/event/slot.lua`）

| Field | Detail |
|-------|--------|
| Intent | `スロット保存`・`スロット読込`・`スロット消去`・`スロット情報` と、予約の表 `pasta_slots` |
| Requirements | 6.2, 8.3, 10.1–10.6, 11.1, 11.3–11.5, 11.10, 12.1–12.3, 13.1–13.7, 14.1–14.4, 14.6 |

**Contracts**: Service [x] / State [x]

##### Service Interface

```lua
---@param act ShioriAct
---@param slot number|string
function GLOBAL.slot_save(act, slot) end     -- GLOBAL["スロット保存"]

---@param act ShioriAct
---@param slot number|string
function GLOBAL.slot_load(act, slot) end     -- GLOBAL["スロット読込"]

---@param act ShioriAct
function GLOBAL.slot_clear(act) end          -- GLOBAL["スロット消去"]

---@param act ShioriAct
---@param slot number|string
---@return { ["表題"]: string|nil, title: string|nil, ["日時"]: string, datetime: string }|nil
function GLOBAL.slot_info(act, slot) end     -- GLOBAL["スロット情報"]
```

- 2 つ目より後の引数は読まない（Call の形は、呼んだシーンの引数を後ろに足すため）。
- `slot_save`・`slot_load`・`slot_clear` は、`CHECKPOINT.seeking(act)` なら何もせずに戻る。`slot_info` は頭出しの間もふつうに答える。
- スロットの名前（`slot_key`）: 数は `tostring`、空でない文字列はそのまま。ほかは札 `BAD_NAME` で何もしない。
- 予約の表（`slots_table`）: `save.pasta_slots` が表でなければ、読む時は空と見て、書く時は作り直して警告する。

**動き**

- `slot_save`: 頭で `PLAY.flush(act)` を呼び、まだ返していない前の 1 本を先に返す（`＞演劇再開`・読込と同じ。待つ 1 本が無ければ何もしない）。再開の後、着いた時の下書きがまだ 1 行目に使われていなければ、その `actors` を取り直す（`CHECKPOINT.latest` の中で行う）。続けて `cp = CHECKPOINT.latest(act)`。`cp` が在れば、その深い写しに `saved` を足した表を、無ければ `{ slot = SLOT_VARS.copy(), saved = … }` を `pasta_slots[key]` に置く。続けて `@pasta_persistence.save(save)` を 1 回呼ぶ。`(nil, 文言)` なら札 `SLOT`（保存ファイルを書けない）と警告を出し、メモリのスロットは残す。
- `saved`: `CLOCK.date(act._resume_req or act.req)` の年月日時分を `"%04d/%02d/%02d %02d:%02d"` にする。日付が取れなければ OS の時計。
- `slot_load`: スロットが無ければ札 `SLOT`（保存が無い）。形が崩れていれば札 `SLOT`（形が崩れている）。`here` が無ければ `SLOT_VARS.restore(entry.slot)` と `CHECKPOINT.discard(act, "clear")` をして戻る。`here` が在れば、スロットの深い写しを控えにして `CHECKPOINT.restore(act, cp)`。戻ってきたら失敗で、理由を札にする（下の Error Handling）。
- `slot_clear`: `SLOT_VARS.restore({})` と `CHECKPOINT.discard(act, "clear")`。
- `slot_info`: スロットが無いか形が崩れていれば `nil`。在れば新しい表を返す。表題（`title_of`）は、`here` が無いかシーンが登録に無ければ `nil`。在れば、`STORE.scene_attrs[global]` の `__start__` → ローカルの順に、宣言（`op == nil`）の `表題`／`title` の最後の値。書いていなければ `here.scene_name`。

**Implementation Notes**

- Integration: `shiori/event/init.lua` から読み込む。`＆表題` は `CUE.KNOWN` にも登録にも無いので、柱として打たれない（`pillar.lua` は変えない）。`pasta_check` は `＆再生モード` の値だけを見るので、`＆表題` に手当ては要らない。
- Risks: ローカルシーンの名前が `スロット保存` などに前方一致すると、そちらが先に呼ばれる（今の検索の段のとおり。検査が注意を出す）。

#### PLAY・FRAME の足す口（`pasta/play.lua`・`pasta/play_frame.lua`）

| Field | Detail |
|-------|--------|
| Intent | 1 本の始まりを知らせ、控えを確定の欄まで運ぶ |
| Requirements | 1.1, 3.2, 3.3, 3.4, 4.5, 5.8, 6.3 |

```lua
--- 新しい 1 本の持ち物を作った直後の知らせ（パラレルで前の 1 本に続く行では呼ばない）。
--- 受け手は pending.checkpoint に控えを置ける。受け手の中の yield は、行の頭で止まる
---@param fn fun(act: table, pending: table)
function PLAY.on_line_start(fn) end
```

- 受け手は `on_seek` と同じに `pcall` で包み、失敗は警告にする。
- `unit_of` は `pending.checkpoint` を unit へ、`FRAME.open` は unit の `checkpoint` を枠へ写す。`FRAME.return_script(act, tokens, here, line, checkpoint)` は、省ける 5 つ目の引数を unit の `checkpoint` に置く。`confirm` は、`unit.mode` が演劇で、`unit.checkpoint` が在るか確定の前の走り方がトークの時に `STORE.play.checkpoint = unit.checkpoint` と書く（トークから演劇へ入る 1 本は、控えが無くても前の演劇の控えを消す）。演劇の中の出し直しの 1 本（`checkpoint` を持たない）では書き換わらない。`PLAY.abort` は `STORE.play.checkpoint` に触れない。
- `confirm` は、枠の形が `return` の 1 本を既読にしない（1 本目は N 行目をまだ見せていない）。
- `PLAY.after_drive` と `GLOBAL.stage_resume` の続きの置き換え（`act._stage_resume`）は変えない。読込も同じ欄に `{ co = B }` を置く。
- 形 `return` の 1 本は、中身が空でも続きのイベントを付けた文字列を返す。

#### StageResume の変更（`pasta/shiori/event/play.lua`）

- 頭で `act._play_seek` を見て、頭出しの間は何もせずに戻る（走り方の誤りの確かめより前）。
- 待っていた 1 本を出し直す時、`STORE.play.checkpoint` が在れば、今の「位置・大きさ・透明度・重ね順だけを書く 4 行」を `CHECKPOINT.push_screen(act, STORE.play.checkpoint)` に替える（並び・表情・着せ替えを含めて、待っていた 1 本の始まりの状態を書く）。柱（`PILLAR.apply`）・残る命令（`push_cues`）・素のトークンの組み直しは今のまま。変数と再生位置は戻さない。控えが無い待ちは、今の 4 行のまま書く。
- 確定の時の `unit.resume`（外見と残る命令を待ちの写し＝その 1 本の終わりの値へ戻す）は今のまま。始まりの状態を書いた後で素のトークンが流れ直すので、終わりの値と合う。

#### ShioriAct の変更（`pasta/shiori/act.lua`）

- `SHIORI_ACT_IMPL.build` の頭: `self._play_seek` が在れば、`ACT.IMPL.build(self)` でトークンを捨て、`_play_unit`・`_play_tokens`・`cue_marks` を消して `nil` を返す。`_spoke`・`_on_speech`・`FRAME`・`BUILDER.build`・4 つの仮置きは通らない。
- これで、頭出しの間は、外見の記録・割り当て・残る命令・声の音量の予約の変数・選択肢の時間切れ・続きの決まりの欄が動かない。着いた時の知らせは、文字列に結ばれないので出口で「取り消し」になる（ベースウェアへは出ない）。

#### Appearance の足す口（`pasta/shiori/appearance.lua`）

```lua
--- アクター 1 人の表情と着せ替えを全部書くタグ列（状態は変えない。組み立ての観測が進める）
---@param state table AppearanceState（今の画面の記録）
---@param actor table name・surface・dressup を読む
---@param spot integer そのアクターを置くスポット
---@param look table|nil 戻り先の記録（STORE.appearance.actors[name] の形。nil は既定）
---@return string
function APPEARANCE.write_all(state, actor, spot, look) end
```

- 表情: `look.surface`、無ければ既定（`actor.surface`）。どちらも無ければ出さない。
- 着せ替え: カテゴリは、既定・戻り先の記録・今のスポットの記録の和。カテゴリごとに、戻り先の並び（今の `known_dressup` と同じ: 全脱衣 → 既定 → 記録の順）を全部書く。今のスポットで付いていて（実効値 1）、戻り先で付いていない部品は、値 0 で書く。今のスポットの記録が不明の部品は、分からないので書かない。

### DSL・変換器

#### 表の記法

| Field | Detail |
|-------|--------|
| Intent | 変数と関数の結果から、キーで欄を読む |
| Requirements | 15.3, 16.7, 17.1–17.11 |

**文法（`grammar.pest`）**

```pest
caret      = _{ "＾" | "^" }
field_num  = @{ digit+ }
field_var  =  { var_marker ~ global_marker? ~ var_id }
field_key  = _{ field_var | id | field_num }
fields     =  { ( caret ~ field_key )+ }
```

- `fields?` を付ける所: `var_ref_local`・`var_ref_global`（名前の直後、後ろの空白 `s` の前）、`dyn_name_local`・`dyn_name_global`（動的な参照・ト書きの対象と引数）、`attr_var_local`・`attr_var_global`（条件とフラグ）、`fn_call_local`・`fn_call_global`・`fn_call_dynamic`（`args` の直後）。呼び出しの飛び先は式（`call_target_expr`）なので、変数の規則から届く。
- 付けない所: プロパティ変数（`＄％`）、代入の左辺（`var_set_*`）、キーの変数（`field_var` に道筋は付かない。`＄一覧＾＄番号＾表題` の `＾表題` は外側の道筋）。
- `caret` の直後が名前・数字・`＄` でなければ `fields` は合わず、`＾` は今のとおり字（台詞）として読まれる。変数と `＾` の間の空白は、変数の規則の `s` が先に取るので、後ろの `＾１` は字になる。
- 数のキーの直後の名前の字（`＾１番`）は、キーに入らず字として出る。

**AST**

```rust
pub enum FieldKey {
    Name(String),
    Number(String),            // 半角へそろえた数字
    Var { name: String, scope: VarScope },
}
```

- `Action::VarRef`・`Expr::VarRef`・`Action::FnCall`・`Expr::FnCall`・動的な参照と呼び出し・`CueArgToken::Var`・`ScopedName` の変数に `fields: Vec<FieldKey>` を足す（空なら今と同じ）。
- 条件とフラグの変数は、今のとおり `Attr.key` の文字列で持つ（`AttrBody` は変えない）。道筋はその文字列に続ける。

**変換結果**

- 道筋の無い参照は、今の出力のまま（1 文字も変えない）。
- 道筋の在る参照は `PASTA.field(元の式, キー…)` に出す。名前は文字列、数は数、変数は今の道筋（`var.番号`）。例: `＄一覧＾１＾表題` → `PASTA.field(var.一覧, 1, "表題")`。`＠スロット情報（１）＾表題` → `PASTA.field(act:expr_fn("スロット情報", 1), "表題")`。
- 台詞・被演算子の説明・失敗の表記に渡す道筋の文字列は、今の道筋に書いたままの道筋を全角の `＾` で続ける（`"var.一覧＾３＾表題"`）。`FAILURE.var` は `var.` の後ろを全部取るので、`【値の無い変数：＄一覧＾３＾表題】` になる（`failure.lua` の関数は変えない）。関数の結果に付けた時は、関数の表記（今の `FAILURE.fn` の形）に道筋を続ける。
- 条件とフラグのキーの文字列は、道筋を全角の `＾` で続けた形（`"＄一覧＾1＾表題"`）。`SceneAttr` の型は変えない。この文字列を「頭の変数」と「段の並び」に割る関数 `split_cond_key` を `pasta_core::registry` に 1 つ置き（`pasta_lua::search` から出し直す）、`scene_cond.rs` の `lookup` と `pasta_check` の `conditions.rs`（代入していない変数の指摘。頭の変数とキーの変数だけを変数として見る）が同じ物を使う。`pasta_lua/src/context.rs` と `pasta_check` の `scenes.rs` は、キーをそのまま通すので変えない。

**実行時**

```lua
--- 欄を辿る。途中が表でないか、欄が無ければ nil
--- 数のキーは、数で引き、無ければ同じ数字の文字列で引く
---@param base any
---@param ... string|number
---@return any
function PASTA.field(base, ...) end
```

- キーに書いた変数の値が数の時も、同じに引く。値が文字列・数のほかなら `nil`。
- 引き方の端は、`PASTA.field` と `scene_cond.rs` の `lookup` で同じにする: 頭に 0 の付く数（`＾０１`）は、数 1 → 書いたままの数字の文字列 `"01"` の順に引く。メタテーブルは通さない（`rawget`）。
- `ACT_IMPL.talk` は、表を受けたら札 `NOT_STRING`（「文字列にできない値」）を、変数の道筋を対象にして出す。
- `scene_cond.rs` の `lookup` は、キーを `＾` で割り、頭を今のとおり `save`／`var` から引いた後、残りを同じ決まりで辿る（数字だけの段は数 → 文字列、`＄` で始まる段はその変数の値をキーにする。値が数なら、文字列で引き直す字は Lua の `tostring` と同じ `%.14g` にそろえる）。フラグは、辿った先の値で今と同じに見る。

**Implementation Notes**

- Validation: `PASTA.field` と `scene_cond` の `lookup` に、同じ見本の表と道筋を通して、同じ値になることを照らす。見本に、頭に 0 の付く数・キーの変数の値が文字列でも数でもない時・メタテーブルの付いた表を入れる。`pasta_check` は、`＆＄＊一覧＾自動保存` に「代入していない」の指摘が出ないことを確かめる。
- Risks: 台詞で変数の直後に `＾` と名前・数字・`＄` を続けた今の書き方は、欄として読まれる（要件 15.3 の例外。リポジトリの辞書とマニュアルには 0 件）。台詞に表を出していた辞書は、`table: 0x…` の代わりに失敗の表記が出る（要件 17.9。演劇を使わないゴーストにも効く、ただ 1 つの出力の変化）。

### ツールと文書

- **pasta_check**: `GLOBAL_NAMES` に `slot_save`・`スロット保存`・`slot_load`・`スロット読込`・`slot_clear`・`スロット消去`・`slot_info`・`スロット情報` を足す（一致テストが実行時の `GLOBAL` と照らす）。`Expr` を辿る所（`transpile_rules.rs`・`references.rs`・`recommend.rs`）は、道筋の中の変数も変数の参照として辿る。
- **LSP**: 道筋の名前と数は変数の字句の続き、キーの変数は変数の字句にする。
- **色付け**: `pasta.tmLanguage.json` の変数と関数の規則に、`＾` と名前・数字・変数の続きを足す。マニュアルの色付けは同じ文法を読むので、テストに例を足す。
- **文書**: 上の「Modified Files」の章。`＄＊スロット訪ねた数` の例は、全セーブ共通の意図なので、スロット変数でない名前に直す。スキル references は `.claude/skills/` の下へ書くので、書き込みを拒まれたら、入った分と残りを示して開発者の許可を求める。
- **言い換え**: Lua のコメントとマニュアルの内部の章で、仮置きの意味の「控える」「控え」を「仮置きする」「仮置き」に直す。英字の名前（`stage`）とコードの動きは変えない。ほかの意味（覚えておくだけ）の「控える」は、この spec では触らない。

## Data Models

### 控え（メモリ）とスロット（`save.toml`）

スロットは、控えの欄に `saved` を足した表である。続きの場所の無いスロットは `slot` と `saved` だけを持つ。

```toml
"スロット好感度" = 4
"クリアＡ" = true

[pasta_slots."1"]
saved = "2026/12/09 21:30"
line = 2

[pasta_slots."1".here]
global = "第一章_1"
local_key = "__start__"
scene_name = "第一章"

[pasta_slots."1".slot]
"スロット好感度" = 4

[pasta_slots."1".var]
"ｒ０" = "…"

[pasta_slots."1".actors.spots]
"さくら" = 0
"うにゅう" = 1

[pasta_slots."1".actors.looks."さくら"]
surface = "5"

[pasta_slots."1".actors.cues."set,alpha@さくら"]
head = ["set", "alpha"]
target = "さくら"
args = ["80"]
actor = true

[pasta_slots."自動保存"]
saved = "2026/12/09 20:10"

[pasta_slots."自動保存".slot]
"スロット好感度" = 3
```

- キーはどれも文字列（外見の記録のうち、スポットの番号がキーの `spots`・`owners` は控えに入れない。アクター名がキーの `actors` だけを `looks` に写す）。
- 形の確かめ（要件 11.5）: `slot` は表・`saved` は文字列。`here` が在る時は、`here.global`・`here.local_key`・`here.scene_name` が文字列、`line` が 1 以上の整数、`arrived` が値なしか真偽値、`var`・`args`・`actors`（`spots`・`looks`・`cues`）が表。
- 形の版の印は持たない。欄を足す時は、無い欄を今の形として読む。
- 引数の配列は、最初の値なしの手前までを持つ（穴のある配列は書けないため。`checkpoint.lua` の `leading`）。
- （申し送り: hello-novel-sample で改めた。選択肢の枝と時間切れの飛び先は、選択肢を出したシーンのローカル変数と引数を引き継ぐので、`var` には前の画面のローカル変数も入る。`requirements.md` 冒頭の申し送りを見る。）

## Error Handling

### Error Strategy

失敗は、今の出口（`FAILURE.report`）で、失敗の表記と警告にする。読込は、確かめの間に変えた物を戻してから知らせ、呼んだシーンはそのまま先へ続く。

### Error Categories and Responses

| 場面 | 札 | 詳細 | 動き |
|------|----|------|------|
| スロットの指定が無い・名前にならない値（14.3） | `BAD_NAME` | 値の種類 | 何もしない |
| 保存の無いスロットの読込（11.4） | `SLOT`（スロットを使えない） | 保存が無い | 何も変えない |
| スロットの形が崩れている（11.5） | `SLOT` | 形が崩れている | 何も変えない |
| シーンが無い・書いた名前が違う（11.6） | `SCENE_NOT_FOUND` | — | 変数を戻す |
| N 行目に着かない・走り方が演劇でない（11.7） | `SLOT` | その行に着かない | 変数を戻す |
| 頭出しの中のエラー | `SLOT` | 途中でエラー（警告にエラーの文言） | 変数を戻す |
| シーンのコルーチンの外・NOTIFY の要求・おすすめメニューや `＊チェイントーク中断` のシーンからの読込 | `MISUSE` | シーンの中から呼ぶ | 何もしない |
| 保存ファイルを書けない（10.6） | `SLOT` | 保存ファイルを書けない | メモリのスロットは残す |
| 予約の表が表でない（14.6） | 警告だけ | — | 読む時は空、書く時は作り直す |
| 欄が無い・読む元が表でない（17.8） | `UNDEFINED_VAR`（台詞の時だけ） | — | 値なし |
| 台詞に表（17.9） | `NOT_STRING` | — | 字を出さない |

### Monitoring

警告は `@pasta_log` に出す。書けない値を控えから外した警告は、同じ道筋で 1 回だけ。

## Testing Strategy

### Unit Tests（Lua。`tests/lua_specs/`）

- `slot_vars_test`: `is_slot`（`スロット`・`slot_`・`slots`・`ｓｌｏｔ＿`・`pasta_slots`）。`restore` の後も `pasta.save` が同じ表で、ほかの変数と `pasta_` の名前が残る（5.4・9.5・9.6）。`writable` が関数・巡る表・混ぜた表・穴のある配列を外し、警告が 1 回だけ（1.7）。写しを変えても元が変わらない（1.6）。
- `checkpoint_test`: 導入の例で、1〜3 本目の控えの中身（1.1〜1.5）。着いた時の取り直しと取り消し（2.1・2.2）。途中の `＞` で取り直さない（2.3）。設定・トーク・エラーの 200 で `latest` が変わらない（3.1・3.2）。返さなかった 1 本の控えが確定しない（3.3）。走り方ごとの `latest`（4.1〜4.4）。
- `checkpoint_test`（戻り方）: 書く物が何も無い控えへ戻っても 1 本目が文字列で返り、読込が成功する。失敗した読込の後、`STORE.last_global_scene` が元のまま。N=2 へ戻ると、1 本目は字も `\x` も無く `\![raise,OnPlayNext,…]` で終わり、2 本目が N 行目になる（5.1〜5.6）。頭出しの加算が二重にならない（5.2）。頭出しの間に、4 つの関数・演劇再開・既読・チェイントーク中断・外見の記録が動かない（6.1〜6.5）。スロット変数でないグローバル変数が元へ戻る（6.7）。シーンが無い・名前が違う・N が行の数を超える、で変数が元のまま（11.6〜11.8）。
- `checkpoint_test`（画面）: 1 本目に、変わっていない表情と値も出る（7.1）。今だけ付いている部品が 0 で出る（7.2）。控えに無い大きさ・透明度が 100 になる（7.3）。1 本目の後、次の 1 本が同じ値を出し損ねない（7.6）。
- `slot_event_test`: 保存 → `save.toml` が 1 回書かれる（10.1・10.3）。最後の行の `＞` で着いたシーンの頭の保存が、前のシーンの最後の行の表情を持つ。トークの時は変数と日時だけ（10.2）。`（１）` と `（「1」）` が同じスロットで `「１」` は別（14.2）。`slot_info` が新しい表を返し、書き換えてもスロットが変わらない（13.3・13.7）。`＆表題` の階層の引き方と、書いていない時の名前（13.1・13.6）。消去が保存したスロットを変えない（12.1・12.2）。
- `table_field_test`: `PASTA.field` の数 → 文字列の引き方・途中が表でない時の `nil`（17.5・17.8）。台詞の表が「文字列にできない値」（17.9）。

### Integration Tests（Rust）

- パーサー: `＄一覧＾１＾表題`・`＄一覧＾＄番号＾表題`・`＠スロット情報（１）＾表題`・`＄ユーザー＾＾`（字のまま）・`＄一覧　＾１`（字のまま）・`＄一覧＾１＾表題　です`（17.1〜17.7）。
- 変換器: 道筋の無い辞書の出力が今と同じ（15.3。今のフィクスチャの期待値が変わらない）。道筋の在る参照が `PASTA.field` になる。
- `scene_cond`: フラグ `＆＄一覧＾自動保存` と比較 `＆＄一覧＾自動保存＾表題＝第二章`（17.10）。`PASTA.field` と同じ見本で同じ値。
- `validate_parity_test`: `GLOBAL_NAMES` と実行時の `GLOBAL` が合う（16.1。テストのファイルは変えない）。
- 物差しの一致（`slot_vars_save_parity_test.rs`）: `SLOT_VARS.writable` と `@pasta_persistence.save` → `load` の結果が合う。

### E2E Tests（`novel_checkpoint_e2e_test.rs`）

- 導入の辞書（第一章とセーブ画面）で、2 本目を待つ間に設定のシーンから `スロット１` へ保存 → 起動し直し → `＞スロット読込（１）` → 1 本目（出し直しの形・柱）→ `OnPlayNext` → 2 本目「せやな。」・好感度 4（要件の導入の表）。
- 章の頭の `＞スロット保存（「自動保存」）` → 前の章の最後の 1 本が先に返り、読込で章の頭から、前の章の最後の表情のまま続き、2 本目の再生で保存がもう一度走る（2.1・5.10）。
- トークの走り方のタイトルのシーンから読込（前の字 → `\x` → 1 本目。11.10・11.11・8.1）。
- 「つづきから」を `＄s＝＠スロット情報（１）` と選択肢の条件 `＆＄s` で出し分ける（13.5・13.8）。
- 演劇を使わないゴースト（今の e2e）の応答と `save.toml` が変わらない（15.1）。
- `novel-talk-flow` の Lua のテストと e2e が全部通る（口を足した後の関門）。

### ツール

- LSP の字句のテスト、`tokenizer-test.mjs`・`highlight-html-test.mjs` に表の記法の例（16.7）。マニュアルの検査（目次・リンク・口調）と `gen-skill-refs-test.mjs`（16.2・16.4）。

## Performance & Scalability

- 控え 1 つの写しは、スロット変数 300・ローカル変数 50・アクター 6 人・残る命令 24 の見本で約 0.14 ミリ秒（LuaJIT 2.1・mlua 0.12.2 で測った）。1 本ごとに取っても、読み手には分からない。
- `スロット保存` は `save.toml` 全体を 1 回書く。スロットの数だけファイルが大きくなる（別ファイルにしないと決めた引き換え）。

## 設計で決めたこと（ギャップ分析 7.1a の B-1〜B-10）

| 番号 | 決めたこと | 理由 |
|------|------------|------|
| B-1 | 控えは、1 本の持ち物を作った直後（再開の後）に `PLAY.on_line_start` の受け手が取り、`pending.checkpoint` → unit → 枠 → `confirm` で `STORE.play.checkpoint` へ運ぶ | この時点で、外見の記録と残る命令は前の 1 本まで確定している。欄を 1 つ運ぶだけで、出し直しと演劇再開の unit は変えずに済む |
| B-2 | 頭出しは読込の要求の中で走らせる（(i)）。目当てのコルーチンは、受け手（`pcall` の中を含む）の中の `yield` で止める | 要件 11.7・11.8 のとおり、返す前に失敗が分かる。`pcall` の中の `yield` は、この LuaJIT で動くことを確かめた（下の検証） |
| B-3 | 物差しは Lua で書く（`SLOT_VARS.writable`）。`persistence.rs` は変えない | 控えは保存より前にメモリで要る。分類は Rust と同じにし、テストで照らす。巡る表は辿っている祖先で見分ける。外見の記録は文字列のキーの部分だけを写す。警告は道筋ごとに 1 回 |
| B-4 | 1 本目は、今あるトークン（`clear_spot`・`spot`・話者のトークン・同じ値でも出す `cue`）で書く。足すのは `APPEARANCE.write_all` 1 つ。外す部品の差は、頭出しで動かない今の記録から取る。位置を既定へ戻すタグは SSP の正典に無い（`\![reset,position]` は CROW の固定の解除）ので、マニュアルに書く | 記録を直に書き換えず、組み立ての観測と出口の確定に任せると、記録と画面がひとりでにそろう（7.6） |
| B-5 | 頭出しの印の付いた act の `build` は何もしない。これで、続きの決まりの欄・出口の仮置き・外見の記録・割り当てが動かない。`get_property` は待たずに値なしで戻る。頭出しの中のエラーは読込の失敗。失敗で戻すのは、スロット変数・スロット変数でないグローバル変数・`STORE.last_global_scene`。戻らないのは、作者の Lua の外への働き・抽選の位置・頭出しで走ったほかの組み込み（`＞自動トーク停止` など）が動かした値 | 止める所が 1 か所で済み、失敗の時に戻す物が変数だけになる |
| B-6 | 続きは、演劇再開が今使っている欄 `act._stage_resume = { co = … }` に置く（新しい口は足さない）。コールバック待ちは `CALLBACK.pending` を空にし、時間切れの飛び先は `CHOICE_TIMEOUT.take()` で消す | 演劇再開と同じ道を使い、新しい仕組みを作らない |
| B-7 | スロットは「控えの欄＋`saved`」。欄は `here`・`line`・`arrived`・`slot`・`var`・`args`・`actors`。版の印は持たない。崩れは欄の型で見分ける | 控えをそのまま写せば足りる。版の印は、形を変える時に足せる |
| B-8 | 札は 1 つ足す（`SLOT`「スロットを使えない」）。詳細で分ける。名前にならない値は `BAD_NAME`、シーンは `SCENE_NOT_FOUND`、呼ぶ所の誤りは `MISUSE` | 今の札に、保存や読込の失敗を言う物が無い。4 つに分けるほどの違いは無い |
| B-9 | 控えの英字は `checkpoint`（モジュール `pasta.checkpoint`・欄 `checkpoint`） | `stage` は演劇、`cue` はト書きで使っている |
| B-10 | (1) `yield`: 動く（下の検証）。(2) 鳴っている曲と同じ `\![sound,loop,…]` で頭から鳴り直すか: SSP の実機では鳴り直す。pasta は確定した値と同じ指示を出さない（`cue_render.lua` の `same_value`）ので、同じ曲を打ち直さない（research.md）。(3) 写しの重さ: 約 0.14 ミリ秒。(4) 全角の `ｓｌｏｔ＿` は半角へそろわない（スロット変数でない）。(5) `pasta_check` は `＆表題` を知らない属性として扱わない | — |

### B-2 の検証

- 実物: mlua 0.12.2（`luajit52`・`vendored`）・LuaJIT 2.1.1794386141。リポジトリの外の使い捨てのプロジェクトで走らせた。
- 形: Rust から呼んだ Lua の関数が `xpcall` の中でコルーチン A を再開 → A の中で作ったコルーチン B を再開 → B のシーン関数 → 行の頭の受け手（`pcall` で包む）→ 受け手の中で `coroutine.yield`。A は 1 本目を `yield` して捨て、次の要求で B を直に再開する。
- 結果: 1 回目の要求で B は 3 行目の頭で止まり、A から 1 本目が返った。2 回目の要求で B は `pcall` の中の `yield` の続きから走り、3 行目を返した。3 回目も続いた。
- 対照: Rust の関数の枠を挟んだ `yield` は「attempt to yield across C-call boundary」で失敗した。だから、止まる所からコルーチンの頭までの鎖に Rust の関数を挟まない（今の鎖は Lua だけ）。
- 結論: 要件 11.7・11.8 は (i) で成る。要件へ戻す物は無い。

## 作らなかった物

- 控えの列・目印・巻き戻しの受け口（後の spec）。全部のスロットの一覧・スロットの中の変数を読む関数・保存したスロットを消す口。
- スロットの形の版の印・スロットごとの別ファイル・`@pasta_persistence` の保存と読み込みの口の変更（足したのは `empty_like` だけ）。
- 着いた時の変数（暫定設計の `head`）。乱数と並べ替えの位置の控え。
- 並びに居ないスポットの立ち絵を消すこと（pasta は表示・非表示を持たない）。再描画の固定（`\![lock,repaint]`）。
- 表への代入・表を作る書き方・繰り返し・キーの「」の文字列と式。

## 設計ディスカッションで決めたこと（2026-12-09）

| 論点 | 決めたこと |
|------|------------|
| 最後の行の `＞` で着いたシーンの頭の保存 | 保存の前に、まだ返していない前の 1 本を `PLAY.flush` で先に返し、着いた時の下書きのアクター状態を取り直す。設定のシーンの頭の保存も同じ道で正しくなる |
| トークの走り方の読込の前の字（11.11） | 同じ応答の中で、前の字 → `\x` → 1 本目の画面 → 続きのイベント、と並べる。演劇と設定では前の 1 本を先に返す |
| 頭出しの間の `act:get_property` | 待たずに値なしで戻る |
| 読込の失敗で戻らない物 | 抽選の位置・作者の Lua の外への働き・頭出しで走ったほかの組み込みが動かした値。要件 11.7 の「何も変えず」は、変数・控え・待っている 1 本・取っておいた演劇・画面を指す |
| 戻った時に画面に残る物 | 控えの並びに居ないスポットの立ち絵は消さない。控えにも既定にも表情の無いアクターは今の表情のまま。位置は既定へ戻せない。3 つとも、マニュアルの「戻った時に起きること」に 1 か所で書く |
| 保存した所のシーンが台本に無い時の `スロット情報` | 表題だけ値なし。日時は返す。読込は「シーンが見つからない」で失敗する |
| 失敗の札の文言 | 札は 1 つ「スロットを使えない」。詳細は「保存が無い」「形が崩れている」「その行に着かない」「途中でエラー」「保存ファイルを書けない」（「頭出し」は作者と読み手の目に出さない） |
| 英字の名前 | 控え＝`checkpoint`、欄を読む関数＝`PASTA.field`、変数の係＝`slot_vars`、足す口＝`PLAY.on_line_start` |
| 表の記法の端 | キーの変数の値が数の時も、数 → 文字列の順に引く。`＾１番` の「番」は字として出る。動的な参照（`＠＄一覧＾１`）とト書きの対象の変数にも付けられる |
| 「控える」の言い換えの範囲 | 仮置きの意味の所だけを直す。覚えておくだけの意味の「控える」は触らない |

## 実装で確かめたこと

- 鳴っている曲と同じ `\![sound,loop,…]` を打つと、SSP の実機では頭から鳴り直す。pasta は確定した値と同じ指示を出さず（`shiori/cue_render.lua` の `same_value`）、柱も戻り方も曲を `force` で積まないので、1 本目が同じ曲を打ち直すことは無い。`scene-stage-attributes` への申し送りは要らない（research.md）。
