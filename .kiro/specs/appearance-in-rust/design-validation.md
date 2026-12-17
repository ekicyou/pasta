# 設計の検証: appearance-in-rust

- 対象: `design.md`（2026-12-18 生成）・`requirements.md`（承認済み）・`research.md`・`brief.md`
- 照らしたコード: `pasta/shiori/appearance.lua`（全体）・`actor_style.lua`・`tag.lua`、`sakura_builder.lua`（`tag_at` の 6 か所・`require` の並び）、`pasta/actor.lua`（`ACTOR_IMPL.__index`）、`pasta/shiori/act.lua`・`pasta/cue.lua`・`cue_render.lua`（`TAG` の呼び手）、`src/sakura_script/mod.rs`（`register`）・`tokenizer.rs`（`SAKURA_TAG_PATTERN`）、`scriptlibs/lua_test/mocks.lua`、`tests/lua_unittest_runner.rs`・`tests/lua_specs/init.lua`（読み込みの順）・`act_call_restore_test.lua`・`mocks_test.lua`・`line_newlines_test.lua`、`tests/common/mod.rs`・`shiori/event_handler_test.rs`・`runtime/syntax_test.rs`・`sakura_script/conformance_test.rs`、mlua 0.12.2 の `Value` の `PartialEq` と mlua-sys 0.13.0 の `lua_Integer`

## 設計の検証のまとめ

設計は、表を mlua の `Table` のまま読み書きし、局所関数を 1 対 1 で Rust へ写す形を取っており、表の同一性・`false` と値なし・数のキーを作りの上で守れる。依頼された点（`tag_at` の一致の範囲、数の表記、x86 の整数、テストの読み込みの順、段の戻しやすさ）をコードで確かめ、出力を変える食い違いは見つからなかった。重大な 3 点は、殻と `TAG.num` と `lua_test.mocks` の局所の決め方で、作りを変えずに直せる。

## 重大な問題

### 重大 1: 殻が Lua の版の早い戻りより先にアクターの欄を読む

