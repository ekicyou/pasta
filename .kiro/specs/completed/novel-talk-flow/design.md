# 設計: novel-talk-flow（ノベルの走り方）

## 申し送り（hello-novel-sample より、2026-12-11）

`hello-novel-sample` で、開発者の決定により次の所を改めた。下の本文は当時の記録として残す。振る舞いの全体は `requirements.md` 冒頭の同じ名前の節、今の仕組みはマニュアル `internals/talk-output.md`「区切りと枠」と `lua/shiori-events.md`「1 行ずつの走り方のイベント」が正。

- **Requirements Traceability の 7.7 の行**: 同じローカルを頭から走らせない。待っている 1 本がどのローカルシーンの行でも、`PLAY.event_scene` は今のシーンのローカルのイベントを選ばず、押下は進めるになる。
- **Traceability の 9.4 の行・PLAY の `PlayWait.next_ms`（「決め直さない」）・FRAME の末尾の表の「出し直し」の行（「もとと同じ種類の末尾」）**: 出し直しと演劇再開は、今のモードで待ち方を決め直す（既読スキップ入なら形 `read_skip`、オートなら時間付き、1 本自身の `！クリック待ち` が先。設定の 1 本はクリック待ち）。組み直しの元は `FRAME.again_unit` 1 つ。戻る時の 1 本目を待つ間の演劇再開は形 `return` で組み直す。
- **Traceability の 13.3 の行**: 選択肢の 1 本では既読スキップモードを切にしない。切にするのは未読の演劇の `click` の 1 本だけ。出し直しと演劇再開で組み直した演劇の `click` の 1 本は既読に数え、切にしない。
- **Traceability の 13.5 の行・PLAY_EVENT の `observe` の行**: 設定の走り方の間と、演劇で待つ 1 本の無い間の入力では切にしない。
- **「読み込みで消す」と書いた所（This Spec Owns・Traceability の 13.1・PLAY の続く物・PLAY_EVENT・Logical Data Model・B-2）**: 読み込みで `切` を入れる。クリック待ちモード・クリック待ち時間も、無ければ既定値（`クリック`・`3000`）を入れる。`pasta_check validate` はこれらを値の在る変数として扱う。
- **Traceability の 12.1 の行・FRAME の末尾の表の「時間付き」の行**: シーンの最後のアクション行の 1 本（枠の `last`）は、時間付きなら `\_w[ミリ秒]\![raise,OnPlayNext,ID]` で終わる。
- **Traceability の 6.1・6.3 の行**: `merge_consecutive_talks` が、前の台詞に開いたままのパラレルの印を、連結の前に単語の終わりで閉じる（`\![parallel,0]` を足す）。`FRAME.strip_parallel` が続く台詞を巻き込まなくなった。
- **区切り（`PLAY.line` の切り方）**: `GLOBAL.close_ghost` の `\-` に印 `close` を付け、`last_content` はその生の字も中身に数える。ほかのアクター無しの生の字は今までどおり次の 1 本へ回る。

## Overview

**目的**: pasta でノベルゲームを書く作者が、台詞だけを書けば、SSP で 1 行ずつ読み進められるようにする。柱 `＆再生モード`（仮。トーク・演劇・設定）で走り方を決める。演劇と設定の間は、アクション行ごとにさくらスクリプトを 1 本返して待つ。読み手が進めたら、次の 1 本を返す。

**使う人**: ノベルを書くゴースト作者と、その演劇を SSP で読む人。後に入る spec（`novel-checkpoint-rollback`・`novel-backlog-rollback`・`novel-areka-output`）の作者は、この spec の状態を読み、口に登録する。

**変わる所**: 今はシーンを 1 回で走らせて 1 本を返す。演劇と設定の間だけ、チェイントークと同じ止まり方で、アクション行の後ろで止まる。トークの走り方の出力は 1 バイトも変えない。

```pasta
＆再生モード：演劇

＊第一章
    さくら：むかしむかし。
    うにゅう：ほう。
    ＞エンディング
```

| 回 | 届くイベント | 返す 1 本 |
| -- | ------------ | --------- |
| 1 | 第一章へ着いたイベント | `\p[0]むかしむかし。\x\![raise,OnPlayNext,7]` |
| 2 | `OnPlayNext`（Reference0＝7） | `\p[1]ほう。\x\![raise,OnPlayNext,8]` |

### Goals

- 柱 `＆再生モード` の 3 つの走り方と、値の検査（読み込みと `pasta_check validate`）。
- 区切り・枠・続きのイベント・分岐・進める・出し直し・門・設定の走り方と演劇中断・クリック待ちモード・既読スキップモード・既読を、SSP の形で動かす。
- ト書き `！時間で次へ` を `！クリック待ち` に改名し、引数を省けるようにする（12.9・12.10）。
- 言葉と作者が書く名前は、用語表（`.kiro/steering/novel-terms.md`。2026-12-08 に決めた）に従う。
- 状態を `STORE.play` に 1 つ持ち、後の spec が登録する口を置く。
- トークの走り方の出力を変えない（特性化テストで先に固める）。

### Non-Goals

- areka だけへ出す形（`novel-areka-output`）。
- 目印・控え・頭出しの判定・巻き戻し・保存と読込（`novel-checkpoint-rollback`・`novel-backlog-rollback`）。この spec は口を置くだけ。
- 文法とパーサーの変更。継続行の印は生成の 1 引数で足りる。
- 話者の名前（仮定 A-12）。見本のゴーストとノベルの手引きの章（`hello-novel-sample`）。
- `pasta.toml` の設定の表（走り方は柱で書く。仮定 A-7）。

## Boundary Commitments

### This Spec Owns

- 柱 `＆再生モード`（英字の名前 `play_mode`）の意味と値の検査。
- 区切りの決まり（1 本の範囲）と、1 本の枠（頭・末尾・待っている物・ID）の SSP の形。
- 続きのイベント `OnPlayNext` の既定の受け口・進める・出し直し・入力で既読スキップモードを切にする所。
- 演劇と設定の間のイベントのシーンの探し方（今のシーンのローカル → 走り方で絞ったグローバル）。
- 状態 `STORE.play`（走り方・今のシーン・N 行目・待っている 1 本・演劇中断で取っておいた演劇・ID の通し番号）。
- 保存する値: `save["クリック待ちモード"]`（値）・`save["クリック待ち時間"]`（オートの時間）・`save.pasta_read`（既読）。保存しない値: `save["既読スキップモード"]`（読み込みで消す）。
- 組み込みの呼び出し `演劇再開`／`stage_resume`・`クリック待ちモード`／`click_wait_mode`・`既読スキップモード`／`read_skip_mode`（2026-12-08 の用語表で決めた。B-3）。
- ト書き `！クリック待ち`（`！時間で次へ` からの改名。引数は 0 個か 1 個）。
- 後の spec への口: `FRAME.define_form`・`FRAME.on_head`・`FRAME.return_script`・`PLAY.on_seek`・`PLAY.on_stage_start`・`PLAY.mode_for_restore`・`STORE.play` を読むこと。

### Out of Boundary

- areka の命令（`\![play,next,…]`・`\![play,fastmode,…]`・`\![parallel,1]` など）。差し替えの口に `novel-areka-output` が登録する。
- 目印の中身・控え・頭出しかどうかの判定・戻る時の 1 本の中身。口に後の spec が登録する。
- 柱を打つ仕組み・ト書きの仕組み・別名表・ベースウェアの判定（`scene-stage-attributes`・`cue-command-runtime`）。この spec は使うだけ（ト書きの名前 1 つの改名だけを持つ）。
- 選択肢の振り分け（`choice-condition-timeout` の `pasta/choice_route.lua`）。呼ぶだけで変えない。
- `pasta_sample_ghost`・`hello-novel-sample`・リリースの席（`release.yml`・`release.ps1`・`.claude/skills/release/`）。
- 文字の速度・バックログの一覧（ベースウェアの機能）。

### Allowed Dependencies

- Lua: `pasta.pillar`（着いた時の知らせ・`collect`・`apply`・`settle`）、`pasta.cue`（`push_actor_state`・`snapshot_actor`・`restore_actor`・`！クリック待ち` の印）、`pasta.cue_state`（`returned`）、`pasta.scene`、`pasta.store`、`pasta.save`、`pasta.failure`、`pasta.choice_route`、`pasta.shiori.event.*`（`register`・`virtual_dispatcher`・`init` の `drive`）。
- Rust: `pasta_core::scene_types`（`last_decl`）、`pasta_lua::search::context`（`search_scene_by` と条件の述語）、`pasta_lua::sakura_script`、`pasta_lua::code_gen`、`pasta_check::validate`。
- 向き: 新しいモジュール（`play.lua`・`play_frame.lua`・`event/play.lua`）が既存のモジュールを呼ぶ。既存のモジュールは入口の数行で新しいモジュールを呼ぶだけ。循環は遅延の `require` で切る（`event/init.lua` と同じやり方）。
- 新しい外部の依存は足さない。

### Revalidation Triggers

- `STORE.play` の欄の形・`wait` の種類・ID の書式が変わる（後の 3 つの spec が読む）。
- 口（`define_form`・`on_head`・`on_seek`・`return_script`・`on_stage_start`）の引数か呼ぶ時が変わる。
- 柱の着いた時の知らせ（仮・確定・取り消し）の呼ばれ方か、`PILLAR.settle` の差し込みの決まりが変わる。
- `talk_to_script` の引数・`SEARCH:search_scene`／`search_scene_exact` の引数が変わる。
- `EVENT.drive` の続きの置き換え（`set_co_scene`）か、チェイントーク中断の決まりが変わる。
- 生成が `act:line(true)` を出さなくなる。

## Architecture

### Existing Architecture Analysis

