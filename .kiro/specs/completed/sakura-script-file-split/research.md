# ギャップ分析: sakura-script-file-split

2026-12-22 に、`main` の `2dd1ead`（と、この spec の文書のコミット）で調べた。

## 調べ方

- 対象の 19 個のファイル、検査のテスト、`structure.md`、内部設計の章、CI の定義を読んだ。
- リポジトリの写しを一時フォルダに作り、分割を最後まで試した。リポジトリのソースは変えていない。以下で「試作」と書くのは、この写しのことである。
- 外部の依存は増えないので、ウェブの調査はしていない。

## 要約

- **できる**: 試作では、19 個のテストを出し、`appearance.rs` を 5 個、`builder.rs` を 6 個に分け、4 種類の写しをまとめた。`pasta_lua` のテストは前後とも合格 1,969・失敗 0・無視 7 で、`pasta_lua`・`pasta_check`・`pasta_core` のテスト関数の名前も 2,571 個すべて一致した。clippy は Linux で警告が無い。`pasta_lua` は `x86_64-pc-windows-gnu` でも警告が無い。
- **`builder.rs` は 3 つの割れ目だけでは 600 行に収まらない**: 値の読み取り・話者とスポット・文字の書き出しを抜いても、約 760 行が残る。4 つ目以降の割れ目を設計で決める必要がある。
- **`appearance.rs` の復旧と全部書きは 593 行になる**: 上限まで 7 行しか無い。
- **検査の直しは、最初にテストを出すより前に要る**: 直さずにテストを出すと、呼び出しが 133 か所見つかって失敗する。
- **写しの関数は、要件の表のとおり同じだった**。`is_str` と `type_is` は、`matches!` の中の変数の名前だけが違う。

## 1. 今の状態

### 1.1 使える決まりと前例

| 物 | 今の形 | この spec での使い方 |
| -- | ------ | -------------------- |
| テストを隣に置く形 | `#[cfg(test)] #[path = "<name>_tests.rs"] mod tests;`。すでに 19 か所にある（`code_gen/element_gen.rs`・`scope_gen.rs`・`expr_gen.rs` など） | そのまま使う |
| 1 つのファイルから複数のテストのファイルを出す形 | `pasta_core` の `registry/scene_table.rs`（4 個） | `appearance.rs` の 2 つの `mod` に使える |
| `impl` をファイルをまたいで分ける形 | `code_gen/`。`mod.rs` に型と共通のメソッドを置き、ほかのファイルの `impl` で `pub(super)` を付ける | `Build` と `LookMirror` に使える |
| ディレクトリのモジュール | `structure.md`「ファイルサイズ方針」が `mod.rs` ＋ 役割ごとのファイルと決めている | `appearance/`・`builder/` を作る |

親のモジュールの private な項目は、子のモジュールから見える。`Build`・`BuildBufs`・`BuildEnv` を `builder/mod.rs` に置けば、これらの欄の見える範囲は広げずに済む。

### 1.2 依存の向き

- `builder` → `appearance`・`builder_text`・`cue_render`・`actor_style`・`link`・`tag`・`talk`
- `actor_style` → `appearance`（`Key`）・`tag`
- `appearance` → `tag`、`tag` → `appearance`（`classify`）。この 2 つは今も互いに使っている。
- `sakura_script/` の外から `builder`・`appearance` を指す Rust のコードは無い。どちらも private な `mod` なので、公開の API は変わらない。

## 2. 要件と今のコードの差

印の意味: **無し** は、足す物がある所。**制約** は、進め方を縛る所。**不明** は、設計で決める所。

| 要件 | 使える物 | 差 |
| ---- | -------- | -- |
| 1（テストを出す） | 1.1 の形 | **制約**: 複数行の生の文字列（`r#"…"#`）の中の字下げを変えない（3.1） |
| 2（2 つを分ける） | `code_gen/` の形 | **制約**: `builder.rs` は 3 つでは足りない（3.3）。**不明**: 3 つの割れ目に入らない処理の置き場所 |
| 3（写しをまとめる） | 同じ中身の関数 | **不明**: まとめる場所（3.4） |
| 4（動きを変えない） | 旧版との一致テスト（`builder.rs`・`appearance.rs` の同居のテスト）、`tests/` の統合テスト | 足りない確認は見つからなかった。4.7 のテストの追加は、今のところ要らない |
| 5（検査を保つ） | `only_cue_render_calls_back_into_lua` | **無し**: 下のディレクトリを読む処理と、テスト専用のファイルを除く処理。**制約**: 最初の移しより前に直す（3.5） |
| 6（小さい段階） | — | **制約**: ディレクトリへの移動だけのコミットを、どう数えるかが書かれていない（3.6） |
| 7（文書） | `book/tools/link-check.mjs` | **制約**: `link-check` は `crates/…` で始まる場所だけを確かめる。`builder.rs` だけの書き方は、手で探す（3.7） |

