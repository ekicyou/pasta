# ギャップ分析: novel-checkpoint-rollback

- 日付: 2026-12-09
- 基準: ブランチ `claude/novel-checkpoint-rollback-b81ea3`（`eeb2e041`。main `fa6cfff5` の上）
- 入力: `requirements.md`（承認前）・`brief.md`・`provisional-design.md`・`provisional-design-validation.md`・`merged-novel-save-slots/`・steering（`product.md`・`tech.md`・`structure.md`・`novel-terms.md`）
- やり方: `kiro-validate-gap`。コードの主張は、引いたファイルを開いて確かめた。外の依存の調べ物は要らなかった（新しいクレートも npm も足さない見込み）。判断はせず、案と論点を並べる。

## 1. まとめ

- **口の多くは揃っている。** `novel-talk-flow` が `PLAY.on_seek`・`PLAY.on_stage_start`・`PLAY.mode_for_restore`・`FRAME.return_script`・`STORE.play`（`mode`・`here`・`line`・`wait`・`held`）を置き、`scene-stage-attributes` が `PILLAR.on_arrive`（仮・確定・取り消し）と `PILLAR.apply`（ロードの口）を、`cue-command-runtime` が `CUE.snapshot_actor`・`restore_actor`・`push_actor_state` を置いた。`on_seek`・`on_stage_start`・`mode_for_restore`・`return_script` は、テストのほかに受け手も呼び手も無い（この spec が最初の利用者）。
- **足りない物**: 1 本ごとに控えを取る時機の口（今の口は「区切りで捨てるか」を聞くだけで、控えを 1 本に結んで確定まで運ぶ道が無い）・表情と着せ替えを全部書く道・頭出しの間に組み立ての副作用（続きの決まりの欄・外見の記録・出口の確定の控え）を止める道・スロット変数の写しと戻し・TOML に書けるかを Lua から確かめる道・スロットの関数 4 つと読む関数・見出しの属性・失敗の表記の札。
- **案**: A（今のファイルに書き足す）・B（新しいモジュールを今の口にだけ登録する）・C（新しいモジュール＋`play.lua`・`play_frame.lua`・`appearance.lua`・`shiori/act.lua` へ小さな口を足す）。B だけでは控えを確定まで運べないので、C が現実的である。頭出しを「読込の要求の中で走らせる」か「続きのイベント（2 本目）の要求で走らせる」かが、設計の最大の分かれ目になる。
- **要件の仮定と食い違う事実**が在る（5 章）。大きいもの: 届かなかった応答は Lua から見分けられない（A-9）・`STORE.actor_spots` は `pasta.toml` の既定の割り当てを含む（A-16）・`＞演劇再開` が今書くのは待っていた 1 本の「終わり」の位置などで、表情は書かない（A-7）・SSP では位置を既定へ戻すタグが無い（A-6）・シーンの頭の代入と着いた時の控えの順番（A-1・Requirement 5.2）・トークからの読込で演劇が始まった知らせが読み込んだ控えを捨てる（Requirement 8.1 と 8.2）。
- **規模と危うさ**: L（1〜2 週）・High。頭出しは誰も動かしていない（コルーチンの中で受け手から 1 本目を返すか・失敗の時の巻き戻しの範囲）。

## 2. 今の状態（調べた事実）

### 2.1 再生の状態と口（`novel-talk-flow`）

| 物 | 所 | 事実 |
| --- | --- | --- |
| 状態 | `pasta/store.lua:96` | `STORE.play = { mode, line, seq }`。`here`・`wait`・`held` は確定の時に置かれる。保存しない |
| 1 本の頭 | `pasta/play.lua:243-269` | `PLAY.line` が、前の 1 本を最後の中身まで切って組み立て（`build_front`）、頭出しを聞き（`seeking`）、違えば `coroutine.yield` で止まる。再開の後に `_play_line` を 1 足し、新しい `_play_pending`（`mode`・`here`・`line`・`at`・`buf`・`held_op`）を作る |
| 頭出しの口 | `play.lua:219-230`・`448-452` | 受け手は `pcall(fn, act, p.here, p.line)` で、捨てる 1 本の組み立ての**後**に呼ばれる。走り方が設定なら受け手を呼ばずに偽（`play.lua:220`） |
| 確定 | `play.lua:349-409` | 出口の `PLAY.commit_returned` が、応答に入った 1 本だけを `confirm`。`play.wait` は欄を 1 つずつ書いて作る（`id`・`kind`・`raw`・`next_ms`・`actors`・`cues`・`here`・`line`・`mode`。`363-373`）。`actors` は確定の時の `CUE_STATE.snapshot(true)` |
| 演劇の始まり | `play.lua:382-384`・`454-458` | 確定の前の走り方がトークで、確定する 1 本が演劇なら `on_stage_start` の受け手を呼ぶ |
| 既読 | `play.lua:178-185`・`375` | 既読は確定の中でだけ付く（返さなかった 1 本は既読にならない） |
| 戻る時の 1 本目 | `pasta/play_frame.lua:115-118`・`173-174`・`284-288` | `FRAME.return_script(act, tokens, here, line)` は枠 `return` で組み、末尾は `\![raise,OnPlayNext,ID]` だけ。`no_wait`・`cue_instant` は変えない |
| 枠の欄 | `play_frame.lua:99-111` | `FRAME.open` は unit の欄を名前ごとに写す（知らない欄は枠に渡らない） |
| 後片付けの口 | `play.lua:413-420` | `PLAY.after_drive` は `act._stage_resume.co` が止まっていれば `STORE.co_scene` に置く（`＞演劇再開` 用。まだ始まっていないコルーチンも `suspended` なので置ける） |
| 読込の走り方 | `play.lua:444-446` | `mode_for_restore(declared)` は、宣言が在ればその値、無ければ演劇 |

