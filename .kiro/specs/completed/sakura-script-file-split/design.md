# 技術設計: sakura-script-file-split

## Overview

**Purpose**: 大きい Rust のソースを、動きを変えずに役割ごとのファイルへ分ける。直したい役割のファイルだけを開けば、その全体を見渡せるようになる。

**Users**: pasta の開発者と、pasta のコードを直す AI が使う。ゴーストの作者とプレイヤーから見える変化は無い。

**Impact**: `appearance.rs`（本体 1,422 行）を 6 個、`builder.rs`（本体 1,472 行）を 6 個のファイルに分け、19 個のファイルのテストをソースの隣へ出し、写しの関数を新しい `value.rs` にまとめる。本体が 1,400 行を超えるファイルは無くなり、分けた後のファイルはいちばん大きい物でも本体が 508 行になる。

この文書で「試作」と書くのは、リポジトリの写しで分割を最後まで行った物のことである。**行数・見える範囲の一覧・テストの数は、断りが無ければ試作で測った値である**（2026-12-22。元は `2dd1ead` のソース）。実装のときに `cargo fmt` の折り返しや `use` の書き方で数行ずれてよい。守る値は「本体 600 行以下」である。

### Goals

- `appearance.rs` と `builder.rs` を分けた後のファイルが、どれも本体 600 行以下になる。
- 対象の 19 個のファイルが、同居のテストを持たなくなる。
- 4 種類の写しの関数の定義が、`sakura_script/` に 1 つずつになる。
- 出力・エラーの文言・公開の API・テストの期待値が変わらない。

### Non-Goals

- 処理の中身の書き換え、長い関数（`actor_group` 155 行など）の分割、速くする直し。
- `cue_render.rs`・`search/context.rs` と、本体が 600 行を超えるほかの 5 個の、本体の分割。
- テスト専用のファイルを小さく分けること。
- `novel-areka-output` など、後の spec のための口を用意すること。

## Boundary Commitments

### This Spec Owns

- `crates/pasta_lua/src/sakura_script/` の `appearance.rs`・`builder.rs` の本体の置き場所と、分けた後のファイルごとの役割。
- 対象の 19 個のファイルのテストの置き場所。
- 値の読み取りの共通の関数 `truthy`・`is_str`・`index`・`number_of` の定義（`sakura_script/value.rs`）。
- `only_cue_render_calls_back_into_lua` が読むファイルの範囲。
- 600 行の数え方（`structure.md`「ファイルサイズ方針」）と、移したファイルを指す文書の記述。

### Out of Boundary

- 移す関数の中身。直したい所を見つけても、この spec では直さない。
- 公開の API と、`_internal` の関数の名前・引数・戻り値。
- `only_cue_render_calls_back_into_lua` の期待値・探す文字列・`before_tests` の判定。
- 全体が 600 行以下のファイル（`actor_style.rs`・`talk.rs`・`link.rs`・`sakura_script/mod.rs`）に同居しているテスト。
- `roadmap.md` の記述。完了のときに `/kiro-complete` が直す。

### Allowed Dependencies

- 外部のクレートは足さない。`sakura_script/` の外のモジュールへの依存も増やさない。
- 新しいファイルどうしの依存は、「ファイルの間の依存」の表の向きだけにする。
- 子のファイルは、`sakura_script/` 直下の `tag`・`value`・`builder_text`・`talk`・`cue_render`・`link`・`actor_style`・`wait_inserter`・`appearance` を、今の `appearance.rs`・`builder.rs` が使っていた範囲で使う。

### Revalidation Triggers

- 分けた後のファイルの名前か役割が変わった → `structure.md` の木、`talk-output.md` の表、`actor-enter-contract` の `brief.md` を直す。
- `scene-anchor-link` の後に `builder.rs`・`appearance.rs`・`grouping.rs` を変える spec が先に `main` へ入った → 行数と移す項目を測り直す。
- 分けた後のファイルが本体 600 行を超える見込みになった → 開発者に確かめてから、割れ目を決め直す。

## Architecture

### Existing Architecture Analysis

- `builder`・`appearance` は `sakura_script/mod.rs` の private な `mod` である。外から指すコードは無いので、分けても公開の API は変わらない。
- `code_gen/` は、`mod.rs` に型を置き、`impl` をファイルをまたいで分け、ほかのファイルから呼ぶ関数に `pub(super)` を付けている。`Build` と `LookMirror` も同じ形で分ける。
- テストを隣に出す形 `#[cfg(test)] #[path = "<name>_tests.rs"] mod tests;` は、すでに 19 か所で使っている。
- 子のモジュールから、親の private な項目と欄が見える。`Build`・`BuildEnv`・`BuildBufs`・`ActorLook` を `mod.rs` に置くので、これらの欄の見える範囲は広げない。

