# 設計書: appearance-in-rust

## Overview

この spec は、さくらスクリプトの組み立てを Lua から Rust へ移す。移すのは 2 つである。

- 組み立てで使う 3 つの部品（`pasta.shiori.appearance`・`pasta.shiori.actor_style`・`pasta.shiori.tag`）。移し終えている（S1〜S9）。
- 組み立て本体（`pasta.shiori.sakura_builder`）、話者のまとめ（`pasta/act.lua` の 3 つの関数）、cue の描画（`pasta.shiori.cue_render`）。この設計書で足した（S11〜S28）。

**Purpose**: pasta の開発者が、組み立ての全部を型の検査と Rust の単体テストで守れるようにする。プレイヤーの側では、組み立て 1 回の時間を移す前の半分以下にする。
**Users**: ゴーストの作者とプレイヤーから見た振る舞いは変わらない。SSP に届くさくらスクリプトは 1 バイトも変わらない。
**Impact**: `crates/pasta_lua/src/sakura_script/` に 5 つのファイルが増え、見た目の記録の計算（`appearance.rs`）は Rust の値の上の計算に載せ替わる。`_internal` の関数が 11 個から 18 個になる。`sakura_builder.lua`（966 行）と `cue_render.lua`（258 行）は十数行の殻になる。`pasta/act.lua` から話者のまとめの 3 つの関数が消える。

### Goals

- 組み立て 1 回につき、Lua の殻が Rust を 1 回だけ呼ぶ。その 1 回の中で Rust は Lua の関数を呼ばない。例外は作者が `CUE.define_format` で定義した関数だけで、テストのための呼び返しの道も作らない（18.1〜18.3）。
- 出力と、組み立ての後に Lua が読む表（スポット・見た目の記録・cue の文脈）を、移す前と同じにする（1.1・13.2・16.6）。
- 列の計算と、字を表示するかの判定を、それぞれ Rust の 1 か所にする（15.1・15.2）。
- release の x86 で 90 µs 以下、x64 で 81 µs 以下にする（9.6）。

### Non-Goals

- 字の無い `\p` の行き来をまとめること、着せ替えの復旧で出力が膨らむ件を直すこと（どちらも出力が変わる）。
- 場面の進行（コルーチン）・イベント・`REG`、`PILLAR.settle`・`FRAME.open`・`CUE.finish_built` を移すこと。
- cue の定義と状態の持ち方（`CUE.def`・`CUE.define_format`・`CUE_STATE` の保存と確定・`BASEWARE` の判定）を移すこと。
- `SAKURA_TAG_PATTERN` の中身・pest の文法・tmGrammar を変えること。
- 実行中にモジュールの表の関数を書き換えたとき、組み立てに効くこと。

## Boundary Commitments

### This Spec Owns