## 3. 調べた結果

### 3.1 同居のテストを外へ出すとき

19 個のファイルを調べ、次を確かめた。

- `include_str!`・`include!`・`file!()`・`module_path!`・insta のスナップショット・入れ子の `mod`・`macro_rules!` は、どのテストの `mod` にも無い。
- テストの `mod` は、どのファイルでも最後に在る。後ろに本体の項目は無い。
- `super::super::` を使うのは `line_breaker.rs`（2 か所）と `wait_inserter.rs`（1 か所）だけである。`#[path]` で出してもモジュールの階層は変わらないので、直さずに通る。
- テストの `mod` が 2 つ在るのは `appearance.rs`（`tests` と `mirror_tests`）だけである。
- テストの外に在る `#[cfg(test)]` は、`appearance.rs` 716 行目の `Node::value` だけである。`mirror_tests` が使うので、`Node` と一緒に移す。

注意する点は次の 2 つである。

- **字下げを手で削らない。** テストの中に、複数行の生の文字列が 98 個ある。行の頭の空白を一律に削ると、テストの入力が変わる。中身を字下げしたまま移し、`cargo fmt` に直させると、文字列の中は変わらない（試作で、移す前と後の文字列がすべて一致した）。
- **`cargo fmt` で行の折り返しが変わる。** 幅が 4 字ぶん空くので、テストの行数は減る。差分は行単位では一致しない。

出した後に 600 行を超えるテスト専用のファイルは 10 個である（`builder_tests.rs` 1,226・`line_breaker_tests.rs` 882・`wait_inserter_tests.rs` 873・`cue_render_tests.rs` 806・`appearance_tests.rs` 776・`balloon_tests.rs` 752・`release_tests.rs` 691・`builder_text_tests.rs` 646・`update_files_tests.rs` 617・`context_tests.rs` 605）。要件 7.2 のとおり、目安には当てない。

### 3.2 `appearance.rs` の割れ目

試作の分け方と行数である。行数はファイル全体の値で、テストの `mod` の宣言 3 行も含む。

| ファイル | 中身 | 行数 |
| -------- | ---- | ---- |
| `appearance/kind.rs` | `TagKind`・`BindSpec`・`classify`・`parse_bind` と、その下の判定 | 63 |
| `appearance/restore.rs` | `Leading`・`Ac`・`Rec`、頭のタグ列の読み取り、着せ替えの並びの計算、`LookMirror` の `ac`・`restore`・`restore_surface`・`restore_dressup`・`emit_dressup`・`write_all` | 593 |
| `appearance/mirror.rs` | `KeyId`・`Key`・`LookKeys`・`look_keys`・`Node`・`Item`・`Tab`、`LookMirror` の型と `open`・`flush`・`spot_entry`・`actor_entry` | 442 |
| `appearance/observe.rs` | `LookMirror` の `observe_text`・`observe_units`・`observe_bind`・`bind_value`・`record_bind`・`reset_category` | 209 |
| `appearance/mod.rs` | `new_state`・`observe`・`ActorLook`・`restore` と `write_all` の入口、Lua から呼ぶ関数、`register_internal` | 149 |

- `LookMirror` の `impl` は 421 行あり、復旧・全部書き・記録の更新を含む。`brief.md` は `LookMirror` を「表の写し」に入れているが、`impl` を丸ごとそこへ置くと、復旧と写しが同じファイルになり、要件 2.3 に合わない。`impl` を役割ごとに分ける必要がある。
- 記録の更新（`observe_*`）は、要件 2.3 の 3 つのどれにも入っていない。`mirror.rs` に入れると約 640 行になり、600 行を超える。別のファイルにするか、`mod.rs` に置く（約 350 行）。
- 見える範囲を広げるのは、関数 11 個（`Node::plain`、`Tab` の `of`・`or_new`・`entry`・`spot_effective`・`spot_after_wear`、`LookMirror` の `spot_entry`・`actor_entry`・`record_bind`・`reset_category`、`leading_tags`）と、`LookMirror` の 2 つの欄（`keys`・`root`）である。どれも `pub(super)` で足りる。
- `is_empty_string` は `restore.rs` と `mirror.rs` の両方が使う。`mod.rs` に private のまま置けば、広げずに済む。