### Architecture Pattern & Boundary Map

型と流れを `mod.rs` に置き、役割ごとの子のファイルに `impl` と関数を分ける。

```mermaid
graph LR
    subgraph appearance
        AMod[mod]
        Restore[restore]
        Dressup[dressup]
        Observe[observe]
        Mirror[mirror]
        KindFile[kind]
        AMod --> Restore
        AMod --> Mirror
        AMod --> KindFile
        Restore --> Dressup
        Restore --> Mirror
        Restore --> KindFile
        Dressup --> Mirror
        Observe --> Mirror
        Observe --> KindFile
    end
    subgraph builder
        BMod[mod]
        Entry[entry]
        Emit[emit]
        Spots[spots]
        Convert[convert]
        Values[values]
        BMod --> Entry
        BMod --> Emit
        BMod --> Spots
        BMod --> Convert
        BMod --> Values
        Entry --> Convert
        Entry --> Values
        Emit --> Convert
        Emit --> Values
        Spots --> Values
        Convert --> Values
    end
    BMod --> AMod
    Spots --> AMod
    Emit --> AMod
    Entry --> AMod
```

### ファイルの間の依存

| ファイル | 使ってよい同じディレクトリの項目 |
| -------- | -------------------------------- |
| `appearance/kind.rs` | 無し |
| `appearance/mirror.rs` | `mod.rs` の `is_empty_string` |
| `appearance/dressup.rs` | `mirror.rs`、`mod.rs` の `is_empty_string` |
| `appearance/observe.rs` | `kind.rs`、`mirror.rs` |
| `appearance/restore.rs` | `kind.rs`、`mirror.rs`、`dressup.rs`、`mod.rs` の `ActorLook`・`is_empty_string`、`observe.rs` の 2 つのメソッド（`record_bind`・`reset_category`。`self` から呼ぶ） |
| `builder/values.rs` | 無し |
| `builder/convert.rs` | `values.rs`、`mod.rs` の `BuildBufs` |
| `builder/spots.rs` | `values.rs`、`mod.rs` の `Build` と `BuildEnv`（`self.env` から使う） |
| `builder/emit.rs` | `values.rs`、`convert.rs`、`mod.rs` の `Build` と、`self` から呼ぶ `spots.rs` のメソッド |
| `builder/entry.rs` | `values.rs`、`convert.rs`、`mod.rs` の `Build`・`BuildEnv` |

- 図の矢印は、`use` での依存を表す。子が親の型を使う向き（`Build` など）は図に描いていない。
- `value.rs` は `tag.rs` の `type_error` を、`tag.rs` は `value.rs` の `number_of` を使う。互いに使う関係は `tag.rs` と `appearance` の間に今もあり、同じクレートの中なので問題は無い。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 言語 | Rust（今のツールチェーン） | モジュールの分割 | 新しい依存は無い |
| Lua の実行 | mlua（今の版） | 変わらない | — |
| 検査 | `cargo test`・`cargo clippy`・`cargo fmt`、`book/tools/` の `link-check.mjs`・`gen-skill-refs.mjs` | 動きと文書の確認 | 今ある道具だけを使う |

## File Structure Plan

### 分けた後のディレクトリ

```text
crates/pasta_lua/src/sakura_script/
├── value.rs                  # 新規。値の読み取りの共通の関数
├── appearance/               # appearance.rs から
│   ├── mod.rs
│   ├── kind.rs
│   ├── mirror.rs
│   ├── dressup.rs
│   ├── restore.rs
│   ├── observe.rs
│   ├── appearance_tests.rs   # 今の tests
│   └── mirror_tests.rs       # 今の mirror_tests
└── builder/                  # builder.rs から
    ├── mod.rs
    ├── values.rs
    ├── convert.rs
    ├── spots.rs
    ├── emit.rs
    ├── entry.rs
    └── builder_tests.rs
```

### 共通の関数（`value.rs`、本体 28 行）

役割の 1 行: `//! Lua の値の読み取りのうち、組み立ての複数のファイルが使うもの。`

| 関数（どれも `pub(super)`） | まとめる元 | 呼ぶ側の変更 |
| --------------------------- | ---------- | ------------ |
| `truthy(v: &Value) -> bool` | `builder.rs`・`appearance.rs`・`cue_render.rs`・`actor_style.rs` の `truthy`、`grouping.rs` の `is_truthy` | `grouping.rs` は呼ぶ名前を `truthy` に変える |
| `is_str(v: &Value, s: &str) -> bool` | `cue_render.rs` の `is_str`、`grouping.rs` の `type_is` | `grouping.rs` は呼ぶ名前を `is_str` に変える |
| `index(v: &Value, key: impl IntoLua) -> mlua::Result<Value>` | `appearance.rs`・`cue_render.rs` の `index` | `use` だけ |
| `number_of(v: &Value) -> Option<f64>` | `cue_render.rs`・`tag.rs` の `number_of` | `use` だけ |