- `@pasta_sakura_script` の `_internal` と、その中の 18 個の関数（[内部用の関数の一覧](#内部用の関数の一覧)）。
- Rust のファイル `sakura_script/tag.rs`・`appearance.rs`・`actor_style.rs`（移し終えた）と、`talk.rs`・`grouping.rs`・`builder_text.rs`・`cue_render.rs`・`builder.rs`（新規）。
- `tokenizer.rs`・`line_breaker.rs`・`wait_inserter.rs`・`mod.rs` の中の作りの変更。`Tokenizer::tokenize`・`insert_waits`・`break_lines_impl`・`talk_to_script`・`break_lines` の引数と戻り値は変えない。
- Lua の殻 5 つ（`appearance.lua`・`actor_style.lua`・`tag.lua`・`sakura_builder.lua`・`cue_render.lua`）と、殻が組み立ての前に値を集める `pasta/shiori/build_env.lua`（新規）。
- `pasta/act.lua` の話者のまとめの 3 つの関数を消し、`_internal.group` を呼ぶ 1 行にすること。
- `pasta/cue.lua` に `CUE._formats`、`pasta/failure.lua` に `FAILURE._unregistered` を 1 行ずつ足すこと（Rust が表として読むための出口。関数の振る舞いは変えない）。
- 旧版との照合（`tests/fixtures/legacy_shell/` の写しと `tests/lua_specs/legacy_compare.lua`）、台詞の変換の出力の写し（`tests/fixtures/talk_reference/`）、Rust の単体テスト、Lua を呼ばないことの確かめ、組み立ての時間の計測と `research.md` の「計測」の節。
- テストの準備の `talk_to_script` の入れ替え先（`tests/common/mod.rs`・`tests/shiori/event_handler_test.rs`・`scriptlibs/lua_test/mocks.lua`）を、Rust の素通しの変換 `_internal.talk_passthrough` にすること。`act_call_restore_test.lua` の 2 本を Rust の単体テストへ移すこと。
- `conformance_test.rs` の整理、マニュアルの内部設計の章と `@pasta_sakura_script` の頁、スキルの references。
- `crates/pasta_check/src/validate/references.rs` の 200 行のコメント 1 行（`sakura_builder.lua` を指している）。

### Out of Boundary

- `pasta/shiori/act.lua`・`pasta/play_frame.lua`・`pasta/checkpoint.lua`・`pasta/shiori/event/`・`pasta/store.lua`・`pasta/cue_state.lua`・`pasta/baseware.lua` の書き換え。呼び手と表の読み手は今のまま動く。
- `runtime/module_registry.rs` への新しいモジュールの追加。`pasta/save.lua`・`loader/config/`・`pasta_check` の検査の中身・`release.yml`・`release.ps1`・`.claude/skills/release/`・新しいクレートの依存。
- `Tokenizer::SAKURA_TAG_PATTERN` の文字列、`_VERSION`・`_DESCRIPTION`。
- 実行中に `@pasta_sakura_script.talk_to_script` を別の関数に替えたとき、組み立てがその関数を使うこと。組み立ては Rust の変換を使う（[素通しの変換](#素通しの変換)）。

### Allowed Dependencies

- mlua 0.12.2（`luajit52`）: `Table` の `raw_get`・`raw_set`・`raw_len`・`for_each`・`clear`・`metatable`（アクターの表の `__index` が表のときにたどるためだけ）、`mlua::String::as_bytes`、`Lua::coerce_string`・`coerce_number`、`Value` の `PartialEq`（Lua の生の等しさ）、`Function::call`（作者の描画の関数を `pcall` 経由で呼ぶ 1 か所だけ）、`Lua::set_hook`（テストだけ）。
- regex 1.x の `regex::bytes::Regex`、`budouy`、`unicode-segmentation`、`unicode-width`（どれも既存の依存）。
- std の `LazyLock`・`Instant`・`HashMap`・`RefCell`。
- 依存の向き: 殻（Lua）→ `_internal`（`mod.rs` の登録）→ `builder.rs` → `builder_text.rs`・`cue_render.rs`・`talk.rs`・`appearance.rs`・`actor_style.rs` → `tag.rs`・`tokenizer.rs`・`wait_inserter.rs`・`line_breaker.rs`。左のファイルは右だけを使う。`builder_text.rs` と `tag.rs` の読み取りは mlua を使わない。

### Revalidation Triggers

- `_internal` の関数の名前・引数・戻り値の数が変わったとき（殻・`lua_test.mocks`・照合）。
- `build_env.lua` が集める値の名前が変わったとき（`builder.rs`・`cue_render.rs`）。
- 見た目の記録の表・スポットの表・cue の文脈の表のキーと値の形が変わったとき（`mouse.lua`・巻き戻しの控え・`pasta/shiori/act.lua`）。
- `SAKURA_TAG_PATTERN` が変わったとき（`tag.rs` の分け方と `conformance_test.rs`）。
- 組み立ての出力の形を変える spec（`scene-anchor-link`・`novel-areka-output`・`novel-backlog-rollback`）が始まるとき。Rust の組み立ての上で作る。

## Architecture

### Existing Architecture Analysis

- `SHIORI_ACT_IMPL.build` は `ACT.IMPL.build`（`PILLAR.settle`・話者のまとめ）でまとめたトークンの表を作り、`FRAME.open`・`CUE_RENDER.new` の後で `BUILDER.build(token, config, STORE.actor_spots, STORE.appearance)` を呼ぶ。組み立ての後に `config.cue`（cue の文脈）と `STORE.actor_spots` を読む。
- 3 つの部品を移した時点の組み立ては、1 回の中で Lua から Rust を 60 回呼ぶ（計測の入力で、`talk_to_script` 8・`appearance_observe` 11・`style_through` 11・`tag_at` 11・`appearance_restore` 5・`style_switch` 5・`tag_num` 4・`tag_bang` 3・`new` 2）。
- 時間の内訳を測った（[Performance & Scalability](#performance--scalability)）。`talk_to_script` の中の Rust の計算が全体の約半分を占め、そのうちトークナイザが最も大きい。行き来そのものは 1 割に満たない。2 倍の目標は、組み立てを Rust へ移すだけでは届かず、台詞の変換の中も速くして届く。
- テストの準備は `@pasta_sakura_script` の `talk_to_script` を、テキストをそのまま返す関数に入れ替える（`tests/common/mod.rs`・`event_handler_test.rs`・`lua_test.mocks`）。期待はウェイトの無い出力で書かれている。`act_call_restore_test.lua` の 2 本だけは、`_internal` の無い表に入れ替えてウェイトを足す関数を使う。
- Lua のテストは `@pasta_log` を記録用の表に入れ替えて、警告の文言を確かめる（`sakura_builder_test.lua`・`failure_sites_test.lua`）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    ShioriAct[shiori act lua] --> BuilderShell[sakura_builder lua shell]
    ShioriAct --> CueShell[cue_render lua shell]
    Act[act lua] --> Internal[sakura_script internal table]
    BuilderShell --> BuildEnv[build_env lua]
    CueShell --> BuildEnv
    BuilderShell --> Internal
    CueShell --> Internal
    Checkpoint[checkpoint lua] --> PartShells[appearance actor_style tag shells]
    PartShells --> Internal
    Internal --> BuilderRs[builder rs]
    Internal --> GroupingRs[grouping rs]
    Internal --> CueRs[cue_render rs]
    BuilderRs --> TextRs[builder_text rs]
    BuilderRs --> CueRs
    BuilderRs --> TalkRs[talk rs]
    BuilderRs --> AppearanceRs[appearance rs]
    BuilderRs --> StyleRs[actor_style rs]
    TextRs --> TagRs[tag rs]
    CueRs --> TagRs
    AppearanceRs --> TagRs
    StyleRs --> TagRs
    TalkRs --> Tokenizer[tokenizer wait_inserter line_breaker]
    Tokenizer --> TagRs
    TagRs --> Pattern[SAKURA_TAG_PATTERN]
    CueRs -.author format only.-> AuthorFn[define_format function]
```

**Architecture Integration**:

- 採った形: 組み立ての間は、状態を Rust の値で持つ。列・字があるか・最後に表示した物・出力・装いの状態・見た目の記録の写しがこれに当たる。組み立ての後に Lua が読む表（スポット・見た目の記録・cue の文脈）には、Lua の版と同じキーと値を書く。スポットの表と cue の文脈の `pending` はその場で `raw_get`・`raw_set` し、見た目の記録の表は写しを組み立ての終わりに書き戻す（[AppearanceCore](#appearancecoresakura_scriptappearancers)）。
- 組み立てに要る値のうち、Lua の関数を呼ばないと読めない物は 1 つだけ（失敗の表記を出すかの設定）で、殻が Rust を呼ぶ前に `build_env.lua` で読んで渡す。ほかは表（`pasta.save`・`STORE.cue_state`・作者の描画の関数の表・未登録アクターの印の表）を渡し、Rust が `raw_get` で引く。
- Rust が Lua の関数を呼ぶ所は 1 つだけである。作者が `CUE.define_format` で定義した関数（18.3）。テストの替え玉を呼ぶ道は作らない。テストの準備は、Rust の素通しの変換（`_internal.talk_passthrough`）を使う。
- 警告のログと、作者の関数が出したエラーは、Rust が組み立ての戻り値で殻へ返し、殻が組み立ての後に出す。
- 見た目の記録の計算は 1 つにする。`appearance.rs` の計算を Rust の値（写し）の上に載せ替え、殻の `observe`・`restore`・`write_all` も組み立ても同じ計算を使う。殻は「読む → 計算 → 書き戻す」を 1 回の呼び出しの中で行う。
- 組み立ては、出力を正規表現で読み直さない。台詞の変換が切り出した単位のうち、見た目と装いに関わる物だけを覚えておき、`observe` と `through` に渡す。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| Rust | pasta_lua（edition 2024） | 計算の本体と単体テスト | 新しいクレートは足さない |
| Lua の結び目 | mlua 0.12.2（`luajit52`・`vendored`） | 表の読み書き、LuaJIT の数の文字列化、作者の関数の呼び返し | 持ち主のある `Lua` では `raw_get`・`raw_set` が保護なしの FFI になる |
| 正規表現 | regex 1.x の `regex::bytes` | 位置を固定したタグの読み取り | `(?-u)\A(?:` ＋ `SAKURA_TAG_PATTERN` ＋ `)` |
| Lua | LuaJIT 2.1（52 互換） | 殻・呼び手・Lua のテスト | `pcall` の中の yield は、間に Rust の関数があるとエラーになる |
| 計測 | `std::time::Instant` | 組み立て 1 回の時間 | 依存を足さない（9.2） |

## File Structure Plan

### Directory Structure

```
crates/pasta_lua/
├── src/sakura_script/
│   ├── mod.rs              # 変更: `_internal` に 7 つを足す。talk_to_script は talk.rs を呼ぶだけにする。よく引くキーを作り置く
│   ├── tag.rs              # 変更: 単位の判定（字を表示するか・列の動き・見た目に関わるか）の 1 か所を足す。ウェイトのタグの早道。bang の計算をバイト列の関数にする
│   ├── appearance.rs       # 変更: 計算を Rust の値（写し）の上に載せ替える。読み込みと書き戻しの層を足す
│   ├── actor_style.rs      # 変更: 状態の置き場を差し替えられる形にする（殻は Lua の表、組み立ては Rust の値）
│   ├── tokenizer.rs        # 変更: 借りたトークン・1 つにまとめた分類の表。shows_text は tag.rs を呼ぶ
│   ├── wait_inserter.rs    # 変更: 借りたトークンを受け、渡された String に書く関数を足す
│   ├── line_breaker.rs     # 変更: column_move は tag.rs を呼ぶ。budoux の無いときの列の送りを足す
│   ├── talk.rs             # 新規: 台詞の変換の 1 か所（アクターの設定の読み取り・ウェイト・改行・素通し・見た目に関わる単位の覚え）
│   ├── grouping.rs         # 新規: 話者のまとめ（`_internal.group`）
│   ├── builder_text.rs     # 新規: mlua を使わない計算（つなぎ・行末・行の改行・列・出力の番人・タグの書き方）
│   ├── cue_render.rs       # 新規: cue の描画（`_internal.cue_new`・`cue_render`）
│   └── builder.rs          # 新規: 組み立ての繰り返し（`_internal.build`・`speaks`・`last_choice_timeout`）
├── pasta_scripts/pasta/
│   ├── act.lua             # 変更: 3 つの関数を消し、`_internal.group` を呼ぶ
│   ├── cue.lua             # 変更: `CUE._formats = formats` の 1 行
│   ├── failure.lua         # 変更: `FAILURE._unregistered = UNREGISTERED` の 1 行
│   └── shiori/
│       ├── sakura_builder.lua  # 変更: 殻（build・speaks・last_choice_timeout）
│       ├── cue_render.lua      # 変更: 殻（new・render）
│       └── build_env.lua       # 新規: 組み立ての前に値を集める。警告を出し、作者の関数のエラーを投げ直す
└── tests/
    ├── sakura_build_speed_test.rs        # 変更なし（入力を変えない。9.9）
    ├── sakura_look_speed_test.rs         # 新規: 見た目の記録・復旧・装いだけの時間を出力する（記録だけ）
    ├── common/mod.rs                     # 変更: talk_to_script の入れ替え先を `_internal.talk_passthrough` にする
    ├── shiori/event_handler_test.rs      # 変更: 同上（2 か所）
    ├── sakura_build_no_lua_call_test.rs  # 新規: 組み立ての間に Lua の関数が呼ばれないこと（18.5）
    ├── lua_unittest_runner.rs            # 変更: 全部の Lua のテストを旧版との照合つきで走らせるテストを足す
    ├── sakura_script/conformance_test.rs # 変更: Lua の判定との照合をやめる
    ├── sakura_script/tokenizer_reference_test.rs # 新規: 速くする前のトークナイザの写しと突き合わせる
    ├── sakura_script/talk_reference_test.rs      # 新規: 台詞の変換の出力と列の状態を、移す前の写しと比べる（外さない）
    ├── fixtures/talk_reference/          # 新規: 移す前の talk_to_script の出力の写し（数百件）
    ├── fixtures/legacy_shell/
    │   ├── sakura_builder.lua            # 新規: 移す前の写し（照合と 13.5 の確かめ）
    │   ├── cue_render.lua                # 新規: 移す前の写し
    │   └── act_grouping.lua              # 新規: act.lua の 3 つの関数の写し
    └── lua_specs/
        ├── init.lua                      # 変更: 新しいテストを並べる
        ├── legacy_compare.lua            # 新規: 旧版を読み込み、旧版と Rust の結果を比べる
        ├── builder_differential_test.lua # 新規: 作った入力で旧版と Rust を比べる
        ├── shell_contract_test.lua       # 変更: 組み立てと cue の描画の殻の確かめを足す
        ├── act_call_restore_test.lua     # 変更: ウェイトを足す替え玉を使う 2 本を消す（Rust の単体テストへ移す）
        └── sakura_builder_test.lua ほか 3 本 # 変更: `_internal` を呼ぶ箇所を消す（Rust へ移す）
```

### Modified Files

- `crates/pasta_check/src/validate/references.rs` — 200 行のコメントの「（sakura_builder.lua と同じ判定）」を「（pasta_lua の `sakura_script/builder.rs` の選択肢の書き方と同じ判定）」に直す。コードは触らない。
- `book/src/internals/talk-output.md`・`internal-modules.md`・`execution-model.md`・`shiori.md`・`index.md` — 殻と Rust の置き場を書き直す（11.1・11.2・11.5〜11.7）。
- `book/src/lua/modules/pasta-sakura-script.md` — `_internal` は内部用と書く。関数の名前と引数は書かない（8.3・11.3）。
- `.claude/skills/pasta-lua-coding/references/` — `book/tools/gen-skill-refs.mjs` で作り直す。`testing-lint.md` は手で直す（11.4）。
- `crates/pasta_lua/scriptlibs/lua_test/mocks.lua` — `make_sakura_script` の `talk_to_script` を、本物の `_internal` があれば `_internal.talk_passthrough` にする（無い素の Lua では今の Lua の関数のまま）。替え玉は本物の `_internal` の表をそのまま持つので、足した 7 つも入る。

## System Flows

### 組み立ての 1 回

```mermaid
sequenceDiagram
    participant A as shiori act
    participant S as sakura_builder shell
    participant E as build_env
    participant R as internal build
    participant F as author format
    A->>S: build groups config spots appearance
    S->>E: refresh
    E-->>S: env
    S->>R: groups config spots appearance env
    R->>R: 表を読み 文字列を組み 表に書く
    opt 作者が定義した描画の関数がある cue
        R->>F: token prev baseware spots cur_spot default
        F-->>R: 文字列
    end
    R-->>S: script warnings error
    S->>E: finish script warnings error
    E-->>S: script
    S-->>A: script
```

- `refresh` が呼ぶ Lua の関数は `FAILURE.enabled` の 1 つだけである。組み立ての前に呼ぶ。ほかの値は表の欄を読むだけで集める。
- `finish` は、警告があれば `@pasta_log` の `warn` に出し、作者の関数のエラーがあれば同じ値で投げ直す。どちらも無いとき（ふつうの組み立て）は `script` を返すだけで、文字列を読まない（18.4）。
- 作者が定義した描画の関数が無い入力では、`R` の中から Lua の関数を 1 回も呼ばない（16.3・18.5）。

### 移し方の段

```mermaid
graph LR
    S11[凍結と照合と台詞の写し] --> S12[見た目だけの小さな計測]
    S12 --> S13[talk rs の切り出し]
    S13 --> S14[トークナイザ]
    S14 --> S15[ウェイトの挿入]
    S15 --> S16[改行と途中の計測]
    S16 --> S17[単位の判定を 1 か所に]
    S17 --> S18[見た目の記録を写しに載せ替え]
    S18 --> S19[装いの状態の置き場]
    S19 --> S20[素通しの変換とスタブ]
    S20 --> S21[話者のまとめ]
    S21 --> S22[builder_text とテストの移し]
    S22 --> S23[cue の描画と殻]
    S23 --> S24[builder rs を照合で確かめる]
    S24 --> S25[sakura_builder を殻に]
    S25 --> S26[計測と手当て]
    S26 --> S27[マニュアル]
    S27 --> S28[照合を外す]
```

S1〜S9（3 つの部品）は終えている。S10（マニュアル）は S27 にまとめる。段ごとの中身は [Migration Strategy](#migration-strategy) に書く。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 出力を 1 バイトも変えない | 全部 | `_internal` | 移し方の段 |
| 1.2 | 復旧のタグと順 | AppearanceCore・BuildCore | `appearance::restore` | — |
| 1.3 | `\c`・`\x` の後の装い | ActorStyleCore・BuildCore | `actor_style::through` | — |
| 1.4 | 巻き戻しのタグ列 | AppearanceCore | `appearance_write_all` | — |
| 1.5 | タグの値のエスケープと引用 | TagCore・CueRenderCore | `escape_arg`・`bang` | — |
| 1.6 | 今の Lua のテストと E2E を期待を変えずに通す | LegacyCompare・TalkCore（素通しの変換）・TestScaffolding | `_internal.talk_passthrough` | S20・S25 |
| 1.7 | UTF-8 でないバイト列 | TagCore・BuildText | バイト列で読む。台詞の変換の入口だけ UTF-8 を求める | — |
| 1.8 | `lua_test.mocks` の替え玉 | LuaShells・TalkCore（素通しの変換） | `env.passthrough` | S20 |
| 2.1〜2.3 | 3 つの部品の殻の関数 | LuaShells | 殻の関数 | — |
| 2.4 | `tag_at` の 4 つの値 | TagCore | `tag_at` | — |
| 2.5 | `scripts/` の差し替え。組み立ては差し替えを見ない | LuaShells・BuildCore | 組み立ては Rust の関数を直接呼ぶ | — |
| 2.6 | 呼び手を書き換えない | LuaShells | 殻の関数 | — |
| 3.1〜3.6 | 見た目の記録の表・装いの状態の表の形。書き戻しの規則 | AppearanceCore（写しの読み込みと書き戻し）・ActorStyleCore | Data Models・表の同一性の照合 | S18 |
| 4.1〜4.3 | 記録・復旧・全部書き | AppearanceCore | — | — |
| 5.1 | 装いの単体テスト | ActorStyleCore | — | — |
| 6.1 | `SAKURA_TAG_PATTERN` と同じ規則 | TagCore | 位置を固定した正規表現 | — |
| 6.2 | Lua の写しを持たない。タグの単位ごとに Lua から呼ばない | TagCore・BuildText | `tag_at` を Rust の中で呼ぶ | S25 |
| 6.3〜6.5 | `TAG.num`・`TAG.arg`・読み取りの端 | TagCore | `tag_num`・`tag_arg`・`tag_at` | — |
| 6.6 | 適合テストの照合の相手 | TestScaffolding | — | S25 |
| 7.1 | コルーチンの中から呼べる | 全部 | — | — |
| 7.2 | 3 つの部品の殻は作者の関数を呼ばない | LuaShells・AppearanceCore・ActorStyleCore | — | — |
| 7.3 | 型の違う引数はエラー | 全部 | 引数は `Value` で受ける | — |
| 8.1 | 新しい組み込みモジュールを作らない | InternalRegistration | `_internal` | — |
| 8.2 | `talk_to_script`・`break_lines` ほかを変えない | TalkCore・InternalRegistration | `talk::convert` を両方が使う | S13 |
| 8.3 | 頁に内部用と書く | Docs | — | S27 |
| 9.1〜9.3 | 計測の形 | BuildSpeedProbe | — | — |
| 9.4・9.5・9.10 | 数字の記録 | BuildSpeedProbe・LookSpeedProbe・research.md | — | S12・S16・S19・S26 |
| 9.6 | x86 90 µs・x64 81 µs | TalkCore・AppearanceCore（写し）・ActorStyleCore・BuildCore | — | S14〜S19・S24・S26 |
| 9.7 | 3 回の中央の値 | BuildSpeedProbe・research.md | — | S26 |
| 9.8 | 届かないときは完了にしない | Migration Strategy | — | S26 |
| 9.9 | 計測の入力を変えない | BuildSpeedProbe | ファイルを触らない | — |
| 10.1・10.2 | x86 と x64 で走り、期待を分ける | 全部のテスト | `cfg(target_pointer_width)` | — |
| 11.1〜11.7 | マニュアルと references | Docs | — | S27 |
| 12.1 | 組み立ての計算を Rust で行う | BuildCore・BuildText | `build` | 組み立ての 1 回 |
| 12.2 | `sakura_builder.lua` に計算を残さない | LuaShells | 殻の形 | S25 |
| 12.3 | 1 回だけ呼び、読み直さない | LuaShells・BuildEnv | `finish` | 組み立ての 1 回 |
| 12.4 | ウェイト・改行・記録・装い・cue を Rust の中で続ける | BuildCore・TalkCore | `talk::convert` | — |
| 12.5 | `talk_to_script`・`break_lines` を Lua から呼べる | TalkCore | — | — |
| 12.6 | Lua でエラーになる形はエラー | BuildCore | 入力の読み方の規則 | — |
| 12.7 | 失敗の表記とログを Rust が作る | CueRenderCore・BuildCore・BuildEnv | `warnings` の戻り値 | 組み立ての 1 回 |
| 13.1 | 殻の 3 つの関数 | LuaShells | — | — |
| 13.2 | 表をその場で書き換える。既定の扱い | BuildCore | Data Models | — |
| 13.3 | `speaks`・`last_choice_timeout` | BuildCore | `speaks`・`last_choice_timeout` | — |
| 13.4・13.5 | `scripts/` の `sakura_builder.lua`（移す前の版） | LuaShells・TestScaffolding | 殻は今の名前と引数のまま | S25 |
| 13.6 | `_internal` の表を持たない | LuaShells | — | S25 |
| 13.7 | コルーチンの中から呼べる | BuildCore | Rust は yield するコードを呼ばない | — |
| 13.8 | 替え玉でも動く | TalkCore（素通しの変換） | `env.passthrough` | S20 |
| 14.1 | まとめを Rust で行う | GroupingCore | `group` | — |
| 14.2・14.3 | 同じ形の表。Lua の値は元のまま | GroupingCore | 表の作り方の規則 | — |
| 14.4 | まとめた表の読み書きが今のまま動く | GroupingCore | — | — |
| 14.5 | 元のトークン列を書き換えない | GroupingCore | — | — |
| 14.6 | まとめの単体テスト | GroupingCore | — | — |
| 15.1 | 列の計算を 1 か所に | TagCore（単位の判定）・BuildText | `column_move_of` | S17 |
| 15.2 | 字を表示するかの判定を 1 か所に | TagCore（単位の判定） | `shows_of` | S17 |
| 15.3 | 同じ位置に改行・待ち・段落の区切り | BuildText・LegacyCompare | — | — |
| 15.4 | 違いを見つけたら出力の変わらない側に揃える | research.md | — | S17 |
| 15.5 | 適合テストの整理 | TestScaffolding | — | S25 |
| 16.1 | cue の描画を Rust で行う | CueRenderCore | `cue_render` | — |
| 16.2 | 作者の関数を同じ引数・順・回数で呼ぶ | CueRenderCore | `env.formats`・`env.call` | 組み立ての 1 回 |
| 16.3 | 作者の関数が無ければ Lua を呼ばない | CueRenderCore・NoLuaCallProbe | — | — |
| 16.4 | cue の状態とベースウェアを値で受け取る | BuildEnv | `env` | 組み立ての 1 回 |
| 16.5 | 台詞をつないで cue を差し込む | BuildText・BuildCore | `join_cue_talks` | — |
| 16.6 | cue の文脈の表の更新 | CueRenderCore・BuildCore | Data Models | — |
| 16.7 | `cue_render.lua` の殻 | LuaShells | — | S23 |
| 16.8 | 作者の関数のエラーを伝える | CueRenderCore・BuildEnv | `env.call`・`finish` | — |
| 16.9 | yield はエラー | CueRenderCore | `pcall` の下の yield が Rust の境目で止まる | — |
| 16.10 | cue の描画の単体テスト | CueRenderCore | — | — |
| 17.1 | 組み立ての単体テスト | BuildCore・BuildText | — | — |
| 17.2 | `_internal` の 9 つの関数のテストを移す | BuildText | 1 始まりの位置のまま受ける | S22・S25 |
| 17.3 | `build` ほかを通す Lua のテストを残す | TestScaffolding | — | — |
| 17.4 | x86 と x64 で走る | 全部のテスト | — | — |
| 17.5 | 段ごとに走らせてからコミット | Migration Strategy | — | 移し方の段 |
| 18.1 | 殻は Rust を 1 回だけ呼ぶ | LuaShells・BuildEnv | 殻の形 | 組み立ての 1 回 |
| 18.2・18.3 | 途中で Lua の関数を呼ばない。例外は作者の関数だけ | BuildCore・CueRenderCore・NoLuaCallProbe（ソースの確かめ） | 呼び返しは `cue_render.rs` の 1 か所 | — |
| 18.4 | 殻は文字列を読み直さない | BuildEnv | `finish` | — |
| 18.5 | Lua の関数が呼ばれないことのテスト | NoLuaCallProbe | `Lua::set_hook`・ソースの確かめ | S24 |
| 18.6 | 計測の入力に作者の関数を入れない | BuildSpeedProbe | 入力を変えない | — |
| 18.7 | 後の spec の要件に入れる | Docs（`.kiro/steering/` への申し送りは完了の時） | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| TagCore | Rust（`tag.rs`） | タグの読み取り・タグの値の書き方・単位の判定 | 1.5, 1.7, 2.4, 6.1〜6.5, 15.1, 15.2 | `SAKURA_TAG_PATTERN`（P0） | Service |
| AppearanceCore | Rust（`appearance.rs`） | 見た目の記録・復旧・全部書き。Rust の値の写しの上で計算する | 1.2, 1.4, 3.1〜3.6, 4.1〜4.3, 9.6 | TagCore（P0） | Service, State |
| ActorStyleCore | Rust（`actor_style.rs`） | 装いの切り替えと出し直し | 1.3, 3.3, 3.4, 5.1 | TagCore（P0） | Service, State |
| TalkCore | Rust（`talk.rs` ほか 3 つ） | 台詞 1 つをウェイトと改行つきの文字列にする。素通しの変換 | 1.6, 1.8, 8.2, 9.6, 12.4, 12.5, 13.8 | `Tokenizer`（P0） | Service |
| GroupingCore | Rust（`grouping.rs`） | 話者のまとめ | 14.1〜14.6 | mlua `Table`（P0） | Service |
| BuildText | Rust（`builder_text.rs`） | mlua を使わない組み立ての計算 | 15.3, 16.5, 17.1, 17.2 | TagCore（P0） | Service |
| CueRenderCore | Rust（`cue_render.rs`） | cue のトークンを文字列にする | 16.1〜16.6, 16.8〜16.10, 12.7 | TagCore（P0）、`env`（P0） | Service, State |
| BuildCore | Rust（`builder.rs`） | 組み立ての繰り返しと表の読み書き | 12.1, 12.4, 12.6, 13.2, 13.3, 18.2 | 上の全部（P0） | Service, State |
| InternalRegistration | Rust（`mod.rs`） | `_internal` に関数を足す | 8.1, 8.2 | 各ファイルの登録関数（P0） | Service |
| LuaShells・BuildEnv | Lua | 今の名前で `_internal` を呼ぶ。値を集める | 2.1〜2.6, 12.2, 12.3, 13.1, 13.4〜13.6, 16.4, 16.7, 18.1, 18.4 | `_internal`（P0） | Service |
| LegacyCompare | テスト | 旧版の Lua と Rust の結果を比べる | 1.1, 1.6, 15.3 | `fixtures/legacy_shell/`（P0） | Batch |
| NoLuaCallProbe | テスト | 組み立ての間の Lua の呼び出しを数える。呼び返しの所をソースで確かめる | 16.3, 18.2, 18.5 | `Lua::set_hook`（P1） | Batch |
| TalkReference | テスト | 台詞の変換の出力を移す前の写しと比べる（外さない） | 1.1, 8.2, 12.5 | `fixtures/talk_reference/`（P0） | Batch |
| LookSpeedProbe | テスト | 見た目の記録・復旧・装いだけの時間を出力する | 9.6, 9.8 | AppearanceCore（P0） | Batch |
| TestScaffolding | テスト | 適合テスト・殻の確かめ | 1.8, 6.6, 13.5, 15.5 | — | — |
| BuildSpeedProbe | テスト | 組み立て 1 回の時間を出力する | 9.1〜9.10, 18.6 | `BUILDER.build`（P0） | Batch |
| Docs | マニュアル・スキル | 移した後の置き場を書く | 8.3, 11.1〜11.7 | `gen-skill-refs.mjs`（P1） | — |

### 内部用の関数の一覧

`@pasta_sakura_script` の `_internal` に置く。引数は `mlua::Value` で受け、型を自分で確かめる（7.3）。

移し終えた 11 個（変えない）:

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

- 殻は `_internal` の関数を読み込みの時に局所変数へ掴む。後から `package.loaded["@pasta_sakura_script"]` が替え玉に替わっても、読み込み済みの殻は本物を呼び続ける。
- 殻は Lua の版の早い戻りをそのまま残し、その後でアクターの欄を読む。`observe` は `text` に `\` が無ければ `actor` に触らずに戻る。`through` は `not state.any or not actor` なら `s` をそのまま返す。Lua の版でエラーにならなかった入力はエラーにせず（7.3）、装いの無いゴーストの `through` は Rust を呼ばない。
- 殻は `require` を 1 つだけ足す。`actor_style.lua` は `pasta.shiori.appearance` を `require` しなくなる（読み取りは `_internal` の中で済む）。作者が `scripts/` に置いた移す前の `actor_style.lua` は、殻の `APPEARANCE.tag_at` を呼んで今と同じに動く（2.5）。

足す 7 個:

| 関数 | 引数 | 戻り値 | 殻 |
|------|------|--------|----|
| `talk_passthrough` | `actor: any, text: string\|number\|nil` | `text`（`nil` は空の文字列） | 殻は呼ばない。テストの準備が `talk_to_script` の入れ替え先に使う。殻はこの関数との同一性を見る |
| `group` | `tokens: table\|nil` | まとめた表 | `ACT_IMPL.build` が呼ぶ |
| `build` | `groups, config, actor_spots, appearance, env` | `script: string\|nil, warnings: table\|nil, error: table\|nil` | `BUILDER.build` |
| `speaks` | `groups` | `boolean` | `BUILDER.speaks` にそのまま入れる |
| `last_choice_timeout` | `groups` | トークンの表か `nil` | `BUILDER.last_choice_timeout` にそのまま入れる |
| `cue_new` | `opts: table\|nil` | cue の文脈の表 | `CUE_RENDER.new` にそのまま入れる |
| `cue_render` | `ctx, token, spots, cur_spot, env` | `out: string\|nil, warnings, error` | `CUE_RENDER.render` |

- `warnings` は警告の文字列の並びで、無ければ `nil`。`error` は作者の関数が投げた値を 1 番目に入れた表で、無ければ `nil`。`error` があるとき 1 つ目の戻り値は `nil`。
- 型の違う引数（Lua でもエラーになる形）は、`error` の戻り値ではなく Lua のエラーで返す。

### Lua

#### LuaShells・BuildEnv

`sakura_builder.lua` の全部:

```lua
--- @module pasta.shiori.sakura_builder
--- さくらスクリプトの組み立ての殻。計算は @pasta_sakura_script の _internal（Rust）にある

local SAKURA_SCRIPT = require("@pasta_sakura_script")
local INTERNAL = SAKURA_SCRIPT._internal
    or error("@pasta_sakura_script に _internal が無い（替え玉には本物の _internal を入れる）")
local ENV = require("pasta.shiori.build_env")
local build, refresh, finish = INTERNAL.build, ENV.refresh, ENV.finish

local BUILDER = {}
BUILDER.speaks = INTERNAL.speaks
BUILDER.last_choice_timeout = INTERNAL.last_choice_timeout

function BUILDER.build(grouped_tokens, config, actor_spots, appearance)
    return finish(build(grouped_tokens, config, actor_spots, appearance, refresh(SAKURA_SCRIPT)))
end

return BUILDER
```

`cue_render.lua` も同じ形で、`CUE_RENDER.new = INTERNAL.cue_new`、`CUE_RENDER.render` は `finish(render(ctx, token, spots, cur_spot, refresh(SAKURA_SCRIPT)))` を返す。

`build_env.lua` が集める値（`refresh` は同じ表 1 つを使い回し、毎回の表の確保をしない）:

| 欄 | 値 | 元 | Rust が使う所 |
|----|----|----|---------------|
| `cue_state` | 確定した cue の値の表 | `require("pasta.store").cue_state`（呼ぶたびに引く） | `CUE_STATE.get(key)` の代わりに `raw_get` |
| `save` | `pasta.save` の表 | `require("pasta.save")` | 音量（`pasta_volume_music`・`pasta_volume_effect`。数で 0〜100 の外なら 100）と、ベースウェアの名前（`pasta_baseware_name`。大小を区別せず `areka` か）を `raw_get` で読む |
| `baseware` | `pasta.baseware` の表 | モジュールの表 | 作者の関数へ渡すだけ |
| `balloon_warning` | 真偽 | `FAILURE.enabled()` | スポットの無いアクターの失敗の表記を出すか |
| `no_spot_label` | 文字列 | `FAILURE.LABEL.CUE_NO_SPOT` | 失敗の表記の種類の名前。Rust は文言を持たない |
| `formats` | 作者が定義した描画の関数の表 | `CUE._formats` | 作者の関数があるかの判定 |
| `unregistered` | 未登録アクターの印の表 | `FAILURE._unregistered` | スポットの警告を出すかの判定 |
| `call` | `pcall` | 読み込みの時の `pcall` | 作者の関数を呼ぶ |
| `passthrough` | 真偽 | `SAKURA_SCRIPT.talk_to_script == _internal.talk_passthrough` | 真なら台詞の変換を飛ばす（[素通しの変換](#素通しの変換)） |

- `refresh` が呼ぶ Lua の関数は `FAILURE.enabled()` の 1 つだけである。音量とベースウェアは `pasta.save` の表を渡し、Rust が `CUE_STATE.volume`・`BASEWARE.is_areka` と同じ規則で読む。`pasta.save` は読み込みの時にメタテーブルの無い表を返すので、`raw_get` で同じ値になる。
- `CUE._formats` が無いとき（作者が `scripts/` に古い `pasta/cue.lua` を置いたとき）は、`refresh` が pasta の持つ 11 個の命令の名前で `CUE.format_of` を引いて表を作る。この道は古い `cue.lua` のときだけ通る。
- `FAILURE._unregistered` が無いとき（同じく古い `failure.lua`）は `nil` を渡す。Rust は未登録の印が無いものとして警告を出す。出力は変わらない。
- `finish(out, warnings, err)`: `warnings` があれば 1 行ずつ `require("@pasta_log").warn` に出す。`err` があれば `error(err[1], 0)` で投げ直す。最後に `out` を返す。
  - ログは呼んだ時点で引く。Lua の版の組み立ては `log` を読み込みの時に掴んでいたので、テストが `@pasta_log` を入れ替えた後に組み立てを読み直さない場合だけ、警告の出る先が変わる（入れ替えた先に出る）。今あるテストは入れ替えてから読み直すので、どちらでも同じ先に出る。
  - 警告は組み立ての後にまとめて出る。作者の描画の関数が組み立ての途中でログを出すと、警告との前後が Lua の版と入れ替わる。
- `build_env.lua` は内部用で、マニュアルの `internal-modules.md` に 1 行だけ書く。

3 つの部品の殻（`appearance.lua`・`actor_style.lua`・`tag.lua`）は移し終えた形のまま変えない。殻はアクターの欄を Lua で読んでから `_internal` を呼ぶ。巻き戻し・ト書き・アクションと、`scripts/` に置いた移す前の `sakura_builder.lua` が使う（2.5・13.5）。

`pasta/act.lua` は `group_by_actor`・`add_seams`・`close_parallel`・`merge_consecutive_talks` を消し、`ACT_IMPL.build` の 2 行を `return group(tokens)` にする。`group` はファイルの頭で `require("@pasta_sakura_script")._internal.group` を掴む。`is_speaker_token` は `actor_proxy` の遡りが使うので Lua に残る。話者のトークンかの判定は Lua と Rust の 2 か所になるので、照合のテストに「話者のトークンの 3 つの形」を入れて見張る。

### Rust

#### TagCore（`sakura_script/tag.rs`）

| Field | Detail |
|-------|--------|
| Intent | 位置を固定したタグの読み取り、タグの値の書き方、単位の判定 |
| Requirements | 1.5, 1.7, 2.4, 6.1〜6.5, 15.1, 15.2 |

**移し終えた部分（変えない）**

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
- 前提を外れた呼び出し（1 回目の設計のディスカッションで確定）: `i` が整数でなければ Lua のエラー。`i` が 1〜`#s` の外か、その位置が `\` でなければ `nil, nil, i + 1` を返す。呼び手は前提の内側でしか呼ばない。
- `s` は Lua の文字列だけを受ける（数は Lua の写しでも `s:sub` でエラーになる）。`mlua::String::as_bytes()` で借りて読み、全体を写さない。

足す物は次の 2 つである。

**単位の判定の 1 か所**（15.1・15.2）

```rust
/// 単位（`SAKURA_TAG_PATTERN` の一致 1 つ）が字を表示するか
pub(crate) enum Shows {
    Text,    // `\_u`・`\_m`・`\&` と、中身のある囲み
    Escape,  // `\\`・`\%`。台詞（talk）の中でだけ字に数える
    Nothing,
}
pub(crate) fn shows_of(unit: &[u8]) -> Shows;

/// 列の動き。`\n`・`\n[…]` は次、引数の無い `\c` は最初、`\_l[…]` は飛ぶ
pub(crate) enum ColumnMove { Next, First, Jump }
pub(crate) fn column_move_of(unit: &[u8]) -> Option<ColumnMove>;
```

- どちらも一致した単位のバイト列を頭から見るだけで、正規表現を回さない。
- `Token::shows_text`（`tokenizer.rs`）は `shows_of` を、`line_breaker.rs` の `column_move` は `column_move_of` を呼ぶだけにする。`ColumnMove` は `line_breaker.rs` から `tag.rs` へ移す。
- 見た目と装いに関わる単位かどうかも、同じ所で決める。

```rust
/// 単位が見た目の記録か装いに関わるか
pub(crate) enum Concern {
    Look,   // `\s`・`\p`・`\0`・`\1`・`\h`・`\u`・`\![bind…`（`appearance::classify` が Some を返す物）
    Clear,  // 引数の無い `\c`・`\x`（装いを出し直す所）
    Nothing,
}
pub(crate) fn concern_of(unit: &[u8]) -> Concern;
```

- `tag_at` に、ウェイトのタグの早道を置く。位置の頭が `\_w[` ＋ 数字 ＋ `]` か `\w` ＋ 1〜9 のときは、正規表現を回さずに同じ値を返す。早道と正規表現が同じ値を返すことを単体テストで確かめる。出力を読み直す所（生のさくらスクリプトと、下の「読み直す場合」）が速くなる。
- 組み立ての `read_unit`（`builder_text.rs`）も同じ判定を呼ぶ。Lua の `unit_shows_text`・`column_move`・`next_column`・`first_column` は S25 で消える。
- 調べた範囲では、Lua と Rust の 2 つの判定は同じ答えを返す（`research.md` の 10.3）。S17 で `conformance_test.rs` の `CASES` と作った入力で突き合わせ、違いが見つかれば出力の変わらない側に揃えて `research.md` に書く（15.4）。

**タグの値の書き方**

```rust
/// `\![` ＋ 引用とエスケープをした値を `,` でつないだ物 ＋ `]` を out に足す
pub(crate) fn push_bang(out: &mut Vec<u8>, parts: &[&[u8]]);
/// TAG.num と同じ文字列
pub(crate) fn num_text(lua: &Lua, n: &Value) -> mlua::Result<Vec<u8>>;
/// LuaJIT の `string.format("%d", n)` と同じ文字列
pub(crate) fn format_d(lua: &Lua, v: &Value) -> mlua::Result<String>;
```

- `lua_tag_bang`・`lua_tag_num` は上の関数を呼ぶ形にする。計算は 1 つである。
- `format_d` は、数と、数に直せる文字列を受ける。整数でない数は 0 へ向けて切り捨てる。有限でない数と `i64` に収まらない数は `-9223372036854775808` にする（LuaJIT の x86・x64 の変換と同じ）。ほかの型は Lua のエラー。単体テストで `string.format` と突き合わせる。

#### AppearanceCore（`sakura_script/appearance.rs`）

| Field | Detail |
|-------|--------|
| Intent | 見た目の記録（observe）・復旧（restore）・全部書き（write_all）。計算は Rust の値の写しの上で行う |
| Requirements | 1.2, 1.4, 3.1〜3.6, 4.1〜4.3, 9.6 |

**規則（移し終えた時のまま。写しに載せ替えても変えない）**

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
- 記録の表の持ち主は呼び手（`STORE.appearance` か、渡されなかったときに組み立てが作る表）で、Rust は組み立ての 1 回（殻は呼び出しの 1 回）の間だけ写しを持つ。

**写しに載せ替える（S18）**

移し終えた形は、Lua の表を `raw_get`・`raw_set` で 1 欄ずつ読み書きしながら計算する。組み立ての時間の半分近くをこの読み書きが占める見込みなので、計算を Rust の値の上に載せ替える。計算は 1 つで、殻も組み立ても同じ計算を使う。

- 写し `LookMirror` は、記録の表の中身を要る所だけ読んだ Rust の値である。スポットごとの記録（`spots[n]` の `surface` と `binds`）、アクターごとの記録（`actors[名前]` の `surface`・`binds`・`order`）、`owners[n]`、`last_spots[名前]`、`detached` を、初めて触った時に Lua の表から読む。触らない所は読まない。
- 鍵と値は Lua の値（`Value`）のまま持つ。`false` と値なし、数と文字列の区別がそのまま残る。等しさは `Value` の `PartialEq` で比べる。並びは小さな `Vec` で持ち、名前で引く。
- 写しは、読んだ表ごとに 2 つの印を持つ。「変えた」（書き戻しが要る）と「作り直した」（Lua の版ならここで新しい表を作った）である。上の規則の「作り直す所」を通ったときに「作り直した」を立てる。
- 書き戻し `flush` は、「変えた」所だけを書く。「作り直した」印のある所は新しい表を作って親の表に入れ、印の無い所は元の表の欄を書き換える（消えた鍵は `nil` を入れる）。`state` 自身と `actors`・`owners`・`last_spots` は置き換えない。書き戻した後の表は、Lua の版が同じ呼び出しを終えた時と、キー・値・表の同一性が同じになる（3.1・3.2）。
- 書き戻す時点:
  - 殻の `observe`・`restore` は、呼び出しごとに「読む → 計算 → 書き戻す」を行う。`write_all` は読むだけで書かない（4.3）。
  - 組み立ては、返る前に 1 回書き戻す。作者の描画の関数を呼ぶ前にも書き戻し、呼んだ後は写しを捨てて読み直す。エラーで返るときも、それまでの分を書き戻す（Lua の版は途中まで書いてからエラーになる）。
  - 組み立ての外の Lua（マウスのイベントの `owners`・巻き戻しの控えの `actors`）が読むのは組み立ての後なので、読む値と時点は変わらない（3.6）。
- `observe` は、出力の文字列を読む形と、単位の並びを受ける形の 2 つの入口を持つ。中の計算は同じである。

**Contracts**: Service [x] / State [x]

```rust
pub(crate) enum TagKind<'a> { Surface(&'a [u8]), Scope, Bind(&'a [u8]) }
pub(crate) struct BindSpec<'a> { pub cat: &'a [u8], pub part: &'a [u8], pub val: &'a [u8] }
pub(crate) fn classify<'a>(name: &'a [u8], arg: Option<&'a [u8]>) -> Option<TagKind<'a>>;
pub(crate) fn parse_bind(arg: &[u8]) -> Option<BindSpec<'_>>;

/// アクターの表から読んだ欄（殻と組み立てが読んで渡す）
pub(crate) struct ActorLook { pub name: Value, pub surface: Value, pub dressup: Value }

/// 記録の表の写し。1 回の組み立て（殻は 1 回の呼び出し）の間だけ持つ
pub(crate) struct LookMirror { /* state: Table と、読んだ所・変えた印・作り直した印 */ }
impl LookMirror {
    pub(crate) fn open(state: &Table, keys: &Keys) -> Self;
    pub(crate) fn observe_text(&mut self, lua: &Lua, has_actor: bool, name: &Value, spot: &Value, text: &[u8]) -> mlua::Result<()>;
    pub(crate) fn observe_units<'a>(&mut self, lua: &Lua, has_actor: bool, name: &Value, spot: &Value,
        units: impl Iterator<Item = TagUnit<'a>>) -> mlua::Result<()>;
    pub(crate) fn restore(&mut self, lua: &Lua, actor: &ActorLook, spot: &Value, tokens: &Table) -> mlua::Result<Vec<u8>>;
    pub(crate) fn write_all(&mut self, lua: &Lua, actor: &ActorLook, spot: &Value, look: &Value) -> mlua::Result<Vec<u8>>;
    pub(crate) fn flush(&mut self, lua: &Lua) -> mlua::Result<()>;
}
pub(crate) fn new_state(lua: &Lua) -> mlua::Result<Table>;
pub(super) fn register_internal(lua: &Lua, internal: &Table) -> mlua::Result<()>;
```

- Preconditions: `state` は記録の表。型の違う引数は Lua のエラー（7.3）。
- Postconditions: `flush` の後、`state` は Lua の版が同じ手順を終えた時と同じキー・値・表の同一性になる。`write_all` は書き換えない。
- Invariants: 戻すタグ列は移す前の Lua と同じバイト列。`_internal` の 4 つの関数（`appearance_new`・`observe`・`restore`・`write_all`）の引数と戻り値は変えない。
- 守り: `appearance.rs` の今ある照合のテスト（凍らせた `fixtures/legacy_shell/appearance.lua` と比べる）と `appearance_test.lua`・`store_appearance_test.lua` を、載せ替えの前後で期待を変えずに通す。照合には、呼び出しの前後で中の表（`spots`・`spots[n]`・`spots[n].binds`・`actors[名前]`・`actors[名前].binds`・`order`）が同じ表のままかどうかの並びを、凍らせた Lua と比べる確かめを足す。

#### ActorStyleCore（`sakura_script/actor_style.rs`）

- 装いは `font` が空でない文字列のときだけ有効にする。`switch` は、同じスポットで 2 回目からは `\f[default]` を前に置き、装いの無いアクターへ替わったら `\f[default]` だけを返し、`used[spot]` を立てる。
- `through` は、`state.any` が偽かアクターが無ければ `s` を型を見ずにそのまま返す（Lua の版と同じ）。`s` の `\` を左から `tag_at` で読み、引数の無い `\c`・`\x` の直後に装いを差し込む。装いのあるアクターの `\x` では `used[0]`・`styled[0]` を立て、装いの無いアクターの `\c` では `used[spot]`・`styled[spot]` を `false` にする。差し込みが無ければ受け取った文字列をそのまま返す。
- 状態の表の形（`used`・`styled`・`any`）と、`false` を書く所は Lua と同じにする（3.3）。

計算は変えずに、状態の置き場を差し替えられる形にする（S19）。殻は Lua の表を、組み立ては Rust の値を渡す。計算は 1 つである。

```rust
/// 装いの状態の置き場。`used[spot]`・`styled[spot]`・`any` の読み書き
pub(crate) trait StyleStore {
    fn used(&self, spot: &Value) -> mlua::Result<bool>;
    fn styled(&self, spot: &Value) -> mlua::Result<bool>;
    fn set_used(&mut self, spot: &Value, v: bool) -> mlua::Result<()>;
    fn set_styled(&mut self, spot: &Value, v: bool) -> mlua::Result<()>;
    fn any(&self) -> mlua::Result<bool>;
    fn set_any(&mut self) -> mlua::Result<()>;
}
pub(crate) struct StyleState { /* スポットごとの used・styled の小さな並びと any */ }  // 組み立て用
// Lua の表（`{ used, styled, any }`）にも StyleStore を実装する（殻用）

pub(crate) fn switch(state: &mut impl StyleStore, font: Option<&[u8]>, spot: &Value) -> mlua::Result<Vec<u8>>;
/// 引数の無い `\c`・`\x` の直後に装いを差し込む。差し込みが無ければ None
pub(crate) fn through_bytes(state: &mut impl StyleStore, font: Option<&[u8]>, spot: &Value, s: &[u8])
    -> mlua::Result<Option<Vec<u8>>>;
```

- `state.any` が偽かアクターが無いときの早い戻りは、呼ぶ側（殻の `lua_through` と `builder.rs`）が先に見る。
- 組み立ては、台詞の変換が覚えた単位に引数の無い `\c`・`\x` が 1 つも無ければ `through_bytes` を呼ばない。
- 装いの状態は組み立ての 1 回ごとに作り、次の組み立てへ持ち越さない（今の Lua と同じ）。組み立ては Lua の表を作らない。

#### TalkCore（`sakura_script/talk.rs`）

| Field | Detail |
|-------|--------|
| Intent | 台詞 1 つを、ウェイトと budoux の改行を入れた文字列にする。`talk_to_script` と組み立ての両方が使う 1 か所 |
| Requirements | 1.6, 1.8, 8.2, 9.6, 12.4, 12.5, 13.8 |

**Responsibilities & Constraints**

- `mod.rs` の `talk_to_script_impl` の中身（`resolve_wait_values`・`read_actor_break`・`newline_for_ratio`・ウェイトの挿入・改行）を `talk.rs` へ移す（S13）。`talk_to_script` は引数を読んで `convert` を呼ぶだけになる。
- アクターの設定（`script_wait_*` の 10 個・`budoux`・`budoux_newlines`・`budoux_jump`）は `ActorTalk` に読む。組み立ては、アクターごとに 1 回だけ読んで使い回す（今は台詞 1 つごとに読んでいる）。読み方は BuildCore の「アクターの読み方」に揃える。
- 空の台詞では、アクターの設定を読む前に空の文字列を返す（今と同じ順）。
- 台詞は UTF-8 でなければ Lua のエラーにする（今の `talk_to_script` は `String` で受けるので、同じ結果である）。
- 速くする変更（出力を変えない。3 つを別々のコミットにする）:
  - **S14 トークナイザ**: トークンを借りた文字列（`TokenRef<'a> { kind, text: &'a str }`）で作り、呼び手が渡した `Vec` に入れる。`Tokenizer::tokenize` は `Vec<Token>` を返す形のまま残し、中で同じ関数を呼ぶ。分類は、6 つの集合を優先の順にまとめた表 1 つ（`HashMap<Box<str>, TokenKind>`）を引く。クラスタ全体で 1 回、先頭のコードポイントで 1 回の 2 回までで、文字列を作らない。`CharSets` の 6 つの欄は残す。
  - **S15 ウェイトの挿入**: `insert_waits` に、借りたトークンを受けて渡された `String` に書く関数を足し、今の関数はそれを呼ぶ。
  - **S16 改行**: `budoux` の無いアクターでは、`break_lines_impl` で文字列を読み直さず、トークンの並びから列の状態だけを進める（単位は `column_move_of`、クラスタは幅を足す）。`budoux` のあるアクターは今の `break_lines_impl` のままにする。
- 見た目と装いに関わる単位の覚え: `convert` は、入力のトークンのうち `concern_of` が `Look`・`Clear` を返す単位を、呼び手が渡した並びに順に足す（単位は入力のテキストを借りる）。足したウェイトと改行のタグはどちらにも当たらないので、覚えない。
- 素通しの変換: `passthrough` が真のとき、`convert` はテキストをそのまま出力に足し、列の状態を変えず、単位も覚えない（呼び手は出力を読み直す）。

##### 素通しの変換

- `_internal.talk_passthrough(actor, text)` は Rust の関数で、`text` をそのまま返す（`nil` は空の文字列、数は文字列にする）。今のテストの準備が `talk_to_script` に入れていた関数と同じ振る舞いである。
- テストの準備は、`talk_to_script` の入れ替え先をこの関数にする（`tests/common/mod.rs`・`event_handler_test.rs` は Rust から、`mocks.lua` の `make_sakura_script` は本物の `_internal` があるとき）。期待は変えない（1.6）。
- 殻は組み立てのたびに `SAKURA_SCRIPT.talk_to_script` を読み、`_internal.talk_passthrough` と同じ関数なら `env.passthrough = true` を渡す。Rust は Lua の関数を呼ばずに、変換を飛ばす。
- `talk_to_script` がそれ以外の関数に替わっていても、組み立ては Rust の変換を使う。実行中にモジュールの関数を替える使い方は約束しない（要件の Boundary Context）。作者が `mocks.install({ sakura_script = 自分の替え玉 })` で自分の `talk_to_script` を渡したときは、組み立ての出力に本物の変換（`[talk]` の既定の値のウェイト）が入る。`testing-lint.md` に、組み立てを通すテストで変換を止めるには既定の替え玉（素通し）を使うと書く。
- 本番で素通しになるのは、作者が `talk_to_script` に `_internal.talk_passthrough` を入れたときだけである。このときも Lua の関数は呼ばれない。

##### 出力の写し（TalkReference）

- 旧版との照合は、旧版も今の変換を呼ぶので、変換の中の違いを見つけられない。S11 で、移す前の `talk_to_script` の出力をまるごと写す。
- 入力は、決まった種の乱数で作った台詞（ひらがな・漢字・ASCII・句読点・結合文字・絵文字の合字・タグ・エスケープ・囲み・単位にならない `\`・ト書きの置き場）と、アクターの設定（`script_wait_*`・`budoux`・`budoux_newlines`・`budoux_jump` のあり・なし）、列の状態の入力（なし・途中の列・飛んだ後）、行末の並び（なし・空・位置つき・作者の待ちつき）、`no_wait` の組み合わせである。計測の入力の 8 つの台詞も入れる。数百件にする。
- 写すのは、出力の文字列と、書き戻された列の状態である。`tests/fixtures/talk_reference/` に置き、`tests/sakura_script/talk_reference_test.rs` が今の `talk_to_script` の結果と比べる。写しを作り直す走らせ方（環境変数を付けたときだけ書き出す）は S11 でだけ使う。
- このテストは S11 から後の全部の段で通し、S28 でも外さない。台詞の変換は後の spec でも出力を変えない。
- 速くする前のトークナイザの写し（`tokenizer_reference_test.rs`）も置き、同じ作り方の文字列でトークンの並びが同じことを確かめる。違いが出たとき、トークナイザか後ろの段かを見分けられる。

**Contracts**: Service [x]

```rust
pub(crate) struct ActorTalk {
    pub waits: WaitValues,
    pub widths: Vec<usize>,
    pub jump_widths: Vec<usize>,
    pub newline: String,
}
pub(crate) fn read_actor_talk(actor: &Value, defaults: &WaitValues, keys: &Keys) -> mlua::Result<ActorTalk>;

pub(crate) struct TalkOptions<'a> {
    pub line_ends: &'a [LineEnd],
    pub no_wait: bool,
    pub passthrough: bool,
}
/// text を変換して out に足す。column があれば始めの状態として読み、終わりの状態に書き換える。
/// 見た目と装いに関わる単位を concerns に足す
pub(crate) fn convert<'a>(
    state: &SakuraScriptState,
    actor: &ActorTalk,
    text: &'a str,
    column: Option<&mut Column>,
    opts: &TalkOptions,
    concerns: &mut Vec<&'a str>,
    out: &mut String,
);
```

#### GroupingCore（`sakura_script/grouping.rs`）

| Field | Detail |
|-------|--------|
| Intent | トークン列を話者ごとにまとめ、続いた台詞をつなぐ |
| Requirements | 14.1〜14.6 |

**Responsibilities & Constraints**

- `group_by_actor` と `merge_consecutive_talks` を 1 回の走査で行い、Lua が返していた形の表だけを作る。途中の表（つなぐ前のまとまり）は作らない。
- 返す表の形（14.2）: 上の並びに `spot`・`clear_spot`・まとまりの外の `raw_script` のトークンの表そのものと、`{ type = "actor", actor = …, tokens = { … } }` が並ぶ。`tokens` の中は、つないだ台詞（新しい表 `{ type = "talk", actor = …, text = …, seams = … }`）と、ほかのトークンの表そのものである（14.3）。
- つないだ台詞は、台詞が 1 つだけのときも新しい表にする（今と同じ）。`seams` は写して持ち、元の表を書き換えない（14.5）。`actor` と `seams` が `nil` のときはその欄を入れない。欄を入れる順は Lua の表の書き方と同じ（`type`・`actor`・`text`・`seams`、まとまりは `type`・`actor`・`tokens`）にする。
- 規則は Lua の 3 つの関数を 1 対 1 で写す。話者のトークンは `talk`・`sakura_script`・`actor` のある `raw_script`。アクターが替わる所でまとまりを分け、`clear_spot` でまとまりを閉じ、まとまりの無い所へ来たほかのトークンはアクター無しのまとまりを開いて入れる。
- 台詞を 2 つ以上つなぐとき、前の台詞の `text` は文字列でなければ Lua のエラーにする（Lua の版も `text:gmatch` でエラーになる）。後ろの `text` は文字列か数を受ける（Lua の `..` と同じ）。開いたままの `\![parallel,1]` があれば、つなぐ前に `\![parallel,0]` を足す。
- アクターの等しさは `Value` の `PartialEq`（生の等しさ）で比べる。
- 並びは Lua の `ipairs` と同じに、1 から順に `nil` が出るまで読む。

**Contracts**: Service [x]

```rust
pub(crate) fn group(lua: &Lua, tokens: &Value) -> mlua::Result<Table>;
pub(crate) fn close_parallel(text: &[u8]) -> Option<Vec<u8>>; // 足すときだけ Some
pub(super) fn register_internal(lua: &Lua, internal: &Table) -> mlua::Result<()>;
```

#### BuildText（`sakura_script/builder_text.rs`）

| Field | Detail |
|-------|--------|
| Intent | 組み立ての計算のうち、Lua の表を触らない物。`BUILDER._internal` の 9 つの関数の移し先 |
| Requirements | 15.3, 16.5, 17.1, 17.2 |

**Responsibilities & Constraints**

- mlua を使わない。入力はバイト列と Rust の値だけである。単体テストは `Lua::new()` 無しで書ける。
- 位置（`pos`・`seams`・行末）は、関数の境目では Lua と同じ 1 始まりのバイト位置で受けて返す。Lua のテストの入力と期待を数字のまま写せるようにするためである（17.2）。切り出すときだけ 0 始まりに直す。
- Lua の局所関数を 1 対 1 で写す。名前も揃える（`has_text`・`script_shows_text`・`clear_span`・`text_parts`・`ends_with_lone_backslash`・`join_talk`・`joinable_talk`・`join_cue_talks`・`newline_tag`・`plain_newline_tag`・`line_newline_tag`・`read_unit`・`author_wait_after`・`find_line_ends`・`join_lines`・`shift_ends`・`choice_break`・`escape_choice`・`timeout_ms`）。
- ト書きの置き場は `\![` ＋ 0x1F ＋ `cue,N]` のまま使う。`tokenizer.rs` の `is_cue_slot` と同じ形である。
- 出力の番人 `Out` は、最後に足した片が単位にならない `\` で終わるかを覚える。`put` は、片が `\` で始まり直前が単独の `\` なら `\` を 1 つ足してから足す。`put_raw` はそのまま足す。空の片は状態を変えない。
- 列の状態は `ColumnState { line: i64, width: i64, jump: bool, joinable: bool, line_pending: bool }`。台詞の変換に渡すときだけ `line_breaker::Column` に直す（`line` は 1 以上、`width` は 0 以上に丸める。今の `read_column` と同じ）。
- 数の読み方（`ratio * 100` の切り捨て・`%d`）は Lua の計算と同じ結果にする。`tag.rs` の `format_d` を使う。

**Contracts**: Service [x]

```rust
/// 台詞か sakura_script のトークンの、計算に要る部分
pub(crate) struct TextPiece<'a> {
    pub is_talk: bool,
    pub text: Option<&'a [u8]>,
    pub seams: &'a [usize],
}
pub(crate) struct LineEndMark { pub pos: usize, pub author_wait: bool }