### 2.2 組み立てと、その副作用

- `SHIORI_ACT_IMPL.build`（`pasta/shiori/act.lua:98-146`）は、組み立てのたびに `_spoke` を立て、`_on_speech` が在れば `＊チェイントーク中断` を走らせる（`98-113`）。続いて `PLAY.stage`・`PILLAR.stage`・`CUE_STATE.stage`・`CHOICE_TIMEOUT.stage` に控える（`137-146`）。
- `BUILDER.build(token, config, STORE.actor_spots, STORE.appearance)`（`shiori/act.lua:129`・`shiori/sakura_builder.lua:827-956`）は、**外見の記録と割り当てを、組み立ての中でその場で書き換える**（出口の確定を待たない）。残る命令の値（`CUE_STATE`）は出口で、返した物だけを確定する（`cue_state.lua:97-119`）。
- 応答に入ったかは、組み立てた文字列が応答の中に在るかの部分一致で見る（`cue_state.lua:97-101`）。空の文字列の控え（タグを出さない値。声の音量など）は、200・204 なら確定する（`cue_state.lua:113-114`・`shiori/act.lua:143-146`）。
- 出口の確定の順は `CUE_STATE` → `PILLAR` → `PLAY` → `CHOICE_TIMEOUT`（`shiori/entry.lua:111-114`）。だから `play.wait.actors` は、待っている 1 本の確定の**後**の値（その 1 本の終わりの位置など）になる。

### 2.3 柱と着いた時（`scene-stage-attributes`）

- `PILLAR.arrive` は `init_scene` から、`_call_depth == 0` で、`local_key` が在る時だけ呼ばれる（`pasta/act.lua:212-227`）。途中の行の `＞`（`call_restore`）は深さを 1 足すので着いたと数えない（`act.lua:818-820`）。Requirement 2.3 は今のままで成る。
- 「仮」は、シーンの関数の頭（最初のアクション行より前、シーンの頭の代入より前）で受け手へ渡る（`pillar.lua:197-224`）。受け手は `pcall` で包まれていない。「確定」「取り消し」は出口で渡る（`pillar.lua:442-458`）。
- `PILLAR.apply(act, global, local_key)` は残る命令と登録された柱だけを打ち、階層に無い残る物を止める（`pillar.lua:147-171`）。`＆見出し` のような、意味を知らず登録も無い名前は、柱として拾わない（`pillar.lua:45-47`・`88-97`）。

### 2.4 `＞演劇再開`（今の出し直し）

- `GLOBAL.stage_resume`（`pasta/shiori/event/play.lua:106-144`）は、`PLAY.flush` で設定の 1 本を先に返し、`held.wait.actors`（確定の時の値）で位置・大きさ・透明度・重ね順を書き（`127-131`）、`PILLAR.apply` で柱を打ち（`132`）、残る命令を書き（`133`）、素のトークンを組み直して `coroutine.yield` する。`act._stage_resume = held` で後片付けに続きを渡す（`142`）。
- 表情（サーフェス・着せ替え）と割り当て（`STORE.actor_spots`）は書かない。素のトークンを組み直す時に、話すアクターの切り替えで `APPEARANCE.restore` が差分を出すだけである。
- 走り方が設定でない時は、使い方の誤り（`MISUSE`）の表記を出す（`109-117`）。

### 2.5 アクター状態