`appearance.rs` の `is_str(v: &Value, s: &[u8])` は、まとめずに `appearance/restore.rs` へ private のまま移す。`restore.rs` は `value::is_str` を `use` しない。

### `appearance/`

行数は本体の行数である。

| ファイル | 行数 | 役割の 1 行（`//!`） | 持つ項目 |
| -------- | ---- | -------------------- | -------- |
| `mod.rs` | 147 | 見た目の記録（サーフェス・着せ替え）の入口: 出力した文字列からの更新・復旧・全部書きと、Lua へ見せる関数の登録。 | `is_empty_string`・`new_state`・`observe`・`lua_observe`・`ActorLook`・`restore`・`write_all`・`lua_restore`・`lua_write_all`・`register_internal`。再公開: `classify`、`Key`・`LookMirror`・`look_keys`、`Leading`・`scan_leading_text` |
| `kind.rs` | 63 | 見た目に関わるタグの見分けと、bind の引数の読み取り。 | `TagKind`・`BindSpec`・`surface_id`・`is_scope`・`is_bind`・`classify`・`parse_bind` |
| `mirror.rs` | 439 | 見た目の記録の表の写し。触った欄だけを読み、変えた欄だけを書き戻す。 | `KeyId`・`Key`・`LookKeys`・`look_keys`・`Node`・`Item`・`Tab`・`LookMirror` の型と、`LookMirror` の `open`・`flush`・`spot_entry`・`actor_entry`。テスト: `mirror_tests.rs` |
| `dressup.rs` | 287 | 着せ替えの計算: アクターの既知の着せ替えの並びと、スポットの着せ替えとの違い。 | `Ac`・`Rec`（とその `impl`）・`default_parts`・`dressup_categories`・`known_dressup`・`dressup_differs`・`spot_parts`・`stripped_differs`・`worn_only_now`・`sort_like_lua` |
| `restore.rs` | 320 | アクターが替わったときに外見を戻すタグ列と、外見を全部書くタグ列。 | `is_str`・`Leading`・`scan_leading_text`・`leading_tags`・`default_surface`・`push_tag`・`push_bind`・`leading_explicit_binds`、`LookMirror` の `ac`・`restore`・`restore_surface`・`restore_dressup`・`emit_dressup`・`write_all` |
| `observe.rs` | 209 | 出力した文字列を読んで、見た目の記録の写しを更新する。 | `LookMirror` の `observe_text`・`observe_units`・`observe_bind`・`bind_value`・`record_bind`・`reset_category` |

- `mod.rs` の 1 行は、今の「…出力した文字列から更新する。」が `observe.rs` の役割になるので書き換える。
- `appearance_tests.rs` のテストは入口から通すものが多いので、分けずに `mod.rs` の隣に置く。
- テスト用の `Node::value`（`#[cfg(test)]`）は、`Node` と一緒に `mirror.rs` へ移す。

### `builder/`

| ファイル | 行数 | 役割の 1 行（`//!`） | 持つ項目 |
| -------- | ---- | -------------------- | -------- |
| `mod.rs` | 508 | （今の 1 行目のまま）さくらスクリプトの組み立て: まとめたトークン列を読み、文字列を組み、スポットの表と見た目の記録を書き換える。 | `BuildEnv`・`BuildBufs`・`Build` の型、`Build` の `new`・`release`・`finish`・`write_back`・`export_columns`・`run`・`columns`・`note_cue`・`group`・`actor_group`・`read_inners`、`register_internal` |
| `values.rs` | 193 | トークン・設定・アクターの表からの値の読み取り。 | `actor_field`・`Kind`・`Bytes`・`text_of`・`seams_of`・`Inner`・`ratio`・`number`・`string_of`・`table_or_none` |
| `convert.rs` | 143 | 台詞の変換の受け渡しと、組み立てが使う本物の変換。 | `TalkIn`・`Convert`・`RealTalk` |
| `spots.rs` | 184 | 話者の切り替えと、スポットごとの状態。 | `ActorInfo`・`Tail`・`SpotState`・`leading_of`、`Build` の `assign_spot`・`clear_spots`・`actor_info`・`find_spot`・`spot_entry`・`column`・`switch` |
| `emit.rs` | 383 | トークンの文字の書き出し。 | `Emit`・`head2`・`LUA_MAX_STR`・`newlines`・`next_slot`、`Build` の `put_break`・`render_cue`・`token_text`・`emit`・`emit_text`・`emit_known`・`emit_reread`・`through`・`speaker_name`・`observe` |
| `entry.rs` | 133 | 組み立ての入口（`_internal` の `build`・`speaks`・`last_choice_timeout`）。 | `build`・`each_inner`・`speaks`・`last_choice_timeout` |

