# Requirements Document

## Project Description (Input)

ゴーストの作者が、グローバル変数（`＄＊名前`。brief の「セーブ変数」）に「値が無い時だけ入れる」値を書けない。起動のシーンで `＄＊好感度＝０` と書くと、保存した値を起動のたびに上書きする。`＊OnFirstBoot` は最初の 1 回しか走らないので、版を上げて新しいグローバル変数を足すと、前から使っている人のところでは値が無いまま残り、読むと「値の無い変数」の失敗が出る。

`hello-novel-sample` の 2.15 で、pasta が持つ 6 つの変数だけは読み込みで値を入れるようにした（`＄＊既読スキップモード` は毎回 `切`、`＄＊クリック待ちモード`・`＄＊クリック待ち時間`・`＄＊pasta_volume_*` は値が無い時だけ）。`pasta_check validate` はこの 6 つを値の在る変数として扱う。作者が足すグローバル変数には同じ手当てが無い。

開発者の言葉（2026-12-11）: 「汎用的にするなら、pasta.toml でデフォルト値の kv を定義させておいて、load 時に手当てする」「デフォルト値→SAVE変数のデフォルト値」。

そこで、作者がグローバル変数の既定値を 1 か所に書けるようにする。読み込みのとき、値の無いグローバル変数にだけ既定値が入り、保存した値は上書きされない。`pasta_check validate` は、既定値を書いた変数を値の在る変数として扱う。詳しい経緯は `brief.md` を参照。

## Introduction

この spec は、作者がグローバル変数の既定値を書けるようにし、版を上げて足した変数も前からの利用者のところで値を持つようにする。

書く口は要件の議論で決める（下の「仮定」）。この下書きは、開発者の挙げた形の `pasta.toml` の表で書く。

```toml
# pasta.toml（仮定 A1: 表の名前は [save.default]）
[save.default]
好感度 = 0
呼び名 = "あなた"
```

```text
版 1.0 を初めて起動する
  → 保存に 好感度 が無い → 0 が入る。シーンの ＄＊好感度 は 0
遊んで 好感度 が 25 になり、終了で保存される
版 1.1 で 呼び名 を足して起動する
  → 好感度 は保存に 25 が在る → 25 のまま（既定値の 0 で上書きしない）
  → 呼び名 は保存に無い → "あなた" が入る。「値の無い変数」の失敗は出ない
```

主な利用者は、版を上げながらゴーストを配る作者と、条件（`＆＄＊好感度≧１０` など）にグローバル変数を書く作者である。

### 仮定（要件の議論で確かめる）

この下書きは、次の仮定で書いた。どれも「決まったこと」ではない。

- **A1**: 書く口は `pasta.toml` の独立した表 `[save.default]` とする。`[persistence]` の中には置かない（`[persistence]` は型の誤りを黙って既定に戻すので、「壊れた既定値は読み込みエラーで止める」と合わない）。DSL の書き方を選んだときは、要件 1 と要件 3 の「書いた場所」の受け入れ基準を、DSL の書き方に合わせて書き直す。
- **A2**: 既定値に書ける値は、DSL の代入で書ける数値と文字列だけとする（DSL に真偽値のリテラルは無い）。
- **A3**: 読み込みで入れた既定値は、ほかのグローバル変数と同じく終了のときに保存される。
- **A4**: pasta が読み込みで値を入れる 6 つの変数と予約の名前には、作者は既定値を書けない（読み込みエラー）。6 つの変数の今の振る舞いは変えない。
- **A5**: スロット変数にも既定値を書ける。既定値が入るのは起動の読み込みのときだけで、`＞スロット消去` や `＞スロット読込` の振る舞いは変えない。

## Boundary Context

- **In scope**
  - グローバル変数の既定値を書く口（仮定 A1）と、書ける値・名前の決まり
  - 起動の読み込みで、値の無いグローバル変数にだけ既定値を入れること
  - 壊れた既定値で読み込みを止めること
  - `pasta_check validate` での扱い（値の在る変数として扱う・壊れた既定値を誤りとして示す）
  - マニュアル（文法の変数の章、`pasta.toml` の頁、検査の頁）と、スキルの `references/` の作り直し
  - 自動テスト（x86 と x64）
- **Out of scope**
  - ローカル変数（`＄名前`）など、保存しない変数の既定値
  - スロットの中身と、スロットへ写す変数の決まり（「スロット」か `slot_` で始まる変数）
  - 保存の書式（TOML のまま）・保存先・保存する時期
  - 動いている最中に値なしになった変数（`＄＊x＝＄未定義` など）へ既定値を入れ直すこと
  - 既定値を書いたのに辞書で使っていない変数の注意
  - `＄＊pasta_talk_interval_min`・`＄＊pasta_talk_interval_max` が `[ghost]` の値へ戻る今の決まり