- 1 回のイベントは `EVENT.fire` → 鎖のハンドラ → `REG` の値 → `EVENT.no_entry`（`SCENE.co_exec`）の順で、シーンのコルーチンを作る。`EVENT.drive` が `resume_until_valid` で出力まで走らせる。
- チェイントークは `act:yield()` が `coroutine.yield(self:build())` で止まり、`STORE.co_scene` が続きを 1 つ持つ。次の要求で同じコルーチンを再開する。再開した後も、シーンの act は前と同じ表である。
- 組み立ては `SHIORI_ACT_IMPL.build`（`pasta/shiori/act.lua`）が `BUILDER.build` を呼び、`CUE.finish_built` と `PILLAR.stage` で出口の確定を控える。要求の出口（`entry.lua`）で `PILLAR.commit_returned` などが確定か取り消しにする。
- 柱の着地は `init_scene` の中で、深さ 0 のときだけ控えられる。受け手には仮が同期で、確定と取り消しが出口で届く。
- 区切りの仕組みも、行ごとに止まる仕組みも、今は無い。生成は、アクション行にも継続行にも同じ `act:line()` を出す。

### Architecture Pattern & Boundary Map

採る型: **既存の止まり方（チェイントーク）の上に、新しいモジュール 3 つを足す**。区切りは 1 つの関数（次のアクション行の頭で、前の 1 本を切る）に集める。確定は「控えて出口で確定」の型（`CHOICE_TIMEOUT.stage`／`commit_returned`）に合わせる。

```mermaid
graph TB
    Fire[EVENT fire] --> Observe[PLAY_EVENT observe]
    Fire --> Handlers[REG and chain]
    Handlers --> NoEntry[EVENT no_entry]
    NoEntry --> CoExec[SCENE co_exec]
    CoExec --> EventScene[PLAY event_scene]
    EventScene --> Search[Rust search with staged filter]
    Handlers --> OnPlayNext[PLAY_EVENT OnPlayNext]
    Fire --> Drive[EVENT drive]
    Drive --> Scene[scene coroutine]
    Scene --> Line[act line]
    Line --> Split[PLAY line and split]
    Scene --> Wrap[SCENE wrap]
    Wrap --> Finish[PLAY finish]
    Split --> Build[SHIORI act build]
    Finish --> Build
    Build --> FrameOpen[FRAME open]
    Build --> Builder[sakura builder]
    Builder --> Talk[Rust talk_to_script]
    Build --> FrameClose[FRAME close]
    FrameClose --> Stage[PLAY stage]
    Exit[entry request exit] --> Commit[PLAY commit_returned]
    Commit --> Store[STORE play]
    Pillar[PILLAR on_arrive] --> Arrive[PLAY on_mode_arrive]
    Dispatcher[virtual dispatcher] --> Gate[PLAY stepping_now]
    Second[OnSecondChange] --> Reshow[PLAY_EVENT reshow]
```

持ち場:

| モジュール | 持つ物 | 持たない物 |
| ---------- | ------ | ---------- |
| `pasta/play.lua`（PLAY） | 状態の読み書き・走り方の受け取り・区切り・シーンの終わり・イベントのシーンの探し方・控えと確定・口（`on_seek`・`on_stage_start`） | さくらスクリプトの字の組み立て |
| `pasta/play_frame.lua`（FRAME） | 枠の種類と形・頭と末尾の字・パラレルの印の読み取り・出し直しと戻る時の 1 本・口（`define_form`・`on_head`） | 状態の確定・コルーチン |
| `pasta/shiori/event/play.lua`（PLAY_EVENT） | `OnPlayNext` の既定・進める・入力で既読スキップモードを切にする所・出し直しの受け口・組み込みの呼び出し 3 組 | 区切りの決まり |

### Technology Stack

| 層 | 選んだ物 | この spec での役 | 備考 |
| -- | -------- | ---------------- | ---- |
| 実行（Lua） | LuaJIT 2.1（mlua） | 区切り・枠・状態・イベント | `coroutine.close` は無い。捨てる続きは参照を外す |
| 実行（Rust） | `pasta_lua` | 検索の絞り・自動の待ちを止める引数 | 既存の関数に省ける引数を足す |
| 生成 | `pasta_lua::code_gen` | 継続行の印 `act:line(true)` | 文法は変えない |
| 検査 | `pasta_core`・`pasta_check` | 再生モードの値の誤り・組み込みの名前 | 読み込みと同じ判定（一致テスト） |
| 文書 | mdBook（`book/`） | 柱・イベントの既定・出力の組み立て | スキル references は生成 |

## File Structure Plan

### Directory Structure

```
crates/pasta_lua/pasta_scripts/pasta/
├── play.lua                    # 新: PLAY。状態・走り方・区切り・探し方・控えと確定・口
├── play_frame.lua              # 新: FRAME。枠の種類と形・パラレルの印・出し直し・戻る時の 1 本
└── shiori/event/
    └── play.lua                # 新: PLAY_EVENT。OnPlayNext・進める・observe・出し直し・組み込み 3 組
crates/pasta_lua/tests/
├── lua_specs/
│   ├── talk_output_characterization_test.lua   # 新: トークの出力の特性化（最初に置く）
│   ├── play_split_test.lua     # 新: 区切り・シーンの終わり・柱と印の持ち越し
│   ├── play_frame_test.lua     # 新: 枠の形・ID・時間・設定・既読スキップ・パラレルの印
│   └── play_event_test.lua     # 新: 続き・進める・探し方・出し直し・設定・門
└── novel_talk_flow_e2e_test.rs # 新: 辞書から SHIORI の応答までの端から端
```

### Modified Files

| ファイル | 足す物（入口の数行） |
| -------- | -------------------- |
| `crates/pasta_lua/pasta_scripts/pasta/act.lua` | `ACT_IMPL.line(self, continued)` の頭で `PLAY.line(self, continued)`。`ACT_IMPL.yield` の頭で、区切る act なら何もしない。`require` 1 行 |
| `crates/pasta_lua/pasta_scripts/pasta/shiori/sakura_builder.lua` | 設定 `config.no_wait` を `talk_to_script` の 5 つ目の引数へ渡す数行 |
| `crates/pasta_lua/pasta_scripts/pasta/scene.lua` | `SCENE.wrap` の最後を `PLAY.finish(act)` に。`SCENE.co_exec` の頭に区切りの間の枝。`SCENE.search` の 5 つ目の引数 `staged`。`SCENE.co_exec_event_exact(act, name, local_name)` を足す |
| `crates/pasta_lua/pasta_scripts/pasta/pillar.lua` | `PILLAR.cut(act, at)`・`PILLAR.rejoin(act, cut, buf, offset)` |
| `crates/pasta_lua/pasta_scripts/pasta/cue.lua` | ト書きの表の `["時間で次へ"]` を `["クリック待ち"]` にし、引数を省ける形（`kind = "millis_opt"`。0 個か 1 個）にする。印の分岐の名前を直し、`cue_marks.next_ms_at = #act.token + 1` を 1 行、引数が無ければ `cue_marks.click_only = true` を 1 行 |
| `crates/pasta_lua/pasta_scripts/pasta/store.lua` | `STORE.play` の欄と、リセットで初めに戻す行 |
| `crates/pasta_lua/pasta_scripts/pasta/shiori/act.lua` | `build` の中で `FRAME.open`（`BUILDER.build` の前）と `FRAME.close`（`CUE.finish_built` の後・`PILLAR.stage` の前）。割り込みの印と素のトークンの差し替え。注釈の `時間で次へ` を `クリック待ち` に |
| `crates/pasta_lua/pasta_scripts/pasta/shiori/event/init.lua` | `require`。`EVENT.fire` の頭で `PLAY_EVENT.observe(req)`。`no_entry` を `SCENE.co_exec(...) or PLAY_EVENT.advance(act)` に。`drive` で `PLAY.drive(target)`・失敗で `PLAY.abort(scene_act)`・最後に `PLAY.after_drive(scene_act)`。`run_interrupt_scene` に印を付け、印と素のトークンも返す。区切りの間は、その探し方を `SCENE.co_exec_event_exact` に替え、選ばれた中断のコルーチンを続きに置く |
| `crates/pasta_lua/pasta_scripts/pasta/shiori/event/mouse.lua` | 近道と 9 段目を `SCENE.co_exec_event_exact`・`SCENE.co_exec` に（`OnMouseClick` の既定は無いので、進めるは `EVENT.no_entry` から） |
| `crates/pasta_lua/pasta_scripts/pasta/shiori/event/second_change.lua` | `dispatcher.dispatch` の後に `PLAY_EVENT.reshow(act)` |
| `crates/pasta_lua/pasta_scripts/pasta/shiori/event/virtual_dispatcher.lua` | 門の条件に `PLAY.stepping_now()` を足す（雑談・時報・続き・スリープ明けの予約） |
| `crates/pasta_lua/pasta_scripts/pasta/shiori/entry.lua` | `PILLAR.commit_returned` の後に `PLAY.commit_returned(req, response)` |
| `crates/pasta_core/src/registry/scene_types.rs` | `PLAY_MODE_KEYS`・`PLAY_MODE_VALUES`・`scene_play_mode(attrs)` |
| `crates/pasta_core/src/registry/cue_alias.rs` | `KNOWN_CUES` の `時間で次へ` を `クリック待ち` に。引数の決まりを `ArgRule::MillisOpt`（0 個か 1 個）にする。テスト（名前の並びの表・`test_millis`）を直す |
| `crates/pasta_lua/src/code_gen/element_gen.rs` | 継続行の印を `act:line(true)` に |
| `crates/pasta_lua/src/code_gen/scope_gen.rs`・`crates/pasta_lua/src/error.rs` | `append_set_scene_attrs` に再生モードの値の検査。`TranspileError::invalid_play_mode` |
| `crates/pasta_lua/src/search/context.rs` | `search_scene`・`search_scene_exact` の省ける引数 `staged`（グローバルの検索の述語に重ねる） |
| `crates/pasta_lua/src/sakura_script/mod.rs` | `talk_to_script` の 5 つ目の省ける表 `{ no_wait = true }` |
| `crates/pasta_check/src/validate/report.rs`・`transpile_rules.rs`・`builtins.rs` | `FindingKind::TranspileInvalidPlayMode`（`transpile-invalid-play-mode`。誤り）・`FindingKind::SceneShadowsBuiltin`（`scene-shadows-builtin`。注意。組み込みの名前と同じ名前か、組み込みの名前を頭に持つシーンを知らせる。今ある組み込みも含めて `GLOBAL_NAMES` 全部で見る。16.7）・`GLOBAL_NAMES` を 16 から 22 へ（`演劇再開`・`stage_resume`・`クリック待ちモード`・`click_wait_mode`・`既読スキップモード`・`read_skip_mode` の 6 つ） |
| `crates/pasta_check/tests/validate_parity_test.rs` | 再生モードの値の誤りの一致。ト書きの例の `！時間で次へ（3000）`・`！時間で次へ` を `！クリック待ち` に |
| 生成の期待（継続行を含む入力） | `act:line(true)` の期待: `crates/pasta_lua/src/code_gen/` の `element_gen_tests.rs`・`scope_gen_tests.rs`、insta のスナップショット（`r7_1_off_path__*` ほか、継続行を含む物）、`tests/fixtures/sample.expected.lua`・`sample.generated.lua`、`tests/transpiler/cue_command_codegen_test.rs`、`tests/choice_condition_timeout_e2e_test.rs` |
| `crates/pasta_lua/tests/lua_specs/cue_test.lua` | `cue_marks` を表ごと比べる期待（391 行）に `next_ms_at` を足す。`時間で次へ` の 3 か所を `クリック待ち` に |
| `crates/pasta_lua/tests/lua_specs/cue_builder_test.lua`・`pillar_test.lua` | `時間で次へ` を `クリック待ち` に（`cue_builder_test.lua` 3 か所・`pillar_test.lua` の柱の例 3 か所） |
| `book/src/grammar/block-structure.md` | 柱の節に `＆再生モード`。場面の名前の前方一致に 1 行。ト書きの表の `時間で次へ` を `クリック待ち`（引数は 0 個か 1 個）に |
| `book/src/lua/shiori-events.md` | `OnPlayNext`・進める・出し直し・門の既定。`REG` のハンドラが絞り込みの外であること。`＊OnClose` の書き方 |
| `book/src/internals/talk-output.md` | 区切りと枠・既読スキップ・既読。`時間で次へ` の 2 か所を `クリック待ち` に |
| `book/src/internals/internal-modules.md` | `cue_marks` の説明の `！時間で次へ` を `！クリック待ち` に |
| `book/src/lua/script-api.md` | 組み込みの呼び出し 3 組と、読める変数 |
| `book/src/debug/validate.md` | 新しい誤り `transpile-invalid-play-mode` と注意 `scene-shadows-builtin` |
| スキル references | `book/tools/gen-skill-refs.mjs` で再生成 |

