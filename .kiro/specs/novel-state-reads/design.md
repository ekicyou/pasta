# 設計: novel-state-reads

## Overview

**Purpose**: ノベルの作者が、pasta の持つ 2 つの状態を DSL の式で読めるようにする。保存のあるスロットの数を返す `＠保存数（）` と、演劇中断で取っておいた演劇があるかを返す `＠中断中の演劇（）` を足す。

**Users**: DSL だけでノベルを書く作者と、見本 `hello-novel` のシステム画面を写して使う作者が使う。

**Impact**: 組み込みの関数が 2 つ（名前は 4 つ）増える。演劇中断で取っておく表に欄を 1 つ足す。見本からは、日時の文字列をつなぐ 1 行、ボタンと Esc を拾う 6 つのローカルシーン、トークの走り方の間の 2 つの入口が消える。スロットの消去と、控えの無いスロットの読込は、取っておいた演劇も捨てるようになる。演劇中断・演劇再開・スロットのほかの動きと、保存の書式は変わらない。

### Goals

- スロットの番号と名前を並べずに「つづきから」の条件を書ける。
- 設定の場面で、戻れる演劇があるかを 1 行で読め、`＞` の飛び先と選択肢の条件に使える。
- 見本・マニュアルの作例・テストが新しい書き方でそろい、マニュアルの「取っておいた演劇を捨てる時」の文が今の動きと合う。

### Non-Goals

- 演劇の表題など、有無のほかの事を読むこと。「保存」を出してよいかの読み。
- 取っておいた演劇を捨てる命令、スロットの一覧を返す関数、スロットの数を決める口。
- 条件に関数を直に書く文法。保存画面・読込画面の行の作り。
- ②で `＞演劇再開` が何も出さないことの変更。

## Boundary Commitments

### This Spec Owns

- `GLOBAL.save_count`（`保存数`）と `GLOBAL.held_stage`（`中断中の演劇`）の名前・返す値・数える決まり。
- 演劇中断で取っておく表 `PlayHeld` の欄 `by_event`（イベントで設定へ着いたか）。書くのは `PLAY.on_mode_arrive` だけ、読むのは `GLOBAL.held_stage` だけである。
- `＞スロット消去` と、控えの無いスロットの `＞スロット読込` で、取っておいた演劇を捨てること（`slot.lua` の `discard_stage`）。
- 見本の `20-system.pasta`・`30-desktop.pasta` の入口と「つづきから」の条件、それを写した作例とテスト。
- マニュアルの、取っておいた演劇を捨てる時と控えの有無の文。

### Out of Boundary

- 触らないファイル: `pasta/checkpoint.lua`・`checkpoint_test.lua`・`pasta/act.lua`・`pasta/shiori/act.lua`・`pasta/shiori/event/init.lua`・`novel_checkpoint_e2e_test.rs`。
- `call-jump.md` の「戻った時に起きること」（`checkpoint-absent-actor-look` が直す）。
- 走り方が移る時に `held` を作る・捨てる条件（`on_mode_arrive` の分岐、`leave_setting`、`confirm_return`）。
- `CHECKPOINT.latest` の答え。③・⑤の設定でも、今と同じく演劇の控えを返す。

### Allowed Dependencies

- `slot.lua` の中の `slots_table`・`valid`（スロットの有無の判定は `slot_info` と同じ関数を使う）。
- `pasta.play` の `PLAY.MODE`、`pasta.store` の `STORE.play`、act の `_play_mode`・`_play_held_op`（`GLOBAL.stage_resume` と同じ依存）。
- `pasta.builtin` の `BUILTIN.definer`（組み込みの印を付ける窓口）。
- 新しい crate・Lua モジュール・設定の項目は足さない。

### Revalidation Triggers

- `PlayHeld` の欄か、`act._play_here` を入れる時が変わる → ①〜⑤のテストを見直す。
- スロットの形の検査 `valid` が変わる → `＠スロット情報` と `＠保存数` の両方が変わる。
- `GLOBAL` の名前を足す・消す → `builtins.rs`・`validate_scenes_test.rs`・`novel_static_test.rs`・`debug/validate.md` を同時に直す。
- 見本の辞書を変える → ノベルの部の作例と references を同時に直す。
- `scene-anchor-link` に知らせること: この spec は `pasta/play.lua` の 12〜16 行と 80〜88 行、`shiori/event/play.lua` を変える。あちらはどちらも触らない約束なので、並べて進められる。

## Architecture

### Existing Architecture Analysis

