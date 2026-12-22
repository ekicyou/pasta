# Brief: checkpoint-absent-actor-look

2026-12-22 に、`actor-enter-contract` から不具合の直しだけを切り離して起票した（開発者の指示）。あちらは areka の新しい命令を前提とするので着地待ちになったが、この不具合は今の SSP だけで起き、今の SSP だけで直せる。

## Problem

控えへ戻った時（`＞スロット読込` と、待っていた演劇への `＞演劇再開`）、控えの並び（`％` の行で立っている人）に居ないアクターの外見の記録が、控えの時点の値に戻らない。その人が後で同じスポットを交代で使うと、戻る前の外見で出てくる。

例（スポット 0 を A と B が交代で使う）:

1. A だけが並びに居る場面で保存する。B は帽子を着けていない。
2. 先へ進み、B が出てきて帽子を着ける。
3. 1 の保存を読み込む。画面は A に戻る。
4. 話が進んで B が出てくる。まだ着けていないはずの帽子を着けている。

逆の向きもある。外見の記録は次の起動に残らないので、保存 → ゴーストの起動し直し → 読込では、並びに居ない人が保存の時点で着けていた物が消え、既定の外見で出てくる（2026-12-22 にコードを読んで分かった。動かして確かめてはいない）。

## Current State

2026-12-22・main `99031b4f` で確かめた。

- 控えは、並びに居ない人の分も持っている。`crates/pasta_lua/pasta_scripts/pasta/checkpoint.lua` の `actors()` が、`STORE.appearance.actors` の全員を `looks` に写す。スロットの保存にも入る。
- 戻す側の `CHECKPOINT.push_screen` は、控えの並びに居る人の分だけを `APPEARANCE.write_all` のタグとして積む。記録は、組み立てがそのタグを読んで進む。並びに居ない人の `looks` は使わないので、記録に今の値が残る。
- `push_screen` を呼ぶのは 2 か所。`CHECKPOINT.restore`（スロット読込）と、`pasta/shiori/event/play.lua` の `GLOBAL.stage_resume`（演劇再開で、控えが在る時）。
- `STORE.appearance` は保存しない（`pasta/store.lua`）。
- 記録が戻らないことは、2026-12-15 に `appearance.lua` の単体で確かめた。ゴーストを通して目に見える形で出るかは、確かめていない。

## Desired Outcome

- 控えへ戻った後、並びに居ない人の外見の記録も、控えの時点の値になる。控えに記録の無い人は、記録の無い状態に戻る。
- 上の例の 4 で、B は帽子なしで出てくる。起動し直した後の読込では、保存の時点の外見で出てくる。
- 戻る時の 1 本目のさくらスクリプトは、今と 1 バイトも変わらない。変わるのは、その後の交代で出す復旧のタグだけである。

## Approach

`push_screen` で、控えの並びに居ない人の `STORE.appearance.actors` を、控えの `looks` の写しに置き換える（控えに無い人は消す）。並びに居る人は、今のままタグの観測で進める。Lua だけで済み、Rust の組み立て（`crates/pasta_lua/src/sakura_script/`）は触らない見込み。

気を付ける所:

- 控えの表をそのまま入れない。後の観測が記録を書き換えるので、控えまで変わる。
- スポットの記録（`spots`・`owners`・`last_spots`）は、今の画面に出ている物の記録なので、控えの値にしない。並びに居る人の `write_all` は、これを読んで「今だけ付いている部品」を外す。
- 保存ファイルから読み戻した `looks` と、同じ起動の中の `looks` の両方で動くこと。

## Scope

- **In**: 並びに居ない人の外見の記録を控えの値へ戻すこと、その Lua のテスト（スロット読込・演劇再開・起動し直した後の読込）、マニュアル `book/src/grammar/call-jump.md` の「戻った時に起きること」の見直し。
- **Out**: 取り決めの版 2 と `\![actor,enter|leave,…]`（`actor-enter-contract`）。前の人が付けたパーツを交代で外すこと（`actor-surface-restore` の要件 3.5）。並びに居ない人の立ち絵を画面から消すこと（マニュアルのとおり、消さない）。控えの無い演劇再開（待っていた 1 本だけを出し直す道）。

## Boundary Candidates

- 控えから記録を戻す所（`checkpoint.lua` の `push_screen`）

## Out of Boundary

- 外見の記録の取り方と、交代の復旧の規則（`appearance.rs`・`builder.rs`）
- 控えとスロットの保存の形（要る物は、もう入っている）

## Upstream / Downstream

- **Upstream**: `novel-checkpoint-rollback`（控えと `push_screen`）、`appearance-in-rust`（記録を読む組み立て）
- **Downstream**: `novel-backlog-rollback`（同じ戻り方を使うので、直しがそのまま効く）、`actor-enter-contract`

## Existing Spec Touchpoints

- **Extends**: なし（完了済みの `novel-checkpoint-rollback` の design は「記録を直に書き換えない」としている。並びに居ない人の分だけ、この決まりを変える）
- **Adjacent**: `novel-state-reads`（演劇再開の周りを読む。`shiori/event/play.lua` を触るなら順に置く）

## Constraints

- 戻る時の 1 本目の出力を変えない。
- 直す前に、上の例で落ちるテストを書く。
- テストは x86 と x64 の両方で走らせる。
- 0.8.0 のウェーブで `novel-state-reads` と並べて走る。`shiori/event/play.lua`・`play_event_test.lua`・`slot_event_test.lua` は触らない。演劇再開と、起動し直した後の読込のテストも `checkpoint_test.lua` に置く。

## 測定（2026-12-22）

- **触るファイル**: `pasta_scripts/pasta/checkpoint.lua`、`crates/pasta_lua/tests/lua_specs/checkpoint_test.lua`、`book/src/grammar/call-jump.md` と、そこから作るスキルの references。
- **規模**: 2〜3。
- **先に要るもの**: なし。
- **種別**: バグ。
- **要件定義のモデル**: Opus。
- **要件の議題**: 演劇再開でも戻すか（勧め: 戻す。設定の画面で着け替えた分が演劇へ漏れない。立っている人の外見は、今も控えの値に戻している）。
