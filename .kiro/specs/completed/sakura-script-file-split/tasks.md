# Implementation Plan

どのタスクでも守ること（`/kiro-impl` は、実装者と審査者へのプロンプトにこの節を写す）:

- **移しごとに実装者がコミットする**: 1 つの移しを 1 つのコミットにする（要件 6.1）。「コミット: N 個」と書いたタスクでは、実装者のテンプレートの「コミットしない」を適用せず、実装者が書いた順に「移す → 確かめる → コミットする」をくり返す。4.7 で足すテストも、実装者が別のコミットにする。親は、コミットメッセージの形と末尾に付ける行を実装者に渡す。
- **審査**: 親は、そのタスクの着手の時のコミットの番号を、審査者と実装者（差し戻しのときも）に渡す。審査者は `git log <そのタスクの着手の時のコミット>..HEAD` と `git diff <そのタスクの着手の時のコミット>` を読み、T4 はコミットごとに読む。親は、承認の後に `tasks.md` だけをコミットする。
- **差し戻しと再開**: 実装者は、先に `git log <そのタスクの着手の時のコミット>..HEAD` を読み、済んだ移しの次から続ける。直しは履歴を書き換えず、直す移しごとに別のコミットで足す。移しの取り消しは、コミットの前なら作業ツリーを戻し、後なら `git revert` で行う。
- **「コミット」の行が無いタスク（1.1・1.2・6・7.1〜7.3）**: 親が、いつもどおり 1 タスクを 1 コミットにする。
- **Implementation Notes に残すタスク（1.1・6）**: 実装者は値を Status Report に書き、親が審査の後に Implementation Notes へ写してコミットする。ソースの差分が無いのが正しい。審査者は、一時フォルダのスクリプトを自分で走らせて値を確かめる。
- **コミットの前に確かめる**: `cargo fmt --all` → `cargo clippy -p <触ったクレート> --all-targets -- -D warnings` → `cargo test -p <触ったクレート>`。失敗したら、期待値を変えずに直すか、その移しを取り消す。成功するまで次の移しへ進まない。
- **変えてよい行**: 設計の「TestExtraction」「ModuleSplit」に書いた物だけにする。関数の中身・テストの入力と期待値・エラーの文言・公開の API・`_internal` の登録の中身は変えない。
- **テストの追加**: 移した後では今のテストで確かめられない動きを見つけたら、移す前に、その動きのテストを別のコミットで足す（要件 4.7）。
- **`close_parallel`**: `grouping.rs` のこの関数の中身を触らない。
- 全体テストはタスクに入れない。`/kiro-complete` が 1 回行う。

`(P)` を付けたタスクは無い。どの移しも同じブランチへ順にコミットし、前の移しのテストが通るまで次へ進まない決まり（要件 6.2・6.3）のためである。

- [x] 1. 移す前の準備
- [x] 1.1 着手の時のテストの一覧と、比べるためのスクリプトを用意する
  - ソースを変える前に、対象の 3 クレートのテストの名前の一覧と、合格・失敗・無視の数を一時フォルダに保存する（確認 T1・T2 の元）
  - 一時フォルダに 2 つのスクリプトを作る。1 つは、要件の「言葉」の数え方で、`crates/` の全部のソースの本体の行数を測り、同居のテストを見つける（T3）。もう 1 つは、移す前のテストの `mod` の中身と新しいテストのファイルを比べ、文字列リテラルは一字一句、ほかは空白と行末のカンマを除いて一致するかを確かめる（T10）
  - スクリプトと一覧は、一時フォルダに新しく作ったフォルダに置き、リポジトリに足さない。設計の試作で使った物が残っていても使わない。置き場所の絶対パス・この spec の着手の時のコミットの番号・テストの数を Implementation Notes に残す。コンテナが作り直されて消えたら、そのコミットから作り直す
  - 完了: 行数のスクリプトが、要件の「対象のファイル」の表と同じ行数と、同居のテストを持つ対象の 19 個を示す。比べるスクリプトが、文字列リテラルの空白を 1 つ削った写しを不一致と判定する
  - _Dispatch: standard — 数え方と、文字列リテラルを見分けて比べる処理を書く_
  - _Requirements: 1.4, 1.5, 2.1, 2.2, 4.5_

