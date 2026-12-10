# 設計の検証: novel-checkpoint-rollback

- 日付: 2026-12-09
- 対象: `design.md`（`requirements.md`・`research.md`・`brief.md`・steering と、今のコードに照らした）
- 進め方: 対話なし。コードは自分で読んだ（`play.lua`・`play_frame.lua`・`pillar.lua`・`shiori/act.lua`・`shiori/event/init.lua`・`shiori/event/play.lua`・`act.lua`・`sakura_builder.lua`・`persistence.rs`・`grammar.pest`・`scene_cond.rs`・`pasta_check` の `conditions.rs`）。cargo は走らせていない。

## Review Summary

設計は、今の仕組み（出口の確定・登録して知らせを受ける形・Lua だけのコルーチンの鎖）に素直に乗っていて、要件 1〜17 の対応も欠けが無い。頭出しを読込の要求の中で走らせ、`build` を止めて「戻す物を変数だけにする」筋は、コードを読んでも成り立つ。ただし、戻らない物が設計の言う一覧より 2 つ多く、1 本目が値なしになる道が 1 つ在る。表の記法は、条件のキーの持ち方が設計の中で 2 通りに書かれ、`pasta_check` に直す所が 1 つ漏れている。どれも設計の骨組みは変えずに直せる。

### 頼まれた 3 つの見立て

- **(a) 最小か**: ほぼ最小。新しい部品（控えの係・変数の係・4 つの関数・`APPEARANCE.write_all`・`PASTA.field`）は、どれも要件に結び付く。頼まれていない物は小さい 2 つだけ（下の「小さい指摘」1・2）。
- **(b) `build` を止めれば、戻す物は変数だけか**: 外見の記録・割り当て・残る命令・時間切れ・続きの決まり・既読・着いた知らせは、確かに動かない（着いた知らせは `PILLAR.stage` に結ばれず、出口で「取り消し」になる。N=1 と着いた時の控えでは、続きが `STORE.co_scene` に入るので持ち越されて、2 本目で確定する）。漏れは `STORE.last_global_scene` と、1 本目が値なしになる時の動き（Critical Issue 2）。
- **(c) `＾` の道が持ち場でそろうか**: 文法は成り立つ（`＾` は `id` の字でなく、`fields?` を名前の直後・`s` の前に置けば、要件 17.2・17.3・17.6 のとおりに読める。失敗の表記は `FAILURE.var` を変えずに出る。選択肢の条件も `scene_cond.rs` の 1 か所を通る）。そろっていないのは条件のキーの扱い（Critical Issue 1）。

## Critical Issues

### 🔴 Critical Issue 1: 条件のキーの道筋の持ち方が 2 通りに書かれ、`pasta_check` の検査が 1 つ漏れている

- **Concern**: 「AST」の節は「`AttrBody` の条件とフラグの変数に `fields: Vec<FieldKey>` を足す」と書き、「変換結果」の節と `research.md` 9.2 は「キーの文字列に道筋を続ける（`"＄一覧＾1＾表題"`）。`SceneAttr` は変えない」と書く。今の `AttrBody::Flag` は中身を持たず、変数は `Attr.key` の文字列なので、どちらで作るかで触るファイルが変わる。文字列で持つなら、`crates/pasta_check/src/validate/conditions.rs:55` が `a.key.strip_prefix("＄＊")` の残り全部を変数の名前として見るので、`＆＄＊一覧＾自動保存` に「どこでも代入していない」の指摘が誤って出る。このファイルは Modified Files に無い。キーに書いた変数（`＾＄＊番号`）も、この検査に掛からない。
- **Impact**: 要件 16.7（同じ形として扱う）と 17.10（条件で使える）が、検査の所で崩れる。マニュアルに載せる「つづきから」の書き方で、偽の指摘が出る。
- **Suggestion**: キーは文字列で持つと決め、AST の節から `AttrBody` を外す。道筋を割る関数を 1 つ（頭の変数・段の並び）置き、`scene_cond.rs` と `conditions.rs` が同じ物を使う。Modified Files に `conditions.rs` を足し、`pasta_lua/src/context.rs` と `pasta_check` の `scenes.rs` は「キーをそのまま通すので変えない」と書く。あわせて、`PASTA.field` と `lookup` の引き方の端を 1 か所に書く: 頭に 0 の付く数（`＾０１`。Lua は数 1 → 文字列 `"1"`、Rust は段 `"01"`）、キーの変数の値が文字列・数でない時、メタテーブルを通すか（`lookup` は `raw_get`）。照らすテストの見本に、この 3 つを入れる。
- **Traceability**: 16.7・17.5・17.7・17.10
- **Evidence**: `design.md`「表の記法」の「AST」「変換結果」「実行時」、「Modified Files」の Rust の一覧、「ツールと文書」

### 🔴 Critical Issue 2: 頭出しの後に「変数だけ戻せば元どおり」にならない所が 2 つ在る

