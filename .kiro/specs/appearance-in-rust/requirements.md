# Requirements Document

## Project Description (Input)
さくらスクリプトの組み立ての部品のうち、見た目の記録と復旧（`pasta/shiori/appearance.lua` 615 行）、アクターの装い（`actor_style.lua` 90 行）、タグの値の書き方（`tag.lua` 41 行）は Lua で書かれている。どれも状態を持たない、文字列と表の計算だけの部品だが、大きくなってきた。型の検査も Rust の単体テストも使えず、デバッガも無い。タグの切り出しは Rust の `SAKURA_TAG_PATTERN` と Lua の `appearance.tag_at`（写し）ほかの 4 か所にある。

2026-12-11 の discovery で決めた分担（静的な計算と組み立てが主で大きくなったロジックは Rust へ移し、コルーチンに関わる所と作者が差し替える口は Lua に残す）に従い、この 3 つの中身を既存の `@pasta_sakura_script` へ移す。Lua の 3 つのファイルは、同じ関数名と引数で Rust を呼ぶ薄い殻として残す。さくらスクリプトの出力は 1 バイトも変えず、いまある Lua のテストが殻を通してそのまま通ることを合否にする。組み立て 1 回の時間を測る小さな計測を作り、移す前と後の数字を記録に残す。

## Introduction

この spec は、さくらスクリプトの組み立てで使う 3 つの Lua の部品（見た目の記録と復旧の `pasta.shiori.appearance`、装いの `pasta.shiori.actor_style`、タグの値の書き方の `pasta.shiori.tag`）の中身を、既存の組み込みモジュール `@pasta_sakura_script` へ移す。3 つの Lua のファイルは、今と同じ関数名・引数・戻り値で移した先を呼ぶ殻として残る。

ゴーストの作者とプレイヤーから見える振る舞いは変わらない。SSP に届くさくらスクリプトは、移す前と 1 バイトも違わない。変わるのは pasta の開発者の側で、見た目の記録・装い・タグの読み書きを型の検査と Rust の単体テストで確かめられるようになり、タグの切り出しの規則が Rust の正規表現 1 つにまとまる。

合否は出力が変わらないことだけで決める。組み立ての時間の計測は、移す前と後の数字を残すためのもので、合否には使わない。

## Boundary Context

- **In scope**:
  - `pasta.shiori.appearance` の `new`・`observe`・`restore`・`write_all`・`tag_at` の中身を移す。
  - `pasta.shiori.actor_style` の `new`・`switch`・`through` の中身を移す。
  - `pasta.shiori.tag` の `arg`・`num`・`bang` の中身を移す。
  - Lua の `tag_at` の写しを消し、タグの切り出しを Rust の正規表現 1 つにする。
  - 3 つの Lua の殻、Rust の単体テスト、組み立ての時間の計測、適合テスト（`conformance_test.rs`）の整理、マニュアルの内部設計の章と `@pasta_sakura_script` の頁の書き直し、マニュアルから作るスキルの references の作り直し。
- **Out of scope**:
  - 組み立て本体の `pasta/shiori/sakura_builder.lua`（話者のまとめ・段落・選択肢・列の状態・`\e`）と、cue の描画の `pasta/shiori/cue_render.lua`。これらは後に続く `sakura-build-in-rust` が Rust へ移す。この spec は 2 つのファイルを書き換えない。
  - 場面の進行（コルーチン）、イベント、`REG`。
  - 着せ替えの復旧で出力が膨らむ件（roadmap のバックログ）。出力を変えることになるので、ここでは直さない。
  - 実行中にモジュールの表の関数を書き換えたとき、その書き換えが同じモジュールのほかの関数に効くこと（例: `TAG.arg` を書き換えると `TAG.bang` の出力が変わること）。3 つのモジュールは作者向けの頁に無く、この使い方は約束していない。作者が差し替える口は `scripts/` の同じ名前のファイルである（Requirement 2.5）。
  - タグの切り出しの規則のうち、pest の文法と VS Code の tmGrammar。どちらも今のまま残す。
  - 同じウェーブの `save-variable-defaults` と分けるため、組み込みモジュールの登録（`runtime/module_registry.rs`）への新しいモジュールの追加、`pasta/save.lua`・`loader/config/`・`pasta_check` の検査（`validate/`）、リリースの席（`release.yml`・`release.ps1`・`.claude/skills/release/`）、新しいクレートの依存の追加は行わない。
