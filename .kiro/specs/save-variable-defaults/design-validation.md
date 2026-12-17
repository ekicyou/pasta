# 設計レビュー: save-variable-defaults

- 対象: `design.md`（2026-12-18 生成）、`requirements.md`、`research.md`
- 突き合わせたコード: `pasta/save.lua`、`pasta/slot_vars.lua`、`pasta/checkpoint.lua`、`pasta/shiori/event/slot.lua`、`loader/config/mod.rs`・`line_end_wait.rs`、`runtime/factory.rs`・`module_registry.rs`、`code_gen/element_gen.rs`、`pasta_check/src/validate/{config,conditions,report,mod,builtins}.rs`、`validate_parity_test.rs`、`book/src/internals/*.md`
- 判定: **GO**

## 設計レビューの要約

設計は、今の部品（`pasta.save` の最初の `require`、`custom_fields` → `@pasta_config` の道、`line_end_wait` と `cue_alias` の対の形）をそのまま使い、新しい部品は pasta_core の規則 1 つと Lua のモジュール 1 つに絞っている。コードと突き合わせた主張（起動の順番、スロット読込の 2 つの道と `CHECKPOINT.restore` の 2 回の戻し、`save.名前` の生成、`ENGINE_SAVE_VARS` の置き場、`stops_loading` と `engine_save_vars_have_values_after_load`）はどれも事実と合う。実装に進める状態で、下の 3 つは設計の議論で片づければ足りる。

## 重大な指摘（3 つ）

### 指摘 1: requirements.md の TOML の例が、そのままでは読み込みエラーになる

- **中身**: requirements.md の Introduction（`requirements.md:21-23`）は `好感度 = 0` と引用符なしで書く。`toml 1.2.1+spec-1.1.0`（`Cargo.lock:1190`）はこれを構文エラーにする（research.md 10.1 で確かめ済み）。設計は引用符つきに直す前提で書いている（`design.md:12-18`、`design.md:513` の OPEN QUESTION 1）が、requirements.md はまだ直っていない。
- **影響**: グローバル変数の名前はほとんど日本語なので、要件の例を写した作者は全員、英語の TOML の構文エラーで止まる。要件と設計とマニュアルの例が食い違ったまま実装に入る。
- **推奨**: 設計の議論で requirements.md の例（Introduction と D6 の周り）を `"好感度" = 0` に直す。専用の案内は足さない（今のマニュアルも「日本語の名前は、キーを引用符で囲む」と書いている: `book/src/reference/pasta-toml.md:786`・`:892`）。
- **関わる要件**: 1.1、1.2、6.2
- **根拠**: `design.md` の Overview の例と Open Questions 1

### 指摘 2: `execution-model.md` の「永続化」が直す文書の一覧から漏れている

- **中身**: `book/src/internals/execution-model.md:458-462` は、初回の `require` で「既読スキップモードを "切" にし、クリック待ちモード・クリック待ち時間・pasta_volume_* が無ければ既定の値を入れる」と、今の `save.lua` のループをそのまま書いている。設計の Modified Files（`design.md:149`）と Docs の表（`design.md:441-451`）は `internal-modules.md` の「SAVE モジュールの内部」を直すが、この頁を挙げていない。
- **影響**: 実装の後、内部の頁が「pasta の 5 つだけを入れる」と書いたまま残り、`pasta.save_default` と作者の表を説明しない。スロットの消去・読込の後の手当ても内部の頁のどこにも載らない。
- **推奨**: Docs の表に `book/src/internals/execution-model.md`（永続化の「初回の require」の段）を足し、`pasta.save_default.fill` と作者の表を書く。`book/src/lua/script-api.md` の `## SAVE`（703-729 行）に、最初の `require` の時点で既定値が入っていることを 1 文足すかも合わせて決める。
- **関わる要件**: 6.1、6.6
- **根拠**: `design.md` の File Structure Plan（Modified Files のマニュアル）と Components の Docs の表