- `mod.rs` の `//!` の 2 段落目（表は `raw_get` で読む、という決まり）は、子のファイル全部に当たるので残す。
- `leading_of` は `spots.rs` に置く。呼ぶのは `switch` だけなので private のままで済み、`values.rs` が `appearance` に依存しなくなる。
- `register_internal` は `mod.rs` に残す。`appearance/mod.rs` と同じ置き方になり、`pub(super)` のまま変えずに済む。

### 見える範囲の変更

次の項目に `pub(super)` を付ける。1 つずつ外してコンパイルし、どれも要ることを確かめた。テストのためだけに広げる項目は無い。`pub(crate)` と `pub(super)` が付いていた項目は、今の指定のまま移す。

| ファイル | 型と関数 | 欄 |
| -------- | -------- | -- |
| `appearance/mirror.rs` | `Node::plain`、`Tab` の `of`・`or_new`・`spot_effective`・`spot_after_wear`、`LookMirror` の `spot_entry`・`actor_entry` | `LookMirror` の `keys`・`root` |
| `appearance/dressup.rs` | `Ac`・`Ac::rec`・`Rec`・`Rec::get`・`Rec::is_false`・`dressup_categories`・`known_dressup`・`dressup_differs`・`spot_parts`・`stripped_differs`・`worn_only_now` | — |
| `appearance/restore.rs` | `leading_tags` | — |
| `appearance/observe.rs` | `LookMirror` の `record_bind`・`reset_category` | — |
| `builder/values.rs` | `actor_field`・`Kind`・`Kind::of`・`Kind::is_text`・`Bytes`・`text_of`・`seams_of`・`Inner`・`Inner::line`・`ratio`・`number`・`string_of`・`table_or_none` | `Inner` の `t`・`kind`・`text`・`seams` |
| `builder/spots.rs` | `ActorInfo`・`Tail`・`SpotState`、`Build` の `assign_spot`・`clear_spots`・`actor_info`・`find_spot`・`spot_entry`・`column`・`switch` | `ActorInfo` の `name`・`font`、`SpotState` の `key`・`has_text`・`tail`・`column` |
| `builder/emit.rs` | `Emit`、`Build` の `put_break`・`render_cue`・`emit`・`observe` | `Emit` の 9 個全部 |
| `builder/entry.rs` | `build`・`speaks`・`last_choice_timeout` | — |

合計は、型と関数が 52 個、欄が 21 個である。クレートの外へは 1 つも広げない。

### テストを出すファイル

どれもソースの隣に `<name>_tests.rs` を作り、ソースには宣言 3 行だけを残す。

| クレート | ファイル |
| -------- | -------- |
| `pasta_lua`（13） | `sakura_script/` の `builder`・`appearance`・`cue_render`・`builder_text`・`wait_inserter`・`line_breaker`・`tag`・`tokenizer`・`grouping`、`search/context`、`logging/` の `registry`・`logger`、`runtime/searcher` |
| `pasta_check`（4） | `validate/config`、`balloon`・`update_files`・`release` |
| `pasta_core`（2） | `registry/` の `cue_alias`・`scene_types` |

`appearance.rs` からは 2 つ作る。`tests` は `appearance_tests.rs`、`mirror_tests` は `appearance_mirror_tests.rs` とし、後の方は `mirror.rs` を作るときに `appearance/mirror_tests.rs` へ名前を変える。

### Modified Files

- `crates/pasta_lua/src/sakura_script/mod.rs` — `mod value;` を足す。
- `crates/pasta_lua/src/sakura_script/` の `actor_style.rs`・`cue_render.rs`・`grouping.rs`・`tag.rs` — 写しの関数を消し、`value` を `use` する。
- `crates/pasta_lua/tests/sakura_build_no_lua_call_test.rs` — 読むファイルの範囲を直す（「検査の直し」）。
- 文書 — 「文書の直し」の表のとおり。

## 作業の順とコミット

「数」の列はコミットの数で、合計は 39 個になる。

| 段 | コミット | 数 |
| -- | -------- | -- |
| 1 | 検査の読む範囲を直す | 1 |
| 2 | テストを出す。1 ファイルにつき 1 コミット（`appearance.rs` の 2 つの `mod` は 1 コミット） | 19 |
| 3 | 写しをまとめる。1 種類につき 1 コミット。`truthy`（`value.rs` を作る）→ `index` → `number_of` → `is_str` | 4 |
| 4 | `git mv` だけ: `appearance.rs` → `appearance/mod.rs`、テスト 2 個 → `appearance/` | 1 |
| 5 | `appearance/` の役割を移す: `kind` → `mirror`（`mirror_tests.rs` も）→ `dressup` → `restore` → `observe`（`mod.rs` の `//!` もここで直す） | 5 |
| 6 | `git mv` だけ: `builder.rs` → `builder/mod.rs`、テスト → `builder/` | 1 |
| 7 | `builder/` の役割を移す: `values` → `convert` → `spots` → `emit` → `entry` | 5 |
| 8 | 文書: `structure.md` ／ 内部設計の章とスキルの生成ファイル ／ `doc/TEST_COVERAGE.md` と `actor-enter-contract` の `brief.md` | 3 |

