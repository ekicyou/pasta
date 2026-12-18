# 設計書: appearance-in-rust

## Overview

この spec は、さくらスクリプトの組み立てで使う 3 つの Lua の部品（`pasta.shiori.appearance`・`pasta.shiori.actor_style`・`pasta.shiori.tag`）の計算を、既存の組み込みモジュール `@pasta_sakura_script` の Rust の関数へ移す。3 つの Lua のファイルは、今と同じ関数名・引数・戻り値で Rust を呼ぶ殻として残る。

**Purpose**: pasta の開発者が、見た目の記録と復旧・装い・タグの読み書きを、型の検査と Rust の単体テストで守れるようにする。タグの切り出しの規則は Rust の `SAKURA_TAG_PATTERN` 1 つにまとまり、Lua の写しは消える。
**Users**: ゴーストの作者とプレイヤーから見た振る舞いは変わらない。SSP に届くさくらスクリプトは 1 バイトも変わらない。変わるのは pasta の開発者の側の置き場とテストである。
**Impact**: `crates/pasta_lua/src/sakura_script/` に 3 つのファイルが増え、`@pasta_sakura_script` の表に内部用の下位の表 `_internal` が 1 つ増える。3 つの Lua のファイルは数十行の殻になる。

### Goals

- 3 つの部品の計算を Rust に置き、Lua のテストと E2E を期待を変えずに通す（1.1〜1.8）。
- タグの読み取りを `SAKURA_TAG_PATTERN` から作った 1 つの正規表現で行い、Lua の `tag_at` の写しを消す（6.1・6.2）。
- 組み立て 1 回の時間を測る計測を作り、移す前と後の数字（release の x86・x64）を `research.md` に残す（9.1〜9.5）。

### Non-Goals

- 組み立て本体（`sakura_builder.lua`）と cue の描画（`cue_render.lua`）を移すこと。後に続く `sakura-build-in-rust` が持つ。
- 着せ替えの復旧で出力が膨らむ件を直すこと（出力が変わる）。
- 実行中にモジュールの表の関数を書き換えたとき、同じモジュールのほかの関数に効くこと（例: `TAG.arg` を書き換えて `TAG.bang` の出力を変えること）。
- `SAKURA_TAG_PATTERN` の中身・`Tokenizer::tokenize` の動き・pest の文法・tmGrammar を変えること。

## Boundary Commitments

### This Spec Owns

