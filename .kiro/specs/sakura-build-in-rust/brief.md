# Brief: sakura-build-in-rust

## Problem

トークンからさくらスクリプトを組み立てる本体（`pasta/shiori/sakura_builder.lua` 966 行）は Lua で書かれ、ランタイムでいちばん大きい静的なロジックになった。ファイル自身が、複雑度が luacheck の上限を超えていると書いている（`BUILDER.build` の直前の `ponytail:` の注記。29 対上限 15）。型の検査も Rust の単体テストも使えず、デバッガも無い（Lua の DAP は 2026-11-03 に撤去した）。

組み立ての途中で Lua と Rust を何度も行き来する。まとめた台詞のトークン 1 つごとに `talk_to_script` を 1 回呼び、返ってきた文字列を Lua がすぐ読み直す（装い・cue の差し込み・見た目の記録）。列の計算は Lua（`next_column`・`first_column`・`column_move`）と Rust（`ColumnMove`・`column_move`）の両方にあり、文字を表示するかの判定も Lua の `read_unit` と Rust の `Token::shows_text` に分かれている。どちらも約束で揃えている（`book/src/internals/talk-output.md`）。

## Current State

- `SHIORI_ACT_IMPL.build`（`pasta/shiori/act.lua`）→ `ACT_IMPL.build`（`pasta/act.lua`）が `PILLAR.settle`・`group_by_actor`・`merge_consecutive_talks` を行い、`FRAME.open`・`CUE_RENDER.new` のあとで `BUILDER.build(tokens, config, STORE.actor_spots, STORE.appearance)` を呼ぶ。
- `BUILDER.build` は話者の切り替え（`\p[N]`・見た目の復旧・装い）、段落と選択肢の区切り、行末の判定、列の状態、`\e` までを Lua の `string.buffer` で組む。台詞は `@pasta_sakura_script.talk_to_script` に渡し、ウェイトの挿入と budoux の改行は Rust が行う。
- cue のトークンは、`CUE_RENDER` が持つ描画関数（`CUE.define_format` で作者・内部が定義できる Lua の関数）で文字列にする。
- `group_by_actor`・`merge_consecutive_talks` は純粋な関数。
- テストは Lua の `sakura_builder_test.lua`（3,636 行）・`talk_output_characterization_test.lua` と、Rust の `tests/sakura_script/*.rs`・`SHIORI.request` を通す E2E。

## Desired Outcome

- 組み立て本体（`BUILDER.build` と、`group_by_actor`・`merge_consecutive_talks`）が Rust にあり、Lua からは組み立て 1 回につき 1 回呼ぶだけになる。Rust の出力を Lua が読み直す往復が無くなる。
- 列の計算と文字を表示するかの判定が Rust の 1 か所になる。
- `pasta/shiori/sakura_builder.lua` は、同じ `BUILDER.build` の名前と引数で Rust を呼ぶ薄い殻として残る。作者は `scripts/` の同じ名前のファイルで差し替えられる。
- さくらスクリプトの出力は 1 バイトも変わらない。いまある Lua のテストが殻を通してそのまま通る。
- `appearance-in-rust` で作った計測で、移す前と後の数字が記録に残る（合否には使わない）。

## Approach

2026-12-11 の discovery で決めた分担に従う: **静的な計算と組み立てが主で大きくなってきたロジックは Rust へ移す。コルーチンに関わる所と、作者が差し替える口は Lua に残す。新しい仕組みは Lua で試作し、複雑になってコンパイラの助けが欲しくなったら Rust へ移す。**

- `appearance-in-rust` で Rust に移った部品（見た目・装い・タグ）を、Rust の中からそのまま呼ぶ。
- cue の描画関数は Lua の関数のまま残し、Rust から呼び返す。描画関数は yield しないことを前提にし、この前提を設計で確かめて書く。
- `PILLAR.settle`・`FRAME.open`・`CUE.finish_built` など、組み立ての前後にある場面の進行の処理は Lua に残す。
- `cue_render.lua` をどこまで Rust に移すか（描画関数を呼ぶ枠だけを移すか、残すか）は設計で決める。
- 移し方は特性化テスト先行・1 抽出＝1 検証＝1 コミットの小さな段で、どの段でも戻せるようにする。

## Scope

- **In**: `BUILDER.build` 一式、`group_by_actor`・`merge_consecutive_talks`、列の計算と表示の判定の 1 本化、Lua の殻、Rust の単体テスト、計測の数字、マニュアルの内部設計（`talk-output.md` ほか）の書き直し。
- **Out**: 場面の進行（`event`・`scene`・`play`・`play_frame`・`checkpoint`・`pillar`・`callback`）、`REG` と既定のハンドラ、`res.lua`・`stop.lua`・`clock.lua`・`slot_vars.lua` などの小さな純粋な部品（移しても得が小さい）。

## Boundary Candidates

- 話者のまとめ（`group_by_actor`・`merge_consecutive_talks`）
- 組み立て本体（話者の切り替え・段落・選択肢・行末・列の状態）
- cue の描画関数の呼び返し

## Out of Boundary

- 見た目・装い・タグ（`appearance-in-rust`）。
- 組み立ての出力の形を変える仕事（`scene-anchor-link` のアンカー、`novel-areka-output` の areka だけの出力、`novel-backlog-rollback` の目印）。これらはこの spec の後に、Rust の組み立ての上で作る。

## Upstream / Downstream

- **Upstream**: `appearance-in-rust`、`@pasta_sakura_script`。
- **Downstream**: `scene-anchor-link`・`novel-areka-output`・`novel-backlog-rollback`（組み立てを触るので、この spec の後に置いた）。

## Existing Spec Touchpoints

- **Extends**: なし（完了した組み立ての spec の振る舞いをそのまま移す）。
- **Adjacent**: `scene-anchor-link`・`novel-areka-output`・`novel-backlog-rollback`。

## Constraints

- 出力は 1 バイトも変えない。合否はこれだけで決める。
- Rust の関数の下で場面のコードが yield すると、C の境目を越えてエラーになる。Rust から呼び返す Lua の関数は yield しない。
- `BUILDER.build` の名前と引数は変えない。組み立ての後に Lua が読む記録の表（`STORE.actor_spots`・`STORE.appearance`）の形も変えない。
- x86 でもテストを省かない。
- 規模の上限は 30 タスク。

## 申し送り（`novel-checkpoint-rollback` より、2026-12-18 の棚卸で補った）

- 戻る時の 1 本目と演劇再開の 1 本に、字の無い `\p` の行き来（`\p[1]\![set,scaling,100]\p[0]\p[1]\![set,alpha,100]\p[0]`）が出る。`CUE.push_actor_state` の並びと、`sakura_builder.lua` のグループの組み方による。出力は正しい。組み立てで `\p` の連続をまとめるなら、同じ変更で `crates/pasta_lua/tests/novel_checkpoint_e2e_test.rs` の期待（と演劇再開の期待）を直す。出力を 1 バイトも変えない合否とは別の変更なので、まとめるかは要件定義で決める。