## System Flows

### 区切りと続き（演劇のクリック待ち）

```mermaid
sequenceDiagram
    participant SSP
    participant Fire as EVENT fire
    participant Co as scene coroutine
    participant Play as PLAY
    participant Frame as FRAME
    participant Exit as request exit
    SSP->>Fire: event
    Fire->>Co: drive first resume
    Co->>Play: init_scene arrival temp notice sets mode
    Co->>Play: act line for line 1
    Co->>Play: act line for line 2
    Play->>Frame: build head unit as click
    Frame-->>Play: script with tail and new ID
    Play-->>Fire: yield script
    Fire-->>Exit: response
    Exit->>Play: commit_returned sets wait and mode
    SSP->>Fire: OnPlayNext with same ID
    Fire->>Play: clear wait
    Fire->>Co: resume from line 2
```

- 区切りは「次のアクション行の頭」で、前の 1 本を「最後の中身のトークン」まで切る。後ろのト書き・柱・スポットは次の 1 本へ持ち越す（3.3・3.4）。
- 継続行の頭（`act:line(true)`）では区切らない。
- 頭の 1 本の走り方がトークなら区切らずに積み続ける（3.9）。

### イベントのシーンの探し方（演劇と設定の間）

```mermaid
graph TB
    Start[event name] --> Mode{stepping now}
    Mode -->|no| Today[find_handler as today]
    Mode -->|yes| Local[local scenes of current global]
    Local -->|found| Run[wrap and run]
    Local -->|none| Global[global scenes filtered by play mode]
    Global -->|found| Run
    Global -->|none| Advance[advance]
```

- 選択肢と時間切れの飛び先・おすすめメニューの項目・開発の操作は、この図を通らない（7.4・7.11）。

### 設定の走り方・演劇中断・演劇再開

```mermaid
sequenceDiagram
    participant SSP
    participant Play as PLAY
    participant Set as settings scene
    participant Held as held stage coroutine
    SSP->>Play: button event arrives at settings scene
    Play->>Play: temp notice stages hold
    Set-->>SSP: settings line with tail
    Play->>Play: commit holds stage co wait here actors
    SSP->>Set: OnPlayNext
    Set->>Play: stage_resume
    Play->>Play: flush pending settings unit
    Play-->>SSP: reshow of held wait unit with new ID
    Play->>Held: after_drive puts held co back
    SSP->>Held: OnPlayNext resumes held stage
```

## Requirements Traceability

