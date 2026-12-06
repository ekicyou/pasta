# Brief: novel-checkpoint-rollback

`/kiro-discovery` で起票（2026-10-10・main `88c4bc0e`）。0.5.0「areka でノベルゲームが作れる」の道筋の 5 番目。

2026-10-17 の棚卸で、変数の保存の範囲の分を `novel-variable-scope` へ分けた。今の範囲は、末尾の「2026-10-17 棚卸の分割」が正である。

## Problem

市販品の体裁のノベルゲームには、バックログから前の場面へ巻き戻る機能と、セーブ・ロードがある。どちらも「過去のある時点の状態へ戻る」ことである。pasta の場面は Lua のコルーチンで走り、走りかけのコルーチンは控えられない。Ren'Py も同じ制約を持ち、公式の文書で「コルーチンは保存できない」と断っている。今の pasta には、過去の時点を指す名前も、その時点の状態の控えも無い。

## Current State

- 保存されるのは、`pasta.save` の表（DSL の `＄＊x`）1 つだけである。1 つのファイルへ、終了時と明示の呼び出しで書く。
- 場面の実行位置の保存、区切り、既読、バックログ、巻き戻しは、どれも無い。
- 選択肢が選ばれると、新しい場面が新しいコルーチンで始まる。前の場面のローカル変数は引き継がれない。つまり、さくらスクリプトを返し終えた時点では、走りかけのコルーチンは残らない（`＞yield` と、プロパティの読み出しの途中を除く）。

### 2026-10-10 の検証で分かったこと

- **控えに入れる物は `pasta.save` だけでは足りない**: 次の 2 つを戻さないと、出力が狂う。
  - `STORE.actor_spots` — 組み立てが書き換え、`\p[番号]` を決める（`pasta_scripts/pasta/shiori/sakura_builder.lua` 226〜231 行）。
  - `STORE.appearance` — 覚えているサーフェスと同じなら `\s[…]` を出さない（`shiori/appearance.lua` 392〜395 行）。キーに整数・空文字列、値に `false` があり、そのままでは JSON にならない（204〜209・247・254 行）。
- **`pasta.save` は表の同一性を保つ**: `act.save`・生成コードの `local save`・`virtual_dispatcher.lua` 46 行・終了時の保存が、同じ表を握っている。戻すときは、表を取り替えずに中身を入れ替える。
- **`pasta.save` には、遊びの進み具合でない設定も入っている**: `pasta_talk_interval_min/max`（`virtual_dispatcher.lua` 72〜73 行）。丸ごと戻すと、これも戻る。
- **走りかけは控えられない**: `STORE.co_scene`、`CALLBACK.pending[*].co`（待ちのコルーチンは `CALLBACK.pending` だけが持つ）。戻した後に古い `co_scene` が残ると、タイマーが再開する（`virtual_dispatcher.lua` 202〜204 行）。`set_co_scene` はファイルの中でしか呼べない（`shiori/event/init.lua` 97 行）。
- **さくらスクリプトそのものを取れる場所が 1 つではない**: 応答の値は 5 か所で包まれる（`shiori/event/init.lua` 231・235・237 行、`callback.lua` 113・179 行）。1 か所に絞れるのは `shiori/entry.lua` 79〜89 行だが、そこではヘッダーつきの応答全体しか見えない。
- **区切りにしてはいけない応答がある**: プロパティの読み出し（`act:get_property`）は、`\![get,property,…]` だけのさくらスクリプトを返す（`shiori/act.lua` 288〜296 行）。
- **届かなかった応答**: GET が 5 秒を超えると、DLL は 204 を返すが、Lua は走り続ける（`crates/pasta_shiori/src/actor/marshaling.rs` 71・213〜223 行）。宿主が受け取っていない応答を、区切りとして控えるおそれがある。
- **並べ替えの位置は戻せない**: 場面と単語の候補の並びは Rust の側にあり、Lua から読み書きできない（`crates/pasta_core/src/registry/scene_table.rs` 54・270〜314 行）。控えたさくらスクリプトを使う限り、害は無い。

## Desired Outcome

- さくらスクリプトの行ごとに、目印の ID が載る。ID は areka にとってただの文字列で、中身は pasta だけが知る。
- 応答を返すたびに、その時点の状態と、返したさくらスクリプトを、番号を付けて控える。これを区切りと呼ぶ。直近の一定数を持つ。
- areka が ID を知らせてきたら、その区切りの状態へ戻し、控えたさくらスクリプトを目印の位置から切り出して返す。場面を走り直さない。乱数で言い回しが変わらない。
- 変数に、保存の範囲が 2 つある。セーブごと（巻き戻る）と、全セーブ共通（巻き戻らない）。
- 作者が「ここより前へは戻れない」点を置ける。

## Approach

決定（2026-10-10 の discovery・開発者の案）: **さくらスクリプトに、バックログ用の ID を埋める。巻き戻しは、areka がバックログの行の直近の ID をイベントで知らせることで起きる。**

```
\![目印,41-1]さくら：おはよう。今日は早いのね。\x
\![目印,41-2]窓の外では、蝉が鳴いていた。\x
\![目印,41-3]さくら：ねえ、放課後どうする？
（選択肢「屋上へ行く」「まっすぐ帰る」）
```

（記法とイベント名は仮。`novel-areka-contract` が決める。）

遊ぶ人がバックログで「窓の外では…」を選んだとき:

1. areka は、目印 `41-2` を通り過ぎた時点の画面と音に、演出なしで戻す。
2. areka が、ID `41-2` をイベントで知らせる（GET）。
3. pasta は、`41-2` を「区切り 41 の 2 行目」と読む。状態を 41 の控えに戻し、42 以降の控えを捨てる。控えた 41 のさくらスクリプトを、目印 `41-2` の位置から切り出して返す。
4. areka は、受け取ったさくらスクリプトをいつもどおり再生する。

持ち物の分担:

| 持ち物 | pasta | areka |
| --- | --- | --- |
| ID の中身と細かさ | 決める | 文字列として運ぶ |
| 状態の控え・返したさくらスクリプトの控え（区切りごと） | 持つ | — |
| バックログの一覧（顔・話者・文・声・直近の ID） | — | 持つ |
| 目印を通り過ぎた時点の画面と音 | — | 持つ |

採らなかった案: 1 行ごとに pasta へ「次」を求める形（Yarn Spinner の型）。pasta が位置を知れるが、場面の途中の状態はコルーチンで、控えられない。巻き戻しに「同じ入力で最初から走り直す」仕掛けが要り、調べた範囲では、全面的に採った実例が無い（`completed/novel-areka-contract/research-western-engines.md` の 8 節）。

要件定義で決めること。

