# Brief: novel-state-reads

## Problem

見本のノベル（`hello-novel-sample`）を DSL だけで書くと、エンジンが持っている状態を場面から読めない所が 2 つ残った。作者はそこで回り道を書いている。見本は「わかりやすい pasta DSL でノベルが作れる」ことを示すための物なので、回り道はそのまま作者の手間であり、DSL の穴である（開発者の方針: 見本で見つかった穴は pasta の側で吸収する。見本で Lua を使わない）。

## Current State

`hello-novel-sample` の design.md「回りくどい 5 か所の表」のうち、実装の途中で 3 つ（2・4・5）を pasta の側で直し、次の 2 つが残った。

1. **どれかのスロットに保存があるか**（`＊タイトル`）
   - 見本の書き方: `＄有り＝＠スロット情報（１）＾日時＆＠スロット情報（２）＾日時＆＠スロット情報（３）＾日時＆＠スロット情報（「自動保存」）＾日時` で日時をつなぎ、選択肢の条件 `＠？つづきから　＆＄有り≠「」` で「つづきから」を出し分ける。
   - 困りごと: スロットの数を変えると、この 1 行も直さなければならない。「保存が 1 つでもあるか」という読みたいことが、文字列の連結と空文字の比較に化けている。マニュアル `book/src/novel/system-screens.md` の作例も同じ形を写している。
2. **設定の場面から、演劇を取っておいているかを読めない**（`＊タイトル`・`dic/30-desktop.pasta`）
   - 見本の書き方: トークの走り方の間にメニューのボタンや Escape が届いたら、`30-desktop.pasta` の `＆優先：１` の入口でタイトルへ送る。タイトルの中のボタンと Escape は、タイトルのローカルで拾って何も出さない。
   - 困りごと: 設定の場面（メニュー・保存画面など）は、演劇中断で取っておいた 1 本があるか（「演劇へ戻る」を出してよいか）を読めない。そのため、演劇の外からメニューへ入る道を画面の流れで塞いでいる。エンジンは `STORE.play.held`（`pasta/shiori/event/play.lua` の `GLOBAL.stage_resume`）で取っておいた 1 本を知っている。
   - 同じ回り道が増えた: タイトルから開ける `＊読込画面` と `＊設定画面` も、ボタンと Escape をそれぞれのローカル（`・OnMouseClick　＆＄ｒ４＝Menu`・`・OnKeyPress　＆＄ｒ１＝２７`）で拾って何も出さない。設定画面の分は `hello-novel-sample` のタスク 2.17 で足した（タイトル →「設定」→ ボタンで演劇の無いメニューが開き、「保存」で場所の無いスロットが本物の保存を上書きしたため）。

## Desired Outcome

- 上の 2 つを、作者が DSL で素直に書ける。見本の `＊タイトル` と `30-desktop.pasta` から回り道が消える。
- 穴を埋める spec は、同じ変更で見本の辞書（`crates/pasta_sample_ghost/ghosts/hello-novel/`）とノベルの部の作例（`book/src/novel/system-screens.md` ほか）を直し、`node book/tools/gen-skill-refs.mjs` で references を作り直す。見本のテスト（`crates/pasta_sample_ghost/tests/novel_*`）も同じ変更で直す。

## Approach

書き方は要件の議論で決める（ここでは決めない）。議題にする観点:

- 作者の自然な書き方を先に考える（実現の都合で作者に手間を足さない）。状態の保存や呼び出しの対を足す前に、シーンの属性（柱）と階層で決まる形を探す。
- 1 は、`＠スロット情報` の読み方の延長（例: スロットの一覧や「どれかに保存があるか」を返す読み）か、選択肢の条件に書ける形か。
- 2 は、演劇を取っておいているかを `＄＊…` の特殊な変数として読むか（2.15 で、エンジンの特殊な変数は load で値を入れ、validate は値の在る変数として扱う決まりにした）、別の形か。
- 用語は `.kiro/steering/novel-terms.md` を先に見る（演劇・設定・演劇中断・演劇再開・スロット）。用語の議題は 1 つずつ決める。

## Scope

- **In**: 上の 2 つの読み方、見本の辞書とノベルの部の作例とテストの書き直し、文法の章と references。
- **Out**: セーブ変数の既定値（`save-variable-defaults`）。スロットの数を作者が決める口。保存画面・読込画面の作りの変更（2.8 で選択肢の表示の字に参照を書けるようにして片付いた）。

## Boundary Candidates

- 読みの口（Lua の GLOBAL の関数か、特殊な変数か）と、それを DSL から書く形
- 見本とマニュアルの書き直し

## Out of Boundary

- 演劇中断・演劇再開そのものの振る舞い（完了済み `novel-talk-flow`・`novel-checkpoint-rollback` の物）
- スロットの読み書きの仕組み（`novel-checkpoint-rollback` の件 2）

## Upstream / Downstream

- **Upstream**: `hello-novel-sample`（見本と作例がこの spec で直す対象）、`novel-checkpoint-rollback`（`＠スロット情報`）、`novel-talk-flow`（演劇中断・演劇再開）
- **Downstream**: ノベルを書く作者。`novel-backlog-rollback` の画面も同じ読みを使う見込み

## Existing Spec Touchpoints