- 値を返す組み込みの関数は、`BUILTIN.definer` 越しに `GLOBAL` へ英字と日本語の 2 つの名前で置く（`slot.lua` 168〜177 行の `slot_info`）。この形をそのまま使う。
- 演劇から設定へ着くと、`PLAY.on_mode_arrive`（`play.lua` 80〜87 行）が表を作って `act._play_held_op` に入れる。1 本を返した応答が確定すると、`confirm`（412 行）が同じ表を `STORE.play.held` に置く。
- 着いた瞬間に `act._play_here` が無ければイベントで、在れば `＞` で着いている。確定した後の表には、この違いが残らない。
- `STORE.play` は保存されない。

### Architecture Pattern & Boundary Map

今ある層に関数を 2 つ足すだけなので、図は省く。依存の向きは `pasta.store` ← `pasta.play` ← `pasta.shiori.event.play` のままである。`slot.lua` は `pasta.shiori.event.play` に依存しない。

採らなかった形は、特殊な変数（`＄＊…`）で読む形である。保存ファイルに残るので起動の時に消す処理が要り、同じ事実を 2 か所に持つ（`research.md` の案 B）。

### Technology Stack

| Layer | Choice | Role |
| ----- | ------ | ---- |
| ランタイム | Lua（LuaJIT 2.1、`pasta_scripts`） | 2 つの関数と欄 1 つ |
| 検査 | Rust（`pasta_check`） | 組み込みの名前の表 |
| 見本・文書 | Pasta DSL・mdBook・Node のスクリプト | 書き直しと生成。新しい依存は無い |

## File Structure Plan

新しいファイルは作らない。

### Modified Files

ランタイム（`crates/pasta_lua/pasta_scripts/pasta/`）

- `play.lua` — 12〜16 行の `PlayHeld` に `by_event` を足す。81〜87 行で値を入れる。
- `shiori/event/play.lua` — `GLOBAL.held_stage` を 154 行の後に足す。頭の説明（7 行の後）に 1 行足す。
- `shiori/event/slot.lua` — `GLOBAL.save_count` を 177 行の後に足す。頭の説明（7 行の後）に 1 行足し、2 行目の「情報」を「情報・保存数」にする。`discard_stage` を足し、`slot_load` の控えの無い枝と `slot_clear` の `CHECKPOINT.discard(act, "clear")` を、これに替える。

検査（`crates/pasta_check/`）

- `src/validate/builtins.rs` — `GLOBAL_NAMES` を 30 個から 34 個にする。`"stage_resume"` の後に `"中断中の演劇"`・`"held_stage"`、`"slot_info"` の後に `"保存数"`・`"save_count"` を置く。5〜9 行の説明にも 2 つを足す。
- `tests/validate_scenes_test.rs` — `builtin_names_are_listed`（428 行）の並びに同じ順で 4 つ足す。新しい名前のテストを 1 つ足す。

見本（`crates/pasta_sample_ghost/`）

- `ghosts/hello-novel/ghost/master/dic/20-system.pasta`・`30-desktop.pasta` — 「見本の辞書」のとおり。
- `tests/novel_static_test.rs` — 130 行の `30` を `34` にする。
- `tests/novel_system_test.rs`・`tests/novel_story_test.rs` — 「Testing Strategy」のとおり。

Lua のテスト（`crates/pasta_lua/tests/`）

- `lua_specs/slot_event_test.lua`・`lua_specs/play_event_test.lua`・`novel_talk_flow_e2e_test.rs` — テストを足す。

マニュアル（`book/src/`）と生成物

- `grammar/call-jump.md`・`grammar/block-structure.md`・`novel/system-screens.md`・`novel/screen-builder.md`・`lua/script-api.md`・`debug/validate.md`・`internals/shiori.md`・`internals/talk-output.md`・`internals/execution-model.md` — 「マニュアル」のとおり。
- `.claude/skills/pasta-ghost-authoring/references/`・`.claude/skills/pasta-lua-coding/references/` — `node book/tools/gen-skill-refs.mjs` で作り直す。手では直さない。
- `doc/TEST_COVERAGE.md` — 152 行と 204 行の説明に、足したテストを書く。204 行の「4テスト」も、足した後の数にする。

`novel-terms.md` は要件の議論で直してあるので、触らない（5.1）。

## Requirements Traceability