| 要件 | 要約 | 持つ部品 | 口・流れ |
| ---- | ---- | -------- | -------- |
| 1.1 | 3 つの値を走り方として読む | PLAY・`scene_types` | `PLAY.on_mode_arrive`・`PLAY_MODE_VALUES` |
| 1.2 | 着いたと確定した時に階層の値にする | PLAY | 仮で act に置き、出口の `PLAY.commit_returned` で `STORE.play.mode` |
| 1.3 | 値が無ければ前を続ける | PLAY | `on_mode_arrive` は値が無いと act の走り方を変えない |
| 1.4 | 途中で変えない・途中の `＞` で変えない | PLAY・PILLAR | 仮は深さ 0 の着地だけに来る |
| 1.5 | 1 本を返さないイベントは数えない | PLAY | 確定はアクション行を持つ 1 本の枠からだけ |
| 1.6 | 最後に `＞` が無ければ走り方を変えずに待つ | PLAY | `PLAY.finish` は走り方を変えない |
| 1.7 | 起動はトーク | `store.lua` | `STORE.play.mode = "トーク"` |
| 1.8 | 誤った値で読み込みを止める | `scope_gen.rs`・`error.rs` | `TranspileError::invalid_play_mode` |
| 1.9 | `pasta_check validate` も報告する | `pasta_check` | `TranspileInvalidPlayMode` |
| 1.10 | 読込と巻き戻しで値が無ければ演劇 | PLAY | `PLAY.mode_for_restore(declared)` |
| 2.1 | トークの出力を変えない | FRAME・特性化テスト | トークの枠は字を足さない |
| 2.2 | トークの探し方・時報・チェイントーク・中断・近道は今のまま | `scene.lua`・`mouse.lua` | 区切りの間の枝はトークで通らない |
| 2.3 | 柱を書かない辞書は今のまま | 特性化テスト | 同上 |
| 3.1 | アクション行（と継続行）の末尾までで 1 本 | PLAY | `PLAY.line`・切る所は最後の中身のトークン |
| 3.2 | 字の無いアクション行も 1 本 | PLAY | アクション行の頭で数える（字は見ない） |
| 3.3 | ト書き・柱・アクター指定行は直後の 1 本へ | PLAY・PILLAR | 後ろを持ち越す・`PILLAR.cut`／`rejoin` |
| 3.4 | 継続行の前のト書きも同じ 1 本 | PLAY・`element_gen.rs` | `act:line(true)` では区切らない |
| 3.5 | 選択肢と `！select` は直前の 1 本へ | PLAY | `choice`・`choice_timeout` は中身のトークン |
| 3.6 | 後ろにアクション行の無い残りは待たない 1 本 | PLAY | `PLAY.finish` |
| 3.7 | 止まった所の次から再開 | PLAY | `coroutine.yield` でチェイントークと同じ |
| 3.8 | N 行目は着いたシーンの頭から走ったアクション行の数 | PLAY | `act._play_line`（深さ 0 の着地で 0 に戻し、継続行でないアクション行の頭ごとに 1 進める。パラレルの印でつないだ 1 本は最初の行の番号） |
| 3.9 | トークの字は最初の演劇の 1 本へ | PLAY | 頭の 1 本がトークなら区切らない |
| 3.10 | 作者の `\x` を区切りにしない | PLAY | 字を見ない |
| 4.1 | クリック待ちの末尾 `\x\![raise,OnPlayNext,ID]` | FRAME | 形 `tail` の既定 |
| 4.2 | 選択肢待ちは末尾を付けない | FRAME | 種類 `choice` |
| 4.3 | 待たない 1 本は末尾を付けない | FRAME | 種類 `none` |
| 4.4 | 設定は `\__v[disable]` の区間 | FRAME | 設定の頭 |
| 4.5 | 行末の待ちは末尾の `\x` より前 | FRAME | `\e` の手前へ差し込む |
| 4.6 | 1 本の中に `\x` を入れない | FRAME | 末尾にだけ置く |
| 4.7 | ID は起動の中で 1 本ごとに異なる | PLAY | `PLAY.next_id()`（`STORE.play.seq`） |
| 5.1 | ID が合えば再開 | PLAY_EVENT | `REG.OnPlayNext` |
| 5.2 | ID が違えば捨てる | PLAY_EVENT | 同上（nil を返す） |
| 5.3 | 待っていなければ何も返さない | PLAY_EVENT | 同上 |
| 5.4 | 選択肢待ちでは進めない | PLAY_EVENT | 種類 `choice` は受けない |
| 5.5 | 作者が書かなくても受ける | PLAY_EVENT | `REG.OnPlayNext = REG.OnPlayNext or …` |
| 6.1 | パラレルの印の行の末尾で区切らない | PLAY・FRAME | `FRAME.has_parallel` |
| 6.2 | SSP の形で印を出さない | FRAME | `FRAME.strip_parallel(tokens, false)` |
| 6.3 | 既読スキップと出し直しは最後の表情だけ | FRAME | `FRAME.strip_parallel(tokens, true)` |
| 6.4 | 後ろにアクション行が無ければ待たない 1 本 | PLAY | `PLAY.finish` |
| 7.1 | 今のシーンのローカルを先に | PLAY | `PLAY.event_scene` |
| 7.2 | グローバルは演劇か設定だけに絞る | PLAY・`context.rs` | `staged` の述語 |
| 7.3 | 全部の道に同じ決まり | `scene.lua`・`mouse.lua`・門 | `co_exec` の枝・`co_exec_event_exact`・門で走らない道 |
| 7.4 | 選択肢と時間切れは絞りの外 | `choice_route.lua`（変えない） | 呼ぶだけ |
| 7.5 | `OnMouseClick` の Reference4 を条件で | PLAY | 1 と 2 の順の探し方に条件を渡す |
| 7.6 | アクション行の 1 本を返せば今のシーンにする | PLAY・`shiori/act.lua` | `_spoke` を `frame.action` で決める・確定で `here` |
| 7.7 | 同じローカルは頭から | PLAY | イベントごとに新しいコルーチン |
| 7.8 | 呼んだ先が待つ間も呼んだ側のローカル | PLAY | `here` は深さ 0 の着地だけで変わる |
| 7.9 | 選択肢の振り分けと待ちを消す | PLAY_EVENT | `observe` が選択肢の待ちを消す |
| 7.10 | 続きは 1 つ | `event/init.lua`（変えない） | `STORE.co_scene` |
| 7.11 | おすすめと開発の操作は絞りの外 | `scene.lua`（変えない） | `co_exec_exact` のまま |
| 7.12 | `REG` のハンドラは今のまま | `event/init.lua`（変えない） | 絞りはシーンの探し方だけ |
| 7.13 | `＊OnClose` に例外を作らない | PLAY | 同じ探し方 |
| 8.1 | 拾わなかった左クリックで進める | PLAY_EVENT | `PLAY_EVENT.advance` |
| 8.2 | 選択肢待ちでは進めない | PLAY_EVENT | 同上 |
| 8.3 | 拾ったシーンが出さなければ待たせる | `event/init.lua`・PLAY | 台詞の無い割り込みは続きを残す・待ちは消さない |
| 8.4 | Enter とスペースで進める | PLAY_EVENT | `advance` のキーの判定 |
| 8.5 | ほかのキーは何も返さない | PLAY_EVENT | 同上 |
| 8.6 | トークでは今のまま | PLAY_EVENT | `advance` はトークで nil |
| 9.1 | Status に talking も choosing も無ければ出し直す | PLAY_EVENT | `PLAY_EVENT.reshow` |
| 9.2 | 続きを進めず、変数と位置を戻さない | FRAME | 新しい act で組むだけ |
| 9.3 | 全部書き・一度に・瞬間の命令なし・バックログなし | FRAME | `FRAME.reshow` |
| 9.4 | もとと同じ待ちの末尾 | FRAME | 待ちの種類を写す |
| 9.5 | `OnBalloonBreak` を受けない | PLAY_EVENT | 受け口を作らない |
| 10.1 | 時報・雑談・続きのタイマーを止める | `virtual_dispatcher.lua` | `PLAY.stepping_now()` |
| 10.2 | スリープ明けの予約も止める | `virtual_dispatcher.lua` | 同上 |
| 10.3 | トークへ確定で時計を決め直す | PLAY | `commit_returned` が `restart_timers` |
| 10.4 | `＞自動トーク再開` は門を開けない | `virtual_dispatcher.lua` | 門は走り方を先に見る |
| 10.5 | `＞yield` は何もしない | `act.lua` | `ACT_IMPL.yield` の入口 |
| 11.1 | 設定へ着いたら演劇中断（取っておく） | PLAY | 仮で控え、確定で `STORE.play.held` |
| 11.2 | 今のシーンを設定のシーンに | PLAY | 確定で `here` |
| 11.3 | 設定を記録しない | PLAY・FRAME | 目印の口を呼ばない・既読にしない・頭出しを聞かない |
| 11.4 | `＞演劇再開` で変数は戻さず、待っていた 1 本の時点の画面と音で出し直す・走り方を戻す | PLAY_EVENT・PLAY | `GLOBAL.stage_resume`・確定で外見と残る命令を戻す（B-1） |
| 11.5 | 進めたら演劇の続き | PLAY | `PLAY.after_drive` が続きを戻す |
| 11.6 | 演劇が待っていなければ前の走り方へ | PLAY | `held.wait` が無い時 |
| 11.7 | 最後の `＞` で抜けたら取っておいた演劇を捨てる | PLAY | 確定で設定以外になれば捨てる |
| 11.8 | `＞` で設定へ入ったら演劇中断にしない | PLAY | 最初の着地だけを控える |
| 11.9 | 設定の画面と音を演劇に入れない | PLAY・FRAME | 外見と残る命令の写しで全部書く |
| 11.10 | `＞自動トーク停止` と同じ作り | PLAY_EVENT | `GLOBAL` の関数 |
| 12.1 | `！クリック待ち（ミリ秒）` の SSP の形 | FRAME | 形 `tail` の時間付き |
| 12.2 | クリック待ちモードがオートなら同じ形 | FRAME | `save["クリック待ちモード"]`・`save["クリック待ち時間"]` |
| 12.3 | `！クリック待ち` の時間が勝つ | FRAME | 印を先に見る |
| 12.4 | 選択肢と待たない 1 本には付けない | FRAME | 種類で分ける |
| 12.5 | クリック待ちモードの値と時間を覚える | PLAY_EVENT | `save["クリック待ちモード"]`・`save["クリック待ち時間"]` |
| 12.6 | モードの呼び出しと読む変数・全スロット共通 | PLAY_EVENT | `GLOBAL.click_wait_mode`・`＄＊クリック待ちモード`・`＄＊クリック待ち時間`（B-10） |
| 12.7 | 割り込みは中断の印を使う | `event/init.lua`・`shiori/act.lua` | `run_interrupt_scene` の 2 つ目の値 |
| 12.8 | トークでタグを出さない | FRAME | トークの枠は字を足さない |
| 12.9 | 引数の無い `！クリック待ち` はオートでも押されるまで待つ | FRAME・`cue.lua` | `cue_marks.click_only` を時間より先に見る |
| 12.10 | `！時間で次へ` を `！クリック待ち` に改名・引数は 0 個か 1 個 | `cue_alias.rs`・`cue.lua` | `KNOWN_CUES`・`ArgRule::MillisOpt`・テストとマニュアル |
| 13.1 | 既読スキップモードの値・呼び出し・読む変数・保存しない | PLAY_EVENT | `GLOBAL.read_skip_mode`・`save["既読スキップモード"]`（読み込みで消す） |
| 13.2 | 既読スキップの SSP の形 | FRAME・`sakura_script/mod.rs` | 形 `read_skip`・`no_wait` |
| 13.3 | 選択肢で既読スキップモードを切に | PLAY | 区切りで判定・確定で切にする |
| 13.4 | 未読で既読スキップモードを切に | PLAY | 同上 |
| 13.5 | 入力のイベントで切に | PLAY_EVENT | `observe` |
| 13.6 | 既読を覚える・判定は先 | PLAY | 区切りで判定・確定で印 |
| 13.7 | 既読は全スロット共通に残す | PLAY | `save.pasta_read` |
| 13.8 | 同名のシーンは同じ書いた名前 | PLAY | 書いた名前を鍵にする |
| 13.9 | 設定は既読スキップでも既読でもない | PLAY | 演劇だけに当てる |
| 14.1 | 状態を 1 つ持ち、読める | `store.lua` | `STORE.play` |
| 14.2 | 末尾・既読スキップ・進めるの形の口 | FRAME | `FRAME.define_form` |
| 14.3 | 登録が無ければ SSP の形 | FRAME | 既定の形 |
| 14.4 | 枠の頭の口・出し直しと既読スキップにも | FRAME | `FRAME.on_head` |
| 14.5 | 頭出しかを聞く口 | PLAY | `PLAY.on_seek` |
| 14.6 | 頭出しなら捨てて N 行目だけ進める | PLAY | 区切りで yield しない |
| 14.7 | 戻る時の 1 本目 | FRAME | `FRAME.return_script` |
| 14.8 | 演劇が始まった知らせ | PLAY | `PLAY.on_stage_start` |
| 14.9 | 後の spec を呼ばない | 全部 | 口だけを置く |
| 15.1 | 状態はメモリだけ | `store.lua` | `STORE.play` |
| 15.2 | 終了と切り替えで捨てる | `store.lua` | 実行環境ごと作り直す |
| 15.3 | エラーで待ちを捨てる | PLAY | `PLAY.abort` |
| 15.4 | 失敗は今の出口で | PLAY_EVENT | `FAILURE.report` |
| 15.5 | 選ばれて走るシーンは区切る・捨てる走りは区切らない | PLAY | `PLAY.drive` の印 |
| 16.1 | 組み込みを知っている名前に | `builtins.rs` | `GLOBAL_NAMES` |
| 16.2 | 一致テストを通る | `validate_parity_test.rs` | 再生モードの誤り |
| 16.7 | 組み込みとぶつかるシーン名を注意で知らせる | `pasta_check` | `SceneShadowsBuiltin`（設計の議題 3） |
| 16.3 | マニュアル | `book/src/…` | 5 ページ |
| 16.4 | スキル references を再生成 | `book/tools/gen-skill-refs.mjs` | 生成 |
| 16.5 | 見本とリリースの席を変えない | 持ち場 | Modified Files に入れない |
| 16.6 | 新しいモジュール・入口の数行 | 持ち場 | `play.lua`・`play_frame.lua` |

## Components and Interfaces

