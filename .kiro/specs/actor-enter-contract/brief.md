# Brief: actor-enter-contract

2026-12-15 の discovery で起票した。areka のセッション（`composite-shell` の要件の前の相談）との 4 回の相談から出た。

> **2026-12-22（開発者の決定）**: areka の新しい命令を前提とするので、areka の着地待ちにする。出し直しと読込で外見の記録が巻き戻らない不具合の直しは、`checkpoint-absent-actor-look` に切り離した。
>
> **2026-12-22（`scene-anchor-link` からの申し送り）**: 取り決めの版 2 と依頼書 08 は、`\x` の待ちの間のリンクのクリックで使った。この spec は、版 3 と、依頼書の次の番号を使う。下の「版 1」「版 2」は読み替える。

## Problem

- **pasta の作者**: 1 つのスポットを何人かのアクターで交代に使うと、pasta は交代のたびに表情と着せ替えを出し直す（`book/src/grammar/actor-dictionary.md`「同一スポット共有時の外見の復旧」）。出し直すのは、交代先のアクターが指定したことのあるパーツだけである。前の人が付けたパーツで、交代先が触れていない物は残る（`actor-surface-restore` の要件 3.5）。シェルの初期状態・`multiple`・利用者がメニューで替えた着せ替えは、pasta には分からない。
- **areka**: 取り決めの版 1 の並びの命令 `\![play,cast,set|clear,…]` は、ウィンドウモード（舞台）の中だけの命令である。デスクトップのゴーストで、誰がどのスコープに立つかをベースウェアに伝える命令は無い。そのため、着せ替えを人ごとにしまっておく所を、ベースウェアの側に作れない。

## Current State

- 取り決めの章 `book/src/reference/baseware-contract.md` は版 1（v0.6.6 で公開）。依頼書 7 通（`doc/areka-requests/`）は、全部 areka に「受けた」（`mapping.md`）。版の表の「満たす最初の areka の版」は「未定」。
- `play,cast` を出すコードも受けるコードも、pasta と areka の main に無い（2026-12-15 に文字列で検索）。pasta が `play` の命令を出すのは `novel-areka-output` の仕事で、まだ始まっていない。
- 外見の記録と復旧は `pasta_scripts/pasta/shiori/appearance.lua`（`restore`・`observe`・`write_all`）。話者の切り替えは `sakura_builder.lua` の `emit_actor_switch`。出し直しと読込は `pasta/checkpoint.lua` の `push_screen`。
- areka の `composite-shell` は、2026-12-15 に「areka は別名の参照だけを持ち、アクターを知らない」案（`\s[さくら/微笑み]` を pasta が出す）で決まった。その上で、アクターを「着せ替えのしまい先の名札」としてだけ入れる方向にした（areka のセッションの報告）。

## Desired Outcome

- 取り決めが版 2 になり、並びの命令が、デスクトップでも舞台でも使える `\![actor,enter,名前,スコープ]`・`\![actor,leave[,名前]]` の 1 つに揃っている。`play,cast` は取り決めから消えている。
- 依頼書に版 2 の追いが足され、対応表と版の表が直っている。areka のセッションへ知らせてある。
- SSP へ出すさくらスクリプトは、1 バイトも変わらない。

## Approach

areka のセッションに伝えた案（**決定ではない**。下の議題で決める）:

- `\![actor,enter,さくら,0]`: さくらがスコープ 0 に登場する。そこに居た人の着せ替えをその人の名前でしまい、さくらのしまってある着せ替えを丸ごと戻す。別のスコープに居たら、そこからしまって移る。既にそこに居れば何もしない。初登場は、シェルの初期状態。
- `\![actor,leave,さくら]`: しまって空ける。引数なしの `\![actor,leave]` は全部を空ける（版 1 の `clear` の代わり）。
- 着るシェルは任意の引数（仮 `--shell=ゴースト/シェル`・`--side=0`）。版 1 の set のゴースト・シェル・側にあたる。
- 話し手のスコープは切り替えない。`\p[N]`・`\s[…]`・`\![bind,…]` の意味は変えない。
- 舞台では、版 1 の並びの決まり（値を持って移る・席の名前・`speaker` の既定・マウスの Reference8）を `enter` が引き継ぐ。

取り決めは書き直さず、版を 2 に上げる。版 1 は公開済みで、依頼書が「受けた」まで進んでいるため（章の「版の表と取り決めを変える手順」）。