- **問題**: 殻の形（`APPEARANCE.observe` の例）は、`actor.name` を読んでから Rust を呼ぶ。Lua の版は `text` に `\` が無ければ `actor` に触らずに戻る。`STYLE.through` も、Lua の版は `not state.any or not actor` で先に `s` を返すが、殻は `actor and actor.font` を先に読む。設計自身も「Lua の版がエラーにしなかった入力でもエラーになりうる」と仮定に書いている。
- **影響**: 今の呼び手（表か `nil` だけを渡す）の出力は変わらない。ただし 2.6・7.3 の約束（Lua でエラーにならなかった入力はエラーにしない）を殻の側で崩す。また、装いの無いゴーストでは `through` が毎回 Lua から Rust へ渡り、`\` の無い台詞の `observe` も毎回 Rust へ渡る。
- **提案**: 殻に Lua の版の 2 つの戻りを残す。`observe` は `if not text:find("\\", 1, true) then return end` を、`through` は `if not state.any or not actor then return s end` を、アクターの欄を読む前に置く（各 1 行）。これで評価の順が Lua の版と同じになり、仮定を消せる。`shell_contract_test.lua` に「`observe(state, false, nil, "abc")` と `through({ any = false }, 5, 0, "x")` がエラーにならない」を足す。
- **要件**: 1.1, 2.6, 7.3
- **根拠**: design.md「内部用の関数の一覧」の殻の形のコードと直後の 2 つ目の箇条（**仮定**）、`appearance_observe`・`style_through` の行

### 重大 2: `TAG.num` に文字列を渡したときの決め方が Lua の版と違う

- **問題**: `tag_num` の行は「`n: number`（または数に直せる文字列）」、テストの節は「数の文字列で Lua の `TAG.num` と同じ文字列」と書く。Lua の版では、`math.floor("3.0")` は 3 になるが、`"3.0" == 3` は偽（Lua の `==` は文字列と数を変換しない）なので、`tostring("3.0")` がそのまま返る。数に直せる文字列は、受け取った文字列が変わらずに返り、数に直せない文字列は `math.floor` でエラーになる。設計の文面どおり `coerce_number` で数に直してから書くと、`"3.0"` が `"3"`、`"0x10"` が `"16"` になる。
- **影響**: 今の呼び手（`cue.lua` は `type(v) == "number"` で分け、`cue_render.lua` は `e.spot` の数を渡す）の出力は変わらない。作者のスクリプトが文字列で呼ぶと出力が変わり、2.3 の「同じ引数・同じ戻り値」を崩す。S2 の特性化に `"3"` しか入れなければ、違いをテストで見つけられない。
- **提案**: `tag_num` の規則を「数は `integer_decimal`、だめなら `coerce_string`。文字列は `coerce_number` で数に直せればその文字列をそのまま返し、直せなければ Lua のエラー。ほかの型はエラー」と書き直す。`tag_test.lua`（S2）に `"3.0"`・`" 5 "`・`"0x10"`・`"abc"` を足す。
- **要件**: 2.3, 6.3, 1.5
- **根拠**: design.md「内部用の関数の一覧」の `tag_num` の行、「TagCore」の `TAG.num` の箇条、「Testing Strategy」の `tag.rs` の 2 つ目の箇条

### 重大 3: `lua_test.mocks` が本物の `_internal` を読み込みの時の 1 回だけで取る

- **問題**: 設計は、`mocks.lua` が読み込みの時に `package.loaded["@pasta_sakura_script"]._internal` を掴むとする。pasta のテストでは、`lua_test.mocks` を最初に読むのが `mocks_test`（`init.lua` の並びで `sakura_builder_test` より後）で、その時は本物が入っているので通る（確かめた）。しかし `mocks.reset()` は `package.loaded["@pasta_sakura_script"]` を `nil` にするので、その後に `lua_test.mocks` を読み直す作者のテスト（テストごとに `package.loaded` を掃除する作りなど）では `_internal` が取れない。その後に殻を初めて読むと、すべて読み込みでエラーになる。作者が `install({ sakura_script = … })` に渡した表へ `_internal` を書き足すか（OPEN QUESTION 3）も、同じ口の決め事である。
- **影響**: 1.8 の「作者のテストが替え玉に入れ替えても、エラーを出さずに同じ結果」が、`lua_test.mocks` を読む時期に左右される。壊れたときの文言は殻のエラー（「`_internal` が無い」）で、原因の `mocks` の読み直しまでたどりにくい。
- **提案**: `mocks.lua` は、読み込みの時に加えて、`install()`・`reset()` の頭でも「今の `package.loaded` の表が `_internal` を持てば覚え直す」ようにする（上書きする前に取る）。覚えた物が無いまま `install()` を呼んだときは、殻の読み込みより前に `mocks` の側で分かる文言のエラーにするか、`testing-lint.md` に「`lua_test.mocks` は `reset()` の前に読む」と書く。作者の替え玉への書き足し（OPEN QUESTION 3）は、書き足す案で決めてよい（作者が `_internal` を知らずに済む）。
- **要件**: 1.8, 1.6, 11.4
- **根拠**: design.md「TestScaffolding」の `mocks.lua` の箇条（**仮定**）、「Open Questions / Risks」の 3 と最後の「替え玉」の箇条

## 確かめたこと（重大でない点）

- **`tag_at` の一致の範囲**: `(?-u)` のバイト単位の読みと Lua の写しは、UTF-8 でないバイトを含めて同じ範囲になる。区切りの字はすべて ASCII で、`\\.` が `\` ＋ 1 バイトを取っても、残りの継続バイトは `[^\]\\,]` に一致するので終わりの位置は変わらない。囲み・エスケープ・`[spb]` ＋ 数字・`w` ＋ 1〜9・`_` 0〜2 個・閉じない引用の扱いも、Lua の写しと同じ範囲になる。実装では `\A` を効かせるため、`find_at(s, i)` でなく `&s[i..]` に一致させる（regex の `find_at` では `\A` は位置 0 にしか一致しない）。S3 の照合で取り違えはすぐ分かる。
- **`tag_at` の前提の外（OPEN QUESTION 2）**: 呼び手の 6 か所（`has_text`・`script_shows_text`・`clear_span`・`ends_with_lone_backslash`・`read_unit`・`author_wait_at`）、`actor_style.lua`、`appearance.lua` の中、`line_newlines_test.lua`、`conformance_test.rs` は、どれも位置の字が `\` だと確かめてから呼ぶ。`nil, nil, i + 1` に変えても、今の出力とテストは変わらない。戻り値の数（囲みは 4、ほかは 3）も写しと同じにできる。
- **数の表記**: 連結と `tostring` を `coerce_string` に任せる方針で、LuaJIT の `%.14g`・`inf`・`nan` とずれない。`string.format("%d", n)` は x86 の LuaJIT 2.1 でも 64 ビットで書くので、`integer_decimal` と同じになる。
- **x86 の整数**: mlua-sys 0.13.0 の `lua51`（LuaJIT）では、`lua_Integer` が x86 で `i32` になる。mlua の `Value` の `PartialEq` は `Integer` と `Number` を値で比べるので、x86 で `2^33` のスポットや TOML の控えの値を同じに扱える。
- **テストの読み込みの順**: 殻は `sakura_builder_test` までに読まれ、その時は `lua_unittest_runner.rs` が登録した本物の `@pasta_sakura_script` が入っている。`lua_specs` の読み直しの並び（`RELOAD`・`SHIORI_RELOAD` ほか）は、どれも殻を消さない。`act_call_restore_test.lua` は `sakura_builder` だけを読み直すので、殻は本物を掴んだまま残る。`runtime/syntax_test.rs` は本物の `register` を使うので直さなくてよい。
- **表を作り直す所**: Data Models と AppearanceCore の「作り直す」の一覧は、`reset_category` の `{ [""] = 0 }`、`record_bind` の `t or {}`・`ac.order or {}`・`order` の新しい表を挙げていない。「局所関数を 1 対 1 で写す」を規則とし、一覧は例と読む。Lua では `0` が真なので、`rec[q] or rec[""]`・`cur and (1 - cur)` を写すときに `0` を偽に扱わない。
- **段の戻しやすさ**: S5 で `tag.lua` を殻にすると、`conformance_shows_text` の空のスタブ（`sakura_builder` → `cue_render` → `tag` と読む）が落ちる。このスタブの直しは S6 でなく S4 に入れる（Migration Strategy の表の S4 に明記する）。
- **計測**: `#[ignore]` を付けずに debug の CI で走らせるので、回す回数を小さく決めておく（CI の時間を延ばさない）。