| 部品 | 層 | 役 | 要件 | 頼る物 | 口 |
| ---- | -- | -- | ---- | ------ | -- |
| PLAY | Lua 実行 | 状態・区切り・探し方・確定 | 1・3・6.4・7・11・13・14・15 | PILLAR（P0）・SCENE（P0）・STORE（P0）・FRAME（P0） | Service・State |
| FRAME | Lua 実行 | 枠の字・形・出し直し | 4・6・9・12.1〜12.4・12.7〜12.9・13.2・14.2〜14.4・14.7 | CUE（P0）・BUILDER（P0） | Service |
| PLAY_EVENT | SHIORI | 受け口・組み込み | 5・8・9・10・11.4・11.10・12.5・12.6・13.1・13.5 | PLAY（P0）・REG（P0）・GLOBAL（P1） | Event |
| 入口の数行 | 既存 | 新しいモジュールを呼ぶ | 2・3.4・7.3・10・12.7・15 | — | — |
| 検索の絞り | Rust | `staged` の述語 | 7.2・7.3 | `scene_types`（P0） | Service |
| 自動の待ちを止める | Rust | `no_wait` | 9.3・13.2 | — | Service |
| 値の検査 | Rust | 読み込みと `pasta_check` | 1.8・1.9・16.1・16.2 | `scene_types`（P0） | — |
| ト書きの改名 | Rust・Lua | `！クリック待ち` の名前と省ける引数 | 12.9・12.10 | `cue_alias`（P0）・CUE（P0） | — |

### Lua 実行

#### PLAY（`pasta/play.lua`）

| 欄 | 内容 |
| -- | ---- |
| 目的 | 走り方を受け取り、区切りを決め、出口で状態を確定する |
| 要件 | 1.1〜1.7・1.10・3.1〜3.10・6.1・6.4・7.1〜7.8・7.13・11.1〜11.9・13.3・13.4・13.6〜13.9・14.1・14.5・14.6・14.8・14.9・15.3・15.5 |

**責務と制約**

- 区切るのは、`PLAY.drive` で印を付けた act だけ（`EVENT.drive` が再開する act と、中断の act）。おすすめメニューを組む走り・鎖のハンドラが見送った act・Lua の関数から直に組み立てた時は、印が無いので区切らない（15.5）。
- act の走り方 `act._play_mode` は、仮の知らせで置く。印を付ける時の初めの値は `STORE.play.mode` である。
- `STORE.play` を書くのは `PLAY.commit_returned` と、待ちを使った受け口（その場で `wait` を消すだけ）と `PLAY.abort` だけ。
- 区切りの状態は列の表（`act.token`）に結ぶ。`get_property` が列を一時の表に替えている間は区切らない。

**頼る物**

- 内向き: `pasta.pillar`（`on_arrive`・`collect`・`cut`・`rejoin`・`apply`）（P0）、`pasta.scene`（`search`）（P0）、`pasta.store`（P0）、`pasta.save`（P0）、`pasta.cue`（`snapshot_actor`・`restore_actor`）（P0）、`pasta.play_frame`（P0）。
- 外向き: `pasta.shiori.event.virtual_dispatcher`（`restart_timers`。遅延の `require`）（P1）。

##### Service Interface

```lua
---@alias PlayMode "トーク"|"演劇"|"設定"
---@alias WaitKind "click"|"choice"

---@class PlayHere
---@field global string        グローバルシーンの登録名
---@field local_key string     ローカルの登録名（グローバル自身は "__start__"）
---@field scene_name string    書いた名前（既読の鍵）
---@field local_scene_name string|nil

---@class PlayWait
---@field id string            十進の文字列
---@field kind WaitKind
---@field raw table[]          素のトークン（パラレルの区間は縮めた物）
---@field next_ms integer|nil  その 1 本が末尾に使った時間（印の時間かオートの時間。引数の無い `！クリック待ち` と時間の無い待ちは nil）。出し直しは決め直さずこの値で組み、出し直しの確定でも引き継ぐ
---@field actors table         CUE.snapshot_actor() の写し
---@field cues table           その 1 本の時点の残る命令の写し（曲・環境音など。演劇再開で戻す）
---@field here PlayHere
---@field line integer       N 行目
---@field mode PlayMode

---@class PlayHeld           演劇中断で取っておいた演劇
---@field mode PlayMode        設定へ入る前の走り方
---@field co thread|nil        演劇中断で取っておいた続き（演劇が待っていた時だけ）
---@field wait PlayWait|nil
---@field here PlayHere|nil

local PLAY = {}

PLAY.MODE = { TALK = "トーク", STAGE = "演劇", SETTING = "設定" }

--- 区切る act に印を付ける（EVENT.drive と中断の act から）
---@param act table
function PLAY.drive(act) end

--- 区切る act で、走り方が演劇か設定か
---@param act table
---@return boolean
function PLAY.stepping(act) end

--- 確定した走り方が演劇か設定か（門と探し方が見る）
---@return boolean
function PLAY.stepping_now() end

--- 柱の着いた時の知らせの受け手（PILLAR.on_arrive に登録する）
---@param notice table PILLAR の知らせ（phase・global・local_key・scene_name・local_scene_name・act）
function PLAY.on_mode_arrive(notice) end

--- 行の頭（ACT_IMPL.line の頭から）。continued は継続行
---@param act table
---@param continued boolean|nil
function PLAY.line(act, continued) end

--- シーンの終わり（SCENE.wrap の最後）。組み立てた 1 本を返す
---@param act table
---@return string
function PLAY.finish(act) end

--- 待っている 1 本があれば今すぐ区切って返す（演劇再開の頭）
---@param act table
function PLAY.flush(act) end

--- 区切りの間のイベントのシーン。今のシーンのローカル → 絞ったグローバル
---@param act table
---@param name string
---@param how nil|"event"|"exact"
---@param local_name string|nil exact のときのローカルの書いた名前
---@return thread|nil
function PLAY.event_scene(act, name, how, local_name) end

--- 組み立てた 1 本を出口の確定まで控える（FRAME.close から）
---@param act table
---@param frame PlayFrame
---@param script string
function PLAY.stage(act, frame, script) end

--- 要求の出口で、控えた 1 本が応答に入っていれば状態を確定する
---@param req table
---@param response string|nil
function PLAY.commit_returned(req, response) end

--- EVENT.drive の最後。演劇再開なら続きを演劇へ戻す
---@param scene_act table|nil
function PLAY.after_drive(scene_act) end

--- 続きがエラーで止まった（待ちと控えを捨て、その act の枠を止める）
---@param scene_act table|nil
function PLAY.abort(scene_act) end

--- 次の ID
---@return string
function PLAY.next_id() end

--- 読込と巻き戻しの口: 階層に値が無ければ演劇
---@param declared PlayMode|nil
---@return PlayMode
function PLAY.mode_for_restore(declared) end

--- 頭出しの間かを聞く口（後の spec が登録する。真なら 1 本を捨てて先へ走る）
---@param fn fun(act: table, here: PlayHere, line: integer): boolean
function PLAY.on_seek(fn) end

--- 演劇が始まった知らせ（トークから演劇へ確定した時）
---@param fn fun(here: PlayHere)
function PLAY.on_stage_start(fn) end

return PLAY
```

- 事前の条件: `PLAY.line`・`PLAY.finish` はシーンのコルーチンの中で呼ばれる。
- 事後の条件: `PLAY.commit_returned` の後、`STORE.play.wait` は返した 1 本の待ちか nil である。
- 不変: `STORE.play.mode` がトークなら、`wait` と `held` は nil である。

**区切りの決まり（`PLAY.line`）**

1. 継続行（`continued`）か、区切らない act なら何もしない。
2. 前のアクション行の 1 本（`act._play_pending`）が在り、その持ち物の走り方（`_play_pending.mode`）が演劇か設定で、その行にパラレルの印が無ければ、切る。
3. 切る所 `k` は、列の最後の中身のトークン（`talk`・`sakura_script`・アクター付きの `raw_script`・`choice`・`choice_timeout`・`surface`・`wait`・`newline`・`clear`）の位置。`k` より後ろ（ト書き・スポット・柱の着地）は後ろの列へ移す。
4. 後ろの列の着地を `PILLAR.cut(act, k)` で外し、前の列を `act:build()` で組む。組んだ後に `PILLAR.rejoin` で後ろの列へ結び直す。`next_ms_at` が `k` より後ろなら、印も後ろへ移す。
5. 頭出しの口が真を返せば、組んだ 1 本を捨て、止まらずに次へ（14.6。N 行目は 7 で進む）。
6. 偽なら `coroutine.yield(script)` で止まる。再開の値が表なら `act._resume_req` を控える（`ACT_IMPL.yield` と同じ）。
7. `act._play_line` を 1 進める（N 行目は、継続行でないアクション行ごとに数える。3.8）。新しいアクション行を `act._play_pending = { mode = act._play_mode, here = act._play_here, line = act._play_line, at = #act.token + 1 }` で始める。ただし、2 でパラレルの印のために切らなかった時だけは `_play_pending` を替えない（その 1 本は最初の行の番号で指す）。

- 1 本の枠（走り方・今のシーン・N 行目）と確定は、`act` でなく、その 1 本の持ち物（`_play_pending`）から読む。最後の行の `＞` で次のシーンへ着くと、仮の知らせが `act._play_mode`・`_play_here`・`_play_line` を次のシーンの物に替える。前の 1 本が切られるのはその後なので、act から読むと前の 1 本に次のシーンの値が付く。

**シーンの終わり（`PLAY.finish`）**

- 区切る 1 本が待っていて後ろの残りが在れば、前を止まる 1 本で返し、再開の後に残りを待たない 1 本で返す（3.6）。
- 待っている行にパラレルの印があり、後ろにアクション行が無ければ、全部を待たない 1 本にする（6.4）。
- それ以外は今の `act:build()` と同じ。

**走り方の受け取り（`PLAY.on_mode_arrive`）**

