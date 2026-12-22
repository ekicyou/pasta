# Design Document: checkpoint-absent-actor-look

## Overview

**Purpose**: 控えへ戻った後に話し始めるアクターを、控えの時点の表情と着せ替えで出す。対象は、控えの並びに居ないアクターである。

**Users**: 同じスポットを何人かで交代に使う演劇を書くゴースト作者と、その読み手。

**Impact**: 控えの `looks` を外見の記録（`STORE.appearance`）へ書く処理を `pasta/checkpoint.lua` に足す。必要な値はもう控えに入っているので、控えとスロットの形、Rust の組み立て、辞書の書き方は変わらない。

### Goals

- スロット読込と、控えの在る演劇再開で、並びに居ないアクターの外見の記録を控えの値にする。
- スロット読込の 1 本目を 1 バイトも変えない。

### Non-Goals

- 画面に残ったパーツを外すタグを足すこと（2.7）。
- 控えの無い演劇再開と、演劇が待っていない時の演劇再開（どちらも `push_screen` を呼ばず、並びに居るアクターの外見も戻さない）、位置・大きさ・透明度・重ね順の戻し方を変えること。
- `\![actor,enter|leave,…]` と取り決めの版 2（`actor-enter-contract`）。

## Boundary Commitments

### This Spec Owns

- 控えへ戻る時に、並びに居ないアクターの `STORE.appearance.actors` と `STORE.appearance.last_spots` を書き換えること。
- 書き換える時点（読込は 1 本目の組み立ての後、演劇再開は組み立ての前）。

### Out of Boundary

- 並びに居るアクターの記録。今のとおり、`APPEARANCE.write_all` のタグを組み立てが観測して進める。
- `STORE.appearance` の `spots`・`owners`・`detached`。今の画面を表す記録なので触らない。
- 観測と復旧の規則（`appearance.rs`・`builder.rs`）。
- `shiori/event/play.lua`・`play_event_test.lua`・`slot_event_test.lua`（同じウェーブの `novel-state-reads` の持ち場）。

### Allowed Dependencies

- `checkpoint.lua` が今使っている物だけ: `pasta.store`（`STORE.appearance`）、`pasta.slot_vars`（`SLOT_VARS.writable`）。新しい `require` は足さない。

### Revalidation Triggers

- `CHECKPOINT.push_screen` は、トークンを積むだけでなく外見の記録も書き換えるようになる。組み立ての前に話者のトークンを積んでいる呼び手は、その台詞の外見も控えの値になる。新しい呼び手（`novel-backlog-rollback` など）は `CHECKPOINT.restore` を使うか、この違いを確かめる。
- `STORE.appearance` の欄か、続けて話しているかの判定（`owners` と `last_spots`）が変わった時は、この処理を見直す。

## Architecture

### Existing Architecture Analysis

- 外見の記録は、`BUILDER.build` の中で進む。復旧のタグは、アクターが切り替わるたびに `LookMirror::restore`（`appearance.rs`）が、その時の記録から作る。
- `restore` は、`owners[スポット]` が自分で、かつ `last_spots[自分]` がそのスポットの時だけ、続けて話していると見なして何も出さない。`last_spots[自分]` を消せば、`owners` を残したまま、次の話し始めで復旧が働く。
- `write_all` は `spots` と渡された `looks` だけを読む。`actors` と `last_spots` は読まないので、`push_screen` の中での書き換えの順は、積むタグに影響しない。
- `PILLAR.apply` は命令のトークンを積むだけで、組み立ても観測もしない。`FRAME.return_script` は組み立てを 1 回呼ぶ。頭出しの間の組み立ては、トークンを捨てて終わるので記録を動かさない。
- 出口の確定（`PLAY` の `confirm`）が戻すのは残る命令の値だけで、外見の記録には触れない。

### 書き換える時点

トークの走り方からの読込では、前の台詞と画面のタグが同じ 1 回の組み立てに入る。

