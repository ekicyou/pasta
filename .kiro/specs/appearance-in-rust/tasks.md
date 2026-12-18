# Implementation Plan

移し方は design.md の S1〜S10 の順に進める。コミットは段ごとに 1 回とし（S1＝1.1、S2＝1.2＋1.3、S3＝2.1〜2.3、S4＝3.1＋3.2、S5＝4.1、S6＝4.2、S7＝5.1〜5.3、S8＝6.1＋6.2、S9＝7.1、S10＝7.2）、Lua のテスト（`lua_unittest_runner`）・E2E・Rust の単体テスト・clippy を通してからコミットする。どのコミットも `git revert` 1 回で前の段へ戻せる。S7・S8 は殻と Rust を同じコミットに入れ、片方だけが残らないようにする。`cargo build`・`cargo test` の前に環境変数 `NoDefaultCurrentDirectoryInExePath` を外す。

- [ ] 1. 移す前の土台: 計測と特性化テスト
- [x] 1.1 組み立ての時間の計測を作り、移す前の数字を取る
  - 本物の組み込みモジュールを登録した Lua で、固定のトークン列（2 人のアクターの 4 回の切り替え、サーフェスの指定、着せ替えの既定と bind、装いのあるアクター、台詞の中の引数の無い `\c`、`TAG.arg`・`TAG.num` を通すト書き）を組み立てる
  - 記録の表は毎回作り直し、3 回測った最短の 1 回あたりのマイクロ秒を出力する。時間では落とさず、結果が空でないことだけを確かめる。`#[ignore]` は付けず、1 本だけのテストファイルに置く。走らせ方はファイルの頭に書く
  - release の x86 と x64 で走らせ、機械（CPU・OS）・入力（このコミット）・ビルド・1 回あたりの時間を `research.md` の「計測」の節の「移す前」に書く
  - 完了の状態: 計測のテストが debug と release の x86・x64 で通り、`research.md` の「計測」に移す前の 2 つの数字が入っている
  - _Dispatch: standard — 代表の入力の組み立てを書く_
  - _Requirements: 9.1, 9.2, 9.3, 9.4, 10.1_

- [x] 1.2 タグの値の書き方を Lua の版のまま特性化する
  - 新しい Lua のテストで、`TAG.num` の `0`・`-0`・`1.5`・`2^53`・`-2^53`・`1e15`・`inf`・`-inf`・`nan`、数に直せる文字列（`"3.0"`・`" 5 "`・`"0x10"` はそのまま返る）と直せない文字列（`"abc"` はエラー）の出力を固定する
  - `TAG.arg` の `\`・`%`・`]`・`,`・`"` の組み合わせと、`TAG.bang` の引数の並びの出力を固定する
  - 新しいテストファイル（`tag_test.lua`）を作り、Lua のテストの一覧に並べる
  - 完了の状態: 移す前の `tag.lua` のまま新しいテストが通る
  - _Dispatch: mechanical — 今の出力を書き写す特性化_
  - _Requirements: 6.3, 6.4, 1.5_

- [x] 1.3 不正なバイト列・巻き戻しの控え・`tag_at` の戻り値の数を Lua の版のまま特性化する
  - 殻の約束を確かめる新しい Lua のテスト（`shell_contract_test.lua`。3.2 と 6.2 が書き足す）を作り、UTF-8 でないバイトを含む生のさくらスクリプトを組み立てに通した出力を、移す前の Lua の版から取って固定する
  - 保存ファイルから読み戻した形（整数の値・`binds` の `false`・空の `order`）の控えから `write_all` が書くタグ列を固定する
  - `select("#", APPEARANCE.tag_at(s, i))` が囲みで 4、ほかで 3 であることを固定する
  - 移す前の `actor_style.lua` をそのまま写したテスト用の置き物（`tests/fixtures/legacy_shell/actor_style.lua`）を、まだ移す前のうちに作る（6.2 が使う）
  - 完了の状態: 移す前の Lua のまま新しいテストが通り、Lua のテストの一覧に並んでいる
  - _Dispatch: mechanical — 今の出力を書き写す特性化_
  - _Requirements: 1.7, 3.5, 2.4_