- 仮: 着地の柱（`PILLAR.collect(global, local_key)`）から、最後に宣言された `再生モード`／`play_mode` の値を読む。値が在れば `act._play_mode` に置く。どちらでも、`act._play_here` を着地のシーンにし、`act._play_line = 0` に戻す。
- 設定へ入る仮（前の走り方が設定以外）: `act._play_held_op = { mode = 前の走り方 }` を置く。この act の最初の着地（イベントで選ばれた時）で、演劇が待っていれば `co`・`wait`・`here`（と `wait.actors`）も控える（演劇中断）。最後の行の `＞` で入った時は控えない（11.8）。
- 確定・取り消し: 何もしない（確定は枠の側で行う）。

**確定（`PLAY.commit_returned`）**

控えた 1 本が応答に入っていれば（`CUE_STATE.returned`）、次を順に行う。入っていなければ捨てる。

| 控えの中身 | 確定で行う事 |
| ---------- | ------------ |
| アクション行を持つ 1 本 | `mode`・`here`・`line` を枠の値にする |
| 待つ 1 本 | `wait` を置く。待たない 1 本なら `wait = nil` |
| 演劇のクリック待ち | 既読に印（`save.pasta_read`） |
| 既読スキップモードを切にする印 | `save["既読スキップモード"] = "切"` |
| 演劇中断の控え（`held_op`） | `STORE.play.held` に置く |
| 演劇再開 | `held = nil`。`mode`・`here` は取っておいた演劇の値。外見と残る命令の状態を写しの値へ戻す（B-1） |
| 設定から設定以外へ（演劇再開でない） | `held = nil`（11.7） |
| 演劇か設定からトークへ | `wait = nil`・`held = nil`・`restart_timers`（10.3） |
| トークから演劇へ | `on_stage_start` の受け手へ知らせる（14.8） |

**イベントのシーンの探し方（`PLAY.event_scene`）**

1. `STORE.play.here` が在れば、そのグローバルのローカルを `SCENE.search(name, here.global, act, how)` で探す。絞らない（7.2）。
2. 無ければ `SCENE.search(name, nil, act, how, true)` でグローバルを探す。`staged` で演劇か設定のシーンだけに絞る。
3. 条件（`＆＄ｒ４＝「ドア」` など）は、今と同じ `act.var`・`act.save` で見る（7.5）。
4. Lua の `GLOBAL` の関数と act のメソッドは、今の段の順のまま、シーンの段の後ろで見る（絞らない。7.12 の「Lua は絞り込みの外」にそろえる。B-4）。

**区切る act の印（`PLAY.drive`）**

- `act._play_driven = true` と、`act._play_mode = act._play_mode or STORE.play.mode` を置く。
- `get_property` が列を一時の表に替えている間に組んだ 1 本には、枠を付けない（`FRAME.open` は PLAY が置いた `act._play_unit` が無ければ nil を返す）。

**中断のシーン（演劇と設定の間）**

- `run_interrupt_scene` の探し方を、区切りの間の決まりにそろえる（`SCENE.co_exec_event_exact` を通し、走り方で絞る。7.3）。トーク用の `＊チェイントーク中断` は、演劇と設定の間は選ばれない。
- `＆再生モード` を書いた中断のシーンが選ばれたときは、ほかのシーンと同じに区切る（15.5）。最初の 1 本を返し、中断のシーンのコルーチンを続き（`STORE.co_scene`）に置く。アクション行の 1 本を返した中断のシーンが、今のシーンになる。トークの走り方では、今のまま（最初の 1 本を返して残りを捨てる）。

**柱の受け手の登録**

- `PLAY.on_mode_arrive` は、`play.lua` の読み込みで `PILLAR.on_arrive` に登録する。`PILLAR._reset()`（テストの準備だけが呼ぶ）の後は、テストが `PLAY._register()` を呼び直す。

##### State Management

- 持つ物: `STORE.play`（下の Data Models）。
- 続く物: 既読とクリック待ちモードの値・クリック待ち時間だけ（`pasta.save`）。既読スキップモードは `save` に置くが、読み込みで消す（辞書から `＄＊既読スキップモード` で読めるようにするため）。
- 同時の扱い: SHIORI は 1 要求ずつなので、ロックは要らない。

#### FRAME（`pasta/play_frame.lua`）

| 欄 | 内容 |
| -- | ---- |
| 目的 | 1 本の頭と末尾の字を決め、出し直しと戻る時の 1 本を組む |
| 要件 | 2.1・4.1〜4.6・6.1〜6.3・9.2〜9.4・11.4・11.9・12.1〜12.4・12.8・12.9・13.2・14.2〜14.4・14.7 |

**責務と制約**

- `SHIORI_ACT_IMPL.build` の中で、`FRAME.open` が組み立ての設定を決め、`FRAME.close` が字を足す。
- 末尾は文字列の最後の `\e` の手前へ入れる。行末の待ちはその前に組まれているので、`\x` より前に来る（4.5）。
- トークの枠は字を足さず、設定も変えない（2.1・12.8）。
- パラレルの印 `\![parallel,1]` の読み取りは、素のトークンの字（`talk` と `sakura_script` の本文）を見る。1 本の先頭に置く `\![parallel]`（進める命令の 1 本）とは綴りで分ける。

##### Service Interface

```lua
---@alias FrameKind "click"|"choice"|"none"
---@alias FrameForm "normal"|"read_skip"|"again"|"return"

---@class PlayFrame
---@field mode PlayMode
---@field kind FrameKind
---@field form FrameForm
---@field action boolean        アクション行を持つ 1 本か
---@field id string|nil         待つ 1 本の ID
---@field next_ms integer|nil   `！クリック待ち（ミリ秒）` かオートの時間
---@field here PlayHere|nil
---@field line integer|nil      N 行目
---@field head string[]         頭に足す字（on_head の受け手が足す）

local FRAME = {}

--- 組み立ての前: 枠を決め、組み立ての設定（no_wait・cue_instant）を変える
---@param act table
---@param config table BUILDER.build に渡す設定
---@return PlayFrame|nil
function FRAME.open(act, config, tokens) end

--- 組み立ての後: 頭と末尾を足した字を返す
---@param act table
---@param frame PlayFrame
---@param script string
---@return string
function FRAME.close(act, frame, script) end

--- パラレルの印が tokens[from..] に在るか
---@param tokens table[]
---@param from integer
---@return boolean
function FRAME.has_parallel(tokens, from) end

--- パラレルの印を消す（collapse なら印から単語の終わりまでの区間を、中の最後の \s[n] だけにする）
---@param tokens table[]
---@param collapse boolean
---@return table[]
function FRAME.strip_parallel(tokens, collapse) end

--- 出し直しの 1 本（新しい ID）
---@param wait PlayWait
---@param req table
---@return string script
---@return PlayFrame frame
function FRAME.reshow(wait, req) end

--- 戻る時の 1 本目（字も \x も無く、末尾で raise を打つ）。中身は後の spec が渡す
---@param act table
---@param tokens table[]
---@param here PlayHere
---@param line integer
---@return string
function FRAME.return_script(act, tokens, here, line) end

--- 形の差し替えの口（"tail"・"read_skip"・"advance"）
---@param name "tail"|"read_skip"|"advance"
---@param fn fun(frame: PlayFrame): string, string|nil 末尾と頭
function FRAME.define_form(name, fn) end

--- 枠の頭の口（ふつう・既読スキップ・出し直しの 1 本に同じに渡る）
---@param fn fun(act: table, frame: PlayFrame)
function FRAME.on_head(fn) end

return FRAME
```

**SSP の形（既定）**

| 枠 | 頭 | 末尾（`\e` の手前） |
| -- | -- | ------------------- |
| 演劇・クリック待ち | なし | `\x\![raise,OnPlayNext,ID]` |
| 時間付き（`！クリック待ち（ミリ秒）` か、クリック待ちモードのオート） | なし | `\![timerraise,ms,1,OnPlayNext,ID]\x\![timerraise,0,1,OnPlayNext]\![raise,OnPlayNext,ID]` |
| 設定・クリック待ち | `\__v[disable]` | `\__v` で閉じてから、演劇と同じ（時間付きも同じ） |
| 選択肢待ち | 設定なら `\__v[disable]` | 設定なら `\__v` |
| 待たない 1 本 | 設定なら `\__v[disable]` | 設定なら `\__v` |
| 既読スキップ（演劇のクリック待ち） | `\_q` | `\![raise,OnPlayNext,ID]` |
| 出し直し | `\_q\__v[disable]` と外見の全部書き | もとと同じ種類の末尾（新しい ID） |
| 戻る時の 1 本目 | なし | `\![raise,OnPlayNext,ID]` |

- 時間は、印の時間（`cue_marks.next_ms`）→ 引数の無い `！クリック待ち`（`cue_marks.click_only`。時間を付けない。12.9）→ クリック待ちモードがオートなら `save["クリック待ち時間"]` の順で決める。
- 既読スキップと出し直しは、`config.no_wait = true` と `config.cue_instant = false` で組む（9.3・13.2）。
- 出し直しの 1 本も `PLAY.stage` で控え、出口の `PLAY.commit_returned` で新しい ID を `wait.id` に確定する（確定しないと、次の `OnPlayNext` が遅れた物として捨てられる）。
- 割り込みの 1 本は、中断の act の `cue_marks` を使う（12.7）。

### SHIORI

#### PLAY_EVENT（`pasta/shiori/event/play.lua`）

| 欄 | 内容 |
| -- | ---- |
| 目的 | 続きのイベント・進める・出し直し・既読スキップモードを切にする入力・組み込みの呼び出しを受ける |
| 要件 | 5.1〜5.5・7.9・8.1〜8.6・9.1・9.5・11.4〜11.6・11.10・12.5・12.6・13.1・13.5・15.4 |

##### Event Contract