| 道 | 書き換える時点 | 理由 |
| -- | -------------- | ---- |
| スロット読込 | `FRAME.return_script` の後、`coroutine.yield` の前 | 前の台詞を読込の前の外見で出す（1.7・2.1）。前の台詞の組み立てが `actors` と `last_spots` を書くので、その後でないと消えない（1.7・1.8） |
| 演劇再開（控えが在る） | `CHECKPOINT.push_screen` の中（`act:build` の前） | 出し直す 1 本が同じ組み立てに入る。先に戻さないと、その中の復旧のタグが控えの値にならず、その 1 本の指定も消してしまう（1.2・2.3） |

```mermaid
sequenceDiagram
    participant R as CHECKPOINT.restore
    participant P as GLOBAL.stage_resume
    participant C as checkpoint.lua の内側の関数
    participant B as BUILDER.build
    Note over R,B: スロット読込
    R->>C: push_tokens
    R->>B: PILLAR.apply の後 return_script
    R->>C: restore_absent_looks
    R-->>R: yield 1 本目
    Note over P,B: 演劇再開
    P->>C: push_screen（push_tokens の後 restore_absent_looks）
    P->>B: PILLAR.apply と push_cues の後 act build
    P-->>P: yield 出し直す 1 本
```

## File Structure Plan

### Modified Files

| ファイル | 変更 |
| -------- | ---- |
| `crates/pasta_lua/pasta_scripts/pasta/checkpoint.lua` | `push_screen` の中身を内側の関数 `push_tokens` に移す。`restore_absent_looks` を足す。`push_screen` は両方を呼び、`restore` は 2 つを別の時点で呼ぶ |
| `crates/pasta_lua/tests/lua_specs/checkpoint_test.lua` | 読込と演劇再開のテストを足す |
| `crates/pasta_lua/tests/novel_checkpoint_e2e_test.rs` | 起動し直した後の読込のテストを 1 本足す |
| `book/src/grammar/call-jump.md` | 「戻った時に起きること」の並びに居ないアクターの項目と、「演劇再開」の 1 文 |
| `book/src/grammar/actor-dictionary.md` | 「記録の寿命」 |
| `book/src/internals/talk-output.md` | 「戻り方」の手順 9〜11 と「戻る時の画面」 |
| `.claude/skills/pasta-ghost-authoring/references/call-jump.md`・`actor-dictionary.md` | `node book/tools/gen-skill-refs.mjs` で作り直す。手で直さない |

新しいファイルは作らない。

## Components and Interfaces

### pasta/checkpoint.lua

| 関数 | 公開 | Requirements |
| ---- | ---- | ------------ |
| `push_tokens` | 内側 | 2.1, 2.4 |
| `restore_absent_looks` | 内側 | 1.1, 1.2, 1.3, 1.6, 1.8 |
| `CHECKPOINT.push_screen` | 今のまま | 1.2, 2.2, 2.3 |
| `CHECKPOINT.restore` | 今のまま | 1.1, 1.7, 2.1, 2.5 |

```lua
---@param act table
---@param cp Checkpoint
local function push_tokens(act, cp)          -- 今の push_screen の中身。1 行も変えない

---@param cp Checkpoint
local function restore_absent_looks(cp)

---@param act table
---@param cp Checkpoint
function CHECKPOINT.push_screen(act, cp)     -- push_tokens → restore_absent_looks
```

**`restore_absent_looks` の動作**

- 並びに居ないアクターは、`cp.actors.spots` に名前の無いアクター全員である。対象の名前は `STORE.appearance.actors`・`STORE.appearance.last_spots`・`cp.actors.looks` の鍵の和になる。着せ替えも表情も出さずに話しただけのアクターは、`last_spots` にしか居ない。
- 先に、`actors` と `last_spots` から並びに居ない名前を消す。次に、`looks` の写しのうち並びに居ない名前を `actors` に入れる。これで、控えに記録の無いアクターは記録の無い状態になる（1.3）。
- `looks` は `SLOT_VARS.writable(cp.actors.looks or {}, "appearance")` で写してから入れる。`STORE.play.checkpoint` は何度も使われるので、そのまま入れると後の観測が控えを書き換える（1.6）。
- 表は取り替えず、中の欄だけを変える。
- `STORE.appearance` が `nil` なら何もしない（組み立ての `nil` の扱いと同じ）。

