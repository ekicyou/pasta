# Requirements Document

## Project Description (Input)
さくらスクリプトの組み立ての部品のうち、見た目の記録と復旧（`pasta/shiori/appearance.lua` 615 行）、アクターの装い（`actor_style.lua` 90 行）、タグの値の書き方（`tag.lua` 41 行）は Lua で書かれている。どれも状態を持たない、文字列と表の計算だけの部品だが、大きくなってきた。型の検査も Rust の単体テストも使えず、デバッガも無い。タグの切り出しは Rust の `SAKURA_TAG_PATTERN` と Lua の `appearance.tag_at`（写し）ほかの 4 か所にある。

2026-12-11 の discovery で決めた分担（静的な計算と組み立てが主で大きくなったロジックは Rust へ移し、コルーチンに関わる所と作者が差し替える口は Lua に残す）に従い、この 3 つの中身を既存の `@pasta_sakura_script` へ移す。Lua の 3 つのファイルは、同じ関数名と引数で Rust を呼ぶ薄い殻として残す。さくらスクリプトの出力は 1 バイトも変えず、いまある Lua のテストが殻を通してそのまま通ることを合否にする。組み立て 1 回の時間を測る小さな計測を作り、移す前と後の数字を記録に残す。

（2026-12-18 に足した入力）3 つの部品だけを移したところ、組み立て 1 回の時間は release の x86 で 180.3 µs から 227.1 µs（26% 遅い）、x64 で 161.7 µs から 166.8 µs（3% 遅い）になった。組み立て本体の `pasta/shiori/sakura_builder.lua`（966 行）が Lua に残り、タグの単位ごとに Lua と Rust を行き来するためと見ている。開発者は次の 2 つを決めた。1 つ目は、組み立て本体もこの spec で Rust へ移すこと（「この spec でビルダーごと Rust に移して」「sakura_builder.lua そのものが rust に消えるくらいの勢いでやらないとダメ」）。別の spec だった `sakura-build-in-rust` の範囲・制約・申し送りは、すべてこの spec に入れる。2 つ目は、移す前の 2 倍の速さを最低の目標にすること（「最低目標でも倍速です。そこまでいかないと rust である意味が無い」）。

## Introduction

この spec は、さくらスクリプトの組み立てを Lua から Rust へ移す。移すのは次の 2 つである。

- 組み立てで使う 3 つの部品（見た目の記録と復旧の `pasta.shiori.appearance`、装いの `pasta.shiori.actor_style`、タグの値の書き方の `pasta.shiori.tag`）。移し終えている（tasks の 1.1〜7.1）。
- 組み立て本体の `pasta.shiori.sakura_builder`（話者の切り替え・段落・選択肢・行末・列の状態・待ちと改行の判定・`\e`）と、その前に行う話者のまとめ（`pasta/act.lua` の `group_by_actor`・`merge_consecutive_talks`・`close_parallel`）。cue のトークンを文字列にする描画（`pasta.shiori.cue_render`）のうち、pasta が持つ命令ごとの形も移す。2026-12-18 に範囲へ足した。

移す先は既存の組み込みモジュール `@pasta_sakura_script` である。Lua のファイルは、今と同じ関数名・引数・戻り値で移した先を呼ぶ殻として残る。`sakura_builder.lua` に残すのは、`BUILDER.build`・`BUILDER.speaks`・`BUILDER.last_choice_timeout` の名前で Rust を呼ぶ行だけで、計算は残さない。

組み立ては丸ごと Rust で行う。組み立て 1 回につき Lua は Rust を 1 回だけ呼び、その 1 回の中で Rust は Lua の関数を呼ばない（Requirement 18）。例外は 1 つだけで、作者が `CUE.define_format` で定義した描画の関数である。作者のコードは Lua で書かれているので、Rust へ移せない。

ゴーストの作者とプレイヤーから見える振る舞いは変わらない。SSP に届くさくらスクリプトは、移す前と 1 バイトも違わない。変わるのは 2 つである。pasta の開発者は、組み立ての全部を型の検査と Rust の単体テストで確かめられるようになり、タグの切り出し・列の計算・字を表示するかの判定がそれぞれ Rust の 1 か所にまとまる。プレイヤーの側では、組み立て 1 回の時間が移す前の半分以下になる。

合否は 2 つで決める。1 つ目は、出力が移す前と 1 バイトも違わないこと。2 つ目は、組み立て 1 回の時間が、移す前（release の x86 で 180.3 µs、x64 で 161.7 µs）の半分以下（x86 で 90 µs 以下、x64 で 81 µs 以下）になること。時間の合否は、開発者が測って `research.md` に書いた数字で決める。計測のテストは、雑音で落ちないよう、時間では落とさない（Requirement 9）。

## Boundary Context