- [ ] 2. タグの読み取りと書き方を Rust に置く
- [x] 2.1 位置を固定したタグの読み取りを Rust で作る
  - `SAKURA_TAG_PATTERN` を先頭に固定してバイト単位で読む正規表現を 1 度だけ作り、一致の範囲をエスケープ・囲み・タグ・単位にならない `\` の 4 通りに分ける。規則の文字列は写さない
  - 名前のある次の単位を探す補助と、タグの値のエスケープと引用（1 回の走査）も作る
  - 単体テストで、適合テストの入力の各々・閉じない角括弧・閉じない囲み・空の囲み・引数つきの囲み・末尾の `\`・`\\`・`\%`・UTF-8 でないバイトを含む入力が、Lua の写しと同じ名前・引数・次の位置・囲みの中身を返すことを確かめる。`TAG.arg` と同じ文字列になることも確かめる
  - まだどこからも呼ばれない関数には一時的に `#[allow(dead_code)]` を付け、3.1 でつないだときに外す（clippy の関門を通すため）
  - 完了の状態: Lua を使わない単体テストが x86・x64 で通る
  - _Dispatch: standard — 一致の範囲を 4 通りに分ける新しい読み取り_
  - _Requirements: 6.1, 6.4, 6.5, 1.7, 2.4_

- [x] 2.2 タグの 4 つの内部用の関数を Lua の値の層として作る
  - `tag_at`（1 始まりの位置、囲みは 4 つ・ほかは 3 つの戻り値、整数でない位置はエラー、範囲の外か `\` でない位置は `nil, nil, i + 1`）、`tag_arg`、`tag_num`、`tag_bang` を、渡された表に登録する関数を作る
  - `tag_num` は整数の値で絶対値が 2^53 未満なら十進の整数、それ以外は LuaJIT の表記をそのまま使う。数に直せる文字列はそのまま返し、直せない値はエラーにする。数の連結は Lua の `..` と同じ規則の補助で行う
  - 単体テストで、1.2 で固定した `TAG.num`・`TAG.arg` の期待と同じ文字列を返すこと、`2^40` が x86 で小数・x64 で整数として来ても同じ出力であること（`cfg(target_pointer_width)` で期待を分ける）、`tag_arg` に数・`tag_num` に `nil` でエラーになることを確かめる
  - まだどこからも呼ばれない登録関数には一時的に `#[allow(dead_code)]` を付け、3.1 で外す
  - 完了の状態: 登録した表から 4 つの関数を呼ぶ単体テストが x86・x64 で通る
  - _Depends: 1.2_
  - _Dispatch: standard — 数の表記と型の検査の分岐を書く_
  - _Requirements: 1.5, 2.4, 6.3, 6.4, 7.3, 10.2_

- [x] 2.3 適合テストで Rust の読み取りと Lua の写しを突き合わせる
  - 適合テストに、同じ入力の並びと UTF-8 でないバイト列の入力を、Lua の写しと Rust の読み取りの両方で回して一致を確かめるテストを足す
  - Rust の `Tokenizer`・pest の文法との照合は今のまま残す
  - 完了の状態: 適合テストで Rust と Lua の写しが全部の入力で一致する
  - _Depends: 1.3_
  - _Dispatch: mechanical — 既存の照合テストの形を写す_
  - _Requirements: 6.1, 6.6, 1.7_