**呼ぶ順**

- `CHECKPOINT.restore`: `push_tokens` → `PILLAR.apply` → `FRAME.return_script` → `restore_absent_looks` → `coroutine.yield`。
- `CHECKPOINT.push_screen`: `push_tokens` → `restore_absent_looks`。`push_tokens` が失敗した時に記録だけが変わらないよう、書き換えを後に置く。
- `restore` で組み立ての後に呼ぶ理由と、`last_spots` を消す理由は、コードから読めないので 1 行ずつコメントを書く。

**動作の限界**

- 自分のスポットに立ち絵が残っているアクターの復旧は、交代の時と同じ規則に従う。一度も指定していないパーツは外れない（1.8 と議論の決定 2）。
- 演劇再開の前に、Lua の関数が `act:line()` を通さずに積んだ台詞が残っていると、その台詞も控えの外見で出る。出し直す 1 本の中の話し始めにあたるので、2.2 の範囲に収まる。

## Error Handling

- 読込の失敗は、どれも `push_tokens` より前に `restore` から戻る。`restore_absent_looks` に届かないので、記録は読込の前のままになる（2.5）。
- 新しい失敗の札と警告は足さない。

## マニュアル

| 場所 | 書く内容 |
| ---- | -------- |
| `call-jump.md`「演劇再開」 | 手順の後の 1 つ目の項目（出し直しの形）の後に、「控えの並びに居ないアクターの表情と着せ替えも戻り、次に話し始めた時に見える。」を足す（3.7） |
| `call-jump.md`「戻った時に起きること」 | 並びに居ないアクターの項目を次の 2 つにする。「控えの並びに居ないアクターの表情と着せ替えも、控えの時点に戻る。立ち絵は消さず、戻した外見は次に話し始めた時に見える。」「控えにも既定にも表情の無いアクターは、今の表情のままになる。」（3.1） |
| `actor-dictionary.md`「記録の寿命」 | 「記録はゴースト起動中のトークをまたいで保持し、ゴーストの再読込で破棄する。演劇の途中で保存したスロットを読み込むと、保存の時点の記録に戻る。」とし、`call-jump.md#戻った時に起きること` へリンクする。「セーブデータには保存しない」は、スロットに記録が入るので消す（3.6） |
| `talk-output.md`「戻り方」 | 手順 9 を「画面のトークンを積む・`PILLAR.apply`」に改め、10 の組み立ての後に「並びに居ないアクターの外見の記録を控えの値へ戻す」を足す（3.3） |
| `talk-output.md`「戻る時の画面」 | 並びに居るアクターの記録は組み立ての観測で進み、居ないアクターの記録は直に書き換えることと、読込は組み立ての後・演劇再開は前である理由を書く。`last_spots` を消すことも書く（3.3） |

確かめる検査: `node book/tools/gen-skill-refs.mjs --check`、`node book/tools/link-check.mjs`、`node book/tools/novel-check.mjs`。CI の `manual-light` も同じ物を走らせる（3.2）。

## Testing Strategy

控えの並びに「居ない」を作るには、`％` を通した後の 2 行目以降の控えを使う。1 行目の控えには、`％` を通す前の並びが入るためである。

### `checkpoint_test.lua`

「さくら」と「うにゅう」がどちらもスポット 0 を使う。

