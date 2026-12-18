# 設計: save-variable-defaults

## Overview

**Purpose**: 作者が `pasta.toml` の `[save.default]` にグローバル変数（`＄＊名前`）の既定値を書くと、読み込みのとき、値の無い変数にだけ既定値が入る。保存した値は上書きされない。版を上げて足した変数も、前からの利用者のところで値を持つ。

**Users**: 版を上げながらゴーストを配る作者と、条件（`＆＄＊好感度≧１０`）にグローバル変数を書く作者が使う。

**Impact**: 今は pasta が 6 つの変数にだけ読み込みで値を入れている（`pasta/save.lua`）。この設計は、その手当てを「pasta の 5 つの既定値＋作者の表」を回す 1 つの関数にまとめ、起動の読み込みと `＞スロット消去`・`＞スロット読込` の後で呼ぶ。既定値の誤りは、pasta.dll と `pasta_check validate` が `pasta_core` の同じ規則で見つける。

```toml
# pasta.toml（日本語のキーは引用符で囲む。toml 1.2.1 は引用符なしの日本語キーを構文エラーにする）
[save.default]
"好感度" = 0
"呼び名" = "あなた"
"スロット好感度" = 0
"クリック待ち時間" = 2000   # pasta の既定値 3000 の代わり
```

### Goals

- `[save.default]` の行が、値の無いグローバル変数にだけ、作者のシーンと Lua が最初に読む前に入る。
- 壊れた既定値は Phase 1（`PastaConfig::parse`）で読み込みエラーになり、保存したデータのファイルは変わらない。
- `pasta_check validate` が pasta.dll と同じ規則で誤りを示し、既定値を書いた変数に `cond-var-unassigned` を出さない。

### Non-Goals

- ローカル変数の既定値、DSL で既定値を書く口（D1 で採らない）。
- 動いている最中に値なしになった変数へ入れ直すこと（要件 2.6）。
- 既定値を書いたのに辞書で使っていない変数の注意。
- 2^53 を超える整数の丸め（`@pasta_config` の今の変換。`[ghost]` と同じ）。
- DSL の `＄＊end` を Lua の予約語として弾くこと（Lua の予約語の一覧は既定値の名前の検査だけに使う）。

## Boundary Commitments

### This Spec Owns

- `pasta.toml` の `[save.default]` の読み方と検査の規則（型・名前・予約の名前・毎回 `切` の変数）。規則の置き場は `pasta_core::save_default`。
- pasta が値の無い時だけ入れる 5 つの既定値の表と、作者の表をキーごとに重ねた「実際の既定値の表」（Lua の `pasta.save_default`）。
- 既定値を入れる時点: 起動の読み込み（`pasta.save` の最初の `require`）、`＞スロット消去` の後、`＞スロット読込` の後。
- 検査の `config-save-default` と、`cond-var-unassigned` の対象から既定値を書いた変数を外すこと。
- `ENGINE_SAVE_VARS` の置き場（`pasta_check` から `pasta_core` へ移す）。

### Out of Boundary

- 保存の書式・保存先・保存する時期（`@pasta_persistence`・`lifecycle.rs`）。
- スロットに保存する中身と、スロットへ写す変数の決まり（`slot_vars.lua` の `is_slot`・`copy`・`restore`）。`CHECKPOINT.restore` の動き。
- `OnPastaSetSaveVariable`（外からの代入）。
- `[persistence]`・`[ghost]` の読み方。`＄＊pasta_talk_interval_*` が `[ghost]` へ戻る決まり。
- `runtime/module_registry.rs`・`sakura_script/`・`appearance.lua`・`actor_style.lua`・`tag.lua`・tmGrammar・`talk-output.md`（同じウェーブの `appearance-in-rust` の持ち場）。

### Allowed Dependencies

- 依存の向き: `pasta_core::save_default` ← `pasta_lua::loader::config::save_default`・`pasta_check::validate::config`。pasta_core は pasta_dsl に頼らず、名前の判定（`pasta_dsl::parser::is_id`）を呼び出し側から受ける。
- Lua: `pasta.save_default` は `@pasta_config` だけを `pcall(require, …)` で読む。`pasta.save` を `require` しない（入れ先は引数で受ける）。`pasta.save`・`pasta.shiori.event.slot` が `pasta.save_default` を呼ぶ。
- 既存の部品: `toml`（`DeTable` の span）・`@pasta_config`（`custom_fields` をそのまま渡す今の道）・`SLOT_VARS.is_slot`。
- 新しい crate・Rust 製の Lua モジュールは足さない。`Cargo.lock` は変えない。

### Revalidation Triggers

- `pasta_core::save_default` の規則（受ける型・予約の名前・毎回 `切` の変数）を変えたとき: pasta.dll と検査の一致テスト（`validate_parity_test.rs`）を回し直す。
- pasta が値を入れる変数を足すとき（`novel-state-reads` の見込み）: `ENGINE_SAVE_VARS` と `pasta/save_default.lua` の表の両方に足す。一致テスト `engine_save_vars_have_values_after_load` が片方だけの追加を見つける。
- `SLOT_VARS.restore`・`CHECKPOINT.restore` の呼び方、またはスロット読込の道を変えたとき: スロットの既定値の手当て（要件 2.9・2.10）を確かめ直す。
- `@pasta_config` の渡し方（`module_registry.rs`）を変えたとき: `pasta.save_default` の読み方を確かめ直す。