- `@pasta_sakura_script` の表の `_internal` と、その中の 11 個の関数（[内部用の関数の一覧](#内部用の関数の一覧)）。
- 新しい Rust のファイル `sakura_script/tag.rs`・`appearance.rs`・`actor_style.rs` の計算と単体テスト。
- 3 つの Lua の殻（`pasta_scripts/pasta/shiori/appearance.lua`・`actor_style.lua`・`tag.lua`）の中身。
- 見た目の記録の表と装いの状態の表を、移す前と同じ形で読み書きする規則（Data Models）。
- テストの準備にある `@pasta_sakura_script` のスタブと、作者向けの `lua_test.mocks` の `make_sakura_script`。
- 組み立ての時間の計測（`tests/sakura_build_speed_test.rs`）と、`research.md` の「計測」の節。
- `conformance_test.rs` の Lua の読み手の差し替え、マニュアルの内部設計の章と `@pasta_sakura_script` の頁、スキルの references。

### Out of Boundary

- `sakura_builder.lua`・`cue_render.lua`・`pasta/checkpoint.lua`・`pasta/cue.lua`・`pasta/shiori/act.lua`・`pasta/shiori/event/mouse.lua`・`pasta/store.lua` の書き換え（呼び手と表の読み手は今のまま動く）。
- `runtime/module_registry.rs` への新しいモジュールの追加。`pasta/save.lua`・`loader/config/`・`pasta_check` の `validate/`・`release.yml`・`release.ps1`・`.claude/skills/release/`・`Cargo.lock` の依存の追加（同じウェーブの約束）。
- `Tokenizer::SAKURA_TAG_PATTERN` の文字列と `talk_to_script`・`break_lines`・`_VERSION`・`_DESCRIPTION`。
- 場面の進行（コルーチン）・イベント・`REG`。

### Allowed Dependencies

- mlua 0.12.2（`luajit52`）: `Table` の `raw_get`・`raw_set`・`raw_len`・`for_each`、`mlua::String::as_bytes`、`Lua::coerce_string`・`coerce_number`、`Value` の `PartialEq`（Lua の生の等しさ。整数と小数は値で比べる）。
- regex 1.x の `regex::bytes::Regex`（既存の依存。新しい機能の指定は要らない）。
- std の `std::sync::LazyLock`・`std::time::Instant`。
- `Tokenizer::SAKURA_TAG_PATTERN`（読むだけ）。
- 依存の向き: 殻（Lua）→ `_internal`（Rust の結び目）→ Lua を使わない計算（`tag.rs` の読み取りと書き方・`appearance.rs` の分類）。Lua を使わない計算は mlua に依存しない。`appearance.rs`・`actor_style.rs` は `tag.rs` を使い、`tag.rs` はほかの 2 つを使わない。

### Revalidation Triggers

- `_internal` の関数の名前・引数・戻り値の数が変わったとき（殻・`lua_test.mocks`・テストのスタブ・`sakura-build-in-rust` が確かめ直す）。
- `tag_at` の 4 つの値と位置の数え方が変わったとき（組み立ての 6 か所と `sakura-build-in-rust`）。
- 見た目の記録の表のキーと値の形が変わったとき（`mouse.lua`・巻き戻しの控え・保存ファイル）。
- `SAKURA_TAG_PATTERN` が変わったとき（Rust の `tag_at` の分け方と `conformance_test.rs`）。

## Architecture

### Existing Architecture Analysis

- 組み立ての入口は `BUILDER.build(tokens, config, STORE.actor_spots, STORE.appearance)`。話者が替わるたびに `APPEARANCE.restore` と `STYLE.switch` を呼び、台詞を出すたびに `STYLE.through` と `APPEARANCE.observe` で出力を読み直す。巻き戻しは `CHECKPOINT.push_screen` から `APPEARANCE.write_all` を呼ぶ。ト書きとアクションは `TAG.arg`・`num`・`bang` を 18 か所で呼ぶ。
- `@pasta_sakura_script` は `sakura_script/mod.rs` の `register` が作る表で、`module_registry.rs` が `package.loaded` に置く。`talk_to_script` は渡された列の状態の表に書き戻す前例である。
- `scripts/` は `pasta_scripts/` より先に探されるので、作者は同じ名前のファイルで殻を差し替えられる（2.5 は今のまま効く）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Builder[sakura_builder lua] --> AppearanceShell[appearance lua shell]
    Builder --> StyleShell[actor_style lua shell]
    Checkpoint[checkpoint lua] --> AppearanceShell
    CueAct[cue act cue_render lua] --> TagShell[tag lua shell]
    StyleShell --> AppearanceShell
    AppearanceShell --> Internal[sakura_script internal table]
    StyleShell --> Internal
    TagShell --> Internal
    Internal --> AppearanceRs[appearance rs]
    Internal --> StyleRs[actor_style rs]
    Internal --> TagRs[tag rs]
    AppearanceRs --> TagRs
    StyleRs --> TagRs
    TagRs --> Pattern[SAKURA_TAG_PATTERN]
    Mocks[lua_test mocks] -.copies.-> Internal
```

**Architecture Integration**:

- 採った形: 混成（research.md の案 C）。表を触らない計算（タグの読み取り・分類・`parse_bind`・タグの値の書き方）は、バイト列と Rust の値だけを受け取る関数にする。表を読み書きする手順（`observe`・`restore`・`write_all`・`switch`・`through`）は、mlua の `Table` のまま読み書きする薄い層にする。表を Rust の構造体に読み直さないので、中の表の同一性と `false`・値なし・数のキーが Lua のときと同じに残る。
- 殻の形: アクターの欄（`name`・`surface`・`dressup`・`font`）は殻が Lua で読んでから Rust へ渡す（research.md の殻 2）。Rust はアクターの表を受け取らず、メタテーブルの `__index` を Rust の中から呼ばない（7.2）。
- 守る前例: `talk_to_script` と同じく、Rust の関数は渡された表をその場で書き換える。計算の本体は新しいファイルに置き、`mod.rs` は `register` に数行を足すだけにする。
- steering との整合: 2026-12-11 の分担（静的な計算は Rust、作者が差し替える口は Lua に残す）に従う。新しい組み込みモジュールを作らない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| Rust | pasta_lua（edition 2024） | 計算の本体と単体テスト | 新しいクレートは足さない |
| Lua の結び目 | mlua 0.12.2（`luajit52`・`vendored`） | 表の読み書き、LuaJIT の数の文字列化 | `raw_*` だけを使う |
| 正規表現 | regex 1.x の `regex::bytes` | 位置を固定したタグの読み取り | `(?-u)\A(?:` ＋ `SAKURA_TAG_PATTERN` ＋ `)` |
| Lua | LuaJIT 2.1（52 互換） | 殻・呼び手・Lua のテスト | `coroutine.close` は無い。殻は使わない |
| 計測 | `std::time::Instant` | 組み立て 1 回の時間 | 依存を足さない（9.2） |

## File Structure Plan

### Directory Structure

```
crates/pasta_lua/
├── src/sakura_script/
│   ├── mod.rs              # 変更: register に `_internal` の表を足す（各ファイルの登録関数を呼ぶだけ）
│   ├── tag.rs              # 新規: 位置を固定したタグの読み取り、タグの値の書き方、`_internal` の tag_* の 4 関数
│   ├── appearance.rs       # 新規: タグの分類・bind の読み取り、記録・復旧・全部書き、`_internal` の appearance_* の 4 関数
│   └── actor_style.rs      # 新規: 装いの切り替えと出し直し、`_internal` の style_* の 3 関数
├── pasta_scripts/pasta/shiori/
│   ├── appearance.lua      # 変更: 殻（new・observe・restore・write_all・tag_at）
│   ├── actor_style.lua     # 変更: 殻（new・switch・through）
│   └── tag.lua             # 変更: 殻（arg・num・bang）
├── scriptlibs/lua_test/
│   └── mocks.lua           # 変更: 替え玉の @pasta_sakura_script に本物の `_internal` を入れる
└── tests/
    ├── sakura_build_speed_test.rs        # 新規: 組み立ての時間の計測（1 本だけのファイル）
    ├── common/mod.rs                     # 変更: スタブを本物の表を元に作る
    ├── shiori/event_handler_test.rs      # 変更: 同上（2 か所）
    ├── sakura_script/conformance_test.rs # 変更: Lua の読み手を Rust の tag_at に替え、空のスタブを本物にする
    ├── fixtures/legacy_shell/actor_style.lua # 新規: 移す前の actor_style.lua の写し（2.5 の確かめ用）
    └── lua_specs/
        ├── init.lua                      # 変更: 新しい 2 本を並べる
        ├── tag_test.lua                  # 新規: TAG の特性化（端の値）
        └── shell_contract_test.lua       # 新規: コルーチンの中・mocks・古い版・不正なバイト列・保存ファイルの控え
```

### Modified Files

- `crates/pasta_lua/tests/lua_specs/act_call_restore_test.lua` — 変更しない。`sakura_builder` だけを読み直すテストで、殻は読み込みの時に `_internal` を掴むので通る（確かめるだけ）。
- `book/src/internals/talk-output.md` — 77・78 行の表、231・322・678・750 行の `tag_at` の説明、774〜778 行の受け渡しの表、801 行の「写しは 4 か所」を書き直す（11.1・11.2）。
- `book/src/internals/index.md`（90 行）・`book/src/internals/shiori.md`（126 行）— 殻と Rust の置き場を足す（11.1）。
- `book/src/lua/modules/pasta-sakura-script.md` — `_internal` は殻のための内部用で、作者は `pasta.shiori.appearance`・`actor_style`・`tag` を使うと書く。関数の名前と引数は書かない（8.3・11.3）。
- `.claude/skills/pasta-lua-coding/references/pasta-sakura-script.md` ほか — `book/tools/gen-skill-refs.mjs` で作り直す（11.4）。
- `.claude/skills/pasta-lua-coding/references/testing-lint.md` — 手で書いた頁。「デフォルトスタブ」の表の `sakura_script` の行に、内部用の関数は本物を入れることを足す（11.4）。

## System Flows

### 話者が替わるときの復旧（restore）

```mermaid
sequenceDiagram
    participant B as sakura_builder
    participant S as appearance shell
    participant R as appearance_restore
    participant T as tag rs
    B->>S: restore state actor spot tokens
    S->>S: actor の name surface dressup を Lua で読む
    S->>R: state name surface dressup spot tokens
    R->>R: state を raw で読み detached を消し owners を更新
    R->>T: 先頭のトークンのテキストを読む
    T-->>R: 単位の並び
    R->>R: サーフェスと着せ替えのタグを組み spots を更新
    R-->>S: 復旧のタグ列
    S-->>B: 復旧のタグ列
```

- 殻はアクターの表を Rust へ渡さない。メタテーブルの `__index`（pasta のアクターは `ACTOR_IMPL` の表）は Lua の中で引かれる。
- Rust の関数は yield する Lua のコードを呼ばないので、場面のコルーチンの中から呼んでもエラーにならない（7.1）。`talk_to_script` と同じ条件である。

### 移し方の段

```mermaid
graph LR
    S1[計測と移す前の数字] --> S2[特性化テスト]
    S2 --> S3[tag rs と照合]
    S3 --> S4[internal とスタブとmocks]
    S4 --> S5[tag lua 殻]
    S5 --> S6[tag_at 殻と写しの削除]
    S6 --> S7[appearance rs と殻]
    S7 --> S8[actor_style rs と殻]
    S8 --> S9[移した後の数字]
    S9 --> S10[マニュアルとreferences]
```

- どの段も 1 回のコミットで閉じ、Lua のテスト（`lua_unittest_runner`）と E2E と Rust の単体テストを通してから次へ進む。どの段も `git revert` 1 回で前の段へ戻せる。
- S3 では、まだ残っている Lua の `tag_at` と Rust の `tag_at` を、`conformance_test.rs` の `CASES` と不正なバイト列の入力で突き合わせる。一致を確かめてから S6 で写しを消す。
- S4 で `_internal` とスタブと `mocks.lua` を先に直す。最初の殻（S5）が `@pasta_sakura_script` を `require` した時点で、スタブを使うテストが落ちないようにするためである。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 組み立ての出力を 1 バイトも変えない | 全部 | `_internal` | 移し方の段 |
| 1.2 | 復旧のタグと順 | AppearanceCore | `appearance_restore` | restore |
| 1.3 | `\c`・`\x` の後の装い | ActorStyleCore | `style_through` | — |
| 1.4 | 巻き戻しのタグ列 | AppearanceCore | `appearance_write_all` | — |
| 1.5 | タグの値のエスケープと引用 | TagCore | `tag_arg`・`tag_num`・`tag_bang` | — |
| 1.6 | 今の Lua のテストと E2E を期待を変えずに通す | TestScaffolding | スタブ | 移し方の段 |
| 1.7 | UTF-8 でないバイト列 | TagCore | `tag_at`（`regex::bytes`・`(?-u)`） | — |
| 1.8 | `lua_test.mocks` の替え玉 | TestScaffolding（mocks.lua）・LuaShells | `_internal` の写し | — |
| 2.1 | appearance の 5 関数 | LuaShells | 殻の関数 | — |
| 2.2 | actor_style の 3 関数 | LuaShells | 殻の関数 | — |
| 2.3 | tag の 3 関数 | LuaShells | 殻の関数 | — |
| 2.4 | `tag_at` の 4 つの値と 1 始まりのバイト位置 | TagCore | `tag_at` | — |
| 2.5 | `scripts/` の差し替え | LuaShells | 殻の関数名 | — |
| 2.6 | 呼び手を書き換えない | LuaShells | 殻の関数 | — |
| 3.1 | 渡された表をその場で書き換える | AppearanceCore・ActorStyleCore | `raw_set` | restore |
| 3.2 | 記録の表の形 | AppearanceCore | Data Models | — |
| 3.3 | 装いの状態の表の形 | ActorStyleCore | Data Models | — |
| 3.4 | `new` の空の表 | AppearanceCore・ActorStyleCore | `appearance_new`・`style_new` | — |
| 3.5 | 前の版の控え（`looks`） | AppearanceCore | `appearance_write_all` | — |
| 3.6 | `owners` の更新の時点 | AppearanceCore | `appearance_restore` | restore |
| 4.1 | 記録・復旧・全部書きの単体テスト | AppearanceCore | — | — |
| 4.2 | アクター未指定の記録 | AppearanceCore | `appearance_observe` | — |
| 4.3 | `write_all` は表を変えない | AppearanceCore | `appearance_write_all` | — |
| 5.1 | 装いの単体テスト | ActorStyleCore | — | — |
| 6.1 | `SAKURA_TAG_PATTERN` と同じ規則 | TagCore | 位置を固定した正規表現 | — |
| 6.2 | Lua の写しを持たない | LuaShells | `APPEARANCE.tag_at` | 移し方の段 S6 |
| 6.3 | `TAG.num` の端の値 | TagCore | `tag_num` | — |
| 6.4 | `TAG.arg` のエスケープ | TagCore | `tag_arg` | — |
| 6.5 | 読み取りの端（閉じない括弧など） | TagCore | `tag_at` | — |
| 6.6 | 適合テストの照合の相手 | TestScaffolding（conformance_test.rs） | — | — |
| 7.1 | コルーチンの中から呼べる | 全部 | — | restore |
| 7.2 | 作者の関数を呼ばない | LuaShells・AppearanceCore・ActorStyleCore | 殻がアクターの欄を読む、Rust は `raw_*` | restore |
| 7.3 | 型の違う引数はエラー | 全部 | 引数は `Value` で受ける | — |
| 8.1 | 新しい組み込みモジュールを作らない | InternalRegistration | `_internal` | — |
| 8.2 | 既存の関数と値を変えない | InternalRegistration | — | — |
| 8.3 | 頁に内部用と書く | Docs | — | — |
| 9.1 | 代表の入力で 1 回あたりの時間 | BuildSpeedProbe | — | — |
| 9.2 | std の時計 | BuildSpeedProbe | — | — |
| 9.3 | 時間で落とさない | BuildSpeedProbe | — | — |
| 9.4 | 移す前の数字を記録 | BuildSpeedProbe・research.md | — | 移し方の段 S1 |
| 9.5 | 移した後の数字を並べる | BuildSpeedProbe・research.md | — | 移し方の段 S9 |
| 10.1 | x86 と x64 で走る | 全部のテスト | — | — |
| 10.2 | 期待を `cfg(target_pointer_width)` で分ける | AppearanceCore・TagCore のテスト | — | — |
| 11.1 | 内部設計の章を殻と書く | Docs | — | — |
| 11.2 | `tag_at` が写しという記述を消す | Docs | — | — |
| 11.3 | `@pasta_sakura_script` の頁 | Docs | — | — |
| 11.4 | スキルの references を作り直す | Docs | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| TagCore | Rust（`tag.rs`） | タグの読み取りとタグの値の書き方 | 1.5, 1.7, 2.4, 6.1, 6.3〜6.5 | `SAKURA_TAG_PATTERN`（P0）、`regex::bytes`（P0） | Service |
| AppearanceCore | Rust（`appearance.rs`） | 見た目の記録・復旧・全部書き | 1.2, 1.4, 3.1〜3.6, 4.1〜4.3 | TagCore（P0）、mlua `Table`（P0） | Service, State |
| ActorStyleCore | Rust（`actor_style.rs`） | 装いの切り替えと出し直し | 1.3, 3.1, 3.3, 3.4, 5.1 | TagCore（P0） | Service, State |
| InternalRegistration | Rust（`mod.rs`） | `_internal` を `@pasta_sakura_script` に足す | 8.1, 8.2 | 上の 3 つ（P0） | Service |
| LuaShells | Lua（3 つの殻） | 今の名前と呼び方で `_internal` を呼ぶ | 2.1〜2.6, 6.2, 7.2 | `_internal`（P0） | Service |
| TestScaffolding | テスト | スタブ・mocks・適合テスト・特性化テスト | 1.6, 1.8, 6.6, 10.1, 10.2 | `register`（P0） | — |
| BuildSpeedProbe | テスト | 組み立て 1 回の時間を出力する | 9.1〜9.5 | `BUILDER.build`（P0） | Batch |
| Docs | マニュアル・スキル | 移した後の置き場を書く | 8.3, 11.1〜11.4 | `gen-skill-refs.mjs`（P1） | — |

### 内部用の関数の一覧

`@pasta_sakura_script` の `_internal`（下位の表）に置く。どれも引数を `mlua::Value` で受け、型を自分で確かめる（7.3）。表は `raw_get`・`raw_set`・`raw_len`・`for_each`（`lua_next`）だけで読み書きし、メタテーブルを通らない（7.2）。

| 関数 | 引数 | 戻り値 | 殻 |
|------|------|--------|----|
| `tag_at` | `s: string, i: number` | `name, arg, next_pos`（3 つ）または `name, arg, next_pos, literal`（囲みのときだけ 4 つ） | `APPEARANCE.tag_at` にそのまま入れる |
| `tag_arg` | `s: string` | `string` | `TAG.arg` にそのまま入れる |
| `tag_num` | `n: number \| string` | `string` | `TAG.num` にそのまま入れる |
| `tag_bang` | `parts: table` | `string` | `TAG.bang` にそのまま入れる |
| `appearance_new` | なし | 空の記録の表 | `APPEARANCE.new` にそのまま入れる |
| `appearance_observe` | `state: table, has_actor: boolean, name: any, spot: any, text: string` | なし | `APPEARANCE.observe` が `actor ~= nil` と `actor.name` を読んで渡す |
| `appearance_restore` | `state: table, name: any, surface: any, dressup: any, spot: any, tokens: table` | `string` | `APPEARANCE.restore` が `actor.name`・`surface`・`dressup` を読んで渡す |
| `appearance_write_all` | `state: table, surface: any, dressup: any, spot: any, look: table\|nil` | `string` | `APPEARANCE.write_all` が `actor.surface`・`dressup` を読んで渡す |
| `style_new` | なし | 空の装いの状態の表 | `STYLE.new` にそのまま入れる |
| `style_switch` | `state: table, font: any, spot: any` | `string` | `STYLE.switch` が `actor and actor.font` を読んで渡す |
| `style_through` | `state: table, has_actor: boolean, font: any, spot: any, s: any`（読むときだけ文字列を求める） | `s` か差し込んだ `string` | `STYLE.through` が `not not actor` と `actor and actor.font` を読んで渡す |

殻の形（`appearance.lua` の例。ほかの 2 つも同じ形）:

```lua
local INTERNAL = require("@pasta_sakura_script")._internal
    or error("@pasta_sakura_script に _internal が無い（替え玉には本物の _internal を入れる）")
local observe = INTERNAL.appearance_observe

local APPEARANCE = {}
APPEARANCE.new = INTERNAL.appearance_new
APPEARANCE.tag_at = INTERNAL.tag_at

function APPEARANCE.observe(state, actor, spot, text)
    if not text:find("\\", 1, true) then
        return
    end
    local name
    if actor ~= nil then
        name = actor.name
    end
    observe(state, actor ~= nil, name, spot, text)
end
```

- 殻は `_internal` の関数を読み込みの時に局所変数へ掴む。後から `package.loaded["@pasta_sakura_script"]` が替え玉に替わっても、読み込み済みの殻は本物を呼び続ける。
- 殻は Lua の版の早い戻りをそのまま残し、その後でアクターの欄を読む。`observe` は `text` に `\` が無ければ `actor` に触らずに戻る。`through` は `not state.any or not actor` なら `s` をそのまま返す。Lua の版でエラーにならなかった入力はエラーにせず（7.3）、装いの無いゴーストの `through` は Rust を呼ばない。
- 殻は `require` を 1 つだけ足す。`actor_style.lua` は `pasta.shiori.appearance` を `require` しなくなる（読み取りは `_internal` の中で済む）。作者が `scripts/` に置いた移す前の `actor_style.lua` は、殻の `APPEARANCE.tag_at` を呼んで今と同じに動く（2.5）。

### Rust

#### TagCore（`sakura_script/tag.rs`）

| Field | Detail |
|-------|--------|
| Intent | 位置を固定したタグの読み取りと、タグの値の書き方 |
| Requirements | 1.5, 1.7, 2.4, 6.1, 6.3, 6.4, 6.5 |

**Responsibilities & Constraints**

- タグの読み取りの正規表現は `(?-u)\A(?:` ＋ `Tokenizer::SAKURA_TAG_PATTERN` ＋ `)` を `regex::bytes::Regex` で組んだ 1 つで、`LazyLock` に 1 度だけ作る。規則の文字列は `SAKURA_TAG_PATTERN` だけにあり、ほかに写さない（6.1・6.2）。
- `(?-u)` でバイト単位に読む。区切りの字（`\`・`[`・`]`・`,`・`"`・`_`・`?`・`!`）はすべて ASCII なので、UTF-8 のテキストでは一致の範囲が `Tokenizer` と変わらない。UTF-8 でないバイトは、Lua の写しと同じく 1 バイトずつ読む（1.7）。
- 一致は `&s[i..]` に対して取る。`find_at(s, i)` では `\A` が位置 0 にしか一致しないので使わない。
- 一致した範囲を後から 4 つの値に分ける。キャプチャは足さない。
  - 長さ 2 で 2 バイト目が `\` か `%`: エスケープ。名前は無し。
  - `\_?` か `\_!` で始まり、同じ印で終わり、長さが 6 以上: 囲み。名前は `_?`・`_!`、中身は印の間。
  - それ以外: タグ。名前は `\` の後ろから最初の `[` の前まで（無ければ一致の終わりまで）。`[` があれば、引数は `[` の後ろから最後の `]` の前まで。
  - 一致しない: 単位にならない `\`。名前は無し、次の位置は 1 バイト後。
- タグの値の書き方は 1 回の走査で行う。`\`→`\\`、`%`→`\%`、`]`→`\]` に置き換え、`,` か `"` があれば `"` を `""` にして全体を `"` で囲む。Lua の `gsub` を 3 回かけた結果と同じになる。
- `TAG.num` は、整数の値で絶対値が 2^53 より小さければ十進の整数で書く（`-0` は `0`）。それ以外（大きな数・整数でない数・無限大・非数）は `Lua::coerce_string` で LuaJIT の表記（`%.14g` 相当・`inf`・`nan`）をそのまま使う。Rust で表記を書き直さない（6.3）。文字列を渡されたときは Lua の版と同じにする。数に直せる文字列（`"3.0"`・`" 5 "`・`"0x10"`）は受け取った文字列をそのまま返し（Lua の `n == math.floor(n)` は文字列と数の比べで偽になる）、直せない文字列（`"abc"`）は Lua のエラーにする。
- 数を文字列に連結する所（bind のタグの値・サーフェスの ID）は、Lua の `..` と同じ規則の 1 つの補助関数を使う。文字列はそのまま、数は `coerce_string`、ほかの型は Lua のエラー（「連結できない」）にする。

**Contracts**: Service [x]

##### Service Interface

```rust
/// 位置 i（0 始まり）の `\` から始まる単位の読み取り結果
pub(crate) struct TagUnit<'a> {
    pub name: Option<&'a [u8]>,    // `\` を除く名前。エスケープと単位にならない `\` は None
    pub arg: Option<&'a [u8]>,     // 角括弧の中身（外側の括弧を除く）。無ければ None
    pub next: usize,               // 単位の直後の位置（0 始まり）
    pub literal: Option<&'a [u8]>, // 囲みの中身。囲みのときだけ Some（空の囲みは Some(b"")）
}

pub(crate) fn tag_at(s: &[u8], i: usize) -> TagUnit<'_>;          // 前提: s[i] == b'\\'
pub(crate) fn next_named_tag(s: &[u8], from: usize) -> Option<TagUnit<'_>>; // 名前のある次の単位
pub(crate) fn escape_arg(s: &[u8]) -> Vec<u8>;
pub(crate) fn integer_decimal(n: f64) -> Option<String>;          // 整数の値かつ |n| < 2^53 なら Some
pub(crate) fn concat_piece(lua: &Lua, v: &Value) -> mlua::Result<Vec<u8>>; // Lua の `..` と同じ文字列化
pub(super) fn register_internal(lua: &Lua, internal: &Table) -> mlua::Result<()>;
```

- Lua の `tag_at(s, i)` は 1 始まりの位置を受け、`i - 1` から読み、`next + 1` を返す。戻り値の数は Lua の写しと同じにする（囲みは 4 つ、ほかは 3 つ）。
- 前提を外れた呼び出し（OPEN QUESTION 2 で確定）: `i` が整数でなければ Lua のエラー。`i` が 1〜`#s` の外か、その位置が `\` でなければ `nil, nil, i + 1` を返す。組み立ての 6 か所と `actor_style` は前提の内側でしか呼ばない。
- `s` は Lua の文字列だけを受ける（数は Lua の写しでも `s:sub` でエラーになる）。`mlua::String::as_bytes()` で借りて読み、全体を写さない。

#### AppearanceCore（`sakura_script/appearance.rs`）

| Field | Detail |
|-------|--------|
| Intent | 見た目の記録（observe）・復旧（restore）・全部書き（write_all）と空の記録の表 |
| Requirements | 1.2, 1.4, 3.1〜3.6, 4.1〜4.3 |

**Responsibilities & Constraints**

- Lua を使わない層: タグの分類（サーフェス・スコープの切り替え・bind）と `parse_bind`（`,` で分けた 2〜4 番目。`"` か `\` を含むかカテゴリが空なら読めない）。名前は正確な一致で見分ける（`\s[ID]`・`\sN`・`\0`・`\1`・`\h`・`\u`・`\p[N]`・`\pN`・`\![bind,…]`・`\![bind-noevent,…]`）。
- 表を触る層: `appearance.lua` の局所関数（`entry`・`spot_effective`・`bind_value`・`spot_after_wear`・`record_bind`・`reset_category`・`observe_bind`・`observe_raw`・`leading_tags`・`restore_surface`・`restore_dressup`・`known_dressup`・`dressup_differs`・`stripped_differs`・`emit_dressup`・`worn_only_now`）を 1 対 1 の Rust の関数に写す。並べて見比べられる名前にする。
- 表を作り直す所と残す所を Lua と同じにする（3.1・3.2）。規則は「Lua の局所関数を 1 対 1 で写す」で、下の一覧は例である（ほかに `reset_category` の `{[""] = 0}`、`record_bind` の新しい表などがある）。
  - 作り直す: `state.spots = {}`（スコープの切り替え・アクター未指定の外見のタグ）、`sp.binds = {}`（読めない bind）、`sp.binds[cat] = spot_after_wear(t)`、`{ binds = {} }` の新しいエントリ。
  - 残す: `state` 自身、`state.actors`・`owners`・`last_spots`、既にあるエントリの表。
- `false` と値なしを `Value::Boolean(false)` と `Value::Nil` で分ける。`entry` は `nil` と `false` のどちらでも作り直す（Lua の `if not e`）。キーと値は受け取った `Value` のまま使い、スポットの番号を数のキー、サーフェスの ID を文字列のまま保つ。
- 等しさは `Value` の `PartialEq` で比べる（整数と小数は値で比べ、文字列はバイト列で比べる）。TOML から読み戻した控えの `Integer` と Lua で作った値を同じ数として扱う（3.5）。
- 並べ替え（カテゴリ・既定のパーツ・`worn_only_now` のパーツ）はバイト列の昇順で行う。LuaJIT の文字列の比べ方（`strcoll` を使わないバイトの比べ方）と同じ順になる。`pairs` の順に結果が左右される所は無い。
- `leading_tags` の `tostring(t.id)` は、文字列はそのまま、数は `coerce_string`、`nil`・真偽値は `"nil"`・`"true"`・`"false"` にする（**仮定**: 構文解析器が作るトークンの `id` は数か文字列で、表や関数は来ない）。
- `observe` は、`text` に `\` が無ければ `state` を見ずに返す（Lua の版と同じ順。`text` が文字列でなければ先にエラー）。
- `write_all` は `state` を読むだけで書かない（4.3）。`look` の `binds`・`order` は Lua の一時的な表を作らずに直接読む。
- `restore` は最初に `state.detached` を消し、`owners[spot]` に `name` を入れる（`name` が `nil` ならキーを消す）。この順と時点は Lua と同じで、`mouse.lua` が読む `owners` は同じ時点で変わる（3.6）。

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
pub(crate) enum TagKind<'a> { Surface(&'a [u8]), Scope, Bind(&'a [u8]) }
pub(crate) struct BindSpec<'a> { pub cat: &'a [u8], pub part: &'a [u8], pub val: &'a [u8] }

pub(crate) fn classify<'a>(name: &'a [u8], arg: Option<&'a [u8]>) -> Option<TagKind<'a>>;
pub(crate) fn parse_bind(arg: &[u8]) -> Option<BindSpec<'_>>;

pub(crate) fn new_state(lua: &Lua) -> mlua::Result<Table>;
pub(crate) fn observe(lua: &Lua, state: &Table, has_actor: bool, name: &Value, spot: &Value, text: &[u8]) -> mlua::Result<()>;
pub(crate) fn restore(lua: &Lua, state: &Table, actor: &ActorLook, spot: &Value, tokens: &Table) -> mlua::Result<Vec<u8>>;
pub(crate) fn write_all(lua: &Lua, state: &Table, actor: &ActorLook, spot: &Value, look: &Value) -> mlua::Result<Vec<u8>>; // look の false と nil を分ける

/// 殻がアクターの表から読んで渡す欄
pub(crate) struct ActorLook { pub name: Value, pub surface: Value, pub dressup: Value }
pub(super) fn register_internal(lua: &Lua, internal: &Table) -> mlua::Result<()>;
```

- Preconditions: `state` は記録の表（`text` は Lua の文字列）。型の違う引数は Lua のエラー（7.3）。
- Postconditions: `observe`・`restore` は `state` をその場で書き換える。`write_all` は書き換えない。
- Invariants: 戻すタグ列は移す前の Lua と同じバイト列。

##### State Management

- 記録の表の持ち主は呼び手（`STORE.appearance` か `BUILDER.build` の中の表）で、Rust は持ち続けない。Rust の関数は 1 回の呼び出しの中でだけ表を読み書きする。

#### ActorStyleCore（`sakura_script/actor_style.rs`）

| Field | Detail |
|-------|--------|
| Intent | 話者の切り替えで出す戻すタグと装い（switch）、`\c`・`\x` の後の出し直し（through） |
| Requirements | 1.3, 3.1, 3.3, 3.4, 5.1 |

**Responsibilities & Constraints**

- 装いは `font` が空でない文字列のときだけ有効にする。`switch` は、同じスポットで 2 回目からは `\f[default]` を前に置き、装いの無いアクターへ替わったら `\f[default]` だけを返し、`used[spot]` を立てる。
- `through` は、`state.any` が偽かアクターが無ければ `s` を型を見ずにそのまま返す（Lua の版と同じ）。`s` の `\` を左から `tag_at` で読み、引数の無い `\c`・`\x` の直後に装いを差し込む。装いのあるアクターの `\x` では `used[0]`・`styled[0]` を立て、装いの無いアクターの `\c` では `used[spot]`・`styled[spot]` を `false` にする。差し込みが無ければ受け取った文字列をそのまま返す。
- 状態の表の形（`used`・`styled`・`any`）と、`false` を書く所は Lua と同じにする（3.3）。

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
pub(crate) fn new_state(lua: &Lua) -> mlua::Result<Table>;
pub(crate) fn switch(state: &Table, font: Option<&[u8]>, spot: &Value) -> mlua::Result<Vec<u8>>;
pub(crate) fn through(state: &Table, has_actor: bool, font: Option<&[u8]>, spot: &Value, s: &Value) -> mlua::Result<Option<Vec<u8>>>; // None は s をそのまま返す
pub(super) fn register_internal(lua: &Lua, internal: &Table) -> mlua::Result<()>;
```

#### InternalRegistration（`sakura_script/mod.rs`）

- `register` の最後に `_internal` の表を作り、`tag::register_internal`・`appearance::register_internal`・`actor_style::register_internal` を呼んで `module.set("_internal", internal)` する。`talk_to_script`・`break_lines`・`_VERSION`・`_DESCRIPTION` は触らない（8.2）。`module_registry.rs` は触らない（8.1）。
- 名前の置き方（OPEN QUESTION 1 で確定）: 下位の表 1 つ（`_internal`）にまとめる。先頭の `_` で内部用と分かり、作者向けの関数（`talk_to_script`・`break_lines`）と並ばない。替え玉に写すキーも 1 つで済む。

### Lua

#### LuaShells（3 つの殻）

- 今の関数名・引数の並び・戻り値の形を変えない（2.1〜2.3）。呼び手は書き換えない（2.6）。
- アクターの欄は殻が読む。Rust はアクターの表を受け取らない（7.2）。
- 殻のファイルの頭の `---` の説明は、計算が `@pasta_sakura_script` の `_internal` にあることを 1 行で書く。`.kiro` は書かない。

### テスト

#### TestScaffolding

**Implementation Notes**

- `tests/common/mod.rs`・`tests/shiori/event_handler_test.rs` のスタブ: `pasta_lua::sakura_script::register(&lua, None)` の表を元にし、`talk_to_script` だけをスタブの関数に差し替えて `package.loaded` に置く。スタブの `talk_to_script` の振る舞い（テキストを返す）は変えない（1.6）。
- `conformance_test.rs`:
  - `conformance_lua_tag_at` を、`_internal.tag_at` を左から回す読み手に替える（S6 で）。S3 から S6 の間は、Lua の写しと Rust の両方を同じ `CASES` で回す。
  - `conformance_shows_text` の空のスタブ（`package.preload["@pasta_sakura_script"] = function() return {} end`）を、本物の `register` の表に替える（S4 で。S5 で最初の殻が `_internal` を求めると、空のスタブのままでは落ちる）。
  - Rust の `Tokenizer`・pest の文法との照合は今のまま残す（6.6）。
- `scriptlibs/lua_test/mocks.lua`: 読み込みの時と、`install()`・`reset()` の頭で、`package.loaded["@pasta_sakura_script"]` に本物の `_internal` があれば掴み直す（`mocks.reset()` の後に `lua_test.mocks` を読み直す作者のテストでも、前に掴んだ本物を失わない）。`make_sakura_script` が返す替え玉に `_internal` を入れる。`install(opts)` で作者が渡した `sakura_script` の替え玉に `_internal` が無ければ、掴んだ本物を入れる（OPEN QUESTION 3 で確定）。本物が無い環境（pasta の外の素の Lua）では何も入れない（1.8）。
- `tests/fixtures/legacy_shell/actor_style.lua`: 移す前の `actor_style.lua` をそのまま写す。`shell_contract_test.lua` が `dofile` で読み、殻の `STYLE.through` と同じ出力になることを確かめる（2.5）。

#### BuildSpeedProbe（`tests/sakura_build_speed_test.rs`）

| Field | Detail |
|-------|--------|
| Intent | 組み立て 1 回の時間を測って出力する |
| Requirements | 9.1, 9.2, 9.3, 9.4, 9.5 |

**Contracts**: Batch [x]

##### Batch / Job Contract

- Trigger: `cargo test -p pasta_lua --release --test sakura_build_speed_test -- --nocapture`（x86 は `--target i686-pc-windows-msvc` を足す）。走らせ方はファイルの `//!` に書く。
- Input: `lua_unittest_runner.rs` と同じく本物の `@pasta_sakura_script`・`@pasta_log` ほかを登録した `Lua` で、`BUILDER.build` に固定のトークン列を渡す。トークン列は、2 人のアクターの 4 回の切り替え、サーフェスの指定、着せ替えの既定（`dressup`）と bind のタグ、装い（`font`）のあるアクター、台詞の中の引数の無い `\c`、`TAG.arg`・`TAG.num` を通すト書きの置き場を含む（9.1）。`STORE.appearance` と同じ形の表を渡し、毎回作り直す。
- Output: 3 回測った最短の、1 回あたりのマイクロ秒を `println!` する（`std::time::Instant`。9.2）。時間で `assert` しない（9.3）。組み立ての結果が空でないことだけを確かめる。
- 1 本だけの別のファイルに置き、ほかのテストと並んで走らないようにする（`parse_speed_test.rs` の前例）。`#[ignore]` は付けない。debug ビルドでも CI の x86・x64 で走り、壊れていないことを確かめる（10.1）。
- 記録（9.4・9.5）: `research.md` の「計測」の節に、機械（CPU・OS）・入力（このファイルのコミット）・ビルド（release の x86 と x64）・1 回あたりの時間を、移す前と移した後で並べる。

### マニュアル

#### Docs

- `talk-output.md` は、3 つの Lua のモジュールを殻と書き、計算が `@pasta_sakura_script` の `_internal`（`crates/pasta_lua/src/sakura_script/appearance.rs`・`actor_style.rs`・`tag.rs`）にあると書く。タグの読み取りは `SAKURA_TAG_PATTERN` から作った 1 つの正規表現で、Lua の写しは無いと書く。801 行の「定義は 4 か所」は、Rust（正）と pest・tmGrammar の 3 か所に直す（11.1・11.2）。
- `pasta-sakura-script.md` は、`_internal` が殻のための内部用で版が上がると変わりうること、作者は `pasta.shiori.appearance`・`actor_style`・`tag` を使うことを書く。関数の名前と引数は書かない（8.3・11.3）。
- `node book/tools/gen-skill-refs.mjs` で references を作り直し、`testing-lint.md` を手で直す（11.4）。

## Data Models

### Domain Model

記録の表（`AppearanceState`）。`pasta/store.lua` と `appearance_new` が同じ形で作る。

| キー | 値 | 意味 |
|------|----|------|
| `actors` | `{ [アクター名] = { surface = 文字列?, binds = { [カテゴリ] = { [パーツ] = 0\|1 } \| false }, order = { [カテゴリ] = { パーツ, … } }? } }` | アクターごとの既知の見た目。`binds[cat] = false` は不明 |
| `spots` | `{ [スポットの数] = { surface = 文字列?, binds = { [カテゴリ] = { [パーツ] = 0\|1\|false } } } }` | スポットに今出ている見た目。パーツの `false` は不明、値なしは `""` の値を見る |
| `owners` | `{ [スポットの数] = アクター名 }` | スポットの直前の話者（`mouse.lua` が読む） |
| `last_spots` | `{ [アクター名] = スポットの数 }` | アクターが前回出たスポット |
| `detached` | `true` か値なし | スコープの切り替えの後、次の `restore` まで記録を止める |

装いの状態（`ActorStyleState`）: `{ used = { [スポット] = 真偽 }, styled = { [スポット] = 真偽 }, any = 真偽 }`。`BUILDER.build` が呼び出しごとに作る。

巻き戻しの控え（`looks[name]`）は `actors[name]` を `SLOT_VARS.writable` で写して TOML に書いた物で、読み戻すと数は `Integer` で来る。`write_all` はこれを `look` として読むだけである。

### Data Contracts & Integration

- 不変条件: 表を Rust の構造体に読み直さない。キーを足したり、作者が足したキーを消したりしない。
- x86 では `mlua::Integer` が `i32` で、2^31 を超える整数は `Value::Number` で来る。スポットの番号・位置・着せ替えの値を `Value::Integer` だけで受けない（`Value` のまま持つか、数として読む）。位置は `i64` で返す。

## Error Handling

### Error Strategy

- 型の違う引数（7.3）: 引数を `Value` で受けて型を確かめ、移す前の Lua でもエラーになる型（`text`・`s` に文字列でない値、`state` に表でない値、`TAG.num` に数に直せない値、連結できない値、`nil` のキーへの書き込み）は `mlua::Error::RuntimeError` を返す。文言は揃えない。mlua の `String` の型変換で受けないのは、数が文字列に変わり、Lua でエラーだった引数が通ってしまうためである。
- Lua でエラーにならなかった値は、組み立ての呼び手が使う範囲でエラーにしない（1.1）。
- Rust の関数は作者の関数も `__index` の関数も呼ばない。エラーは引数の検査と mlua の表の操作（メモリ不足）からだけ起きる。
- 出力の途中でエラーになったときも、`observe`・`restore` が書きかけた記録の表を戻さない。Lua の版も途中まで書いてからエラーになるので、同じ振る舞いである。

### Monitoring

- 新しいログは出さない。

## Testing Strategy

テストは x86 と x64 の両方で走る（CI の `build.yml` が `--target` ごとに `cargo test --all` を回す。10.1）。`cargo build`・`cargo test` の前に環境変数 `NoDefaultCurrentDirectoryInExePath` を外す（外さないと LuaJIT のビルドが失敗する）。

### Rust の単体テスト（`#[cfg(test)]`）

- `tag.rs`（Lua を使わない）: `tag_at` が `conformance_test.rs` の `CASES` の各入力で、移す前の Lua の写しと同じ 4 つの値と次の位置を返すこと。閉じない角括弧・閉じない囲み・空の囲み `\_?\_?`・引数つきの `\_?[x]`・末尾の `\`・`\\`・`\%`・UTF-8 でないバイトを引数と囲みに含む入力（6.5・1.7）。期待は S3 で Lua の写しから取った値を書き写す。
- `tag.rs`: `escape_arg` が `\`・`%`・`]`・`,`・`"` の組み合わせで Lua の `TAG.arg` と同じ文字列を返すこと（6.4）。`tag_num` が `0`・`-0`・`1.5`・`2^53`・`-2^53`・`1e15`・`inf`・`-inf`・`nan`・数の文字列で、Lua の `TAG.num` と同じ文字列を返すこと（6.3。`Lua::new()` を使う）。`2^40` は x86 で `Value::Number`、x64 で `Value::Integer` で来ることを `cfg(target_pointer_width)` で分けて確かめ、出力はどちらも同じであること（10.2）。
- `appearance.rs`（`Lua::new()` で表を作る）: 話者・スポットごとのサーフェス、着せ替えの付け外しとトグル、スコープの切り替えで記録を止めること、同じアクターが続くときに復旧しないこと、先頭のタグ列の明示の指定を優先すること、アクター未指定の記録、`write_all` が表を変えないこと（4.1〜4.3）。`state.actors` が呼び出しの前後で同じ表であること（3.1）。スポットの番号 `2^33` が x86 と x64 で同じキーとして読み書きされること（10.2）。
- `appearance.rs`: TOML から読み戻した形（`Integer` の値・`binds` の `false`・空の `order`）の `look` から、移す前と同じタグ列を書くこと（3.5）。
- `actor_style.rs`: 5.1 に挙げた 5 つの振る舞い。
- 7.2: トークンの表と記録の表に、呼ばれたら数を数える `__index` の関数を付けても、数が 0 のままであること。
- 7.3: `observe` の `text` に数、`tag_arg` に数、`tag_num` に `nil`、`restore` の `state` に文字列を渡すと Lua のエラーになること。