1. **変数の保存の範囲の書き方**（最初の議題）: 今の `＄＊x` を、セーブごとにするか、全セーブ共通にするか。もう一方の書き方。今のゴーストの `＄＊x`（消えない記憶）と、どう両立させるか。
2. **区切りにする応答**: 場面が最後まで走った応答だけを区切りにする。プロパティの読み出しの途中と、`＞yield` で止まった応答を除く。届かなかった応答（5 秒超え）の扱い。
3. **控えに入れる物**: `pasta.save` のうちセーブごとの部分、`STORE.actor_spots`、`STORE.appearance`（JSON にできる形へ）。入れない物（タイマー・並べ替えの位置）。
4. **さくらスクリプトを取る場所**: 5 か所の包みを、1 か所に寄せるか。
5. **戻れる数**: 直近の何個を持つか。ロードの直後に、どこまで戻れるか。
6. **戻れない点**: 置き方（`！` 行の語彙か、属性か）。
7. **目印を打たない行**: タイトル画面などの「記録しない」範囲。
8. **保存できない値**: 変数へ入れられる型を絞るか。今は、1 つでも保存できない値があると、終了時の保存がまるごと失敗する（`crates/pasta_lua/src/runtime/lifecycle.rs` 40〜43・59〜61 行）。

## Scope

- **In**: 目印の ID の出力。区切りごとの状態とさくらスクリプトの控え。巻き戻しのイベントの処理。変数の保存の範囲。戻れない点。テスト、マニュアル、スキル references の再生成。
- **Out**: セーブとロード（スロットへの読み書き。`novel-save-slots`）。既読のための変わらない行 ID（`novel-talk-flow`）。バックログの一覧と画面（areka）。

## Boundary Candidates

- 目印の出力（`sakura_builder.lua`）。
- 区切りの倉（新しい Lua モジュール）と、応答の出口。
- 巻き戻しのイベントの入口（`shiori/event/`）。
- 変数の保存の範囲（文法・コード生成・`save.lua`・永続化）。規模が大きければ、ここを別の spec に分ける。

## Out of Boundary

- 画面と音の控えと再現（areka）。
- 場面を走り直す方式。

## Upstream / Downstream

- **Upstream**: `novel-talk-flow`（ノベル向けの出力と、場面の境目）、`novel-areka-contract`（目印とイベントの名前）。
- **Downstream**: `novel-save-slots`（控えをスロットへ書く）、`hello-novel-sample`、`manual-novel-guide`。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `failure-output-unification`（`act.lua`）、`.kiro/specs/completed/actor-surface-restore/`（`STORE.appearance`）、`.kiro/specs/completed/callback-resume-unification/`（応答の出口と再開）。

## areka への依頼

- 目印の ID をさくらスクリプトに書ける。通り過ぎた ID を、バックログの行に結び付けて覚える。
- 目印を通り過ぎた時点の画面と音を控え、ID を指定されたら、演出なしで即時に再現する。
- バックログの行が選ばれたら、その行の直近の ID を、GET のイベントで知らせる。
- 「記録しない」の印。「ここより前へは戻れない」の印。

2 つ目が、一番重い依頼である。要件が固まったら、取り決めの文書へ書き、areka のセッションへ知らせる。手順は 取り決めの章（`book/src/reference/baseware-contract.md`）の「版の表と取り決めを変える手順」。この spec は、要件定義の途中で areka のセッションを立てて、同時に説明する値打ちがある。

## Constraints

- LuaJIT 2.1 には `coroutine.close` が無い。走りかけのコルーチンは、参照を外して GC に任せる。
- 全セーブ共通の変数は、巻き戻さない。
- ノベル向けの設定でないとき、出力と保存の挙動を変えない。
- 変数の保存の範囲は、文法に触る見込みである。マニュアルが文法の唯一の権威である。

## 2026-10-17 棚卸の分割

再測定で 21〜25 タスクになり、上限の 20 を超えたので、2 本に分けた。**この節が、この spec の今の範囲の正である**（上の節の「変数の保存の範囲」の記述は、`novel-variable-scope` へ移った）。

- **移した物**（`novel-variable-scope` の brief へ）: 「Desired Outcome」の 4 点目（変数の保存の範囲の 2 つ）、「Approach」の要件の 1 番（書き方）と 8 番（保存できない値）、「Boundary Candidates」の 4 点目、「Constraints」の 4 点目（文法に触る見込み）。`pasta.save` の表の同一性と予約の `pasta_` の名前の話（「2026-10-10 の検証で分かったこと」の 2・3 点目）は、事実として両方の brief に残す。どう分けて持つかは `novel-variable-scope` が決め、この spec はその口で中身を入れ替える。
- **In（分割の後）**: 目印の ID の出力。区切りにする応答の決まり（場面が最後まで走った応答だけ。プロパティの読み出しの途中・`＞yield`・止まるエラーと時間切れの 200・届かなかった応答を除く）。区切りごとの状態とさくらスクリプトの控え（控えの中身は、`novel-variable-scope` の口から取るセーブごとの変数、`STORE.actor_spots`、JSON にできる形にした `STORE.appearance`）。応答の出口を 1 か所に寄せるか。巻き戻しのイベントの受け口。戻れる数。戻れない点。記録しない範囲。テスト、マニュアル、スキル references の再生成。
- **Out（分割の後）**: 変数の保存の範囲の書き方・今の `＄＊x` との両立・保存できない値（`novel-variable-scope`）。セーブとロード（`novel-save-slots`）。既読のための変わらない行 ID（`novel-talk-flow`）。バックログの一覧と画面（areka）。
- **要件で決めること（残り）**: 上の「Approach」の 2〜7 番（区切りにする応答・控えに入れる物・さくらスクリプトを取る場所・戻れる数・戻れない点・記録しない行）。番号は振り直さない。
- **順番**: `novel-variable-scope` は `novel-talk-flow` を待たないので、それより先に始められる。`novel-checkpoint-rollback` は、`novel-talk-flow` と `novel-variable-scope` の両方の後に置く（控えに入れる変数がどれかは、`novel-variable-scope` が決める）。
- **規模**: `novel-variable-scope` は 8〜10 タスク。`novel-checkpoint-rollback` は 13〜15 タスク（目印 2、区切りの倉 2、出口を寄せる 1〜2、巻き戻しの受け口 2、控えの中身 2〜3、戻れない点 1、記録しない範囲 1、マニュアル 1、テスト 1）。
- **触るファイル（この spec）**: 目印の出力 `crates/pasta_lua/pasta_scripts/pasta/shiori/sakura_builder.lua`（383 行）、区切りの倉（新しい Lua のファイル）、応答の出口 `shiori/entry.lua`（132）・`shiori/event/init.lua`（260）・`shiori/event/callback.lua`（226）、巻き戻しの受け口（新しいファイルと、`init.lua` の読み込みの 1 行）、`shiori/appearance.lua`（567）、`shiori/event/virtual_dispatcher.lua`（288。`co_scene` を消す所）、`pasta/store.lua`（124）、マニュアルと生成スキル。`save.lua` は触らない（`novel-variable-scope` が作る口を使う）。
- **触るファイル（`novel-variable-scope`）**: 文法 `grammar.pest`・パーサ・構文木・`partial.rs`、`code_gen/element_gen.rs`、`save.lua`・`runtime/persistence.rs`・`runtime/lifecycle.rs`、`failure.lua`、辞書の検査 `transpile_rules.rs`、LSP `visit_expr.rs`、VSCode の着色、マニュアルの変数の章と入門 10 段目。表を 2 つにするなら `act.lua` と `scope_gen.rs` も。詳しくは、その brief の「測定」。
- **2 本のファイルの重なり**: 無いことを確かめた。例外は、`novel-variable-scope` が予約の `pasta_` の名前の置き場所を動かす場合の `virtual_dispatcher.lua` だけ（あちらは 46 行の設定の読み込み、こちらは 288 行）。2 本は前後に置くので、ぶつからない。
- **先に要るもの（この spec）**: `novel-talk-flow`（ノベル向けの出力と場面の境目）、`novel-areka-contract`（目印とイベントの名前）、`novel-variable-scope`（控えに入れる変数と、中身を入れ替える口）。ファイルの重なりは、上の再測定の節のうち、変数の保存の範囲の分を除いたもの（`novel-talk-flow`・`cue-command-runtime`・`scene-anchor-link`・`tutorial-ssp-gaps`・`shell-element-click`）。
- **要件定義のモデル**: 2 本とも Fable のまま。この spec は、区切りにする応答が、Rust の 5 秒の待ち・Lua のコルーチン・SHIORI の応答にまたがる時間の決まりで、areka がその形に頼るため。

