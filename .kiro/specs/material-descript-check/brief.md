# Brief: material-descript-check

2026-12-23 の discovery で起票した。areka の spec `ghost-material-metadata` の要件の段で受けた相談から出た。起票は開発者が承認した。着手は、areka のキーの名前が areka の main に入ってからにする。

## Problem

- **ゴーストとシェルの作者**: areka は `descript.txt` に、支援先・貸し借り・アクターの差し替えのキーを足す。書き間違えても、起動するまで気づけない。
- `borrowable` は、書かなければ `1`（貸す）、`0`・`1` 以外なら `0`（貸さない）と読まれる。貸すつもりで `yes` と書くと、逆の意味になる。
- `actor*.name` の綴りが辞書のアクターと違うと、差し替えの宣言が、台本のどのアクターにも結びつかない。

## Current State

2026-12-23 に main `0e3d9c4` で確かめた。

- `pasta_check validate` は、これらのキーを見ない。hello-novel の写しに誤った値を書いて実行すると、誤り 0 件・注意 0 件になる。
- `descript.txt` の検査は、`homeurl` の注意（`crates/pasta_check/src/validate/homeurl.rs`）だけである。`validate_cmd.rs` の `check_master` が `ghost/master/descript.txt` を読んで渡す。`validate` と `release` だけが出し、エディタの診断には出ない。
- `run_on_master` は `ghost/master` だけを受け取る。報告のパスの頭は、`report.rs` の `ghost_path` が付ける `ghost/master/` に固定である。`shell/*/descript.txt` は見ない。
- `pasta_check release` は `descript.txt` を書き換えない。新しいキーを足した `ghost/master` と `shell/master` の `descript.txt` が、`.nar` の中でも元とバイト単位で同じだった。`release` の写しと梱包は直さなくてよい。

### areka のキー（areka の開発者が 2026-12-23 に承認）

| キー | 書く所 | 値 | 書かないとき |
| ---- | ------ | -- | ------------ |
| `supporturl` | ゴースト・シェル・バルーン・劇 | 支援先の URL（`http://`・`https://`） | 案内しない |
| `borrowable` | シェル・ゴースト | `0`（貸さない）・`1` | `1` |
| `depend*` | ゴースト・劇 | `素材 ID,取得先の URL`（URL は省ける） | 取得先を示さない |
| `actor*.name` | ゴースト・劇 | アクターの名前 | その番号の宣言は無い |
| `actor*.swappable` | 同じ | `1`（シェルを差し替えてよい）・`0` | `0` |
| `actor*.require.surface` | 同じ | 差し替える相手に要る表情（`0-8,微笑み`） | 条件なし |

- `*` は 0 以上の番号で、スコープの番号とは関係ない。
- 素材 ID は `種別:id`（種別は `ghost`・`shell`・`balloon`・`play`）。同梱の素材は親を前に付ける（`shell:foo/default`）。

### areka の読み方（2026-12-23 の返事）

| 書き方 | areka の動き |
| ------ | ------------ |
| `borrowable` が `0`・`1` 以外 | 警告して `0` と読む。値が空なら、行が無いのと同じに扱う |
| `actor*.swappable` が `0`・`1` 以外 | 警告して、行が無いのと同じに扱う（差し替えられない） |
| 同じ `name` が 2 つ | 番号の若い方を使い、警告する |
| `name` の無い番号 | 無視して警告する |
| `actor*.require.surface` | 範囲は「数字-数字」だけ。ほかは書いたとおりの名前として比べる（`/` も特別に読まない）。`swappable,1` が無ければ効かない |
| `depend*` | 最初の `,` だけで分ける |

## Desired Outcome

- 上のキーの書き間違いが、`pasta_check validate` と `release` で「注意」として出る。文は areka の実際の動きに合っている。
- 注意だけなら終了コードは 0 のままで、`release` は `.nar` を作る。
- 上のキーの行が無いゴーストの出力は、1 バイトも変わらない。

例（`actor0.name` が辞書に無い時。文は仮）:

```text
ghost/master/descript.txt:12: 注意: actor0.name の「さくら」が、辞書と pasta.toml のアクターに見つかりません
```

## Approach