pasta の側の直しは、この spec で持つ物と、`novel-areka-output` へ送る物に分ける:

- **この spec**: 取り決めの章・依頼書の追い・対応表・用語表（文書だけ）。
- **`novel-areka-output` へ送る**: 話者の交代で `enter` を出す所、areka 向けに着せ替えの復旧を止める枝、`enter` の後に `\s` を必ず出すこと（今は 2 人の記録が同じ `\s[smile]` だと交代でも省く。単体で確認）。どれも areka へ出す形で、areka の実装を待つ。

## Scope

- **In**: 取り決めの章の版 2（命令の表・1 本の形・作例・出し直し・並び・パラレル・残る命令の表・SSP と areka への出し分け・名前の決まりの `play` の例外・版の表）、依頼書の追い（05 の追いは要る。作例だけが古くなる 01・03 は知らせの扱いを要件で決める）、`mapping.md`、用語表（`novel-terms.md`）に足す言葉、`novel-areka-output` の brief の申し送りの確かめ、areka のセッションへの知らせ。
- **Out**: 出し直しと読込で、並びに居ないアクターの外見の記録を戻すこと（`checkpoint-absent-actor-look`）。areka へ `enter`・`leave` を出すことと、着せ替えの復旧を止める枝（`novel-areka-output`）。areka の側の実装と、areka のリポジトリの書き換え。`appearance.lua` の Rust への移し（`appearance-in-rust`）。前の人が付けたパーツを SSP で自動で外すこと（要件 3.5 の変更。下の議題 9）。

## Boundary Candidates

- 取り決めの文書（章・依頼書・対応表・用語表）

## Out of Boundary

- さくらスクリプトの組み立て本体（`sakura_builder.lua`）と外見の記録の規則（`appearance.lua`）。出し直しの時に記録を控えの値へ戻すこと（`checkpoint-absent-actor-look`）。
- マウスのイベントでアクター名を引くこと（`event/mouse.lua` の `resolve_actor`）。読み込み時の `spot` で引くのは `touch-poke-shortcuts` の要件 4.1 で決めた仕様で、不具合ではない。

## Upstream / Downstream

- **Upstream**: `novel-areka-contract`（版 1 の章）、areka の `composite-shell` の決定。
- **Downstream**: `novel-areka-output`（版 2 の命令を出す）。areka の `composite-shell`・`shell-multi-compose`・`ghost-material-metadata`・`play-package`・`parallel-visual-script`・`areka-script`（areka の側で書き直す）。

## Existing Spec Touchpoints

- **Extends**: なし（`novel-areka-contract` は完了済み。章は取り決めを変える手順で直す）。
- **Adjacent**: `novel-areka-output`（`enter` の出力。申し送りを足した）、`appearance-in-rust`（完了済み）、`novel-backlog-rollback`（目印。章の同じ節を触るなら別のウェーブ）。

## Constraints

- areka に関わる決め（命令の形・値の寿命・表情の扱い）は、areka のセッションに見立てを聞いてから決める。返事を待つ間、この brief では「決定」と書かない。
- 取り決めを変える手順（章を直す → 版を上げる → 追いの依頼書 → areka へ知らせる → 対応表）に従う。前の依頼書は書き換えない。
- 新しい言葉（名札・しまう など）は、用語表へ先に足してから使う。用語は 1 つずつ決める。
- SSP へ出す形は変えない。
- 版は未定（areka の着地待ち。2026-12-22）。規模の見立ては 6〜8（文書 5〜7・知らせ 1）。Opus。

## 要件の段で決めること（開発者の裁定）