- [x] 1.2 Lua の関数の呼び出しの検査に、本体のファイルを全部読ませる
  - ファイルの集め方を、下のディレクトリも読み、テスト専用のファイルを除く形に直す。見つけた所は `sakura_script/` からの相対の場所で示す
  - 期待値・探す文字列・テストの `mod` より前だけを読む判定は変えない
  - 完了: 検査が、分ける前のソースのままで成功する。差分は検査のファイルだけである
  - _Boundary: NoLuaCallCheck_
  - _Dispatch: mechanical — 設計が関数の形と除く条件を与える_
  - _Requirements: 5.1, 5.2, 5.3, 5.4, 5.5_

- [x] 2. 同居のテストをソースの隣へ出す
- [x] 2.1 さくらスクリプトの 9 個のファイルからテストを出す
  - コミット: 9 個。`builder` → `appearance` → `cue_render` → `builder_text` → `wait_inserter` → `line_breaker` → `tag` → `tokenizer` → `grouping` の順に、1 ファイルにつき 1 個
  - `appearance` は 2 つの `mod` を、`appearance_tests.rs` と `appearance_mirror_tests.rs` へ 1 つのコミットで出す
  - 字下げはスクリプトや手で削らず、`cargo fmt` に直させる。複数行の生の文字列の中の空白が、テストの入力になっているためである
  - コミットごとに、1.1 の比べるスクリプトでテストの中身の一致を確かめる
  - 完了: 9 個のソースに宣言だけが残り、本体の行と見える範囲は差分に出ない。`pasta_lua` のテストの数が着手の時と同じである
  - _Boundary: TestExtraction_
  - _Dispatch: mechanical — 今ある 19 か所と同じ形で移す_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 4.8, 4.9, 6.1, 6.2, 6.3_

- [x] 2.2 `pasta_lua` の残りの 4 個のファイルからテストを出す
  - コミット: 4 個。`search/context` → `logging/registry` → `logging/logger` → `runtime/searcher`
  - 移し方と、コミットごとの比べ方は 2.1 と同じ
  - 完了: 4 個のソースに宣言だけが残り、`pasta_lua` のテストの数が着手の時と同じである
  - _Boundary: TestExtraction_
  - _Dispatch: mechanical — 2.1 と同じ形で移す_
  - _Requirements: 1.1, 1.2, 1.4, 1.5, 1.6, 6.1, 6.2, 6.3_

- [x] 2.3 `pasta_check` と `pasta_core` の 6 個のファイルからテストを出す
  - コミット: 6 個。`pasta_check` の `validate/config` → `balloon` → `update_files` → `release`、`pasta_core` の `registry/cue_alias` → `registry/scene_types`
  - 移し方と、コミットごとの比べ方は 2.1 と同じ
  - 完了: 1.1 の行数のスクリプトが、対象の 19 個のファイルに同居のテストを 1 つも見つけない。2 つのクレートのテストの数が着手の時と同じである
  - _Boundary: TestExtraction_
  - _Dispatch: mechanical — 2.1 と同じ形で移す_
  - _Requirements: 1.1, 1.2, 1.4, 1.5, 1.6, 6.1, 6.2, 6.3_

- [x] 3. 写しの関数を `value.rs` にまとめる
  - コミット: 4 個。`truthy`（`value.rs` を作る）→ `index` → `number_of` → `is_str`
  - `grouping.rs` では、`is_truthy` と `type_is` を呼ぶ名前だけを、まとめた関数の名前に変える
  - `appearance.rs` の `is_str` は、引数の型が違うので残す
  - 完了: 確認 T5 のコマンドが示す定義は、`value.rs` の 4 つ、`appearance.rs` の `is_str`、`Node` のメソッドの `truthy` だけである
  - _Boundary: SharedValue_（写しを消す 6 個のファイルと、`sakura_script/mod.rs` の宣言を含む）
  - _Dispatch: mechanical — 設計が関数の型・まとめる元・呼ぶ側の変更を与える_
  - _Requirements: 3.1, 3.2, 3.3, 4.8, 4.9, 6.1, 6.2, 6.3_