## Architecture

### Existing Architecture Analysis

- グローバル変数の読み書きは、どれも `require("pasta.save")` の 1 つの表を通る（生成コードの `save.名前`・`act.save`・Lua の `SAVE`）。`pasta/save.lua` の本体は最初の `require` で 1 回だけ走る。ここで値を入れれば、誰が最初に読んでも既定値が見える。
- ランタイムの構築は `@pasta_config` → `@pasta_persistence` の登録 → `main` → `pasta.shiori.entry` → `pasta.scene_dic` の順（`runtime/factory.rs:69-96`）。`pasta.save` を読む時点で `@pasta_config` は必ず在る。
- `pasta.toml` の誤りで起動を止める検査は `PastaConfig::parse`（ローダの Phase 1）に置く。ここで止まればランタイムを作らないので、終了の自動保存も走らない。
- 前例: `loader/config/line_end_wait.rs` と `pasta_check/src/validate/config.rs` の `read_line_end_waits` の対（行つきの誤り、飛び先の検査を省かない誤り）。`pasta_core/src/registry/cue_alias.rs`（pasta.dll と検査が同じ規則の関数を呼び、名前の判定を引数で受ける）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph pasta_core
        Rule[save_default 規則]
    end
    subgraph pasta_lua_Rust
        Parse[PastaConfig parse]
        LoaderCheck[loader config save_default check]
        CustomFields[custom_fields]
    end
    subgraph pasta_lua_Lua
        PastaConfig[at pasta_config]
        SaveDefault[pasta save_default]
        Save[pasta save]
        Slot[pasta shiori event slot]
    end
    subgraph pasta_check
        ValidateConfig[validate config read_save_defaults]
        Conditions[validate conditions]
    end
    Parse --> LoaderCheck
    LoaderCheck --> Rule
    Parse --> CustomFields
    CustomFields --> PastaConfig
    PastaConfig --> SaveDefault
    Save --> SaveDefault
    Slot --> SaveDefault
    ValidateConfig --> Rule
    ValidateConfig --> Conditions
```

- 選んだ形: 規則は pasta_core の純粋な関数、検査の入口は両側の設定の段、値を入れるのは Lua の 1 つのモジュール。
- 既存の形を保つもの: `custom_fields` → `@pasta_config` の道、`PastaConfig::parse` の検査の並び、`pasta_check` の段の並びと省く理由。
- 新しい部品の理由: `pasta_core::save_default` は pasta.dll と検査の判断を 1 つにする（要件 5.5）。`pasta.save_default` は 3 つの時点で同じ既定値の表を使う（D5）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
| ----- | ---------------- | --------------- | ----- |
| 設定の読み | `toml 1.2.1+spec-1.1.0`（今の依存） | `[save.default]` の読み、`DeTable` の span から行を取る | 引用符なしの日本語キーは受けない（research.md 10.1） |
| 共有の規則 | `pasta_core`（今の crate） | 型・名前・予約の名前の判定とエラーの文言 | `thiserror` を使う（今の依存） |
| Lua ランタイム | LuaJIT 2.1（mlua） | 既定値を入れる | `@pasta_config` は TOML の整数を Lua の数にする |

## File Structure Plan

### New Files

```
crates/
├── pasta_core/src/
│   └── save_default.rs              # 既定値の規則・ENGINE_SAVE_VARS・Lua の予約語・エラーの文言と単体テスト
├── pasta_lua/
│   ├── src/loader/config/
│   │   └── save_default.rs          # pasta.dll の検査。行を付けて toml::de::Error にする
│   ├── pasta_scripts/pasta/
│   │   └── save_default.lua         # 実際の既定値の表（pasta の 5 つ＋作者の表）と fill
│   └── tests/
│       └── save_default_e2e_test.rs # 読み込み・版の更新・終了の保存・スロット・誤りで止まる・保存ファイル不変
```

### Modified Files

- `crates/pasta_core/src/lib.rs` — `pub mod save_default;` と `pub use save_default::{…}` を足す。**共有のファイル**: `appearance-in-rust` が同じ所に行を足すと小さな衝突が起きうる。
- `crates/pasta_lua/src/loader/config/mod.rs` — `mod save_default;` と、`PastaConfig::parse` の `line_end_wait::check` の直後に `save_default::check(content, &custom_fields)?;` を 1 行足す。
- `crates/pasta_lua/pasta_scripts/pasta/save.lua` — 5 つの既定値のループを `require("pasta.save_default").fill(save)` に置き換える。`既読スキップモード` を `切` にする行は残す。
- `crates/pasta_lua/pasta_scripts/pasta/shiori/event/slot.lua` — `GLOBAL.slot_clear` と `GLOBAL.slot_load` で既定値を入れる（要件 2.9・2.10）。
- `crates/pasta_check/src/validate/builtins.rs` — `ENGINE_SAVE_VARS` の定義を消し、`pub use pasta_core::ENGINE_SAVE_VARS;` にする（公開の道は変えない）。
- `crates/pasta_check/src/validate/config.rs` — `GhostConfig::save_defaults` と `read_save_defaults` を足す。
- `crates/pasta_check/src/validate/report.rs` — `FindingKind::ConfigSaveDefault`（`ConfigLineEndWait` の次）。分類は誤り。`skip_reasons` には入れない。
- `crates/pasta_check/src/validate/conditions.rs` — `check`・`unassigned` が既定値の名前を受け、代入済みに数える。
- `crates/pasta_check/src/validate/mod.rs` — `conditions::check(&scenes, &parsed, &config.save_defaults)`。
- テスト: `crates/pasta_lua/tests/loader/config_test.rs`、`crates/pasta_lua/tests/lua_specs/slot_event_test.lua`、`crates/pasta_check/tests/validate_parity_test.rs`、`crates/pasta_check/tests/validate_config_test.rs`、`crates/pasta_check/tests/validate_conditions_test.rs`。
- マニュアル: `book/src/grammar/variables.md`、`book/src/reference/pasta-toml.md`、`book/src/debug/validate.md`、`book/src/internals/loader.md`、`book/src/internals/internal-modules.md`（SAVE モジュールの内部）、`book/src/internals/shiori.md`（スロットの保存と読込）、`book/src/grammar/call-jump.md`（`＞スロット消去` の 1 文）、`book/src/internals/execution-model.md`（初回の `require` の流れ）、`book/src/lua/script-api.md`（`## SAVE` に既定値の 1 文）。
- スキルの生成ファイル: `.claude/skills/pasta-ghost-authoring/references/variables.md`・`pasta-toml.md`・`call-jump.md`、`.claude/skills/pasta-lua-coding/references/internal-modules.md`（`book/tools/gen-skill-refs.mjs` で作り直す）。

