# Brief: sakura-script-file-split

2026-12-22 の discovery で起票した（開発者の指示「大きいファイルはリファクタリングが必要かも。そろそろ起票して対応すべき」）。版は 0.7.5。

## Problem

大きいファイルは、人も AI も全体を見渡せず、一部だけを読んで直すことになる。直す所の見落としが増え、差分も読みにくい。さくらスクリプトの組み立てを Rust へ移した `appearance-in-rust`（2026-12-19）で、本体が 1,400 行を超えるファイルが 2 つできた。

## Current State

2026-12-22（main `de62111c`）に測った。600 行を超える Rust のソース（テスト専用のファイルを除く）は 22 個で、3 種類に分かれる。

| 種類 | 数 | ファイル（本体の行数／全体の行数） |
| ---- | -- | ---------------------------------- |
| 本体が大きい | 2 | `sakura_script/builder.rs`（1,464／2,619）・`sakura_script/appearance.rs`（1,421／2,553） |
| 本体が 614〜829 行 | 6 | `sakura_script/cue_render.rs`（829／1,644）・`runtime/persistence.rs`（711）・`code_gen/element_gen.rs`（665）・`pasta_check` の `validate/report.rs`（644）・`search/context.rs`（621／1,231）・`code_gen/scope_gen.rs`（614） |
| テストの同居だけで 600 行を超える | 14 | `pasta_lua` の `sakura_script/` の `builder_text.rs`・`wait_inserter.rs`・`line_breaker.rs`・`tag.rs`・`tokenizer.rs`、`logging/` の `registry.rs`・`logger.rs`、`runtime/searcher.rs`。`pasta_check` の `validate/config.rs`・`balloon.rs`・`update_files.rs`・`release.rs`。`pasta_core` の `registry/cue_alias.rs`・`registry/scene_types.rs` |

- 同居のテストを `<name>_tests.rs` に出す決まりは `steering/structure.md`「src/ 内テスト配置方針」に在る。前の `oversized-file-decomposition`（2026-06）の後に書いたファイルで守られていない。
- `structure.md` の「目安上限 600 行」は、テストを含めた行数なのか本体の行数なのかを決めていない。
- 同じ関数の写しが在る。`truthy` は `builder.rs`・`appearance.rs`・`cue_render.rs`・`actor_style.rs` の 4 か所、`index` は `appearance.rs`・`cue_render.rs`、`number_of` は `cue_render.rs`・`tag.rs`。`is_str` は `appearance.rs` と `cue_render.rs` に在り、引数の型だけが違う。

## Desired Outcome

- `builder.rs` と `appearance.rs` が役割ごとのファイルに分かれ、どのファイルも本体が 600 行以下になる。
- 上の表で同居のテストを持つ 18 個（本体が大きい 2・`cue_render.rs`・`search/context.rs`・同居だけの 14）のテストが、`<name>_tests.rs` に出ている。
- 出力するさくらスクリプト、公開の API、エラーの文言は 1 バイトも変わらない。
- 600 行の数え方が `structure.md` で決まっている。

## Approach

動きを変えず、項目を移すだけにする。1 つ移すごとにテストを通し、1 コミットにして、いつでも戻せるようにする。

1. テストを外へ出す（18 個。機械的な移し）。
2. `appearance.rs` をディレクトリのモジュールにする。割れ目の候補: タグの見分け（`TagKind`・`classify`・`parse_bind`）／外見を戻す処理と全部書き（`restore`・`write_all` と、その下の関数）／表の写し（`Key`・`Node`・`Tab`・`LookMirror`）。
3. `builder.rs` も同じようにする。割れ目の候補: 値の読み取り（`text_of`・`seams_of`・`ratio`・`number` など）／話者とスポットの管理（`Build` の `assign_spot`・`switch`・`column` など）／文字の書き出し（`emit`・`emit_text`・`emit_known`・`emit_reread`）。`Build` の `impl` は、`code_gen` と同じくファイルをまたいで分ける。
4. 写しの関数を 1 か所にまとめる。中身が同じ物だけを対象にする。

取らなかった案: 大きい 2 つだけを分ける（テストの同居が残り、同じ話がまた出る）。本体が 600 行台のファイル・`act.lua`・大きいテストのファイルも分ける（20 タスクを超える。`act.lua` は変更が多く、ほかの spec とぶつかる）。

## Scope