- **In scope**:
  - `pasta.shiori.appearance` の `new`・`observe`・`restore`・`write_all`・`tag_at` の中身を移す。
  - `pasta.shiori.actor_style` の `new`・`switch`・`through` の中身を移す。
  - `pasta.shiori.tag` の `arg`・`num`・`bang` の中身を移す。
  - Lua の `tag_at` の写しを消し、タグの切り出しを Rust の正規表現 1 つにする。
  - 組み立て本体 `pasta.shiori.sakura_builder` の計算を全部移す。`BUILDER.build` の繰り返し（話者の切り替えの `\p[N]`・見た目の復旧・装い、段落と選択肢の区切り、行末の判定、待ちと改行の判定、列の状態、cue の差し込み、`\e`）、`BUILDER.speaks`、`BUILDER.last_choice_timeout`、テスト用の `BUILDER._internal` の 9 つの関数（`next_column`・`first_column`・`column_move`・`tracking_buffer`・`join_cue_talks`・`line_newline_tag`・`read_unit`・`find_line_ends`・`join_lines`）が当たる。
  - 話者のまとめ（`pasta/act.lua` の `group_by_actor`・`merge_consecutive_talks`・`close_parallel`）の計算を移す。
  - 列の計算（Lua の `next_column`・`first_column`・`column_move` と Rust の `ColumnMove`・`column_move`）と、字を表示するかの判定（Lua の `read_unit` と Rust の `Token::shows_text`）を、それぞれ Rust の 1 か所にする。
  - cue のトークンを文字列にする描画（`pasta.shiori.cue_render` の `CUE_RENDER.new`・`render` と、pasta が持つ命令ごとの形）を移す。描画が読む cue の状態とベースウェアの種別は、組み立ての 1 回の呼び出しで値として Rust へ渡すか、Rust が持つ。作者が `CUE.define_format` で定義した関数だけは、Rust の組み立てから呼び返す。
  - `sakura_builder.lua` の殻（`BUILDER.build`・`BUILDER.speaks`・`BUILDER.last_choice_timeout`）と、`cue_render.lua` の殻（`CUE_RENDER.new`・`CUE_RENDER.render`）。`BUILDER._internal` を呼ぶ Lua のテスト（`sakura_builder_test.lua`・`cue_builder_test.lua`・`line_end_wait_test.lua`・`line_newlines_test.lua` の該当の箇所）を Rust の単体テストへ移す。
  - Lua の殻、Rust の単体テスト、組み立ての時間の計測と 2 倍の目標の確かめ、適合テスト（`conformance_test.rs`）の整理、マニュアルの内部設計の章と `@pasta_sakura_script` の頁の書き直し、マニュアルから作るスキルの references の作り直し。
- **Out of scope**:
  - 場面の進行（コルーチン。`event`・`scene`・`play`・`play_frame`・`checkpoint`・`pillar`・`callback`）、イベント、`REG` と既定のハンドラ。組み立ての前後にある `PILLAR.settle`・`FRAME.open`・`CUE.finish_built` も Lua に残す。
  - `res.lua`・`stop.lua`・`clock.lua`・`slot_vars.lua` などの小さな部品。
  - cue の定義と状態の持ち方（`pasta/cue.lua` の `CUE.def`・`CUE.define_format`、`pasta/cue_state.lua` の保存と確定、`pasta/baseware.lua` の判定）。組み立ての前後に Lua が行う処理なので、Lua に残す。
  - 字の無い `\p` の行き来（`\p[1]\![set,scaling,100]\p[0]\p[1]\![set,alpha,100]\p[0]`）をまとめる変更。出力が変わり、1 バイトも変えない合否と両立しないので、この spec では直さない。`novel_checkpoint_e2e_test.rs` の期待も変えない。
  - 組み立ての出力の形を変える仕事（`scene-anchor-link` のアンカー、`novel-areka-output` の areka だけの出力、`novel-backlog-rollback` の目印）。この spec の後に、Rust の組み立ての上で作る。
  - 着せ替えの復旧で出力が膨らむ件（roadmap のバックログ）。出力を変えることになるので、ここでは直さない。
  - 実行中にモジュールの表の関数を書き換えたとき、その書き換えが同じモジュールのほかの関数や組み立てに効くこと（例: `TAG.arg` を書き換えると `TAG.bang` の出力が変わること）。殻のモジュールは作者向けの頁に無く、この使い方は約束していない。作者が差し替える口は `scripts/` の同じ名前のファイルと、`CUE.define_format` である（Requirement 2.5・13.4・16.2）。
  - `scripts/` に置いた `appearance.lua`・`actor_style.lua`・`tag.lua`・`cue_render.lua` が、Rust の組み立ての中の計算に効くこと。組み立ては Rust の中の計算を直接使う。組み立てを差し替える口は `scripts/` の `sakura_builder.lua` にする（Requirement 2.5・13.4・16.7）。
  - タグの切り出しの規則のうち、pest の文法と VS Code の tmGrammar。どちらも今のまま残す。
  - 同じウェーブの `save-variable-defaults` と分けるため、組み込みモジュールの登録（`runtime/module_registry.rs`）への新しいモジュールの追加、`pasta/save.lua`・`loader/config/`・`pasta_check` の検査（`validate/`）、リリースの席（`release.yml`・`release.ps1`・`.claude/skills/release/`）、新しいクレートの依存の追加は行わない。