pub(crate) fn read_unit(text: &[u8], pos: usize, stop: usize, is_talk: bool) -> (usize, bool, bool);
pub(crate) fn text_parts(piece: &TextPiece) -> (bool, bool, bool); // lead, cleared, trail
pub(crate) fn find_line_ends(tokens: &[LineToken]) -> Vec<Vec<LineEndMark>>;
pub(crate) fn join_lines(piece: &TextPiece, column: &mut ColumnState, ratio: Option<f64>,
    ends: &[LineEndMark], out: &mut Vec<u8>) -> Option<Vec<LineEndMark>>; // None は差し込みなし
pub(crate) fn join_cue_talks(tokens: &[JoinInput]) -> Vec<Joined>;
pub(crate) fn line_newline_tag(ratio: f64) -> String;
pub(crate) struct Out { /* buf: Vec<u8>, lone: bool */ }
```

`LineToken`・`JoinInput`・`Joined` は、トークンの種別と `TextPiece` と、つないだ cue の添字を持つ小さな構造体で、`builder.rs` が Lua の表から作る。

#### CueRenderCore（`sakura_script/cue_render.rs`）

| Field | Detail |
|-------|--------|
| Intent | cue のトークン 1 つをタグの文字列にする。cue の文脈の `pending` と `emitted` を更新する |
| Requirements | 12.7, 16.1〜16.6, 16.8〜16.10 |

**Responsibilities & Constraints**

- `cue_render.lua` の `render`・`shape`・`value_of`・`same_value`・`no_spot` と、`FORMS` の 11 個の形（`曲`・`環境音`・`効果音`・`音量`・`待つ`・`位置`・`大きさ`・`透明度`・`重ね順`・`舞台`・`転換`）、名前の無い命令の形（頭・対象・引数を並べた `\![…]`）を 1 対 1 で写す。pasta 自身が `CUE.define_format` で登録している形は無い（登録は作者とテストだけ）。
- 順は Lua と同じにする。`remain` でなく瞬間の命令を出さない文脈なら空。`remain` なら鍵を作り、`quiet` なら値だけ置いて空。前の値と同じで `force` でなければ空。スポットの要る命令でスポットが無ければ失敗の表記（`force` なら空）で、値を置かない。形を作る。値を置く。`play`・`parallel` で始まり areka でなければ空。空でなければ `emitted` を真にする。
- 鍵は `CUE_STATE.key_of` と同じ（`音量` は `音量@` ＋ 区分、ほかは頭を `,` でつないだ物 ＋ `@` ＋ 対象）。確定した値は `env.cue_state` を `raw_get` で引く。音量は `pending` の値が無ければ `env.save` の予約名を `raw_get` で読み、数で 0〜100 の外なら 100 にする（`CUE_STATE.volume` と同じ規則）。areka かどうかは `env.save` の `pasta_baseware_name` が空でない文字列で、大小を区別せず `areka` と同じかで決める（`BASEWARE.is_areka` と同じ規則）。どちらも組み立ての 1 回で 1 度だけ読む（16.4）。
- `pending` は Lua の表のまま読み書きする。置く値は Lua と同じ形の新しい表（`head`・`target`・`args`・`actor`）にする。作者の関数へ渡す `prev` が、Lua の版と同じ表そのものになる。
- 失敗の表記は `【種類の名前：対象】`（対象が無ければ種類の名前だけ）で、`\`・`%`・CR・LF を `FAILURE.escape` と同じに置き換える。種類の名前は `env.no_spot_label`（`FAILURE.LABEL.CUE_NO_SPOT`）を使い、Rust は文言を持たない。枠（`【】`・`：`）とエスケープの規則は Rust に写すので、`failure_sites_test.lua` のスポットの無いアクターの cue の期待が、殻を通した Rust の出力を見ていることを S23 で確かめ、見ていなければ 1 本足す。`env.balloon_warning` が偽なら空。警告の文言（`act:cue - actor has no spot: cue='…', actor='…'`）は設定にかかわらず `warnings` に足す（12.7）。
- 作者の関数（16.2）: 命令の `def.known` が `env.formats` にあるとき、`env.call(fn, c)` で呼ぶ。`c` は `{ token, prev, baseware, spots, cur_spot, default }` で、`token`・`prev`・`spots` は Lua の表そのもの、`baseware` は `env.baseware`、`default` は pasta の形を返す Rust の関数である。スポットの要る命令でスポットが無いときは、Lua の版と同じく作者の関数を呼ばない。
  - `env.call` は `pcall` なので、作者の関数が投げた値をそのまま受け取れる。投げた値は `error` の戻り値で殻へ返し、殻が同じ値で投げ直す（16.8）。mlua の `Function::call` で直接呼ばないのは、文字列でないエラーの値（`FAILURE.raise` の記録の表など）が mlua のエラーの型に変わり、呼び手が見分けられなくなるためである。
  - 作者の関数の中の yield は、`pcall` と Lua の間に Rust の関数があるので「C の境目を越える yield」のエラーになり、同じ道で呼び手へ伝わる（16.9）。
  - 返った値は、文字列はそのまま、数は Lua の文字列化、`nil`・`false` は空として使う。ほかの型は Lua のエラーにする。
  - 作者の関数を呼ぶ前に、`builder.rs` は見た目の記録の写しを書き戻す。呼んだ後は、写しと、覚えているアクターの欄を捨てて読み直す（作者の関数が表を読み書きしても Lua の版と同じ結果にする）。
  - Rust の中で Lua の関数を呼ぶ所は、この `env.call` の 1 か所だけである。
- 数の読み方は Lua の `tonumber`（`Lua::coerce_number`）と `..`（`concat_piece`）と `%d`（`format_d`）に揃える。`重ね順` の並べ替えは、数の大きい順、同じならスポットの小さい順で、同じ組は出力が同じになるので安定かどうかに左右されない。

**Contracts**: Service [x] / State [x]

```rust
/// 殻が集めた値（`build_env.lua` の表を 1 回読んだ物）
pub(crate) struct CueEnv {
    pub cue_state: Value, pub save: Value, pub baseware: Value,
    pub balloon_warning: bool, pub no_spot_label: Value,
    pub formats: Option<Table>, pub call: Value,
    // 音量と areka は初めて要る時に save から読んで覚える
}
pub(crate) enum Rendered { Text(Vec<u8>), AuthorError(Value) }