- [ ] 3. 内部用の表をつなぎ、テストの準備を直す
- [x] 3.1 `@pasta_sakura_script` に `_internal` を足し、Rust のテストのスタブを本物から作る
  - モジュールの登録の最後で `_internal` の表を作り、タグの登録関数を呼んで置く。`talk_to_script`・`break_lines`・`_VERSION`・`_DESCRIPTION` と組み込みモジュールの一覧は触らない
  - 共通のテストの準備とイベントのテストの 2 か所のスタブを、本物の表を元にして `talk_to_script` だけを差し替える形にする。スタブの `talk_to_script` の振る舞いは変えない
  - 適合テストの `conformance_shows_text` の空のスタブを本物の表に替える
  - 2.1・2.2 で付けた一時的な `#[allow(dead_code)]` のうち、`tag_at`・`arg`・`num`・`bang` の経路で使われるようになった物から外す。名前のある次の単位を探す補助など、まだ使われない物は 5.1 で外す
  - 完了の状態: 全部の Rust のテストと Lua のテストが期待を変えずに通り、`_internal.tag_at` が Lua から呼べる
  - _Dispatch: mechanical — 登録とスタブの形を設計が与えている_
  - _Requirements: 8.1, 8.2, 1.6_

- [x] 3.2 作者向けの替え玉に本物の `_internal` を入れる
  - `lua_test.mocks` は読み込みの時と `install()`・`reset()` の頭で本物の `_internal` を掴み直し、既定の替え玉に入れる。作者が `install(opts)` で渡した替え玉に `_internal` が無ければ本物を書き足す。本物が無い素の Lua では何も入れない
  - 殻の約束のテストに、`mocks.install()` の後に殻と組み立てを読み直して `BUILDER.build` が移す前と同じ文字列を返すことを足す。読み直す前に `package.loaded` の値を控え、終わりに `mocks.reset()` の後で全部戻す
  - `mocks.install()` の後に替え玉の `_internal.tag_at` が呼べること、作者が渡した `_internal` の無い替え玉に本物が書き足されることを確かめる（まだ殻が無いので、読み直しのテストだけでは替え玉に `_internal` が入ったことを示せない）
  - 完了の状態: 替え玉のテストが通り、ほかの Lua のテストが替え玉を掴まずに通る
  - _Dispatch: standard — 掴み直しの時点と作者の替え玉への書き足しの分岐_
  - _Requirements: 1.8, 1.6_

- [ ] 4. タグの殻と `tag_at` の写しの削除
- [x] 4.1 `pasta.shiori.tag` を殻にする
  - `arg`・`num`・`bang` を読み込みの時に掴んだ `_internal` の関数にする。`_internal` が無ければ分かる文言で読み込みをエラーにする。ファイルの頭の説明は計算の置き場を 1 行で書く
  - ト書きとアクションの呼び手は書き換えない
  - 完了の状態: 1.2 のテスト・Lua のテスト・E2E が期待を変えずに通る
  - _Depends: 3.1, 3.2_
  - _Dispatch: mechanical — 殻の形を設計が与えている_
  - _Requirements: 2.3, 2.6, 1.1, 1.5_

- [x] 4.2 `APPEARANCE.tag_at` を Rust の読み取りにし、Lua の写しを消す
  - `appearance.lua` の `tag_at` を `_internal.tag_at` に置き換え、Lua の切り出しの写しを消す（ほかの関数はまだ Lua のまま）
  - 適合テストの Lua の読み手を `_internal.tag_at` を左から回す形に替え、2.3 の Lua の写しとの照合をやめる
  - 完了の状態: 1.3 の戻り値の数のテスト・適合テスト・Lua のテスト・E2E が通り、Lua のソースに切り出しの写しが無い
  - _Depends: 2.3, 3.1_
  - _Dispatch: mechanical — 置き換えと削除の範囲を設計が与えている_
  - _Requirements: 6.2, 6.6, 2.1, 2.4, 2.6_