- **Adjacent expectations**:
  - 呼び手のうち、組み立ての `sakura_builder.lua`（`APPEARANCE.new`・`restore`・`observe`・`tag_at`、`STYLE.new`・`switch`・`through`）、巻き戻しの `pasta/checkpoint.lua`（`APPEARANCE.new`・`write_all`）、`pasta/cue.lua`・`pasta/shiori/act.lua`・`cue_render.lua`（`TAG.arg`・`num`・`bang`）は、書き換えずにそのまま動き続ける。
  - 見た目の記録の表（`STORE.appearance`）は、マウスのイベントの `pasta/shiori/event/mouse.lua` が `owners` を読み、巻き戻しの控えが `actors` を写して保存ファイルに書く。どちらも書き換えずに動き続ける。
  - 後に続く `sakura-build-in-rust` は、ここで移した部品を Rust のまま呼ぶ。
- **進め方の制約**: 特性化テストを先に置き、1 つ移すごとに確かめてコミットする小さな段で進め、どの段でも戻せるようにする。最初の段で計測を作り、移す前の数字を取る。

## Requirements

### Requirement 1: さくらスクリプトの出力を変えない

**Objective:** As a ゴーストの作者, I want 移した後もゴーストが SSP へ返すさくらスクリプトが移す前と同じであること, so that 辞書もスクリプトも直さずに新しい版の pasta.dll へ上げられる。

#### Acceptance Criteria

1. When 同じ辞書・同じ `pasta.toml`・同じ入力のイベントでさくらスクリプトを組み立てたとき, the pasta ランタイム shall 移す前と 1 バイトも違わない文字列を返す。
2. When 話者が替わって見た目を復旧するとき, the pasta ランタイム shall 移す前と同じサーフェスのタグと着せ替えのタグを、同じ順で出す。
3. When 装いのあるアクターの台詞に引数の無い `\c`・`\x` が入っているとき, the pasta ランタイム shall 移す前と同じ位置に装いを出し直す。
4. When 巻き戻しで戻る画面の表情と着せ替えを書くとき, the pasta ランタイム shall 移す前と同じタグ列を出す。
5. When 選択肢・音・位置などのタグの値を書くとき, the pasta ランタイム shall 移す前と同じエスケープと引用で書く。
6. The pasta ランタイム shall いまある Lua のテスト（`appearance_test.lua`・`actor_style_test.lua`・`store_appearance_test.lua`・`sakura_builder_test.lua`・`talk_output_characterization_test.lua`・`cue_render_test.lua` ほか）と、`SHIORI.request` を通す E2E のテストを、テストの期待を変えずに通す。Rust のテストの準備にある `@pasta_sakura_script` のスタブ（`tests/common/mod.rs`・`event_handler_test.rs`・`conformance_test.rs`）を殻が動くように直すのは、期待を変えることに当たらない。
7. When 作者が Lua で組んださくらスクリプトに UTF-8 でないバイト列が入っているとき, the pasta ランタイム shall 移す前と 1 バイトも違わない文字列を返す。
8. When 作者のテストが `lua_test.mocks` で `@pasta_sakura_script` を替え玉に入れ替えてから組み立てを読み込んで呼んだとき, the 殻と組み立て shall エラーを出さずに、移す前と同じ結果を返す。

### Requirement 2: Lua の殻の関数名と呼び方を変えない