| イベント | 受け口 | 返す物 |
| -------- | ------ | ------ |
| `OnPlayNext`（Reference0＝ID） | `REG.OnPlayNext = REG.OnPlayNext or …`（`second_change.lua` と同じ作り） | ID が合うクリック待ちなら、待ちを消して `STORE.co_scene`。ほかは nil |
| 拾わなかった `OnMouseClick`（Reference5＝"0"） | `PLAY_EVENT.advance(act)`（`EVENT.no_entry`） | クリック待ちなら、形 `advance` で待ちを消して続き。ほかは nil |
| 拾わなかった `OnKeyPress`（Enter・スペース） | 同上 | 同上 |
| `OnMouseClick`・`OnMouseDoubleClick`・`OnKeyPress` | `PLAY_EVENT.observe(req)`（`EVENT.fire` の頭） | 既読スキップモードを切にする（13.5） |
| `OnChoiceSelect`・`OnChoiceTimeout` など選択肢のイベント | 同上 | 選択肢の待ちを消す（7.9） |
| `OnSecondChange` | `PLAY_EVENT.reshow(act)`（`second_change.lua`） | 待ちが在り、Status に talking も choosing も無ければ、出し直しの 1 本 |

- Enter とスペースの判定は、Reference0 が `return`・`enter`・`space` か、Reference1 が `13`・`32` のどれか（実機で確かめる。仮定 B-9）。

##### Service Interface（組み込みの呼び出し）

```lua
--- 演劇再開: 演劇中断で取っておいた演劇の待っていた 1 本を出し直しの形で返し、走り方を戻す
---@param act table
function GLOBAL.stage_resume(act) end
GLOBAL["演劇再開"] = GLOBAL.stage_resume

--- クリック待ちモード: 値は "オート"（2 つ目にミリ秒）か "クリック"。
--- 値は save["クリック待ちモード"]、オートの時間は save["クリック待ち時間"]（B-10）
---@param act table
---@param value "オート"|"クリック"
---@param ms number|nil  オートの時間。省くと覚えている時間
function GLOBAL.click_wait_mode(act, value, ms) end
GLOBAL["クリック待ちモード"] = GLOBAL.click_wait_mode

--- 既読スキップモード: 値は "入" か "切"。値は save["既読スキップモード"]（読み込みで消す）
---@param act table
---@param value "入"|"切"
function GLOBAL.read_skip_mode(act, value) end
GLOBAL["既読スキップモード"] = GLOBAL.read_skip_mode
```

- 値が 2 つのどれでもない時と、覚えた時間が無いのにオートの時間を省いた時は、`FAILURE.report` の使い方の誤りで出す（B-5 と同じ表記）。
- 辞書からは同じ名前の変数（`＄＊クリック待ちモード`・`＄＊クリック待ち時間`・`＄＊既読スキップモード`）で読む。変えるのは呼び出しで行う。

**`GLOBAL.stage_resume` の流れ**

1. 確定した走り方が設定でなければ、`FAILURE.report` で今の出口へ出して終わる（15.4。表記は仮定 B-5）。
2. `PLAY.flush(act)` で、設定の待っていた 1 本を先に区切って返す。
3. `held.wait` が在れば: 演劇の待っていた 1 本の時点の外見（`held.wait.actors`）と残る命令（`held.wait.cues`。曲・環境音など、柱でもト書きでも鳴らして残っている物）を、全部書きの 1 本として積む。設定の場面で鳴らして残っている音は止める。柱は `PILLAR.apply(act, held.here.global, held.here.local_key)` で打ち直す。その後に素のトークンを積み、`act._stage_resume = held` を置いて、出し直しの形で区切って返す。外見と残る命令の状態（`STORE.appearance`・`CUE_STATE`）を写しの値へ戻すのは、この 1 本が応答に入った時の確定（`PLAY.commit_returned`）で行う。入らなかった時は何も戻さない。変数は戻さない（11.4）。
4. `held.wait` が無ければ（11.6）: `act._play_mode = held.mode` と `act._stage_resume = held` を置き、何も積まない。

### 入口の数行（既存のファイル）

| ファイル | 足す物 | 要件 |
| -------- | ------ | ---- |
| `act.lua` | `ACT_IMPL.line(self, continued)` の頭で `PLAY.line(self, continued)`。`ACT_IMPL.yield` の頭で `if PLAY.stepping(self) then return self end` | 3.1・3.4・10.5 |
| `scene.lua` | `SCENE.wrap` の最後を `return PLAY.finish(act)`。`SCENE.co_exec` の頭に `if PLAY.stepping_now() then local co = PLAY.event_scene(act, name, "event"); return co end`。`SCENE.search` の 5 つ目 `staged`。`SCENE.co_exec_event_exact(act, name, local_name)`（トークでは `co_exec_exact` と同じ） | 3.6・7.1〜7.3 |
| `pillar.lua` | `PILLAR.cut(act, at)` は `buf == act.token` で `at` より後ろの着地を外して返す。`PILLAR.rejoin(act, cut, buf, offset)` は `buf` と位置を付け直して戻す | 3.3 |
| `cue.lua` | ト書きの名前 `クリック待ち`・省ける引数・印の位置と `click_only` | 12.1・12.9・12.10 |
| `store.lua` | `STORE.play` とリセット | 1.7・14.1・15.1 |
| `shiori/act.lua` | `FRAME.open`・`FRAME.close`。割り込みで印と素のトークンを差し替える。区切りの間は `_spoke` を `frame.action` にする | 4・7.6・12.7 |
| `sakura_builder.lua` | `config.no_wait` を `talk_to_script` へ | 9.3・13.2 |
| `event/init.lua` | `observe`・`advance`・`PLAY.drive`・`PLAY.abort`・`PLAY.after_drive`・中断の act に印・`run_interrupt_scene` の戻り値 | 5・8・11.5・12.7・15.3・15.5 |
| `mouse.lua` | `co_exec_event_exact` | 7.3 |
| `second_change.lua` | `reshow` | 9.1 |
| `virtual_dispatcher.lua` | 門に `PLAY.stepping_now()` | 10.1・10.2・10.4 |
| `entry.lua` | `PLAY.commit_returned(req, response)` | 1.2・4.7 |

- `act.lua` は 3 行と `require`、`sakura_builder.lua` は数行で収まる（16.6）。

### Rust

#### 検索の絞り（`search/context.rs`）

```rust
// Lua の口: SEARCH:search_scene(name, global, var, save, how, staged)
//           SEARCH:search_scene_exact(name, global, var, save, staged)   -- 今の 4 つの後ろに足す
// staged が真で、グローバルを探すときだけ、条件の述語に重ねる:
//   cond(scene) && matches!(scene_types::scene_play_mode(&scene.attributes), Some("演劇" | "設定"))
```

- ローカルの検索には重ねない（今のシーンのローカルは書いていなくても選ぶ。7.2）。
- 重みと順番は今の `search_scene_by` のまま（絞った候補で選ぶ）。

#### 再生モードの名前と値（`pasta_core::registry::scene_types`）

```rust
pub const PLAY_MODE_KEYS: [&str; 2] = ["再生モード", "play_mode"];
pub const PLAY_MODE_VALUES: [&str; 3] = ["トーク", "演劇", "設定"];
/// 再生モードの値を、宣言の後勝ちで読む
pub fn scene_play_mode(attrs: &[SceneAttr]) -> Option<&str>;
```

- 読み込みの検査は `scope_gen.rs` の `append_set_scene_attrs` に、`invalid_priority` と同じ作りの分岐を足す。ファイル属性・グローバル・ローカルのどの段の値も見る。
- `pasta_check` は `transpile_rules.rs` で同じ誤りを `TranspileInvalidPlayMode` に写す。

#### ト書きの改名（`pasta_core::registry::cue_alias`）

```rust
KnownCue {
    name: "クリック待ち",          // 旧 "時間で次へ"
    remain: false,
    target: TargetRule::None,
    args: ArgRule::MillisOpt,      // 0 個か 1 個（0 以上の数）
},
```

- `ArgRule::MillisOpt` は `Millis` の数の決まりを `len <= 1` にした物。`待つ` は `Millis` のまま。
- 古い名前は別名として残さない（リリース前。12.10）。Lua の `cue.lua` の表も同じ名前と `millis_opt` にそろえ、一致テストで同じ判定を確かめる。

#### 自動の待ちを止める（`sakura_script/mod.rs`）

```rust
// talk_to_script(actor, talk, column, line_ends, opts)
// opts: Option<Table>。opts.no_wait が真なら、句読点の後の待ちと行末の待ちを出さない
```

## Data Models

### Domain Model

- **1 本**: 1 回の応答で返すさくらスクリプト。枠（種類・形・ID・時間・今のシーン・N 行目）を 1 つ持つ。
- **待っている 1 本**: 返した 1 本のうち、クリックか選択肢を待つ物。ゴーストに 1 つ。
- **演劇中断で取っておいた演劇**（`held`）: 設定のシーンに着いた時に取っておく、演劇の続きと待っていた 1 本。ゴーストに 1 つ。
- **既読**: 書いた名前と N 行目の組の集合。

### Logical Data Model

```lua
---@class PlayState
---@field mode PlayMode          既定 "トーク"
---@field here PlayHere|nil
---@field line integer           N 行目。既定 0
---@field wait PlayWait|nil
---@field held PlayHeld|nil
---@field seq integer            ID の通し番号。既定 0
STORE.play = { mode = "トーク", line = 0, seq = 0 }
```

| 値 | 置き場所 | 寿命 |
| -- | -------- | ---- |
| `STORE.play` | メモリ | 起動の間。終了と切り替えで消える（15.1・15.2） |
| `save["クリック待ちモード"]`（`"オート"` か `"クリック"`。既定 `"クリック"`） | `pasta.save`（全スロット共通） | 残る（12.6） |
| `save["クリック待ち時間"]`（オートの時間。ミリ秒） | `pasta.save`（全スロット共通） | 残る（12.6・B-10） |
| `save["既読スキップモード"]`（`"入"` か `"切"`） | `pasta.save` | 読み込みで消す（13.1） |
| `save.pasta_read[書いた名前][N 行目の文字列] = true` | `pasta.save`（全スロット共通） | 残る（13.7） |