## 申し送り（tutorial-ssp-gaps より、2026-10-18）

- **イベントの入口に時計が入った**: `EVENT.fire`（`shiori/event/init.lua` 215 行〜）の順が `CALLBACK.try_route` → `CLOCK.observe`（223 行。`OnPastaClock` を受けた回は 204 を返してハンドラへ進まない）→ `create_act` → `STOP.hold_handler`（234 行）→ ハンドラになった。読み込みの行に `pasta.shiori.clock` が足され（75 行）、ファイルは 267 行になった。brief に書いた `init.lua` の行番号はずれているので、要件定義で測り直す（`set_co_scene` は 100 行、ハンドラを `EVENT.drive(result, act, act)` で始める所は 239 行）。
- **時刻の読み方が変わった**: 新しいモジュール `pasta.shiori.clock` が「今」を一手に持つ。時報の判定と日時変数は `CLOCK.now`・`CLOCK.date`（SSP の仮想時刻に従う）、おしゃべりの間隔・コールバックの待ち時間・撫では `CLOCK.steady`（設定し直しなどの時刻の飛びを差し引いた時計）で数える。SSP 2.9.18 の TimeMachine は `act.req.date` 自体も仮想時刻にする。仕組みは本 spec の design.md の末尾「設計の見直し（7.2 の後・2026-10-18）」とマニュアル `lua/shiori-events.md` の「OnPastaClock」「時刻の飛び」。
- **仮想ディスパッチャの状態の意味が変わった**: `virtual_dispatcher.lua`（303 行）の状態は `next_hour_unix`（`CLOCK.now` で数えた次の正時）・`seen_epoch`（前に見た時刻の飛びの通し番号。飛ぶと「今 − 70 秒」から次の正時を決め直す）・`next_talk_time`（`CLOCK.steady` の時刻で数える）。間隔の設定の読み込みは 50〜83 行、止まっている場面を返す所は 215〜217 行に動いた。ランダムトークと時報を止める設計では、この 3 つの状態と `CLOCK.steady` の意味を前提にする（本 spec の design.md の Revalidation Triggers）。
- **応答を包む所**: `init.lua` の `RES.ok` は 244・250 行に動いた（`callback.lua` の行は変わっていない。`callback.lua` は注釈 2 行だけ変えた）。

## 申し送り（vertical-balloon-lines より、2026-10-18）

