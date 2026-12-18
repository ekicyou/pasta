# Brief: appearance-in-rust

## Problem

さくらスクリプトの組み立ての部品のうち、見た目の記録と復旧（`appearance.lua` 615 行）、アクターの装い（`actor_style.lua` 90 行）、タグの値の書き方（`tag.lua` 41 行）は Lua で書かれている。どれも状態を持たない、文字列と表の計算だけの部品だが、大きくなってきた。それなのに型の検査も Rust の単体テストも使えず、デバッガも無い（Lua の DAP は 2026-11-03 の `debug-mcp-runtime` で撤去した）。

タグの切り出しは 4 か所にある（Rust の `SAKURA_TAG_PATTERN`・Lua の `appearance.tag_at`・pest・tmGrammar）。Lua の `tag_at` は、「モジュールが `@pasta_*` を `require` しない」方針のために Rust の正規表現を写して持っている（`book/src/internals/talk-output.md`）。一致は `conformance_test.rs` が見張っている。

## Current State

- 組み立ての入口は `pasta/shiori/sakura_builder.lua` の `BUILDER.build(tokens, config, STORE.actor_spots, STORE.appearance)`。話者が替わるたびに `APPEARANCE.restore` と `STYLE.switch` を呼ぶ。台詞を出すたびに、Rust の `talk_to_script` の出力を `STYLE.through` と `APPEARANCE.observe` で読み直す（`observe` は Lua の `tag_at` でタグを切る）。
- `appearance`・`actor_style` はコルーチンに触らない。`STORE` も `@pasta_*` も `require` しない。受け取るのは素の表で、記録の表（`STORE.appearance`）を書き換えて返す。
- テストは Lua の `crates/pasta_lua/tests/lua_specs/appearance_test.lua`（981 行）と、組み立て全体の `sakura_builder_test.lua`（3,636 行）、`talk_output_characterization_test.lua`。Rust 側は `conformance_test.rs` と、`SHIORI.request` を通す E2E のテスト。
- ランタイムの速さは測ったことが無い（ベンチマークも数字の記録も無い）。

## Desired Outcome

- 見た目の記録と復旧、装いの切り替えと出し直し、タグの値の書き方、タグの読み取りが Rust にあり、Rust の単体テストで確かめられる。
- Lua の `tag_at` の写しが無くなり、タグの切り出しは Rust の正規表現 1 つになる（pest・tmGrammar はそのまま）。
- `pasta/shiori/appearance.lua`・`actor_style.lua`・`tag.lua` は、同じ関数名で Rust を呼ぶ薄い殻として残る。作者は `scripts/` の同じ名前のファイルで差し替えられる。
- さくらスクリプトの出力は 1 バイトも変わらない。いまある Lua のテスト（`appearance_test.lua`・`sakura_builder_test.lua` ほか）が、殻を通してそのまま通る。
- 組み立て 1 回の時間を測る小さな計測があり、移す前と後の数字が記録に残る（合否には使わない）。

## Approach

2026-12-11 の discovery で決めた分担に従う: **さくらスクリプトの組み立てのように、静的な計算と組み立てが主で大きくなってきたロジックは Rust へ移す。コルーチンに関わる所（場面の進行）と、作者が差し替える口は Lua に残す。新しい仕組みは Lua で試作し、複雑になってコンパイラの助けが欲しくなったら Rust へ移す。**

- 既存の `@pasta_sakura_script`（`crates/pasta_lua/src/sakura_script/`）に関数を足す。新しい Rust の組み込みモジュールを作るかは設計で決める。
- 移し方は特性化テスト先行・1 抽出＝1 検証＝1 コミットの小さな段で、どの段でも戻せるようにする。最初の段で計測を作り、移す前の数字を取る。
- 計測は std の時計で測るテストにし、依存を足さない。
- `@pasta_sakura_script` はマニュアルに載っている公開モジュール（`book/src/lua/modules/pasta-sakura-script.md`）。足した関数を公開するか、内部用にするかは要件で決める。

## Scope

- **In**: `appearance.lua`・`actor_style.lua`・`tag.lua` の中身を Rust へ移す。Lua の殻、Rust の単体テスト、計測、`conformance_test.rs` の整理（Lua の `tag_at` が消える分）、マニュアルの内部設計（`talk-output.md` ほか）の書き直し。
- **Out**: `sakura_builder.lua` 本体と `cue_render.lua`（`sakura-build-in-rust`）。場面の進行、イベント、`REG`。