- 段 1 を最初にするのは、直さずにテストを出すと検査が失敗するためである（5.5）。直した検査は、分ける前のソースでも成功する（試作で確かめた）。
- 段 3 を段 4 より前にすると、分けた後のファイルごとに写しの関数を移さずに済む。
- 段 5 と段 7 は、先に移したファイルを使う順に並べてある。例外は `restore.rs` で、後で `observe.rs` へ移る `record_bind`・`reset_category` を使う。移す前は `mod.rs` に在るので、コンパイルは通る。どの項目も 1 回だけ移る。
- 段 4 と段 6 では、`#[path]` の値と `super::` の道筋が変わらないので、中身を 1 行も変えずにコンパイルが通る（試作で確かめた）。

**1 コミットごとの確認**（段 1〜7。段 4 と段 6 も含む）:

1. `cargo fmt --all`
2. `cargo clippy -p <触ったクレート> --all-targets -- -D warnings`
3. `cargo test -p <触ったクレート>`
4. 成功したらコミットする。失敗したら、期待値を変えずに直すか移しを取り消し、成功するまで次へ進まない。

`pasta_lua` のテストは、ビルド済みなら約 35 秒かかる。段 8 では Rust のテストの代わりに、`node book/tools/gen-skill-refs.mjs --check` と `node book/tools/link-check.mjs` の成功を確かめる。

## Requirements Traceability

| 要件 | 満たす設計の要素 | 確かめ方 |
| ---- | ---------------- | -------- |
| 1.1, 1.3 | 「テストを出すファイル」、TestExtraction | 19 個の宣言の形を見る |
| 1.2 | 段 2 | 確認 T3 |
| 1.4, 1.5 | TestExtraction の手順 | 確認 T1・T2・T10 |
| 1.6 | 段 2 ではテストの `mod` だけを触る | 差分に本体の行が無い |
| 2.1, 2.2 | `appearance/`・`builder/` の表 | 確認 T3 |
| 2.3 | `kind.rs`・`restore.rs`・`mirror.rs` | 表のとおりに分かれている |
| 2.4 | `values.rs`・`spots.rs`・`emit.rs` | 同上 |
| 2.5 | `convert.rs`・`entry.rs`・`dressup.rs`・`observe.rs` | 確認 T3 |
| 2.6 | 表の「役割の 1 行」 | 各ファイルの 1 行目を見る |
| 2.7 | ModuleSplit の決まり | 確認 T4 |
| 2.8 | 「見える範囲の変更」 | 確認 T4、`pub` が増えていない |
| 3.1, 3.2, 3.3 | SharedValue（`value.rs`） | 確認 T5 |
| 4.1, 4.2 | 関数の中身を変えない | 確認 T1（旧版との一致テスト） |
| 4.3, 4.4 | `mod` は private のまま。`_internal` の登録の中身を変えない | 確認 T1・T7 |
| 4.5 | 着手の時のテストの一覧との比べ | 確認 T1・T2 |
| 4.6 | 速さの計測を合否に入れない | 確認の表に計測が無い |
| 4.7 | 試作では、足す必要のあるテストは見つからなかった | 見つけたら、その移しの前に別のコミットで足す |
| 4.8, 4.9 | `grouping.rs` では写しの関数の名前だけを変え、`close_parallel` を触らない | 確認 T1（`grouping_tests.rs`） |
| 5.1, 5.2, 5.3, 5.4 | NoLuaCallCheck | 確認 T1・T6 |
| 5.5 | 段 1 を最初に行う | コミットの順 |
| 5.6 | NoLuaCallCheck の 1 回だけの確認 | 確認 T6 |
| 6.1 | 「作業の順とコミット」 | コミットの一覧 |
| 6.2, 6.3 | 1 コミットごとの確認 | 同上 |
| 6.4 | `cloud.md`「CI を待つ」の手順 | 確認 T8 |
| 6.5 | 使う道具が、クラウドの環境にすべて在る | 試作をクラウドで行った |
| 7.1, 7.2, 7.3 | 「文書の直し」の `structure.md`「ファイルサイズ方針」 | 確認 T3 の値と比べる |
| 7.4 | 「文書の直し」の `structure.md` の木 | `ls` の結果と比べる |
| 7.9 | 「文書の直し」の `structure.md`「src/ 内テスト配置方針」 | 足した 1 行を読む |
| 7.5, 7.6 | 「文書の直し」の `book/src/internals/` | 確認 T9 |
| 7.7 | 「文書の直し」の `doc/TEST_COVERAGE.md` | 確認 T9 |
| 7.8 | 「文書の直し」の残り | 確認 T9 |