pub(crate) fn new_ctx(lua: &Lua, instant: bool) -> mlua::Result<Table>;
pub(crate) fn render(lua: &Lua, env: &CueEnv, ctx: &Table, token: &Table, spots: &Value,
    cur_spot: &Value, warnings: &mut Vec<Vec<u8>>, called_author: &mut bool) -> mlua::Result<Rendered>;
pub(super) fn register_internal(lua: &Lua, internal: &Table) -> mlua::Result<()>;
```

#### BuildCore（`sakura_script/builder.rs`）

| Field | Detail |
|-------|--------|
| Intent | `BUILDER.build` の繰り返しを Rust で行う。表を読み、文字列を組み、表に書く |
| Requirements | 1.1, 12.1, 12.4, 12.6, 12.7, 13.2, 13.3, 18.2 |

**Responsibilities & Constraints**

- `sakura_builder.lua` の `BUILDER.build`・`emit_actor_switch`・`emit_inner_token`・`inner_token_to_string`・`head_written_by_author`・`note_cue_only`・`export_columns`・`BUILDER.speaks`・`BUILDER.last_choice_timeout` を 1 対 1 で写す。分岐の順と、状態を変える順を Lua と同じにする。
- 読む物（1 回の組み立てで、要る所だけ読む）:

| 表 | 読む欄 | 読み方 |
|----|--------|--------|
| まとめた並び | 1 から `nil` まで。各要素の `type`・`actor`・`tokens`・`spot`・`text` | `raw_get` |
| まとまりの中のトークン | `type`・`text`・`seams`・`id`・`ms`・`n`・`display`・`target`・`scope`。cue は `def`（`name`・`head`・`remain`・`known`・`target_rule`）・`target`・`args`・`force`・`quiet` | `raw_get` |
| アクター | `name`・`surface`・`dressup`・`font` と台詞の設定 | 下の「アクターの読み方」 |
| `config` | `spot_newlines`・`choice_newlines`・`after_choice_newlines`・`line_newlines`・`no_wait`・`columns_out`・`cue` | `raw_get` |
| `env` | LuaShells の表の欄 | `raw_get` |
| スポットの表 | アクター名で引く。`重ね順` は全部を回す | `raw_get`・`for_each` |
| cue の文脈 | `instant`・`pending[鍵]` | `raw_get` |

- 書く物:

| 表 | 書く欄 | 時点 |
|----|--------|------|
| スポットの表 | `spot` のトークンで `[名前] = スポット`。`clear_spot` で全部を消す（表は置き換えない） | Lua と同じ時点 |
| 見た目の記録の表 | 写し（`LookMirror`）の書き戻しが、Lua の版と同じキー・値・表の同一性で書く | 返る前。作者の描画の関数を呼ぶ前。エラーで返る前 |
| cue の文脈 | `pending[鍵]` は描画のたび。`cue_seen`・`cue_only`・`emitted` は組み立ての終わりに、Lua が書いた値だけを書く（真にした `cue_seen`・`emitted`、偽にした `cue_only`） | 返る前 |
| `columns_out` | `[スポット] = { line, width, jump }`（`joinable`・`line_pending` は真のときだけ） | 返る前 |

- トークン・まとまり・アクター・`config` のほかの欄は書かない。
- アクターの読み方: `raw_get` で引き、値が無ければメタテーブルの `__index` が表のときだけ、その表を同じ読み方でたどる（深さは 8 まで）。`__index` が関数なら呼ばずに値なしとする。pasta のアクターは `ACTOR_IMPL` の表を `__index` に持つので、Lua の版と同じ値になる。作者がアクターに関数の `__index` を付けたときだけ Lua の版と違う（Lua は関数を呼ぶ）が、組み立ての途中で Lua の関数を呼ばないことを作りで守る（18.2）。`talk_to_script` を Lua から直接呼ぶときのアクターの読み方（`Table::get`）は変えない（8.2）。
- よく引くキー（`type`・`text`・`actor`・`tokens`・`seams`・`name`・`surface`・`dressup`・`font`、見た目の記録の表のキー、台詞の設定の 13 個）は、`register` の時に Lua の文字列として作って `Keys` に持ち、`raw_get` に渡す。呼ぶたびに文字列を作らない。
- アクターの欄は、アクターの表ごとに 1 回読んで組み立ての間だけ覚える（表の同一性で引く）。見た目の欄は話者の切り替えで、台詞の設定は空でない最初の台詞で読む。
- 入力の読み方の規則（12.6）:
  - 並びの要素が表なら読む。文字列なら種別の無いトークンとして扱う（Lua では文字列の添字が `nil` を返すので、エラーにならずに飛ばされる）。ほかの型は Lua のエラー。
  - `talk`・`sakura_script` の `text` は、`nil`（字が無い）・文字列・数（Lua の文字列化）を受ける。ほかの型は Lua のエラー。
  - `raw_script` の `text`、選択肢の `display`・`target` は文字列でなければ Lua のエラー。
  - スポットは `%d` で書ける値（数か、数に直せる文字列）でなければ Lua のエラー。
  - 種別の分からないトークンは空の文字列として扱う（Lua と同じ。ログは出さない）。
- 組み立ての間だけ持つ状態は Rust の構造体にする（Data Models）。スポットごとの状態は、スポットの値を鍵にした小さな並びで持つ。鍵は Lua の表の鍵と同じに比べる（数は値で、文字列はバイト列で）。装いの状態は `StyleState`、見た目の記録は `LookMirror` で持つ。
- 出力を読み直さない: 台詞の変換（`talk::convert`）が覚えた単位を使う。
  - 覚えた単位が 1 つも無ければ、`through` も `observe` も呼ばない（ふつうの台詞はここを通る）。
  - `Clear` の単位が無いか、装いが 1 度も出ていなければ `through_bytes` を呼ばない。
  - `Look` の単位があれば、`observe_units` に単位の並びを渡す。出力の文字列は読まない。
  - 読み直す場合: 次のどれかに当たるトークンは、Lua の版と同じく出力の文字列を `observe_text`・`through_bytes` で読む。ト書きをつないだ台詞（置き場を消すと前後の字がつながって別の単位になりうる）、`through_bytes` が装いを差し込んだ出力（装いは作者が書いた任意のタグ列）、素通しの変換の出力、`raw_script`・`surface`・`clear` などの台詞でないトークンの出力。
  - 2 つの道が同じ結果になることは、旧版との照合（どの入力も旧版は読み直す）で確かめる。
- 話者の切り替えでスポットが無いときは 0 にする。アクターに名前があり、`env.unregistered` にそのアクターの印が無ければ、警告（`actor_spots fallback: '名前' -> spot=0`）を `warnings` に足す。
- cue の文脈は、`config.cue` があればそれを使い、無ければ最初の cue に出会った時に `new_ctx(lua, true)` で作る。
- 出力と、台詞の変換の作業用の入れ物（`Vec`・`String`）は、`@pasta_sakura_script` の状態に置いて使い回す。組み立ての頭で取り出して終わりに戻すので、作者の関数から組み立てが入れ子に呼ばれても壊れない。
- 作者の関数がエラーを出したら、そこで組み立てをやめて `nil, warnings, { 値 }` を返す。それまでに表へ書いた分は戻さない（Lua の版も途中まで書いてからエラーになる）。

##### テストのための変換の差し替え口

`act_call_restore_test.lua` の 2 本（「発言の後: 失敗表記にウェイトが入らず…」「出力の先頭: 失敗表記にウェイトが入らない」）は、ウェイトを足す `talk_to_script` を入れて、失敗の表記（`raw_script`）が台詞の変換を通らないことを確かめている。同じ入力と同じ期待のまま `builder.rs` の単体テストへ移す（S24）。

- 組み立ての中の関数は、台詞の変換を引数（`&mut dyn FnMut(...)`）で受ける。`_internal.build` はいつも `talk::convert` を渡す。`#[cfg(test)]` の入口だけが、`.` の後に `\_w[950]` を足す Rust の関数を渡せる。本番のビルドに、変換を差し替える道は無い。
- Lua の 2 本は S25 で消す。残りの `act_call_restore_test.lua` は変えない。

