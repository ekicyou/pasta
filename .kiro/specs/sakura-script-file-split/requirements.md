# Requirements Document

## Project Description (Input)

- **困っている人**: pasta の開発者と、pasta のコードを直す AI。
- **今の状況**: さくらスクリプトの組み立てを Rust へ移した `appearance-in-rust`（2026-12-19）で、本体が 1,400 行を超えるファイルが 2 つできた（`sakura_script/builder.rs`・`appearance.rs`）。ほかに、テストが同居していて全体が 600 行を超えるファイルも多い。全体を見渡せず一部だけを読んで直すので、直す所の見落としが増え、差分も読みにくい。`sakura_script/` の中には、同じ関数の写しも在る。
- **変えたいこと**: 動きを変えずに、2 つの大きいファイルを役割ごとに分け、同居のテストを外へ出し、写しの関数を 1 か所にまとめる。600 行の数え方を `structure.md` で決める。

詳細は `brief.md` にある。

## Introduction

この spec は、大きい Rust のソースを、動きを変えずに分ける。することは次の 4 つである。

1. 19 個のファイルに同居しているテストを `<name>_tests.rs` へ出す。
2. `appearance.rs` を役割ごとのファイルに分ける。
3. `builder.rs` を役割ごとのファイルに分ける。
4. `sakura_script/` に在る、中身が同じ関数の写しを 1 か所にまとめる。

例: 今、外見を戻す処理を直すには、2,552 行の `appearance.rs` を開き、復旧が使う下の関数（250〜520 行目）、復旧の本体（1,039 行目から）、テスト（1,422 行目から）の間を行き来する。分けた後は、外見を戻す処理のファイル（600 行以下）と、テストのファイルを開けば足りる。

ゴーストの作者とプレイヤーから見える変化は無い。

### 言葉

| 言葉 | 意味 |
| ---- | ---- |
| 全体の行数 | ファイルの行数（`wc -l` の値）。空行とコメントも数える |
| 本体の行数 | 全体の行数から、テストの `mod` の行を引いた数。`#[cfg(test)]` の行から、中身が在れば閉じ括弧まで、宣言だけなら `mod tests;` までを引く |
| 同居のテスト | ソースのファイルの中に、中身まで書いてあるテストの `mod` |
| テスト専用のファイル | `*_tests.rs`・`*_test_support.rs` と、各クレートの `tests/` の下のファイル |

### 対象のファイル

先に要る `scene-anchor-link` は、2026-12-22 に `main` へ入った（`2dd1ead`）。次の表は、その後の `2dd1ead` で測り直した。全体が 600 行を超えるソース（テスト専用のファイルを除く）は 24 個ある。

| 分類 | ファイル（本体の行数／全体の行数） | この spec ですること |
| ---- | ---------------------------------- | -------------------- |
| 本体が 1,400 行を超える（2） | `pasta_lua` の `sakura_script/` の `builder.rs`（1,472／2,703）・`appearance.rs`（1,422／2,552。テストの `mod` が 2 つ在る） | テストを出し、本体を分ける |
| 本体が 600 行を超え、テストが同居（2） | `pasta_lua` の `sakura_script/cue_render.rs`（829／1,643）・`search/context.rs`（621／1,230） | テストを出すだけ |
| テストの同居だけで 600 行を超える（15） | `pasta_lua` の `sakura_script/` の `builder_text.rs`（580／1,228）・`wait_inserter.rs`（427／1,302）・`line_breaker.rs`（361／1,246）・`tag.rs`（355／916）・`tokenizer.rs`（334／813）・`grouping.rs`（318／682）、`logging/` の `registry.rs`（350／741）・`logger.rs`（265／654）、`runtime/searcher.rs`（339／739）。`pasta_check` の `validate/config.rs`（578／684）・`balloon.rs`（319／1,073）・`update_files.rs`（230／849）・`release.rs`（88／781）。`pasta_core` の `registry/cue_alias.rs`（527／1,008）・`registry/scene_types.rs`（238／613） | テストを出すだけ |
| 本体が 600 行を超え、同居のテストが無い（5） | `pasta_lua` の `runtime/persistence.rs`（707）・`code_gen/element_gen.rs`（690）・`code_gen/scope_gen.rs`（603）、`pasta_check` の `validate/report.rs`（650）、`pasta_dsl` の `parser/parse_action.rs`（606） | 触らない |

上の 3 行の 19 個に、合わせて 439 個のテスト関数が在る。

`brief.md`（`de62111c` で測定）との違いは次のとおりである。