## System Flows

### 起動の読み込み

```mermaid
sequenceDiagram
    participant Loader as PastaLoader
    participant Cfg as PastaConfig parse
    participant Core as pasta_core save_default
    participant Rt as Runtime
    participant Save as pasta save
    participant SD as pasta save_default
    Loader->>Cfg: Phase 1 pasta.toml
    Cfg->>Core: check_save_defaults
    alt 誤りがある
        Core-->>Cfg: errors
        Cfg-->>Loader: LoaderError config
        Note over Loader: ランタイムを作らない 保存ファイルは変わらない
    else 誤りが無い
        Loader->>Rt: Phase 6 ランタイムを作る at pasta_config を登録
        Rt->>Save: 最初の require
        Save->>Save: persistence load と 既読スキップモードを切
        Save->>SD: fill save
        SD->>SD: pasta の 5 つ と 作者の表を重ねた表を回す
        Note over Save: 値が nil のキーだけに入る
    end
```

- 最初の `require` を誰がしても（最初の SHIORI のイベント、`scripts/` の Lua、終了の自動保存）、表を返す前に `fill` が終わっている（要件 2.4・4.3）。
- 辞書の再読込は前のランタイムを放してから新しいランタイムを作るので、新しい `pasta.save` で同じ手当てが走る（要件 2.6）。

### スロットの消去と読込

```mermaid
flowchart TB
    Clear[スロット消去] --> R0[SLOT_VARS restore 空]
    R0 --> F0[fill save is_slot]
    Load[スロット読込] --> Here{控えが在るか}
    Here -->|無い| R1[SLOT_VARS restore entry.slot]
    R1 --> F1[fill save is_slot]
    Here -->|在る| W[cp は entry の写し]
    W --> F2[fill cp.slot is_slot]
    F2 --> CR[CHECKPOINT restore act cp]
    CR -->|成功| Done[頭出しの前と settle で cp.slot を戻す 既定値も入る]
    CR -->|失敗| Back[前の値へ戻る 既定値も残らない]
```