**Contracts**: Service [x] / State [x]

```rust
pub(super) fn register_internal(lua: &Lua, internal: &Table, state: &Rc<SakuraScriptState>) -> mlua::Result<()>;
// _internal.build:               (groups, config, actor_spots, appearance, env) -> (script|nil, warnings|nil, error|nil)
// _internal.speaks:              (groups) -> boolean
// _internal.last_choice_timeout: (groups) -> table|nil
```

- Preconditions: `groups` は並び。`config`・`actor_spots`・`appearance` は表か `nil`（`nil` なら Lua と同じ既定。スポットの表は空の表、見た目の記録は `appearance::new_state`）。`env` は `build_env.lua` の表。
- Postconditions: 戻した文字列は `\e` で終わる。スポットの表・見た目の記録の表・cue の文脈は、Lua の版が返った時と同じキーと値になる。
- Invariants: 作者の描画の関数が無い入力では、Lua の関数を呼ばない。

#### InternalRegistration（`sakura_script/mod.rs`）

- `register` は `_internal` に、移し終えた 3 つのファイルに続けて `grouping`・`cue_render`・`builder` の登録関数を呼び、`talk_passthrough` を足す。よく引くキーの `Keys` を作って状態に持つ。
- `SakuraScriptState` は `Arc` から `Rc` に替え、使い回す入れ物（`RefCell`）を足す。`talk_to_script`・`break_lines`・`_VERSION`・`_DESCRIPTION` の値と振る舞いは変えない（8.2）。`module_registry.rs` は触らない（8.1）。