**Objective:** As a ゴーストの作者, I want 3 つの Lua のモジュールが今と同じ名前・同じ引数・同じ戻り値で使えること, so that `scripts/` で差し替えた自分の版や、自分のスクリプトからの呼び出しがそのまま動く。

#### Acceptance Criteria

1. The `pasta.shiori.appearance` module shall `new`・`observe`・`restore`・`write_all`・`tag_at` の 5 つの関数を、今と同じ引数の並びと戻り値の形で持つ。
2. The `pasta.shiori.actor_style` module shall `new`・`switch`・`through` の 3 つの関数を、今と同じ引数の並びと戻り値の形で持つ。
3. The `pasta.shiori.tag` module shall `arg`・`num`・`bang` の 3 つの関数を、今と同じ引数の並びと戻り値の形で持つ。
4. When `APPEARANCE.tag_at(s, i)` を呼んだとき, the `pasta.shiori.appearance` module shall 今と同じ 4 つの値（タグ名・角括弧の中身・単位の直後の位置・囲みの中身）を、今と同じ位置の数え方（1 始まり・バイト単位）で返す。
5. When 作者が `scripts/` に同じ名前のファイル（移す前の Lua の中身のままの版を含む）を置いたとき, the pasta ランタイム shall 作者のファイルを読み込み、組み立てと巻き戻しはその版の関数を同じ呼び方で呼ぶ。
6. When 組み立て・巻き戻し・ト書き・アクションの各呼び手が殻の関数を呼んだとき, the pasta ランタイム shall 呼び手のファイルを書き換えずに、移す前と同じ結果を返す。

### Requirement 3: 見た目の記録の表の形を変えない

**Objective:** As a ゴーストの作者, I want 見た目の記録の表（`STORE.appearance`）と装いの状態の表の形がそのままであること, so that 表を読む自分のスクリプトや、前の版で書いた保存ファイルが動き続ける。

#### Acceptance Criteria

1. When `observe`・`restore`・`switch`・`through` が記録の表を更新するとき, the Lua の殻 shall 渡された表そのものをその場で書き換え、別の表に置き換えない。
2. The Lua の殻 shall 記録の表のキーと値の形（`actors`・`spots`・`owners`・`last_spots`・`detached`、アクターごと・スポットごとの `surface`・`binds`・`order`、スポットの番号が数のキーであること、サーフェスの ID が文字列であること、`false` と値が無いことの区別）を、移す前と同じに保つ。
3. The Lua の殻 shall 装いの状態の表のキーと値の形（`used`・`styled`・`any`）を、移す前と同じに保つ。
4. When `APPEARANCE.new()`・`STYLE.new()` を呼んだとき, the Lua の殻 shall 移す前と同じ形の空の表を返す。
5. When 移す前の版で書いた巻き戻しの控え（`looks`）を保存ファイルから読み戻したとき, the pasta ランタイム shall その控えから移す前と同じタグ列を書く。
6. While 記録の表が `STORE.appearance` に置かれているとき, the pasta ランタイム shall マウスのイベントが読む `owners` を、移す前と同じ時点で同じ値に更新する。

### Requirement 4: 見た目の記録と復旧

**Objective:** As a pasta の開発者, I want 見た目の記録（`observe`）・復旧（`restore`）・全部書き（`write_all`）が Rust にあり、Rust の単体テストで確かめられること, so that 615 行のロジックを型の検査と単体テストで守れる。

#### Acceptance Criteria

1. The Rust の単体テスト shall 記録・復旧・全部書きの振る舞い（話者・スポットごとのサーフェス、着せ替えの付け外し、スコープの切り替えで記録を止めること、同じアクターが続くときに復旧しないこと、先頭のタグ列にある明示の指定を優先すること）を確かめる。
2. When アクターの指定の無い生のさくらスクリプトを記録するとき, the pasta ランタイム shall 移す前と同じ規則で記録の表を更新する。
3. When `write_all` を呼んだとき, the pasta ランタイム shall 記録の表を変えずにタグ列だけを返す。