- 控えの在るスロットは、写し `cp.slot` に既定値を足してから `CHECKPOINT.restore` に渡す。頭出しの前と `settle` の 2 回の戻しの両方に既定値が入る。保存したスロット（`pasta_slots` の中身）は写しの元なので変わらない（要件 2.11）。
- `SLOT_VARS.restore` の中では入れない。`CHECKPOINT.restore` の失敗の戻しも同じ関数を通るので、動いている最中の値なしに入れ直してしまう（要件 2.6）。
- 対象はスロット変数（`SLOT_VARS.is_slot`）だけにする。スロットの消去・読込はスロット変数でない変数を変えないので、ほかの変数へ入れ直すことはしない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
| ----------- | ------- | ---------- | ---------- | ----- |
| 1.1 | `[save.default]` の行を既定値として読む | SaveDefaultLua, LoaderSaveDefaultCheck | `SAVE_DEFAULT.fill`、`check` | 起動の読み込み |
| 1.2 | キー＝`＄＊` を外した名前 | SaveDefaultLua | `SAVE_DEFAULT.fill`（キーをそのまま `save[key]` に） | 起動の読み込み |
| 1.3 | 数値と文字列 | SaveDefaultRule | `SaveDefaultValue` | — |
| 1.4 | 表が無い | SaveDefaultRule, SaveDefaultLua | `check_save_defaults(Absent)`、`author_table()` が空 | — |
| 1.5 | 表が空 | SaveDefaultRule, SaveDefaultLua | 空の `Table` は誤りなし | — |
| 2.1 | 値が無い時に入れる | SaveDefaultLua, SaveModule | `fill` は `target[k] == nil` の時だけ | 起動の読み込み |
| 2.2 | 値が在る時は残す | SaveDefaultLua | 同上 | 起動の読み込み |
| 2.3 | 型の違う保存値を残す | SaveDefaultLua | 型を見ない | 起動の読み込み |
| 2.4 | 最初に読む前に入れる | SaveModule | `pasta.save` の本体で `fill` | 起動の読み込み |
| 2.5 | 値の無い変数の失敗を出さない | SaveModule | 値が在る | — |
| 2.6 | 入れる時点を限る | SaveModule, SlotEvent | 3 か所だけで `fill` を呼ぶ | 両方 |
| 2.7 | 終了で保存 | SaveModule | 今の自動保存（変えない） | — |
| 2.8 | 書いていない変数は今どおり | SaveDefaultLua | 表に無いキーに触れない | — |
| 2.9 | スロット消去の後 | SlotEvent | `fill(save, is_slot)` | スロット |
| 2.10 | スロット読込の後 | SlotEvent | `fill(save, is_slot)`・`fill(cp.slot, is_slot)` | スロット |
| 2.11 | スロットの中身を変えない | SlotEvent | 写し `cp.slot` にだけ足す | スロット |
| 3.1 | 型の誤り | SaveDefaultRule, LoaderSaveDefaultCheck | `SaveDefaultError::WrongType` | 起動の読み込み |
| 3.2 | 表でない | SaveDefaultRule | `SaveDefaultError::NotTable` | — |
| 3.3 | `既読スキップモード` | SaveDefaultRule | `SaveDefaultError::EveryBoot` | — |
| 3.4 | 予約の名前（音量の 3 つは除く） | SaveDefaultRule | `SaveDefaultError::Reserved` | — |
| 3.5 | 書けない名前 | SaveDefaultRule | `SaveDefaultError::BadName`（`is_id`＋Lua の予約語） | — |
| 3.6 | キー・行・中身を示す | LoaderSaveDefaultCheck, SaveDefaultRule | `at_line` | — |
| 3.7 | 保存ファイルを変えない | LoaderSaveDefaultCheck | Phase 1 で止める | 起動の読み込み |
| 3.8 | 黙って既定に戻さない | LoaderSaveDefaultCheck | `[persistence]` と別の道 | — |
| 3.9 | `[save]` のほかのキーを通す | SaveDefaultRule, LoaderSaveDefaultCheck | `default` だけを読む | — |
| 4.1 | `既読スキップモード` は毎回 `切` | SaveModule | 今の行を残す | 起動の読み込み |
| 4.2 | 5 つの変数の今の既定値 | SaveDefaultLua | `ENGINE_DEFAULTS` | — |
| 4.3 | 同じ時点で入れる | SaveModule | 1 回の `fill` | 起動の読み込み |
| 4.4 | 作者がキーごとに置き換える | SaveDefaultLua | 重ねた表 | — |
| 4.5 | 新しい値の検査を足さない | SaveDefaultRule | 型の検査だけ | — |
| 5.1 | 既定値の変数に注意を出さない | ValidateSaveDefaults, ConditionsCheck | `GhostConfig::save_defaults` | — |
| 5.2 | 代入も既定値も無ければ今どおり | ConditionsCheck | 同上 | — |
| 5.3 | 同じ誤りを行つきで示す | ValidateSaveDefaults | `FindingKind::ConfigSaveDefault` | — |
| 5.4 | 誤りの後も検査を続ける | ValidateSaveDefaults | `skip_reasons` に入れない | — |
| 5.5 | pasta.dll と同じ判断 | SaveDefaultRule | 両側が `check_save_defaults` を呼ぶ | — |
| 5.6 | 6 つの変数を今どおり扱う | ConditionsCheck | `ENGINE_SAVE_VARS`（pasta_core へ移す） | — |
| 6.1 | 変数の章 | Docs | `variables.md` | — |
| 6.2 | `pasta.toml` の頁 | Docs | `pasta-toml.md` | — |
| 6.3 | 検査の頁 | Docs | `validate.md` | — |
| 6.4 | 既定値を使う理由を 1 か所に | Docs | `variables.md` | — |
| 6.5 | references の作り直し | Docs | `gen-skill-refs.mjs` | — |
| 6.6 | ローダの内部の頁 | Docs | `internals/loader.md` | — |
| 7.1 | 入れる・残す・型・保存のテスト | Tests | `save_default_e2e_test.rs` | — |
| 7.2 | 誤りで止まる・ファイル不変のテスト | Tests | `config_test.rs`・`save_default_e2e_test.rs` | — |
| 7.3 | 版の更新のテスト | Tests | `save_default_e2e_test.rs` | — |
| 7.4 | スロットのテスト | Tests | `save_default_e2e_test.rs`・`slot_event_test.lua` | — |
| 7.5 | 5 つの変数の置き換えのテスト | Tests | `save_default_e2e_test.rs` | — |
| 7.6 | 検査のテストと一致 | Tests | `validate_*_test.rs`・`validate_parity_test.rs` | — |
| 7.7 | x86 と x64 | Tests | ポインタの幅に頼らない期待 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
| --------- | ------------ | ------ | ------------ | ---------------- | --------- |
| SaveDefaultRule | pasta_core | 既定値の規則とエラーの文言 | 1.3-1.5, 3.1-3.6, 3.9, 4.5, 5.5, 5.6 | `is_id`（呼び出し側、P0） | Service |
| LoaderSaveDefaultCheck | pasta_lua（Rust、Phase 1） | 誤りで読み込みを止める | 1.1, 3.1-3.9 | SaveDefaultRule（P0）、`toml`（P0） | Service |
| SaveDefaultLua | pasta_lua（Lua） | 実際の既定値の表と `fill` | 1.1, 1.2, 1.4, 1.5, 2.1-2.3, 2.8, 4.2, 4.4 | `@pasta_config`（P0） | Service, State |
| SaveModule | pasta_lua（Lua） | 起動の読み込みで既定値を入れる | 2.4-2.7, 4.1, 4.3 | SaveDefaultLua（P0）、`@pasta_persistence`（P0） | State |
| SlotEvent | pasta_lua（Lua） | スロットの消去・読込の後に入れる | 2.6, 2.9-2.11 | SaveDefaultLua（P0）、`SLOT_VARS`（P0） | Service |
| ValidateSaveDefaults | pasta_check | 誤りの報告と既定値の名前 | 5.1, 5.3, 5.4 | SaveDefaultRule（P0） | Service |
| ConditionsCheck | pasta_check | 既定値の名前を代入済みに数える | 5.1, 5.2, 5.6 | ValidateSaveDefaults（P0） | Service |
| Docs | book・references | 作者向けの説明と内部の頁 | 6.1-6.6 | `gen-skill-refs.mjs`（P1） | — |
| Tests | 各 crate | 振る舞いと一致の確認 | 7.1-7.7 | — | — |