### 3.3 `builder.rs` の割れ目

| ファイル | 中身 | 行数 |
| -------- | ---- | ---- |
| `builder/values.rs` | `actor_field`・`Kind`・`Bytes`・`text_of`・`seams_of`・`Inner`・`leading_of`・`ratio`・`number`・`string_of`・`table_or_none` | 227 |
| `builder/spots.rs` | `ActorInfo`・`Tail`・`SpotState`、`Build` の `assign_spot`・`clear_spots`・`actor_info`・`find_spot`・`spot_entry`・`column`・`switch` | 151 |
| `builder/emit.rs` | `Emit`・`newlines`・`next_slot`・`head2`、`Build` の `put_break`・`render_cue`・`token_text`・`emit`・`emit_text`・`emit_known`・`emit_reread`・`through`・`speaker_name`・`observe` | 383 |
| `builder/convert.rs` | `TalkIn`・`Convert`・`RealTalk`（台詞の変換の受け渡し） | 143 |
| `builder/entry.rs` | `build`・`each_inner`・`speaks`・`last_choice_timeout`・`register_internal` | 156 |
| `builder/mod.rs` | `BuildEnv`・`BuildBufs`・`Build` の型、`new`・`release`・`finish`・`run`・`group`・`actor_group`・`read_inners` など | 490 |

- 上の 3 つだけを抜くと、残りの `convert`・`entry`・`mod` は、`use` の重なりを除いて約 760 行になる。`convert` か `entry` の片方だけを出しても、残りは約 620〜640 行で上限を超える。試作のように両方を出すと収まる。
- 見える範囲を広げる関数・型は約 30 個で、ほとんどが `pub(super)` で足りる。`Inner`・`ActorInfo`・`SpotState`・`Emit` は、欄にも `pub(super)` が要る。
- `register_internal` を `mod.rs` の外へ出すと、`pub(in crate::sakura_script)` と再公開が要る。`mod.rs` に残せば、今の `pub(super)` のままでよい。
- `actor_group`（155 行）は、話者の切り替え・区切りの改行・トークンの出力をまとめて進める。長い関数の分割は対象外なので、丸ごと `mod.rs` に置いた。

本体を分けると、テストの `use super::*;` だけでは届かない名前が出る。試作では、`appearance_tests.rs` に 2 行、`mirror_tests.rs` に 1 行、`builder_tests.rs` に 4 行の `use` を足した。テストの入力と期待値は変えていない。

### 3.4 写しの関数

中身を機械で比べた（引数の名前をそろえて比べた）。

| 種類 | 結果 |
| ---- | ---- |
| `truthy` 4 個と `is_truthy` | 一字一句同じ |
| `index` 2 個 | 一字一句同じ。どちらも `raw_get` を使い、表でなければ `type_error("index", v)` を返す |
| `number_of` 2 個 | 一字一句同じ |
| `is_str`（`cue_render.rs`）と `type_is` | 引数の型（`&Value`・`&str`）・戻り値・中身が同じ。引数の名前と、`matches!` の中の変数の名前（`x` と `s`）だけが違う |
| `is_str`（`appearance.rs`） | 2 つ目の引数が `&[u8]`。要件 3.3 のとおり残す |

この 4 種類のほかに、`sakura_script/` の本体に写しは無い（似た形は `wait_inserter.rs` の `kind` 2 個だけで、型の違うメソッドである）。

### 3.5 `sakura_build_no_lua_call_test.rs`

`only_cue_render_calls_back_into_lua` は、`src/sakura_script/` の直下の `.rs` を `read_dir` で読む。`#[cfg(test)]` の次が `mod ` で始まる所より前だけを見る。

| 状態 | 検査の結果（試作） |
| ---- | ------------------ |
| テストを外へ出しただけ | 失敗。`*_tests.rs` の中の呼び出しを数え、133 か所になる |
| テスト専用のファイルだけを除き、直下しか読まない | 成功する。`builder/emit.rs` に呼び出しを足しても成功するので、検査が働いていない |
| 下のディレクトリも読み、テスト専用のファイルを除く | 成功する。同じ呼び出しを足すと `emit.rs:385` を示して失敗する |