- 外見の記録は `STORE.appearance = { actors, spots, owners, last_spots }`（`store.lua:69`）。`actors` はアクター名がキー、`spots` と `owners` は**スポットの番号（整数）がキー**である（`appearance.lua:151-158`・`551-565`）。
- `APPEARANCE.restore` は、スポットの表示中が分からなければ、覚えている表情と着せ替えを書く（`appearance.lua:386-403`・`530-543`）。全部書きの口は無い。「今は付いていて、戻り先では付いていない部品を 0 で打つ」道も無い。
- `STORE.actor_spots` は、読み込みの時に `pasta.toml` の `actor.spot` の既定で埋まる（`store.lua:125-134`）。組み立ての中で、アクター指定行が書き換える（`sakura_builder.lua:867-871`）。
- `CUE.push_actor_state`（`cue.lua:386-402`）は、位置（覚えた値が在る時だけ）・大きさ・透明度・重ね順を、同じ値でも出す印付きで積む。SSP の形では、大きさ・透明度の値なしは `100`、重ね順は `\![reset,zorder]` で既定へ戻せるが、**位置の値なしは何も出さない**（`shiori/cue_render.lua:150-173`）。表情の既定は `actor.surface`、着せ替えの既定は `actor.dressup`（`appearance.lua:377-383`・`422-433`）。

### 2.6 シーンの起こし方と続きの決まり

- 登録名の組から関数を引く口（`SCENE.get`・`SCENE.co_exec_registered`。`pasta/scene.lua:87-93`・`315-321`）と、属性を引く口（`SCENE.attrs`。`127-144`）が在る。登録名は読み込みの順の通し番号（`scene.lua:161-169`）。
- `SCENE.wrap` は、最初の再開で受けた act と残りの引数でシーンの関数を呼ぶ（`scene.lua:218-223`）。シーンの引数は `＄０`・`＄１`…（`book/src/grammar/call-jump.md:266-268`・`code_gen/scope_gen.rs:245`）。
- `EVENT.drive`（`shiori/event/init.lua:246-294`）は、再開の前に種類（resume・none・preempt・interrupt）を決め、interrupt なら `_on_speech` を掛ける。台詞の無い割り込みは、待っている続きを残す（`290`）。最後に `PLAY.after_drive`（`292`）。
- 止まっている場面の続きは `STORE.co_scene`、コールバック待ちは `CALLBACK.pending`（`shiori/event/callback.lua:29`）、選択肢の時間切れの飛び先は `STORE.choice_timeout`。

### 2.7 保存

- `pasta.save` は `@pasta_persistence.load()` の表そのもの（`pasta/save.lua`）。終了の時に、Rust がこの表を `save_table` で書く（`runtime/lifecycle.rs:22-40`）。予約の表 `pasta_slots` を足せば、終了の時の保存にも乗る。
- Lua から呼べる口は `load` と `save(data)` だけ（`runtime/persistence.rs:157-166`）。`save` は失敗すると `(nil, 文言)` を返す（`190-207`）。読めない保存ファイルを退避できなかった時は、そのランタイムでは保存しない（`SaveGate::Closed`。`614-631`）。
- 書けない値（関数・userdata・スレッド・循環・32 段を超える入れ子・文字列でないキー・UTF-8 でない文字列）は、そのキーだけ外して警告する（`persistence.rs:235-247`・`316`・`390-424`・`427-509`）。この物差しを Lua から当てる口は無い（`@toml` も `decode` だけ。`runtime/module_registry.rs:165-189`）。
- Lua の深い写し（`cue_state.lua:32-39` など）は循環を見ない。

### 2.8 届かなかった応答

- GET は 5 秒で打ち切り、ベースウェアへ 204 を返す（`pasta_shiori/src/actor/marshaling.rs:42`・`116-175`）。アクターの側の Lua は最後まで走り、自分の応答（200）で出口の確定をする（`shiori/entry.lua:111-114`）。**Lua は、応答が届かなかったことを知らない。** 今の `novel-talk-flow` も、届かなかった 1 本を確定する。

### 2.9 時計

- 仮想時刻に従う今の時刻は `CLOCK.now(req)`・`CLOCK.date(req)`（`pasta/shiori/clock.lua:185-214`）。演劇の続きのコルーチンでは `act.req` は最初の要求のままで、最後に再開した要求は `act._resume_req`（`shiori/act.lua:31`・`336`）。

### 2.10 組み込みの名前と検査

- 組み込みの関数は `GLOBAL` に日本語と英字の 2 つを置く（`shiori/entry.lua:20-50`・`shiori/event/play.lua:146-189`）。`pasta_check` の `GLOBAL_NAMES`（`crates/pasta_check/src/validate/builtins.rs:9-32`。今 22）と、実行時の `GLOBAL` の関数の名前を照らす一致テスト（`crates/pasta_check/tests/validate_parity_test.rs:1071-1093`）が在る。一致テストは読み込みの後の `GLOBAL` を数えるので、新しい関数を置くモジュールは、読み込みの道（`entry.lua` か `event/init.lua` の `require`）に入れる。
- 組み込みの名前で始まるシーンには注意が出る（`scenes.rs:189-204`・`builtins.rs:84-90`）。
- `＞名前（…）` と `＠名前（…）` は、どちらも `find_act_handler` の 5 段で引く。ローカルの辞書（2 段目）が `GLOBAL`（4 段目）より先なので、前方一致で合うローカルシーンが在れば、そちらが勝つ（`act.lua:406-444`）。`＠スロット見出し（１）` は、今の文法と検索で呼べる。
- 失敗の札（`pasta/failure.lua:11-29`）に、スロットが無い・スロットの形が崩れている・保存ファイルを書けない、に当たる札は無い。`BAD_NAME`（名前にならない値）・`SCENE_NOT_FOUND`（シーンが見つからない）・`MISUSE`（使い方の誤り）は在る。