- **Adjacent expectations**:
  - 3 つの部品の殻の呼び手のうち、巻き戻しの `pasta/checkpoint.lua`（`APPEARANCE.new`・`write_all`）、`pasta/cue.lua`・`pasta/shiori/act.lua`（`TAG.arg`・`num`・`bang`）は、書き換えずにそのまま動き続ける。組み立ては Rust へ移るので、殻を通さずに Rust の中の計算を使う。
  - 組み立ての殻の呼び手は `pasta/shiori/act.lua`（`BUILDER.build`・`speaks`・`last_choice_timeout`）である。同じ名前と引数で呼び続ける。
  - まとめたトークンの表は、組み立ての前後に Lua が読み書きする。`pasta/play_frame.lua` がパラレルの区間を外して `t.tokens` を書き換え、`pasta/shiori/act.lua` が出し直しのために表を取っておき、割り込みの差し替えと選択肢の読み出しにも使う。選択肢のトークンには Lua の値の表（`var`）が付く。これらは今の形のまま動き続ける。
  - 組み立ての後に `pasta/shiori/act.lua` が読む cue の文脈の表（`config.cue` の `cue_only`・`cue_seen`・`emitted`・`pending`）と、アクターごとのスポットの表（`STORE.actor_spots`）は、今と同じ時点で同じ値になる。
  - 見た目の記録の表（`STORE.appearance`）は、マウスのイベントの `pasta/shiori/event/mouse.lua` が `owners` を読み、巻き戻しの控えが `actors` を写して保存ファイルに書く。どちらも書き換えずに動き続ける。
  - 後に続く `scene-anchor-link`・`novel-areka-output`・`novel-backlog-rollback` は、ここで移した Rust の組み立ての上で作る。
- **進め方の制約**: 特性化テストを先に置き、1 つ移すごとに確かめてコミットする小さな段で進め、どの段でも戻せるようにする。最初の段で計測を作り、移す前の数字を取る（取り終えている）。Rust の関数の下で Lua のコードが yield すると C の境目を越えてエラーになるので、Rust から呼び返す作者の描画の関数は yield しない。この spec の規模は 1 つの spec の上限（30 タスク）を超えても分けない。

## Requirements

### Requirement 1: さくらスクリプトの出力を変えない

**Objective:** As a ゴーストの作者, I want 移した後もゴーストが SSP へ返すさくらスクリプトが移す前と同じであること, so that 辞書もスクリプトも直さずに新しい版の pasta.dll へ上げられる。

#### Acceptance Criteria

1. When 同じ辞書・同じ `pasta.toml`・同じ入力のイベントでさくらスクリプトを組み立てたとき, the pasta ランタイム shall 移す前と 1 バイトも違わない文字列を返す。
2. When 話者が替わって見た目を復旧するとき, the pasta ランタイム shall 移す前と同じサーフェスのタグと着せ替えのタグを、同じ順で出す。
3. When 装いのあるアクターの台詞に引数の無い `\c`・`\x` が入っているとき, the pasta ランタイム shall 移す前と同じ位置に装いを出し直す。
4. When 巻き戻しで戻る画面の表情と着せ替えを書くとき, the pasta ランタイム shall 移す前と同じタグ列を出す。
5. When 選択肢・音・位置などのタグの値を書くとき, the pasta ランタイム shall 移す前と同じエスケープと引用で書く。
6. The pasta ランタイム shall いまある Lua のテスト（`appearance_test.lua`・`actor_style_test.lua`・`store_appearance_test.lua`・`sakura_builder_test.lua`・`talk_output_characterization_test.lua`・`cue_render_test.lua` ほか）と、`SHIORI.request` を通す E2E のテストを、テストの期待を変えずに通す。Rust のテストの準備にある `@pasta_sakura_script` のスタブ（`tests/common/mod.rs`・`event_handler_test.rs`・`conformance_test.rs`）を殻が動くように直すのは、期待を変えることに当たらない。`BUILDER._internal` を呼ぶテストを、同じ入力と同じ期待のまま Rust の単体テストへ移すことも、期待を変えることに当たらない（Requirement 17.2）。
7. When 作者が Lua で組んださくらスクリプトに UTF-8 でないバイト列が入っているとき, the pasta ランタイム shall 移す前と 1 バイトも違わない文字列を返す。
8. When 作者のテストが `lua_test.mocks` で `@pasta_sakura_script` を替え玉に入れ替えてから組み立てを読み込んで呼んだとき, the 殻と組み立て shall エラーを出さずに、移す前と同じ結果を返す。

### Requirement 2: Lua の殻の関数名と呼び方を変えない

**Objective:** As a ゴーストの作者, I want 3 つの Lua のモジュールが今と同じ名前・同じ引数・同じ戻り値で使えること, so that `scripts/` で差し替えた自分の版や、自分のスクリプトからの呼び出しがそのまま動く。