| Requirement | Summary | Components | 確かめ |
| ----------- | ------- | ---------- | ------ |
| 1.1, 1.2, 1.3, 1.4 | 数を返す・全部のスロットを数える・0・崩れた物を数えない | `GLOBAL.save_count` | `slot_event_test.lua` |
| 1.5 | `＠スロット情報` と同じ判定 | `slots_table`・`valid` を共用 | 同上 |
| 1.6 | `＆＄保存数` で選択肢を出し分ける | 今の `conds_met`（変えない） | `novel_boot_title_test.rs`・e2e |
| 1.7 | どの走り方でも同じ値で、何も変えない | `save_count` は走り方も act も見ない | `slot_event_test.lua` |
| 2.1, 2.2, 2.3, 2.4, 2.5 | ①②は `1`、③④⑤は値なし | `held_stage`・`by_event` | `play_event_test.lua` |
| 2.6 | 最初のアクション行より前でも同じ値 | `act._play_held_op` を先に見る | `play_event_test.lua`・e2e |
| 2.7 | 設定でなければ値なし。失敗の表記なし | `held_stage` の走り方の確かめ | `play_event_test.lua` |
| 2.8 | 起動し直すと値なし | `STORE.play` は保存されない | e2e |
| 2.9 | 選択肢と `＞` の飛び先の条件に使える | 今の `conds_met`（変えない） | e2e・見本のテスト |
| 2.10 | 呼んでも何も変えない | `held_stage` は読むだけ | `play_event_test.lua` |
| 3.1, 3.3 | 設定の間では残り、演劇・トークへ移ると捨てる | 今の `on_mode_arrive`・`leave_setting`（変えない） | `play_event_test.lua` |
| 3.5 | スロットの消去と、控えの無いスロットの読込で捨てる | `discard_stage` | `slot_event_test.lua`・`novel_system_test.rs` |
| 3.2 | タイトルへ移った後にメニューから戻れる | 同上と見本の `＊入口` | `novel_system_test.rs` |
| 3.4 | マニュアルの文を直す | 「マニュアル」の表 | `gen-skill-refs --check`・読み合わせ |
| 4.1 | 「つづきから」の条件 | `＊タイトル` | `novel_boot_title_test.rs` |
| 4.2, 4.3 | ボタンと Esc の行き先 | `＊OnMouseClick`・`＊OnKeyPress`・`＊入口` | `novel_system_test.rs`・`novel_desktop_test.rs` |
| 4.4 | 演劇の無い時にメニューを開く道が無い | `＊入口`・今の「やめる」の枝 | `novel_system_test.rs` |
| 4.5, 4.6 | 回り道を消す・Lua を使わない | 見本の辞書 | `novel_static_test.rs`・差分の確かめ |
| 4.7 | 項目の行き先と右クリックは今のまま | 変えない枝と `＆＄ｒ５＝０` | 今の総当たりのテスト・右クリックのテスト |
| 5.1 | 用語表 | 済み | — |
| 5.2 | 知らない名前と報告しない | `GLOBAL_NAMES` | `validate_scenes_test.rs`・`validate_parity_test.rs` |
| 5.3, 5.4 | 文法の章・作例 | 「マニュアル」の表 | `novel-check`・`link-check` |
| 5.5 | references を作り直す | `gen-skill-refs.mjs` | `gen-skill-refs --check` |
| 6.1 | 数え方のテスト | `slot_event_test.lua` | — |
| 6.2 | ①〜⑤と、タイトルへ移った後のテスト | `play_event_test.lua` | — |
| 6.3 | `＊鍵さがし` の②のテスト | `novel_story_test.rs` | — |
| 6.4 | 演劇の無い時の入口のテスト | `novel_system_test.rs` | — |
| 6.5 | 前方一致と完全一致 | `novel_talk_flow_e2e_test.rs` | — |
| 6.6 | x86 と x64 | 「走らせ方」 | — |

## Components and Interfaces

| Component | 置き場 | Intent | Req |
| --------- | ------ | ------ | --- |
| `GLOBAL.save_count` | `shiori/event/slot.lua` | 保存のあるスロットの数を返す | 1.1〜1.7 |
| `discard_stage` | `shiori/event/slot.lua` | 控えと、取っておいた演劇を捨てる | 3.5 |
| `PlayHeld.by_event` | `pasta/play.lua` | イベントで設定へ着いたかを覚える | 2.2〜2.5 |
| `GLOBAL.held_stage` | `shiori/event/play.lua` | 演劇中断で取っておいた演劇があるかを返す | 2.1〜2.10 |
| 組み込みの名前 | `builtins.rs` | 4 つの名前を知らせる | 5.2 |
| 見本の辞書 | `20-system.pasta`・`30-desktop.pasta` | 回り道の無い画面 | 4.1〜4.7 |
| マニュアル | `book/src/` | 2 つの読みと、直した文 | 3.4, 5.3〜5.5 |