- [ ] 5. 見た目の記録と復旧を Rust に移す
- [x] 5.1 タグの分類と記録（observe）を Rust で作る
  - 新しい Rust のファイル（`appearance.rs`）をモジュールとして宣言し、名前のある次の単位を探す補助に残った一時的な `#[allow(dead_code)]` を外す
  - Lua を使わない層として、サーフェス・スコープの切り替え・bind の分類と、bind の値の読み取りを作る
  - 表を触る層として、空の記録の表と、記録（`observe`）を `appearance.lua` の局所関数と 1 対 1 に写す。表は生で読み書きし、作り直す所と残す所、`false` と値なしの区別、数のキーを Lua と同じにする。`text` に `\` が無ければ表を見ずに戻る
  - 単体テストで、話者・スポットごとのサーフェス、着せ替えの付け外しとトグル、スコープの切り替えで記録を止めること、アクター未指定の記録、`state.actors` が前後で同じ表であること、`observe` の `text` に数でエラーになることを確かめる
  - 完了の状態: 記録の単体テストが x86・x64 で通る（まだ殻からは呼ばれない）
  - _Dispatch: standard, effort high — 615 行の局所関数を表の同一性を保って写す_
  - _Requirements: 3.1, 3.2, 3.4, 4.1, 4.2, 7.3_

- [x] 5.2 復旧（restore）と全部書き（write_all）を Rust で作る
  - 復旧は最初に `detached` を消して `owners` を更新し、先頭のトークンの明示の指定を優先して、サーフェスと着せ替えのタグを Lua と同じ順で組む。全部書きは表を読むだけで書かない。並べ替えはバイト列の昇順で行う
  - 等しさは Lua の生の等しさで比べ、保存ファイルから読み戻した整数の値を Lua で作った値と同じ数として扱う
  - 単体テストで、同じアクターが続くときに復旧しないこと、先頭のタグ列の明示の指定を優先すること、`write_all` が表を変えないこと、1.3 で固定した控えから同じタグ列を書くこと、スポットの番号 `2^33` が x86・x64 で同じキーとして読み書きされること（期待を分ける）、トークンと記録の表に付けた数える `__index` が 0 回のままであること、`restore` の `state` に文字列でエラーになることを確かめる
  - 完了の状態: 復旧と全部書きの単体テストが x86・x64 で通る
  - _Dispatch: standard, effort high — 復旧の順と控えの数の比べ方の分岐が多い_
  - _Requirements: 1.2, 1.4, 3.1, 3.2, 3.5, 3.6, 4.1, 4.3, 7.2, 7.3, 10.2_

- [x] 5.3 `pasta.shiori.appearance` を殻にする
  - `appearance_new`・`observe`・`restore`・`write_all` を `_internal` に登録する関数を作り、`sakura_script/mod.rs` の登録から呼ぶ
  - 殻は `new`・`tag_at` をそのまま入れ、`observe`・`restore`・`write_all` は Lua の早い戻りを残したうえでアクターの欄を読んで Rust へ渡す
  - 5.1〜5.3 は 1 回のコミットにまとめる
  - 完了の状態: 今ある見た目・保存・組み立て・巻き戻しの Lua のテスト、1.3 のテスト、E2E が期待を変えずに通る
  - _Depends: 3.1_
  - _Dispatch: mechanical — 殻の形と登録の名前を設計が与えている_
  - _Requirements: 2.1, 2.6, 3.6, 1.1, 1.2, 1.4, 1.6_

- [ ] 6. 装いを Rust に移す
- [x] 6.1 装いの切り替えと出し直しを Rust で作り、殻にする
  - 空の装いの状態、`switch`（2 回目から `\f[default]` を前に置く・装いの無いアクターへの切り替えで戻す）、`through`（引数の無い `\c`・`\x` の直後に差し込み、`used`・`styled` の `false` の書き方を Lua と同じにする）を新しい Rust のファイル（`actor_style.rs`）に作り、`_internal` に登録する関数を `sakura_script/mod.rs` の登録から呼ぶ
  - `actor_style.lua` を殻にし、`state.any` が偽かアクターが無ければ Rust を呼ばずに返す。`pasta.shiori.appearance` を読み込まなくする
  - 単体テストで要件 5.1 の 5 つの振る舞いを確かめる
  - 完了の状態: 装いの単体テスト・今ある装いと組み立ての Lua のテスト・E2E が期待を変えずに通る
  - _Depends: 5.3_
  - _Dispatch: standard — 差し込みの位置と状態の更新の分岐_
  - _Requirements: 1.3, 2.2, 2.6, 3.1, 3.3, 3.4, 5.1_

- [x] 6.2 移す前の殻の差し替えと、コルーチンの中からの呼び出しを確かめる
  - 1.3 で作った移す前の `actor_style.lua` の置き物を、殻の約束のテストで読み込んで、殻の `STYLE.through` と同じ出力になることを確かめる
  - コルーチンの中で 3 つの殻の関数を呼び、`resume` が `true` を返すことを確かめる
  - 完了の状態: 殻の約束のテストが全部通る
  - _Depends: 1.3, 6.1_
  - _Dispatch: mechanical — テストの形と期待を設計が与えている_
  - _Requirements: 2.5, 7.1_

- [ ] 7. 移した後の確かめと文書
- [ ] 7.1 移した後の数字を取り、全体を x86・x64 で確かめる
  - 1.1 と同じ機械・入力・release のビルドで x86・x64 の数字を取り、`research.md` の「計測」の節に移す前の数字と並べて書く
  - x86 と x64 の両方で全部のテストを走らせ、通ることを確かめる
  - 完了の状態: `research.md` に移す前と後の 4 つの数字が並び、両方のターゲットで全部のテストが通る
  - _Depends: 1.1, 6.2_
  - _Dispatch: mechanical — 手順どおりに測って書く_
  - _Requirements: 9.5, 10.1, 1.1_

- [ ] 7.2 マニュアルの内部設計の章・`@pasta_sakura_script` の頁・スキルの references を書き直す
  - 内部設計の章（`talk-output.md`・`index.md`・`shiori.md`）で、3 つの Lua のモジュールを殻と書き、計算の置き場を書き、`tag_at` が写しという記述と「定義は 4 か所」を直す
  - `@pasta_sakura_script` の頁に、`_internal` は殻のための内部用で、作者は 3 つの Lua のモジュールを使うと書く。関数の名前と引数は書かない
  - マニュアルから references を作り直し、手で書いた `testing-lint.md` のスタブの表を直す。`.claude/skills/` の下への書き込みが拒まれたら回避策を探さず開発者に許可を求める
  - 完了の状態: references の作り直しの検査が差分なしで通り、マニュアルに Lua の写しを指す記述が残っていない
  - _Depends: 7.1_
  - _Dispatch: mechanical — 書き直す箇所と中身を設計が与えている_
  - _Requirements: 8.3, 11.1, 11.2, 11.3, 11.4_

## Implementation Notes
- 2.3 の Rust と Lua の写しの照合は、結合テストから Rust の読み取りが見えないため `sakura_script/tag.rs` の単体テスト `tag_at_agrees_with_live_lua_copy` に置いた。4.2 では `conformance_test.rs` の読み手の差し替えに加え、この単体テストを消す。
- 殻は読み込みの時に `@pasta_sakura_script` を `require` する。Rust のテストで `PastaLuaRuntime::new` に自前の探し場所を足して pasta のスクリプトを読む所（`tests/common/e2e_helpers.rs` の 2 つ）には本物の `register` の表を置いた。本番の経路は `PastaLoader` が先に登録する。
- 5.1・5.2 の照合の相手として、殻にする前の `appearance.lua`（`tag_at` は `_internal`）を `tests/fixtures/legacy_shell/appearance.lua` に凍らせた。`appearance.rs` の照合のテストはこの置き物を読む（5.3 で殻にした後も Rust と Rust を比べない）。5.1 の一時的な `#[allow(dead_code)]`（`new_state`・`lua_observe`）は 5.3 で外す。