### 2.11 言葉

- 用語表の決まり 4 で、英字の `stage` は演劇である（`novel-terms.md:171`）。一方、コードには「出口の確定まで控える」の意味で、`stage`（`PLAY.stage`・`PILLAR.stage`・`CUE_STATE.stage`・`CHOICE_TIMEOUT.stage`）と日本語の「控える」（`play.lua:314`・`cue_state.lua:5`・`pillar.lua:28-31`）が在る。用語表の「控え」（戻るための状態の写し。`novel-terms.md:120`）と、`git grep 控え` で混ざる。
- マニュアルの例が、すでに `＄＊スロット訪ねた数` を使っている（`book/src/grammar/block-structure.md:316`・`330`）。この spec の後は、スロット変数になる。

## 3. 要件と今の物の対応

札: **在る**（そのまま使える）・**足す**（今の物に書き足す）・**無い**（新しく作る）・**不明**（設計で調べる）・**制約**（今の形が縛る）。

| 要件 | 使える物 | 札と穴 |
| --- | --- | --- |
| 1.1 1 本ごとに控え | `PLAY.line` の pending を作る所 | **無い**: その時機の受け手が無い。`on_seek` は捨てる 1 本の組み立ての後に呼ばれ、`CUE_STATE` はまだその 1 本の値を確定していない |
| 1.2 控えの中身 | `act.var`・`pasta.save`・`STORE.appearance`・`STORE.actor_spots`・`CUE.snapshot_actor` | **足す**: シーンの引数（`＄０`…）が入っていない（決めること 5） |
| 1.3 並び | `STORE.actor_spots` | **制約**: 既定の割り当てを含む（5 章 2） |
| 1.5 N 行目 | `_play_pending.line` | **在る** |
| 1.6 切り離した写し | 深い写しの関数（循環を見ない） | **足す**: 循環の扱い |
| 1.7 書けない値 | Rust の物差し | **無い**: Lua から当てる口（決めること 7） |
| 2.1・2.2 着いた時 | `PILLAR.on_arrive`（仮・確定・取り消し） | **在る**。ただし置く時機（5 章 5） |
| 2.3 途中の `＞` | `_call_depth` | **在る** |
| 2.4 1 本の途中で着く | `PILLAR.cut`・`rejoin`（`pillar.lua:342-369`） | **在る** |
| 3.1 設定とトーク | `seeking` は設定で受け手を呼ばない | **在る**（トークは区切らないので控えの時機が来ない） |
| 3.2 演劇でない応答 | 出口の部分一致の確定 | **在る**（控えを unit に結べば乗る） |
| 3.3 確定をそろえる | `PLAY.commit_returned` → `confirm` | **足す**: `confirm` は `play.wait` を欄ごとに作るので、控えを運ぶ欄か口が要る |
| 3.4 届かなかった応答 | — | **制約**: 見分けられない（5 章 1） |
| 3.5 待っている間の書き換え | 写しを持つ | **在る**（写しにすれば成る） |
| 4.1〜4.5 いちばん新しい控え | `STORE.play.mode`・`held`・`wait` | **足す**: 演劇の間の「今の 1 本」が未確定の物を指すか（決めること 2） |
| 5.1 頭出し | `PLAY.on_seek`・`SCENE.co_exec_registered` | **足す**: 受け手・目当ての N 行目の持ち方。未検証（決めること 3） |
| 5.2・5.3 置く | — | **無い**: 置く口（スロット変数・ローカル変数・アクター状態） |
| 5.5 1 本目 | `FRAME.return_script`・`PILLAR.apply` | **足す**: アクター状態の全部書き |
| 5.6 2 本目 | `OnPlayNext` の受け口（`event/play.lua:194-198`） | **在る**（続きを `STORE.co_scene` に置けば） |
| 5.7 走り方は演劇 | `mode_for_restore` | **在る**（宣言がトークのシーンは、演劇の控えにならない） |
| 5.8 置き換え | `STORE.co_scene`・`play.wait`・`play.held`・`CALLBACK.pending`・`STORE.choice_timeout` | **足す**: 消す口（`CALLBACK.pending` と時間切れの飛び先は要件に名が無い） |
| 6.1 区切りへ答える | `PLAY.on_seek` | **在る** |
| 6.2 何もしない 4 つ | — | **足す**: `＞演劇再開` は `event/play.lua` の関数（演劇の間は誤りの表記を出す） |
| 6.3 既読 | 既読は確定でだけ付く | **在る** |
| 6.4 続きの決まり | `_spoke`・`_on_speech` | **無い**: 頭出しの組み立てで止める道 |
| 6.5 出力しない | 捨てる 1 本 | **在る**（出力は捨てる）。ただし外見の記録は進む |
| 7.1〜7.3 全部書き | `APPEARANCE.restore`・`CUE.push_actor_state` | **足す**: 表情と着せ替えの全部書き・部品の 0・位置の既定（SSP では無理） |
| 7.4・7.5 柱 | `PILLAR.apply` | **在る** |
| 7.6 記録をそろえる | — | **足す**: 1 本目の後の外見の記録と、頭出しで進んだ記録 |
| 7.7 演劇再開 | `GLOBAL.stage_resume` | **足す**（`novel-talk-flow` のファイル） |
| 8.1 演劇の始まりで捨てる | `PLAY.on_stage_start` | **在る**。ただしトークからの読込と食い違う（5 章 6） |
| 8.4 終了で捨てる | メモリだけ | **在る** |
| 9.1〜9.6 スロット変数 | `pasta.save` | **無い**: 写す口・戻す口（新しいモジュール） |
| 10 保存 | `@pasta_persistence.save` | **足す**: 関数・日時・予約の表 |
| 11 読込 | 戻り方 | **無い**: 関数・確かめの順・失敗 |
| 11.4・11.5・10.6 失敗 | `FAILURE.report` | **不明**: 札（決めること 19） |
| 12 消去 | — | **無い** |
| 13 読む関数・`＆見出し` | `SCENE.attrs`・`GLOBAL` | **無い**: 関数・属性の名前 |
| 14 置き場所 | `pasta.save` の中・終了の時の保存 | **在る**（キーは文字列にそろえる） |
| 15 変えないこと | — | **制約**: 演劇を使わないゴーストでは何も走らない形にする |
| 16.1 検査 | `GLOBAL_NAMES`・一致テスト | **足す**: 8＋（読む関数の数 × 2） |
| 16.2〜16.4 文書 | マニュアル・`gen-skill-refs` | **足す** |