### ランタイム

#### GLOBAL.save_count（保存数）

```lua
--- 保存数: 保存のあるスロットの数（自動保存と名前のスロットも 1 つと数え、形の崩れたスロットは数えない）
---@return integer
function GLOBAL.save_count()
    local n = 0
    for _, entry in pairs(slots_table(false)) do
        if valid(entry) then n = n + 1 end
    end
    return n
end

GLOBAL["保存数"] = GLOBAL.save_count
```

- 引数は読まない。頭出しの間も答える（`slot_info` と同じ）。
- `pasta_slots` が無ければ 0 を返す。表でなければ、`slots_table` が今と同じ警告をログに 1 回出し、0 を返す。どちらも失敗の表記は出さない。
- `valid` は、控えの無いスロット（`here` が無い）を真とし、シーンが登録に在るかを見ない。1.5 のかっこの 2 つはこれで満たす。

#### discard_stage（ファイルの中だけの関数）

```lua
-- 控えと、演劇中断で取っておいた演劇を捨てる（組み立て中の 1 本にも、捨てた演劇を置き直させない）
local function discard_stage(act)
    CHECKPOINT.discard(act, "clear")
    STORE.play.held = nil
    act._play_held_op = nil
    if act._play_pending then act._play_pending.held_op = nil end
end
```

- 控えを捨てて演劇だけを残すと、前の演劇が、読み込んだか消した後のスロット変数で続く。`＞スロット保存` は、場所の無いスロットを書く。控えのあるスロットの読込は、今も両方を捨てる（`checkpoint.lua` の `settle`）。
- 捨てた後の `＞演劇再開` は、トークの走り方へ戻る（`stage_resume` の「取っておいた物が無い時」の道）。
- `slot.lua` は今 `pasta.store` を読み込んでいないので、`STORE` の `require` を 1 行足す。
- `CHECKPOINT.discard` の中では捨てない。`checkpoint.lua` は同じウェーブの `checkpoint-absent-actor-look` が持つためと、`settle` は既に自分で捨てているためである。
- 演劇・トークの走り方で呼んだ時は、捨てる物が無いだけで、害は無い。

#### PlayHeld.by_event

`play.lua` 80〜87 行を次の形にする。分岐の条件と、入れるほかの欄は変えない。

```lua
    if act._play_mode == PLAY.MODE.SETTING and before ~= PLAY.MODE.SETTING then
        local play = store().play
        -- 最後の行の ＞ で着いた時は act に前のシーンが在るので、演劇の待ちを取っておかない
        local by_event = act._play_here == nil
        local held = { mode = before or play.mode, here = act._play_here or play.here, by_event = by_event }
        if by_event and play.wait ~= nil then
            held.co, held.wait, held.here = store().co_scene, play.wait, play.here
        end
        act._play_held_op = held
```

型の注釈に `---@field by_event boolean        イベントで設定へ着いたか（最後の行の ＞ で着いた時は偽）` を足す。

着いた時の値と、読みの答えは次のとおりである。

| 状況 | `mode` | `wait` | `by_event` | `＠中断中の演劇（）` |
| ---- | ------ | ------ | ---------- | -------------------- |
| ① 1 本を待つ間のイベント | 演劇 | 在る | 真 | `1` |
| ② 演劇のシーンが終わった後のイベント | 演劇 | 無い | 真 | `1` |
| ③ 演劇のシーンの最後の行の `＞` | 演劇 | 無い | 偽 | 値なし |
| ④ トークの走り方からのイベントか `＞` | トーク | 無い | 真か偽 | 値なし |
| ⑤ 演劇のローカルシーンの最後の行の `＞` | 演劇 | 無い | 偽 | 値なし |

表がその後どうなるかは、今のままである。

| 起きたこと | `act._play_held_op` | `STORE.play.held` |
| ---------- | ------------------- | ----------------- |
| 設定の 1 本を返して確定した | 同じ表のまま | `confirm` が同じ表を置く |
| 設定の 1 本を待つ間に、イベントで設定のシーンへ着いた | 新しい act なので無い（走り方は設定から設定なので作らない） | 残る |
| 設定から `＞` で別の設定へ移った | 残る | 残る |
| 設定から `＞` で演劇かトークへ移った | `nil` になる | 移った先の 1 本の確定で `nil` になる |
| 同じ act で、演劇へ移ってからまた設定へ移った | 移った後の演劇で作り直す（`by_event` は偽） | 確定で作り直した表に替わる |
| `＞演劇再開` | `nil` になる | 演劇の 1 本の確定か `confirm_return` で `nil` になる |