- [x] 4. `appearance.rs` を役割ごとに分ける
- [x] 4.1 `appearance/` へ移し、タグの見分けを `kind.rs` に分ける
  - コミット: 2 個。1 個目は `git mv` だけで、本体を `appearance/mod.rs` に、テスト 2 個を `appearance/` に移し、中身を 1 行も変えない。2 個目で `kind.rs` を作る
  - 持つ項目と 1 行目の `//!` は、設計の `appearance/` の表のとおりにする（4.2〜4.5 も同じ）
  - `appearance_tests.rs` には、移した項目へ届かせる `use` だけを足す（4.2〜4.5 でも、届かなくなった時点で足す）
  - 完了: `kind.rs` に表の 7 項目が在り、確認 T4 で読む差分に、変えてよい行のほかが無い。`pasta_lua` のテストが通る
  - _Boundary: ModuleSplit_
  - _Dispatch: mechanical — 設計が移す項目と見える範囲を与える_
  - _Requirements: 2.3, 2.6, 2.7, 2.8, 4.1, 4.2, 4.3, 4.4, 4.7, 6.1, 6.2, 6.3_

- [x] 4.2 表の写しを `mirror.rs` に分ける
  - コミット: 1 個
  - 表の写しの型と、`LookMirror` の開く・書き戻す・行を引く処理を移す。テスト用の `Node::value` も一緒に移す
  - `appearance_mirror_tests.rs` を `mirror_tests.rs` に改名して `mirror.rs` の宣言から読ませ、`register_internal` への `use` を足す
  - 見える範囲は、設計の「見える範囲の変更」の表のとおりに広げる（4.3〜4.5 も同じ）
  - 完了: `mirror.rs` に型と処理が、`mirror_tests.rs` にそのテストが在り、T4 の差分に変えてよい行のほかが無い。`pasta_lua` のテストが通る
  - _Boundary: ModuleSplit_
  - _Dispatch: mechanical — 設計が移す項目と見える範囲を与える_
  - _Requirements: 2.3, 2.6, 2.7, 2.8, 4.1, 4.2, 4.3, 4.7, 6.1, 6.2, 6.3_

- [x] 4.3 着せ替えの計算を `dressup.rs` に分ける
  - コミット: 1 個
  - アクターの既知の着せ替えの並びと、スポットの着せ替えとの違いを求める型と関数を移す
  - 完了: `dressup.rs` に表の項目が在り、T4 の差分に変えてよい行のほかが無い。`pasta_lua` のテストが通る
  - _Boundary: ModuleSplit_
  - _Dispatch: mechanical — 設計が移す項目と見える範囲を与える_
  - _Requirements: 2.5, 2.6, 2.7, 2.8, 4.1, 4.2, 4.3, 4.7, 6.1, 6.2, 6.3_

- [x] 4.4 外見を戻す処理と全部書きを `restore.rs` に分ける
  - コミット: 1 個
  - 先頭のタグの読み取り、外見を戻すタグ列、全部書くタグ列の処理を移す。引数がバイト列の `is_str` は private のまま一緒に移し、`value.rs` の `is_str` は使わない
  - 4.5 で移す `record_bind`・`reset_category` は、この時点では `mod.rs` に在る物を呼ぶ
  - 完了: `restore.rs` に表の項目が在り、T4 の差分に変えてよい行のほかが無い。`pasta_lua` のテストが通る
  - _Boundary: ModuleSplit_
  - _Dispatch: mechanical — 設計が移す項目と見える範囲を与える_
  - _Requirements: 2.3, 2.6, 2.7, 2.8, 3.3, 4.1, 4.2, 4.3, 4.7, 6.1, 6.2, 6.3_

- [x] 4.5 記録の更新を `observe.rs` に分ける
  - コミット: 1 個
  - 出力した文字列を読んで、見た目の記録の写しを更新する処理を移す
  - `mod.rs` の 1 行目の `//!` を、設計の表の文に直す
  - 完了: `appearance/` の 6 個の本体のファイルが、どれも 600 行以下である（1.1 のスクリプトで測る）。`mod.rs` に残る項目が表と一致し、`pasta_lua` のテストが通る
  - _Boundary: ModuleSplit_
  - _Dispatch: mechanical — 設計が移す項目と見える範囲を与える_
  - _Requirements: 2.1, 2.5, 2.6, 2.7, 2.8, 4.1, 4.2, 4.3, 4.7, 6.1, 6.2, 6.3_