- `grouping.rs` が全体で 516 行から 682 行に増え、テストを出す対象に入った（18 個 → 19 個）。
- `parse_action.rs` が 571 行から 606 行に増え、触らないファイルに入った。
- `builder.rs` は、本体が 8 行、全体が 85 行増えた。
- 新しい `sakura_script/link.rs`（全体で 109 行。テストが同居）は、600 行に届かないので対象に入らない。

## Boundary Context

- **In scope**:
  - 上の表の 19 個のファイルから、同居のテストを外へ出すこと。
  - `appearance.rs` と `builder.rs` の本体を、役割ごとのファイルに分けること。
  - `sakura_script/` に在る 4 種類の写しの関数を、それぞれ 1 か所にまとめること（Requirement 3）。
  - ファイルの場所が変わると働かなくなる検査（`crates/pasta_lua/tests/sakura_build_no_lua_call_test.rs`）の、読むファイルの範囲を直すこと。
  - 移したファイルを指す文書とコメントを直し、600 行の数え方を `structure.md` に書くこと。
- **Out of scope**:
  - 処理の中身の書き換え、長い関数の分割、速くする直し。
  - `cue_render.rs`・`search/context.rs` と、表の「触らない」5 個の、本体の分割。
  - 全体が 600 行以下のファイル（`actor_style.rs`・`talk.rs`・`link.rs` など）に同居しているテストを外へ出すこと。
  - テスト専用のファイルを小さく分けること。外へ出した結果 600 行を超えるもの（`builder.rs` のテストなど）も含む。
  - `pasta_scripts/pasta/act.lua`、`book/tools/` の検査の道具。
  - 新しいテストの追加。ただし、移すと今のテストで確かめられなくなる動きは、移す前にテストを足す（Requirement 4.7）。
- **Adjacent expectations**:
  - 0.7.5 のリリースは、この spec が入ってから行う。
  - `novel-areka-output` は、分けた後のファイルに処理を足す。この spec は、そのための口を用意しない。
  - Windows の x86・x64 のテストは、クラウドでは実行できないので、PR の CI の結果を使う（`.kiro/steering/cloud.md`）。SSP と areka での実機の確認は要らない。

## 議論で決める前提

`brief.md` だけでは決まらなかった点を、次の前提で書いた。要件の議論で確かめる。

| 番号 | 前提 | 関わる要件 |
| ---- | ---- | ---------- |
| 前提 1 | `brief.md` の 18 個に `grouping.rs` を足し、19 個のテストを外へ出す。600 行を超えた理由が同居のテストだけで、ほかの 14 個と同じ条件に当たるためである | 1.1 |
| 前提 2 | 600 行は「本体の行数が 600 行以下」とし、空行とコメントも数える。テスト専用のファイルには当てない（今の `structure.md` は、テストのファイルにも当てている） | 2.1・2.2・7.1・7.2 |
| 前提 3 | 割れ目は `brief.md` の候補の 3 つずつを必ず分け、600 行に収めるために設計で 4 つ以上に分けてもよい | 2.3・2.4 |
| 前提 4 | 名前だけが違う写しもまとめる。`brief.md` に無い 2 つ（`grouping.rs` の `is_truthy` と `type_is`）が当たる | 3.1・3.2 |
| 前提 5 | `appearance.rs` の `is_str` は、引数の型が違うのでまとめない | 3.3 |
| 前提 6 | `sakura_build_no_lua_call_test.rs` は、読むファイルの範囲だけを直し、期待値は変えない。直さないと、テストを外へ出した時点で失敗する | 5.1〜5.4 |
| 前提 7 | 外へ出すテストは、公開の API だけを使うものも、`tests/` ではなくソースの隣に置く（`structure.md` は、公開の API だけを使うテストを `tests/` に置くと決めている） | 1.1 |
| 前提 8 | 1 つずつのコミットは、作業ブランチと PR に残ればよい。`main` には squash マージで 1 つになって入る | 6.1 |

## Requirements

### Requirement 1: 同居のテストを外へ出す

**Objective:** 開発者として、ソースを開いたときに本体だけを読みたい。そうすれば、直す所を探す間にテストの行を読み飛ばさずに済む。

#### Acceptance Criteria

1. When 対象の 19 個のファイルのテストを外へ出すとき, the 分割作業 shall 同居のテストの全部を、`structure.md`「src/ 内テスト配置方針」の名前と宣言の形で、ソースの隣のテスト専用のファイルへ移す。
2. When 全部の作業が終わったとき, the 対象の 19 個のファイルと、それを分けた後のファイル shall 同居のテストを 1 つも持たない。
3. Where 1 つのファイルがテストの `mod` を 2 つ持つ場合（`appearance.rs`）, the 分割作業 shall それぞれの `mod` を別のテスト専用のファイルへ移す。
4. The 分割作業 shall 移す前に在ったテスト関数を、名前を変えずに全部残す。
5. The 分割作業 shall テストの入力と期待値を変えない。
6. When 本体を分けずにテストだけを外へ出すとき, the 分割作業 shall 本体の項目の見える範囲（`pub`・`pub(crate)` など）を変えない。