## 4. 案

### 案 A: 今のファイルに書き足す

- `play.lua` に控えの取得と確定・いちばん新しい控え、`play_frame.lua` に 1 本目の全部書き、`appearance.lua` に全部書き、`event/play.lua` にスロットの関数を置く。
- ✅ 新しいファイルが少ない。控えを unit と `play.wait` に載せるのが素直。
- ❌ `play.lua`（472 行）に責務が増え、`novel-backlog-rollback` が後で足す列の置き場所が `novel-talk-flow` のファイルになる。brief の「先に入る spec が口を置き、後の spec が登録する」と逆向きになる。

### 案 B: 新しいモジュールを、今の口にだけ登録する

- 新しいファイル: `pasta/checkpoint.lua`（控え・いちばん新しい控え・戻り方・頭出しの判定）・`pasta/slot_vars.lua`（写す口・戻す口）・スロットの関数のファイル（例 `pasta/shiori/event/slot.lua`）。登録先は `PLAY.on_seek`・`PLAY.on_stage_start`・`PILLAR.on_arrive`。1 本目は `FRAME.return_script`、続きは `act._stage_resume` を借りて `PLAY.after_drive` に置かせる。
- ✅ `novel-talk-flow` のファイルに触れない。
- ❌ **作れない所が残る**: 控えを 1 本に結んで出口の確定まで運ぶ口が無い（`on_seek` は捨てる 1 本の後で、しかも設定では呼ばれない。`confirm` は知らない欄を捨てる）。頭出しの組み立てで `_spoke`・`_on_speech` を止める道が無い。表情の全部書きが無い。`_stage_resume` の借用は、名前と意味がずれる。

### 案 C: 新しいモジュール＋小さな口（混ぜる）

- 新しいファイルは案 B と同じ。今のファイルには、口だけを足す。
  - `play.lua`: 1 本の始まり（pending を作る所）の受け手と、確定の受け手（`confirm` が控えを `play.wait` か受け手へ渡す）。読込の続きを `STORE.co_scene` に置く口（`after_drive` を広げるか、別の欄）。
  - `play_frame.lua`: unit の欄を枠へ運ぶ（`FRAME.open` の写し）。
  - `appearance.lua`: 外見の記録の写し・置き直し・全部書き（スポットの表示中を空にして `restore` を使い回すか、新しい関数）と、0 で打つ部品の差。
  - `shiori/act.lua`: 頭出しの間は、続きの決まりの欄を動かさない印。
  - `shiori/event/play.lua`: `＞演劇再開` が頭出しの間は何もしない・待っていた 1 本の始まりのアクター状態を書く（A-7）。