## Components and Interfaces

| Component | 置き場所 | Intent | Req Coverage |
| --------- | -------- | ------ | ------------ |
| TestExtraction | 19 個のソースと `*_tests.rs` | テストを隣へ出す | 1.1〜1.6 |
| SharedValue | `sakura_script/value.rs` | 値の読み取りの定義を 1 つにする | 3.1〜3.3 |
| ModuleSplit | `appearance/`・`builder/` | 役割ごとに分ける | 2.1〜2.8 |
| NoLuaCallCheck | `crates/pasta_lua/tests/sakura_build_no_lua_call_test.rs` | 本体のファイルを全部読む | 5.1〜5.6 |
| 文書の直し | `structure.md`・`book/`・`doc/`・`brief.md` | 場所と数え方を実際に合わせる | 7.1〜7.9 |

SharedValue の関数の型は「共通の関数」の表に、ModuleSplit の境目は「File Structure Plan」に書いた。

### TestExtraction

1. テストの `mod` の中身を、字下げしたまま `<name>_tests.rs` へ移す。
2. ソースの `mod tests { … }` を、`#[cfg(test)]`・`#[path = "<name>_tests.rs"]`・`mod tests;` の 3 行に替える。
3. `cargo fmt` に字下げを直させる。

**字下げを手やスクリプトで削らない。** テストには複数行の生の文字列が 98 個あり、行の頭の空白を削ると入力が変わる。`cargo fmt` は文字列の中を変えない。

ファイルの先頭に `//!` は足さない。今ある `*_tests.rs` の形に合わせる。

### ModuleSplit

- 変えてよいのは、`use` の行、見える範囲の指定、`impl` の囲み、`mod` の宣言、ほかのファイルの項目を指す名前、`cargo fmt` による折り返しだけである。
- 親の外の項目は `use super::super::tag::…;` の形で指す。
- 項目の上の `///` のコメントは、項目と一緒に移す。新しいコメントは `//!` の 1 行だけにし、`.kiro` を参照しない。
- テストのファイルに足す `use` は、`appearance_tests.rs` に 2 行（`tag::tag_at`、`kind::{TagKind, parse_bind}`）、`mirror_tests.rs` に 1 行（`super::super::register_internal`）、`builder_tests.rs` に 3 行（`tag::tag_at`、`convert::{RealTalk, TalkIn}`、`values::actor_field`）である。

### NoLuaCallCheck

`only_cue_render_calls_back_into_lua` のファイルの集め方だけを直す。

```rust
/// `dir` の下にある本体の `.rs`（テスト専用のファイルを除く。下のディレクトリも読む）
fn source_files(dir: &Path) -> Vec<PathBuf>
```