### テスト

#### LegacyCompare（`tests/lua_specs/legacy_compare.lua` と `tests/fixtures/legacy_shell/`）

| Field | Detail |
|-------|--------|
| Intent | 移す前の Lua の組み立てを基準にして、Rust の結果と 1 バイト単位で比べる |
| Requirements | 1.1, 1.6, 15.3 |

**Contracts**: Batch [x]

- 写し: S11 で、その時点の `sakura_builder.lua`・`cue_render.lua` をそのまま `fixtures/legacy_shell/` に写す。`act.lua` の 5 つの局所関数（`is_speaker_token`・`group_by_actor`・`add_seams`・`close_parallel`・`merge_consecutive_talks`）は本文をそのまま写し、最後に `return` を足した `act_grouping.lua` にする。`appearance.lua`・`actor_style.lua` の写しは既にある。
- 読み込み: `legacy_compare.lua` は、`package.loaded` の `pasta.shiori.appearance`・`actor_style`・`cue_render`・`@pasta_sakura_script`・`@pasta_log` を一時的に写しと記録用の表に入れ替えてから写しを `dofile` で読み、終わったら戻す。旧版は殻でなく移す前の Lua の部品を使うので、基準は Rust の組み立てと独立になる。台詞の変換だけは旧版も Rust の `talk_to_script` を呼ぶ（変換の基準は TalkReference が持つ）。旧版に見せる `talk_to_script` は、殻が見た物に揃える（素通しなら素通し、ほかは本物）。
- 比べ方 `compare_build(groups, config, actor_spots, appearance)`: 書き換わる表（スポット・見た目の記録・`config` と cue の文脈）を写してから旧版を走らせ、元の表で Rust を走らせる。比べるのは、出力の文字列、エラーになったかどうか、スポットの表、見た目の記録の表、cue の文脈（`pending`・`emitted`・`cue_only`・`cue_seen`）、`columns_out`、警告の並び。見た目の記録の表は、中身に加えて「呼び出しの前と同じ表のままか」の並び（`actors`・`spots`・`owners`・`last_spots`・`spots[n]`・`spots[n].binds`・`actors[名前]`・`actors[名前].binds`・`order`）も比べる（3.1）。トークンとアクターは両方が同じ表を読む（どちらも書き換えない）。
- `group`・`cue_render`・`speaks`・`last_choice_timeout` にも同じ形の比べ方を持つ。`group` は、返った表の形と、中のトークンが元の表そのものであることを比べる。
- 走らせ方は 2 つある。
  - `builder_differential_test.lua`: 決まった種の乱数で作った入力（2,000 本）と、計測の入力で比べる。入力は、トークンの種別の全部（`talk`・`sakura_script`・`surface`・`wait`・`newline`・`clear`・`raw_script`・`choice`・`choice_timeout`・`cue`・`spot`・`clear_spot`・知らない種別）、テキストの部品（タグ・`\c`・`\x`・`\n`・`\_l[…]`・エスケープ・単独の `\`・囲み・`\![bind,…]`・`\s[…]`・UTF-8 でないバイト）、継ぎ目、アクターの欄（`font`・`dressup`・`budoux`・`script_wait_*` のあり・なし）、設定（改行の幅・`no_wait`・`line_newlines`・cue の文脈のあり・なし・瞬間の命令を出さない文脈）、cue（11 個の形・別名・`force`・`quiet`・スポットのあり・なし）を混ぜて作る。
  - 全部の Lua のテストの照合: `lua_unittest_runner.rs` に 2 本目のテストを足す。`_internal.build`・`group`・`cue_render` を、旧版と比べてから本物の結果を返す関数に入れ替えた上で、`init.lua` の全部のテストを走らせる。殻は読み込みの時に `_internal` から関数を掴むので、テストが殻を読み直しても比べ続ける。違いは一覧に溜め、最後に一覧が空であることと、比べた回数が 1,000 を超えることを確かめる。この走らせ方では個々のテストの合否は見ない（ふつうの走らせ方が見る）。作者の描画の関数が登録されている間（`env.formats` が空でない）は、関数を 2 回呼ぶと数が変わるので比べない。
- S28 で照合（`legacy_compare.lua`・`builder_differential_test.lua`・2 本目のテスト・`cue_render.lua` と `act_grouping.lua` の写し）を外す。後に続く spec は出力を変えるので、残すと必ず落ちるためである。`sakura_builder.lua` の写しは 13.5 の確かめに残す。

#### NoLuaCallProbe（`tests/sakura_build_no_lua_call_test.rs`）

- 計測と同じ入力で `_internal.build` を Rust から直接呼び、その間に呼ばれた Lua の関数を数える。数え方は `Lua::set_hook` の呼び出しの引き金で、呼ばれた関数の種類が C でない物だけを数える（mlua が中で使う C の関数を数えない）。先に `jit.off()` を実行し、JIT で引き金が飛ばされないようにする。
- 期待: 作者の描画の関数が無い入力で 0（18.5）。同じ入力の cue の 1 つに `CUE.define_format` で関数を定義すると、その cue の数だけ増える（数え方が働いていることの確かめ）。
- `build_env.refresh` は Lua から呼ぶので数に入らない。組み立ての前である。
- 数え方は C でない関数だけを見るので、Rust が Lua の組み込み関数（`string.format` など）を呼んでも数えない。これを補うため、同じファイルに、`sakura_script/` の `builder.rs`・`builder_text.rs`・`cue_render.rs`・`grouping.rs`・`talk.rs`・`appearance.rs`・`actor_style.rs`・`tag.rs` のソースを読むテストを置く。`#[cfg(test)]` より前の部分に、Lua の関数を呼ぶ書き方（`.call(`・`.call::<`・`call_function`・`call_method`）が `cue_render.rs` の 1 か所だけであることを確かめる（18.2・18.3）。
- S24 で足す。`_internal.build` を直接呼ぶので、殻への切り替え（S25）の前に置ける。

#### TestScaffolding

- 移し終えた準備（変えない）:
  - `tests/common/mod.rs`・`tests/shiori/event_handler_test.rs` のスタブ: `pasta_lua::sakura_script::register(&lua, None)` の表を元にし、`talk_to_script` だけを入れ替えて `package.loaded` に置く。
  - `scriptlibs/lua_test/mocks.lua`: 読み込みの時と、`install()`・`reset()` の頭で、`package.loaded["@pasta_sakura_script"]` に本物の `_internal` があれば掴み直す（`mocks.reset()` の後に `lua_test.mocks` を読み直す作者のテストでも、前に掴んだ本物を失わない）。`make_sakura_script` が返す替え玉に `_internal` を入れる。`install(opts)` で作者が渡した `sakura_script` の替え玉に `_internal` が無ければ、掴んだ本物を入れる（1 回目の設計のディスカッションで確定）。本物が無い環境（pasta の外の素の Lua）では何も入れない（1.8）。
  - `tests/fixtures/legacy_shell/actor_style.lua`: 移す前の `actor_style.lua` をそのまま写す。`shell_contract_test.lua` が `dofile` で読み、殻の `STYLE.through` と同じ出力になることを確かめる（2.5）。
- 素通しへの入れ替え（S20）: `tests/common/mod.rs`・`event_handler_test.rs` は、`talk_to_script` に Rust で作った関数を入れる代わりに、同じ表の `_internal.talk_passthrough` を入れる。`mocks.lua` の `make_sakura_script` は、本物の `_internal` があれば `talk_to_script = real_internal.talk_passthrough` にする（無ければ今の Lua の関数）。どのテストの期待も変えない（1.6）。
- `conformance_test.rs`: `tag_at` の読み手は Rust に替え終えている。Lua の判定（`read_unit` ほか）との照合を S25 でやめる。Rust の `Tokenizer`・`shows_of`・`column_move_of` と pest の文法・tmGrammar との照合は今のまま続ける（6.6・15.5）。
- `shell_contract_test.lua` に足す:
  - `fixtures/legacy_shell/sakura_builder.lua` を今の殻（`APPEARANCE`・`STYLE`・`CUE_RENDER`・`talk_to_script`）の上で `dofile` で読み、S11 で取った出力と同じ文字列を返すこと（13.4・13.5）。
  - `coroutine.create` の中で `BUILDER.build`・`speaks`・`last_choice_timeout`・`CUE_RENDER.render` を呼び、`coroutine.resume` が `true` を返すこと（13.7）。
  - `mocks.install()` の後に殻を読み直して `BUILDER.build` を呼び、ウェイトの無い、移す前と同じ文字列を返すこと（1.8・13.8）。台詞のあるトークン列で確かめる。
  - 作者が `mocks.install({ sakura_script = { talk_to_script = 自分の関数 } })` を渡したとき、殻がエラーを出さず、組み立ての出力に Rust の変換が入り、作者の関数は組み立てから呼ばれないこと（今ある 186 行のテストに足す）。
  - 作者の描画の関数が `error({ code = 1 })` を投げると、`pcall(BUILDER.build, …)` が同じ表を受け取ること。関数の中で `coroutine.yield()` するとエラーになること（16.8・16.9）。
  - `select("#", BUILDER.build(…))` が 1 であること（殻が `warnings` と `error` を外へ出さない）。

#### BuildSpeedProbe（`tests/sakura_build_speed_test.rs`）

- ファイルは変えない（9.9）。殻を通して測るので、`refresh` と `finish` の時間も入る。
- 走らせ方: `cargo test -p pasta_lua --release --test sakura_build_speed_test -- --nocapture`（x86 は `--target i686-pc-windows-msvc` を足す）。前に環境変数 `NoDefaultCurrentDirectoryInExePath` を外す。
- 時間を測る走らせ方は負荷テストで、負荷テストの机が要る。机を取れるのはコントローラだけなので、測る段（S12・S16・S19・S26）の実装者は自分で測らず、そこで止まってコントローラに机を求める。机の無いまま測った数字は記録に使わない。debug のふつうのテストとして走る分（時間を見ない）は、机が要らない。
- 判定（9.6・9.7）: x86 と x64 でそれぞれ 3 回走らせ、3 つの数字を全部 `research.md` の「計測」の節に書き、中央の値で決める。

#### LookSpeedProbe（`tests/sakura_look_speed_test.rs`）

- 見た目の記録・復旧・装いだけの時間を出力する小さな計測である（記録だけ。時間では落とさない）。計測の入力の 1 回の組み立てが `_internal` の `appearance_*`・`style_*` を呼ぶ引数（27 回分）を録り、同じ順で呼び直す時間を、3 回測った最短で出す。記録の表は毎回作り直す。
- S12 で作り、机を得て x86・x64 の数字を取る（移し終えた形の数字）。S19 の後にもう 1 度取り、写しに載せ替えた後の数字を並べる。`research.md` の 10 節に書く。
- 目安: S19 の後の x86 の数字が 30 µs を超えるなら、S24 へ進む前にコントローラへ知らせる（組み立ての中では行き来と値の作り直しが無くなるので、この数字より小さくなる）。

### マニュアル

#### Docs

- `talk-output.md`・`internal-modules.md`・`execution-model.md`・`shiori.md`・`index.md`: 5 つの Lua のモジュールを殻と書き、組み立て本体・話者のまとめ・cue の描画が `crates/pasta_lua/src/sakura_script/` にあると書く。列の計算と字の判定は `tag.rs` の 1 か所、タグの読み取りは `SAKURA_TAG_PATTERN` から作った正規表現 1 つと書く。組み立ての中で Rust が呼ぶ Lua の関数は作者が `CUE.define_format` で定義した関数だけで、その中で yield できないと書く（11.1・11.2・11.5〜11.7）。
- `pasta-sakura-script.md`: `_internal` は殻のための内部用で、版が上がると変わりうると書く。関数の名前と引数は書かない（8.3・11.3）。
- `node book/tools/gen-skill-refs.mjs` で references を作り直し、`testing-lint.md` を手で直す（11.4）。`.claude/skills/` への書き込みが拒まれたら、回避策を探さずに開発者に許可を求める。
- 18.7（後の spec の要件に入れる）は、完了の時に `.kiro/steering/` へ申し送る。

