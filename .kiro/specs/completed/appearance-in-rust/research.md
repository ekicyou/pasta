# ギャップ分析: appearance-in-rust

- 分析した時点: 2026-12-18、ブランチ `claude/kiro-start-appearance-in-rust-76654b`（`80476ab2`。main は `dedc71b8`）
- 入力: `requirements.md`（承認前）、`brief.md`、`.kiro/steering/`（`tech.md`・`structure.md`・`roadmap.md`）
- 依存の版: mlua 0.12.2（`luajit52`・`vendored`）、mlua-sys 0.13.0、regex 1.13.1

## 1. 要約

- 移す 3 つのファイル（`appearance.lua` 615 行・`actor_style.lua` 90 行・`tag.lua` 41 行）は、表の読み書きと文字列の計算だけでできている。作者の関数も関数の `__index` も呼ばないので、Rust の関数にしても場面のコルーチンの中で止まらない（4.3）。
- 記録の表（`STORE.appearance`）は、mlua の `Table` のまま Rust で読み書きできる。`talk_to_script` が列の状態の表を書き戻す前例がある。表を Rust の構造体に読み直して書き戻す形は、`appearance_test.lua` の「state テーブル自体の同一性を保つ」（`state.actors` の同一性）を壊しやすい（4.1）。
- いちばん大きな穴は、テストの準備にある `@pasta_sakura_script` のスタブ（`talk_to_script` だけ、または空の表）である。殻が `@pasta_sakura_script` を `require` すると、スタブを使う Rust のテスト 6 本以上・`conformance_test.rs`・作者向けの `lua_test.mocks` で、殻の関数が見つからなくなる（4.6）。
- `tag_at` を単位ごとに Rust で呼ぶ所は、組み立ての 6 か所すべてが `talk_to_script` に渡す前の作者のテキストを読む。待ちのタグが並ぶ出力を読むのは `observe` と `through` で、こちらは 1 回の呼び出しで Rust へ渡る。受け渡しで文字列を写さない受け方（`mlua::String` のバイト列を借りる）と、位置を固定した正規表現が要る（4.4）。
- `TAG.num` と既定のサーフェスは LuaJIT の `tostring` の数の表記に頼っている。Rust で書き直すより、Rust から LuaJIT の文字列化を呼ぶほうが 1 バイトも変えない条件を守りやすい（4.5）。

## 2. 今のコードの調査

### 2.1 移す 3 つのファイル

| ファイル | 関数 | 中身 |
|---|---|---|
| `crates/pasta_lua/pasta_scripts/pasta/shiori/appearance.lua` | `new`・`observe`・`restore`・`write_all`・`tag_at` | 局所関数 25 個。タグの読み取り（`tag_at`・`args_end`・`quote_end`・`next_tag`）、分類（`classify`）、着せ替えの記録（`parse_bind`・`record_bind`・`reset_category`・`spot_after_wear`）、復旧（`restore_surface`・`restore_dressup`・`known_dressup`・`dressup_differs`・`stripped_differs`・`emit_dressup`）、全部書き（`worn_only_now`） |
| `crates/pasta_lua/pasta_scripts/pasta/shiori/actor_style.lua` | `new`・`switch`・`through` | `through` は `APPEARANCE.tag_at` で引数の無い `\c`・`\x` を探す |
| `crates/pasta_lua/pasta_scripts/pasta/shiori/tag.lua` | `arg`・`num`・`bang` | `num` は `string.format("%d")` と `tostring`、`bang` は呼ぶたびに `TAG.arg` を表から引く |

3 つとも `STORE` も `@pasta_*` も `require` しない。`actor_style.lua` だけが `pasta.shiori.appearance` を `require` する。

### 2.2 呼び手と表の読み手

| 呼び手 | 呼ぶ関数 | 場所 |
|---|---|---|
| 組み立て | `APPEARANCE.new`・`restore`・`observe`、`STYLE.new`・`switch`・`through` | `sakura_builder.lua` 59・84・85・710・731・840・956 行 |
| 組み立て | `APPEARANCE.tag_at`（6 か所） | `has_text`（107）・`script_shows_text`（126）・`clear_span`（163）・`ends_with_lone_backslash`（260）・`read_unit`（410）・`author_wait_at`（433） |
| 巻き戻し | `APPEARANCE.new`・`write_all` | `pasta/checkpoint.lua` 201〜211 行（`CHECKPOINT.push_screen`） |
| ト書き・アクション | `TAG.arg`・`num`・`bang`（18 か所） | `pasta/cue.lua`・`pasta/shiori/act.lua`・`pasta/shiori/cue_render.lua` |

`STORE.appearance` の読み手は 2 つある。

- `pasta/shiori/event/mouse.lua` 64 行: 呼ばれるたびに `STORE.appearance.owners` を引き直す。中の表を掴み続けない。
- `pasta/checkpoint.lua` 37 行: `SLOT_VARS.writable(STORE.appearance.actors, "appearance")` で写しを取り、保存ファイル（TOML）に書く。読み戻した `looks` は `write_all` の 4 つ目の引数になる。

`STORE.appearance` は `pasta/store.lua` 70・114 行が `{ actors = {}, spots = {}, owners = {}, last_spots = {} }` として作る。`APPEARANCE.new` を通らない。

### 2.3 `@pasta_sakura_script` の今の形

- `crates/pasta_lua/src/sakura_script/mod.rs`（390 行）の `register` が、`_VERSION`・`_DESCRIPTION`・`talk_to_script`・`break_lines` を持つ表を作る。状態は `Arc<SakuraScriptState>`（`Tokenizer`・既定の待ち・budoux）で、閉包に持たせる。
- 登録は `runtime/module_registry.rs` の `register_sakura_script_module`。この spec は登録を触らずに、`register` の中に関数を足せる。
- `Tokenizer::SAKURA_TAG_PATTERN`（`tokenizer.rs` 187 行）は一致の範囲だけを決める。名前・引数・囲みの中身に分ける処理は Rust に無い。`tag_at` の 4 つの値は、一致した文字列を分けて作る（キャプチャを足すか、一致した文字列を後から分ける）。
- `Tokenizer::tokenize` は `regex.find(&input[pos..])` で探し、一致の始まりが 0 かを見る。位置を固定していないので、`\` の後ろが単位にならないとき、残りの文字列の終わりまで探す。

### 2.4 テストの置き場と読み込み方

- Lua のテストは `tests/lua_unittest_runner.rs` が 1 つの `Lua::new()` で `lua_specs/init.lua` を回す。本物の `@pasta_sakura_script` を `register(&lua, None)` で登録してある。`init.lua` は `sakura_builder_test` を先に、`mocks_test`（`mocks.reset()` で `@pasta_sakura_script` を消す）を後に並べている。`appearance_test`・`actor_style_test`・`store_appearance_test` は `mocks_test` の後に走るが、`pasta.shiori.appearance` は先に読まれて `package.loaded` に残っている。
- `conformance_test.rs` には Lua を使うテストが 2 本ある。`conformance_lua_tag_at` は `package.path` だけを設定し、`@pasta_sakura_script` を登録しない。`conformance_shows_text` は `package.preload["@pasta_sakura_script"] = function() return {} end` の空の表で `sakura_builder` を読む。
- 移す部品の Rust の単体テストは無い。`mod.rs` のテストは `Lua::new()` で表を作って確かめる形で、同じ形で足せる。

### 2.5 計測の前例

- 時間を測るテストは `crates/pasta_dsl/tests/parse_speed_test.rs` がある。`std::time::Instant` で 3 回測った最短を取り、ほかのテストと並んで走らないよう 1 本だけの別のファイルに置く。release で測る分は `#[ignore]` にして、走らせ方を doc コメントに書く。
- `pasta_lua` に計測は無い。criterion などの依存も無い。

## 3. 要件ごとの対応表