### pasta_core

#### SaveDefaultRule（`crates/pasta_core/src/save_default.rs`）

| Field | Detail |
| ----- | ------ |
| Intent | `[save.default]` の書き方が正しいかを決め、誤りの文言を作る |
| Requirements | 1.3, 1.4, 1.5, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.9, 4.5, 5.5, 5.6 |

**Responsibilities & Constraints**

- 判定はこの関数だけが持つ。pasta.dll と `pasta_check` は toml の値をここの入力の形に写して呼ぶ。
- 1 つのキーには最初に当たった誤りを 1 つだけ返す。順番は、書けない名前 → `既読スキップモード` → 予約の名前 → 型。キーの間では、キーの名前順（`toml::Table` の順。`preserve_order` は付けていない）に全部の誤りを返す。pasta.dll と検査は同じ `toml::Table` から渡すので、誤りの並びも同じになる。
- 値の中身（範囲・選べる文字列）は見ない（要件 4.5）。

**Contracts**: Service [x]

##### Service Interface

```rust
/// 読み込みで pasta.dll が必ず値を入れるグローバル変数（`pasta/save.lua`・`pasta/save_default.lua`）
pub const ENGINE_SAVE_VARS: [&str; 6];
/// 起動のたびに `切` にする変数。既定値に書けない
pub const EVERY_BOOT_SAVE_VAR: &str = "既読スキップモード";

/// toml の値を、判定に要る分だけ写したもの
pub enum SaveDefaultValue {
    Number,               // 整数・小数
    Text,                 // 文字列
    Other(&'static str),  // toml の type_str（"boolean"・"array"・"table"・"datetime"）
}

/// `[save]` の `default` の書かれ方
pub enum WrittenSaveDefaults<'a> {
    Absent,                                  // [save] が無い・表でない・default が無い
    NotTable(&'static str),                  // default が表でない（type_str）
    Table(Vec<(&'a str, SaveDefaultValue)>), // キーの名前順（toml::Table の順）
}

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum SaveDefaultError {
    NotTable { found: &'static str },
    WrongType { name: String, found: &'static str },
    EveryBoot { name: String },
    Reserved { name: String },
    BadName { name: String },
}

impl SaveDefaultError {
    /// 誤りのキーの名前（NotTable は "default"）
    pub fn name(&self) -> &str;
    /// pasta.dll の文言: `{self}; at [save.default] {name} (line {line})`（NotTable は `at [save] default`）
    pub fn at_line(&self, line: usize) -> String;
}

/// 誤りを全部返す。空なら正しい
pub fn check_save_defaults(
    written: WrittenSaveDefaults<'_>,
    is_id: impl Fn(&str) -> bool,
) -> Vec<SaveDefaultError>;
```

- 名前の判定: `is_id(name)` が真で、LuaJIT 2.1 の予約語 22 語（`and break do else elseif end false for function goto if in local nil not or repeat return then true until while`）のどれでもない。空の名前は `is_id` が偽になる。
- 予約の名前: `pasta_` で始まる名前、`デバッグ`、`debug`。ただし `ENGINE_SAVE_VARS` に在る名前（`pasta_volume_*` の 3 つ）は誤りにしない。
- 文言は日本語で、キーの名前と誤りの中身を入れる（下の「閉じたこと」2）。型の名前は `文字列`・`真偽値`・`配列`・`表`・`日時` で示す（`line_end_wait.rs` の `type_label` と同じ言い方）。例: `[save.default] の 好感度 は数値か文字列で書きます: 真偽値が書かれています`。
- 単体テストはこのファイルの `#[cfg(test)]` に置く（型ごと・予約の名前・音量の 3 つの例外・`既読スキップモード`・`end`・`goto`・空の表・`Absent`）。

### pasta_lua（Rust）

#### LoaderSaveDefaultCheck（`crates/pasta_lua/src/loader/config/save_default.rs`）

| Field | Detail |
| ----- | ------ |
| Intent | `PastaConfig::parse` の中で既定値を確かめ、誤りを行つきの `toml::de::Error` にする |
| Requirements | 1.1, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 3.9 |