## 設計の強み

1. **表を Rust の構造体に読み直さない**: 記録の表・トークン・控えを `raw_*` で直接読み書きし、局所関数を同じ名前で 1 対 1 に写すので、表の同一性・`false` と値なし・数のキーが作りの上で Lua の版と同じに残る。アクターの欄は殻が Lua で読み、Rust は `__index` を呼ばないので、7.2 も作りで守れる。
2. **写しを消す前に照合する段の並び**: 計測と特性化を先に置き、S3 で Lua の写しと Rust の `tag_at` を同じ `CASES` と不正なバイト列で突き合わせてから S6 で写しを消す。各段が 1 コミットで、殻と Rust を同じコミットに入れるので、どの段でも `git revert` で戻せる。

## 最終の判定

- **判定**: GO
- **理由**: 作りの食い違い・要件の抜けは無く、出力を 1 バイトも変えない根拠（`SAKURA_TAG_PATTERN` の 1 つの正規表現、`coerce_string`、`raw_*` で表をその場で書き換える層）がコードと合っている。重大の 3 点は、殻の 2 行・`tag_num` の規則の 1 文・`mocks.lua` の取り方の決め事で、設計のディスカッションで閉じられる。
- **次の手順**: 設計のディスカッション（`/kiro-design-discussion appearance-in-rust`）で重大の 3 点と OPEN QUESTION 1〜6 を決め、design.md に反映してから `/kiro-spec-tasks appearance-in-rust` へ進む。