### 指摘 3: 「書いた順で渡す」と「DeTable は誤りのときだけ読む」が両立しない

- **中身**: `design.md:283` は誤りをキーの間で「渡された順に全部」返すとし、`design.md:355` は「表の行は `DeTable::parse(content)` の順（書いた順）で渡す。`DeTable` は誤りがあるときだけ読む」とする。`toml` は `preserve_order` を付けていない（`Cargo.toml:34`）ので、`custom_fields` の `toml::Table` はキーの名前順になる。誤りがあるかを知るには先に判定を呼ぶ必要があり、その時点では書いた順を持っていない。
- **影響**: 実装者が「毎回 DeTable を読む」「名前順で判定し、誤りがあれば DeTable で並べ直す」のどちらを選ぶかが決まらない。pasta.dll と `pasta_check`（`read_save_defaults(text)`）で誤りの並びがずれうる。一致テストは読み込みの成否しか比べないので、ずれは見つからない。
- **推奨**: 「`toml::Table` で判定し、誤りが 1 つでも在れば `DeTable` を読み、書いた順で判定し直して行を付ける」と 1 行で決め、`pasta_check` も同じ順に並べる。または並びを名前順と決めて、「書いた順」の記述を消す。
- **関わる要件**: 3.6、5.3、5.5
- **根拠**: `design.md` の SaveDefaultRule（Responsibilities）と LoaderSaveDefaultCheck

## 設計の強み

1. **既定値を入れる時点を 1 つの関数と 3 つの呼び出しに絞り、要件 2.6 を構造で守っている。** `SAVE_DEFAULT.fill(target, pred)` を `pasta.save` の本体・`slot_clear`・`slot_load` の 3 か所だけで呼び、`SLOT_VARS.restore` の中では呼ばない。`checkpoint.lua:332` の失敗の戻しが `SLOT_VARS.restore` を通ることまで調べたうえでの判断で、控えの在るスロットは写し `cp.slot` に足すので、頭出しの前（`checkpoint.lua:329`）と `settle`（`checkpoint.lua:297`）の両方に既定値が入り、保存したスロットは変わらない。
2. **pasta.dll と検査の判断を pasta_core の 1 つの関数にまとめ、名前の判定を引数で受けている。** `cue_alias.rs` の前例どおりで、pasta_core に pasta_dsl への依存を足さない。`ENGINE_SAVE_VARS` を pasta_core へ移しても `pasta_check` の公開の道（`validate/mod.rs:37`）は変わらず、`validate_parity_test.rs:1097` の一致テストがそのまま見張りを続ける。Lua の予約語を名前の検査に入れた点も、生成コードが `save.{name}`（`element_gen.rs:35`）と書くことと合う。

## その他の所見（重大でない）

- 要件 3.7 の「保存ファイルを書き換えない」は、辞書の再読込では、前のランタイムの終了の保存（今の振る舞い）が先に走る。設計は「止まった読み込みは何も書かない」と読んでいる（`design.md:479`）。この読み方でよいかを議論で一言確かめ、要件 7.2 のテストは最初の読み込みで確かめると明記するとよい。
- OPEN QUESTION 2〜4 の仮定（日本語の文言、誤りのあるキーも代入済みに数える、`save = 1` は既定値なしとして通す）は、どれも前例か要件の向きに沿っており、推奨案のまま閉じてよい。

## 最終判定

- **判定**: GO
- **理由**: 今の部品と境界に沿った最小の設計で、要件 1〜7 の全項目に部品・テストの割り当てがあり、コードと突き合わせた主張に誤りが無い。上の 3 つは文書と実装の手順の明確さの問題で、構造を変える必要は無い。
- **次の手順**: 設計の議論（`/kiro-design-discussion save-variable-defaults`）で指摘 1〜3 と OPEN QUESTION 1〜4 を閉じ、design.md（と requirements.md の例）を直してから `/kiro-spec-tasks save-variable-defaults` へ進む。