| 要件 | 今ある物 | ギャップ |
|---|---|---|
| 1.1〜1.5 出力を変えない | Lua のテスト（`appearance_test.lua` 981 行・`sakura_builder_test.lua` 3,636 行ほか）、`talk_output_characterization_test.lua`、`SHIORI.request` の E2E | **Constraint**: 数の表記（4.5）、不正な UTF-8（4.4）で Rust の書き方が LuaJIT とずれうる |
| 1.6 テストを期待を変えずに通す | 上のテスト | **Missing**: スタブの `@pasta_sakura_script` に新しい関数が無い（4.6） |
| 2.1〜2.3 殻の名前と呼び方 | 今の 3 つのモジュール | **Missing**: 殻そのもの |
| 2.4 `tag_at` の 4 つの値と 1 始まりのバイト位置 | Lua の `tag_at` | **Missing**: 一致の範囲を 4 つの値に分ける Rust の処理。**Unknown**: 前提を外れた引数（`\` でない位置・範囲の外・小数）の扱い、戻り値の数（Lua は 3 つで返す経路がある） |
| 2.5 `scripts/` の差し替え | `default_lua_search_paths` は `scripts` を `pasta_scripts` より先に探す | 今のままで効く。**Constraint**: 実行中に表の関数を差し替える使い方（`TAG.arg` を差し替えると `TAG.bang` が使う）は、Rust へ移すと効かなくなる |
| 2.6 呼び手を書き換えない | 2.2 の呼び手 | 殻が同じ名前で関数を持てば足りる |
| 3.1 表をその場で書き換える | `talk_to_script` の `write_column` が渡された表に書く | 前例あり（4.1） |
| 3.2〜3.4 表の形 | `store.lua`・`appearance.lua` | **Constraint**: `false` と値なし、数のキー、文字列のサーフェス ID、中の表を作り直す時点（`state.spots = {}`・`sp.binds = {}`）を Lua と同じにする |
| 3.5 前の版の `looks` | `checkpoint.lua`・`SLOT_VARS.writable` | **Unknown**: TOML から読み戻した数（整数と小数）を Rust で比べる規則。`Value::Integer` と `Value::Number` を同じ数として比べる必要がある |
| 3.6 `owners` の更新の時点 | `restore` の 1 か所 | `name` が `nil` のとき `owners[spot]` を消す動きも写す |
| 4.1〜4.3 記録と復旧の単体テスト | 無い | **Missing**: Rust の単体テスト |
| 5.1 装いの単体テスト | 無い | **Missing** |
| 6.1 正規表現 1 つ | `SAKURA_TAG_PATTERN` | **Missing**: 位置を固定した一致（4.4） |
| 6.2 Lua の写しを持たない | Lua の `tag_at` | 殻から消す。組み立ての 6 か所は殻の `tag_at` を呼び続ける |
| 6.3〜6.5 `TAG.num`・`TAG.arg`・読み取りの端 | `cue_render_test.lua`、`conformance_test.rs` の `CASES` | **Constraint**: `TAG.num` の無限大・非数・大きな数は LuaJIT の `tostring` の表記 |
| 6.6 適合テスト | `conformance_lua_tag_at` | 照合の相手を Rust の `tag_at` に替えるか消す。`conformance_shows_text` の空のスタブも直す |
| 7.1〜7.2 場面の中から | `talk_to_script` も場面の中の組み立てから呼ばれている | 今の 3 つは作者の関数を呼ばない（4.3） |
| 7.3 型の違う引数のエラー | `register_toml_module` の前例（`Value` で受ける） | **Constraint**: mlua の `String` で受けると数が文字列に変わり、Lua でエラーだった引数が通る |
| 8.1〜8.3 公開の範囲 | `book/src/lua/modules/pasta-sakura-script.md` | **Unknown**: 名前の置き方（平らな名前・下位の表・`_` 始まり）。Open Question 1 |
| 9.1〜9.5 計測 | `parse_speed_test.rs` | **Missing**: 計測のテスト。**Unknown**: 代表の入力と、debug／release・x86／x64 のどれを記録するか |
| 10.1〜10.2 x86 | CI の `build.yml` は x86 と x64 でテストを回す。`calendar.rs`・`persistence_tests.rs` に前例 | **Constraint**: x86 の `mlua::Integer` は `i32`（4.8） |
| 11.1〜11.4 マニュアル | `talk-output.md` 77・78・231・322・678・750・777・778・801 行ほか、`pasta-sakura-script.md`、`book/tools/gen-skill-refs.mjs` | **Missing**: 書き直し。`lua_test.mocks` を直すなら `.claude/skills/pasta-lua-coding/references/testing-lint.md` の「全5モジュールのデフォルトスタブ」も |

## 4. 論点ごとの調べた事実

### 4.1 表をその場で書き換える（要件 3.1）

- mlua 0.12 の `Table` は Lua の表への参照で、`get`・`set`・`raw_get`・`raw_set`・`pairs` で読み書きする。`set(k, Value::Nil)` はキーを消す。Rust の関数の引数で `Table` を受け取って書き換えると、Lua 側の同じ表が変わる。`talk_to_script` の `write_column` がこの形で、自然に書ける。
- Lua の `observe` は、中の表を作り直す所がある。`state.spots = {}`（スコープの切り替え・アクター未指定の外見のタグ）、`sp.binds = {}`（読めない bind）、`sp.binds[cat] = spot_after_wear(t)`。作り直さない所もある。`state.actors` はスコープの切り替えでも同じ表のままで、`appearance_test.lua` 192 行の「state テーブル自体の同一性を保つ」が確かめている。Rust でも、どの表を作り直し、どの表を残すかを Lua と同じにする。
- 表を Rust の構造体に読み、計算して書き戻す形（下の案 B）は、書き戻しで中の表の同一性が変わる。上のテストが落ちうるほか、作者が表に足したキーを消すおそれがある。

### 4.2 `false` と値なし、数のキー

- 記録の表は `false` と値なしを分けて使う。`ac.binds[cat] = false` は「不明」、`nil` は「記録なし」。スポット側の `t[part] = false` は「不明」で、`spot_effective` は `nil` なら `t[""]` を見る。mlua の `Value::Boolean(false)` と `Value::Nil` で分けて書ける。
- スポットの番号は数のキー（`state.spots[0]`）、サーフェスの ID は文字列（`"5"`）。キーは受け取った `Value` のまま使えば型が変わらない。
- 着せ替えの値は 0 と 1 の数。TOML から読み戻した `looks` の値は `Value::Integer` で来る。Lua で作った値も整数なら `Value::Integer` になる（mlua は LuaJIT の数が整数の値なら `Integer` にする）。比べるときは数として比べる。

### 4.3 場面の中からの呼び出し（要件 7）

- 3 つのファイルが呼ぶのは、表の読み書き・`pairs`・`ipairs`・`table.sort`・`table.concat`・文字列の関数だけで、作者の関数を呼ばない。
- 表の読み手が `__index` を通る所は、`actor.name`・`actor.surface`・`actor.dressup`・`actor.font` だけである。pasta のアクターの表のメタテーブルは `ACTOR_IMPL`（`__index` は表）で、関数を呼ばない。`pasta_scripts` で `__index` を関数にしているのは `pasta/init.lua` 43 行だけで、アクターの表ではない。
- `luajit52` は Lua 5.2 互換で、Lua の `pairs` は `__pairs` を見る。mlua の `Table::pairs` は `lua_next` で回り、`__pairs` を見ない。pasta の `dressup` の表は `pasta.toml` から作る素の表で、メタテーブルを持たない。作者が `__pairs` を付けた表を渡したときだけ違いが出る。
- 同じ組み立てから呼ぶ `talk_to_script` も Rust の関数で、場面のコルーチンの中で動いている。Rust の関数の中で yield しない限り、C の境目を越えるエラーは起きない。

### 4.4 `tag_at` を Rust で呼ぶ費用（文字列・位置・UTF-8）

- **受け方**: mlua の `String`（Rust の `std::string::String`）で受けると、呼ぶたびに UTF-8 を確かめて全体を写す（`conversion.rs` の `impl FromLua for String`）。テキストの長さに比例する費用が `\` 1 つごとにかかる。`mlua::String` で受けて `as_bytes()` で借りれば、写さずに読める。
- **位置**: Lua の `tag_at(s, i)` は 1 始まりのバイト位置を受け取り、直後の位置も 1 始まりのバイト位置で返す。Rust では `i - 1` から読み、`+ 1` して返す。
- **位置を固定した一致**: `Regex::find(&s[i..])` は一致の始まりを固定しない。`\` の後ろが単位にならない（`\あ`・末尾の `\`）と、残りの文字列の終わりまで探す。`\A(?:` ＋ `SAKURA_TAG_PATTERN` ＋ `)` をもう 1 つ作れば、規則は 1 つのまま、始まりを固定できる。
- **UTF-8 でないバイト列**: Lua の `tag_at` はバイト単位で読む。`regex::Regex` は `&str` だけを読む。`regex::bytes::Regex` でも、Unicode の既定では `.` や `[^"]` が UTF-8 の 1 文字にしか一致しないので、引数の中の不正なバイトで一致の範囲が変わる。`(?-u)` で組めばバイト単位になり、区切りの字がすべて ASCII なので UTF-8 のテキストでの範囲は変わらない。`talk_to_script` の出力と辞書のテキストは UTF-8 なので、不正なバイトが来るのは作者が Lua で組んだ `raw_script` などに限られる。
- **呼ぶ回数**: 組み立ての 6 か所は、すべて `talk_to_script` に渡す前のトークンのテキスト（作者が書いたテキスト）を読む。回数は作者が書いた `\` の数に比例し、4〜5 回の読み直しがある。待ちのタグ（`\_w[50]` が字ごとに入る）が並ぶ出力を読むのは `observe` と `through` で、移した後は 1 回の呼び出しで Rust へ渡る。今は Lua の `next_tag` が出力の `\` ごとに `tag_at` を回している。
- **1 回の費用**: Lua から Rust の関数を 1 回呼ぶと、引数の変換と、戻り値の文字列（名前・引数・囲みの中身）を Lua の文字列にする費用がかかる。今の Lua の `tag_at` も `s:sub`・`s:match` で同じ数の文字列を作る。LuaJIT は C の関数の呼び出しを JIT でコンパイルできないが、今の `tag_at` が使う `string.match` もコンパイルできない（どちらも Research Needed。数字は要件 9 の計測で取る）。

### 4.5 数の文字列化（`TAG.num`・既定のサーフェス）

- `TAG.num` は、整数の値で絶対値が 2^53 より小さければ `string.format("%d", n)`、ほかは `tostring(n)` を返す。`tostring` は LuaJIT の数の表記（`%.14g` に近い形、`inf`・`-inf`・`nan`）である。`cue_render_test.lua` は `-0.0` が `"0"` になることを確かめている。
- `appearance.lua` の `default_surface` と `leading_tags` も、数のサーフェスを `tostring` で文字列にする（`surface = 1.5` は `"1.5"`）。
- Rust で `%.14g` を書き直すと、端の値（`1e+15`・非数の符号）で LuaJIT とずれうる。mlua の `Lua::coerce_string(Value::Number(n))` は LuaJIT の `lua_tolstring` を呼ぶので、LuaJIT と同じ表記になる。

### 4.6 Lua のテストが殻を通るか（要件 1.6）

殻が `require "@pasta_sakura_script"` で Rust の関数を取ると、次のテストの準備で関数が見つからない。

| 場所 | スタブ | 影響 |
|---|---|---|
| `tests/common/mod.rs` 105 行（`create_runtime_with_pasta_path`） | `{ talk_to_script }` | これを使う 7 ファイル（`shiori/event_dispatch_test.rs`・`event_handler_test.rs`・`res_test.rs`・`virtual_event_config_resolution_test.rs`・`virtual_event_dispatch_test.rs`・`virtual_event_status_skip_test.rs`・`property_token_preservation_test.rs`）のうち、組み立てを通すテスト |
| `tests/shiori/event_handler_test.rs` 52・157 行 | `{ talk_to_script }` | 同上 |
| `tests/sakura_script/conformance_test.rs` 270 行 | 空の表 | `conformance_shows_text` が `read_unit` → `APPEARANCE.tag_at` で落ちる |
| `tests/sakura_script/conformance_test.rs` 166 行 | 登録なし | `conformance_lua_tag_at` が殻の読み込みで落ちる |
| `tests/lua_specs/act_call_restore_test.lua` 288 行 | `{ talk_to_script }` | `sakura_builder` だけを読み直す。`pasta.shiori.appearance` は先に読まれて残るので、殻が読み込みの時に本物の関数を掴んでいれば通る |
| `scriptlibs/lua_test/mocks.lua` 29 行（`make_sakura_script`） | `{ talk_to_script, break_lines }` | 作者のテストで `mocks.install()` の後に初めて組み立てを読むと落ちる。`init.lua` の並びでは `appearance` が先に読まれている |

殻が関数を取る時点は 2 通りある。読み込みの時に掴めば、後から差し込んだスタブに左右されない（実際の pasta の起動では `pasta.shiori.entry` の読み込みで殻も先に読まれる）。呼ぶたびに表から引けば、スタブを差し込んだテストで落ちる。

本物の `@pasta_sakura_script` を登録しているテスト（`lua_unittest_runner.rs`・`runtime/syntax_test.rs`・`common::create_sakura_test_runtime`・`SHIORI.request` の E2E）は、殻をそのまま通る。

### 4.7 計測の作り方（要件 9）

- 前例の `parse_speed_test.rs` と同じく、別のファイル（例: `crates/pasta_lua/tests/sakura_build_speed_test.rs`）に置き、`Instant` で数回測った最短を出力し、時間で `assert` しない形が取れる。新しい依存は要らない。
- 入力は `lua_unittest_runner.rs` と同じく本物の `@pasta_sakura_script` を登録した `Lua` で、`BUILDER.build` に話者の切り替え・見た目の復旧（着せ替えあり）・装い・タグを含むトークン列を渡す。組み立て本体（`sakura_builder.lua`）は次の spec で移すので、同じ計測を `sakura-build-in-rust` でも使える。
- debug ビルドの数字は Rust の最適化の有無で大きく変わる。release で測る分は `--release` と `--ignored` で走らせる前例がある。

### 4.8 x86（要件 10）

- x86 の LuaJIT では `mlua::Integer` が `i32` で、x64 では `i64` である。2^31 を超える整数は `Value::Number` で来る。スポットの番号・位置・着せ替えの値を `Value::Integer` だけで受けると、x86 で取りこぼす。`calendar.rs` の `int_arg` と `mod.rs` の `read_line_ends`（「usize に直す前に見る」）が前例である。
- 位置を返すときは `i64` で返せば、mlua が収まる方の型で積む。
- CI の `build.yml` は x86 と x64 の両方でテストを回す。`persistence_tests.rs` は `cfg(target_pointer_width)` で期待を分けている。

## 5. 実装の進め方の案

### 案 A: 表を mlua の `Table` のまま、Rust で読み書きする

`appearance.lua` の局所関数を、ほぼ 1 対 1 で Rust の関数に写す。記録の表・アクターの表・トークンの列は `Table` で受け、Lua と同じ所で中の表を作り直す。

- 置き場: `sakura_script/appearance.rs`・`actor_style.rs`・`tag.rs` を足し、`mod.rs` の `register` に関数を足す（brief の「中身は新しいファイルに置く」）。
- 単体テスト: `mod.rs` のテストと同じく `Lua::new()` で表を作って確かめる。
- ✅ 表の形・同一性・`false` と値なしを Lua と同じに保ちやすい。Lua のロジックと並べて見比べられる
- ✅ 1 回の呼び出しで表を丸ごと変換しない
- ❌ Rust の単体テストにも Lua の VM が要る
- ❌ 表への読み書きが細かく、Rust の型の検査が効くのは表の外の計算に限られる

### 案 B: 表を Rust の構造体に読み、計算して書き戻す

- ✅ 計算は Rust の型だけで書け、Lua の VM 無しで単体テストできる
- ❌ 書き戻しで中の表の同一性が変わり、`appearance_test.lua` 192 行が落ちうる。作者が足したキーの扱いも決める必要がある
- ❌ `observe` を呼ぶたびに表全体を読み書きする。組み立ては台詞ごとに `observe` を呼ぶ
- ❌ `false`・値なし・数のキーの往復を全部の場所で守る必要がある

### 案 C: 混成

表を触らない計算（`tag_at` の読み取り、タグの分類、`parse_bind`、`TAG` の 3 つ、カテゴリと部品の並べ方）は、バイト列と Rust の値だけを受け取る関数にし、Lua の VM 無しで単体テストする。表を読み書きする手順（`observe`・`restore`・`write_all`・`switch`・`through`）は、案 A の形で `Table` を直接触る薄い層にする。

- ✅ タグの読み取りなど、壊れやすい計算を型と単体テストで守れる。表の同一性は案 A と同じに保てる
- ✅ 次の `sakura-build-in-rust` が、読み取りの関数を Lua を通さずに呼べる
- ❌ 2 つの層の分け目を設計で決める必要がある

### 殻の形（どの案でも決める）

- **殻 1**: 殻の関数を Rust の関数そのものにする（`APPEARANCE.observe = SAKURA.…`）。Lua の呼び出しが 1 段減る。
- **殻 2**: Lua の関数で包み、アクターの欄（`name`・`surface`・`dressup`・`font`）を Lua で読んでから Rust へ渡す。メタテーブルの読みは Lua で起き、Rust は素の値だけを読む。
- どちらでも、`APPEARANCE.tag_at` は殻に残す（組み立ての 6 か所と、作者が `scripts/` に置いた古い `actor_style.lua` が呼ぶ）。

## 6. 規模と危険度

- **規模: M（3〜7 日）**。ロジックは約 750 行の Lua の写しで、前例（`talk_to_script` の表の読み書き、`parse_speed_test.rs`、x86 の期待の分け方）がそろっている。マニュアル 2 頁とスキルの references の作り直し、テストの準備の直しを含めて、brief の 16〜20 タスクに収まる見込み。
- **危険度: Medium**。合否が「1 バイトも変えない」で、数の表記・不正なバイト列・表の同一性・スタブの 4 か所に、Lua と Rust の違いが出うる。どれも既存のテストか、この分析で場所が分かっている。

## 7. 設計へ持ち越す調べ物（Research Needed）

1. 位置を固定した一致の作り方: `\A(?:…)` の正規表現をもう 1 つ持つか、`regex::bytes` と `(?-u)` で組むか。`conformance_test.rs` の `CASES` で、`SAKURA_TAG_PATTERN` と範囲が同じことを確かめる方法。
2. 一致した範囲から 4 つの値（名前・引数・直後の位置・囲みの中身）を作る方法: キャプチャを足すか、一致した文字列を後から分けるか。`\_?`（閉じない囲み）と `\_?[x]`（引数つき）と `\_?\_?`（空の囲み）を取り違えない分け方。
3. LuaJIT の `tostring` の表記を Rust から使う方法（`Lua::coerce_string`）の、`inf`・`nan`・`-0`・`1e+15` での結果。
4. Lua から Rust の関数を 1 回呼ぶ費用と、LuaJIT の JIT が今の `tag_at` の回し方をどこまでコンパイルしているか（計測の数字で見る）。
5. `SLOT_VARS.writable` と TOML の往復の後の `looks` の値の型（`binds` の `false`、空の `order`、数の型）。
6. `mlua::String::as_bytes()` の借用を、Lua の関数を呼ばない範囲で持ち続けてよいか（借用の間に GC が走らないこと）。

### 7.1 要件のディスカッションで設計へ回した判断

1. **進め方の案**（5 の案 A・B・C）: 「Rust の単体テスト」（要件 4.1・5.1）に Lua の VM を使うテストを含めてよいか、案 C の分け目をどこに置くか。
2. **殻の形**（殻 1・殻 2）: アクターの欄（`name`・`surface`・`dressup`・`font`）を殻が Lua で読んでから渡すか、Rust が `__index`・`__pairs` を通して読むか。要件 7.2（作者の関数を呼ばない）を守れる形を選ぶ。
3. **足した関数の名前の置き方**: 平らな名前・下位の表（例: `SAKURA.appearance.observe`）・`_` 始まりのどれにするか。
4. **引数の受け方**: `mlua::String` か `Value` か。Lua でエラーになった型はエラーのまま、通った型は通るように受ける（要件 7.3）。
5. **`tag_at` の前提を外れた呼び出しと戻り値の数**: `i` が `\` でない・範囲の外・小数のときの値と、`select("#", ...)` で見える戻り値の数。呼び手（組み立ての 6 か所・`actor_style.lua`）が使う範囲で同じにする（要件 2.4）。
6. **UTF-8 でないバイト列の読み方**: `regex::bytes` と `(?-u)` で、範囲を Lua の写しと同じにする方法（要件 1.7）。
7. **作者向けの `lua_test.mocks` の直し方**: 殻が読み込みの時に本物の関数を掴むか、`make_sakura_script` に関数を足すか（議題の結論に従う）。

## 8. 要件のディスカッションへ出す論点

1. **足した関数の公開の範囲と名前の置き方**（Open Question 1）: 内部用にするなら、名前を `@pasta_sakura_script` の平らな名前で足すか、下位の表（例: `SAKURA.appearance.observe`）にまとめるか、`_` で始めて内部用と分かるようにするか。
2. **Lua の `tag_at` の写しを消す時期**（Open Question 2）: 組み立ての 6 か所は作者のテキストだけを読み、出力を読む `observe`・`through` は 1 回の呼び出しで Rust へ渡る（4.4）。この事実のもとで、この spec で消す前提を保つか。
3. **計測の数字の置き場**（Open Question 3）: この `research.md` に「計測」の節を足して書くか、設計の文書に書くか。記録するビルド（debug／release、x86／x64）を決める。
4. **型の違う引数のエラー**（Open Question 4）: 文言を揃えない前提に加えて、mlua の `String` で受けると数が文字列に変わり、Lua でエラーだった引数（`observe` の `text` に数）が通ってしまう。`Value` で受けて、Lua でエラーだった型はエラーにすることを要件 7.3 に含めるか。
5. **テストの準備のスタブ**（4.6）: 要件 1.6 の「テストの期待を変えずに」に、スタブ（`tests/common/mod.rs`・`event_handler_test.rs`・`conformance_test.rs`）の書き換えを含めてよいか。作者向けの `lua_test.mocks` の `make_sakura_script` に新しい関数を足すか（本物の関数を渡すか）、殻が読み込みの時に本物を掴むことで済ませるか。`mocks.lua` を直すなら、スキルの `testing-lint.md` の記述も直す。
6. **実行中に表の関数を差し替える使い方**: 今は `TAG.bang` が呼ぶたびに `TAG.arg` を引き、`STYLE.through` が `APPEARANCE.tag_at` を引く。Rust へ移すと、実行中に `TAG.arg` などを差し替えても `bang`・`through` に効かなくなる。ファイルの差し替え（要件 2.5）は効く。要件 2 で守る対象に入れるか。
7. **UTF-8 でないバイト列**: Lua の写しはバイト単位で読む。要件 1.1 の「1 バイトも違わない」を、不正なバイトを含む `raw_script` まで求めるか、UTF-8 のテキストに限るか。
8. **`tag_at` の前提を外れた呼び出しと戻り値の数**: `i` の位置が `\` でない・範囲の外・小数のときに何を返すか。Lua はエスケープなどで 3 つの値を返し、Rust は 4 つ目に `nil` を付けて返す形になりうる（`select("#", ...)` で違いが見える）。要件 2.4 の「同じ 4 つの値」をどこまで求めるか。
9. **アクターの表の読み方**（殻 1 と殻 2）: `actor.font` などを Rust が `__index` を通して読むか、殻が Lua で読んでから渡すか。pasta のアクターの表では違いが出ないが、作者が `__index` に関数を付けた表を渡すと、Rust の関数の中から作者の関数を呼ぶことになり、要件 7.2 に触れる。`__pairs` も同じ。
10. **Rust 側の計算の形**（案 A・B・C）: 要件 4.1・5.1 の「Rust の単体テスト」に、Lua の VM を使うテストを含めてよいか。含めないなら案 C の分け方が要る。

## 9. 設計の調べ物（2026-12-18・設計の生成）

- **調べ方**: Light（既存の `@pasta_sakura_script` への追加）。新しい依存が無いので外の調べ物はせず、手元の mlua 0.12.2 のソースと今のコードを読んだ。
- **使ったスキル**: `kiro-spec-design`（規則の `design-principles`・`design-discovery-light`・`design-synthesis`・`design-review-gate`）、`japanese-writing`（設計書と、この節の文章）。

### 9.1 7 の調べ物の結果

1. **位置を固定した一致**: `regex::bytes::Regex` に `(?-u)\A(?:` ＋ `SAKURA_TAG_PATTERN` ＋ `)` を渡す。`\A` は渡したスライスの頭だけに一致するので、`find(&s[i..])` で始まりを固定できる（`find_at` では `\A` が文字列全体の頭を指すので使わない）。`(?s)` は内側の `(?:…)` の中で効き続ける。regex の既定の機能で `bytes` は使える。
2. **4 つの値の作り方**: キャプチャを足さず、一致した範囲を後から分ける。囲みは「`\_?`・`\_!` で始まり同じ印で終わり長さ 6 以上」、エスケープは「長さ 2 で 2 バイト目が `\` か `%`」、ほかはタグ（名前は最初の `[` の前まで）。引数つきの `\_?[x]` は `]` で終わるので囲みと取り違えない。`[spb][0-9]` は選択肢の左が勝つ（`regex` は左を優先する）ので、`\s0[5]` は `\s0` で終わる。Lua の写しと同じである。
3. **数の文字列化**: `Lua::coerce_string`（mlua 0.12.2 `state.rs` 1911 行）が `lua_tolstring` を呼ぶ。LuaJIT の `%.14g` 相当・`inf`・`nan` をそのまま使えるので、Rust で表記を書き直さない。14 桁を超える整数（`1e15` など）は `%.14g` で指数の形になるので、Rust の整数の書き方で代えられるのは 14 桁以下だけである。
4. **呼ぶ費用**: 数字は計測（S1・S9）で取る。設計では、出力の全体を読む `observe`・`through` を 1 回の呼び出しにし、`as_bytes()` で写さずに読む形にした。
5. **控えの型**: TOML から読み戻した数は `Integer` で来る。mlua の `Value` の `PartialEq`（`value.rs` 614 行）は `Integer` と `Number` を値で比べ、文字列をバイト列で比べるので、Lua の `==` と同じ結果になる。`binds` の `false` はそのまま往復する。
6. **借用の間の GC**: `mlua::String::as_bytes()` が返す `BorrowedBytes` は元の `String` を借りていて、その間は文字列への参照が残る。LuaJIT の GC は文字列を動かさないので、借りている間に新しい文字列を作っても読み続けられる。mlua の安全な API の範囲で書ける。
7. **文字列の並べ替え**: LuaJIT の文字列の比べ方は `strcoll` を使わないバイトの比べ方で、Rust の `&[u8]` の順と同じになる。`appearance.lua` で結果が `pairs` の順に左右される所は無い（集めてから必ず並べ替えるか、真偽だけを返す）。

### 9.2 7.1 の判断の決め方（設計書に書いた仮定）

| 判断 | 設計の仮定 | 理由 |
|------|-----------|------|
| 1. 進め方の案 | 案 C（表を触らない計算は Lua 無しで、表の手順は `Table` のまま） | 表の同一性を案 A と同じに守り、タグの読み取りと分類は Lua 無しで単体テストできる。要件 4.1・5.1 の「Rust の単体テスト」は `#[cfg(test)]` の中で `Lua::new()` を使うテストも含むと読んだ |
| 2. 殻の形 | 殻 2（アクターの欄を殻が Lua で読む） | Rust の中から `__index` の関数を呼ばない。7.2 を構造で守れる |
| 3. 名前の置き方 | 下位の表 `_internal` 1 つ | 内部用と分かり、替え玉に写すキーが 1 つで済む（OPEN QUESTION 1） |
| 4. 引数の受け方 | `Value` で受けて型を確かめる。文字列は `as_bytes()` で借りる | mlua の `String` の型変換は数を文字列に変え、Lua でエラーだった引数が通ってしまう |
| 5. `tag_at` の前提の外 | 整数でない `i` はエラー、範囲の外と `\` でない位置は `nil, nil, i + 1`。戻り値の数は写しと同じ | 呼び手は前提の内側だけで呼ぶ（OPEN QUESTION 2） |
| 6. UTF-8 でないバイト列 | `regex::bytes` と `(?-u)` | 区切りの字が ASCII だけなので UTF-8 のテキストの範囲は変わらず、不正なバイトは写しと同じく 1 バイトずつ読む。S3 で写しと照合する |
| 7. `lua_test.mocks` | 殻が読み込みの時に掴む＋替え玉に本物の `_internal` を入れる | 殻を替え玉の後に初めて読むテスト（1.8）でも動く（OPEN QUESTION 3） |

### 9.3 まとめ方（synthesis）

- **一般化**: 3 つの部品が共通に要るのは「位置を固定したタグの読み取り」と「Lua の `..` と同じ文字列化」の 2 つだった。どちらも `tag.rs` に 1 つずつ置き、`appearance.rs`・`actor_style.rs` と後の `sakura-build-in-rust` が使う。インターフェースは `TagUnit` の構造体 1 つにした。
- **作るか使うか**: タグの読み取りは既存の `SAKURA_TAG_PATTERN` と `regex` を使い、新しい読み手を書かない。数の表記は LuaJIT の `coerce_string` を使い、`%.14g` を書き直さない。計測は `criterion` を入れず `Instant` で測る（前例の `parse_speed_test.rs`）。
- **削ったもの**: 表を Rust の構造体へ読み直す層（案 B）、キャプチャつきの正規表現の 2 つ目、殻ごとの下位の表 3 つ、計測の `#[ignore]` の版と debug の版の 2 本立て。

### 9.4 危険と手当て

- **数の表記のずれ**: 数を文字列にする所を全部 `coerce_string` に通す。`tag_test.lua` で端の値（`inf`・`nan`・`1e15`・`-0`）を移す前に特性化する。
- **不正なバイト列**: S3 で Lua の写しと Rust を同じ入力で照合してから、S6 で写しを消す。
- **テストの準備のスタブ**: S4 でスタブと `mocks.lua` を先に直し、最初の殻（S5）の時点で落ちないようにする。
- **x86 の整数**: スポットの番号・値を `Value` のまま扱い、`2^33` のスポットと `2^40` の数を `cfg(target_pointer_width)` で期待を分けて両方で確かめる。
- **`.claude/skills/` への書き込み**: references の作り直しと `testing-lint.md` の直しが拒まれたら、回避策を探さずに開発者に許可を求める。

## 10. 設計の調べ物（2026-12-18・組み立て本体を足した設計）

- **調べ方**: 既存のコードへの組み込みなので、外の調べ物はしていない。`sakura_builder.lua`・`cue_render.lua`・`pasta/act.lua`・`pasta/cue.lua`・`pasta/cue_state.lua`・`pasta/failure.lua`・`pasta/baseware.lua` と、`crates/pasta_lua/src/sakura_script/` の全部、手元の mlua 0.12.2 のソース、テストの準備（`tests/common/mod.rs`・`lua_test/mocks.lua`）を読んだ。時間の内訳は、計測のファイルを写した一時のテストで測った（測った後に消した。リポジトリには残していない）。
- **使ったスキル**: `kiro-spec-design`、`japanese-writing`。
- **取り込んだ物**: 取り下げた `sakura-build-in-rust` の brief（`fb23adf5` の 1 つ前のコミットにある）の範囲・制約・申し送り。

### 10.1 時間の内訳（どこが遅いか）

`0b33565e`（3 つの部品を移した時点）の release で、計測の入力の 1 回の中身を分けて測った。負荷テストの机を取らずに測った（機械を分け合う決まりに反していた）。ほかの cargo が動いていたので、全体は下の「計測」の表の数字より 2 割ほど遅い（x64 208 µs、x86 280 µs）。割合を見るための数字で、記録にも合否にも使わない。机を得た数字は、設計の S12・S16・S19・S26 で取り直す。

| 中身 | x64 | x86 | 測り方 |
|------|-----|-----|--------|
| Lua の組み立ての計算だけ | 35〜39 µs | 40 µs | `talk_to_script` と `_internal` の関数を、1 回目に録った答えを順に返す関数に替えて回した |
| `talk_to_script` 8 回 | 90 µs | 129 µs | 1 回目に録った引数で、本物を呼び直した |
| うちトークナイザ（`Tokenizer::tokenize`） | 43 µs | 63 µs | 同じ 8 つのテキストを Rust から直接呼んだ |
| うちウェイトの挿入（`insert_waits`） | 6 µs | 9 µs | 同上（トークナイザとの差） |
| うち改行（`break_lines_impl`。`budoux` なし） | 12 µs | 15 µs | 同上 |
| うちアクターの設定の読み取り（8 回） | 18 µs | 20 µs | Lua から、アクターあり・なしで呼んだ差 |
| ほかの `_internal` の 52 回 | 約 80 µs | 約 110 µs | 全体からの残り |
| 行き来そのもの（60 回） | 13〜17 µs | 20 µs | 空の文字列の `tag_arg` を 10 万回呼び、1 回 0.22〜0.33 µs |

1 回の組み立てで Lua が Rust を呼ぶ回数は 60 回だった（`talk_to_script` 8・`appearance_observe` 11・`style_through` 11・`tag_at` 11・`appearance_restore` 5・`style_switch` 5・`tag_num` 4・`tag_bang` 3・`appearance_new` 1・`style_new` 1）。

分かったこと:

- 要件の入力は「タグの単位ごとに Lua と Rust を行き来するため」と見ていたが、行き来そのものは全体の 1 割に満たない。3 つの部品を移して遅くなった分（x86 で 47 µs）は、行き来の 20 µs と、引数と戻り値を Lua の値に作り直す費用と見られる。
- 全体の半分近くは、移す前からある `talk_to_script` の中の Rust の計算である。トークナイザだけで全体の 2 割を超える。`Tokenizer::tokenize` は、クラスタごとに `String` を作り（`Token.text`）、分類のたびに先頭の字の `String` を作り、`HashSet<String>` を最大 12 回引く。`break_lines_impl` は、`budoux` の無いアクターでも文字列を読み直してクラスタに分ける。`resolve_wait_values` は、台詞 1 つごとにアクターの表を 10 回引き、欄が無いたびにエラーの値を作って捨てる。
- 組み立てを Rust へ移すだけでは、無くなるのは Lua の計算（35〜40 µs）と行き来と値の作り直しで、見込みは 1.4 倍ほどにとどまる。2 倍には、台詞の変換の中を速くすることが要る。設計では S14〜S16 に入れ、早い段で数字を確かめる。
- 見込みは設計書の「Performance & Scalability」に書いた。x64 は届く見込み、x86 は境目である。

### 10.2 Lua の組み立てが途中で呼んでいた Lua の関数と、値の渡し方

| 呼んでいた物 | 読む先 | 設計での渡し方 |
|--------------|--------|----------------|
| `CUE_STATE.get(key)` | `pasta.store` の `cue_state` の表 | 表そのものを殻が渡し、Rust が `raw_get` で引く |
| `CUE_STATE.volume(区分)` | `pasta.save` の予約名（範囲の外は 100） | `pasta.save` の表を殻が渡し、Rust が同じ規則で `raw_get` で読む。描画が引く区分は `曲`・`効果音` の 2 つだけである |
| `CUE_STATE.key_of` | 引数だけ | Rust に写す |
| `BASEWARE.is_areka()` | `pasta.save` の予約名 | `pasta.save` の表から Rust が同じ規則で読む。作者の関数へ渡す `baseware` はモジュールの表を渡す |
| `FAILURE.notation`（`FAILURE.enabled()`） | `pasta.config` の `[logging] balloon_warning` | 殻が `FAILURE.enabled()` を先に呼んで真偽で渡す（殻が呼ぶ Lua の関数はこれだけ）。種類の名前は `FAILURE.LABEL.CUE_NO_SPOT` を渡し、枠と警告の文言は Rust が作る |
| `FAILURE.is_unregistered_actor(actor)` | `failure.lua` の中の弱い表 | 表を `FAILURE._unregistered` として出し、Rust が `raw_get` で引く |
| `CUE.format_of(name)` | `cue.lua` の中の表 | 表を `CUE._formats` として出し、Rust が `raw_get` で引く |
| `log.warn`・`FAILURE` の `warn` | `@pasta_log` | Rust が文言を戻り値で返し、殻が組み立ての後に出す |
| `APPEARANCE`・`STYLE`・`TAG`・`talk_to_script` | Rust | Rust の関数を直接呼ぶ |

- pasta 自身が `CUE.define_format` で登録している形は無い。登録はテスト（`cue_render_test.lua`・`cue_test.lua`）と作者だけである。pasta の持つ形は `cue_render.lua` の `FORMS` の 11 個と、名前の無い命令の形の 1 つで、全部 Rust へ移す。
- 殻が先に集める値は、組み立ての途中で変わらない（確定と保存は要求の出口で行う）。作者の描画の関数が書き換えたときだけ、Lua の版と違いが出る。

### 10.3 列の計算と字の判定の突き合わせ（要件 15.4）

読んで比べた範囲では、Lua と Rust の 2 つは同じ答えを返す。

| 判定 | Lua | Rust | 比べた結果 |
|------|-----|------|-----------|
| 字を表示するタグ | 名前が `_u`・`_m`・`&` | 単位が `\_u`・`\_m`・`\&` で始まる | 名前は下線 0〜2 個と 1 字なので、頭の一致と名前の一致は同じ単位を選ぶ |
| 中身のある囲み | `literal` が空でない | 長さが 6 を超え、頭の 3 バイトで終わる | `tag_at` は長さ 6 以上で囲みと読み、6 ちょうどは中身が空。同じ |
| 閉じない囲み `\_?` | 名前 `_?` のタグで、囲みでない | 長さが 3 なので偽 | 同じ |
| エスケープ・単位にならない `\` | 台詞（talk）では字、`sakura_script` では字でない | `Token::shows_text` はエスケープを字とする | Rust の側は台詞の変換でしか使わないので食い違わない。1 か所にするときは「台詞の中でだけ字」を別の答え（`Shows::Escape`）にする |
| 次の列 | 名前が `n` | 単位が `\n` ちょうどか `\n[` で始まる | 同じ |
| 最初の列 | 名前が `c` で引数なし | 単位が `\c` ちょうど | 同じ |
| 飛ぶ | 名前が `_l` で引数あり | 単位が `\_l[` で始まる | 同じ |

S17 で `tag.rs` の `shows_of`・`column_move_of` を、今の `sakura_builder.lua` と凍らせた旧版の `read_unit`・`column_move` に突き合わせた（`tag.rs` の `judgements_match_lua_builder`）。入力は `conformance_test.rs` の `CASES` の入力を全部含む `tag.rs` の `CASES` に、`\n[180]`・`\c[char,1]`・`\x`・`\_l[1,2]`・`\_l`・`\_u[…]`・`\_m[…]`・`\_![x]`・`\_?[abc]` を足した物で、台詞（talk）とそれ以外の両方を比べた。単位の位置・次の位置・字を表示するか・列の動きのどれにも違いは無かった。

- 単位にならない `\` は、Lua では名前が無いので `\\`・`\%` と同じく「台詞の中でだけ字」になる。`shows_of` も 1 バイトの `\` を `Shows::Escape` とした。トークナイザはこの `\` をタグにしないので、トークナイザの答えは変わらない。
- 見た目か装いに関わるかの判定（`concern_of`）は、装いの出し直しの判定（引数の無い `\c`・`\x`）をそこへ移した。見た目の記録（`appearance.rs`）は名前と引数で分ける `classify` をそのまま使い、`concern_of` の `Look` も `classify` で決める。


### 10.4 mlua 0.12.2 で確かめたこと

- 持ち主のある `Lua`（`Lua::new`）で記憶の上限が無いとき、`Table::raw_get`・`raw_set` は保護つきの呼び出しを通らず、FFI を直接呼ぶ（`table.rs` 467・490 行、`state/raw.rs` 1078 行）。文字列のキーは呼ぶたびに `lua_pushlstring` で作る。
- `Table::get`（`table.rs` 266 行）は `lua_gettable` と同じ読み方で、メタテーブルの `__index` をたどる。pasta のアクターは `ACTOR_IMPL` を `__index` に持つ表で、`__index` が表なので Lua の関数は呼ばれない。今の `talk_to_script` もアクターをこの読み方で読んでいる。
- Rust の関数が `Err` を返すと、mlua はエラーの値を mlua の型のユーザーデータにして Lua へ投げる。Lua の関数を `Function::call` で呼んで受けたエラーも、文字列でない値は元の値でなくなる。作者の描画の関数のエラーを元の値のまま伝えるには、Lua の `pcall` を Rust から呼んで値を受け取り、殻が投げ直す。
- `Lua::set_hook` と `HookTriggers` は `luajit52` でも使える（`state.rs` 761 行・`debug.rs` 275 行）。LuaJIT は JIT で動いているコードから引き金を呼ばないので、数えるテストは `jit.off()` を先に実行する。
- x86 では `mlua::Integer` が `i32` で、2^31 を超える整数は `Value::Number` で来る。

### 10.5 テストの準備が組み立てに求めること

- `tests/common/mod.rs`（7 つのファイルが使う）と `tests/shiori/event_handler_test.rs` は、本物の `@pasta_sakura_script` の表の `talk_to_script` だけを、テキストをそのまま返す関数に入れ替える。作者向けの `lua_test.mocks` の替え玉も同じである。期待はウェイトの無い出力で書かれている。
- Rust の組み立てが台詞の変換を Rust の中で行うと、入れ替えた関数が使われず、これらの期待が変わる。最初の案は、入れ替えた関数を Rust から呼ぶ道（替え玉の道）だった。検証の指摘（重大 1）で取り下げ、Rust の素通しの変換 `_internal.talk_passthrough` を入れ替え先にして、殻がその関数との同一性だけを見る形にした。要件 1.6 は、スタブを殻が動くように直すことを期待の変更に当たらないと書いている。
- `act_call_restore_test.lua` の `with_wait_builder`（290 行）は、`_internal` の無い表に入れ替えてウェイトを足す関数を使う。新しい殻は `_internal` が無いと読み込みで止まるので、この 2 本は同じ入力と期待のまま Rust の単体テストへ移す。
- `sakura_builder_test.lua`（2904 行から）と `failure_sites_test.lua` は、`@pasta_log` を記録用の表に入れ替えて警告の文言を確かめる。Rust が tracing へ直接書くと記録に入らないので、警告は戻り値で殻へ返す。

### 10.6 Lua の版の端の振る舞い（写すときに揃える所と、揃えない所）

揃える所:

- まとめた並びの要素が文字列のとき、Lua は文字列の添字が `nil` を返すので、エラーにせず種別の無いトークンとして飛ばす（`cue_only` は偽になる）。
- `join_talk` と `joinable_talk` は `tostring(text)` を使うので、`text` が `nil` の台詞は `"nil"` という字としてつながる。
- `string.format("%d", …)` は、整数でない数を 0 へ向けて切り捨てる。
- 並びは `ipairs` と同じに `nil` まで読み、`#` を使う所（`#a ~= #b` など）だけ `raw_len` を使う。
- 作者の描画の関数は、スポットの要る命令でスポットが無いときには呼ばれない。関数の戻り値は 1 つ目だけを使い、仮の値は必ず置く。

揃えない所（Lua はエラーにせずに続けるが、Rust は Lua のエラーにする。どれも pasta のコードからは来ない）:

- `talk`・`sakura_script` の `text` が真偽値で、行の改行が差し込まれたとき（Lua は `"true"` に改行を足した文字列を変換に渡す）。
- `text`・`id` が表・関数のとき（Lua は番地の入った文字列にする）。
- `newline` の `n` が整数でないとき。
- 作者の描画の関数に渡す `default` を、関数の外へしまっておいて描画が終わった後に呼んだとき。Rust の `default` は描画の間だけ使える関数（mlua の `scope`）なので、後で呼ぶと "callback destructed" のエラーになる。Lua の版は後で呼んでも形を返す。`default` は描画の中で既定の形を得るための物で、後で呼ぶ使い方は意図していない。

### 10.7 まとめ方（synthesis）

- **一般化**: 殻が先に集める値は、組み立てと cue の描画で同じなので、`build_env.lua` の 1 か所にした。字を表示するかと列の動きは、単位のバイト列を受ける 2 つの関数（`shows_of`・`column_move_of`）にして、トークナイザ・改行・組み立ての 3 つが使う。台詞の変換は `talk::convert` の 1 つにして、`talk_to_script` と組み立てが使う。
- **作るか使うか**: 3 つの部品の Rust の関数（`appearance::observe`・`restore`、`actor_style::switch`・`through`）は、Lua の表を読み書きする形のまま組み立てから呼ぶ。組み立てのために作り直さない。タグの読み取りは `tag_at` を使う。計測は今のファイルを変えずに使う。
- **削ったもの**: 表を Rust の構造体へ読み直して書き戻す層、cue の文脈と `pending` の Rust の写し、作者の描画の関数のための呼び返しの枠（`pcall` を 1 回呼ぶだけにした）、テストの替え玉を Rust から呼ぶ道。
- **採らなかった案**:
  - 警告を Rust から tracing へ直接書く（Lua のテストの期待を変えずに通せない）。
  - スタブを使うテストの期待をウェイトつきに書き直す（要件 1.6 に反する）。
  - テストの替え玉の `talk_to_script` を Rust から呼ぶ（本番でも入りうる。要件 18.3 の例外に当たらない）。
  - 見た目の記録の表を組み立ての間も Lua の表のまま 1 欄ずつ読み書きする（最初の案。時間の半分近くを占める見込みで、x86 の目標の境目になる）。
  - 作者の描画の関数を mlua の `Function::call` で直接呼ぶ（エラーの値が変わる）。
  - 作者の描画の関数に出会ったら Lua へ戻って呼んでもらい、続きを Rust に戻す（行き来が増え、要件 18 に反する）。
  - 旧版との照合を残し続ける（後に続く spec が出力を変えるので、必ず落ちる）。

### 10.8 危険と手当て

- **2 倍の目標（x86）**: 見込みは境目にある。S14〜S16 の後と S25 の後に数字を見て、足りなければ手当て M1〜M3 を 1 つずつ入れて測る。それでも届かなければ、完了にせず開発者に決めてもらう（要件 9.8）。
- **1 バイトの違い**: 旧版の Lua を基準にした照合を 2 つ走らせる。決まった種の乱数で作った入力（2,000 本）と、全部の Lua のテストが呼ぶ組み立ての全部である。出力のほかに、スポットの表・見た目の記録の表・cue の文脈・列の状態・警告・エラーになったかを比べる。
- **台詞の変換を速くする変更**: 旧版との照合は、台詞の変換を両方が同じ Rust の関数で行うので、ここの違いを見つけられない。速くする前のトークナイザの写しをテストに置き、作った文字列でトークンの並びを突き合わせる。
- **`pairs` の順**: Rust が作る表は欄を Lua と同じ順で入れるが、`pairs` の順まで同じとは限らない。pasta のコードがこれらの表を `pairs` で回して順に頼る所は、調べた範囲では無い。
### 10.9 検証の指摘を受けて直した所（2026-12-18）

設計の検証（`validation-design.md`）は NO-GO だった。開発者の決めた方針（丸ごと Rust に移す・本番の組み立ての途中で Lua を呼ぶのは作者の描画の関数だけ・2 倍以上）に沿って、指摘を全部取り込んだ。

- **重大 1**: 替え玉の道を消し、`_internal.talk_passthrough` を足した（10.5）。
- **重大 2**: 最初の案で手当てに回していた 4 つを、最初から作りに入れた。よく引くキーの作り置き、装いの状態を Rust の値で持つこと、見た目に関わる単位が無ければ `observe`・`through` を呼ばないこと、見た目の記録を Rust の写しで持って終わりに書き戻すことである。組み立ては出力を正規表現で読み直さず、台詞の変換が覚えた単位を渡す。見た目だけの小さな計測（`sakura_look_speed_test.rs`）を S12 に置き、S19 で取り直す。
  - 見た目の記録の計算を 2 つ持たないよう、`appearance.rs` の計算そのものを写しの上に載せ替える。殻は「読む → 計算 → 書き戻す」を 1 回の呼び出しで行う。表の同一性（どの表を作り直し、どの表を残すか）は、写しの「作り直した」の印で Lua の版と同じにする。
  - 覚えた単位を渡す道が、出力を読み直す道と同じ記録になるのは、出力の単位の並びが入力の単位の並びと同じときである。ト書きをつないだ台詞は、置き場を消した後に前後の字がつながって別の単位になりうる（例: `あ\s` ＋ ト書き ＋ `[5]い` は、置き場を消すと `\s[5]` と読める）。装いを差し込んだ出力は、装い（作者が書いた任意のタグ列）に見た目のタグが入りうる。この 2 つと素通しの出力は、Lua の版と同じく読み直す。
- **重大 3**: 台詞の変換の出力と、書き戻された列の状態を S11 でまるごと写し、全部の段で比べる。照合を外した後も残す。台詞の変換を速くする段は 3 つのコミットに分けた。
- **そのほか**: 殻が呼ぶ Lua の関数を `FAILURE.enabled` の 1 つにした（音量とベースウェアは `pasta.save` の表を Rust が読む。`pasta.save` はメタテーブルの無い表を返す）。アクターは `raw_get` で読み、`__index` が表のときだけたどる。Lua を呼ばないことのテストに、Lua の関数を呼ぶ書き方がソースの 1 か所だけであることの確かめを足した。失敗の表記の種類の名前は `FAILURE.LABEL` から渡す。表の同一性の確かめを `spots[n]`・`binds`・`pending` に広げた。
- **測り方**: 時間を測る走らせ方は負荷テストで、机が要る。机を取れるのはコントローラだけなので、測る段では実装者が止まって机を求める。10.1 の数字は机なしで測った物で、取り直すまでの見込みにだけ使う。


### 10.10 見た目と装いだけの時間（机を取って測った、2026-12-18）

`tests/sakura_look_speed_test.rs` で、計測の入力の 1 回の組み立てが呼ぶ見た目と装いの内部用の関数（32 回: `appearance_observe` 11・`appearance_restore` 5・`style_switch` 5・`style_through` 11）を録り、Lua から呼び直した時間。組み立て全体の時間も同じ机で測った。どちらも release で 1 回ずつ。入力は 9.3 まで（台詞の変換を 1 か所にまとめ、トークナイザとウェイトの挿入を速くした後）の作業木。

| ビルド | 見た目と装いだけ | 組み立て全体 |
|--------|------------------|--------------|
| release x86 | 51.3 µs | 165.1 µs |
| release x64 | 38.4 µs | 139.6 µs |

台詞の変換を速くしただけで、組み立て全体は 227.1 → 165.1 µs（x86）、166.8 → 139.6 µs（x64）になった。見た目と装いは組み立て全体の約 3 分の 1（x86 51.3／165.1 µs）で、目標までの残り（x86 75.1 µs・x64 58.6 µs）の約 3 分の 2 にあたる。見た目の状態を Rust に持つタスク 10.1〜10.3（S18）が効く所である。呼び出しは 32 回で、design.md の LookSpeedProbe の 27 回より多い（今の組み立てが実際に呼ぶ回数）。

## 計測

組み立て 1 回の時間（`crates/pasta_lua/tests/sakura_build_speed_test.rs`。3 回測った最短の、1 回あたりの時間）。合否には使わない。最初の段（S1）で移す前の数字を、移し終えた段（S9）で移した後の数字を、同じ機械・同じ入力・同じビルドで書く。

| ビルド | 機械 | 入力（計測のファイルのコミット） | 移す前 | 移した後 |
|--------|------|------------------------------|--------|----------|
| release x86（`i686-pc-windows-msvc`） | Intel Core Ultra 9 185H・Windows 11 Pro 10.0.26300 | `917099e3`（`e3e014d6` に計測のファイルを足したもの）。移した後は同じ計測のファイルで測った | 180.3 µs | 227.1 µs（`0b33565e`） |
| release x64（`x86_64-pc-windows-msvc`） | Intel Core Ultra 9 185H・Windows 11 Pro 10.0.26300 | `917099e3`（`e3e014d6` に計測のファイルを足したもの）。移した後は同じ計測のファイルで測った | 161.7 µs | 166.8 µs（`0b33565e`） |

### 組み立てを丸ごと移した後（タスク 17、机を取って測った、2026-12-19）

入力は `4a968e5a`（`sakura_builder.lua` を殻にし、組み立てを `_internal.build` 1 回にした後）。計測のファイルは変えていない。release で 3 回ずつ走らせた。目標は 9.6 の x86 90 µs・x64 81 µs。

| ビルド | 1 回目 | 2 回目 | 3 回目 | 中央の値 | 移す前との比 | 目標 |
|--------|--------|--------|--------|----------|--------------|------|
| release x86 | 105.8 µs | 107.7 µs | 109.0 µs | 107.7 µs | 1.67 倍 | 届かない |
| release x64 | 72.0 µs | 79.6 µs | 86.4 µs | 79.6 µs | 2.03 倍 | 届く |

同じ机で `sakura_look_speed_test` も 1 回ずつ走らせた（x86 70.9 µs・x64 48.2 µs）。この計測は凍らせた旧版の組み立てで呼び出しを録り直して Lua から呼ぶので、今の組み立ての中身は表さない。タスク 10.4 の記録として残す。x86 が届かないので、design.md の手当て M1 から入れる。

### 手当てを入れた後（タスク 17、机を取って測った、2026-12-19）

上の数字の後に、手当て M1・M2・M3 と、x86 で重い所を減らす直し X1〜X5 を入れた。X1 は字の種類を SipHash の `HashMap` で引くのをやめて二分探索にした。X2 は待ちのタグの確保、X3 はトークンの `Vec` の伸ばし直しをなくした。X4 は cue の描画で表のキーを作り置きにし、X5 は整数を Rust の中で文字列にする。どれも出力を変えない。手当てを 1 つずつ測ってはいない（机を取るたびにほかのセッションが止まるので、まとめて 1 回で測った）。計測のファイルは変えていない。

| ビルド | 1 回目 | 2 回目 | 3 回目 | 中央の値 | 移す前との比 | 目標 |
|--------|--------|--------|--------|----------|--------------|------|
| release x86 | 81.8 µs | 80.8 µs | 84.9 µs | 81.8 µs | 2.20 倍 | 届く（90 µs） |
| release x64 | 63.2 µs | 64.0 µs | 67.3 µs | 64.0 µs | 2.53 倍 | 届く（81 µs） |

同じ机で、入力を変えた内訳も 1 回ずつ測った（コミットしない計測のファイル。どれも 500 回 × 3 の最短）。

| 測った物 | x86 | x64 |
|----------|-----|-----|
| 計測と同じ全部 | 84.5 µs | 61.2 µs |
| `ENV.refresh` だけ | 0.5 µs | 0.4 µs |
| `_internal.build` を直に呼ぶ（`refresh`・`finish` なし） | 77.7 µs | 62.3 µs |
| トークンなし | 3.7 µs | 3.0 µs |
| cue を除く | 58.8 µs | 46.4 µs |
| spot・surface・cue だけ | 55.7 µs | 38.8 µs |
| 台詞だけ（spot 付き） | 44.2 µs | 33.4 µs |

殻の Lua（値を集める・後始末）はほぼ時間を使わない。残りはほとんど Rust の組み立ての中にある。cue 3 つと surface だけの入力が全部の 3 分の 2 ほどかかるので、次に速くするならト書きの描画（cue の表を読む所）が候補になる。