- `read_dir` を下のディレクトリにも当てる。名前が `_tests.rs` か `_test_support.rs` で終わるファイルと、`.rs` でないファイルを除く。
- 見つけた所は、`sakura_script/` からの相対の場所で示す（例: `builder/emit.rs:386: …`）。ファイル名だけでは、2 つの `mod.rs` を見分けられない。`cue_render.rs` は直下に残るので、`cue_render.rs:` で始まるという期待値は変わらない。Windows では区切りが `\` になるが、期待値には関係しない。
- `before_tests` は残す。`mod.rs`・`link.rs`・`talk.rs`・`actor_style.rs` に同居のテストが在るためである。宣言だけの `mod` では、残る 3 行に呼び出しが無いので、最後まで読んでも結果は変わらない。
- `files >= 8`・`found.len() == 1`・`cue_render.rs:` の確認は変えない。

段 7 の後に、`builder/emit.rs` と `appearance/restore.rs` のそれぞれに `f.call::<()>(())` を持つ関数を一時的に足し、検査がその場所を示して失敗することを確かめてから元に戻す。試作では、どちらも失敗した。

### 文書の直し

| 文書 | 直す所 |
| ---- | ------ |
| `.kiro/steering/structure.md` の木 | `builder.rs`・`appearance.rs` の行を、`builder/`・`appearance/` のディレクトリとその下の 12 個のファイルに替える。`builder_text.rs`・`actor_style.rs` を独立した行にし、`link.rs`・`value.rs` を足す |
| `.kiro/steering/structure.md`「ファイルサイズ方針」 | 1 つ目の項目を書き換える。書くこと: 目安の 600 行はテストを除いた本体の行数で、空行とコメントも数える。テスト専用のファイル（`*_tests.rs`・`*_test_support.rs`・`tests/` の下）には当てない。測った日付と、本体が 600 行を超えるファイルの数と名前 |
| `.kiro/steering/structure.md`「src/ 内テスト配置方針」 | 項目を 1 つ足す: 「すでに同居していたテストを外へ出すときは、公開の API だけを使うものも隣に置いてよい」 |
| `book/src/internals/talk-output.md` | 目的と責務の 2 項目（`builder.rs` → `builder/`、`appearance.rs` → `appearance/`）、流れの図の 2 か所（`builder/`、`appearance/restore.rs`）、ファイルの表（2 行を 12 行に替え、`value.rs` を足す）、着せ替えの値の規則の項目（`bind_value`・`record_bind`・`reset_category` は `appearance/observe.rs`、`spot_after_wear` は `appearance/mirror.rs`）、境界の表の 2 行（`appearance/`）、「計算の単体テストは各 `.rs` の中にあり」（各 `.rs` の中か、隣の `*_tests.rs` にある） |
| `book/src/internals/execution-model.md` | `BUILDER.speaks` の本体の場所と、参照したファイルの一覧（どちらも `builder/entry.rs`） |
| `book/src/internals/internal-modules.md` | 未登録の印を読む所（`builder.rs` → `builder/spots.rs`。警告を出すかを決める `switch` が在る） |
| `.claude/skills/pasta-lua-coding/references/internal-modules.md` | 上の章からの生成物なので手で直さず、`node book/tools/gen-skill-refs.mjs` で作り直す |
| `book/src/internals/index.md` | 直さない。`crates/pasta_lua/src/sakura_script/` の行が、下のディレクトリの全部のファイルに一致する |
| `doc/TEST_COVERAGE.md` | `search/context.rs`（インライン）→ `search/context_tests.rs`、`sakura_script/tokenizer.rs`・`line_breaker.rs`（インライン）→ `…_tests.rs`、`tokenizer.rs` 内の 2 行 → `tokenizer_tests.rs`、`logger.rs` → `logger_tests.rs`。「登録名の形式と照合相手」の `context.rs` は、対象でない `pasta_lua/src/context.rs` なので直さない |
| `.kiro/specs/actor-enter-contract/brief.md` | `switch` は `builder/spots.rs`、`LookMirror::restore` は `appearance/restore.rs` |

試作で測った、本体が 600 行を超えるファイルは 7 個である: `sakura_script/cue_render.rs`（807）・`runtime/persistence.rs`（707）・`code_gen/element_gen.rs`（690）・`validate/report.rs`（650）・`search/context.rs`（621）・`parser/parse_action.rs`（606）・`code_gen/scope_gen.rs`（603）。`structure.md` には、作業の後に測り直した値を書く。

ソースのコメントとクレートの README に、直す所は無い。

## Error Handling

エラーの作り方と文言は変えない。写しの関数のうちエラーを返す `index` は、`type_error("index", v)` をそのまま使う。

作業の失敗への対応は次のとおりである。

| 起きること | 対応 |
| ---------- | ---- |
| テストが失敗した | 期待値を変えない。原因は直前の 1 コミット分の移しに限られるので、その差分を直すか取り消す |
| clippy が使わない `use` を示した | その `use` を消す。`#[allow]` は足さない |
| 移した後の本体が 600 行を超えた | 移しを止め、割れ目を開発者に確かめる |
| 移す項目に、テストで確かめていない動きが見つかった | 移す前に、その動きのテストを別のコミットで足す（4.7） |

## Testing Strategy

新しいテストは足さない。今のテストが期待値を変えずに通ることで、動きが変わらないことを確かめる。中心になるのは、凍らせた旧版の Lua と出力・エラーを比べるテスト（`builder_tests.rs`・`appearance_tests.rs`・`actor_style.rs`・`tag_tests.rs`）である。