1. 命令の名前 `actor` を、`parallel` と同じく `play` の外の例外として認めるか（勧め: 認める）。
2. 「`enter` は表情を変えない」とするか。デスクトップでは絵がスコープに残り、直後の `\s` で替わる。舞台では絵が人と一緒に移る（勧め: そうする）。
3. 出し直しで、しまった着せ替えを全部捨てるか（勧め: 捨てる。並びは戻さない。メニューで替えた分も消える）。
4. 絵の無い話者（`surface`・`dressup` も `\s` も無い）に `enter` を出さない見分け方（勧め: 今の復旧と同じ条件から始める）。`novel-areka-output` と一緒に決める。
5. デスクトップで別のスコープへ移った後、元のスコープに残る絵を pasta が `\s[-1]` で消すか（勧め: SSP と見え方を揃えるため、まず残す）。
6. 同じ人が `--shell` を替えた時、着せ替えと表情を新しいシェルの初期状態にするか、名前で引き継ぐか（勧め: 初期状態）。
7. 版 2 に上げ、`play,cast` を消すか（勧め: そうする）。
8. 「名無しのスコープへの最初の登場は今の姿のまま」の決まりを、起動から 1 度も名札が付いていないスコープだけに限るか。移動や `leave` で空いた所に初登場の人が入ると、前の人の服を着てしまう（勧め: 限る）。
9. SSP で、前の人が付けたパーツを交代で外すか（要件 3.5 を変えるか）。外せるのは pasta が知っているパーツだけで、初期状態や `multiple` は分からない（勧め: 変えない。areka では `enter` で解ける）。

areka の側へ確かめること: 舞台とデスクトップのしまい先を分けること、`enter` の入れ替えで `OnDressupChanged` などを送らないこと、シェルの切り替えでしまった物の扱い、SHIORI だけの読み直しでしまった物を残すこと、パラレルの中の `actor` を読み捨てること、引数の `"…"` と `--shell` でゴーストを省いた形の探し方。

## 申し送り（2026-12-18 の棚卸より）

- 取り決めの章 `book/src/reference/baseware-contract.md` の終わりの「SSP の実機で確かめていない物」に、音のタグが残っている。音のタグは `hello-novel-sample` の実機の確かめ（`\![sound,loop|play|stop,…]` が鳴る）と `novel-checkpoint-rollback` の research（同じ曲の `loop` は頭から鳴り直す）で確かめた。版 2 に上げるときに、この行から外す。


## 申し送り（appearance-in-rust より、2026-12-19）

- **変わった事実**: さくらスクリプトの組み立ては Rust（`crates/pasta_lua/src/sakura_script/`）へ丸ごと移った。`sakura_builder.lua`・`appearance.lua`・`actor_style.lua`・`tag.lua`・`cue_render.lua` は名前と引数を保った殻で、計算は持たない。組み立ては `_internal.build` を 1 回呼ぶだけで、その間に Lua の関数を呼ばない（作者の `CUE.define_format` の関数だけが例外）。
- **この spec に効く所**: 話者の切り替え（旧 `emit_actor_switch`）は `builder/spots.rs` の `switch`、立ち絵の復旧は `appearance/restore.rs` の `LookMirror::restore`、装いは `actor_style.rs`。記録の取り方を Lua で変える口は無くなった。
- 出し直しで記録を控えの値へ戻す件は、`checkpoint-absent-actor-look` へ移した（2026-12-22）。

## 申し送り（2026-12-22 の棚卸より）

- areka の側の brief（areka のリポジトリの `.kiro/specs/actor-enter/brief.md`）に、2026-12-15 の開発者の裁定 12 件が在る。上の議題のうち、2（表情は変えない）・3（出し直しで全員分捨てる）・5（元の場所の絵は残す）・8（一度も名札の付いていないスコープだけ）は、そこで勧めのとおり決まっている。着るシェルの指定は `shell-multi-compose` が持つ。要件はこれに合わせて始める。

## 申し送り（checkpoint-absent-actor-look より、2026-12-22）

- 控えの並びに居ないアクターの外見の記録は、スロット読込と、控えの在る演劇再開で、控えの値へ戻るようになった（`pasta/checkpoint.lua` の `restore_absent_looks`）。読込は 1 本目の組み立ての後、演劇再開は組み立ての前に書き換える。確かめる点: `enter`・`leave` を出す時、戻った後の並びと、書き換えた記録が食い違わないか。設計は `.kiro/specs/completed/checkpoint-absent-actor-look/design.md`。

## 申し送り（areka の `parallel-visual-script` の要件の確定より、2026-12-23）

- 取り決めの章の「パラレル」の節を、版 1 の補足として書き直した（版は 2 のまま。この spec が使う版 3 は空いている）。依頼書 02 も同じ文に直した。
- パラレルの流れでは、書ける物の表に無いタグはすべて読み捨てる決まりになった。`\![actor,…]` は表に無いので、何も足さなければ読み捨てられる。上の「パラレルの中の `actor` を読み捨てること」は、この決まりで済む。
- 版 3 で並びの命令を改める時、パラレルの節の「取り決めの命令」の行の「並び」も合わせる。