**Contracts**: Service [x]

```rust
/// `[save.default]` を確かめる。表そのものは custom_fields に残り、@pasta_config で Lua へ渡る
pub(super) fn check(content: &str, custom_fields: &toml::Table) -> Result<(), toml::de::Error>;
```

- `custom_fields["save"]` が表で、その `default` が在るときだけ読む。`[save]` のほかのキーは見ない（要件 3.9）。`save` が表でない（`save = 1`）ときは `Absent` として扱う（下の「閉じたこと」4）。
- 表の行は `custom_fields` の `toml::Table` の順（キーの名前順）で `check_save_defaults` に渡す。誤りがあるときだけ `DeTable::parse(content)` を読み、各誤りのキーの行を取る（`line_end_wait.rs` と同じ）。
- 行は値の span から取る（`super::actor_font::entry` で `save` → `default` → キーと辿る）。複数の誤りは `, ` でつないで 1 つの `toml::de::Error` にする。`LoaderError::config` が `pasta.toml` のパスを付ける。
- Phase 1 で返すので、ランタイムも `pasta.save` も作られず、保存ファイルは開かれない（要件 3.7）。`[persistence]` の `try_into().ok()` の道とは別なので、黙って既定に戻らない（要件 3.8）。

### pasta_lua（Lua）

#### SaveDefaultLua（`crates/pasta_lua/pasta_scripts/pasta/save_default.lua`）

| Field | Detail |
| ----- | ------ |
| Intent | pasta の 5 つの既定値に作者の表を重ねた「実際の既定値の表」を持ち、値の無いキーにだけ入れる |
| Requirements | 1.1, 1.2, 1.4, 1.5, 2.1, 2.2, 2.3, 2.8, 4.2, 4.4 |

**Contracts**: Service [x] / State [x]

```lua
--- @module pasta.save_default
local SAVE_DEFAULT = {}

--- target のキーのうち、値が nil で pred(key) が真（pred が nil なら全部）のものへ既定値を入れる
--- @param target table           pasta.save の表か、スロットの写し cp.slot
--- @param pred fun(key: string): boolean|nil
function SAVE_DEFAULT.fill(target, pred) end

return SAVE_DEFAULT
```

- 表は最初の `require` で 1 回作る: `ENGINE_DEFAULTS`（`クリック待ちモード = "クリック"`、`クリック待ち時間 = 3000`、`pasta_volume_music`・`pasta_volume_effect`・`pasta_volume_voice = 100`）を写し、`pcall(require, "@pasta_config")` の `save` が表で、その `default` が表なら、そのキーと値で上書きする（D3、要件 4.4）。`@pasta_config` が無い環境（単体テスト）では pasta の 5 つだけになる。
- `fill` は型を見ず `target[key] == nil` だけを見る（要件 2.2・2.3）。表に無いキーには触れない（要件 2.8）。
- `既読スキップモード` は表に入れない（毎回 `切` は `pasta.save` が持つ）。
- `pasta.save` を `require` しない。入れ先は引数で受けるので、`pasta.save` の本体から呼んでも循環しない。

#### SaveModule（`crates/pasta_lua/pasta_scripts/pasta/save.lua`）

- 本体の順番: `persistence.load()` → `save["既読スキップモード"] = "切"` → `require("pasta.save_default").fill(save)` → `return save`。
- 返す前に入れ終わるので、最初の `require` を誰がしても既定値が見える（要件 2.4・4.3）。入れた値は表の普通のキーなので、終了の自動保存がほかの変数と同じく書く（要件 2.7・D4）。

#### SlotEvent（`crates/pasta_lua/pasta_scripts/pasta/shiori/event/slot.lua`）

| Field | Detail |
| ----- | ------ |
| Intent | スロットの消去・読込の後、値の無いスロット変数へ既定値を入れる |
| Requirements | 2.6, 2.9, 2.10, 2.11 |

- `GLOBAL.slot_clear`: `SLOT_VARS.restore({})` の後に `SAVE_DEFAULT.fill(require("pasta.save"), SLOT_VARS.is_slot)`。
- `GLOBAL.slot_load` の控えの無い道: `SLOT_VARS.restore(entry.slot)` の後に同じ `fill`。
- `GLOBAL.slot_load` の控えの在る道: `local cp = SLOT_VARS.writable(entry, …)` の後、`CHECKPOINT.restore(act, cp)` の前に `SAVE_DEFAULT.fill(cp.slot, SLOT_VARS.is_slot)`。
- `pasta.save_default` は関数の中で `require` する（`slot_vars.lua` の `save()` と同じ形）。テストが `package.loaded` を差し替えられる。
- `entry`（保存したスロット）そのものには書かない（要件 2.11）。

### pasta_check

#### ValidateSaveDefaults（`crates/pasta_check/src/validate/config.rs`）

| Field | Detail |
| ----- | ------ |
| Intent | pasta.dll と同じ取り出し方で `[save.default]` を読み、誤りの報告と既定値の名前を返す |
| Requirements | 5.1, 5.3, 5.4, 5.5 |