演劇の選択肢のジャンプ先に設定のグローバルシーンを直に書いた時は、選択肢のイベントで着くので②と同じになる。演劇の待ちは `PLAY_EVENT.observe` が先に消している。ローカルシーンの枝から `＞` で移った時は⑤になる。直に着いた時も `1` とする（設計の議論で決めた）。控えはあるので保存は正しくできる。「演劇へ戻る」では何も出ず、元の選択肢は出直さない（今の `＞演劇再開` のまま）。

#### GLOBAL.held_stage（中断中の演劇）

```lua
--- 中断中の演劇: 設定の場面で、演劇中断で取っておいた演劇があれば 1（無い時と、設定の間でない時は nil）
---@param act ShioriAct
---@return integer|nil
function GLOBAL.held_stage(act)
    local MODE = require("pasta.play").MODE
    if (act._play_mode or STORE.play.mode) ~= MODE.SETTING then return nil end
    local held = act._play_held_op or STORE.play.held
    if held and held.mode == MODE.STAGE and held.by_event then return 1 end
    return nil
end

GLOBAL["中断中の演劇"] = GLOBAL.held_stage
```

- 先に走り方を見る。設定から同じ act で演劇へ移った後は、`STORE.play.held` に前の表が残っていても値なしになる（2.7・3.3）。
- `act._play_held_op` を `STORE.play.held` より先に見る（`stage_resume` の 125 行、`CHECKPOINT.latest` の 157 行と同じ順）。設定へ着いた act の最初の 1 本が確定する前でも、正しい値を返す（2.6）。
- `by_event` だけでなく `mode` も見る。④のイベントでは `by_event` も真になるためである。
- act にも `STORE` にも書かない。失敗の報告もしない。

### 検査

`pasta_check` は、式の `＠名前（）` の名前を検査していないので、2 つの読みを式で使うだけなら、今でも報告は出ない。`GLOBAL_NAMES` に足すのは、`＞保存数` の形でも知らない名前とせず、実物の `GLOBAL` との一致テスト `builtin_names_match_runtime` を通すためである。

足した名前で始まるシーンには `scene-shadows-builtin` の注意が出るようになる。見本・ひな形・マニュアルの辞書を調べ、`保存数`・`中断中の演劇`・`save_count`・`held_stage` で始まるシーンの名前は無かった。見本の `＊保存画面` は当たらない。

### 見本の辞書

#### 20-system.pasta

`＊タイトル` は、15 行と 19 行を替え、41〜45 行の 2 つのローカルシーンを消す。

```pasta
＊タイトル
　＄保存数＝＠保存数（）
　メニュー：＠ボタン
　女の子：＠笑顔　ようこそ。どうする？
　＠？はじめから
　＠？つづきから　＆＄保存数
　＠？設定
　＠？デスクトップで過ごす
　＠？終わる
　！select

　・はじめから
　　＞スロット消去
　　＞放課後

　・つづきから
　　＞読込画面（「タイトル」）

　・設定
　　＞設定画面（「タイトル」）

　・デスクトップで過ごす
　　＞デスクトップ

　・終わる
　　＞お別れ
```

50〜54 行の 2 つの入口を、次に替える。

```pasta
＃ メニューのボタンと Esc：取っておいた演劇があればメニュー、無ければタイトルを開く
＊OnMouseClick　＆＄ｒ４＝Menu　＆＄ｒ５＝０
　＄演劇＝＠中断中の演劇（）
　＞入口

＊OnKeyPress　＆＄ｒ１＝２７
　＄演劇＝＠中断中の演劇（）
　＞入口

＊入口　＆優先：１　＆＄演劇
　＞メニュー

＊入口
　＞タイトル
```

代入の行は `＊入口` の中へ移せない。`＊入口` の行の条件は、シーンを選ぶ時に評価されるためである。

`＊読込画面` は、116 行の注釈を次に替え、154〜158 行の 2 つのローカルシーンを消す。

```pasta
＃ 演劇の無い時にメニューを開くと場所の無いスロットを保存できてしまうので、タイトルから開いた時の「やめる」はタイトルへ戻す
```