## Data Models

### Domain Model

Lua の表（形は変えない）:

| 表 | キー | 持ち主 |
|----|------|--------|
| 見た目の記録（`AppearanceState`） | `actors`・`spots`・`owners`・`last_spots`・`detached` | `STORE.appearance` |
| 装いの状態（`ActorStyleState`） | `used`・`styled`・`any` | 組み立ての 1 回ごとに作る |
| スポットの表 | `[アクター名] = スポット` | `STORE.actor_spots` |
| cue の文脈（`CueRenderCtx`） | `instant`・`pending`・`emitted`・`cue_only`・`cue_seen` | `pasta/shiori/act.lua` が作る |
| cue の値（`CueValue`） | `head`・`target`・`args`・`actor` | `pending` と `STORE.cue_state` |
| まとめた表 | まとまり `type`・`actor`・`tokens`、つないだ台詞 `type`・`actor`・`text`・`seams` | `ACT_IMPL.build` の戻り値 |

見た目の記録の表の中の形（移し終えた時のまま）:

| キー | 値 | 意味 |
|------|----|------|
| `actors` | `{ [アクター名] = { surface = 文字列?, binds = { [カテゴリ] = { [パーツ] = 0\|1 } \| false }, order = { [カテゴリ] = { パーツ, … } }? } }` | アクターごとの既知の見た目。`binds[cat] = false` は不明 |
| `spots` | `{ [スポットの数] = { surface = 文字列?, binds = { [カテゴリ] = { [パーツ] = 0\|1\|false } } } }` | スポットに今出ている見た目。パーツの `false` は不明、値なしは `""` の値を見る |
| `owners` | `{ [スポットの数] = アクター名 }` | スポットの直前の話者（`mouse.lua` が読む） |
| `last_spots` | `{ [アクター名] = スポットの数 }` | アクターが前回出たスポット |
| `detached` | `true` か値なし | スコープの切り替えの後、次の `restore` まで記録を止める |

巻き戻しの控え（`looks[name]`）は `actors[name]` を `SLOT_VARS.writable` で写して TOML に書いた物で、読み戻すと数は `Integer` で来る。`write_all` はこれを `look` として読むだけである。

組み立ての間だけ Rust が持つ状態:

```rust
struct BuildState {
    last_actor: Option<Table>,   // 表の同一性で比べる
    last_spot: Option<Value>,    // 今のスコープ
    pending_break: bool,
    spots: Vec<SpotState>,       // スポットごと。clear_spot で空にする
    style: StyleState,           // 装いの状態（Lua の表を作らない）
    look: LookMirror,            // 見た目の記録の写し。返る前に書き戻す
    actors: Vec<(Table, ActorInfo)>, // アクターごとに 1 回読んだ欄
    cue_seen: bool, cue_only: bool, emitted: bool,
    warnings: Vec<Vec<u8>>,
    out: Out,
}
struct SpotState {
    key: SpotKey,                // 数（値で比べる）か文字列
    has_text: bool,
    tail: Option<Tail>,          // Text か Choice
    column: Option<ColumnState>, // 無ければ 1 列目・字数 0 で作る
}
```

見た目の記録の写しの中（`LookMirror`）:

| 写しの値 | 元の表 | 印 |
|----------|--------|----|
| スポットの記録 `{ surface, binds: [(カテゴリ, [(パーツ, 値)])] }` | `spots[n]`・`spots[n].binds`・`binds[カテゴリ]` | 表ごとに「変えた」「作り直した」 |
| アクターの記録 `{ surface, binds, order }` | `actors[名前]` と中の表 | 同上 |
| `owners[n]`・`last_spots[名前]`・`detached` | 同じ名前の欄 | 「変えた」 |
| `spots` の表そのもの | `state.spots` | 「作り直した」（スコープの切り替えなどで `state.spots = {}` を通ったとき） |

### Data Contracts & Integration

- 不変条件: 書き戻した後の表は、Lua の版と同じキー・値・表の同一性になる。キーを足したり、作者が足したキーを消したりしない。写しが読まなかった欄には触らない。スポットの表と cue の文脈は写しを作らず、その場で読み書きする。
- x86 では `mlua::Integer` が `i32` で、2^31 を超える整数は `Value::Number` で来る。スポット・位置・ミリ秒・継ぎ目は `Value::Integer` だけで受けず、数として読む。
- `pending` に置く値と、まとめた表の新しい表は、欄を Lua の表の書き方と同じ順で入れる。

## Error Handling

### Error Strategy

- 型の違う入力（7.3・12.6）: Lua の版でエラーになる形は `mlua::Error::RuntimeError` を返す。文言は揃えない。BuildCore の「入力の読み方の規則」に形を書いた。
- Lua の版がエラーにせず続ける形（種別の分からないトークン・文字列の要素・スポットの無いアクターの cue・スポットの無い話者）は、同じ文字列を返す（12.7）。
- 作者の描画の関数のエラーと yield は、投げた値を殻が投げ直す（16.8・16.9）。
- 途中でエラーになったとき、書きかけた表は戻さない（Lua の版と同じ）。見た目の記録の写しは、エラーで返る前に書き戻す。使い回す入れ物は、取り出したまま捨てて次の組み立てで作り直す。

### Monitoring

- 新しいログは出さない。警告は Lua の版と同じ 2 種類（スポットの既定への切り替え・スポットの無いアクターの cue）を、同じ文言・同じ水準（warn）で出す。出すのは殻の `finish` で、組み立ての後になる。

## Testing Strategy

テストは x86 と x64 の両方で走る（10.1・17.4）。`cargo build`・`cargo test` の前に `NoDefaultCurrentDirectoryInExePath` を外す。

### Rust の単体テスト（`#[cfg(test)]`）

移し終えた部分（今あるテスト。変えない）:

- `tag.rs`（Lua を使わない）: `tag_at` が `conformance_test.rs` の `CASES` の各入力で、移す前の Lua の写しと同じ 4 つの値と次の位置を返すこと。閉じない角括弧・閉じない囲み・空の囲み `\_?\_?`・引数つきの `\_?[x]`・末尾の `\`・`\\`・`\%`・UTF-8 でないバイトを引数と囲みに含む入力（6.5・1.7）。期待は S3 で Lua の写しから取った値を書き写す。
- `tag.rs`: `escape_arg` が `\`・`%`・`]`・`,`・`"` の組み合わせで Lua の `TAG.arg` と同じ文字列を返すこと（6.4）。`tag_num` が `0`・`-0`・`1.5`・`2^53`・`-2^53`・`1e15`・`inf`・`-inf`・`nan`・数の文字列で、Lua の `TAG.num` と同じ文字列を返すこと（6.3。`Lua::new()` を使う）。`2^40` は x86 で `Value::Number`、x64 で `Value::Integer` で来ることを `cfg(target_pointer_width)` で分けて確かめ、出力はどちらも同じであること（10.2）。
- `appearance.rs`（`Lua::new()` で表を作る）: 話者・スポットごとのサーフェス、着せ替えの付け外しとトグル、スコープの切り替えで記録を止めること、同じアクターが続くときに復旧しないこと、先頭のタグ列の明示の指定を優先すること、アクター未指定の記録、`write_all` が表を変えないこと（4.1〜4.3）。`state.actors` が呼び出しの前後で同じ表であること（3.1）。スポットの番号 `2^33` が x86 と x64 で同じキーとして読み書きされること（10.2）。
- `appearance.rs`: TOML から読み戻した形（`Integer` の値・`binds` の `false`・空の `order`）の `look` から、移す前と同じタグ列を書くこと（3.5）。
- `actor_style.rs`: 5.1 に挙げた 5 つの振る舞い。
- 7.2: トークンの表と記録の表に、呼ばれたら数を数える `__index` の関数を付けても、数が 0 のままであること。
- 7.3: `observe` の `text` に数、`tag_arg` に数、`tag_num` に `nil`、`restore` の `state` に文字列を渡すと Lua のエラーになること。

足すテスト:

- `tag.rs`: `shows_of`・`column_move_of` が `conformance_test.rs` の `CASES` の単位で、Lua の `unit_shows_text`・`column_move` と同じ答えを返すこと（期待は S17 で Lua の版から取る）。`format_d` が `1.5`・`-1.5`・`-0`・`2^31`・`2^40`・`"12"` で `string.format("%d", …)` と同じ文字列を返すこと。`2^40` は x86 で `Value::Number`、x64 で `Value::Integer` で来ることを `cfg(target_pointer_width)` で分けて確かめる（10.2）。
- `builder_text.rs`（`Lua::new()` を使わない）: `sakura_builder_test.lua`・`cue_builder_test.lua`・`line_end_wait_test.lua`・`line_newlines_test.lua` が `BUILDER._internal` の 9 つの関数（`next_column`・`first_column`・`column_move`・`tracking_buffer`・`join_cue_talks`・`line_newline_tag`・`read_unit`・`find_line_ends`・`join_lines`）を呼んでいた箇所を、同じ入力と同じ期待で写す（17.2）。`build` と `_internal` を 1 つのテストで混ぜている箇所（`sakura_builder_test.lua` の列の状態の比べ）は、`builder.rs` のテストに `Lua::new()` で写す。
- `builder.rs`: 話者の切り替えと `\p[N]`、段落と選択肢の区切り、行末の待ち、改行のタグ、列の状態の受け渡し、台詞とト書きのつなぎ、`\e`（17.1）。スポットの表・見た目の記録の表が呼び出しの前後で同じ表であること（13.2）。`config`・`actor_spots`・`appearance` が `nil` のときの既定。
- `builder.rs`: `act_call_restore_test.lua` から移す 2 本（ウェイトを足す変換を差し替え口から渡し、失敗の表記にウェイトが入らないこと）。表の同一性は、スポットの表・記録の表に加えて、`spots[n]`・`spots[n].binds`・cue の文脈の `pending` が呼び出しの前後で同じ表であること（Lua の版が作り直す所は新しい表であること）。覚えた単位を渡す道と、出力を読み直す道が同じ記録になること。
- `appearance.rs`: 写しの読み込みと書き戻し。触らなかった欄を書かないこと、「作り直した」所だけが新しい表になること、作者が足したキーが残ること、`false` と値なしが往復すること。
- `actor_style.rs`: Lua の表の置き場と Rust の値の置き場で、`switch`・`through_bytes` が同じ出力と同じ状態になること。
- `tag.rs`: `concern_of` が `appearance::classify` と同じ単位を `Look` と答えること。ウェイトのタグの早道が正規表現と同じ値を返すこと。
- `talk.rs`: 素通しの変換がテキストをそのまま返し、列の状態を変えないこと。
- `grouping.rs`: アクターが替わる所でまとまりを分けること、アクターの無いトークンの置き方、`clear_spot` で閉じること、続いた台詞をつなぐ条件とつながない条件、継ぎ目のずらし、開いたままのパラレルの区間を閉じること、元の表を書き換えないこと、中のトークンが元の表そのものであること（14.6）。
- `cue_render.rs`: 出すか出さないかの判定、前の値と同じかの判定（`環境音` は順を見ない）、仮の値の更新、11 個の形と名前の無い命令の形、スポットの無いアクターの失敗の表記と警告、ベースウェアでの出し分け、作者の関数へ渡す表と `default`（16.10）。
- `talk.rs`: `talk_to_script` と同じ引数で `convert` を呼んだ結果が、今の `tests/sakura_script/*.rs` の期待と同じであること（今のテストがそのまま確かめる）。`budoux` の無いときの列の送りが `break_lines_impl` と同じ状態になること。
- 7.3・12.6: 並びに数の要素、`talk` の `text` に表、`raw_script` の `text` に数、スポットに真偽値を渡すと Lua のエラーになること。

### Rust のテスト（`tests/`）

- `sakura_build_no_lua_call_test.rs`（18.5・16.3）。
- `tokenizer_reference_test.rs`・`talk_reference_test.rs`（S11 で置く。`talk_reference_test.rs` は外さない）。
- `sakura_look_speed_test.rs`（S12。時間では落とさない）。
- `lua_unittest_runner.rs` の 2 本目（全部の Lua のテストの照合。S25〜S27 の間）。

### Lua のテスト（`lua_unittest_runner.rs`）

- 今ある Lua のテストを、期待を変えずに通す（1.6・17.3）。`_internal` を呼ぶ箇所だけを S25 で消す。
- 移し終えた部分のテスト（変えない）:
  - `tag_test.lua`（新規・S2）: 移す前の `TAG` の `num`・`arg`・`bang` の端の値の出力を特性化する。`TAG.num` の文字列（`"3.0"`・`" 5 "`・`"0x10"` はそのまま、`"abc"` はエラー）を含む。移した後も同じ期待で通す（6.3・6.4）。
  - `shell_contract_test.lua`（新規）:
    - `coroutine.create` の中で 3 つの殻の関数を呼び、`coroutine.resume` が `true` を返すこと（7.1）。
    - `mocks.install()` の後に、`package.loaded` から殻と `sakura_builder` を消して読み直し、`BUILDER.build` が移す前と同じ文字列を返すこと（1.8）。読み直す前に `package.loaded` の `@pasta_sakura_script`・殻・`sakura_builder` の値を控え、終わりに `mocks.reset()` の後で全部戻す（後に走るテストが替え玉を掴まないようにする）。
    - 移す前の `actor_style.lua`（`tests/fixtures/legacy_shell/`）を `dofile` で読み、殻の `STYLE.through` と同じ出力になること（2.5）。
    - UTF-8 でないバイトを含む `raw_script` を組み立てに通し、S2 で Lua の版から取った出力と 1 バイトも違わないこと（1.7）。
  - 殻の戻り値の数: `select("#", APPEARANCE.tag_at(s, i))` が、囲みで 4、ほかで 3 であること（2.4）。
- `builder_differential_test.lua`（S11〜S27）と `shell_contract_test.lua` に足す 5 つ。

### E2E

- `SHIORI.request` を通す今の E2E を、期待を変えずに通す。`tests/common/mod.rs` と `event_handler_test.rs` は素通しの変換を入れるので、E2E は本番と同じ道（Rust の組み立ての中の変換の分かれ目）を通る。

## Performance & Scalability

### 測った内訳

`0b33565e`（3 つの部品を移した時点）で、計測の入力の 1 回の中身を分けて測った。負荷テストの机を取らずに測ったので、ほかの cargo が動いていて、全体は記録の数字より 2 割ほど遅い。割合を見るための数字で、記録や合否には使わない。机を得た数字は S12 から取り直す。

| 中身 | x64 | x86 | 測り方 |
|------|-----|-----|--------|
| 組み立て 1 回の全体 | 208 µs | 280 µs | 計測そのまま |
| Lua の組み立ての計算だけ | 35〜39 µs | 40 µs | Rust の関数 60 個を、録った答えを返す関数に替えた |
| `talk_to_script` 8 回 | 90 µs | 129 µs | 録った引数で呼び直した |
| うちトークナイザ | 43 µs | 63 µs | Rust から直接呼んだ |
| うちウェイトの挿入 | 6 µs | 9 µs | 同上 |
| うち改行（`budoux` なし。列を進めるだけ） | 12 µs | 15 µs | 同上 |
| うちアクターの設定の読み取り（8 回） | 18 µs | 20 µs | アクターあり・なしの差 |
| ほかの `_internal` の 52 回 | 約 80 µs | 約 110 µs | 残り |
| 行き来そのもの（空の呼び出し 60 回） | 13〜17 µs | 20 µs | 空の文字列の `tag_arg` を回した |