### Requirement 5: 装いの切り替えと出し直し

**Objective:** As a pasta の開発者, I want 装いの切り替え（`switch`）と出し直し（`through`）が Rust にあり、Rust の単体テストで確かめられること, so that 装いの規則をタグの読み取りと同じ場所で守れる。

#### Acceptance Criteria

1. The Rust の単体テスト shall 装いの振る舞い（`actor.font` が空でない文字列のときだけ装いを出すこと、同じスポットで 2 回目からは `\f[default]` を前に置くこと、装いの無いアクターへ替わったときに戻すこと、引数の無い `\c`・`\x` の直後に出し直すこと、装いが 1 度も出ていなければ文字列をそのまま返すこと）を確かめる。

### Requirement 6: タグの値の書き方とタグの読み取り

**Objective:** As a pasta の開発者, I want タグの値の書き方とタグの読み取りが Rust にあり、タグの切り出しの規則が Rust の正規表現 1 つにまとまること, so that 規則の写しを見張らずに済む。

#### Acceptance Criteria

1. The pasta ランタイム shall タグの読み取りに、台詞の変換が使う正規表現（`SAKURA_TAG_PATTERN`）と同じ規則を使う。
2. The pasta ランタイム shall Lua で書いたタグの切り出しの写しを持たない。写しはこの spec で消す。組み立ての 6 か所は殻の `tag_at` を呼び続ける。
3. When `TAG.num` に整数の値・整数でない値・`-0`・無限大・非数を渡したとき, the pasta ランタイム shall 移す前と同じ文字列を返す。
4. When `TAG.arg` に `\`・`%`・`]`・`,`・`"` を含む文字列を渡したとき, the pasta ランタイム shall 移す前と同じエスケープと引用をした文字列を返す。
5. When タグの読み取りが閉じない角括弧・閉じない囲み・末尾の `\`・エスケープ（`\\`・`\%`）に出会ったとき, the pasta ランタイム shall 移す前と同じ値と次の位置を返す。
6. The 適合テスト shall Lua の写しとの照合をやめ、Rust の正規表現と pest の文法・tmGrammar との照合を今のまま続ける。

### Requirement 7: 場面の中から呼んでも止まらない

**Objective:** As a ゴーストの作者, I want シーンの中の組み立てや巻き戻しから殻を呼んでも、今と同じに動くこと, so that 移したことでシーンの進行がエラーにならない。

#### Acceptance Criteria

1. When シーンのコルーチンの中から殻の関数を呼んだとき, the pasta ランタイム shall エラーを出さずに結果を返す。
2. The pasta ランタイム shall 殻の関数の処理の中で、作者のシーンや作者が登録した関数を呼ばない。
3. If 殻の関数に移す前の Lua の版でもエラーになる型の引数（例: `observe` の `text` に文字列でない値）を渡したとき, then the pasta ランタイム shall Lua のエラーを出す。エラーの文言は移す前と同じでなくてよい。

### Requirement 8: 足した関数の公開の範囲

**Objective:** As a ゴーストの作者, I want `@pasta_sakura_script` に足した関数が、使ってよい物かどうかがマニュアルで分かること, so that 版が上がって変わるかもしれない関数に頼らずに済む。

#### Acceptance Criteria

1. The pasta ランタイム shall 見た目の記録と復旧、装いの切り替えと出し直し、タグの値の書き方とタグの読み取りの計算を、既存の組み込みモジュール `@pasta_sakura_script` に足した関数で行い、新しい組み込みモジュールを作らない。
2. The pasta ランタイム shall 既存の `talk_to_script`・`break_lines` と、`_VERSION`・`_DESCRIPTION` の値と振る舞いを変えない。
3. The `@pasta_sakura_script` の頁 shall 足した関数が殻のための内部用であり、作者は `pasta.shiori.appearance`・`actor_style`・`tag` を使うことを書き、足した関数の名前と引数は書かない。

### Requirement 9: 組み立ての時間の計測

**Objective:** As a pasta の開発者, I want 組み立て 1 回の時間を測る小さな計測があり、移す前と後の数字が記録に残ること, so that 移したことで速くなったか遅くなったかを数字で話せる。

#### Acceptance Criteria

1. The 計測 shall 代表の入力（話者の切り替え・見た目の復旧・装い・タグを含む台詞）でさくらスクリプトを組み立てる時間を測り、1 回あたりの時間を出力する。
2. The 計測 shall 標準ライブラリの時計で測り、新しい依存を足さない。
3. The 計測 shall 測った時間で合否を決めず、時間がどうであってもテストを落とさない。
4. When 最初の段で計測を作ったとき, the 開発者 shall 移す前の数字を、この spec の `research.md` の「計測」の節に、release の x86 と x64 の両方について、機械と入力と並べて記録する。
5. When 移し終えたとき, the 開発者 shall 同じ機械・同じ入力・同じビルドで測った移した後の数字を、`research.md` の「計測」の節に移す前の数字と並べて記録する。

### Requirement 10: テストを x86 でも省かない

**Objective:** As a pasta の開発者, I want 足した Rust の単体テストと計測が x86 と x64 の両方で走ること, so that 本番の x86 の pasta.dll で出力が変わらないことを確かめられる。

#### Acceptance Criteria

1. The Rust の単体テスト shall x86 と x64 の両方のビルドで走る。
2. Where ポインタの幅で期待が違う値があるとき, the Rust の単体テスト shall テストを省かず、x86 と x64 の期待を分けて両方で確かめる。

### Requirement 11: マニュアルの書き直し

**Objective:** As a pasta の開発者, I want マニュアルの内部設計の章と `@pasta_sakura_script` の頁が、移した後の置き場を書いていること, so that マニュアルを読んで実装を探したとき、無い Lua のロジックを探さずに済む。

#### Acceptance Criteria

1. The マニュアルの内部設計の章（`book/src/internals/talk-output.md` ほか） shall 3 つの Lua のモジュールを殻と書き、計算が `@pasta_sakura_script` にあることを書く。
2. The マニュアルの内部設計の章 shall Lua の `tag_at` が Rust の正規表現の写しであるという記述を消し、タグの読み取りが Rust の正規表現 1 つであることを書く。
3. The `@pasta_sakura_script` の頁 shall Requirement 8.3 のとおり、足した関数を内部用と書く。
4. When マニュアルを書き直したとき, the 開発者 shall マニュアルから作るスキルの references を作り直し、書き直した内容と食い違わないようにする。

## 決めたこと（2026-12-18 の要件のディスカッション）

全議題を推奨案で確定した。

1. 足した関数は内部用とする（Requirement 8.3・11.3）。次の spec で形を変える余地を残し、作者の入口は Lua の殻のままにする。
2. Lua の `tag_at` の写しはこの spec で消す（Requirement 6.2）。組み立ての 6 か所が読むのは作者の短いテキストだけで、長い出力を読む `observe`・`through` は 1 回の呼び出しで Rust へ渡る。
3. 計測の数字は `research.md` の「計測」の節に、release の x86 と x64 で残す（Requirement 9.4・9.5）。debug の数字は残さない。
4. 型の違う引数は、エラーになるかどうかだけを揃え、文言は揃えない（Requirement 7.3）。
5. 作者の差し替えで守るのは `scripts/` のファイルだけとし、実行中に表の関数を書き換える使い方は約束しない（Boundary Context）。
6. 作者のテストで `lua_test.mocks` を使っても殻と組み立てが動くことを要件に足す（Requirement 1.8）。直し方は設計で決める。