### Requirement 2: `appearance.rs` と `builder.rs` を役割ごとに分ける

**Objective:** 開発者として、直したい役割のファイルだけを開いて、全体を見渡したい。そうすれば、直す所の見落としが減り、差分を役割ごとに読める。

#### Acceptance Criteria

1. When `appearance.rs` を分け終えたとき, the 分けた後のファイル shall それぞれ本体が 600 行以下である。
2. When `builder.rs` を分け終えたとき, the 分けた後のファイル shall それぞれ本体が 600 行以下である。
3. The 分割作業 shall `appearance.rs` の中身のうち、タグの見分け、外見を戻す処理と全部書き、表の写しの 3 つを、互いに別のファイルに置く。
4. The 分割作業 shall `builder.rs` の中身のうち、値の読み取り、話者とスポットの管理、文字の書き出しの 3 つを、互いに別のファイルに置く。
5. The 分けた後のファイル shall それぞれ、ファイルの役割を書いた日本語 1 行の `//!` を先頭に持つ。
6. When 項目を別のファイルへ移すとき, the 分割作業 shall 関数の中身を変えず、`use` の行、見える範囲の指定、`impl` の囲み、モジュールの宣言、ほかのファイルの項目を指す名前、`cargo fmt` による折り返しだけを変える。テストのファイルには、移した項目へ届かせる `use` を足してよい。
7. Where 移した項目を別のファイルから使う必要がある場合, the 分割作業 shall 見える範囲を、使うのに要る分だけ広げ、クレートの外へは広げない。

### Requirement 3: 写しの関数を 1 か所にまとめる

**Objective:** 開発者として、同じ判定を直すときに 1 か所だけを直したい。そうすれば、写しの片方だけを直して動きがずれることが無くなる。

今ある写しは次の 4 種類である。どれも、引数の型・戻り値の型・中身が同じである。

| 種類 | 今ある所 |
| ---- | -------- |
| 値が Lua で真かの判定 | `truthy`（`builder.rs`・`appearance.rs`・`cue_render.rs`・`actor_style.rs`）、`is_truthy`（`grouping.rs`） |
| 表の欄の読み取り | `index`（`appearance.rs`・`cue_render.rs`） |
| 数の読み取り | `number_of`（`cue_render.rs`・`tag.rs`） |
| 値が決まった文字列かの判定 | `is_str`（`cue_render.rs`）、`type_is`（`grouping.rs`） |

#### Acceptance Criteria

1. When 写しをまとめ終えたとき, the `sakura_script/` の本体のファイル shall 上の表の 4 種類の関数の定義を、それぞれ 1 つだけ持つ（3 の `appearance.rs` の `is_str` は数えない）。
2. The 分割作業 shall 引数の型・戻り値の型・中身がすべて同じ関数だけをまとめる。関数・引数・中の変数の名前の違いは問わない。
3. The 分割作業 shall `appearance.rs` の `is_str` を、引数の型が `cue_render.rs` の `is_str` と違うので、まとめずに残す。

### Requirement 4: 動きを変えない

**Objective:** ゴーストの作者として、この整理の前と同じ動きの pasta を使いたい。そうすれば、版を上げても辞書と台本を見直さずに済む。

#### Acceptance Criteria

1. When 同じ入力（トークン・設定・状態）で組み立てたとき, the pasta shall 整理の前と 1 バイトも違わないさくらスクリプトを返す。
2. When 同じ入力で失敗したとき, the pasta shall 整理の前と 1 バイトも違わないエラーの文言を返す。
3. The pasta shall 各クレートの公開の API（クレートの外から使える名前・場所・型）を、整理の前と同じに保つ。
4. The pasta shall `@pasta_sakura_script` が Lua へ見せる関数の名前・引数・戻り値を、整理の前と同じに保つ。
5. When 全部の作業が終わったとき, the 分割作業 shall 着手の時に在ったテストの全部が、期待値を変えずに通ることを確かめる。
6. The 分割作業 shall 速さの計測を合否に使わない。
7. If 移す項目に、移した後では今のテストで確かめられない動きが見つかった, then the 分割作業 shall その動きを確かめるテストを、移す前に足す。
8. When 台詞に `\\` と `![parallel,1]` か `![parallel,0]` が続けて書いてあるとき（例: `a\\![parallel,1]b`）, the pasta shall その並びを同時に話す区間の印に数えず、閉じる印を足さない（`grouping.rs` の `close_parallel`）。
9. The 分割作業 shall `close_parallel` を、バイト列の一致だけで印を探す形（`windows`）へ戻さない。