- `#[path]` の付いた宣言は `before_tests` の条件に当たらず、ファイルの終わりまで読まれる。残るのは宣言の 3 行だけなので、害は無い。
- `mod.rs`・`link.rs`・`talk.rs`・`actor_style.rs` には同居のテストが残るので、`before_tests` は引き続き要る。
- 期待値（1 つだけ・`cue_render.rs:` で始まる）と `files >= 8` は、変えずに通る。
- 見つけた所をファイル名だけで示すと、`appearance/mod.rs` と `builder/mod.rs` を見分けられない。`sakura_script/` からの相対の場所にすると見分けられる。`cue_render.rs` は直下のままなので、期待値は変わらない。

### 3.6 進め方と履歴

- `pasta_lua` のテストは、クラウドで最初のビルドを含めて約 100 秒だった。コミットごとに回しても負担は小さい。
- `git mv builder.rs builder/mod.rs` だけのコミットを先に作れば、作業ブランチでは名前の変更として残る。すべての分割を 1 つの差分で見ると、`mod.rs` に残る中身が元の約 3 分の 1 なので、Git は名前の変更と見なさない。`main` には squash マージで入るため、`git log --follow` は `main` の上で途切れる。`git blame -C -C` を使えば、移した行の元をたどれる。
- `appearance.rs` の `mirror_tests` を `mirror.rs` の隣へ移すと、テスト関数の名前は同じでも、道筋が `appearance::mirror_tests::…` から `appearance::mirror::tests::…` に変わる。前後を比べるときは、関数の名前だけで比べる。

### 3.7 場所を指している文書・スクリプト

| 種類 | 直す所 |
| ---- | ------ |
| `.kiro/steering/structure.md` | 108〜118 行目の木（`builder.rs`・`appearance.rs` の行。`link.rs` が無い）、382 行目の「ファイルサイズ方針」（47 個・13 個という数は、テストを含めた値） |
| `book/src/internals/talk-output.md` | 20・22・54〜65 行目の図、98・103 行目の表、720・802・805 行目 |
| `book/src/internals/execution-model.md` | 360 行目（`BUILDER.speaks` の本体が `builder.rs` に在ると書いている）と、517 行目（参照したファイルの一覧。`crates/…/builder.rs` を指すので `link-check` が失敗する） |
| `book/src/internals/index.md` | 直さなくてよい。「章と対象ソース範囲」は `crates/pasta_lua/src/sakura_script/` とディレクトリで書いてあり、下のファイルにも一致する |
| `doc/TEST_COVERAGE.md` | 63・76・108・109・145 行目（`search/context.rs`・`tokenizer.rs`・`line_breaker.rs`・`logger.rs` の同居のテスト）。64 行目の `context.rs` は、`pasta_lua/src/context.rs` か `search/context.rs` かを確かめる |
| `.kiro/steering/roadmap.md` | 234 行目など。`/kiro-complete` で直す |
| `.kiro/specs/actor-enter-contract/brief.md` | 98 行目が `builder.rs` の `switch` を指している。要件 7.8 で直す |

- 試作の木で `link-check` を走らせると、`execution-model.md` と `talk-output.md` の 2 つの章で失敗した。今の木では成功する。
- ソースのファイルを場所や行数で読む CI の段・スクリプトは、見つからなかった。CI は `cargo test --all`・`cargo clippy --all-targets` で全体を動かすので、直さなくてよい。
- クレートの README に、`builder.rs`・`appearance.rs` を指す所は無い。内部設計の `internal-modules.md` と、そこから作るスキルの文書には 1 か所ずつ在る（7.3）。

### 3.8 終わった後の、本体が 600 行を超えるファイル

試作では 7 個になった。`cue_render.rs`（807）・`runtime/persistence.rs`（707）・`code_gen/element_gen.rs`（690）・`validate/report.rs`（650）・`search/context.rs`（621）・`parser/parse_action.rs`（606）・`code_gen/scope_gen.rs`（603）。`cue_render.rs` は、写しを 4 つ抜いた分だけ減る。

## 4. 進め方の候補

### 案 A: 3 つの割れ目だけで分け、残りは `mod.rs` に置く

- ✅ ファイルが少ない。`appearance.rs` はこれで収まる（`mod.rs` は約 350 行）。
- ❌ `builder/mod.rs` が約 760 行になり、要件 2.2 を満たさない。

### 案 B: 600 行に収まるまで役割ごとに分ける（試作の形）

- ✅ すべて 600 行以下になる。テストと clippy が通ることを確かめてある。
- ✅ `mod.rs` が、組み立ての流れと状態だけになる。
- ❌ `restore.rs` が 593 行で、少し足すと上限を超える。
- ❌ 見える範囲を広げる項目が約 40 個になる。