- [x] 5. `builder.rs` を役割ごとに分ける
- [x] 5.1 `builder/` へ移し、値の読み取りを `values.rs` に分ける
  - コミット: 2 個。1 個目は `git mv` だけで、本体を `builder/mod.rs` に、テストを `builder/` に移し、中身を 1 行も変えない。2 個目で `values.rs` を作る
  - 持つ項目と 1 行目の `//!` は設計の `builder/` の表のとおりにし、見える範囲は「見える範囲の変更」の表のとおりに広げる（5.2〜5.5 も同じ）
  - `mod.rs` の `//!` の 2 段落目（表は `raw_get` で読む決まり）は残す
  - `builder_tests.rs` には、移した項目へ届かせる `use` だけを足す（5.2〜5.5 でも、届かなくなった時点で足す）
  - 完了: `values.rs` に表の項目が在り、T4 の差分に変えてよい行のほかが無い。`pasta_lua` のテストが通る
  - _Boundary: ModuleSplit_
  - _Dispatch: mechanical — 設計が移す項目と見える範囲を与える_
  - _Requirements: 2.4, 2.6, 2.7, 2.8, 4.1, 4.2, 4.3, 4.7, 6.1, 6.2, 6.3_

- [x] 5.2 台詞の変換の受け渡しを `convert.rs` に分ける
  - コミット: 1 個
  - 変換の口と、組み立てが使う本物の変換を移す
  - 完了: `convert.rs` に表の 3 項目が在り、T4 の差分に変えてよい行のほかが無い。`pasta_lua` のテストが通る
  - _Boundary: ModuleSplit_
  - _Dispatch: mechanical — 設計が移す項目と見える範囲を与える_
  - _Requirements: 2.5, 2.6, 2.7, 2.8, 4.1, 4.2, 4.3, 4.7, 6.1, 6.2, 6.3_

- [x] 5.3 話者の切り替えとスポットの状態を `spots.rs` に分ける
  - コミット: 1 個
  - 話者・スポットの型と、`Build` の処理のうち話者の切り替えとスポットの割り当て・検索をする物を移す。`leading_of` は private のまま一緒に移す
  - 完了: `spots.rs` に表の項目が在り、T4 の差分に変えてよい行のほかが無い。`pasta_lua` のテストが通る
  - _Boundary: ModuleSplit_
  - _Dispatch: mechanical — 設計が移す項目と見える範囲を与える_
  - _Requirements: 2.4, 2.6, 2.7, 2.8, 4.1, 4.2, 4.3, 4.7, 6.1, 6.2, 6.3_

- [x] 5.4 文字の書き出しを `emit.rs` に分ける
  - コミット: 1 個
  - トークンの文字を書き出す型・関数と、`Build` の書き出しの処理を移す
  - 完了: `emit.rs` に表の項目が在り、T4 の差分に変えてよい行のほかが無い。`pasta_lua` のテストが通る
  - _Boundary: ModuleSplit_
  - _Dispatch: mechanical — 設計が移す項目と見える範囲を与える_
  - _Requirements: 2.4, 2.6, 2.7, 2.8, 4.1, 4.2, 4.3, 4.7, 6.1, 6.2, 6.3_

- [x] 5.5 組み立ての入口を `entry.rs` に分ける
  - コミット: 1 個
  - `build`・`speaks`・`last_choice_timeout` と、それらが使う `each_inner` を移す。Lua への登録は `mod.rs` に残す
  - 完了: `builder/` の 6 個の本体のファイルが、どれも 600 行以下である（1.1 のスクリプトで測る）。`mod.rs` に残る項目が表と一致し、`pasta_lua` のテストが通る
  - _Boundary: ModuleSplit_
  - _Dispatch: mechanical — 設計が移す項目と見える範囲を与える_
  - _Requirements: 2.2, 2.5, 2.6, 2.7, 2.8, 4.1, 4.2, 4.3, 4.4, 4.7, 6.1, 6.2, 6.3_