`homeurl` の注意と同じ形にする。`descript.txt` の中身を受けて注意を返す純関数を `validate/` に足し、`validate_cmd.rs` がファイルを読んで渡す。

検査の案（どれも注意。要件で確定する）:

| 検査 | 補足 |
| ---- | ---- |
| `borrowable`・`actor*.swappable` が `0`・`1` でない | 値が空の行の扱いは areka に合わせる |
| `supporturl`・`depend*` の URL が `http://`・`https://` で始まらない | `depend*` の URL が無ければ出さない |
| `depend*` の素材 ID が書き方に合わない | — |
| `name` の無い番号がある・同じ `name` が 2 つある | — |
| `actor*.name` がアクターに見つからない | 下の条件に従う |
| `actor*.require.surface` に空の項目か逆の範囲（`8-0`）がある | pasta からの追加の案 |
| `actor*.require.surface` が在るのに `swappable,1` が無い | pasta からの追加の案 |

`actor*.name` の照合の条件:

- 辞書の `％アクター名` と、`pasta.toml` の `[actor."名前"]` の両方を照合の相手にする。
- Lua だけで作ったアクターは見つけられないので、文は「見つかりません」にとどめる。
- 構文エラーなどで飛び先の検査を省く時は、この照合も省く。
- `descript.txt` が UTF-8 でなければ、この照合だけを省く。

退けた案: `craftmanurl` の URL の検査。正典に前から在るキーなので、新しいキーを書いていないゴーストにも注意が出る。

## Scope

- **In**: 上の検査とテスト、`shell/*/descript.txt` を見る場合の報告のパスの直し、マニュアル（`book/src/debug/validate.md`）、スキル `pasta-check` の更新。
- **Out**: `release` の写しと梱包。エディタの診断。同梱バルーンの `descript.txt`。キーの読み取りと差し替えの動き（areka）。

## Boundary Candidates

- `descript.txt` の行から注意を作る純関数。
- 辞書と `pasta.toml` からアクターの名前を集める所。
- `shell/*/descript.txt` を集め、正しいパスで報告する所。

## Out of Boundary

- キーの名前・値・既定値の決まり。areka の `ghost-material-metadata` が持つ。
- 取り決めの章の変更（「席」の語・識別子の探し方・横の中心のずらし）。

## Upstream / Downstream

- **Upstream**: areka の `ghost-material-metadata`。キーの名前が areka の main に入ったら着手する。キーの一覧の置き場（URL）と、main に入った知らせは、areka のセッションから届く約束である。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし（`validate` の `homeurl` の注意と同じ仕組みを使う）。
- **Adjacent**: `actor-enter-contract`（アクターの名前を `\![actor,enter,名前,スコープ]` でも使う）。

## Constraints

- 着手の時に、上の 2 つの表を areka の main と突き合わせる。食い違えば areka に合わせる。
- `validate` の核はファイルを読まない（`validate/mod.rs`）。読むのは殻の側にする。
- `GhostInput` を変えると、LSP・pasta-recipe・VS Code の拡張の入力も変わる。

## 測定（2026-12-23・main `0e3d9c4`）

- **触るファイル**: `crates/pasta_check/src/validate/`（新しいモジュール・`mod.rs`・`report.rs`）、`crates/pasta_check/src/validate_cmd.rs`・`release.rs`、`crates/pasta_check/tests/validate_report_test.rs`・`cli_test.rs`、上のマニュアルとスキル。
- **規模**: 4〜6 タスク（見込み。着手の前に測り直す）。
- **種別**: 機能の追加。
- **版**: 未定（areka のキーの着地待ち）。
- **要件定義のモデル**: Opus。
- **実機の確認**: 要らない（コマンドの出力だけで確かめられる）。
- **要件で決めること**:
  1. `shell/*/descript.txt` の `supporturl`・`borrowable` まで見るか。推奨: 見る。貸す物の中心はシェルなので、`ghost/master` だけでは書き間違いの多くを見逃す。
  2. pasta からの追加の案 2 つを入れるか。推奨: 入れる。
  3. `actor*.name` を、書いた綴りのまま比べるか、照合用の名前に揃えて比べるか。推奨: 書いた綴りのまま。areka は `\![actor,enter,…]` の名前と同じ綴りを求めている。