- **Adjacent expectations**
  - **pasta が値を入れる 6 つの変数**（完了 spec `hello-novel-sample` の 2.15）: `＄＊既読スキップモード` は起動のたびに `切`、`＄＊クリック待ちモード` は `クリック`、`＄＊クリック待ち時間` は `3000`、`＄＊pasta_volume_music`・`＄＊pasta_volume_effect`・`＄＊pasta_volume_voice` は `100`（後の 5 つは値が無い時だけ）、という今の振る舞いを前提にし、変えない。
  - **外から代入するイベント**（完了 spec `external-control-events`）: `OnPastaSetSaveVariable` の振る舞いは変えない。読み込みの後に外から代入した値は、既定値より後なので、その値が残る。
  - **スロット**（完了 spec `novel-checkpoint-rollback`）: `＞スロット保存`・`＞スロット読込`・`＞スロット消去` の振る舞いは変えない（仮定 A5）。
  - **`novel-state-reads`**（未完了）: pasta が新しく値を入れる変数を足すなら、この spec の決まり（値が無い時だけ入れる・validate は値の在る変数として扱う）に乗る見込みである。この spec はその変数を足さない。
  - **`appearance-in-rust`**（同じウェーブ）: この spec は、見た目の記録・装い・タグの部分と、組み込みのモジュールの登録には触れない（roadmap の「同じウェーブの約束」）。

## Requirements

### Requirement 1: 既定値を書く口

**Objective:** As a ゴーストの作者, I want グローバル変数の既定値を 1 か所にまとめて書きたい, so that 起動のシーンや `＊OnFirstBoot` に代入を散らさずに済む

#### Acceptance Criteria

1. The pasta shall 作者が `pasta.toml` の `[save.default]` の表に `名前 = 値` の行を書くと、その行をグローバル変数 `＄＊名前` の既定値として読む（仮定 A1）。
2. The pasta shall 表のキーを、`＄＊` を外した変数の名前と同じ字の名前として扱う（キー `好感度` は `＄＊好感度`、Lua の `SAVE.好感度` の既定値になる）。
3. The pasta shall 既定値に書ける値を、数値（整数と小数）と文字列の 2 種類とする（仮定 A2）。
4. Where `pasta.toml` に `[save.default]` の表が無い, the pasta shall 既定値を 1 つも持たず、今までどおりに動く。
5. Where `[save.default]` の表が空である, the pasta shall 表が無いときと同じに動き、エラーも警告も出さない。

### Requirement 2: 読み込みでの既定値の手当て

**Objective:** As a ゴーストの作者, I want 値の無いグローバル変数にだけ既定値が入ってほしい, so that 遊んだ人の保存した値を消さずに、版を上げて足した変数にも値を持たせられる

#### Acceptance Criteria

1. When ゴーストを読み込み、既定値を書いたグローバル変数の値が保存に無い, the pasta shall その変数に既定値を入れる。
2. When ゴーストを読み込み、既定値を書いたグローバル変数の値が保存に在る, the pasta shall 保存した値をそのまま残し、既定値で上書きしない。
3. When 保存した値の型が既定値の型と違う（既定値は数値で、保存した値は文字列など）, the pasta shall 保存した値をそのまま残す。
4. The pasta shall 既定値を、作者のシーンと Lua のコード（`＊OnFirstBoot`・`＊OnBoot`・`scripts/` の Lua を含む）がグローバル変数を最初に読むより前に入れ、そこで読む `＄＊名前`・`SAVE.名前` に既定値が見えるようにする。
5. When 既定値の入った変数をアクション行・式・条件で読む, the pasta shall 「値の無い変数」の失敗を出さず、既定値を使う。
6. The pasta shall 既定値を、起動の読み込み（辞書の再読込を含む）のときだけ入れる。動いている最中に値なしを代入した変数へは、次の読み込みまで入れ直さない。
7. When 既定値を入れたゴーストが終了する, the pasta shall 入れた既定値を、ほかのグローバル変数と同じく保存する（仮定 A3）。
8. The pasta shall 既定値を書いていないグローバル変数の読み込みと保存を、今までどおりにする。

### Requirement 3: 壊れた既定値で読み込みを止める

**Objective:** As a ゴーストの作者, I want 書き間違えた既定値で読み込みが止まってほしい, so that 効かない既定値に気づかないまま配らずに済む

#### Acceptance Criteria

1. If `[save.default]` の値が数値でも文字列でもない（真偽値・配列・表・日時）, the pasta shall `pasta.toml` の読み込みエラーにし、ゴーストの読み込みを止める。
2. If `[save.default]` が表でない（`save.default = 1` など）, the pasta shall `pasta.toml` の読み込みエラーにする。
3. If 既定値のキーが、pasta が読み込みで値を入れる 6 つの変数（`既読スキップモード`・`クリック待ちモード`・`クリック待ち時間`・`pasta_volume_music`・`pasta_volume_effect`・`pasta_volume_voice`）のどれかである, the pasta shall 読み込みエラーにする（仮定 A4）。
4. If 既定値のキーが予約の名前（`pasta_` で始まる名前、`デバッグ`、`debug`）である, the pasta shall 読み込みエラーにする（仮定 A4）。
5. If 既定値のキーが、DSL で `＄＊名前` と書けない名前（Lua の予約語 `end` など、変数の名前に使えない名前）である, the pasta shall 読み込みエラーにする。
6. When 既定値の誤りで読み込みエラーになる, the pasta shall エラーに、`[save.default]` の中のキーの名前と、`pasta.toml` の行と、誤りの中身（型が違う・予約の名前など）を示す。
7. When 既定値の誤りで読み込みエラーになる, the pasta shall 保存したデータのファイルを書き換えない。
8. The pasta shall 1 つの既定値の誤りで、ほかの正しい既定値を黙って既定に戻す扱い（`[persistence]` などの「セクション全体が既定値になる」扱い）をしない。