```rust
pub(crate) struct GhostConfig {
    // 今の 4 つの欄に足す
    /// `[save.default]` に書いたキー（誤りのあるキーも含む）。表が無い・表でないときは空
    pub save_defaults: BTreeSet<String>,
}

/// 書いたキーと、誤りを 1 つずつ返す。行は値の行（NotTable は default の値の行）
fn read_save_defaults(text: &str) -> (BTreeSet<String>, Vec<Finding>);
```

- `read_config` の最後（`read_line_end_waits` の後）で呼ぶ。`Finding` の code は `FindingKind::ConfigSaveDefault`、文言は `SaveDefaultError` の `to_string()`（行は `Finding` の欄に入るので `at_line` は使わない）。
- `report.rs`: `ConfigSaveDefault` を `ConfigLineEndWait` の次に足す（code は `config-save-default`、分類は誤り）。`skip_reasons` には足さない（要件 5.4）。

#### ConditionsCheck（`crates/pasta_check/src/validate/conditions.rs`・`mod.rs`）

```rust
pub(crate) fn check(
    model: &SceneModel,
    parsed: &[(String, PastaFile)],
    save_defaults: &BTreeSet<String>,
) -> Vec<Finding>;
```

- `unassigned` は、辞書の代入・`ENGINE_SAVE_VARS`・`save_defaults` のどれかに在る名前を代入済みに数える（要件 5.1・5.2・5.6）。
- `mod.rs` は `conditions::check(&scenes, &parsed, &config.save_defaults)` と渡す。`validate_ghost` を使う VS Code 拡張と pasta-recipe にも同じ判断が届く。

### Docs

| ファイル | 変えること |
| -------- | ---------- |
| `book/src/grammar/variables.md` | 「グローバル変数」に既定値の小節を足す: 書き方（引用符つきの例）、値が無い時だけ入ること、保存した値を上書きしないこと、版を上げて変数を足す例、`＞スロット消去`・`＞スロット読込` の後にも入ること、pasta の 5 つの既定値を書き換えられること。既定値を使う理由（起動のシーンの代入は保存した値を上書きする・`＊OnFirstBoot` は版を上げて足した変数に届かない）をこの小節の 1 か所に書く（要件 6.1・6.4） |
| `book/src/reference/pasta-toml.md` | `### [save.default]（グローバル変数の既定値）` の節、「すべてのキー」の一覧、「値の型が合わないとき」の表（読み込みエラーの側）、「この頁に無いセクション」から `[save]` の `default` を外す説明（要件 6.2） |
| `book/src/debug/validate.md` | `config-save-default` の行、省く理由に入らない誤りの列挙、`cond-var-unassigned` の対象外に既定値を書いた変数を足す（要件 6.3） |
| `book/src/internals/loader.md` | `PastaConfig::parse` の手順に `save_default::check` を足し、部品の表と「設定読込を失敗させる」一覧に既定値の誤りを足す（要件 6.6） |
| `book/src/internals/internal-modules.md` | 「SAVE モジュールの内部」を `pasta.save_default` を使う形に直す |
| `book/src/internals/shiori.md`・`book/src/grammar/call-jump.md` | `＞スロット消去`・`＞スロット読込` の後に既定値が入ることを 1 文ずつ |
| `book/src/internals/execution-model.md` | 「初回の require」の流れ（458-462 行）を、`既読スキップモード` を `切` にした後に `pasta.save_default.fill` が pasta の 5 つと作者の表を重ねた表で入れる形に直す |
| `book/src/lua/script-api.md` | `## SAVE` に、`[save.default]` の既定値が最初の `require` の前に入っていることを 1 文足し、`pasta-toml.md` の節へリンクする |
| references | `node book/tools/gen-skill-refs.mjs` で作り直し、鮮度の照合を通す（要件 6.5） |

## Data Models

### 実際の既定値の表（Lua）

| キー | 値 | 出どころ |
| ---- | -- | -------- |
| `クリック待ちモード` | `"クリック"` | pasta（作者が書けば置き換わる） |
| `クリック待ち時間` | `3000` | pasta（同上） |
| `pasta_volume_music`・`pasta_volume_effect`・`pasta_volume_voice` | `100` | pasta（同上） |
| 作者が `[save.default]` に書いたキー | 数値か文字列 | 作者 |

- 不変条件: `既読スキップモード`・予約の名前（音量の 3 つを除く）・書けない名前・数値と文字列以外の値は、この表に入らない（Phase 1 で止まる）。
- TOML の整数は `@pasta_config` で Lua の数になり、保存では整数として読める数が整数で書かれる。`0` は `0`、`1.0` は `1` で保存される（今の `persistence.rs` の決まり）。

## Error Handling

| 誤り | pasta.dll | pasta_check validate |
| ---- | --------- | -------------------- |
| 値が数値でも文字列でもない | 読み込みエラー `… ; at [save.default] 名前 (line N)` | `config-save-default`（誤り、行つき） |
| `default` が表でない | 読み込みエラー `… ; at [save] default (line N)` | 同上 |
| `既読スキップモード` | 読み込みエラー | 同上 |
| 予約の名前（音量の 3 つを除く） | 読み込みエラー | 同上 |
| 書けない名前（`end` など） | 読み込みエラー | 同上 |
| 引用符なしの日本語キー | TOML の構文エラー（今の扱い） | `config-syntax`（今の扱い） |