- **出力の組み立てが、吹き出しごとの列の状態を持つようになった**: `sakura_builder.lua` の `BUILDER.build` は、1 回の出力の中でスポットごとに `columns`（`{line, width, jump}`）を持ち、`talk`・`sakura_script` の変換 `SAKURA_SCRIPT.talk_to_script(actor, text, column)` に 3 つ目の引数で渡す。表情・ウェイト・`choice_timeout`・選択肢・`raw_script` は状態を動かさない。`newline` は n 列進め、`clear` は最初の列、`clear_spot` は全スポットの状態を捨てる。
- **区切りは 1 つの関数を通す**: pasta が出す区切り（段落の区切り・選択肢の前後・話者の切り替えの後の `spot_newlines`）は、局所関数 `put_break` で「出して 1 列進める」。改行を出す場所を足す・変えるときは `put_break` を通すこと（通さないと、`tests/lua_specs/sakura_builder_test.lua` の「作例・同値・不変条件」の不変条件のテストが落ちる）。
- **単独の `\` の守り**: 出力バッファ（`tracking_buffer`）が、最後の片が単位にならない `\` で終わるかを覚え、pasta が出すタグの前でエスケープの `\\` にする。新しいタグを出す所を足すときも、このバッファを通す。
- **`[ghost]` に `after_choice_newlines`（既定 1.0）が増えた**（選択肢の後の区切りの幅）。`[ghost]` のキーは 6 つになった（照合テスト・`reference/pasta-toml.md` の表・`book/AUTHORING.md` のキーの数）。
- 見直しが要る論点: この spec が `sakura_builder.lua` に改行や新しいタグを出す所を足すなら、`put_break` と `tracking_buffer` を通すか。字を出すトークンを足すなら、列の状態を `talk_to_script` に渡すか。
- 参照: `.kiro/specs/completed/vertical-balloon-lines/design.md`（SakuraBuilder の節・Revalidation Triggers・決定 7〜9）、マニュアル `book/src/internals/talk-output.md`。

## 申し送り（actor-display-style より、2026-10-18）

- **話者の切り替えで装いのタグが出るようになった**: `sakura_builder.lua` の `emit_actor_switch` は `\p[spot]` → 立ち絵の復旧（`APPEARANCE.restore`）→ 装いの出し入れ（`STYLE.switch`。`pasta/shiori/actor_style.lua`）の順に出す。装いの状態（スポットごとの `used`・`styled` と、出力全体の `any`）は、`BUILDER.build` が 1 回の出力ごとに `STYLE.new()` で作り、`emit_actor_switch` と `emit_inner_token` に渡す。
- **内側のトークンの出力は `STYLE.through` を通る**: 変換後の文字列の中で、引数の無い `\c`・`\x` の直後に話し手の装いのタグを差し込む（SSP 2.9.18 は `\c`・`\x` で文字の装飾を既定に戻すため）。最上位の `raw_script` は通さない。片を `put` と `put_raw` のどちらで足すかは、差し込む前の文字列で決める。
- **装いのあるアクターが出ない出力は 1 文字も変わらない**（`any` が偽の間、`switch` は空文字列を返し、`through` は文字列をそのまま返す）。
- 見直しが要る論点: この spec が次のどれかをするなら、装いの出し入れ（状態表と出し直し）をどう合わせるか。`emit_actor_switch` の出力順や `emit_inner_token` の形を変える。話者の切り替えの位置に新しいタグを出す。内側に `\c`・`\x` を出すトークンを足す。
- 参照: `.kiro/specs/completed/actor-display-style/design.md`（ActorStyle・BuilderHook・Revalidation Triggers）、マニュアル `book/src/internals/talk-output.md` の「装いの出し入れ」。

## 申し送り（chain-talk-interrupt より、2026-10-23 の完了時）

- 前の申し送り（2026-10-20）の「`＊チェイントーク中断` を割り込んだシーンの台詞の前に添える」は設計で改めた。中断の台詞は反応の**代わりに**出る（優先）。中断の台詞が出た回は、割り込んだシーンが区切った残りも捨て、続きを残さない。
- 続きを捨てるのは 3 つだけになった: 台詞（字のある `talk` か `choice`）を出した割り込み・指名した再生（キックと `OnPastaScene`・`OnPastaSceneAt`。`STORE.co_preempt` の印）・エラー。台詞を出さないシーンや、台詞を出さずにコールバック待ちに入ったシーンは、待っている続きに触れない。
- 仕組み: `shiori/event/init.lua` の `set_co_scene(co, keep)`・`drive_kind(co)`・`run_interrupt_scene(act)`・`EVENT.drive`（種類を決める → act の欄 `_spoke`・`_on_speech`・`_interrupted` を整える → 再開 → 欄を外す → 台詞の印を読む）。台詞の判定は `sakura_builder.lua` の `BUILDER.speaks`、印は `shiori/act.lua` の `SHIORI_ACT_IMPL.build` が立てる。詳しくは `.kiro/specs/completed/chain-talk-interrupt/design.md` の「続きの決まり」と ContinuationRule。
- 見直しが要る論点: 「止まっている場面が捨てられる」を前提にする所は、台詞を出したシーン・指名した再生・エラーの 3 つに狭まったことを前提に測り直すこと。`STORE.co_preempt`（弱い参照の表）が `STORE` に増え、`STORE.reset` で作り直される。

## 申し送り（mlua-stdlib-removal より・2026-10-24）

- `OnPastaSetSaveVariable` の契約が変わった: 値は JSON として読まず、Reference1 の文字列を Reference2 の型（省けば `string`・`number`・`boolean`・`delete`）で読む。消すのは `delete` のときだけ（`null` では消えない）。上の `external_control.lua` の行番号は古い。`pasta.save` を外から書き換えることは変わらない。参照先: `.kiro/specs/completed/mlua-stdlib-removal/design.md` の SetSaveVariableHandler。


## 申し送り（2026-10-29 の discovery「シーン属性による候補の絞り込み」より）

- `call-attribute-filter` は閉じて、新しい spec `scene-condition-attributes` に統合した（開発者の決定）。この brief の `call-attribute-filter` は `scene-condition-attributes` と読み替える。
- 中身が変わった。条件は呼ぶ側（`＞シーン＆k＝v`）でなく、場面の側に書く（`＊雑談_今の部屋　＆＄＊経験値≧500`）。
  - 呼ぶ側の Call の文法（`call_scene`・`parse_action.rs`・`element_gen.rs` の Call）は触らない見込みである。
  - 触るのは、属性の文法、`scene.lua`・`act.lua` の検索の道、`search/context.rs`・`scene_table.rs`、イベントからシーンを起こす道（選ぶ前の自動転記）、`pasta_check validate`、LSP と VSCode の文法定義である。
- 参照: `.kiro/specs/completed/scene-condition-attributes/brief.md`。

## 申し送り（2026-10-29 の版の組み替えより）

- ノベルゲーム（Phase 13）は 0.5.0 から 0.6.0 へ順延した（開発者の決定。2026-11-14 に 0.7.0 へ送った）。この brief の「0.5.0」は、ノベルゲームの版のことで、今は 0.7.0 と読む。0.5.0 は「属性関係の整備」（`scene-attribute-store`・`scene-condition-attributes`・`scene-pick-modes`）になり、0.4.5（ponytail）の次に入る。

## 申し送り（actor-line-newlines より、2026-11-06）

- **変わった事実（生成）**: トランスパイラ（`code_gen/element_gen.rs` の `generate_line_marker`）が、アクション行と継続行の 1 行ごとに、その行の呼び出しより前に `act:line()` を 1 行出すようになった（InvalidContinuation の検査の後。ソースマップはその行の位置）。生成 Lua の行番号がずれるので、行番号の重なりに頼るテスト材料は見直すこと。`pasta_check` の act のメソッドの一覧（`validate/builtins.rs` の `ACT_METHODS`）は 28 になった。
- **変わった事実（トークン）**: `act:line()` は `[ghost] line_newlines` が 0 でないときだけ印 `_seam_next` を立てる。次の `talk`・`sakura_script` のトークンが `seams = { 1 }`（字のバイト位置。昇順・1 始まり）を持ち、続く同じ話し手のトークンをまとめるとき（`merge_consecutive_talks`）にも位置を足して保つ。`raw_script` は印を取らない。`act.lua` の局所関数 `take_seam` を参照。
- **変わった事実（出力）**: `sakura_builder.lua` の列の状態に `joinable`・`line_pending` が加わった。継ぎ目の改行（`\n[N]`、N = floor(値×100)）は、トークンの字の中の継ぎ目の位置に `join_lines` が差し込む（`put_break` は通らない）。`next_column`・`first_column` がこの状態を消し、話し手の切り替え（S1）では `break_line` が切り替え先の状態を消す。詳細は `.kiro/specs/completed/actor-line-newlines/design.md` と `book/src/internals/talk-output.md`。
- 見直しが要る論点: この spec で、字を出すトークンを足すなら `take_seam` で継ぎ目を取るか。改行・区切りを出す場所を足すなら、その後に `joinable`・`line_pending` を消すか（`next_column` を通せば消える）。行の頭の生成（`element_gen.rs`）を触るなら、`act:line()` の位置（呼び出しの前）を保つか。

## 申し送り（onhour-talk-recount より、2026-11-15）

- **仮想ディスパッチャの状態と口が増えた**: `virtual_dispatcher.lua`（335 行）の状態は 4 つになった（`next_hour_unix`・`seen_epoch`・`next_talk_time`・新しい `talk_suspend_count`＝最後に自動トークを出したときの `CLOCK.suspend_count()`。22〜23 行）。`check_hour` は時報の thread を返すとき（192〜196 行）に `next_talk_time` を決め直して回数を控え、`check_talk` は thread（止まっている場面 `STORE.co_scene` か新しい OnTalk）を返すとき（234〜237 行）に回数を控える。止まっている場面を返す所は 234 行に動いた。公開の関数 `wake_talk(act)`（294 行）が増え、`next_talk_time` を今にする（門は飛ばさない。`restart_timers` が 0 に戻して予約を消す）。
- **OnSysResume に既定が入った**: 新しいモジュール `event/sys_resume.lua` が `REG.OnSysResume` の既定を置く（`init.lua` 92 行で読む）。シーンが無く Reference0 が `auto` でなければ `wake_talk` を呼び、次の門の開いた OnSecondChange でスリープ明けのおしゃべりが 1 回出る。ランダムトークを止める道を `dispatch` の門の外に作ると、この予約がその道をすり抜けて出るおそれがある。止める設計は `dispatch` の門で止めるか、`wake_talk` の条件に足す（本 spec の design.md の Revalidation Triggers）。
- **触るファイルの行数**: 上の「2026-11-12 棚卸の再測定」の `virtual_dispatcher.lua` 315（止まっている場面を返す所 227〜229 行）は、335 行（234 行）に読み替える。`init.lua` の読み込みの並びは 85〜92 行（末尾に `sys_resume` が増えた）。

## 決定（2026-11-19 の discovery「ノベルゲームの深掘り」。最終形）

**この節が正である。** 上の「Desired Outcome」「Approach」「2026-10-17 棚卸の分割」と、2026-11-19 より前の申し送りのうち、この節と食い違う所は、この節で読み替える。骨子の全体は `completed/novel-areka-contract/final-model-2026-11-19.md`（以下「骨子」）、台本を書く人の目線のまとめは `completed/novel-areka-contract/play-script-guide.md`、議論の経緯は `completed/novel-areka-contract/discovery-2026-11-19.md` に在る。この節は、2026-11-19 の最後の洗い直しで、決まった順に書き足してきた節を 1 つにまとめ直した物である（前の形は git の履歴に在る）。名前は、どれも仮である。

### 上の節の読み替え

| 上の節に在る物 | 今の形 |
| -------------- | ------ |
| 控えたさくらスクリプトを、目印の位置から切り出して返す。場面を走り直さない | さくらスクリプトは控えない。再生位置へ早回しで着いて、控えの状態を置く |
| 区切りは応答ごと | 目印は、演劇の 1 本（アクション行）ごと |
| `novel-variable-scope` の口から取る、セーブごとの変数 | 名前が「スロット」か `slot_` で始まるグローバル変数（スロット変数） |
| 「ここより前へは戻れない」ための口 | 作らない。要望が出てから足す |
| 記録しないシーン（タイトル・セーブ画面）の見分け方 | 柱 `＆再生モード` が、設定かトークのシーン（下の「設定のモード」） |

### 戻るもの

開発者: 「戻ったら戻す、このルールが適用されるのは『SAVE を戻したとき』『バックログを戻したとき』に限られます。」「変数と再生位置（シーン）とアクター状態が戻る」

- **状態が元へ戻るのは、ロードした時と、バックログの行を選んだ時だけである。**
- **戻るのは、変数と、再生位置と、アクター状態である。**
  - 変数: スロット変数と、ローカル変数。スロット変数でないグローバル変数は戻さない（全セーブ共通）。
  - 再生位置: 今のシーン（イベントか、最後の行の `＞` で、最後に着いたシーン）の名前と、そこからの行の番号。
  - アクター状態: 誰が出ているか（並び）と、アクターごとの表情（サーフェスと着せ替え。今の `STORE.appearance`・`STORE.actor_spots` の延長）・位置・重ね順・大きさ・透明度。並びをアクター状態に含めるのは、discovery の読みである（途中の `＞` で呼ばれるだけのシーンには、アクター指定行が無いことが在り、再生位置からは決まらないため）。
- **曲など、アクターに付かない物は、控えに入れない。今のシーン（再生位置のシーン。途中の `＞` で呼んだ先の行なら、呼んだ側のシーン）の階層（グローバル → ローカル）の柱を打って決める**（開発者: 「最後のシーン属性から拾いなおせばいいんじゃない？」「再生位置で確定する情報がありますよね？」「まず、アクション行に注目した時に、その場所のシーン属性を確定するには、グローバルシーン→ローカルシーンを引けばよいのです。保存しておかなくても、階層検索を行えば属性の復旧は可能です。」）。シーンに着いた時と、することは同じである。シーンをまたいで引き継いだだけの音・ト書きで途中に変えた音・ト書きで開いた舞台は、戻らない。ロードで戻したい物は、作者が柱に書く（`cue-command-runtime` の「柱と状況」）。
- **乱数は、要望が出るまで、戻す対象にしない。** 同名シーンや単語のランダム選択は、引き直される。

### バックログと目印

- **バックログの一覧は、ベースウェアの機能である**（開発者の決定）。pasta.dll に依らない。どの SHIORI のゴーストでも、さくらスクリプトを再生すれば行が貯まる。目印が無くても動く。取り決めの名前に `pasta` を入れない。
- **目印は、イベントの名前と ID を運ぶ**（`\![play,mark,OnPlayRollback,12]`）。正典の選択肢 `\q[表示,OnXxx,引数]` と同じ読み方で、取り決めに固定のイベント名を作らない。行が選ばれると、ベースウェアは、そのイベントを GET で送り、Reference0 に ID を載せる。
- **演劇のどの 1 本にも、目印を 1 つ付ける**（開発者: 「アクション行単位にしましょう。」）。イベントで選ばれたシーンの行も、同じである。字の無い、待たない 1 本には付けない。
- ID は、付けるたびに増える番号で、中身は pasta だけが読む。同じ行を 2 度通ったら、別の ID になる。英数字だけにする（areka の頼み）。

### 控えと、戻り方

- **pasta は、1 本ごとに控えを持つ。** 控えは、その 1 本の始まりの、再生位置・変数・アクター状態である。1 本の途中でシーンに着いたら、着いた時の状態で取り直す（再生位置は、着いたシーンの頭になる）。さくらスクリプトは控えない。
- **戻り方**: 選ばれた目印より後の控えを捨てる。今のシーンを頭から、出力を捨てて、目当ての行の手前まで早回しする（シーンの頭の控えなら、早回しは要らない）。控えの変数とアクター状態を置く。そこから 2 本返す。
  - 1 本目: 出し直しの印（`\![play,again]`）付きで、画面の状態を全部打ち、末尾で `\![raise]` する（字も `\x` も無い）。areka は、残る命令の値を全部既定へ戻してから当てるので、pasta は、いつも状態を全部書く（差分を出さない）。
  - 2 本目: 選ばれた行の区切りを、ト書きごとふつうに再生する（開発者: 「ト書きも再生対象です」）。目印の ID は、選ばれた行と同じにする。バックログの行は、この 2 本目で貯め直る。
- 早回しは、位置を合わせるためだけに使う（シーン 1 つは Lua の関数 1 つで、途中から入る口が無いため）。早回しの後に控えを置くので、早回しで代入がもう一度実行されても、スロット変数とローカル変数は二重にならない。
- **セーブとロードも、同じ仕組みである。** `スロット保存` は、いちばん新しい控えを、スロットへ書く。`スロット読込` は、その控えへ戻る（`novel-save-slots`）。シーンの頭に書いた `＞スロット保存` は、そのシーンの頭から続く（着いた時に控えを取り直すため）。行が待っている間の保存（設定の画面から）は、待っている行から続く。
- **弱点（受け入れる）**: 早回しで飛ばす途中の行の `＞` が、行の数の違う同名シーンを引き直すと、着く行がずれる。単語のランダム選択は行の数を変えないので、ずれない。マニュアルに 1 行書く。
- **控えの数**: 新しい方から決まった数だけ持つ（仮 100。`pasta.toml` で変えられる。数え方は目印の数）。それより古い行を選んでも、何も起きない。
- **控えを全部捨てる時**: `スロット読込`・`スロット消去`・前の物語が終わって新しく演劇を始める時（トークから演劇のモードに入った時、が候補。要件定義で決める）。ロードの直後は、ロード前の行へ戻れない。
- **着せ替え**: 戻るとき、「今は付いていて、戻り先では付いていない部品」を、pasta が値 0 で打つ。
- **舞台を閉じたとき**: ベースウェアは残る命令を全部「無い」に戻す。pasta の記録も、同じ時に空にする。
- 行の番号は、今のシーンに着いてからの、区切り（1 本）の通し番号で数える。途中の `＞` で呼んだ先の行も、同じ通し番号で数える。待たない印の在る行は、次の行と同じ 1 本に入るので、数えない。

### この spec が足す口（変数）

- 関数を 2 つ。スロット変数だけを深く写して返す関数と、スロット変数を全部消してから控えを写し入れる関数である。`pasta.save` の表は取り替えない。`require("pasta.save")` は表そのものを返すので、関数は別のモジュールに置く。空の控えを入れると「はじめから」になる。`novel-save-slots` も、この 2 つを使う。
- 保存できない値は、`toml-serialization` の決まりのまま（TOML に書けない値は、そのキーだけ外して警告）。控えにも同じ物差しを当てる。

### 事実（今の pasta）

- 実行時にソースツリーは無い（読み込み時に Lua へ変換して捨てる）。シーン 1 つは Lua の関数 1 つで、途中から入る口は無い。アクション行の頭ごとに `act:line()` が呼ばれる。変数は Lua のローカルでなく、`var`・`save` の表に在る。だから、文法・パーサー・変換器を触らずに作れる見込みである。
- 戻る形は、開発用のシーン再生（`OnPastaScene`。名前で指名したシーンを、ローカル変数を入れてから頭から再生する。`shiori/event/scene_play.lua`）と同じである。受け口を使い回せるかは、確かめていない。

### 設定のモード（開発者の決定。骨子 4 章の C）

- 目印を付けて控えを作るのは、柱 `＆再生モード` が演劇の行だけである。設定のモードの行には、目印を付けず、控えを作らず、バックログに貯めない。設定のモードの場面は、物語の再生位置を動かさない（`novel-talk-flow` の「設定のモード」）。
- 設定から単に戻る（`＞演劇再開`）は、何も戻さない。待っていた物語の行を、出し直しの印付きで、もう一度出すだけである。控えは使わない。
- 設定からロードで戻る（`＞スロット読込`）は、上の「戻り方」のとおりである。
- 設定の場面の中の `スロット保存` は、待っている物語の行の控え（いちばん新しい控え）を書く。

### ベースウェアへ頼むこと（`novel-areka-contract` の取り決めに書く。areka のセッションの見立て）

- 目印の無い行は、選べない（選んでも何も起きない）。
- 行を選ばれたら、ベースウェアは、その行を含めて後ろを捨てる。選ばれた行は、2 本目で貯め直る（開発者の承認。今のまま）。
- 字の無い 1 本は、バックログに行を作らない。

### 要件定義へ送ること

- 早回しの間は、外へ効く関数（`スロット保存` など）を実行しない形。
- 戻れない行（古くて控えの無い行）を選ばれた時、ベースウェアは後ろを捨てた後で、pasta は何も返さないので、バックログだけが欠ける。areka の勧めは、捨てる時を「選ばれた時」から「同じ目印（イベント名と ID）の行を貯め直す時」へ移すこと（遊ぶ人に見える結果は同じ）。骨子の決定にはせず、取り決めの要件定義で決める（開発者: 議題 E は「取り下げる」）。
- スロット変数でないグローバル変数への加算は、早回しと 2 本目の再生で、もう一度実行される。扱い（マニュアルに書くだけにするか）。
- 目印ごとに変数とアクター状態を覚える量（メモリ）。差分で持つか。
- 控えを全部捨てた後（`スロット読込` など）、ベースウェアのバックログに古い ID の行が残る。areka の勧めは、ロードの 1 本目に「バックログを空にする」合図を足すこと（正典に無い）。足さないなら、ID をロードをまたいで重ねないこと。
- 早回しは机の上の見立てで、動かしていない。早回しの間に、アクター状態の記録だけを進める形（外見の記録は、さくらスクリプトを組み立てる段で進む。`shiori/act.lua`）。
- 台本を直した後の古いセーブで、行の番号がずれたときの扱い（`novel-save-slots`）。
- 規模は、要件定義で測り直す。

### モデル

- 要件定義は Opus でよい（方式が決まったため）。

## 申し送り（2026-11-19 の暫定設計の照らし合わせより。持ち主の整理）

8 本の暫定設計を別々の係が書いたら、同じ仕事を 2〜3 本が別々の形で持っていた。骨子 5 章の持ち分どおりに、持ち主を 1 つにする。くわしくは `completed/novel-areka-contract/provisional-design-issues-2026-11-19.md` の 4 章と、`provisional-cross-check-interfaces.md`。この spec の暫定の設計と検証は、このフォルダの `provisional-design.md`・`provisional-design-validation.md`（正式な設計ではない。要件定義と設計の材料にする）。

- 再生位置と ID を、自分で数えない。`novel-talk-flow` が持つ物を読んで、控えに写す。
- 早回しの間かどうかの判定は、この spec が持つ。「早回しの間は何もしない物」（保存・読込・演劇再開・既読・柱の打ち手、など）の一覧を、この spec の要件に置く。
- 「いちばん新しい控え」を返す条件は、行が待っているかでなく、走り方から導く。
- 目印は、待つ 1 本には、どれも付ける（字が無くても）。置く所は、`novel-talk-flow` の枠の頭の 1 か所。
- ロードの道（`スロット読込` が、巻き戻しと同じ入口を通るか、直に飛ぶか）は、`novel-save-slots` と合わせて、設計で 1 つに決める。
- 先に入る spec は、後に入る spec の関数を呼ばない。先に入る spec が知らせの口を置き、後の spec が登録する。

## 決定（2026-11-19 の暫定設計の議論。骨子 8 章より、この spec の分）

骨子（`completed/novel-areka-contract/final-model-2026-11-19.md`）の 8 章が正である。上の節と食い違う所は、この節が勝つ。

- 今のシーンは、登録名で覚える。台本を直した後のロードは、同じ所へ戻るとは約束しない（議題 1）。ロードした先のシーンが無い時・番号が行の数を超える時の扱いは、この spec の要件定義で決める。
- **早回しは、抽選も引き直す。結果を覚える仕組みは、作らない**（議題 2。開発者: 「乱数だろうが早回し。ユーザーの選択です。」）。行がずれうる書き方は、作者の選択である。暫定設計が足した「着いた時の変数（head）」を控えに持つかは、決まっていない（要件定義で決める）。
- ロードと巻き戻しで戻った先では、階層に書いていない残る物は、止まる（議題 11）。
- 骨子に足した文: 控えへ戻った先の走り方は、いつも演劇である。出し直しは、待っている行のアクター状態を書く（変数と再生位置は、戻さない）。目印は、待つ 1 本には、どれも付ける（字が無くても）。

## 2026-11-20 棚卸の分割

上の「2026-11-20 棚卸の再測定」の「分割の案」のとおり、フェーズの線で 2 つに分けた。規模は 14〜17 で上限の 20 を超えないが、まとめたままだと、フェーズ 1 の版に入れるには確かめようの無い半分（バックログの行へ戻る）を抱えるか、ロードまで待たせることになるためである。**この節が、この spec の今の範囲の正である**（上の「2026-10-17 棚卸の分割」の In・Out は、この節と食い違う所を、この節で読み替える）。上の節の決定は、そのまま正で、持ち主だけが下のとおりに移る。

- **In（分割の後。控えと再開。フェーズ 1）**: 1 本ごとの控え（その 1 本の始まりの、再生位置・スロット変数とローカル変数・アクター状態。さくらスクリプトは控えない）。1 本の途中でシーンに着いたら取り直すこと（`scene-stage-attributes` の着いた時の知らせを受ける）。戻り方（今のシーンを頭から早回しして位置を合わせ、控えの変数とアクター状態を置き、2 本返す。1 本目は出し直しの印付きで画面の状態を全部打ち、2 本目は行をト書きごとふつうに再生する）。早回しの間かどうかの判定と、「早回しの間は何もしない物」の一覧。スロット変数を写し取る関数と、戻す関数。控えを全部捨てる時。着せ替えの値 0。「いちばん新しい控え」を返す条件（走り方から導く）。設定のモードの行では控えを作らないこと。演劇の 1 本でない応答（プロパティの読み出し・時計の読み取り・止まるエラーの 200・届かなかった 5 秒超えの応答・`OnPastaSetSaveVariable`・`shiori4-v4-host` の応答の外のさくらスクリプト）が控えを動かさないこと。ロード（`novel-save-slots`）に要るのは、いちばん新しい控え 1 つで、控えの列は要らない。テスト、マニュアル、スキル references の再生成。
- **移した物（`novel-backlog-rollback` へ。バックログの行へ戻る。フェーズ 2）**: 「バックログと目印」の全部（目印 `\![play,mark,…]`・演劇の待つ 1 本にだけ付けること・ID の決まり）。控えの列と、数の設定（仮 100。`pasta.toml`）。巻き戻しのイベントの受け口と、選ばれた目印より後の控えを捨てること。「ベースウェアへ頼むこと」のバックログの分。「要件定義へ送ること」のうち、戻れない行を選ばれた時・目印ごとに覚える量（メモリ）・控えを全部捨てた後のバックログ（空にする合図）。
- **移した物（`novel-areka-output` へ）**: 「舞台を閉じたとき」（ベースウェアが残る命令を全部「無い」に戻した時に、pasta の記録も空にする）。舞台は areka だけの物なので、そちらで作る。
- **順番**: `novel-checkpoint-rollback` → `novel-backlog-rollback`。後の方は、この spec の控えの倉に列を足し、`init.lua` だけを `novel-talk-flow` と共有する。この spec の前に、`novel-talk-flow`（今のシーン・区切りの番号・枠）と `scene-stage-attributes`（着いた時の知らせ・ロードで柱を打つ口）が要る。「2026-11-20 棚卸の再測定」の「先に要るもの」の `cue-command-runtime`（着いた時の知らせ・柱を打つ口）は、`scene-stage-attributes` と読み替える。アクター状態の置き場と「全部書く」口は、今までどおり `cue-command-runtime` と合わせる。
- **規模**: この spec は 10〜12。`novel-backlog-rollback` は 4〜6。
- **触るファイル（この spec）**: 新しい Lua のファイル 2 つ（控え・スロット変数の口）、`crates/pasta_lua/pasta_scripts/pasta/shiori/appearance.lua`（567 行。アクター状態の写しと「全部書く」）、`pasta/store.lua`（124 行）、`shiori/event/virtual_dispatcher.lua`（335 行。`co_scene` を消す所）、`novel-talk-flow` の枠（暫定設計の `pasta/play.lua`）へ早回しの判定を登録する口、マニュアルとスキル references。テストは新しいファイルに置く。
- **触るファイル（`novel-backlog-rollback`）**: 目印（`novel-talk-flow` の枠の頭の口へ登録）、控えの列（この spec の控えのファイル）、巻き戻しの受け口（新しいファイルと `shiori/event/init.lua` の読み込みの 1 行）、控えの数の設定（`loader/config/`・`validate/config.rs`・一致テスト）。詳しくは、その brief の「測定（2026-11-20）」。
- **要件定義のモデル**: 2 本とも Opus。

## 申し送り（line-end-wait より、2026-11-26）

- **変わった事実（トークン）**: `act:line()` は `[ghost] line_newlines` によらず、いつも印 `_seam_next` を立てる。`act:build()` の `talk`・`sakura_script` のトークンの表には `seams` の欄がいつも付く（意味とずらし方は今のまま）。上の「`line_newlines` が 0 でないときだけ印を立てる」は古い。
- **変わった事実（組み立て）**: `BUILDER.build` は、アクターのまとまりごとに `find_line_ends` を 1 回呼び、トークンの添字ごとの行末（`{ pos, author_wait }`）を `emit_inner_token` → `inner_token_to_string` → `join_lines`（位置の写し替え）→ `talk_to_script(actor, text, column, line_ends)` へ渡す。行末は継ぎ目・`choice`・まとまりの終わりで閉じる。
- **変わった事実（変換）**: `talk_to_script` に 4 つ目の引数 `line_ends` がある。省くと最後の見える字が行末になる。行末のキー（`script_wait_*_eol`）を書いたアクターだけ、行末の待ちが変わる。
- 見直しが要る論点: この spec がまとまりの切れ目・台詞の結合・トークンの種類を変える、または台詞の外に字を出すトークンを足すなら、行末の位置が変わるか（`find_line_ends` が閉じる所と読み飛ばす型）。
- 参照: `.kiro/specs/completed/line-end-wait/design.md` の「LineEndFinder」「Revalidation Triggers」、マニュアル `book/src/internals/talk-output.md` の「行末の待ち」。

## 2026-12-05 棚卸の再測定（main 08ee9098）

- **前提の変化（取り決め）**: 取り決めの章 `book/src/reference/baseware-contract.md`（版 1）で、出し直しの印は `\![play,again]`、戻る時の 1 本目は `\![play,again]`＋状態＋`\![raise,OnPlayNext,ID]`（字も続きの命令も無い）、2 本目はふつうの 1 本、と決まった。areka は出し直しの印で「残る命令の表」の「出し直しで」の列のとおりに値を既定へ戻し、単発の音と声を止める。目印 `\![play,mark,…]`・`\![play,clearlog]`・`\![play,unmark]` は `novel-backlog-rollback` の分。
- **見つけた穴（SSP）**: areka でないベースウェアへは `play` の命令を出さないので、SSP のロードの 1 本目は印なしで、既定へ戻す働きも無い。「全部書く」を、変えていない値（表情の既定・位置・大きさ・透明度）まで正典のタグで書くか、戻り先と今の差を打つかを要件で決める（着せ替えの値 0 と同じ問題）。
- **前提の変化（ソース）**: コメントの整理（a3e9bead）で行が詰まった: `virtual_dispatcher.lua` 314（止まっている場面を返す所 219）・`event/init.lua` 333（`set_co_scene` 111・`RES.ok` 313・318）・`shiori/act.lua` 357・`entry.lua` 118（`STOP.response` 99）・`callback.lua` の `RES.ok` 117・194・`store.lua` 122・`clock.lua` 273。`appearance.lua` 567 は動いていない。`sakura_builder.lua` は `line-end-wait` で 811 行になったが、この spec は触らない（早回しは組み立ての前に捨てるので、行末の待ちは効かない）。
- **前提の変化（保存）**: `shiori-debug-toggle` で、読み込みの時に `save.toml` の頭の `デバッグ`／`debug` を読むようになった（`debug/config.rs`。場所は `persistence.rs` の `save_file_path` 101 行）。スロット変数でないので、控えにも戻しにも入らない。前提は動いていない。
- **触るファイル**: 「2026-11-20 棚卸の分割」の一覧のまま（新しい Lua のファイル 2 つ・`appearance.lua`・`store.lua`・`virtual_dispatcher.lua`・枠へ登録する口）。`act.lua`・`element_gen.rs` は触らない。
- **規模**: 10〜12 のまま。
- **先に要るもの**: `novel-talk-flow`（今のシーン・区切りの番号・枠）・`scene-stage-attributes`（着いた時の知らせ・柱を打つ口）。`novel-areka-contract` は済んだ。ファイルの重なり（未完了）: `novel-talk-flow`（`store.lua`・`virtual_dispatcher.lua`・枠のファイル）、`cue-command-runtime`（`appearance.lua`）、`scene-stage-attributes`（`store.lua`）、`scene-exact-match`（`virtual_dispatcher.lua`）、`novel-backlog-rollback`（控えのファイル。後に置く）。演劇の 1 本でない応答を拾わない作りで `entry.lua`・`callback.lua`・`event/init.lua` を触るなら、`shiori4-v4-host`・`shiori4-v4-lua-api` とも重なる。
- **種別**: 機能（過去の時点の控えも、戻る仕組みも無い）。
- **要件定義のモデル**: Opus。
- **分割の案**: 不要（2026-11-20 に分けた後）。
- **見つけた穴・古くなった記述**: 「areka への依頼」（114 行）の手順の指し先は、棚卸で取り決めの章へ直した。「要件定義へ送ること」の areka の勧め（捨てる時を移す）とバックログを空にする合図は、取り決めが「選ばれた時に捨てる」と `clearlog`・`unmark` で閉じた（`novel-backlog-rollback` の分）。前回から残る: 演劇の 1 本でない応答（プロパティの読み出し・時計の読み取り・止まるエラーの 200・届かなかった 5 秒超えの応答・`OnPastaSetSaveVariable`・`shiori4-v4-host` の応答の外のさくらスクリプト）が控えを動かさないことを、要件で決める。「申し送り（onhour-talk-recount より）」の「上の『2026-11-12 棚卸の再測定』」は消した節を指す。

## 申し送り（cue-command-runtime より、2026-12-06 の実装時）

- 戻すための口（`pasta.cue`）: `CUE.snapshot_actor()`（アクターに付く値の深い写し）・`CUE.restore_actor(tbl)`（消してから置き直す）・`CUE.push_actor_state(act, actors)`（覚えた値を、同じ値でも出す印 `force` 付きで積む。`actors` を省けば割り当てのアクターと覚えた値のアクター）。
- 全部書きで、割り当てに無いアクターのトークンは黙って飛ばす（失敗の表記を出さない。2026-12-06 の開発者の判断）。
- 音のトークンは全部書きされない（`force` の経路が無い）。音を戻すなら、この spec で決める。
- 全部書きのトークンは `on_push` の受け手を通らない。

## 申し送り（scene-stage-attributes より、2026-12-06 の要件ディスカッション）

- 着いた時の知らせは 2 段である。着いた瞬間（そのシーンの最初の行より前の状態）に「仮」が来るので、控えの取り直しはここで行える。数えないと決まった時は「取り消し」が来る（台詞の無いイベントで取った控えは捨てる）。
- ロードの口は、階層の柱のうち残る命令と登録された柱だけを打ち、瞬間の命令（効果音など）は打たない。階層に書いていない残る物（区分の音量を除く）は止める。知らせは出さない。