今の注釈の「タイトルから開いた時はメニューへ行かせない」は、書き直した後は正しくない。演劇 → メニュー → タイトル → 読込画面と進んだ時は、ボタンでメニューが開く。わけは残るので、「やめる」の枝の説明に絞る。117 行の注釈は変えない。

`＊設定画面` は、202〜206 行の 2 つのローカルシーンを消す。ほかのシーンは変えない。

#### 30-desktop.pasta

1 行目を次に替え、3〜7 行の `＆優先：１` の 2 つの入口を消す。ほかは変えない。

```pasta
＃ いつもの反応：トークの走り方の間のデスクトップの一言
```

トークの走り方の間も、`20-system.pasta` の `＊OnMouseClick`・`＊OnKeyPress` が選ばれ、④なので `＞タイトル` へ行く。ボタンの Reference3 は 2 なので、`＆＄ｒ３＝０`・`＆＄ｒ３＝１` の一言とは重ならない。

#### 名前の重なり

- 見本の 3 つの辞書に、`入口` という名前のシーン・ローカルシーン・選択肢は無い。`入口` で始まる名前も無い。`pasta.toml` に `[scene.alias]` も無い。`＞入口` は 2 つの `＊入口` だけに当たる。
- `・保存` と `＄保存数` は、シーンと変数なので重ならない。
- `pasta_check validate` の `cond-var-unassigned` は `＄＊` の変数だけを見るので、`＆＄演劇` に注意は出ない。`validate_cli_test.rs` の「hello-novel は誤り 0 件・注意 0 件」のテストは、期待を変えずに通る。

### マニュアル

| 章と節 | 直すこと |
| ------ | -------- |
| `grammar/call-jump.md`「特殊な呼び出し」（484〜490 行の表） | `＠中断中の演劇（）`／`＠held_stage（）` と `＠保存数（）`／`＠save_count（）` の 2 行を足す |
| 同「演劇再開」（677 行） | 「演劇が待っていない時」に②・③・⑤も含める。かっこの中を「演劇のシーンが終わった後・最後の行の `＞`・トークの走り方から設定を開いた時」とする |
| 同 新しい節「中断中の演劇」（「演劇再開」の後） | 返す値、①〜⑤の表（②に、演劇の選択肢から設定のグローバルシーンへ直に着いた時も含める 1 文）、`＞入口` の例、設定の間を移っても答えが変わらないこと、設定でなければ値なし、起動し直すと値なし、Lua の名前 |
| 同「スロットの保存と読込」（738 行の表、782〜783 行、817 行の後、856 行） | 表に 1 行。**保存数**の段落（数える物・数えない物・0・`＆＄保存数` の例）。控えの文（下）。737・792・804 行の、消去と控えの無いスロットの読込が捨てる物に「取っておいた演劇」を足す。解決される名前 |
| `grammar/block-structure.md`「再生モード」の「設定と演劇中断」（874・885・886 行） | 下の文にする |
| `novel/system-screens.md` | 19〜240 行の作例を辞書と同じ字にする。246・247・259 行の開き方、267・269 行の文を直し、入口の分け方の 1 項目を足す |
| `novel/screen-builder.md`（41〜47 行・60 行） | 作例を `＊OnMouseClick` の 3 行にし、`＞入口` の先を `system-screens.md` へのリンクで示す。60 行は「取っておいた演劇が無い時はタイトルが開く」を足す |
| `lua/script-api.md`（686〜701 行） | 4 つの名前の行を足す。701 行の「6 つの名前」を「中断中の演劇を足した 8 つの名前」に、「8 つの名前」を「10 の名前」にする |
| `debug/validate.md`（185 行） | 4 つの名前を足す |
| `internals/shiori.md`（117・122・435・537・542〜555 行） | 2 つの関数の置き場と動作を足す |
| `internals/talk-output.md`（449 行） | `held` の欄に「イベントで着いたか（`by_event`）」を足す |
| `internals/execution-model.md`（115 行） | 取っておいた続きを捨てる時に、`＞スロット消去` と、控えの無いスロットの `＞スロット読込` を足す |

動きの決まりを直す文は、次の字にする。