- **Concern**:
  1. **1 本目が値なしになる道**。`SHIORI_ACT_IMPL.build` は、ト書きと割り当てだけの列で何も出なかった時に `nil` を返す（`shiori/act.lua:130-133`。`spot`・`clear_spot` は出力に数えない）。`FRAME.close` は `nil` をそのまま返すので、続きのイベントも付かない。控えに表情の記録も既定のサーフェスも無く、アクターに付く値も無く、柱の値が今と同じ時、手順 7 の 1 本目がこれに当たる。`coroutine.yield(nil)` は `resume_until_valid` が飛ばして A を再開する（`shiori/event/init.lua:168-173`）ので、`CHECKPOINT.restore` が呼んだ側へ戻り、`slot_load` は「戻ってきたら失敗」と読んで札を出し、呼んだシーンの残りが走る。その時点で、変数・控え・待っている続きは、手順 6 でもう置き換わっている。
  2. **`STORE.last_global_scene`**。B の `init_scene` が頭出しの頭で書き換える（`act.lua:213-215`。`build` の外）。読込が失敗しても戻らない。選択肢の飛び先は、出どころが分からない時にこの値を使う（`choice_route.lua:19-21`）。同じ「黙って走らせる」形の `recommend.lua:137-142` は、この値を控えて戻している。
- **Impact**: 1 は、読込が成ったのに失敗と知らされ、要件 5.5・11.2 が崩れる（章の頭の自動保存を、表情を持たないアクターで読み込む、という素直な使い方で起きうる）。2 は、要件 11.8 の「何も変えず」と、B-5 の「失敗で戻すのは変数だけ」が言い切れない。
- **Suggestion**: 1 は、形 `return` の 1 本は中身が空でも続きのイベントを付けて必ず文字列を返す、と決める（`FRAME.close` か手順 7 のどちらで守るかを書く）。テストに「何も書く物が無い控えへ戻る」を足す。2 は、手順 3 で控えて、失敗の手順 5 で戻す 1 行を足す。B-5 の「戻す物・戻らない物」の一覧に、`last_global_scene` と、`＞自動トーク停止` などの組み込みが動かす `STORE` の値（要件 6.6 で受け入れ済み）を書き足す。
- **Traceability**: 5.5・6.3・11.2・11.7・11.8
- **Evidence**: `design.md`「戻り方（`CHECKPOINT.restore` の手順）」の 5〜7、「ShioriAct の変更」、「設計で決めたこと」の B-5

## Design Strengths

- **止める所が 1 か所**。頭出しの間の `build` を丸ごと止める決め方は、`research.md` 9.2 の「組み立ててから記録を戻す」案より、戻す物がはっきり少ない。着いた知らせ・外見の記録・時間切れが動かないことは、コードで確かめられた。1 本目の画面を、記録を直に書き換えずにトークンで書く（B-4）ので、記録と画面のそろえ（7.6）に新しい仕組みが要らない。
- **在る物を使っている**。保存は `@pasta_persistence.save`、柱は `PILLAR.apply`、全部書きは `CUE.push_actor_state`、1 本目の枠は `FRAME.return_script`、値なしの表記は `FAILURE.var` のまま。Rust の保存の口と `SceneAttr` を変えない。控えを取る所と頭出しで止まる所が同じ口（着いた知らせ・`on_line_start`）なので、「取った時の状態」と「置く時の状態」がずれない。

## 小さい指摘（すぐ直せる物）

1. `PLAY.continue_with` は要らない。`PLAY.after_drive` は今も `_stage_resume.co` しか読まないので、`act._stage_resume = { co = B }` と置けば、`play.lua` の `after_drive` と `stage_resume` の続きの行を変えずに済む。
2. `CHECKPOINT.discard(act, "stage_start")` と `keep` の引数は、この spec では何も消さない（設計も「消す物は無い」と書いている）。後の spec は `PLAY.on_stage_start` に自分で登録できる。`on_discard` は `clear` と `restore` だけにできる。
3. `SLOT_VARS.restore_shared` は、関数などを中に持つ表を、その欄を外した写しで置き換えてしまう（設計の Risks は、いちばん上の名前だけを言っている）。写しで何かを外した名前は戻さない、と決める。
4. 表情の戻し（7.3）。控えにも既定にも表情が無いアクターは何も書かないので、今の表情が残る。位置と同じに「戻せない」とマニュアルに書くか、決める。
5. `EVENT.drive` が再開していない所（おすすめメニューのシーン・`＊チェイントーク中断` のシーン）から `＞スロット読込` を呼ぶと、1 本目の `yield` が出口へ届かない。手順 1 の誤りの確かめに入れる（`MISUSE`）。
6. 設定のシーンの頭（最初のアクション行より前）の `＞スロット保存` は、演劇の最後の行がまだ確定していないので、1 行前の控えを書く。Open Questions 1 と同じ議題で扱う。
7. Data Models の見本の `args = []` は、今の物差しでは空の表（`[…args]`）で書かれる。読み戻しても表なので、形の確かめには響かない。

## Final Assessment

- **Decision**: GO（条件付き）
- **Rationale**: 今の仕組みとの食い違いも、要件の欠けも無く、作る道筋が見えている。Critical Issue 1・2 は、設計の文を数か所直せば済み、骨組みは変わらない。
- **Next Steps**:
  1. 設計ディスカッションで、Critical Issue 1・2 の直し方を決めて `design.md` に入れる（Open Questions 1〜11 と一緒に）。
  2. 小さい指摘 1・2 は、`novel-talk-flow` のファイルへの変更を減らすので、採るかを同じ場で決める。
  3. 直した後に `/kiro-spec-tasks novel-checkpoint-rollback` へ進む。

## 確かめていない所

- cargo とテストは走らせていない（頼まれた範囲の外）。B-2 の `pcall` の中の `yield` の実験は、設計の記録を信じた。
- `pasta_lsp`・`pasta.tmLanguage.json`・マニュアルの色付けの中身は、直す所の一覧だけを見た。
- 1 本目が値なしになる条件は、コードの読みで導いた（実際に走らせていない）。