| 番号 | 確かめること | 方法 | いつ |
| ---- | ------------ | ---- | ---- |
| T1 | 出力・エラー・Lua へ見せる関数が変わらない（4.1・4.2・4.4・4.5・4.8・5.1〜5.3） | `cargo test -p <触ったクレート>`。試作の `pasta_lua` は、前後とも合格 1,969・失敗 0・無視 7 | 1 コミットごと |
| T2 | テストが減っていない（1.4） | 着手の前に `cargo test -p pasta_lua -p pasta_check -p pasta_core -- --list` を保存し、段 7 の後と比べる。`mirror_tests` は道筋が変わるので、関数の名前だけを並べ替えて比べる。試作は 2,571 個で一致した | 着手の前と段 7 の後 |
| T3 | 本体が 600 行以下で、同居のテストが無い（1.2・2.1・2.2・7.3） | 要件の「言葉」の数え方で測るスクリプトを、一時フォルダで走らせる（リポジトリには足さない） | 段 2 と段 7 の後 |
| T4 | 関数の中身が変わっていない（2.7・2.8） | 下のコマンドで、移した行のほかの差分だけを読む | 段 5 と段 7 のコミットごと |
| T5 | 写しが 1 つずつになった（3.1〜3.3） | 下のコマンドが、`value.rs` の 4 つと、`appearance/restore.rs` の `is_str`、`Node` のメソッドの `truthy` だけを示す | 段 3 と段 7 の後 |
| T6 | 下のディレクトリの呼び出しで検査が失敗する（5.4・5.6） | NoLuaCallCheck の一時的な書き足し | 段 7 の後に 1 回 |
| T7 | ほかのクレートと Windows 専用のコードがコンパイルできる（4.3） | `cargo check --workspace --all-targets`、`cargo clippy -p pasta_lua --all-targets --target x86_64-pc-windows-gnu -- -D warnings` | 段 7 の後 |
| T8 | Windows の x86・x64 で通る（6.4） | PR の CI | マージの前 |
| T9 | 文書の場所が正しい（7.5〜7.8） | `link-check.mjs`、`gen-skill-refs.mjs --check`、下のコマンドが 1 行も出さない | 段 8 の後 |
| T10 | テストの中身が変わっていない（1.4・1.5） | 移す前の `mod` の中身と、新しい `*_tests.rs` を比べるスクリプトを、一時フォルダで走らせる（リポジトリには足さない）。文字列リテラルは一字一句の一致、ほかは空白と行末のカンマを除いた一致を確かめる | 段 2 のコミットごと |

T4・T5・T9 のコマンドは次のとおりである。

```bash
# T4（色は、出力をパイプで受けると消えるので always を付ける）
git show --color=always --color-moved=dimmed-zebra --color-moved-ws=allow-indentation-change <コミット>

# T5
git grep -nE 'fn (truthy|is_truthy|index|number_of|is_str|type_is)\b' -- crates/pasta_lua/src/sakura_script

# T9（作業の前は、直す所が何行も出る。0 行なら、式の書き間違いを疑う）
git grep -nE '\b(builder|appearance)\.rs' -- . ':!.kiro/specs/completed' ':!.kiro/specs/sakura-script-file-split' ':!.kiro/steering/roadmap.md'
```

`link-check.mjs` は `crates/` で始まる場所だけを確かめるので、`builder.rs` のような短い書き方は `git grep` で探す。

## Migration Strategy

- 作業ブランチの上で、1 コミットずつ進める。戻すときは、新しいコミットから順に取り消す。段 5 と段 7 では、後の移しも同じ `mod.rs` を変えるので、途中の 1 つだけを取り消すと衝突することがある。
- `main` には squash マージで 1 つになって入る。移した行の元は `git blame -C -C` でたどる。
- 段 3 までは、どのコミットの後でも `main` へ入れられる。段 4 から段 8 の途中までは、テストは通るが、内部設計の章が無くなったファイルを指すので、CI の `link-check.mjs` が失敗する。段 4 を始めたら、段 8 まで終えてから PR をマージする。

## 議論で決めたこと

2026-12-22 の設計の議論で、開発者が次の 6 件を承認した。

| 番号 | 決めたこと | 理由と、取らなかった案 |
| ---- | ---------- | ---------------------- |
| 1 | `builder.rs` の残りから `convert.rs` と `entry.rs` の両方を作り、`register_internal` は `mod.rs` に残す | どちらか片方だけでは、`mod.rs` が 620 行を超える（見積もり） |
| 2 | 着せ替えの計算を `dressup.rs` に分ける。`restore.rs` は 320 行になる | 分けないと `restore.rs` は 593 行で、上限まで 7 行しか残らない。分けない案なら、開くファイルが 1 つ、`pub(super)` が 11 個減る |
| 3 | 記録の更新（`observe_*`）は `observe.rs` に置く | `mirror.rs` に足すと 600 行を超える。`mod.rs` に足すと、入口と更新の処理が混ざる |
| 4 | 写しの関数は `value.rs` に置く | `tag.rs` に足すと、タグの読み取りと値の読み取りが混ざる |
| 5 | `//!` は 1 行目に役割を書く。`builder/mod.rs` の 2 段落目（表の読み方の決まり）は残す | 2 段落目は子のファイル全部に当たる。消すと、守る理由がコードから分からなくなる |
| 6 | `structure.md`「src/ 内テスト配置方針」に、テストを外へ出すときの例外を 1 行足す | 書かないと、後の人が決まりに合わせて `tests/` へ移そうとしかねない |