- **Extends**: なし（完了済みの spec の口に読みを足す）
- **Adjacent**: `save-variable-defaults`（同じ「load で値を入れる」決まりを使う見込み）、`appearance-in-rust`（組み立てを Rust へ移す。この spec は組み立てを触らない）

## Constraints

- 見本で Lua を使わない。作者が書く口は DSL で（pasta.toml の表ではなく）。
- 既定の前方一致の場面選びと、見本の `match = "exact"` の両方で動くこと。
- x86 と x64 の両方でテストを走らせる。

## 申し送り（save-variable-defaults より）

- pasta が値を入れる変数の一覧は `pasta_core::ENGINE_SAVE_VARS`（`crates/pasta_core/src/save_default.rs`）に移った。pasta_check はこれを `pub use` している。
- pasta が既定値を入れる変数は、Lua の `pasta/save_default.lua` の表にある（`pasta/save.lua` は保存を読む → `既読スキップモード`＝切 → 既定値を入れる、の順）。
- 変数を足すときは、この 2 か所の両方に足す。片方だけだと一致テスト `engine_save_vars_have_values_after_load` が落ちる。`pasta_` で始まる名前は `[save.default]` で予約の名前になり、`ENGINE_SAVE_VARS` に載せたものだけが作者の既定値で書き換えられる。
- 参照: `.kiro/specs/completed/save-variable-defaults/design.md` の Revalidation Triggers。

## 2026-12-22 棚卸の再測定（main 99031b4f）

- **前提の変化**: 初めての測定。2 つの回り道は今も見本に在る（`20-system.pasta` 15・19・41〜45・154・157・202・205 行、`30-desktop.pasta` 3〜7 行、作例は `system-screens.md`）。組み立ての Rust 化は効かない。
- **どの形でも触るファイル**: 見本の `20-system.pasta`・`30-desktop.pasta`、見本のテスト（`novel_system_test.rs` 608・`novel_desktop_test.rs` 328、要れば `novel_story_test.rs` 504）、`system-screens.md`、文法の章と生成スキル。
- **関数で読む形（`＠スロット情報` の延長か、新しい関数）**: `shiori/event/slot.lua` 177（保存の有無）、`shiori/event/play.lua` 208（演劇の有無）、`builtins.rs` の `GLOBAL_NAMES`、`slot_event_test.lua`・`play_event_test.lua`、`call-jump.md`・`script-api.md`・`debug/validate.md` の名前の一覧。
- **特殊なグローバル変数で読む形**: `pasta_core` の `save_default.rs`（`ENGINE_SAVE_VARS`）、`save_default.lua` か `save.lua`、値を書く所（`slot.lua` と、`STORE.play.held` を書く `pasta/play.lua` 510 の 4 か所）、`variables.md`。保存ファイルに残るので、起動の時に演劇の有無を無しへ戻す。
- **イベントごとにローカル変数へ入れる形（`＄ｒ０` と同じ道）**: `shiori/act.lua` 427・`shiori/event/init.lua` 362。`scene-anchor-link` と重なりうる。**シーンの属性で書く形**: 条件の検索（`scene.lua`・`search/`）まで広がる。
- **形を選ぶ時の事実**: 条件（`＆＄…`）の左に書けるのは変数だけで、関数は書けない（`grammar.pest` の `attr_cond`）。関数で読む形は 1 行の代入が要り、`＊OnMouseClick` のようなシーンの行の条件には直に使えない。変数の形なら使える。
- **規模**: 9〜11（変数の形なら 11〜13）。
- **先に要るもの**: 無い。
- **同じウェーブの約束**: `checkpoint-absent-actor-look` とは、この spec が `checkpoint.lua`・`checkpoint_test.lua` を触らず（`CHECKPOINT.latest` を呼ぶのはよい）、あちらが `shiori/event/play.lua`・`play_event_test.lua`・`slot_event_test.lua` を触らなければ並べられる。`call-jump.md` は別の節。`scene-anchor-link` とは、この spec が `shiori/act.lua`・`shiori/event/init.lua` を触らず、あちらが `pasta/play.lua`・`shiori/event/play.lua` を触らなければ並べられる。
- **種別**: 機能。**要件定義のモデル**: Opus（足すのは読み 2 つ。保存の形も文法も変えない見込み）。**分割の案**: 分けない。
- **見つけた穴 1**: 「演劇を取っておいているか」の意味を先に決める。`STORE.play.held` は、演劇から `＞` で設定へ着いた時（待ちが無い）も、トークから設定を開いた時も入る。「演劇へ戻る」を出してよいのは、待っていた 1 本（`held.wait`）が在る時である。「保存」を出してよいのは `CHECKPOINT.latest` に控えが在る時で、同じ条件ではない。まだ確定していない `act._play_held_op` を先に見るのは `＞演劇再開` と同じ。
- **見つけた穴 2**: メニューから `＞タイトル` へ移っても、行き先が設定のままなので `STORE.play.held` は消えない（`play.lua` の `leave_setting`。コードを読んだだけ）。マニュアルの `system-screens.md` 269 行と `block-structure.md` 885 行は「捨てられる」と書いている。読みを足すと、このタイトルで「演劇が在る」と答えるので、動きと文のどちらを正とするかを要件で決める。
- **見つけた穴 3**: 「どれかに保存があるか」は、自動保存と、名前の付いたスロットも数えるか。形の崩れたスロットは、`＠スロット情報` と同じく無いものと数えるのがよい。