- ✅ 骨子の持ち分（控えと戻り方はこの spec、口は `novel-talk-flow`）に沿う。`novel-backlog-rollback` は `checkpoint.lua` に列を足すだけで済む。
- ❌ `novel-talk-flow` の 4 ファイルに口を足す。口の形（引数・呼ぶ時機）は、`novel-talk-flow` の設計の「Revalidation Triggers」（口の引数か呼ぶ時が変わる）に当たる。

### 頭出しを走らせる要求（3 つの案に共通の分かれ目）

| | (i) 読込の要求の中で走らせる | (ii) 1 本目を先に返し、続きのイベント（2 本目）の要求で走らせる |
| --- | --- | --- |
| 形 | 読込が目当てのコルーチンを中で再開し、N 行目の頭（`on_seek` の受け手か、N=1 なら着いた時の受け手）で 1 本目を `yield` する | 読込は 1 本目だけを組んで返し、まだ始めていないコルーチンを続きに置く。`OnPlayNext` で始まり、N−1 本を捨て、N 行目の頭で状態を置き、N 行目の 1 本をふつうに返す |
| 11.7（N が行の数を超える）を、状態を変える前に確かめる | できる | できない（2 本目の要求で初めて分かる。その時は 1 本目を返し終えている） |
| 受け手の中の `yield` | 要る（`on_seek` の受け手は `pcall` の中。LuaJIT は `pcall` を越えた `yield` を許すが、未検証） | 要らない |
| 失敗の時の巻き戻し | 頭出しが進めたスロット変数・外見の記録・割り当てを戻す。作者の Lua が変えたスロット変数でないグローバル変数は戻せない | 2 本目で失敗したら、戻る先が無い（1 本目は返し終えた） |
| 頭出しの act と要求 | 読込の要求 | 続きのイベントの要求（`SCENE.wrap` の最初の再開の act。`shiori/event/init.lua:330-336`） |

## 5. 要件の仮定と食い違う・補う事実