### 案 C: 案 B に加えて、着せ替えの並びの計算を `restore.rs` から出す

`Ac`・`Rec`・`default_parts`〜`sort_like_lua`（元の 146〜228・327〜519 行目）を別のファイルにする。`restore.rs` は約 320 行、新しいファイルは約 290 行になる見込みである（試作していない）。

- ✅ この後に処理が足されても余裕がある。
- ❌ 復旧を直すときに開くファイルが 1 つ増える。要件の「はじめに」の例（外見を戻す処理のファイルを開けば足りる）から少し離れる。

### 写しの関数を置く場所

| 候補 | 良い点 | 困る点 |
| ---- | ------ | ------ |
| 新しい `sakura_script/value.rs` | 役割が 1 つにまとまる。試作では 28 行 | ファイルが 1 つ増え、`structure.md` と `talk-output.md` に行が増える |
| `tag.rs` | `type_error`・`lua_tostring`・`number_of` がすでに在る。ファイルが増えない | タグの読み取りと、値の読み取りが混ざる |
| `mod.rs` | 全員が親として使える | 登録の処理と混ざる |

## 5. 規模とリスク

- **規模: M（3〜7 日の見積もりの幅のうち、短い方）**。1 つずつは機械的だが、コミットが 35 個前後になり、文書の直しもある。
- **リスク: 低**。前例と同じ進め方で、旧版との一致テストが多く、試作で最後まで通った。残るのは、Windows の x86・x64 のテストを PR の CI でしか確かめられないことである。

## 6. 設計へ渡すこと

### おすすめ

案 B を土台にし、案 C を採るかを設計で決める。進める順は、検査の直し → テストを出す（19 個）→ 写しをまとめる → `appearance.rs` → `builder.rs` → 文書とするとよい。写しを先にまとめると、分けた後のファイルごとに `truthy` の `use` を書き直さずに済む。

### 設計で決めること

1. `builder.rs` の 4 つ目以降の割れ目。おすすめ: 台詞の変換の受け渡し（`convert.rs`）と入口の関数（`entry.rs`）を、どちらも別のファイルにする。片方だけでは 600 行に収まらない。
2. `restore.rs` が 593 行になることを受け入れるか、着せ替えの計算を分けるか（案 B と案 C）。おすすめ: 案 C。上限まで 7 行では、次に処理を足す spec がまた分けることになる。
3. 記録の更新（`observe_*`）の置き場所。おすすめ: 別のファイル（`observe.rs`）。`mirror.rs` に入れると 600 行を超える。
4. 写しの関数を置く場所（`value.rs`・`tag.rs`・`mod.rs`）。おすすめ: `value.rs`。

### 要件に反映したこと

- 本体の行数から、テストの `mod` の宣言 3 行も引く（「言葉」の表）。
- `git mv` だけのコミット・検査の直し・文書の直しは、移しとは別のコミットにする（6.1）。
- `cargo fmt` による折り返しと、テストのファイルへ足す `use` を認める（2.7）。
- 検査の読む範囲は、最初の移しより前に直す（5.5）。
- 未完了の spec の `brief.md` が指す場所も直す（7.8）。

検査が下のディレクトリの呼び出しで失敗することは、一時的に呼び出しを足して 1 回確かめる（5.6）。自動テストにはしない。

### 設計で調べること

- `values.rs` の `leading_of` は `appearance` の `Leading` を使う。値の読み取りに置くか、話者の切り替え（`spots.rs`）に置くか。
- `doc/TEST_COVERAGE.md` 64 行目の `context.rs` がどちらのファイルか。

## 7. 設計の段階で調べたこと（2026-12-22）

- **発見の種類**: 今のコードの整理なので、軽い調査（light）で足りた。外部の依存は増えない。
- **使ったスキル**: `japanese-writing`（文書の書き方）。コードのコメントは `CLAUDE.md` の「Comments」の決まりを設計に写した。

### 7.1 案 C と、置き場所の直しの実測

3 章の試作（案 B）に、次の 3 つを足して測り直した。

1. 着せ替えの計算を `appearance/dressup.rs` へ分けた（案 C）。
2. `leading_of` を `values.rs` から `spots.rs` へ移した。
3. `register_internal` を `entry.rs` から `builder/mod.rs` へ戻した。