## Boundary Candidates

- 見た目の記録（`observe`）と復旧（`restore`）
- 装い（`switch`・`through`）
- タグの値の書き方とタグの読み取り（`tag.lua`・`tag_at`）

## Out of Boundary

- 組み立て本体（話者のまとめ・段落・選択肢・列の状態・`\e`）と cue の描画。これらは `sakura-build-in-rust` が持つ。
- 着せ替えの復旧の出力の膨らみ（roadmap のバックログ）。振る舞いを変えないので、ここでは直さない。

## Upstream / Downstream

- **Upstream**: `@pasta_sakura_script`（`talk_to_script`・`SAKURA_TAG_PATTERN`）、`pasta-actor-runtime` の組み立ての入口。
- **Downstream**: `sakura-build-in-rust`（Rust に移った部品を Rust のまま呼ぶ）。

## Existing Spec Touchpoints

- **Extends**: なし（完了した `actor-display-style`・`vertical-balloon-lines`・`dressup-*` の振る舞いをそのまま移す）。
- **Adjacent**: `scene-anchor-link`・`novel-areka-output`・`novel-backlog-rollback` は組み立てを触るので、同じウェーブに置かない（roadmap の依存で、`sakura-build-in-rust` の後に置いた）。

## Constraints

- 出力は 1 バイトも変えない。合否はこれだけで決める。
- `.kiro/steering/tech.md` の「エンジン駆動モデル」に書いた、さくらスクリプトの組み立ての置き場の方針は、2026-12-11 に上の分担へ改めた。
- x86 でもテストを省かない（`cfg(target_pointer_width)` で期待を分ける）。
- Rust の関数の下で場面のコードが yield すると、C の境目を越えてエラーになる。移す部品は yield するコードを呼ばない。
- Lua の殻の関数名と引数は変えない。作者が `scripts/` で差し替えた古い Lua の版も、同じ呼び出しで動き続けること。
- 規模の上限は 30 タスク。

## 2026-12-18 棚卸の再測定（main f25b5489）

- **前提の変化**: 起票の後に入った `hello-novel-sample`（909289f4）は、移す 3 つのファイル（`appearance.lua`・`actor_style.lua`・`tag.lua`）を触っていない。行数も起票のときのまま。2026-12-18 に開発者が 0.7.0 に入れた。
- **触るファイル**: 上の 3 つの Lua のファイルを殻にする。Rust は `crates/pasta_lua/src/sakura_script/`（`mod.rs` 390 行に関数を足す。中身は新しいファイルに置く）。テストは `tests/sakura_script/conformance_test.rs` と新しい Rust のテスト。文書は `book/src/internals/talk-output.md`（842 行）・`book/src/lua/modules/pasta-sakura-script.md` と、作り直すスキルの references。
- **規模**: 16〜20 タスク。分けなくてよい。
- **先に要るもの**: なし（頭に置ける）。
- **種別**: 基盤（出力を変えずに Lua から Rust へ移す。2026-12-11 の discovery で開発者が決めた分担）。
- **要件定義のモデル**: Opus（後戻りしにくい決定は、足した関数を公開するかの 2 択だけ）。
- **分割の案**: なし。
- **見つけた穴・古くなった記述**:
  - 「Current State」に無い呼び手がある。巻き戻しの `pasta/checkpoint.lua` の `CHECKPOINT.push_screen` が `APPEARANCE.write_all` を呼ぶ（2026-12-10 から）。殻は `new`・`observe`・`restore`・`write_all`・`tag_at` の 5 つを残す。
  - 組み立ての `sakura_builder.lua` は `APPEARANCE.tag_at` を 6 か所で呼ぶ（字の判定・`\c`・行末）。この spec は組み立てを触らないので、`tag_at` の Lua の写しを消すと、この 6 か所が 1 単位ごとに Rust を呼ぶ。写しを消すのを `sakura-build-in-rust` まで待つか、速さを測って決めるかを要件で決める。
  - `tag.lua` は組み立ての外からも呼ばれる（`pasta/cue.lua`・`pasta/shiori/act.lua`・`cue_render.lua`）。殻の名前と引数を変えなければ、そのまま動く。
  - 新しい組み込みのモジュールを作ると `runtime/module_registry.rs` を触り、同じウェーブの spec とぶつかりうる。`@pasta_sakura_script` に足す形なら触らない。