- 既読の鍵の書いた名前は、グローバルの書いた名前に、ローカルなら `・` とローカルの書いた名前を続けた物。同名のシーンは同じ鍵になる（13.8）。
- N 行目は、着いたシーンの頭から走ったアクション行の数である。継続行・ト書き・空行・注釈は数えない。途中の `＞` で呼んだ先のアクション行も続けて数える。パラレルの印で 2 行を 1 本にした時、その 1 本は最初の行の番号で指す（3.8）。頭出しは、戻る先が N 行目なら N−1 行を飛ばす（`novel-checkpoint-rollback`）。

### Data Contracts & Integration

- `OnPlayNext` の Reference0 は ID（十進の文字列）。`timerraise` の後ろの `\![timerraise,0,1,OnPlayNext]` は前のタイマーを消す（取り決めの表のとおり）。
- 後の spec は `STORE.play` を読むだけで、書かない。

## Error Handling

### Error Strategy

- 読み込みで止める誤り: `＆再生モード` の値が 3 つ以外（1.8）。`pasta_check` でも同じ（1.9）。
- 実行の失敗: 今の出口（`FAILURE.report`・`STOP`）を使う。新しい出口は作らない（15.4）。
- 続きのエラー: `EVENT.drive` の失敗の枝で `PLAY.abort(scene_act)`。待ちと控えを捨て、その act の枠を止める。止まるエラーの表記は今の組み立てで出す（15.3）。

### Error Categories and Responses

| 失敗 | 返す物 |
| ---- | ------ |
| 値の誤り | 読み込みのエラー（`TranspileError::invalid_play_mode`） |
| 設定でない時の `＞演劇再開` | `FAILURE.report` の失敗の表記。続きは走る |
| `＞クリック待ちモード`・`＞既読スキップモード` の値の誤り | `FAILURE.report` の使い方の誤り。モードは変えない |
| 遅れた `OnPlayNext` | 何も返さない（204） |
| 受け手（`on_seek`・`on_stage_start`・`on_head`）のエラー | `pcall` で受け、ログに出して既定どおり進む（`PILLAR` の受け手と同じ） |

### Monitoring

- 受け手の失敗と、区切りの間の想定外（待ちの無い再開など）は `@pasta_log` の warn に 1 行出す。

## Testing Strategy

- **特性化（最初に置く）**: 柱を書かない辞書で、イベント・チェイントーク・中断・近道・時報・ランダムトーク・選択肢・時間切れ・`！時間で次へ` の出力を、今のまま固める（2.1〜2.3）。改名の後は、同じテストを `！クリック待ち` で書き直し、出力が変わらないことを確かめる。生成の `act:line(true)` を入れても同じ字になることも見る。
- **Lua の単体（`play_split_test.lua`）**: アクション行ごとの区切り・字の無い行・継続行の前のト書き・選択肢・シーンの終わりの残り・トークの字の持ち込み・柱と印の持ち越し・パラレルの印の行・N 行目（継続行とト書きを数えない・呼んだ先も続けて数える・パラレルの印の 1 本は最初の行の番号）・`get_property` の間は区切らない。
- **Lua の単体（`play_frame_test.lua`）**: クリック待ち・時間付き・引数の無い `！クリック待ち`・クリック待ちモードのオート・設定・選択肢・待たない 1 本・既読スキップ・出し直し・戻る時の 1 本・口の差し替え・頭の口が既読スキップと出し直しにも渡ること・ID が重ならないこと・割り込みの印。
- **Lua の単体（`play_event_test.lua`）**: `OnPlayNext` の合う・違う・無い・選択肢待ち、進める（クリック・キー・拾われて出さない）、探し方（ローカル先・絞り・選択肢とおすすめは外・近道と中断の絞り）、出し直しの条件、門と時計の決め直し、設定と演劇再開（イベントで入る・`＞` で入る・演劇が待っていない・設定から抜ける）、既読スキップモードと既読、モードの呼び出しの値の誤り、エラーで待ちを捨てる、おすすめメニューの走りは区切らない。
- **Rust**: `scene_types::scene_play_mode`・読み込みの誤り・`staged` の述語（グローバルだけ・ファイル属性の受け継ぎ）・`no_wait`・`！クリック待ち` の名前と省ける引数（`cue_alias.rs` のテスト）・`pasta_check` の誤りと一致テスト。
- **端から端（`novel_talk_flow_e2e_test.rs`）**: 冒頭の 2 回の表を SHIORI の要求で再現する。設定から演劇再開・既読スキップと既読・遅れた続きの捨て方も 1 本ずつ。

### Performance & Scalability

- 区切りは行の頭ごとの数回の比べと、区切る時の列の切り分けだけ。トークでは区切らない act の印を見て戻る。
- 既読は 1 万行で 1 万項目。書き出しは読み込みと終了の時だけ。

## 決定と仮定

| 番号 | 仮定（推奨の形で書いた） | 書いた所 |
| ---- | ------------------------ | -------- |
| B-1 | 演劇再開は、変数を戻さない。画面と音は、演劇の待っていた 1 本の時点に戻す（外見の写しと残る命令の写しで全部書く。柱でもト書きでも鳴らして残っていた音は鳴らし直し、設定の場面で鳴らした物は止める。柱は打ち直す）。状態を戻すのは、その 1 本が応答に入った時の確定で行う。**確定**（2026-12-08 の設計の議題 1。11.4 を「変数は戻さない」に直した） | PLAY_EVENT・PLAY |
| B-2 | 既読スキップモードの値は `save["既読スキップモード"]` に置き、読み込みで消す（`＄＊既読スキップモード` で読めて、保存はされない）。**確定**（設計の議題 4） | Data Models |
| B-3 | 組み込みの名前は `演劇再開`／`stage_resume`・`クリック待ちモード`／`click_wait_mode`・`既読スキップモード`／`read_skip_mode`。**確定**（用語表と設計の議題 2）。ローカルシーンやグローバルシーンの名前とぶつかった時の決まりは足さず、`pasta_check validate` の注意 `scene-shadows-builtin` で知らせる。**確定**（設計の議題 3） | PLAY_EVENT・`pasta_check` |
| B-4 | 区切りの間のイベントの探し方でも、Lua の `GLOBAL` の関数と act のメソッドは今の段の順で見る（絞らない）。**確定**（初めの下書きの「見ない」は、7.12 の「Lua は絞り込みの外」と食い違うので改めた） | PLAY |
| B-5 | 設定でない時の `＞演劇再開` の表記は、今の失敗の種類（使い方の誤り）に「演劇再開は設定の間だけ」を添えた物。**確定**（設計の議題 4） | Error Handling |
| B-6 | N 行目は、着いたシーンの頭から走ったアクション行を数える（継続行・ト書き・空行・注釈は数えない。途中の `＞` で呼んだ先のアクション行も続けて数える）。パラレルの印で 2 行を 1 本にした時、その 1 本は最初の行の番号で指す。出し直しは新しい ID を使う。**確定**（2026-12-08 の用語表。初めの下書きの「1 本の通し番号」は改めた） | PLAY・FRAME |
| B-7 | 既読は行ごとの集合で持つ。**確定**（設計の議題 4） | Data Models |
| B-8 | 演劇と設定の間の中断のシーンは、走り方で絞って探し、選ばれたらほかのシーンと同じに区切って、残りを続きに置く。**確定**（初めの下書きの「最初の 1 本だけ返して残りを捨てる」は、要件 7.3・15.5 と食い違うので改めた。トークでは今のまま） | 入口の数行・PLAY |
| B-9 | 進めるキーは、Reference0 の `return`・`enter`・`space` か、Reference1 の `13`・`32`。**確定**（設計の議題 4） | PLAY_EVENT |
| B-10 | オートの時間を読む変数は `＄＊クリック待ち時間`（値は `save["クリック待ち時間"]`）。`！クリック待ち（ミリ秒）` の時間と同じ物を指す名前にした。モードの値は `save["クリック待ちモード"]`（既定 `"クリック"`）。`＞クリック待ちモード（オート）` のように時間を省くと、覚えている時間を使う（無ければ使い方の誤り）。**確定**（設計の議題 4） | PLAY_EVENT・Data Models |
| B-11 | 英字は用語表の決まり 4 にそろえる: 再生＝`play`（`play_mode`・`PLAY`・`OnPlayNext`）、演劇＝`stage`（`stage_resume`・`PLAY.on_stage_start`）、演劇中断で取っておいた演劇＝`held`（`STORE.play.held`・`PlayHeld`）、進める＝`advance`（形の名前 `"advance"`・`PLAY_EVENT.advance`）、頭出し＝`seek`（`PLAY.on_seek`）、既読スキップ＝`read_skip`（形の名前）、1 行ずつの走り方（演劇と設定）＝`stepping`。**確定**（設計の議題 2） | PLAY・FRAME・PLAY_EVENT |

### リスク

- タスクの見積もりは 20 で、上限ちょうどである（19 に、ト書きの改名（12.10）の 1 を足した。改名は機械的な置き換えで 1 タスクに収まる）。生成の期待の直し（スナップショットの数）で増えて 20 を超えたら、brief の決めたとおり、クリック待ちモード・既読スキップモード・既読を切り出す。

- `\__v[disable]` の区間の閉じ方と、`OnKeyPress` のキーの名前は、実機の SSP で確かめる。
- 柱の受け手を登録すると、柱の無いシーンにも着地の控えが作られる。差し込まれる字は無いが、特性化テストで出力が変わらないことを確かめる。
- 設定で変えた表面（外見でない絵）は写しに入らない。演劇再開の全部書きで上書きされる物だけが戻る。
- 選択肢待ちの出し直しでは、SSP の選択肢の時間切れが数え直しになる。
- 演劇再開の応答が返らなかった時（割り込みに差し替えられた時など）、状態は何も戻らず、設定のまま残る（確定で戻すため）。

## Supporting References

- `research.md` の 10 章（設計の調査・案の比べ・規模の見積もり）。
- `book/src/reference/baseware-contract.md` の出し分けの表（SSP の形）。
- `completed/novel-areka-contract/final-model-2026-11-19.md` の 2.1〜2.3・2.6・8 章。