1. **A-9（届かなかった応答）**: Lua は見分けられない（2.8）。`novel-talk-flow` と「同じに扱う」は「届いたとして確定する」ことになる。Requirement 3.3 の「返さなかった 1 本の控えは確定しない」は、5 秒超えでは成らない（`marshaling.rs:42`・`116-175`、`entry.lua:111-114`）。
2. **A-16（並び）**: `STORE.actor_spots` は `pasta.toml` の既定の割り当てを読み込みの時に入れる（`store.lua:125-134`）。舞台に出たアクターだけを見分ける記録は無い。`CUE.push_actor_state` の既定の顔ぶれも、この表と覚えた値から作る（`cue.lua:360-376`）。出どころは新しく決める（`STORE.appearance.owners`・話したアクター・柱で出したアクター、など）。
3. **A-6（既定へ戻す）**: SSP の形で既定へ戻せるのは、大きさ・透明度（`100`）と重ね順（`\![reset,zorder]`）。位置は値なしで何も出さない（`cue_render.lua:150-173`）。表情の既定は `actor.surface`（`appearance.lua:377-383`）。今の値が在って控えに無い位置は、SSP では戻せない。
4. **A-7（演劇再開）**: 今の出し直しが書く `wait.actors` は、確定の後に取った値で、待っていた 1 本の**終わり**の位置などである（`play.lua:363-369`・`entry.lua:111-113`）。表情と割り当ては書かない（`event/play.lua:127-135`）。A-7 は「広げる」だけでなく「終わりから始まりへ替える」ことでもある。
5. **A-1・Requirement 5.2（置く時機）**: 着いた時の控え（「仮」）は、シーンの頭の代入より前に取られる（`act.lua:223-225`・`pillar.lua:197-224`）。N=1 の控えを「1 行目の頭」で置くと、頭出しで走り直したシーンの頭の代入（最初のアクション行より前の `＄＊スロットx＝０` など）が、着いた時の値で上書きされて消える。着いた時の控えは「着いた時」に置く形にすれば消えない（このとき、シーンの頭の `＞スロット保存` は 2 本目の再生で走る。A-15 と同じ扱い）。
6. **Requirement 8.1 と 8.2・11.10（トークからの読込）**: トークの走り方から読み込むと、1 本目（走り方は演劇）の確定で `on_stage_start` が呼ばれる（`play.lua:382-384`）。8.1 のとおりに控えを全部捨てると、読み込んだ控えも消える。順番か、読込の時は知らせを受けない決まりが要る。
7. **A-8（書けない値）**: Lua から物差しを当てる口が無い（`persistence.rs:157-166`・`module_registry.rs:165-189`）。外見の記録は整数のキー（スポットの番号）の表を持つので、そのまま写すと保存の時にキーごと外れる（`persistence.rs:427-509`）。控えの形は、文字列のキーへ直す必要がある。今の深い写しは循環で止まらない（`cue_state.lua:32-39`）。
8. **A-11（日時）**: 時計の口は在る（`clock.lua:185-214`）。演劇の続きの中では `act.req` が古いので、`act._resume_req or act.req` を渡す（`shiori/act.lua:336` と同じ形）。
9. **A-13・A-14・13.3（読む関数）**: `＠スロット見出し（１）` は今の文法と検索で呼べる（`act.lua:406-444`）。ただし、名前が前方一致するローカルシーンが在ると、そちらが先に選ばれる（検査は注意を出す。`scenes.rs:189-204`）。読む関数は 1 つにつき日本語と英字の 2 つを `GLOBAL_NAMES` に足す。
10. **A-3・6.2（演劇再開）**: 演劇の走り方で `＞演劇再開` を呼ぶと、今は使い方の誤りの表記が出る（`event/play.lua:109-117`）。頭出しの間に何もしない決まりは、この確かめより前に置く必要がある（`novel-talk-flow` のファイル）。
11. **6.4・6.5（頭出しの組み立て）**: 頭出しで捨てる 1 本も `SHIORI_ACT_IMPL.build` を通り、`_spoke` と `_on_speech` を動かし、出口の確定の控えに積まれる（`shiori/act.lua:98-146`）。タグを出さない値（声の音量）は 200 なら確定し、予約の変数 `pasta_volume_*` に書かれる（`cue_state.lua:73-82`・`113-114`）。外見の記録と割り当ては、捨てた 1 本の分も進む（2.2）。Requirement 11.7 で失敗する時は、これを戻す必要がある。
12. **A-10・11.2（呼んだシーンの残り）**: 呼んだシーンの、同じ 1 本の中で `＞スロット読込` より前に積んだ字の扱いが決まっていない。`＞演劇再開` は先に `PLAY.flush` で返す（`event/play.lua:118`）。トークの走り方では区切らないので、前の字が 1 本目に混ざるか、捨てられる。
13. **A-5（消去の引数）**: 用語表は `＞スロット消去（１）` と引数付きで書く（`novel-terms.md:108`）。brief の表と Requirement 12 は引数なし。
14. **要件に無い物（引数）**: 最後の行の `＞シーン（さくら、窓際）` で着いたシーンは、`＄０`・`＄１` で引数を読む（`call-jump.md:266-268`）。控えの再生位置は登録名と N 行目だけなので、頭出しは引数なしで走り、分岐が変わる。着いた時の知らせは引数を持っている（`pillar.lua:213`）。
15. **要件に無い物（5.8 の続き）**: 置き換える物に、`CALLBACK.pending`（コールバック待ち）と `STORE.choice_timeout`（選択肢の時間切れの飛び先）が入るかが書かれていない。
16. **14.2（スロットの名前）**: `（１）` の全角の数字は数になり（`book/src/grammar/literals.md:81`）、`tostring` で `"1"` になる。`「１」` は文字列 `"１"`。要件どおり。とても大きい数は LuaJIT で `1e+15` の形になる（端の話）。
17. **9.1（`slot_`）**: 変数の名前の全角の英字（`ｓｌｏｔ＿`）が半角へそろえられるかは確かめていない（Research Needed）。

## 6. 規模と危うさ

- **規模: L（1〜2 週）**。新しい Lua のファイル 3 つほど、`novel-talk-flow` の 4 ファイルへの口、`appearance.lua` の全部書き、`builtins.rs`、Lua のテストと e2e、マニュアルとスキル references。brief の見積もり（16〜20）とそろう。
- **危うさ: High**。頭出しは誰も動かしていない。コルーチンの中で受け手から 1 本目を返す道（案 (i)）と、組み立ての副作用（外見の記録が出口を待たずに進む・続きの決まりの欄）を止める範囲は、作って確かめるまで分からない。`novel-talk-flow` の口の形を変えるので、隣の spec の再検証に当たる。

## 7. 設計へ送ること

### 7.1 決めること（要件ディスカッションの議題の元）