読み取れること:

- 行き来そのものは全体の 1 割に満たない。Lua の計算は 2 割弱である。
- 半分近くは `talk_to_script` の中の Rust の計算で、トークナイザだけで全体の 2 割を超える。クラスタごとに `String` を 2 つ作り、`HashSet<String>` を最大 12 回引いている。
- 組み立てを Rust へ移すだけでは、見込みは 1.4 倍ほどにとどまる。2 倍には台詞の変換の中を速くすることが要る。

### 2 倍に届かせる作り（どれも最初から入れる）

1. **行き来を 1 回にする**（S25）。Lua の計算（35〜40 µs）は Rust の計算になり、60 回の行き来と、引数と戻り値の文字列の作り直しが無くなる。
2. **トークナイザ**（S14）。借りたトークン、1 つにまとめた分類の表、入れ物の使い回し。43〜63 µs を 10〜15 µs にする見込み。
3. **ウェイトの挿入と改行**（S15・S16）。渡した `String` に書く。`budoux` の無いアクターでは文字列を読み直さず、トークンから列を進める。
4. **アクターの設定**（S24）。台詞ごとでなく、アクターごとに 1 回読む。18〜20 µs を 2 µs ほどにする見込み。
5. **見た目の記録を Rust の写しで持つ**（S18）。組み立ての間は Lua の表を 1 欄ずつ読み書きせず、触った所だけを 1 度読み、終わりに変えた所だけを書く。
6. **装いの状態を Rust の値で持つ**（S19）。組み立ては装いのための Lua の表を作らない。
7. **出力を読み直さない**（S24）。台詞の変換が覚えた単位だけを `observe`・`through` に渡す。見た目に関わる単位の無い台詞（ふつうの台詞）では、どちらも呼ばない。読み直す所では、ウェイトのタグを正規表現に通さない。
8. **よく引くキーを作り置く**（S18・S24）。`raw_get` のたびに Lua の文字列を作らない。
9. **文字列の写しを減らす**（S24）。Lua の文字列は `as_bytes()` で借りて読む。出力は 1 つの `Vec<u8>` に足し、最後に 1 回だけ Lua の文字列にする。入れ物は組み立てをまたいで使い回す。
10. **殻が呼ぶ Lua の関数を 1 つにする**（S23）。音量とベースウェアは表を渡して Rust が読む。

見込み（机なしで測った時と同じ込み具合での数字。目標は同じ込み具合に直すと x64 で約 101 µs、x86 で約 111 µs）:

| 中身 | x64 | x86 |
|------|-----|-----|
| 表の読み取りと組み立ての計算 | 10 µs | 12 µs |
| 台詞の変換 | 25 µs | 35 µs |
| 見た目の記録・復旧・装い（写しの読み込みと書き戻しを含む） | 10〜20 µs | 15〜30 µs |
| cue の描画 | 3 µs | 4 µs |
| 合計 | 48〜58 µs | 66〜81 µs |

見た目の記録・復旧・装いの数字は測っていない。計測の入力では、見た目に関わる単位のある出力は 27 回のうち数回で、残りは呼ばずに済む、という数え方による見込みである。S12 と S19 の小さな計測で確かめる。

### 途中の確かめ（机が要る。実装者は測らずに止まる）

| 時点 | 測る物 | 知らせる目安 |
|------|--------|--------------|
| S12 の後 | 見た目だけの小さな計測（移し終えた形） | 記録するだけ |
| S16 の後 | 組み立ての計測を x86・x64 で 1 回ずつ | x64 で 135 µs、x86 で 185 µs を大きく超えるなら、続ける前に知らせる |
| S19 の後 | 見た目だけの小さな計測（写しに載せ替えた後） | x86 で 30 µs を超えるなら、S24 の前に知らせる |
| S26 | 組み立ての計測を x86・x64 で 3 回ずつ | 中央の値が x86 90 µs・x64 81 µs 以下（9.6） |

### それでも足りないときの手当て（S26。1 つずつ入れて測る）

- **M1**: クラスタの切り出しに、次の字が結合しない範囲（ASCII の印字できる字・ひらがな・カタカナ・漢字・全角の記号）のときの早道を足す。`tokenizer_reference_test.rs` と `talk_reference_test.rs` で守る。
- **M2**: 復旧（`restore`）の先頭のタグ列の読み取りを、まとまりを読んだ時のトークンの値から行い、Lua の表を読み直さない。
- **M3**: `budoux` のあるアクターの改行も、トークンの並びから行う（文字列の読み直しをやめる）。計測の入力には `budoux` のアクターがいないので合否の数字は変わらないが、本番のゴーストに効く。

どの手当ても出力を変えない。入れるたびに全部のテスト・照合・台詞の写しを通す。M3 まで入れても届かないときは、この spec を完了にせず、足りない分を `research.md` に書いて開発者に決めてもらう（9.8）。

## Migration Strategy

S11 から S28 の順に進める。どの段も 1 回のコミットで閉じ、Lua のテスト・E2E・Rust の単体テスト・clippy を x64 で通してからコミットする（x86 は S16・S19・S25・S26 で通す）。S11 から後のどの段でも、台詞の写し（`talk_reference_test.rs`）と、置いてある間の照合を通す。どの段も `git revert` 1 回で前の段へ戻せる。

| 段 | 内容 | 確かめる物 |
|----|------|-----------|
| S11 | 旧版の写し 3 つ、`legacy_compare.lua`、`builder_differential_test.lua`、台詞の写し（`fixtures/talk_reference/` と `talk_reference_test.rs`）、`tokenizer_reference_test.rs`、`shell_contract_test.lua` の 13.5 の期待の取り置き | この時点では旧版と今の Lua が同じコードなので必ず一致する。作った入力がトークンの種別の全部を通ることを数で確かめる。台詞の写しが数百件あり、今の `talk_to_script` と一致する |
| S12 | 見た目だけの小さな計測（`sakura_look_speed_test.rs`） | debug で通る。**机を求めて止まり**、release の x86・x64 の数字を `research.md` に書く |
| S13 | `talk.rs` の切り出し（`talk_to_script` は `convert` を呼ぶ） | 台詞の写し・`tests/sakura_script/*.rs`・Lua のテスト |
| S14 | トークナイザを速くする | トークナイザの写し・台詞の写し |
| S15 | ウェイトの挿入を、渡した `String` に書く形にする | 台詞の写し |
| S16 | `budoux` の無いときの列の送り | 台詞の写し。x86 でも全部のテストを通す。**机を求めて止まり**、組み立ての計測を 1 回ずつ取って途中の数字として書く |
| S17 | 単位の判定（`shows_of`・`column_move_of`・`concern_of`）を `tag.rs` の 1 か所にし、ウェイトのタグの早道を足す | `conformance_test.rs`（Lua の判定との照合はまだ残す）・台詞の写し |
| S18 | `appearance.rs` の計算を写し（`LookMirror`）に載せ替え、よく引くキーを作り置く。殻の 4 つの関数の引数と戻り値は変えない | `appearance.rs` の照合（表の同一性の並びを足す）・`appearance_test.lua`・`store_appearance_test.lua`・`checkpoint_test.lua`・照合 |
| S19 | 装いの状態の置き場を差し替えられる形にする | `actor_style_test.lua`・`shell_contract_test.lua` の古い版の確かめ。x86 でも全部のテストを通す。**机を求めて止まり**、見た目だけの小さな計測を取り直す |
| S20 | `_internal.talk_passthrough` を足し、`tests/common/mod.rs`・`event_handler_test.rs`・`mocks.lua` の入れ替え先にする | 全部のテスト（期待は変えない） |
| S21 | `grouping.rs` と単体テスト、`act.lua` を `_internal.group` を呼ぶ形にする | `act_grouping_test.lua`・照合（`group`） |
| S22 | `builder_text.rs` と、`_internal` の Lua のテストを写した単体テスト | Rust の単体テスト。Lua のテストはまだ消さない。使われていない関数の警告は、ファイルの頭の `allow(dead_code)` で S24 まで抑える |
| S23 | `cue_render.rs`・`build_env.lua`・`CUE._formats`・`FAILURE._unregistered`、`cue_render.lua` を殻にする | `cue_render_test.lua`・`failure_sites_test.lua`・照合（`cue_render`） |
| S24 | `builder.rs`（`_internal.build`・`speaks`・`last_choice_timeout`）。`act_call_restore_test.lua` の 2 本を写した単体テスト。`sakura_build_no_lua_call_test.rs`（数え方とソースの確かめ）。本番の `sakura_builder.lua` はまだ Lua のまま | `builder_differential_test.lua` が旧版と `_internal.build` を比べて違いが 0。Lua の関数の呼び出しが 0 |
| S25 | `sakura_builder.lua` を殻にする。`_internal` を呼ぶ Lua のテストと `act_call_restore_test.lua` の 2 本を消す。全部の Lua のテストの照合を足す。`conformance_test.rs` の Lua の判定との照合をやめる。`shell_contract_test.lua` に 6 つを足す | 全部のテスト（x86・x64）。照合の違いが 0 |
| S26 | **机を求めて止まり**、計測を x86・x64 で 3 回ずつ取る。届かなければ M1 から順に入れ、入れるたびに机を求めて測り直す | 中央の値が x86 90 µs・x64 81 µs 以下。数字を `research.md` に書く |
| S27 | マニュアル・references・`testing-lint.md`・`references.rs` のコメント | `gen-skill-refs.mjs` の検査 |
| S28 | 照合を外す（`legacy_compare.lua`・`builder_differential_test.lua`・2 本目のテスト・`cue_render.lua` と `act_grouping.lua` の写し）。台詞の写しとトークナイザの写しは残す | 全部のテスト |

- S12・S16・S19 の確かめを早い段に置くのは、2 倍に届く見込みを、組み立てを書く前に数字で確かめるためである。目安を超えたら、続ける前に開発者に知らせる（9.8）。
- S18 を組み立て（S24）の前に置くのは、見た目の記録の載せ替えを、今ある照合のテスト（凍らせた Lua の `appearance.lua` と比べる）だけで確かめられるうちに済ませるためである。
- S24 と S25 を分けるのは、Rust の組み立てを本番につなぐ前に、作った入力の全部で旧版と一致することと、Lua の関数を呼ばないことを確かめるためである。
- `sakura_builder.lua` の頭にあった luacheck の複雑度の注記（`-- luacheck: ignore 561` と、その上の 1 行）は、S25 で関数の本体が消えるので一緒に消える。`.luacheckrc` は変えない。
- `references.rs` のコメントは S27 で直す。同じウェーブの `save-variable-defaults` が `validate/` を触るので、コメント 1 行だけにし、ぶつかったら相手の変更を残してコメントだけ当て直す。

## Open Questions / Risks

設計の検証（`validation-design.md`。判定は NO-GO）の指摘を全部取り込んで直した。開発者の一括承認（2026-12-18）の下で進める。決めたことは次のとおりである。

1. **テストの替え玉を Rust から呼ぶ道は作らない**。テストの準備は Rust の素通しの変換（`_internal.talk_passthrough`）を `talk_to_script` に入れ、殻はその関数との同一性だけを見て、変換を飛ばす印を渡す。期待は変えない（1.6 は、スタブを殻が動くように直すことを期待の変更に当たらないと書いている）。`act_call_restore_test.lua` の 2 本は、同じ入力と期待のまま Rust の単体テストへ移す。Rust が Lua の関数を呼ぶ所は、作者の描画の関数の 1 か所だけになる。
2. **見た目の記録は Rust の写しで持ち、終わりに書き戻す**。装いの状態は Rust の値で持つ。出力は読み直さず、台詞の変換が覚えた単位を渡す。どれも最初から作りに入れる。
3. **台詞の変換の出力をまるごと写して守る**。S11 で写し、全部の段で比べ、S28 の後も残す。台詞の変換を速くする段は 3 つのコミットに分ける。
4. **警告を戻り値で返し、殻が組み立ての後に出す**。Lua のテストは `@pasta_log` を入れ替えて警告の文言を確かめているので、Rust が直接ログへ書くと期待を変えずに通せない。組み立ての途中では呼ばないので 18.2 に当たらない。警告のある組み立て（スポットの無い話者・スポットの無いアクターの cue）でだけ、殻が `warn` を呼ぶ。
5. **作者の関数は `pcall` で呼び、エラーの値を殻が投げ直す**（16.8）。
6. **`pasta/cue.lua` と `pasta/failure.lua` に 1 行ずつ足す**。関数は移さず、Rust が読む表の出口だけを足す。古い版を `scripts/` に置いたゴーストでも、`build_env.lua` が補う。
7. **アクターは `raw_get` で読み、`__index` が表のときだけたどる**。関数の `__index` は呼ばない。
8. **時間を測る段は、机を求めて止まる**。実装者は測らない。
9. **照合は S28 で外す**。台詞の写しは残す。

危険:

- **2 倍の目標（x86）**: 見込みは、見た目の記録・復旧・装いの部分を測らずに置いた数字に頼っている。S12・S16・S19 の確かめで早く分かるようにした。
- **見た目の記録の書き戻し**: 写しは、Lua の版が「作り直す表」と「残す表」を同じに再現しなければならない。規則は移し終えた `appearance.rs` に 1 対 1 で書いてあり、照合に表の同一性の並びを足して守る。照合を外した後（S28）は、`appearance.rs` の照合のテスト（凍らせた `appearance.lua` と比べる）が残る。
- **覚えた単位を渡す道**: 出力を読み直す道と同じ記録になる条件（ト書きをつないでいない・装いを差し込んでいない・素通しでない）を外すと、記録がずれる。条件を外れたら読み直す。作った入力の照合で確かめる。
- **作者が自分の `talk_to_script` を渡した替え玉**: 組み立ての出力に Rust の変換が入り、移す前（作者の関数の出力が入った）と変わる。1.8 は既定の替え玉で守る。`testing-lint.md` に書く。
- **`pairs` の順**: Rust が作る表（つないだ台詞・まとまり・`pending` の値・書き戻しで作り直す表）は、欄を Lua と同じ順で入れる。`pairs` で回したときの順まで同じになるとは限らない。pasta のコードがこれらの表を `pairs` で回して順に頼る所は、調べた範囲では無い。
- **不正な入力の端**: Lua の版がエラーにせずに続ける不正な入力のうち、次は Lua のエラーになる。`talk` の `text` が真偽値で行の改行が差し込まれたとき、`text` や `id` が表のとき（Lua は表の番地を文字列にする）、`newline` の `n` が整数でないとき。どれも pasta のコードからは来ない形である。
- **作者の関数が設定を書き換えたとき**: 作者の描画の関数が音量・ベースウェアの値・`balloon_warning` を書き換えても、その組み立ての残りには効かない（値は組み立ての 1 回で 1 度だけ読む）。
- **話者のトークンの判定が 2 か所**: `act.lua` の `is_speaker_token`（`actor_proxy` 用）と `grouping.rs`。S28 の後は照合が無いので、`grouping.rs` の単体テストに 3 つの形を残す。
- **`Lua::set_hook`**: LuaJIT は JIT で動いているコードから引き金を呼ばない。テストは `jit.off()` を先に実行する。mlua の関数が使えないときは、Lua の `debug.sethook` で同じ数え方をする。