- `block-structure.md` 874 行: 「演劇の間に、イベントで設定のシーンへ着くと、演劇中断になる。演劇の再生位置・待っていた 1 本・続きを、捨てずに取っておく。演劇のシーンが終わって反応を待つ間も同じで、この時は待っていた 1 本と続きは無い。」
- 同 885 行: 「`＞演劇再開` でなく最後の行の `＞` で演劇かトークの走り方のシーンへ移ると、取っておいた演劇を捨て、移った先の走り方で続ける。別の設定のシーンへ移った時は捨てない。」
- 同 886 行: 「演劇のシーンか、そのローカルシーンから、最後の行の `＞` で設定のシーンへ移った時は、ただの飛び先で、演劇中断にしない。」
- `call-jump.md` 782 行: 「設定のシーンで書くと、前の 1 本を返してから、設定へ入る前に演劇で最後に見せた 1 本の始まりの控えを書く。演劇から最後の行の `＞` で着いた設定でも同じである。」
- 同 783 行: 「トークの走り方と、そこから開いた設定では、控えが無い。スロット変数と日時だけを書く。」
- `system-screens.md` 267 行: 「演劇の間にメニューを開くと、演劇中断になる。演劇の再生位置・待っていた 1 本・続きは、捨てずに取っておかれる。」
- 同 269 行: 「タイトルや設定画面など、設定の走り方のシーンへ `＞` で移っても、取っておいた演劇は残る。演劇かトークの走り方のシーンへ移ると、捨てられる。」

`call-jump.md` の「つづきから」（824〜841 行）は、1 つのスロットの表題を使う例なので変えない。「戻った時に起きること」（843〜854 行）は触らない。`system-screens.md` の 253・258 行は、直した後も正しいので変えない。

## Error Handling

- 2 つの読みに、作者の書き方の誤りは無い。余分な引数は読まない。
- 外から書き換えられて壊れた `pasta_slots` は、今と同じ警告をログに出し、保存が無いのと同じに扱う。
- 新しいログ・失敗の表記は足さない。

## Testing Strategy

### Lua のテスト

- `slot_event_test.lua` に「保存数」の `describe` を足す（6.1）。
  - `pasta_slots` が無い時は 0、番号だけの時は 2、自動保存だけの時は 1、番号・自動保存・名前のスロットが混ざる時は 3。
  - 形の崩れた 3 種（日時が無い・`here` が欠けている・文字列）は数えない。控えの無いスロットと、シーンが登録に無いスロットは数える。
  - `pasta_slots` が表でなければ 0 で、警告が 1 回出る。
  - 走り方が演劇・設定・トークの act で同じ値になり、`pasta_slots` と `STORE.play` が変わらない。頭出しの間も答える。
  - 163 行の「名前で在る」のテストに `保存数` の一致を足し、テストの名前の「3 つの関数が」を 4 つに直す。
- `slot_event_test.lua` に、捨てることのテストを足す（3.5）。①で開いた設定のシーンで `＞スロット消去` を呼ぶ時と、控えの無いスロットを読み込む時の 2 つ。最初のアクション行の前で呼ぶ時と後で呼ぶ時のどちらも、`＠中断中の演劇（）` が値なしになり、次の 1 本が確定した後も `STORE.play.held` が無い。読み込めないスロット（保存が無い）では残る。
- `play_event_test.lua` の「設定の走り方・演劇中断・演劇再開」に足す（6.2）。設定のシーンは、最初のアクション行の前と後で読んで値を残す。
  - ①〜⑤の 5 つ。②は、演劇の 1 本を `OnPlayNext` で進めて終わらせてから設定を開く。⑤は、`local_scene` の `OnKeyPress` から設定へ移る。
  - 演劇の選択肢から、設定のグローバルシーンへ直に着いた時も `1`。
  - ①で開いた設定から、`＞` で 2 枚目の設定へ移った後と、そこへ別のイベントで設定が開いた後も `1`。`STORE.play.held` が同じ表のまま（3.1）。④から移った後は値なしのまま。
  - 設定から演劇へ移った後の同じ act では値なし。その演劇の 1 本を待つ間に開いた設定では `1`（3.3）。
  - トーク・演劇のシーンでは値なしで、失敗の表記が出ない（2.7）。呼ぶ前と後で `held` と走り方が同じ（2.10）。

### 辞書から応答までのテスト（6.5）

`novel_talk_flow_e2e_test.rs` に足す。`load_ghost` は `pasta.toml` の末尾へ足す文字列を受ける形に分け、今の 4 つのテストは空の文字列で呼ぶ。足すテストは、空の文字列（前方一致）と `[scene]` の `match = "exact"` の 2 通りで同じ筋書きを走らせる。