### Lua のテスト（`lua_unittest_runner.rs`）

- 今ある `appearance_test.lua`・`actor_style_test.lua`・`store_appearance_test.lua`・`sakura_builder_test.lua`・`talk_output_characterization_test.lua`・`cue_render_test.lua`・`checkpoint_test.lua` ほかを、期待を変えずに通す（1.1〜1.6）。
- `tag_test.lua`（新規・S2）: 移す前の `TAG` の `num`・`arg`・`bang` の端の値の出力を特性化する。`TAG.num` の文字列（`"3.0"`・`" 5 "`・`"0x10"` はそのまま、`"abc"` はエラー）を含む。移した後も同じ期待で通す（6.3・6.4）。
- `shell_contract_test.lua`（新規）:
  - `coroutine.create` の中で 3 つの殻の関数を呼び、`coroutine.resume` が `true` を返すこと（7.1）。
  - `mocks.install()` の後に、`package.loaded` から殻と `sakura_builder` を消して読み直し、`BUILDER.build` が移す前と同じ文字列を返すこと（1.8）。読み直す前に `package.loaded` の `@pasta_sakura_script`・殻・`sakura_builder` の値を控え、終わりに `mocks.reset()` の後で全部戻す（後に走るテストが替え玉を掴まないようにする）。
  - 移す前の `actor_style.lua`（`tests/fixtures/legacy_shell/`）を `dofile` で読み、殻の `STYLE.through` と同じ出力になること（2.5）。
  - UTF-8 でないバイトを含む `raw_script` を組み立てに通し、S2 で Lua の版から取った出力と 1 バイトも違わないこと（1.7）。