- [x] 6. 分けた後のソースを通しで確かめる
  - T2: 3 クレートのテストの名前の一覧を、1.1 で保存した物と関数の名前で比べ、減りも増えもしないことを確かめる（4.7 で足した物は除く）
  - T3・T5: 本体の行数、同居のテストの有無、写しの定義の数を、もう一度測る。本体が 600 行を超えるファイルの名前と数は、7.1 で使うので Implementation Notes に残す
  - T6: `builder/emit.rs` と `appearance/restore.rs` のそれぞれに、Lua の関数を呼ぶ関数を一時的に足し、検査がその場所を示して失敗することを確かめてから元に戻す
  - T7: ワークスペース全体のコンパイル（`--all-targets`）と、Windows 向けのターゲットでの `pasta_lua` の clippy を通す
  - 速さの計測は行わない
  - 完了: T2・T3・T5・T6・T7 の結果がすべて期待どおりで、Status Report に在る（親が Implementation Notes へ写す）。`git status` で `crates/` の下に変更が無い
  - _Boundary: NoLuaCallCheck, ModuleSplit, SharedValue, TestExtraction_（T6 の一時的な書き足しのほかは、ソースを変えない）
  - _Dispatch: mechanical — 設計が確認の方法と期待する結果を与える_
  - _Requirements: 1.2, 1.4, 2.1, 2.2, 3.1, 4.3, 4.5, 4.6, 5.4, 5.6, 6.5_

- [x] 7. 文書を実際の置き場所に合わせる
- [x] 7.1 `structure.md` の木・ファイルサイズ方針・テスト配置方針を直す
  - 木は、`sakura_script/` の本体のファイルを全部、役割とともに載せる（`link.rs`・`value.rs` を含む）
  - ファイルサイズ方針には、600 行の数え方、テスト専用のファイルに当てないこと、6 で測った 600 行を超えるファイルの数と名前、測った日付を書く
  - テスト配置方針には、設計の表に在る例外の 1 行を足す
  - 完了: 木の `sakura_script/` の下が、実際の本体のファイルと過不足なく一致する
  - _Boundary: 文書の直し_
  - _Dispatch: mechanical — 直す所と書く内容を設計が与える_
  - _Requirements: 7.1, 7.2, 7.3, 7.4, 7.9_

- [x] 7.2 内部設計の章を直し、スキルの参照を作り直す
  - `talk-output.md`・`execution-model.md`・`internal-modules.md` を、設計の「文書の直し」の表のとおりに直す
  - `.claude/skills/` の `internal-modules.md` は手で直さず、`gen-skill-refs.mjs` で作り直す
  - 完了: `gen-skill-refs.mjs --check` と `link-check.mjs` が成功し、`index.md` の対象ソース範囲の行に一致しない本体のファイルが無い
  - _Boundary: 文書の直し_
  - _Dispatch: mechanical — 直す所と移した先を設計が与える_
  - _Requirements: 7.5, 7.6, 7.8_

- [x] 7.3 テストの一覧と、未完了の spec の指す場所を直す
  - `doc/TEST_COVERAGE.md` のテストの場所と、`actor-enter-contract` の `brief.md` が指す処理の場所を、設計の表のとおりに直す
  - 対象でない `pasta_lua/src/context.rs` を指す行は直さない
  - Windows の x86・x64 のテスト（T8）は、`/kiro-complete` が PR の CI の成功を待って確かめる。このタスクでは行わない
  - 完了: 確認 T9 の `git grep` が 1 行も出さず、`gen-skill-refs.mjs --check` と `link-check.mjs` が成功する
  - _Boundary: 文書の直し_
  - _Dispatch: mechanical — 直す所と移した先を設計が与える_
  - _Requirements: 6.4, 7.7, 7.8_

## Implementation Notes