1. **控えを取る時機と、確定まで運ぶ道**: pending を作る所（再開の後。`CUE_STATE` は前の 1 本の確定を済ませている）か、区切りの所（止まる前。変数は同じだが、`CUE_STATE` は前の 1 本をまだ確定していない）か。運ぶ道（unit → 枠 → `play.wait` の欄か、確定の受け手か）。どちらも `novel-talk-flow` のファイルに口を足す。
2. **演劇の間の「いちばん新しい控え」**: 今走っている 1 本の、まだ確定していない控え（着いた時の「仮」を含む）か、確定した待っている 1 本の控えか。シーンの頭の `＞スロット保存` は前者でないと成らない（4.1）。後者でないと 3.3 とそろわない。
3. **頭出しを走らせる要求**: 4 章の (i) か (ii) か。11.7・11.8 の「変える前に確かめる」と、受け手の中の `yield` の要否が、ここで決まる。
4. **着いた時の控えを置く時機**: 着いた時か、1 行目の頭か（5 章 5）。
5. **シーンの引数を再生位置に入れるか**（5 章 14）。入れるなら、スロットの形にも入り、書けない値（表・関数）は 1.7 で外れる。
6. **届かなかった応答**（A-9）: 届いたとして確定する今の形を受け入れるか（5 章 1）。
7. **書けるかの物差し**: Lua で同じ物差しを書くか、`@pasta_persistence` に口を足すか（`persistence.rs` を触る。brief は「触らない見込み」）。循環の扱い、外見の記録の整数のキーの直し方、同じキーの警告を 1 本ごとに繰り返すか（A-8）。
8. **並びの出どころ**（A-16・5 章 2）。
9. **1 本目の全部書き**: スポットの表示中を空にして `APPEARANCE.restore` を使い回すか、新しく組むか。0 で打つ部品の差の元（頭出しの前の、画面のままの記録で取る。暫定設計の検証の大きい 1）。位置を既定へ戻せないこと（A-6・5 章 3）の扱い。
10. **`＞演劇再開` の出し直し**（A-7・5 章 4）: 待っていた 1 本の始まりのアクター状態（表情・並びを含む）へ替えるか。`event/play.lua` を変える。
11. **頭出しの間に止める副作用の範囲**: 続きの決まりの欄（6.4）・出口の確定の控え（部分一致の誤り・タグを出さない値の確定）・外見の記録・`get_property` などで待ちに入る時・頭出しの中のエラー（要件に無い）。
12. **トークからの読込と演劇の始まりの知らせ**（5 章 6）。
13. **呼んだシーンの残りと続きの置き換え方**: 同じ 1 本の前の字（返すか捨てるか）。続きを `STORE.co_scene` に置く道（`_stage_resume` を借りるか、`co_preempt` の印か、新しい口か）。`CALLBACK.pending`・`STORE.choice_timeout` を消すか（5 章 15）。
14. **「控え」の英字と言葉の重なり**: `stage` は演劇なので使えない。候補 `checkpoint`。今のコードの「控える（出口の確定まで）」と `git grep 控え` で混ざること（2.11）。
15. **読む関数の名前と数**: 見出し・保存した日時・在るかを、別の関数にするか 1 つにするか。英字の対。見出しの「シーンの名前」はグローバルの書いた名前か「グローバル・ローカル」か。再生位置のシーンが無い時の見出し。`＆見出し` の英字の別名を持つか（`＆再生モード`／`play_mode` の例）。
16. **保存した日時の形**（A-11）: Unix 時刻の数か、年月日の表か、文字列か（TOML の日時の型へは今の変換が書かない）。
17. **スロットの形**: 欄の名前（再生位置・N 行目・スロット変数・ローカル変数・アクター状態・日時・引数）と、形の版の印を持つか（後で形を変える時の読み分け）。11.5「形が崩れている」の見分け方。
18. **`スロット消去` の引数**（A-5・5 章 13）。
19. **失敗の札**: スロットが無い・形が崩れている・保存ファイルを書けない・頭出しが着かない、に、今の札（`SCENE_NOT_FOUND`・`BAD_NAME`・`MISUSE`・`NOT_TABLE`）を当てるか、札を足すか（`failure.lua`・`book/src/reference/runtime-failures.md`）。
20. **11.7 で失敗した時に戻す範囲**: スロット変数・外見の記録・割り当ては戻せる。作者の Lua が変えたスロット変数でないグローバル変数は戻せない（A-3 とそろえてマニュアルに書くか）。

### 7.2 Research Needed

- LuaJIT 2.1（mlua）で、`pcall` の中の受け手と、`PILLAR.arrive` の受け手から `coroutine.yield` して、後で続きから戻れるか（案 (i) を採る時だけ）。
- SSP で、1 本目が鳴っている曲と同じ `\![sound,loop,…]` を打つと頭から鳴り直すか（暫定設計 12 章 21。`PILLAR.apply` の柱の打ち方に効く）。
- 1 本ごとの深い写しの重さ（ローカル変数には日時とイベントの Reference が毎回入る。`shiori/act.lua:205-267`）。
- 変数の名前の全角の英字が半角へそろうか（`ｓｌｏｔ＿x` がスロット変数か）。
- `pasta_check` の検査で、`＆見出し` を知らない属性として扱う所が在るか（今は `＆再生モード` の値だけを見ている。`transpile_rules.rs:142`）。

### 7.3 次の段

- 要件ディスカッション（`/kiro-requirements-discussion novel-checkpoint-rollback`）で、7.1 の 1〜6・12・18 と、5 章の食い違い（A-5・A-6・A-7・A-9・A-16）を先に閉じる。ほかは設計の議題でよい。
- 設計は `/kiro-design novel-checkpoint-rollback`。