| ファイル | 案 B の行数 | 測り直した本体の行数 |
| -------- | ----------- | -------------------- |
| `appearance/restore.rs` | 593 | 320 |
| `appearance/dressup.rs` | — | 287 |
| `appearance/mod.rs` | 149 | 147 |
| `appearance/mirror.rs` | 442 | 439 |
| `builder/mod.rs` | 490 | 508 |
| `builder/values.rs` | 227 | 193 |
| `builder/spots.rs` | 151 | 184 |
| `builder/entry.rs` | 156 | 133 |

案 B の値はファイル全体の行数で、テストの宣言 3 行を含む物がある。表に無い `kind.rs`（63）・`observe.rs`（209）・`convert.rs`（143）・`emit.rs`（383）・`value.rs`（28）は変わらない。

結果は次のとおりである。

- `pasta_lua` のテストは合格 1,969・失敗 0・無視 7 で、整理の前と同じだった。
- `pasta_lua`・`pasta_check`・`pasta_core` のテスト関数の名前は、2,571 個すべて整理の前と一致した。
- clippy は、Linux でも `x86_64-pc-windows-gnu`（`pasta_lua`）でも警告が無い。
- 元の本体と分けた後の本体を、語と記号の数で比べた。`use`・`mod`・`//!`・見える範囲の指定を除くと、違いは消した写しの関数（`truthy`・`index`）と、増えた `impl` の囲みだけだった。語の並びまでは比べていない。

### 7.2 見える範囲

試作で足した `pub(super)` を 1 つずつ外してコンパイルした。案 B が広げていた `Tab::entry`・`KeyId::of`・`newlines`・`Kind::line`・`ActorInfo` の `surface`・`dressup` は、広げなくてよかった。残る 52 個の型と関数、21 個の欄は、どれも本体のコンパイルに要る。

### 7.3 「設計で調べること」の答えと、3.7 の補い

- **`leading_of` の置き場所**: `spots.rs`。呼ぶのは `Build::switch` だけで、移すと private のままで済み、`values.rs` が `appearance` に依存しなくなる。
- **`doc/TEST_COVERAGE.md` 64 行目の `context.rs`**: `crates/pasta_lua/src/context.rs` である。同じ行が書く「ローカルの通し番号の共有」のテスト `test_local_scene_counters_count_per_sanitized_name` はこのファイルに在る。`search/context.rs` は、63 行目のようにディレクトリを付けて書いてある。64 行目は直さない。
- **3.7 の表に無かった所**:
  - `book/src/internals/internal-modules.md` 251 行目が `builder.rs` を指す。`.claude/skills/pasta-lua-coding/references/internal-modules.md` 246 行目はその生成物で、`node book/tools/gen-skill-refs.mjs` で作り直す。
  - `talk-output.md` 840 行目の「計算の単体テストは各 `.rs` の中にあり」が、テストを出すと合わなくなる。

### 7.4 進め方の確かめ

- 直した検査（下のディレクトリを読み、テスト専用のファイルを除く）は、分ける前・`git mv` だけの後・全部分けた後のどれでも成功した。
- `builder/emit.rs` と `appearance/restore.rs` に `f.call::<()>(())` を足すと、検査は `builder/emit.rs:386`・`appearance/restore.rs:323` を示して失敗した。
- テストを出した後に `git mv` だけを行うと、中身を変えずにコンパイルが通った。
- 途中の段（役割を 1 つ移すごと）のコンパイルは、1 段ずつは試していない。先に移したファイルだけを使う順に並べたので通る見込みである。

### 7.5 設計のまとめ直し（synthesis）

- **一般化**: `appearance` と `builder` の分割は同じ問題なので、同じ形（`mod.rs` に型と入口、子のファイルに役割ごとの `impl`、見える範囲は `pub(super)`）にそろえた。
- **作るか、使うか**: テストの置き方・`impl` の分け方・文書の検査は、今あるものを使う。行数を測るスクリプトは一時フォルダに置き、リポジトリに足さない。
- **減らした物**: `builder/entry.rs` からの `register_internal` の再公開、要らない `pub(super)` 6 個、検査を確かめる自動テスト。

### 7.6 議論に渡すこと

6 章の 4 件は、おすすめの案を仮に置いて設計を書いた。もう 1 件、要件 2.6 の「1 行の `//!`」を「先頭の 1 行が役割を書く」と読み、`builder/mod.rs` の 2 段落目を残すかを確かめた。設計の議論（2026-12-22）で、5 件ともこの案で決まった。議論では、`structure.md` にテストの置き方の例外を 1 行足すことも決めた（審査の指摘 3）。結果は `design.md` の「議論で決めたこと」に書いた。