- 1.1: 着手の時のコミットは `4cbfd579bd16e4a923bc9487ff4daef26f227d50`。スクリプトと一覧は `/tmp/claude-0/s/853820370588/scratchpad/split-check` に在る（使い方は、その中の `README.md`）。
  - 着手の時のテスト（合格／失敗／無視）: `pasta_lua` 1,969／0／7、`pasta_check` 355／0／0、`pasta_core` 240／0／0。`--list` の一覧は合わせて 2,571 個。
  - T3: `count_lines.py`（`--over` で本体が 600 行を超えるファイル、`--colocated [場所]` で同居のテストを持つファイルだけを出す）
  - T10: `compare_mod.py <移す前のコミット> <ソース> <mod の名前> <新しいテストのファイル> [--new-rev <コミット>]`（場所はリポジトリからの相対。一致なら終了コード 0）
  - T2: `baseline.sh <出力先>` で一覧を取り直し、`<クレート>.names.txt` どうしを `diff` で比べる
- 2.1: `cargo fmt` は、テストを出した直後の 1 回では、ファイルの先頭の空行を残すことがある。コミットの前に `cargo fmt --all -- --check` が成功するまで、くり返し整形する。
- 3: 途中の 3 コミット（`7d9b849`・`aaf53d0`・`a89bae0`）は、テストは通るが、使わない `use` が残って clippy に失敗する。`d652357` で直した。4.1 からは、整形・clippy・テストが全部通ったときだけコミットするスクリプトを使う。
- 6: `ce9b3aa` で確かめた結果（2026-12-22）。
  - T2: 3 クレートの 2,571 個のテストは、名前も、合格・失敗・無視の数も、着手の時と同じ。
  - T3: 対象の 19 個のファイルと `builder/`・`appearance/` に、同居のテストは無い。分けた後の本体は、いちばん大きい `builder/mod.rs` で 508 行。
  - 本体が 600 行を超えるファイルは 7 個: `pasta_lua` の `sakura_script/cue_render.rs`（807）・`runtime/persistence.rs`（707）・`code_gen/element_gen.rs`（690）・`search/context.rs`（621）・`code_gen/scope_gen.rs`（603）、`pasta_check` の `validate/report.rs`（650）、`pasta_dsl` の `parser/parse_action.rs`（606）。
  - T5: 定義は `value.rs` の 4 つと、`appearance/restore.rs` の `is_str`、`Node` の `truthy` だけ。
  - T6: `builder/emit.rs` と `appearance/restore.rs` に足した呼び出しを、検査がそれぞれの場所を示して失敗した。足した行は消した。
  - T7: `cargo check --workspace --all-targets` と、Windows 向けの `pasta_lua` の clippy が成功した。
- 7.1: `.kiro/steering/roadmap.md` に、`builder.rs`・`appearance.rs` を指す行が残る（216・234・271・324・422 行。うち 234・271・324 は、今の状態か今後の spec への案内）。設計のとおりこの spec では直さず、`/kiro-complete` の ROADMAP の更新で見直す。
- 7.3（この spec の対象外で見つけた物。`/kiro-complete` の棚卸で扱う）:
  - `crates/pasta_lua/tests/fixtures/legacy_shell/sakura_builder.lua` の 232 行目のコメントが、もう無い `line_breaker.rs` の `column_move` を指す。今は `tag.rs` の `column_move_of` である。
  - `.kiro/specs/novel-backlog-rollback/brief.md` の 86 行目が、`validate/config.rs` を 455 行と書いている。今は 581 行で、この spec の着手の時も 684 行だった。
- 残る確認: T8（Windows の x86・x64 のテスト。要件 6.4）は、`/kiro-complete` が PR の CI の成功を待って確かめる。
- 完了時の棚卸（2026-12-22）: その場で解決 2 件、申し送り 0 件、起票 0 件。
  - 完了時にその場で解決: `legacy_shell/sakura_builder.lua` のコメントを `tag.rs` の `column_move_of` に直した。
  - 完了時にその場で解決: `novel-backlog-rollback` の `brief.md` の行数を 581 行に直した。
- Internals Sync Gate（2026-12-22）: `talk-output.md`・`execution-model.md` は更新済み。`registry-search.md`・`loader.md`・`logging-encoding.md` は、対象のソースの変更がテストの移動だけなので更新不要。`gen-skill-refs.mjs --check` と `link-check.mjs` は成功。