- 辞書は、2 つの読みを最初の行で読み、`＆＄保存数`・`＆＄演劇` の選択肢を出す設定のシーンと、`＞入口` で分ける設定のシーンを持つ。
- 起動の直後は、どちらの選択肢も出ず、`＞入口` は `＆優先：１` の無い方へ行く。
- 演劇の 1 本を待つ間は「演劇へ戻る」が出て、`＞入口` は `＆優先：１` の方へ行く。スロットへ保存した後は「つづきから」も出る。
- 起動し直すと、「つづきから」は出て「演劇へ戻る」は出ない（2.8）。

### 見本のテスト

期待が変わるのは、次の 3 つである。

| 今のテスト | 新しい期待 |
| ---------- | ---------- |
| `novel_system_test.rs` の `load_screen_swallows_button_and_escape`（406 行） | 演劇 → メニュー → タイトル → 読込画面の順に開くので、ボタンも Esc もメニューを開く |
| 同 `mode_screen_opened_from_the_title_swallows_button_and_escape`（421 行） | 同じ順で設定画面を開くので、ボタンも Esc もメニューを開く |
| `novel_static_test.rs` の `names.len() == 30`（130 行） | `34` |

上の 2 つは、次の 2 つのテストに置き換える。

- `button_and_escape_open_the_menu_while_a_stage_is_held`: 演劇からメニューを経てタイトル・読込画面・設定画面を開き、ボタンと Esc のそれぞれでメニューが開く。タイトルからの組では「演劇へ戻る」を選び、「どうしたの？」の行が出る（3.2・4.2）。
- `button_and_escape_open_the_title_without_a_stage`: スロット 1 に保存してから起動し直し、タイトル・読込画面・設定画面を開く。ボタンと Esc のそれぞれでタイトルが開き、`save.toml` の中身がイベントの前と同じである（4.3・4.4・6.4）。設定画面では、選択肢を待つ間のほかに、「オートにしたよ。」の 1 本を待つ間も確かめる。ローカルシーンの行を待つ間は、今の見本の拾うローカルシーンが選ばれず、メニューが開いて場所の無いスロットを保存できるためである。

ほかに足すテストは 3 つである。

- `novel_system_test.rs`: 場所の無いスロットを 1 つ置いて起動し、演劇 → メニュー → 読込画面でそのスロットを読み込む。着いたタイトルで Esc を押すとタイトルが開き、メニューも保存画面も開かない（3.5・4.4）。
- `novel_story_test.rs`: `＊鍵さがし` の「二人のどこかを押して」の 1 本を進めて 204 にし、メニューのボタンでメニューを開く。「演劇へ戻る」を選ぶと 204 で走り方が演劇になる。男の子の Body を押すと、鍵が見つかって廊下の選択肢まで進む（6.3）。
- `novel_system_test.rs` の右クリックのテスト（391 行）に、起動のタイトルでボタンを右クリックしても画面が出ないことを足す（4.7）。

次のテストは、期待を変えずに通ることを確かめる: 項目の総当たり（212〜324 行）、演劇の間のボタンと Esc（359 行）、トークの走り方の間のボタンと Esc（`novel_desktop_test.rs` 236 行）、「つづきから」の出し分け（`novel_boot_title_test.rs` 27 行）。

### 検査のテスト

- `validate_scenes_test.rs`: 名前の並びに 4 つを足す。2 つの読みを要件の冒頭の形で使った辞書で、報告が 0 件になるテストを足す。`＞` で 4 つの名前を呼ぶ形は、今の `call_to_play_builtin_is_found` と `call_to_slot_builtin_is_found` に足す（5.2）。
- `node book/tools/gen-skill-refs.mjs --check`・`link-check.mjs`・`novel-check.mjs` が 0 で終わる（5.4・5.5）。

### 走らせ方（6.6）

- x64: `cargo test --all`。
- x86: 手元では `cargo test --target i686-pc-windows-msvc -p pasta_lua -p pasta_check -p pasta_sample_ghost` を走らせる。CI の `build.yml` は、x86 と x64 の両方で `cargo test --all --target …` を走らせる（63 行）。
- 期待は x86 と x64 で同じである。分けるテストは無い。

## 実装の順

1. ランタイムの 2 つの関数・`by_event`・`discard_stage`、`GLOBAL_NAMES`、Lua・e2e・検査のテスト。`novel_static_test.rs` の数もここで直す。
2. 見本の辞書と見本のテスト。1 が要る。
3. マニュアル・references・`TEST_COVERAGE.md`。作例は 2 の辞書と同じ字にする。

2 だけを入れると `novel-check` が落ちるので、2 と 3 は同じ PR に入れる。