| # | 場面 | 確かめること | Requirements |
| - | ---- | ------------ | ------------ |
| 1 | 記録の無い控えを読み込み、「うにゅう」が交代で出る | `actors` に記録が無く、既定の `\s[10]` で出て、帽子のタグが無い | 1.1, 1.3, 1.4 |
| 2 | 帽子を着けた記録の在る控えを読み込み、外見を変えてから、もう一度読み込む | 2 回とも控えの外見で出て、`cp.actors.looks` が変わらない | 1.4, 1.6 |
| 3 | トークで「うにゅう」が話した後に読み込む | 1 本目の全文が、直す前のコードで取った字と同じ。台詞の中の変更が記録に残らない。1 本目に外すタグが無い | 1.7, 2.1, 2.7 |
| 4 | 「うにゅう」がスポット 1 に残ったまま、トークの台詞を挟んで読み込み、スポット 1 で話す。控えの「うにゅう」には、画面と違う部品の記録を持たせる | 話し始めに `\s[…]` と `\![bind-noevent,…]` が出て、続けて話した 2 回目には出ない | 1.8 |
| 5 | 設定で外見を変えてから、演劇再開する。出し直す 1 本の中で「さくら」、「うにゅう」の順に話し、「うにゅう」が表情を変える | 話し始めは控えの外見で、変えた表情が記録に残る。「さくら」の部分の字は、直す前のコードで取った字と同じ | 1.2, 2.2, 2.3, 2.4 |
| 6 | 「うにゅう」の記録が在る状態で、読込が失敗する（行の数を超える） | `STORE.appearance` が前と同じ | 2.5 |

### `novel_checkpoint_e2e_test.rs`

| # | 場面 | 確かめること | Requirements |
| - | ---- | ------------ | ------------ |
| 7 | 「うにゅう」が帽子と、全部脱いでから着けた腕の部品を着ける。`％さくら` の演劇の 2 行目で保存し、起動し直して読み込む。3 行目で「うにゅう」が話す | 3 行目が、保存の時点の表情と着せ替えの復旧のタグで始まる | 1.5, 2.8 |

- 1〜5 と 7 は、直す前のコードで失敗することを先に確かめる（3.4）。6 は、直す前も後も成功する。
- 控えの無い演劇再開は、`play_event_test.lua` の今のテストがそのまま成功することで確かめる（2.6）。
- x64 と x86（`--target i686-pc-windows-msvc`）の両方で、`cargo test -p pasta_lua` を走らせる（3.5）。CI の `build.yml` も両方で走る。期待する字に、ビット数で変わる値は無い。

## Requirements Traceability

| Requirement | 実現する所 | 確かめる所 |
| ----------- | ---------- | ---------- |
| 1.1 | `restore` の組み立ての後の `restore_absent_looks` | テスト 1・2 |
| 1.2 | `push_screen` の中の `restore_absent_looks` | テスト 5 |
| 1.3 | `actors` から消してから `looks` を入れる | テスト 1 |
| 1.4 | 今の復旧（`appearance.rs`）が、戻した記録を読む | テスト 1・2 |
| 1.5 | スロットの `looks` を同じ道で入れる | テスト 7 |
| 1.6 | `SLOT_VARS.writable` の写し | テスト 2 |
| 1.7 | 読込では組み立ての後に書き換える | テスト 3 |
| 1.8 | `last_spots` から消す | テスト 4 |
| 2.1 | `push_tokens` は今の `push_screen` と同じ。書き換えは組み立ての後 | テスト 3 と、今の e2e の全文の比べ |
| 2.2 | 変わるのは、並びに居ないアクターの話し始めと、その後の交代の復旧だけ | テスト 5 |
| 2.3 | 組み立ての前に戻すので、観測が後に効く | テスト 5 |
| 2.4 | `cp.actors.spots` に在る名前を触らない | テスト 5 |
| 2.5 | 失敗の道は `restore_absent_looks` に届かない | テスト 6 |
| 2.6 | 控えの無い道は `push_screen` を呼ばない | 今の `play_event_test.lua` |
| 2.7 | 1 本目にタグを足さない | テスト 3 |
| 2.8 | 控えとスロットの形を変えない | テスト 7 |
| 3.1 | `call-jump.md` | 目視・`link-check` |
| 3.2 | `gen-skill-refs.mjs` | `--check` |
| 3.3 | `talk-output.md` | 目視・`link-check` |
| 3.4 | テスト 1〜5・7 | 直す前のコードでの失敗 |
| 3.5 | x86 と x64 の実行 | 手元と CI |
| 3.6 | `actor-dictionary.md` | 目視・`link-check` |
| 3.7 | `call-jump.md` の「演劇再開」 | 目視・`link-check` |