- **In**: 上の 1〜4。`structure.md` の「ファイルサイズ方針」に、600 行は「テストを除いた本体の行数」と書き、測った数を直す。ファイルの場所が変わるので、内部設計の章（`book/src/internals/talk-output.md` のファイルの表と `index.md` の「章と対象ソース範囲」）と `structure.md` の木も直す。
- **Out**: 処理の中身の書き換え、長い関数の分割、速くする直し、新しいテストの追加（移すと見えなくなる動きが在れば、移す前に足す）。

## Boundary Candidates

- テストを外へ出す作業（18 個。互いに独立）
- `appearance.rs` の分割
- `builder.rs` の分割と、写しの関数のまとめ

## Out of Boundary

- 本体が 614〜829 行の 6 個の分割。`cue_render.rs` と `search/context.rs` は、テストを外へ出すだけにする。
- `pasta_scripts/pasta/act.lua`（811 行）、`book/tools/` の検査の道具、`tests/` の下の大きいテスト。

## Upstream / Downstream

- **Upstream**: `scene-anchor-link`。`builder.rs`・`grouping.rs`・`sakura_script/mod.rs`・`element_gen.rs` を直している（2026-12-22 に実装中）ので、main に入ってから始める。
- **Downstream**: 0.7.5 のリリース。areka の着地を待つ `novel-areka-output` は、分けた後のファイルに足すことになる。

## Existing Spec Touchpoints

- **Extends**: なし。前例は `completed/oversized-file-decomposition/`（同じ進め方で、当時の大きいファイルを分けた）。
- **Adjacent**: `appearance-in-rust`（完了。分ける 2 つを作った）。`shiori4-v4-host`（`pasta_shiori` が中心で、重ならない見込み）。

## Constraints

- **クラウドのセッションで、始めから完了まで進められる形にする**（開発者の確認 2026-12-22）。`steering/cloud.md` に従う。
  - 合否は、今のテストが期待値を変えずに全部通ることで決める。x86・x64 の Windows のテストは、PR の CI で確かめる。
  - 速さの計測は合否に使わない。クラウドの数値は当てにならない。同じクレートの中でファイルを移すだけで、リリースのビルドは `lto = true`・`codegen-units = 1` なので、速さは変わらない見込みである。Lua との往復が増えていないことは、`tests/sakura_build_no_lua_call_test.rs` で確かめる。
  - 実機の確認は要らない。出力が変わらないことをテストで確かめるためである。
- テストの `mod` は `#[cfg(test)] #[path = "<name>_tests.rs"] mod tests;` の形にし、private の項目へ今と同じように届かせる。見える範囲（`pub(crate)` など）は、分けるのに要る分だけ広げる。
- `git mv` と小さいコミットで、履歴を追えるようにする。

## 測定（2026-12-22・main `de62111c`）

- **触るファイル**: `crates/pasta_lua/src/sakura_script/`（`builder`・`appearance`・`cue_render`・`actor_style`・`tag` と、テストを出す 4 個）、`pasta_lua` の `logging/`・`runtime/searcher.rs`・`search/context.rs`、`pasta_check` の 4 個、`pasta_core` の 2 個、`book/src/internals/`、`steering/structure.md`
- **規模**: 8〜10 タスク
- **先に要るもの**: `scene-anchor-link`
- **種別**: 基盤（動きを変えない整理）
- **クラウド**: 可
- **要件定義のモデル**: Opus。戻せる整理で、後の spec が土台にする約束を作らない。
- **要件で決めること**: `builder.rs`・`appearance.rs` の割れ目（推奨: Approach の候補）／600 行の数え方（推奨: テストを除いた本体の行数）

## 申し送り（scene-anchor-link より。2026-12-22）

- リンクの組み立ては、新しいファイル `sakura_script/link.rs`（109 行。テストも同居）に置いた。`builder.rs` は全体で 2,703 行、`grouping.rs` は 680 行前後になった。上の測定は `de62111c` のものなので、始めるときに測り直す。
- `grouping.rs` の `close_parallel` は、`\\` の後ろの字を印に数えない。移すときに、`windows` で探す形へ戻さない。

## 申し送り（parallel-mark-close の起票より、2026-12-23）

- `parallel-mark-close` が `grouping.rs`（パラレルの印を閉じる所とそのテスト）を直す。同じウェーブに置かず、後から入る側が合わせる。