#### Acceptance Criteria

1. The `pasta.shiori.appearance` module shall `new`・`observe`・`restore`・`write_all`・`tag_at` の 5 つの関数を、今と同じ引数の並びと戻り値の形で持つ。
2. The `pasta.shiori.actor_style` module shall `new`・`switch`・`through` の 3 つの関数を、今と同じ引数の並びと戻り値の形で持つ。
3. The `pasta.shiori.tag` module shall `arg`・`num`・`bang` の 3 つの関数を、今と同じ引数の並びと戻り値の形で持つ。
4. When `APPEARANCE.tag_at(s, i)` を呼んだとき, the `pasta.shiori.appearance` module shall 今と同じ 4 つの値（タグ名・角括弧の中身・単位の直後の位置・囲みの中身）を、今と同じ位置の数え方（1 始まり・バイト単位）で返す。
5. When 作者が `scripts/` に同じ名前のファイル（移す前の Lua の中身のままの版を含む）を置いたとき, the pasta ランタイム shall 作者のファイルを読み込み、巻き戻し・ト書き・アクションと作者のスクリプトはその版の関数を同じ呼び方で呼ぶ。Rust の組み立ては Rust の中の計算を直接使い、この 3 つのファイルの差し替えを見ない。組み立てを差し替える口は Requirement 13.4 の `sakura_builder.lua` である。
6. When 巻き戻し・ト書き・アクションの各呼び手が殻の関数を呼んだとき, the pasta ランタイム shall 呼び手のファイルを書き換えずに、移す前と同じ結果を返す。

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
2. The pasta ランタイム shall Lua で書いたタグの切り出しの写しを持たない。写しはこの spec で消す。組み立ては Rust の中でタグを読み、タグの単位ごとに Lua から Rust を呼ばない（Requirement 12.3）。
3. When `TAG.num` に整数の値・整数でない値・`-0`・無限大・非数を渡したとき, the pasta ランタイム shall 移す前と同じ文字列を返す。
4. When `TAG.arg` に `\`・`%`・`]`・`,`・`"` を含む文字列を渡したとき, the pasta ランタイム shall 移す前と同じエスケープと引用をした文字列を返す。
5. When タグの読み取りが閉じない角括弧・閉じない囲み・末尾の `\`・エスケープ（`\\`・`\%`）に出会ったとき, the pasta ランタイム shall 移す前と同じ値と次の位置を返す。
6. The 適合テスト shall Lua の写しとの照合をやめ、Rust の正規表現と pest の文法・tmGrammar との照合を今のまま続ける。

### Requirement 7: 場面の中から呼んでも止まらない

**Objective:** As a ゴーストの作者, I want シーンの中の組み立てや巻き戻しから殻を呼んでも、今と同じに動くこと, so that 移したことでシーンの進行がエラーにならない。

#### Acceptance Criteria

1. When シーンのコルーチンの中から殻の関数を呼んだとき, the pasta ランタイム shall エラーを出さずに結果を返す。
2. The pasta ランタイム shall 3 つの部品の殻の関数の処理の中で、作者のシーンや作者が登録した関数を呼ばない。組み立ての殻が呼び返す cue の描画は Requirement 16 で決める。
3. If 殻の関数に移す前の Lua の版でもエラーになる型の引数（例: `observe` の `text` に文字列でない値）を渡したとき, then the pasta ランタイム shall Lua のエラーを出す。エラーの文言は移す前と同じでなくてよい。

### Requirement 8: 足した関数の公開の範囲

**Objective:** As a ゴーストの作者, I want `@pasta_sakura_script` に足した関数が、使ってよい物かどうかがマニュアルで分かること, so that 版が上がって変わるかもしれない関数に頼らずに済む。

#### Acceptance Criteria

1. The pasta ランタイム shall 見た目の記録と復旧、装いの切り替えと出し直し、タグの値の書き方とタグの読み取り、組み立て本体、話者のまとめの計算を、既存の組み込みモジュール `@pasta_sakura_script` に足した関数で行い、新しい組み込みモジュールを作らない。
2. The pasta ランタイム shall 既存の `talk_to_script`・`break_lines` と、`_VERSION`・`_DESCRIPTION` の値と振る舞いを変えない。
3. The `@pasta_sakura_script` の頁 shall 足した関数が殻のための内部用であり、作者は `pasta.shiori.appearance`・`actor_style`・`tag` を使うことを書き、足した関数の名前と引数は書かない。組み立てと話者のまとめのために足した関数も同じに扱う。

### Requirement 9: 組み立ての時間の計測と 2 倍の目標

**Objective:** As a pasta の開発者, I want 組み立て 1 回の時間が移す前の半分以下になったことを、同じ計測の数字で確かめられること, so that Rust へ移した値打ちを数字で示せて、遅くなった版を出さずに済む。

#### Acceptance Criteria

1. The 計測 shall 代表の入力（話者の切り替え・見た目の復旧・装い・タグを含む台詞）でさくらスクリプトを組み立てる時間を測り、1 回あたりの時間を出力する。
2. The 計測 shall 標準ライブラリの時計で測り、新しい依存を足さない。
3. The 計測 shall 測った時間でテストを落とさない。雑音で `cargo test` が落ちないようにするためで、2 倍の目標の合否は 9.6〜9.8 のとおり開発者が測った数字で決める。
4. When 最初の段で計測を作ったとき, the 開発者 shall 移す前の数字を、この spec の `research.md` の「計測」の節に、release の x86 と x64 の両方について、機械と入力と並べて記録する（記録済み: x86 180.3 µs、x64 161.7 µs）。
5. When 移し終えたとき, the 開発者 shall 同じ機械・同じ入力・同じビルドで測った移した後の数字を、`research.md` の「計測」の節に移す前の数字と並べて記録する。
6. When 組み立て本体を移し終えたとき, the 組み立て shall 同じ計測（`crates/pasta_lua/tests/sakura_build_speed_test.rs`）・同じ入力・同じ機械で、release の x86 で 1 回あたり 90 µs 以下、release の x64 で 1 回あたり 81 µs 以下になる。x86 と x64 の両方で満たす。
7. The 開発者 shall 9.6 の判定に、計測を x86 と x64 でそれぞれ 3 回走らせた中央の値を使い、3 回の数字をすべて `research.md` の「計測」の節に書く。計測は 1 回の実行の中で 3 回測った最短を出すので、中央の値はその 3 つの最短の中央である。
8. If 9.6 の数字に x86 か x64 のどちらかで届かないとき, then the 開発者 shall この spec を完了にせず、足りない分を `research.md` に書いて、続けて速くするか spec を取り下げるかを決める。
9. The 開発者 shall 計測の入力（計測のファイルのトークン列と繰り返しの回数）を、移す前の数字を取った時から変えない。機械が替わったときは、移す前のコミット（`917099e3`）を同じ機械で測り直し、その数字の半分を目標にする。
10. The `research.md` の「計測」の節 shall 3 つの部品だけを移した時点の数字（x86 227.1 µs、x64 166.8 µs）を、途中の記録として残す。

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
5. The マニュアルの内部設計の章（`talk-output.md`・`internal-modules.md`・`execution-model.md`・`shiori.md`・`index.md` のうち `sakura_builder` に触れる所） shall `pasta.shiori.sakura_builder` を殻と書き、組み立て本体と話者のまとめが Rust にあることを書く。
6. The マニュアルの内部設計の章 shall 列の計算と字を表示するかの判定を Lua と Rust の約束で揃えているという記述を消し、それぞれ Rust の 1 か所であることを書く。
7. The マニュアルの内部設計の章 shall cue の描画が Rust にあること、組み立ての中で Rust が呼ぶ Lua の関数は作者が `CUE.define_format` で定義した関数だけであること、その関数の中で yield できないことを書く。

### Requirement 12: 組み立て本体を Rust に置く

**Objective:** As a pasta の開発者, I want さくらスクリプトの組み立ての計算が全部 Rust にあり、`sakura_builder.lua` に計算が残らないこと, so that 966 行のロジックを型の検査と単体テストで守れて、Lua と Rust の行き来で遅くならない。

#### Acceptance Criteria

1. The pasta ランタイム shall 組み立ての計算（話者の切り替えの `\p[N]`・見た目の復旧・装い、段落と選択肢の区切り、行末の判定、待ちと改行の判定、列の状態、cue の差し込み、`\e`）を Rust で行う。
2. The `pasta/shiori/sakura_builder.lua` shall 殻の関数（Requirement 13.1）が Rust を呼ぶ行のほかに、組み立ての計算を持たない。
3. When `BUILDER.build` を 1 回呼んだとき, the 殻 shall Rust の組み立てを 1 回だけ呼び、Rust が返した文字列を Lua で読み直さない（Requirement 18）。
4. When 台詞のトークンを組み立てるとき, the pasta ランタイム shall ウェイトの挿入・budoux の改行・見た目の記録・装いの出し直し・cue の描画を、Lua へ戻らずに Rust の中で続けて行う。
5. The pasta ランタイム shall 既存の `talk_to_script`・`break_lines` を、今と同じ引数と戻り値で Lua から呼べるままにする（Requirement 8.2）。
6. If 組み立てに渡したトークン列に、移す前の Lua の版でエラーになる形（例: トークンが表でない）があるとき, then the pasta ランタイム shall Lua のエラーを出す。エラーの文言は移す前と同じでなくてよい。
7. If 組み立てに渡したトークン列に、移す前の Lua の版が失敗の表記やログを出して続ける形（例: 種別の分からないトークン・スポットの無いアクターの cue）があるとき, then the pasta ランタイム shall 移す前と同じ文字列を返し、同じ水準のログを出す。失敗の表記とログは Rust が作り、Lua の関数を呼ばない。

### Requirement 13: 組み立ての殻の名前と呼び方を変えない

**Objective:** As a ゴーストの作者, I want `pasta.shiori.sakura_builder` が今と同じ名前・同じ引数・同じ戻り値で使えること, so that `scripts/` で差し替えた自分の版や、組み立てを呼ぶランタイムの Lua がそのまま動く。

#### Acceptance Criteria

1. The `pasta.shiori.sakura_builder` module shall `build`・`speaks`・`last_choice_timeout` の 3 つの関数を、今と同じ引数の並びと戻り値の形で持つ。
2. When `BUILDER.build(grouped_tokens, config, actor_spots, appearance)` を呼んだとき, the 殻 shall 渡されたスポットの表・見た目の記録の表・cue の文脈の表（`config.cue`）をその場で書き換え、移す前と同じキーと値にする。`config`・`actor_spots`・`appearance` が無いときの既定の扱いも移す前と同じにする。
3. When `BUILDER.speaks(groups)`・`BUILDER.last_choice_timeout(groups)` を呼んだとき, the 殻 shall 移す前と同じ値を返す。`last_choice_timeout` は、渡された表の中のトークンの表そのものを返す。
4. When 作者が `scripts/` に `pasta/shiori/sakura_builder.lua`（移す前の Lua の中身のままの版を含む）を置いたとき, the pasta ランタイム shall 作者のファイルを読み込み、`pasta/shiori/act.lua` はその版の `build`・`speaks`・`last_choice_timeout` を同じ呼び方で呼ぶ。
5. While 作者が移す前の Lua の中身のままの `sakura_builder.lua` を `scripts/` に置いているとき, the pasta ランタイム shall その版が呼ぶ 3 つの部品の殻（`APPEARANCE`・`STYLE`）と `talk_to_script`・`CUE_RENDER` の殻を、移す前と同じ呼び方で動かす。
6. The `pasta.shiori.sakura_builder` module shall テスト用の `_internal` の表を持たない。9 つの関数を呼ぶ Lua のテストは Rust の単体テストへ移す（Requirement 17.2）。
7. When シーンのコルーチンの中から殻の関数を呼んだとき, the pasta ランタイム shall エラーを出さずに結果を返す。
8. When 作者のテストが `lua_test.mocks` で `@pasta_sakura_script` を替え玉に入れ替えてから組み立てを呼んだとき, the 殻 shall エラーを出さずに、本物の組み立てと同じ結果を返す（Requirement 1.8 と同じ扱い）。

### Requirement 14: 話者のまとめ

**Objective:** As a pasta の開発者, I want 話者のまとめ（`group_by_actor`・`merge_consecutive_talks`・`close_parallel`）が Rust にあり、返る表の形が今と同じであること, so that まとめの規則を単体テストで守りながら、まとめた表を読み書きする Lua を書き換えずに済む。

#### Acceptance Criteria

1. The pasta ランタイム shall 話者ごとにトークンをまとめる計算、続いた台詞をつなぐ計算、開いたままのパラレルの区間を閉じる計算を Rust で行う。
2. When `ACT_IMPL.build` がトークン列をまとめたとき, the pasta ランタイム shall 移す前と同じ形の Lua の表（アクターのまとまりの `type`・`actor`・`tokens`、中のトークンの並びとキー）を返す。
3. The pasta ランタイム shall まとめたトークンに付いている Lua の値（アクターの表、選択肢の `var`、cue の `def`・`args` など）を、写しでなく元の値のまま返す表に入れる。
4. When まとめた表を `pasta/play_frame.lua`・`pasta/shiori/act.lua` が読み書きしたとき（パラレルの区間を外す・出し直しのために取っておく・割り込みの差し替え・選択肢の読み出し）, the pasta ランタイム shall 移す前と同じ結果を返す。
5. The pasta ランタイム shall まとめに渡された元のトークン列を、移す前の Lua の版が書き換えない所では書き換えない。
6. The Rust の単体テスト shall まとめの振る舞い（アクターが替わる所でまとまりを分けること、アクターの無いトークンの置き方、続いた台詞をつなぐ条件とつながない条件、開いたままのパラレルの区間を閉じること）を確かめる。

### Requirement 15: 列の計算と字を表示するかの判定を 1 か所にする

**Objective:** As a pasta の開発者, I want 列の計算と、字を表示するかの判定が、それぞれ Rust の 1 か所にあること, so that Lua と Rust の 2 つを約束で揃えて見張らずに済む。

#### Acceptance Criteria

1. The pasta ランタイム shall 列の計算（次の列・最初の列・列の移動）を Rust の 1 か所で行い、Lua に同じ計算を持たない。
2. The pasta ランタイム shall さくらスクリプトの単位が字を表示するかの判定を Rust の 1 か所で行い、Lua に同じ判定を持たない。
3. When 1 か所にまとめた計算と判定で組み立てたとき, the pasta ランタイム shall 移す前と同じ位置に改行・待ち・段落の区切りを出す。
4. If まとめる前の Lua と Rust の 2 つが同じ入力で違う答えを返す所が見つかったとき, then the 開発者 shall 出力が移す前と変わらない側に揃え、見つけた違いを `research.md` に書く。
5. The 適合テスト（`conformance_test.rs`） shall Lua の判定との照合をやめ、Rust の判定と pest の文法・tmGrammar との照合を今のまま続ける。

### Requirement 16: cue の描画を Rust に置き、作者の関数だけを呼び返す

**Objective:** As a ゴーストの作者, I want pasta が持つ cue の命令の出力が移す前と同じで、`CUE.define_format` で定義した自分の描画の関数も同じ引数で同じ時点に呼ばれること, so that ト書きの命令の出力が変わらず、自分で定義した命令もそのまま動く。

#### Acceptance Criteria

1. The pasta ランタイム shall cue のトークンを文字列にする計算（出すか出さないかの判定、前の値と同じかの判定、仮の値の更新、pasta が持つ命令ごとの形、スポットの無いアクターの失敗の表記、ベースウェアで出し分ける命令）を Rust で行う。
2. When 作者が `CUE.define_format` で描画の関数を定義した命令の cue に組み立てが出会ったとき, the pasta ランタイム shall その関数を移す前と同じ引数の表（`token`・`prev`・`baseware`・`spots`・`cur_spot`・`default`）で、移す前と同じ順に同じ回数だけ呼び、返った文字列を移す前と同じ位置に出す。`default` を呼ぶと、pasta が持つ形の文字列が返る。
3. When 作者が定義した描画の関数が 1 つも無い命令だけで組み立てたとき, the Rust の組み立て shall Lua の関数を 1 回も呼ばない。
4. The pasta ランタイム shall 描画が読む cue の状態（確定した値と音量）とベースウェアの種別を、組み立ての 1 回の呼び出しで値として受け取るか Rust で持ち、組み立ての途中で Lua の関数を呼んで読まない。
5. When 台詞の間にト書きがあるとき, the pasta ランタイム shall 台詞をつないで組み立て、移す前と同じ位置に cue の出力を差し込む。
6. The pasta ランタイム shall cue の文脈の表（`pending`・`emitted`・`cue_only`・`cue_seen`）を、組み立てが返るまでに移す前と同じ値に更新する。組み立ての後に `pasta/shiori/act.lua`・`CUE_STATE` がこの表を読む動きは変えない。
7. The `pasta.shiori.cue_render` module shall `new`・`render` の 2 つの関数を、今と同じ引数の並びと戻り値の形で持つ殻になる。作者が `scripts/` に `pasta/shiori/cue_render.lua` を置いたとき、その版を呼ぶのは作者のスクリプトと、`scripts/` に置いた移す前の `sakura_builder.lua` だけで、Rust の組み立ては見ない。
8. If 作者が定義した描画の関数がエラーを出したとき, then the pasta ランタイム shall 移す前と同じに、Lua のエラーとして呼び手へ伝える。
9. If 作者が定義した描画の関数の中で yield したとき, then the pasta ランタイム shall Lua のエラーを出す。yield する描画の関数は約束しない。
10. The Rust の単体テスト shall cue の描画の振る舞い（1 の各項目）を確かめ、`cue_render_test.lua` が殻を通して確かめている箇所は期待を変えずに残す。

### Requirement 17: 組み立ての Rust の単体テスト

**Objective:** As a pasta の開発者, I want 組み立て本体の振る舞いが Rust の単体テストにあること, so that Lua のテストだけに頼らず、型の検査と合わせてロジックを守れる。

#### Acceptance Criteria

1. The Rust の単体テスト shall 組み立ての振る舞い（話者の切り替えと `\p[N]`、段落と選択肢の区切り、行末の判定と待ち、改行のタグ、列の状態の受け渡し、台詞とト書きのつなぎ、`\e`）を確かめる。
2. The Rust の単体テスト shall `BUILDER._internal` の 9 つの関数を呼んでいた Lua のテスト（`sakura_builder_test.lua`・`cue_builder_test.lua`・`line_end_wait_test.lua`・`line_newlines_test.lua` の該当の箇所）と同じ入力と同じ期待を確かめる。移したテストは Lua の側から消す。
3. The Lua のテスト shall `BUILDER.build`・`speaks`・`last_choice_timeout` を通して確かめている箇所を、期待を変えずに残す。
4. The Rust の単体テスト shall x86 と x64 の両方のビルドで走る（Requirement 10）。
5. When 組み立てを 1 つの段で移すたびに, the 開発者 shall いまある Lua のテストと E2E のテストを走らせ、通ってからコミットする。

### Requirement 18: 組み立ての途中で Lua と行き来しない

**Objective:** As a pasta の開発者, I want Rust へ移した組み立てが、途中で Lua と行き来せずに 1 回の呼び出しで終わること, so that 境目を越える費用で遅くならず、Rust へ移した値打ちが出る。

#### Acceptance Criteria

1. When 組み立てを 1 回行うとき, the Lua の殻 shall Rust の関数を 1 回だけ呼ぶ。話者のまとめは組み立てとは別の 1 回の呼び出しで行ってよい。
2. While Rust が組み立てを行っている間, the Rust の組み立て shall Lua の関数を呼ばない。渡された Lua の表（トークン・設定・記録の表）を読むことと、結果を書き込むことは、関数の呼び出しに数えない。
3. The Rust の組み立て shall 2 の例外を、作者が `CUE.define_format` で定義した描画の関数の呼び返し（Requirement 16.2）の 1 つだけにする。作者のコードは Lua で書かれていて Rust へ移せないためである。
4. The Lua の殻 shall Rust が返した文字列を読み直したり、書き足したりしない。
5. The Rust のテスト shall 作者が定義した描画の関数の無い入力で、組み立ての間に Lua の関数が 1 回も呼ばれないことを確かめる。
6. The 計測（Requirement 9）の入力 shall 作者が定義した描画の関数を含まない。
7. When この spec の後に Lua の実装を Rust へ移す spec を作るとき, the 開発者 shall 移す処理の途中で Lua と行き来しないことを、その spec の要件に入れる。

## 決めたこと（2026-12-18 の要件のディスカッション）

全議題を推奨案で確定した。

1. 足した関数は内部用とする（Requirement 8.3・11.3）。次の spec で形を変える余地を残し、作者の入口は Lua の殻のままにする。
2. Lua の `tag_at` の写しはこの spec で消す（Requirement 6.2）。組み立ての 6 か所が読むのは作者の短いテキストだけで、長い出力を読む `observe`・`through` は 1 回の呼び出しで Rust へ渡る。
3. 計測の数字は `research.md` の「計測」の節に、release の x86 と x64 で残す（Requirement 9.4・9.5）。debug の数字は残さない。
4. 型の違う引数は、エラーになるかどうかだけを揃え、文言は揃えない（Requirement 7.3）。
5. 作者の差し替えで守るのは `scripts/` のファイルだけとし、実行中に表の関数を書き換える使い方は約束しない（Boundary Context）。
6. 作者のテストで `lua_test.mocks` を使っても殻と組み立てが動くことを要件に足す（Requirement 1.8）。直し方は設計で決める。

## 決めたこと（2026-12-18 の範囲の広げ直し）

3 つの部品を移し終えた後、開発者が次の 2 つを決めた。上の節の 2・3 と食い違う所は、この節が優先する。

1. 組み立て本体もこの spec で Rust へ移す（Requirement 12〜17）。`sakura-build-in-rust` はこの spec にまとめ、その brief の範囲・制約・申し送り・2026-12-18 の再測定を取り込んだ。`sakura_builder.lua` に計算は残さず、残すのは名前を保つ殻だけにする。上の節の 2 の「組み立ての 6 か所は殻の `tag_at` を呼び続ける」は取り消す（Requirement 6.2）。
2. 組み立て 1 回の時間を、移す前の半分以下にする（Requirement 9.6〜9.9）。release の x86 で 90 µs 以下、x64 で 81 µs 以下である。上の節の 3 の「数字を残す」は続け、合否に使わないとしていた扱いをやめる。計測のテストは時間では落とさない。
3. Rust へ移す処理は途中で Lua と行き来しない（Requirement 18）。開発者の言葉は「実装を rust に移す場合は、lua とのやり取りが発生せず、丸ごと rust 化することを必須条件とします」。この spec の後の spec にも当てる。

残りの議題は、開発者が推奨案で一括承認した（cue の描画だけは 3 に合わせて改めた）。

4. `BUILDER._internal` の 9 つの関数は消し、呼んでいた Lua のテストを Rust の単体テストへ移す（Requirement 13.6・17.2）。
5. cue の描画は、pasta が持つ命令ごとの形まで Rust へ移す。Rust が呼び返すのは、作者が `CUE.define_format` で定義した関数だけにする（Requirement 16・18.3）。`cue_render.lua` は殻になる。
6. `scripts/` の `appearance.lua`・`actor_style.lua`・`tag.lua`・`cue_render.lua` の差し替えは Rust の組み立てには効かない。組み立てを差し替える口は `scripts/` の `sakura_builder.lua` にする（Requirement 2.5・13.4・16.7）。上の節の 5 はこの範囲で改める。
7. 字の無い `\p` の行き来はまとめない。出力を 1 バイトも変えない合否と両立しないためである（Boundary Context）。
8. 2 倍の判定は x86 と x64 のそれぞれで計測を 3 回走らせた中央の値で行い、両方で届かなければ完了にしない（Requirement 9.6〜9.9）。
9. 規模が 1 つの spec の上限（30 タスク）を超えても、spec を分けない（Boundary Context）。
10. `sakura_builder.lua` は殻として残す（Requirement 13.1）。`pasta/shiori/act.lua` と Lua のテストが名前で呼び、作者が `scripts/` で差し替える口になるためである。
11. 作者が定義した描画の関数の中の yield は、Lua のエラーにする（Requirement 16.9）。