- 殻の戻り値の数: `select("#", APPEARANCE.tag_at(s, i))` が、囲みで 4、ほかで 3 であること（2.4）。

### E2E

- `SHIORI.request` を通す今の E2E を、期待を変えずに通す（1.1・1.6）。スタブを直したテスト（`tests/common/mod.rs` を使う 7 ファイル・`event_handler_test.rs`）も期待は変えない。

### 計測

- `sakura_build_speed_test.rs` は時間で落ちない（9.3）。数字は S1 と S9 で release の x86・x64 で取り、`research.md` に記録する（9.4・9.5）。

## Performance & Scalability

- 合否に速さは使わない。数字を記録するだけである。
- 見込み: `observe`・`through` は待ちのタグが字ごとに並ぶ出力を、今は Lua で `\` ごとに `tag_at` を呼んで読んでいる。移した後は 1 回の呼び出しで Rust の中で読む。組み立ての 6 か所は作者が書いた短いテキストを読むので、`\` 1 つごとに Lua から Rust を 1 回呼ぶ。`mlua::String::as_bytes()` で借りるので、呼ぶたびに全体を写さない。
- 正規表現は `LazyLock` で 1 度だけ作る。

## Migration Strategy

System Flows の「移し方の段」の S1〜S10 で進める。各段の終わりに確かめる物:

| 段 | 内容 | 確かめる物 |
|----|------|-----------|
| S1 | 計測を足し、移す前の数字を取る | release の x86・x64 の数字を `research.md` に記録 |
| S2 | `tag_test.lua` と `shell_contract_test.lua` の特性化の部分（不正なバイト列・控え）を足す | 移す前の Lua で通る |
| S3 | `tag.rs` と単体テスト、Lua の写しとの照合 | `conformance_test.rs` で Rust と Lua の写しが一致 |
| S4 | `_internal` の登録、スタブ（`conformance_shows_text` の空のスタブを含む）と `mocks.lua` の直し | 全部のテストが今のまま通る |
| S5 | `tag.lua` を殻にする | Lua のテスト・E2E |
| S6 | `APPEARANCE.tag_at` を `_internal.tag_at` にし、Lua の写しを消す。`conformance_test.rs` の Lua の読み手を替える | Lua のテスト・適合テスト |
| S7 | `appearance.rs` と単体テスト、`appearance.lua` を殻にする | Lua のテスト・E2E |
| S8 | `actor_style.rs` と単体テスト、`actor_style.lua` を殻にする | Lua のテスト・E2E・古い版の確かめ |
| S9 | 移した後の数字を取る | `research.md` に並べて記録 |
| S10 | マニュアル・references・`testing-lint.md` | `gen-skill-refs.mjs` の検査 |

- 戻すときは、その段のコミットを `git revert` する。S7・S8 は殻と Rust を同じコミットに入れ、片方だけが残らないようにする。
- references の作り直しと `testing-lint.md` は `.claude/skills/` の下にある。書き込みが拒まれたときは、回避策を探さずに開発者に許可を求める。

## Open Questions / Risks

2026-12-18 の設計のディスカッションで、全議題を推奨案で確定した。

1. **`_internal` の名前の置き方**（確定）: 下位の表 1 つ（`_internal`）に 11 個の関数を平らな名前で置く。ほかの案は、殻ごとの下位の表 3 つ（`_appearance`・`_actor_style`・`_tag`）と、`@pasta_sakura_script` の平らな名前。
2. **`tag_at` の前提を外れた呼び出し**（確定。呼び手はどれも `\` を確かめてから呼ぶので出力は変わらない。想定外の呼び方を推測で救わない）: `i` が整数でなければエラー、範囲の外か `\` でない位置なら `nil, nil, i + 1`。Lua の写しは位置の字を見ずに `\` として読んでいた（`tag_at("xs1", 1)` は `"s1"`）。戻り値の数（囲みは 4、ほかは 3）は写しと同じにする。
3. **作者の替え玉への `_internal` の入れ方**（確定。要件 1.8 を作者が渡した替え玉でも守るため）: `mocks.install(opts)` で作者が渡した `sakura_script` の替え玉に `_internal` が無ければ、本物を書き足す（作者の表を書き換える）。ほかの案は、既定の替え玉にだけ入れ、作者の替え玉では `testing-lint.md` に「`_internal` を写す」と書く。
4. **表を生で読むこと**（確定。要件 7.2 を構造で守るため）: Rust は記録の表・トークン・`dressup`・控えを `raw_get`・`lua_next` で読み、`__index`・`__pairs` を通らない（7.2 を構造で守る）。作者がメタテーブルを付けた表を渡したときだけ、移す前と違いが出る。
5. **計測の形**（確定。普段のテストと CI でも走らせ、入力が壊れたらすぐ分かるようにする）: `#[ignore]` の無いテスト 1 本で、3 回測った最短の 1 回あたりの時間を出力する。入力は Components の BuildSpeedProbe に書いた固定のトークン列。
6. **`new` も Rust へ移すこと**（確定。要件の In scope のとおり）: 要件の In scope のとおり `appearance_new`・`style_new` を Rust に置く。殻の Lua で表を作るほうが短いが、Rust の単体テストが空の表を作るのに同じ関数を使える。

- **数の表記**: 数を文字列にする所は全部 `coerce_string` を通すので、LuaJIT と表記がずれない。0・1 などの小さな整数を Rust で直接書く近道を入れるときは、14 桁以下の整数に限る（`%.14g` と同じになる範囲）。
- **`__pairs` と `__index`**: Rust は表を生で読む。pasta が作る表（記録の表・トークン・`pasta.toml` から作る `dressup`・控え）はメタテーブルを持たないので出力は変わらない。作者がメタテーブルを付けた表を渡したときだけ、Lua の版と違いが出る（OPEN QUESTION 4）。
- **替え玉**: 作者が `mocks.install` を使わずに自分で `package.loaded["@pasta_sakura_script"]` を替えてから殻を初めて読むと、`_internal` が無くて読み込みでエラーになる。殻は読み込みの時に「`_internal` が無い」と分かる文言でエラーを出す。