- 1 つの読み込みで見つかった誤りは全部 1 つのエラーにまとめる（`line_end_wait` と同じ）。
- 止まった読み込みは何も書かない。辞書の再読込では、前のランタイムが放されるときに自分の値を保存する。これは止まった読み込みが書くのではなく、前のランタイムの今の振る舞いなので、要件 3.7 に当たらず、この spec は変えない。
- 監視: 新しいログは足さない。エラーは今のローダのエラーの道（SHIORI の読み込み失敗の報告）に出る。

## Testing Strategy

ポインタの幅に頼る期待は無いので、どのテストも x86 と x64 で同じ期待のまま走る（要件 7.7）。

### Unit Tests

- `pasta_core/src/save_default.rs`: 型ごとの判定（整数・小数・文字列は通り、真偽値・配列・表・日時は `WrongType`）、`NotTable`、`既読スキップモード` の `EveryBoot`、`pasta_slots`・`デバッグ`・`debug` の `Reserved`、`pasta_volume_music` を通すこと、`end`・`goto`・空の名前の `BadName`、空の表と `Absent` が誤りなしであること（要件 1.3-1.5、3.1-3.5）。
- `pasta_lua/tests/loader/config_test.rs`: `PastaConfig::from_str` が誤りの種類ごとに失敗し、文言にキーの名前と行が入ること。`[save]` のほかのキー（`[save] foo = 1`）が通って `custom_fields` に残ること（要件 3.6・3.9）。

### Integration Tests（`crates/pasta_lua/tests/save_default_e2e_test.rs`）

一時フォルダにゴーストと保存ファイルを作り、`PastaLoader::load` で読み込む（`PASTA_DEBUG` の中和は `common` の `#[ctor]` に従う）。

- 保存ファイルが無い: 既定値が入り、`＊OnBoot` の候補の条件（`＆＄＊好感度≧０`）とアクション行で読める。ランタイムを捨てた後の保存ファイルに既定値が書かれている（要件 2.1・2.4・2.5・2.7、7.1）。
- 版の更新: 保存ファイルに `好感度 = 25`（文字列の `"x"` の型違いの変数も）があり、`[save.default]` に `好感度`・`呼び名` を書く。`好感度` は 25、型違いは `"x"` のまま、`呼び名` に既定値が入る（要件 2.2・2.3、7.3）。
- 誤りで止まる: 誤りの種類ごとに `PastaLoader::load` が `Err` を返し、前もって書いた保存ファイルのバイト列が変わらない（要件 3.7、7.2）。
- 5 つの変数: `"クリック待ち時間" = 2000` で 2000、書かない変数は 3000・`クリック`・100（要件 4.2・4.4、7.5）。
- スロット: `＞スロット消去` を呼ぶシーンの後に既定値を書いたスロット変数が既定値を持つこと。足したスロット変数を持たない控えの無いスロットを保存ファイルに置き、`＞スロット読込` の後に既定値が入ること。保存ファイルの `pasta_slots` の中身が変わらないこと（要件 2.9-2.11、7.4）。

### Lua Specs（`crates/pasta_lua/tests/lua_specs/slot_event_test.lua`）

- 控えの在るスロットの読込: `pasta.save_default` を差し替えて既定値の表を与え、`CHECKPOINT.restore` に渡る `cp.slot` に既定値が入り、`SAVE.pasta_slots` の中の元のスロットは変わらないこと（要件 2.10・2.11）。

### pasta_check

- `validate_config_test.rs`: 誤りの種類ごとに `config-save-default` が値の行で出ること、`[save]` のほかのキーでは出ないこと、誤りがあっても飛び先と条件の検査が走ること（`skip_reasons` が空）（要件 5.3・5.4）。
- `validate_conditions_test.rs`: 代入の無い `＆＄＊好感度≧１０` が、既定値を書くと注意にならず、書かなければ今どおり `cond-var-unassigned` になること（要件 5.1・5.2）。
- `validate_parity_test.rs`: `stops_loading` に `ConfigSaveDefault` を足し、`load_failure_matches_errors` に正しい表・各誤り・`[save]` のほかのキーの見本を足す（要件 5.5、7.6）。読み込みの後に `[save.default]` のキーが値を持ち、検査がそのキーに注意を出さないことを 1 つのテストで確かめる。`engine_save_vars_have_values_after_load` は `pasta_core::ENGINE_SAVE_VARS` のまま通ること（要件 5.6）。

## 設計の議論で閉じたこと（2026-12-18、前例と事実で決まるので自明な修正として閉じた）

1. 日本語のキーは引用符で囲む（`"好感度" = 0`）。toml 1.2.1 は引用符なしの日本語キーを構文エラーにする（research.md 10.1）。requirements.md の例も直した。引用符なしで書いた作者に専用の案内は出さない（TOML の構文エラーが行と列を示し、マニュアルにも引用符で囲む決まりがある）。
2. 誤りの文言は日本語にする（いちばん近い前例の `line_end_wait` と同じ）。
3. 誤りのある既定値のキーも `cond-var-unassigned` の代入済みに数える（同じキーに誤りと注意を重ねない。読み込みは止まるので、どちらでも起動はしない）。
4. `save` が表でない（`save = 1`）ときは、既定値が無いものとして通す（要件 3.9）。Lua も `save` が表でなければ読まない。
5. 誤りの並びはキーの名前順にする（`toml` に `preserve_order` は無く、書いた順は `DeTable` を読まないと分からない）。pasta.dll と検査は同じ `toml::Table` から渡すので並びがそろう。