### Requirement 4: pasta が値を入れる変数との関係

**Objective:** As a ゴーストの作者, I want pasta の組み込みの変数と自分の既定値が同じ決まりで動いてほしい, so that どちらの変数も同じつもりで条件に書ける

#### Acceptance Criteria

1. The pasta shall `＄＊既読スキップモード` を、今までどおり起動の読み込みのたびに `切` にする。
2. The pasta shall `＄＊クリック待ちモード`（`クリック`）・`＄＊クリック待ち時間`（`3000`）・`＄＊pasta_volume_music`・`＄＊pasta_volume_effect`・`＄＊pasta_volume_voice`（`100`）を、今までどおり値が無い時だけ入れる。
3. The pasta shall 作者の既定値と、pasta が値を入れる変数を、同じ時点（要件 2.4）で入れる。

### Requirement 5: 検査（pasta_check validate）

**Objective:** As a ゴーストの作者, I want 検査が既定値を書いた変数を値の在る変数として扱ってほしい, so that 起動の前に正しい注意と誤りだけを見られる

#### Acceptance Criteria

1. When 条件・フラグに `＄＊名前` を書き、辞書のどこでも代入していないが既定値を書いてある, the pasta_check validate shall その変数に `cond-var-unassigned` の注意を出さない。
2. When 条件・フラグに `＄＊名前` を書き、代入も既定値も無い, the pasta_check validate shall 今までどおり `cond-var-unassigned` の注意を出す。
3. If `pasta.toml` の既定値に要件 3 の誤りがある, the pasta_check validate shall pasta が読み込みエラーにするのと同じ誤りを、`pasta.toml` の行を付けて誤りとして示す。
4. If 既定値に誤りがある, the pasta_check validate shall 誤りを示したうえで、辞書のほかの検査を続ける。
5. The pasta_check validate shall pasta が読み込みエラーにする既定値と、検査が誤りとして示す既定値を、同じにする（どちらか片方だけが止まる書き方を作らない）。
6. The pasta_check validate shall pasta が値を入れる 6 つの変数を、今までどおり値の在る変数として扱う。

### Requirement 6: マニュアルとスキル

**Objective:** As a ゴーストの作者, I want マニュアルで既定値の書き方と効き方を知りたい, so that 版を上げて変数を足すときに迷わない

#### Acceptance Criteria

1. The マニュアル shall 文法の変数の章（`book/src/grammar/variables.md`）に、既定値の書き方、値が無い時だけ入ること、保存した値を上書きしないこと、版を上げて変数を足す例を載せる。
2. The マニュアル shall `pasta.toml` の頁（`book/src/reference/pasta-toml.md`）に、既定値の表のキー・書ける値・誤りのときに読み込みが止まることを載せ、「すべてのキー」の一覧と「値の型が合わないとき」の表に加える（仮定 A1）。
3. The マニュアル shall 検査の頁（`book/src/debug/validate.md`）の `cond-var-unassigned` の説明に、既定値を書いた変数を対象にしないことを載せる。
4. The マニュアル shall 「起動のシーンで代入すると保存した値を上書きする」「`＊OnFirstBoot` は版を上げて足した変数に届かない」ことを、既定値を使う理由として 1 か所に書く。
5. When マニュアルを変える, the 開発者 shall スキルの `references/` の生成ファイルを作り直し、鮮度の照合を通す。
6. The マニュアル shall ローダの内部の頁（`book/src/internals/loader.md`）の、`pasta.toml` を読む手順と検査の一覧に、既定値の検査を加える。

### Requirement 7: 自動テスト

**Objective:** As a pasta の開発者, I want 既定値の振る舞いを自動テストで確かめたい, so that 保存した値を消す変更を入れずに済む

#### Acceptance Criteria

1. The pasta の自動テスト shall 値が無い時に既定値が入ること、値が在る時に上書きしないこと、型の違う保存した値を残すこと、終了で既定値が保存されること、を確かめる。
2. The pasta の自動テスト shall 要件 3 の誤りのそれぞれで読み込みが止まり、保存したデータのファイルが変わらないことを確かめる。
3. The pasta の自動テスト shall 版を上げて変数を足す流れ（既定値の無い保存データを読み、足した変数に既定値が入り、前からの変数は保存した値のまま）を確かめる。
4. The pasta_check の自動テスト shall 要件 5 の注意と誤りを確かめ、pasta と検査の判断が同じであることを確かめる。
5. The pasta の自動テスト shall x86 と x64 の両方で走る。