### Requirement 5: 組み立てが Lua の関数を呼ばないことの検査を保つ

**Objective:** 開発者として、ファイルを分けた後も、組み立ての間に Lua の関数を呼ぶコードが増えたら自動テストで気づきたい。そうすれば、Lua との往復が増えて組み立てが遅くなるのを、計測に頼らずに防げる。

`sakura_build_no_lua_call_test.rs` の `only_cue_render_calls_back_into_lua` は、`src/sakura_script/` の直下の `.rs` を読み、テストの `mod` より前の行から Lua の関数の呼び出しを数え、`cue_render.rs` の 1 つだけであることを確かめている。このままでは、次の 2 つが起きる。

- 外へ出したテストのファイルも本体として数えるので、検査が失敗する。
- 下のディレクトリへ移した本体は読まないので、そこに呼び出しが増えても検査が通ってしまう。

#### Acceptance Criteria

1. When 検査が走るとき, the 検査 shall `sakura_script/` の下の本体のファイルを、下のディレクトリに在るものも含めて全部読む。
2. The 検査 shall テスト専用のファイルに在る呼び出しを数えない。
3. The 検査 shall 呼び出しが `cue_render.rs` の 1 つだけであるという期待値を、整理の前と同じに保つ。
4. If `sakura_script/` の下のディレクトリに在る本体のファイルに、Lua の関数の呼び出しが足された, then the 検査 shall 失敗する。
5. The 分割作業 shall 検査の読む範囲を、最初の移しより前に直す。

### Requirement 6: 小さい段階で進め、いつでも戻せるようにする

**Objective:** 開発者として、分ける途中で動きが変わったら、どの移しが原因かをすぐに見つけて、そこだけを戻したい。そうすれば、大きい差分を読み直さずに済む。

#### Acceptance Criteria

1. The 分割作業 shall 1 つの移し（1 ファイルのテストを出す、1 つの役割を別のファイルへ移す、1 種類の写しをまとめる）を 1 つのコミットにし、2 つ以上の移しを 1 つのコミットに混ぜない。`git mv` だけのコミット、検査の直し、文書の直しは、移しとは別のコミットにする。
2. When 1 つの移しを終えたとき, the 分割作業 shall 触ったクレートのテストが全部通ることを確かめてから、コミットする。
3. If 移しの後にテストが失敗した, then the 分割作業 shall テストの期待値を変えずに原因を直すか、その移しを取り消すまで、次の移しへ進まない。
4. When PR を `main` へマージするとき, the 分割作業 shall Windows の x86 と x64 のテストを含む PR の CI が成功していることを、先に確かめる。
5. The 分割作業 shall クラウドのセッションだけで、着手から完了まで進められる。

### Requirement 7: 600 行の数え方を決め、文書を実際の置き場所に合わせる

**Objective:** 開発者として、ファイルを分けるべきかを同じ数え方で判断し、文書に書かれた場所でファイルを見つけたい。そうすれば、「テストを入れて 600 行か」で迷わず、無くなったファイルを探さずに済む。

#### Acceptance Criteria

1. When 全部の作業が終わったとき, the `structure.md` の「ファイルサイズ方針」 shall 目安の 600 行を「テストを除いた本体の行数」と書き、空行とコメントも数えることを書く。
2. When 全部の作業が終わったとき, the `structure.md` の「ファイルサイズ方針」 shall この目安をテスト専用のファイルに当てないことを書く。
3. When 全部の作業が終わったとき, the `structure.md` の「ファイルサイズ方針」 shall 作業の後に測り直した、本体が 600 行を超えるファイルの数と名前を、測った日付とともに書く。
4. When 全部の作業が終わったとき, the `structure.md` の木 shall `sakura_script/` の本体のファイルの全部を、役割とともに載せる（今の木に無い `link.rs` も含む）。
5. When 全部の作業が終わったとき, the マニュアルの内部設計の章（`book/src/internals/`） shall 移した処理を移した先のファイルの名前で説明し、`talk-output.md` のファイルの表に、分けた後のファイルを役割とともに載せる。
6. If `book/src/internals/index.md` の「章と対象ソース範囲」のどの行にも一致しない本体のファイルが、分けた後に在る, then the 分割作業 shall そのファイルに一致するように行を直す。
7. When 全部の作業が終わったとき, the `doc/TEST_COVERAGE.md` shall 外へ出したテストの場所を、移した先のファイルの名前で書く。
8. If ソースのコメント・クレートの README・スキルの文書・未完了の spec の `brief.md` が、移した処理やテストの場所として移す前のファイルを指している, then the 分割作業 shall 移した先のファイルを指すように直す。
