# Brief: save-variable-defaults

## Problem

セーブ変数（`＄＊名前`）に「値が無い時だけ入れる」手段が無い。

- 起動のシーンで `＄＊好感度＝０` と書くと、保存した値を起動のたびに上書きする。
- `＊OnFirstBoot` は最初の 1 回しか走らない。版を上げて新しいセーブ変数を足すと、前から使っている人のところでは値が無いまま残り、読むと「値の無い変数」の失敗が出る（`book/src/grammar/variables.md`）。

開発者の言葉（2026-12-11、`hello-novel-sample` の実装中）: 「汎用的にするなら、pasta.toml でデフォルト値の kv を定義させておいて、load 時に手当てする。spec を分けた方がよい」「デフォルト値→SAVE変数のデフォルト値」。

## Current State

- `hello-novel-sample` の 2.15 で、エンジンが持つ特殊な変数だけは load で値を入れるようにした（`crates/pasta_lua/pasta_scripts/pasta/save.lua`: `既読スキップモード` は毎回 `切`、`クリック待ちモード`・`クリック待ち時間`・`pasta_volume_*` は値が無い時だけ既定値）。`pasta_check validate` はこれらを値の在る変数として扱う（`ENGINE_SAVE_VARS`）。
- 作者が足すセーブ変数には同じ手当てが無い。

## Desired Outcome

- 作者が、セーブ変数の既定値を 1 か所に書ける。load のとき、値の無いセーブ変数にだけ既定値が入り、保存した値は上書きされない。
- 版を上げて足したセーブ変数も、前からの利用者のところで既定値を持つ。
- `pasta_check validate` が、既定値を書いたセーブ変数を値の在る変数として扱う（2.15 の `ENGINE_SAVE_VARS` と同じ扱い）。

## Approach

書く口は要件の議論で決める。議題:

- **pasta.toml の表**（開発者の挙げた形。例 `[save.default]` に `好感度 = 0`）か、**DSL の書き方**か。作者が書く口は DSL を先に考える方針（ゴーストの振る舞いは pasta.toml の表でなくシーン・単語で書く）と、既定値は振る舞いでなく初期値の宣言である点の両方を並べて決める。
- エンジンの特殊な変数の既定値（2.15）を、同じ口に寄せるか。

## Scope

- **In**: セーブ変数の既定値を書く口、load での手当て、validate の扱い、文法の章と references。
- **Out**: ローカル変数・グローバル変数（セーブしない物）の既定値。スロット（`novel-checkpoint-rollback`）の中身。

## Boundary Candidates

- 既定値の読み込みと load での手当て（`save.lua`）
- validate（`crates/pasta_check/src/validate/`）

## Out of Boundary

- 保存の書式（TOML のまま）
- スロットへ写す変数の決まり（「スロット」で始まる変数）

## Upstream / Downstream

- **Upstream**: `hello-novel-sample` の 2.15（load での特殊な変数の手当て）
- **Downstream**: セーブ変数を使う作者全般。`novel-state-reads` が特殊な変数を足すなら同じ決まりに乗る

## Existing Spec Touchpoints

- **Extends**: なし
- **Adjacent**: `novel-state-reads`

## Constraints

- 保存した値を上書きしない（データを失わない）。
- 作者が書く口は、書けば効く形にする。壊れた既定値（型の誤りなど）は読み込みエラーで止める。
- x86 と x64 の両方でテストを走らせる。
