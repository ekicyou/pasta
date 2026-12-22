# Design Document: scene-anchor-link

## Overview

**Purpose**: 台詞の中に `＠？シーン名`・`＠？シーン名「表示」` と書くと、その語を押せるリンクにする。押すと飛び先のシーンが走り、押さなければ普通のトークとして閉じる。

**Users**: 辞書を書くゴースト作者と、Lua でシーンを書く作者が使う。

**Impact**: 今は構文エラーになる書き方に意味を与える。さくらスクリプトの `\_a` を出す道と、`OnAnchorSelectEx` の既定の受け口を足す。リンクを書かない辞書の出力は変わらない。

### Goals

- リンクの前後で、待ちと自動の改行の位置を、同じ文字を台詞に書いたときと揃える（要件 3.5 の例外を除く）。
- 押した後の動きは、選択肢の部品（`CHOICE_ROUTE.route` と引き継ぎの控え）をそのまま使う。
- 検査・エディタ・マニュアルを同じ記法に追従させる。

### Non-Goals

- 変数の飛び先・飛び先への引数・完全一致・条件とフラグ。
- リンクの色の設定、`On`・`script:` で始まる飛び先の使い方の案内。
- 手書きの `\_a` の前後の改行や待ちの調整。
- 句読点の並びがリンクの境目をまたぐときの待ちの一本化。

## Boundary Commitments

### This Spec Owns

- 台詞の中のリンクの文法（規則 `link`）と、AST の `Action::Link`。
- `act:link` と `ActorProxy:link`、トークンの欄 `link`（まとめる前）・`links`・`link_at`（まとめた後）。
- リンクの字（`\_a[…]…\_a`）の組み立てとエスケープ。
- `OnAnchorSelectEx` の既定の受け口。
- 検査の種類 `link-target-missing`。
- LSP・tmLanguage・マニュアル・文法ステアリング・生成スキルの、リンクの記述。

### Out of Boundary

- 演劇の進行（`pasta/play.lua`・`shiori/event/play.lua`）と控え（`pasta/checkpoint.lua`）。1 行も変えない。
- イベントの割り込みの決まり（`shiori/event/init.lua`）、飛び先の探し方（`choice_route.lua`）、控えの確定（`choice_timeout.lua`）。呼ぶだけで変えない。
- 選択肢行の出力と `！select` の意味。
- 待ちと自動の改行の計算（`wait_inserter.rs`・`line_breaker.rs`・`tokenizer.rs`）。

### Allowed Dependencies

- 依存の向きは今のまま、`pasta_dsl` → `pasta_lua`・`pasta_check`・`pasta_lsp` とする。
- `act.lua` はさくらスクリプトの字を作らない。`\_a` を知るのは `sakura_script/` の Rust だけにする。
- Lua と Rust の往復を増やさない。リンクの字は、今ある `INTERNAL.group` の 1 回の呼び出しの中で作る。
- 新しい依存クレートは足さない。

### Revalidation Triggers

- まとめた台詞のトークンの欄（`links`・`link_at`）の形を変えるとき。読むのは `builder.rs` と `shiori/act.lua` の `choice_tokens` である。
- `CHOICE_ROUTE.route` の引数か、控えの鍵（飛び先の名前）を変えるとき。
- `choice_label` に書ける物を変えるとき。選択肢行とリンクの両方に効く。
- `Action` に種類を足すとき。`partial.rs`・`element_gen.rs`・`transpile_rules.rs`・`visit_action.rs` の網羅の `match` に効く。
- ベースウェアが、クリック待ちの間のリンクのクリックを、[SSP で確かめた動き](#ssp-で確かめた動き)と違う形で届けるとき（areka は確かめていない）。

## Architecture

### Existing Architecture Analysis

- 台詞は `talk` トークンになり、`grouping.rs` が同じ話し手の続いた台詞を 1 つの字につなぐ。文節・行幅・待ちは、つないだ後の字から計算する。
- つなぐときに残る欄は `type`・`actor`・`text`・`seams` だけである（`grouping.rs:103-115`）。
- 演劇の区切り（`play.lua:128-131`）、柱（`pillar.lua:226-233`）、控え（`checkpoint.lua:288-293`）は、トークンの `type` だけを見て台詞を数える。
- 選択肢は、表示を部品の関数で渡し、選ばれた枝へローカル変数と引数を渡す控えを持つ。

リンクを `talk` トークンのまま積むので、上の 3 つのモジュールは変更なしで台詞として数える。

### SSP で確かめた動き

2026-12-22 に、実物の `pasta.dll`（x86）と試作の受け口で確かめた。Requirement 5 の前提は、SSP では全部成り立つ。

| 確かめた物 | 結果 |
| ---------- | ---- |
| `\x` のクリック待ちの間にリンクを押す | `OnAnchorSelectEx` が届く。`\x` は進まず、`OnPlayNext` も届かない |
| 204 を返した後 | `\x` の待ちと ▼ が残る。次のふつうのクリックで `OnPlayNext` が届き、二行目へ進む |
| 飛び先が 1 本を返す | 吹き出しが置き換わり、クリックで飛び先の続きへ進む。前の `OnPlayNext` は届かない |
| 飛び先が `＆再生モード：設定` で、`＞演劇再開` する | 一行目に戻る。出し直した行にもリンクがあり、クリックで二行目へ進む |
| リンクの範囲の頭に改行がある | 範囲の外に出したときと見た目が同じ。空いた行は押せず、字だけが押せる |
| 飛び先の `\]`・`\,` | `]`・`,` に戻って届く |
| 飛び先の `\\` | `\` 2 文字のまま届く。`\q` でも同じ |
| `\_a[OnProbe,引数]` | `OnProbe` が直接届く |
| `\_a[script:…]` | 直接は動かず、ふつうの `OnAnchorSelectEx` として届く |
| リンクの直後の台詞が半角の `[` で始まる（`\_a[散歩,S]お散歩\_a[注]の話。`） | `[注]` が消え、後ろの「の話。」までリンクになる。間に `\_w[0]` を挟むと、`[注]の話。` がふつうの字で出る |
| リンクにカーソルを乗せる | `OnAnchorEnter`（Reference0 が表示、Reference1 が ID）が届く |

`OnAnchorEnter` は `EVENT.no_entry` へ行く。`shiori/event/play.lua` の `INPUT`・`CHOICE` に入っておらず、`PLAY_EVENT.advance` は左クリックとキーだけを見るので、演劇を進めない。作者のシーンが無ければ 204 になり、割り込みも引き継ぎの控えの消去も起きない（読解）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Dic[辞書の台詞] --> Parse[pasta_dsl link 規則]
    Parse --> Gen[element_gen 生成]
    Gen --> Link[act link]
    LuaUser[作者の Lua] --> Link
    Link --> Group[grouping リンクの字と位置]
    Group --> Build[builder 改行と待ち]
    Build --> SSP[ベースウェア]
    Group --> Stage[choice_timeout 引き継ぎの控え]
    SSP --> Handler[OnAnchorSelectEx の受け口]
    Handler --> Route[choice_route 飛び先を探す]
    Stage --> Route
    Route --> Scene[飛び先のシーン]
    Parse --> Check[pasta_check]
    Parse --> Lsp[pasta_lsp]
```

- **採る形**: 台詞の字に `\_a` を含め、引き継ぐ値と開きの位置だけを横に付ける。
- **採らない形**: `\_a` を別のトークンで挟む形は、話し手の切り替えと選択肢の後の改行がリンクの内側に入り、文節も境目で切れる（実行で確かめた。`research.md` 4 章）。専用のトークンの種類は `play.lua` の変更が要り、同じウェーブの約束とぶつかる。
- **新しい部品**: `link.rs` だけを足す。`builder.rs` は 1,000 行を超えているので、字の組み立てを分ける。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
| ----- | ---------------- | --------------- | ----- |
| 文法 | pest（今の版） | 規則 `link` を足す | `choice_label` を共用 |
| ランタイム | mlua・LuaJIT（今の版） | `act:link`・受け口 | 新しい依存なし |
| 出力 | `pasta_lua/src/sakura_script/` | リンクの字・改行の位置 | 位置は今の継ぎ目と同じバイト位置 |
| 検査・エディタ | `pasta_check`・`pasta_lsp`・tmLanguage | 報告と色 | LSP の種類は増やさない |

## File Structure Plan

### 新しいファイル

```text
crates/
├── pasta_dsl/tests/link_parse_test.rs             # 書き方と構文エラー
├── pasta_lsp/tests/link_token_test.rs             # 色と、表示の中の要素
└── pasta_lua/
    ├── src/sakura_script/link.rs                  # リンクの字・登録名を付ける条件・隣の台詞との境目
    └── tests/
        ├── link_e2e_test.rs                       # 辞書の読み込みからクリックまで
        └── lua_specs/link_test.lua                # act:link・まとめた後の欄・組み立ての出力
```

### 変えるファイル

文法と生成:

- `crates/pasta_dsl/src/parser/grammar.pest` — 規則 `link` と、`action` の並びへの追加。
- `crates/pasta_dsl/src/parser/ast/action.rs` — `Action::Link`。
- `crates/pasta_dsl/src/parser/parse_action.rs` — `link` の読み取りと、表示を読む共通の関数 `parse_label`。
- `crates/pasta_dsl/src/parser/parse_scene.rs` — `parse_choice_line` が `parse_label` を呼ぶ。
- `crates/pasta_dsl/src/partial.rs` — `shift_action` が表示の中の位置もずらす。
- `crates/pasta_lua/src/code_gen/element_gen.rs` — リンクの生成と、表示の生成 `label_literal`。
- `crates/pasta_lua/src/code_gen/scope_gen.rs` — `generate_choice` が `label_literal` を呼ぶ。

ランタイム（`crates/pasta_lua/` の下）:

- `pasta_scripts/pasta/act.lua` — `ACT_IMPL.link`、表示の関数を字にする局所関数、`attach_var` の対象。
- `pasta_scripts/pasta/actor.lua` — `PROXY_IMPL.link`。
- `pasta_scripts/pasta/shiori/act.lua` — `choice_tokens` が `links` も集める。
- `pasta_scripts/pasta/shiori/event/choice_select.lua` — `OnAnchorSelectEx` の受け口。
- `src/sakura_script/mod.rs` — `mod link;` と、鍵 `link_at`。
- `src/sakura_script/grouping.rs` — リンクの字を作り、`links`・`link_at` を残す。
- `src/sakura_script/builder_text.rs` — `link_at` を運び、`join_lines` が保留の改行をリンクの前に出す。
- `src/sakura_script/builder.rs` — `link_at` を読んで渡す。選択肢の `On`・`script:` の判定を `link::takes_scope` に替える。
- `tests/lua_specs/init.lua` — `link_test` を一覧に足す。

検査:

- `crates/pasta_check/src/validate/references.rs` — リンクの飛び先を調べる。
- `crates/pasta_check/src/validate/transpile_rules.rs` — 表示の中の要素も調べる。
- `crates/pasta_check/src/validate/report.rs` — `LinkTargetMissing`・重さ・文言。
- `crates/pasta_check/src/validate/builtins.rs` — `ACT_METHODS` に `"link"`（29 → 30）。
- `crates/pasta_check/tests/{validate_parity_test,validate_report_test,validate_scenes_test}.rs` — 実行時との一致・種類の一覧・件数。

エディタ:

- `crates/pasta_lsp/src/analysis/visit_action.rs` — リンクの色。
- `editors/vscode/syntaxes/pasta.tmLanguage.json`・`editors/vscode/src/test/tmGrammar.test.ts` — 規則 `inline-link` とテスト。

文書（書く内容は [マニュアルとステアリング](#マニュアルとステアリング)）:

- `book/src/grammar/{action-line,markers,index,block-structure,call-jump,variables}.md`
- `book/src/lua/{shiori-events,script-api}.md`
- `book/src/debug/validate.md`・`book/src/reference/{runtime-failures,baseware-contract}.md`
- `book/src/internals/{talk-output,transpiler,shiori,internal-modules,execution-model}.md`
- `.claude/skills/pasta-ghost-authoring/references/`・`.claude/skills/pasta-lua-coding/references/`（`node book/tools/gen-skill-refs.mjs` で作り直す）
- `.claude/skills/pasta-ghost-authoring/SKILL.md`（マーカーの表）・`.claude/skills/pasta-lua-coding/SKILL.md`（`act` のメソッドの一覧）— 上の道具は作り直さないので、手で直す
- `.kiro/steering/grammar.md`、完了のときに `.kiro/steering/roadmap.md`

## System Flows

### クリック

```mermaid
sequenceDiagram
    participant S as SSP
    participant H as 受け口
    participant R as CHOICE_ROUTE
    participant D as EVENT.drive
    S->>H: OnAnchorSelectEx 表示 飛び先 登録名
    H->>H: 作者の同名シーンがあれば返す
    H->>R: 飛び先と登録名と主語
    R->>R: 引き継ぐ値を名前で引く
    R-->>H: シーンのコルーチンか nil
    alt 見つかった
        H-->>D: 走らせる
        D-->>S: 200 飛び先の出力
    else 名前に合うシーンが無い
        H-->>S: 204
        S->>S: 続けて OnAnchorSelect を送る
    else 条件漏れ
        R-->>S: 失敗の表記
    end
```

- 204 のとき、引き継ぎの控えと時間切れの飛び先を消さない。`choice_timeout.lua` の `CHOICE_SELECT` に `OnAnchorSelectEx` を足さないことで成り立つ。
- 演劇の間の動きは、`EVENT.drive` の今の決まりに任せる。リンクのための分岐は足さない。

## Requirements Traceability

| Requirement | Summary | Components |
| ----------- | ------- | ---------- |
| 1.1, 1.2, 1.8 | 台詞のどこでも、全角と半角のどちらでも、いくつでも | 文法 |
| 1.3, 1.4, 1.5 | 名前の最長・空白・表示の終わり | 文法 |
| 1.6, 1.7 | 空白の後の `「`・空の `「」`・閉じ無し | 文法（`choice_label` に合わないときの枝） |
| 1.9, 1.10, 1.11 | 識別子でない・行頭・`＠＠？` | 文法（今の規則のまま） |
| 2.1, 2.2 | 表示の省略と指定 | コード生成、`act:link` |
| 2.3 | 表示に書ける物・`」` の構文エラー | 文法の `parse_label`、コード生成の `label_literal` |
| 2.4 | 表示の中のタグは文字 | `link.rs` の `wrap` |
| 2.5 | 値の無い変数の表記 | `act:link`（`shown_text`） |
| 3.1, 3.2, 3.3 | `\_a` の形・登録名・エスケープ（`\` は例外あり） | `link.rs`、まとめ |
| 3.4 | 選択肢待ちにしない | `act:link`（`choice` トークンを積まない） |
| 3.5, 3.6, 3.7 | 待ち・行幅・文節 | まとめ（1 つの字につなぐ） |
| 3.8 | 改行をリンクの前に出す | 改行の位置 |
| 3.9 | 台詞として数える | `act:link`（`type = "talk"`） |
| 4.1, 4.2, 4.3 | 飛び先・作者のシーン・作者のハンドラ | 受け口 |
| 4.4, 4.5, 4.9 | 無いとき・条件漏れ・手書き | 受け口（`CHOICE_ROUTE.route`） |
| 4.6, 4.7, 4.8 | 引き継ぎ | 引き継ぎの控え |
| 5.1, 5.2, 5.3, 5.4, 5.5, 5.6 | 演劇・割り込み・既読スキップ | 受け口（`EVENT.drive` は変えない） |
| 6.1, 6.2, 6.3 | Lua の口 | `act:link` |
| 7.1, 7.2, 7.3, 7.4, 7.5 | 飛び先の検査 | 検査 |
| 7.6 | 表示の中の検査 | 検査（`transpile_rules.rs`） |
| 8.1, 8.2 | VSCode の色と終わり | tmLanguage |
| 8.3 | LSP の色 | LSP |
| 8.4, 8.5 | 表示の中の色・今の色を保つ | LSP、tmLanguage |
| 8.6 | マニュアルの色 | tmLanguage（`book/tools/highlight/` が同じ文法を読む） |
| 9.1, 9.2, 9.3, 9.4, 9.5, 9.6 | 文書 | マニュアルとステアリング |
| 10.1 | 今の出力を保つ | まとめ、改行の位置（リンクの無いときの不変条件） |
| 10.2, 10.3, 10.4 | テスト | Testing Strategy |
| 10.5 | 実機 | 実装の後の実機の確かめ |
| 10.6 | 申し送り | マニュアルとステアリング |

## Components and Interfaces

| Component | Layer | Intent | Req |
| --------- | ----- | ------ | --- |
| 文法 | `pasta_dsl` | リンクを読み、`Action::Link` にする | 1, 2.3 |
| コード生成 | `pasta_lua/code_gen` | `:link(…)` の 1 行を出す | 2.1–2.3 |
| `act:link` | Lua | リンクの台詞を積む | 2, 3.4, 3.9, 6 |
| まとめと `link.rs` | Rust | 字を作り、位置と値を残す | 2.4, 3.1–3.7, 10.1 |
| 改行の位置 | Rust | `line_newlines` の改行をリンクの前に出す | 3.8, 10.1 |
| 引き継ぎの控え | Lua | リンクの値を選択肢と同じ控えに入れる | 4.6–4.8 |
| 受け口 | Lua | クリックで飛び先を走らせる | 4, 5 |
| 検査 | `pasta_check` | 飛び先の無いリンクを報告する | 7 |
| LSP | `pasta_lsp` | リンクに色を付ける | 8.3–8.5 |
| tmLanguage | VSCode | リンクに色を付ける | 8.1, 8.2, 8.4–8.6 |
| マニュアルとステアリング | 文書 | 記法と動きを載せる | 9, 10.6 |

### pasta_dsl

#### 文法

```pest
action = _{ at_escape | dollar_escape | sakura_escape | link | fn_call | word_ref | word_ref_dynamic | var_ref | sakura_script | talk }
link   = { word_marker ~ question_marker ~ id ~ ( choice_label | s ) }
```

- `choice_label` に合わないときは `s` の枝へ進む。1.6 と 1.7 は、この選び方だけで満たす。
- 行頭の `＠？` は、行の規則が先に `choice_line` を選ぶので選択肢行のままになる。

```rust
/// 台詞の中のリンク（`＠？飛び先「表示」`）。表示を書かなければ `label` は空
Link { target: String, label: Vec<Action>, span: Span },
```

- `choice_label` は 1 つ以上の要素を持つので、空の `label` は「表示を書いていない」だけを表す。
- 共通の関数は `parse_label(pair, filename, noun) -> Result<Vec<Action>, ParseError>` とする。`」` を含む字を構文エラーにして、`parse_actions` を呼ぶ。`noun` は文言の頭（`選択肢`・`リンク`）だけに使う。選択肢行の文言は今と同じにする。
- `span` は、今の単語参照と同じく、区切りの空白まで含む。

### pasta_lua: 生成

#### コード生成

| 書いた台詞 | 出す Lua |
| ---------- | -------- |
| `＠？散歩` | `act:actor_proxy("ぱすた"):link("散歩")` |
| `＠？散歩「お散歩」` | `act:actor_proxy("ぱすた"):link("散歩", "お散歩")` |
| `＠？散歩「＄場所　へ」` | `act:actor_proxy("ぱすた"):link("散歩", function() return { { var.場所, "場所" }, { "へ" } } end)` |

3 行目の変数の書き方は概形である。部品の中身は `shown_value_args` が今出す字と同じにする。

- `label_literal(&self, items: &[Action], receiver: &str)` を `element_gen.rs` に置き、`generate_choice` の表示の部分を移す。全部が字なら文字列、そうでなければ部品の関数にする。
- `shown_value_args` の `match` には `Action::Link` の枝を足し、`Ok(None)` を返す。リンクは `generate_action` が先に分けるので、ここへは来ない。
- 1 つのリンクは 1 行の Lua にする。行の対応表（`record_span_since`）は今の要素と同じに記録する。
- `receiver` は、選択肢では今の `"act"`、リンクではその行の話し手にする。**仮定**: リンクは台詞の一部なので、表示の中の `＠単語` は、前後の台詞と同じくアクター辞書から探す。

### pasta_lua: Lua ランタイム

#### act:link

```lua
--- リンクの台詞を積む（押すと飛び先のシーンが走る）
--- @param self Act
--- @param actor Actor
--- @param target string 飛び先の名前
--- @param display string|function|nil 表示（nil なら飛び先の名前。関数は生成だけが渡す）
--- @return Act self
function ACT_IMPL.link(self, actor, target, display)
```

- 積むトークンは次のとおり。`text` は表示の生の字で、タグもエスケープも含まない。

```lua
{ type = "talk", actor = actor, text = 表示, seams = take_seam(self),
  link = { target = target, scope = 出したグローバルシーンの登録名 | nil, args = self._args } }
```

- 表示が関数でなければ `shown_text` を通す。数・表・`nil` でない値の扱いは `act:talk` と同じになる。
- 表示の関数を字にする処理は、`ACT_IMPL.choice` の中から局所関数へ取り出して共用する。失敗の表記は `shown_text` が今のとおり出す。
- 表示が空の字になったときは、何も積まない。押せる字の無いアンカーを出さず、行の頭の印は次の台詞へ残す。`talk(nil)` と同じ扱いである（**仮定**）。
- `PROXY_IMPL.link(self, target, display)` は、`self.act:link(self.actor, target, display)` を呼ぶだけにする。
- `act` のメソッドなので `＞link` でも届く。作者のグローバルシーンに `link` という名前があると、Call はメソッドを先に見つける。`line`・`cue` と同じ性質で、検査の `scene-shadowed-by-builtin` が報告する。申し送りに 1 行書く。

#### 引き継ぎの控え

- `attach_var` は、`choice`・`choice_timeout` のトークンと同じローカル変数の写しを、`token.link` にも付ける。
- `choice_tokens` は、トークンを頭から 1 回だけ見て、`choice` のトークンと台詞の `links` の要素を、出てきた順に 1 つの並びへ入れる。要素は `target`・`var`・`args` を持つので、`carry_of` を変えずに読める。
- 値はトークンに付いて回る。演劇の出し直しと演劇再開でも残り、中断のシーンに差し替わったときは一緒に外れる。
- 同じ名前の選択肢とリンクが 1 本にあると、後の物の値になる（要件 4.7）。

#### 受け口

- `choice_select.lua` の今の関数を、イベント名を受け取って受け口を返す局所関数にする。`REG.OnChoiceSelectEx` と `REG.OnAnchorSelectEx` の両方を、`REG.X = REG.X or …` の形で登録する。
- Reference の並びは 2 つのイベントで同じ（表示・ID・登録名）なので、添字の定数を共用する。
- 失敗の表記の主語は、渡したイベント名から `OnAnchorSelectEx ＞飛び先` になる。
- 新しいファイルにしない。中身が同じで、`shiori/event/init.lua` の読み込みの並びも変えずに済むためである。

### pasta_lua: Rust の組み立て

#### まとめと link.rs

```rust
/// 登録名を付ける飛び先か（`On`・`script:` で始まる物には付けない）
pub(crate) fn takes_scope(target: &[u8]) -> bool;
/// `\_a[飛び先,登録名]表示\_a`
pub(crate) fn wrap(target: &[u8], scope: Option<&[u8]>, display: &[u8]) -> Vec<u8>;
/// リンクと隣の台詞の境目に挟む字（要らなければ空）
/// `after_link` は、最後に出した空でない台詞がリンクだったか
pub(crate) fn glue(before: &[u8], after: &[u8], after_link: bool, after_is_link: bool) -> &'static [u8];
```

`wrap` のエスケープ:

| 部分 | 規則 |
| ---- | ---- |
| 飛び先・登録名 | `escape_choice`（`\`・`]`・`,` の前に `\`）。選択肢と同じ |
| 表示 | `\` だけを `\\` にする。`%`・`]`・`,` はそのまま出す |

- **3.3 の例外**: 飛び先に `\` があると、タグは壊れないが、SSP は `\\` を 2 文字のまま返すので、元の名前に戻らない。選択肢（`\q`）も同じである。DSL の名前に `\` は書けないので、起きるのは Lua の `act:link` に `\` を含む名前を渡したときだけになる。
- `script:` で始まる飛び先は、SSP では直接動かず、`OnAnchorSelectEx` として届く。DSL の名前に `:` は書けないので、3.2 と 7.3 の決まりに辞書への影響は無い。判定は選択肢と共用したままにする。

`glue` が挟む字:

| 場面 | 挟む字 | 理由 |
| ---- | ------ | ---- |
| リンクの直後の台詞が半角の `[` で始まる（`＠？散歩「お散歩」[注]`） | `\_w[0]` | 閉じの `\_a` と `[注]` がつながり、新しいアンカーの開きとして読まれるのを防ぐ |
| リンクの直前の台詞が、単位にならない `\` で終わる | `\` | `Out::put` が選択肢の前で行う守りと同じ |

`\_w[0]` の守りは、SSP の実機でも期待どおりに見えた（[SSP で確かめた動き](#ssp-で確かめた動き)）。

「最後の台詞がリンクか」の印は、`Pending` でなく `Group` に置き、空でない台詞をつなぐか始めたときだけ書き換える。隣り合う台詞だけを見ると、次の 2 つで `\_a[注]` が出るためである。余分な `\_w[0]` が出る場面はあるが、待ちは 0 なので害は無い。

- 間に空の台詞が挟まる（`＠？散歩「お散歩」＄空[注]` で `＄空` が空文字列）。
- 間に、何も出さないト書きが挟まる（SSP での areka 専用の命令など）。`builder.rs` が、分かれた台詞を後でつなぎ直す。

`grouping.rs` の変更:

- `Pending` に `links: Vec<Table>`・`link_at: Vec<usize>` を、`Group` に最後の台詞がリンクかの印を足す。
- 台詞を読むときに `link` 欄があれば、`text` を `wrap` した字に替える。
- つなぐ順は、`close_parallel` → `glue` → 継ぎ目の位置 → リンクの位置 → 字、とする。位置は、挟んだ字を含む長さから数える。
- `into_table` は、リンクがあるときだけ `links` と `link_at` を入れる。

**不変条件**: `link_at[i]` は、`links[i]` の `\_a[` の `\` を指す 1 始まりのバイト位置である。リンクの無い台詞には、どちらの欄も無い。

#### 改行の位置

- `link_at` を `Inner` → `LineToken` → `TextPiece` と渡す。`join_talk`（ト書きを挟んだつなぎ）は、継ぎ目と同じ式で位置をずらす。読み取りは `seams_of` を使う。
- `join_lines` は、`link_at` の位置から始まる単位を見える字として `step_unit` に渡す。保留の改行は、その単位の前に出る。
- `find_line_ends`・`walk_text`・`text_parts` は変えない。行末は、リンクの中の最後の見える字のままになる。
- 話し手の切り替えの後と選択肢の後の改行は、トークンの前に出る今の処理のままで、リンクの前になる。
- 手書きの `\_a` は `link_at` に入らないので、今の位置のままになる。
- **制限**: パラレルの印を含む台詞を区切りの間に出すと、`FRAME.strip_parallel` が字を縮め、`link_at` の位置がずれる。`seams` に今ある制限と同じで、この spec では直さない。

**3.8 を緩めたときに減る物**（設計ディスカッションの議題）: SSP では、`line_newlines` の改行がリンクの内側にあっても、見た目も押せる範囲も変わらない。3.8 から `line_newlines` を外せば、`link_at` の欄ごと要らなくなり、次の変更が消える。引き継ぎの `links` と `link.rs` は残る。

| ファイル | 消える変更（行は今のコード） |
| -------- | ---------------------------- |
| `builder_text.rs` | 全部。`TextPiece`（9-13）・`LineToken`（268-287）・`Joined::Talk`（293-299）・`join_talk`（310-339）・`join_lines`（563-565）と、テストの組み立て |
| `builder.rs` | `Inner`（334-348）・`jlines`（841-851）・`TextPiece` の 2 か所（861-865・1122-1126）・`read_inners`（958-992）。残るのは `takes_scope` への置き換え（1070-1080）だけ |
| `mod.rs` | 鍵 `link_at` |
| `grouping.rs` | `link_at` を持つ欄と、位置を足す行 |

試作では、製品コードで 25〜30 行ほどになる。`strip_parallel` の制限も無くなる。areka での見え方は確かめていない。

### pasta_check

#### 検査

- `references.rs`: アクション行と継続行の `Action::Link` ごとに、`not_scene_choice` を除き、選択肢と同じ `local_candidates` → `global_candidates` で探す。無ければ `LinkTargetMissing` を出す。3 か所目になるこの組は、局所の関数にまとめる。
- 位置は `Action::Link` の `span` の始まり（`＠` の列）をそのまま使う。字下げの補正は要らない。
- 種類は `ChoiceTargetMissing` の隣に置き、重さは注意にする。省く条件（7.4）は、`references` 全体にかかる今の判定（`validate/mod.rs:133-135`）に乗る。
- 文言: `リンクの飛び先「{target}」が辞書のシーンにありません（Lua で定義・振り分けていれば問題ありません）`
- `transpile_rules.rs`: 台詞の行を調べるときに、`Action::Link` を表示の要素に開いてから `action_error_span` に渡す。

### エディタ

#### LSP

- `visit_action` に `Action::Link` の枝を足す。リンクの範囲のうち、表示の中の字でない要素（変数・単語・関数・`＠＠`・`＄＄`）を今の種類で塗り、残り（印・飛び先・`「」`・表示の字）を `CALL` で塗る。範囲は重ねない。
- `CALL` は、Call と同じ「シーンへ飛ぶ物」の種類である。台詞とも単語参照とも違うので、新しい種類を足さずに 8.3 を満たす（**仮定**）。

#### tmLanguage

- 規則 `inline-link` を、`inline` の `inline-escape` の直後に置く。形は次のとおり。

```text
([＠@][？?])(識別子)(「[^」]+」)?
```

- 識別子の字の範囲と、表示の中の規則は、今の `choice` と同じ物を使う。スコープ名も同じにする（印 `keyword.other.marker.pasta`・飛び先 `keyword.control.pasta`・表示 `string.quoted.other.pasta`）。
- 表示は 1 文字以上に限る。空の `「」` と閉じの無い `「` は、台詞の色になる（8.2）。
- スコープ名が同じなので、`book/tools/highlight/scope-map.mjs` は変えない（8.6）。

### 文書

#### マニュアルとステアリング

| ファイル | 書く内容 | Req |
| -------- | -------- | --- |
| `grammar/action-line.md` | リンクの節（書き方・表示に書ける物・名前の終わり・押したときの動き・選択肢行との使い分け）、インライン要素の一覧、読み取りの順 | 9.1, 9.2 |
| `grammar/markers.md` | マーカー一覧の `＠？` の行に、台詞の中の用途を足す | 9.2 |
| `grammar/index.md` | 台詞に埋め込める物の説明 | 9.2 |
| `grammar/block-structure.md` | 選択肢行からリンクの節への案内 | 9.1 |
| `grammar/call-jump.md`・`grammar/variables.md` | 条件漏れの表、ローカル変数の引き継ぎ | 9.4 |
| `lua/shiori-events.md` | `OnAnchorSelectEx` の節、既定ハンドラの一覧（行数の記述も直す）、主要イベントの表 | 9.3 |
| `lua/script-api.md` | `link(actor, target, display)` とプロキシの `link` | 9.4 |
| `debug/validate.md` | `link-target-missing` の意味と直し方 | 9.4 |
| `reference/runtime-failures.md` | 条件漏れの表記の主語 | 9.4 |
| `reference/baseware-contract.md` | 待ちの間の `\_a` のクリックが届くことと、204 の後も待ちが続くことを、ベースウェアに求める前提として書く。書く前に areka のセッションへ聞く | 9.4 |
| `internals/*.md` | トークンの欄、`link.rs`、受け口、生成する Lua | 9.4 |
| `.kiro/steering/grammar.md` | 早見表と、トークンの表 | 9.5 |
| `.kiro/steering/roadmap.md` | 完了のとき、申し送りに記法・手書きの `\_a[ID]` の動き・`＞link` の 3 つを足す | 10.6 |

`grammar/call-jump.md` は、同じウェーブの `checkpoint-absent-actor-look` も直す。この spec は条件漏れの表だけを触る。

章を直した後に `node book/tools/gen-skill-refs.mjs` を走らせ、`--check` で一致を確かめる（9.6）。

## Data Models

トークンの欄だけが増える。保存データと `pasta.toml` は変わらない。

| 欄 | 持つトークン | 型 | 書く所 | 読む所 |
| -- | ------------ | -- | ------ | ------ |
| `link` | まとめる前の `talk` | `{ target, scope?, args?, var? }` | `act:link`・`attach_var` | `grouping.rs` |
| `links` | まとめた後の `talk` | `link` の表の並び | `grouping.rs` | `choice_tokens` |
| `link_at` | まとめた後の `talk` | 1 始まりのバイト位置の並び | `grouping.rs` | `builder.rs` |

## Error Handling

| 場面 | 応答 |
| ---- | ---- |
| `＠？` の後ろが識別子でない | 今の構文エラー（位置つき） |
| 表示の字に `」` が入る | 構文エラー。選択肢行と同じ文で、頭だけ「リンクの表示の字の中に」にする |
| 表示の変数に値が無い・表である | 今の失敗の表記と警告を出し、残りの字でリンクを出す |
| 飛び先のシーンが無い | 204。控えと待っている 1 本を残す |
| 条件を満たす候補が無い | `【条件に合うシーンが無い：OnAnchorSelectEx ＞飛び先】` を出して止める |
| 辞書に飛び先が無い（検査） | 注意 `link-target-missing`。終了の状態は変えない |

## Testing Strategy

### 単体テスト

- **文法**（`link_parse_test.rs`）: 1.1〜1.11 の書き方ごとに、要素の並びと位置を確かめる。`＠？五月晴れだね。`・`＠？続き「」後`・`＠？続き「閉じない`・`＠＠？続き` と、`」` の構文エラーを含める。前の行がエラーのときの位置のずれ（`partial.rs`）も見る。
- **`link.rs`**: 区切りの字を含む飛び先・登録名・表示、`On`・`script:`、`glue` の 2 つの場面。`[` の守りは、間に空の台詞が挟まる場面と、何も出さないト書きが挟まる場面も見る。
- **まとめと組み立て**（`link_test.lua`）: 同じ文字の台詞とリンクを並べ、`\_a` を除いた出力が一致することを、話し手の切り替え・選択肢の後・`line_newlines`・budoux・行末の待ちで確かめる。3.5 の例外は、増える待ちを期待に書く。手書きの `\_a` の改行の位置が今のままであることも確かめる。
- **`act:link`**（`link_test.lua`）: 表示の省略、値の無い変数、空の表示、シーンの外（登録名なし）、行の頭の印。
- **LSP**（`link_token_test.rs`）と **tmLanguage**（`tmGrammar.test.ts`）: 印・飛び先・表示・表示の中の変数・リンクの後の台詞。選択肢行・単語参照・`＠＠` の今の期待は変えない。

### 端から端のテスト

`link_e2e_test.rs`。`PastaLoader` で読んだ辞書に要求を渡す。

- 辞書の `＠？` → `\_a[…]` の出力 → `OnAnchorSelectEx` → 飛び先の出力（ローカルとグローバル）。引き継いだローカル変数と引数も見る。
- 204 の後に、同じリンクと時間切れの飛び先が前と同じに動く。条件漏れの表記。`＊OnAnchorSelectEx` の優先。作者のハンドラの優先。Reference2 の無いクリック。
- 演劇: 飛び先なし・何も出さない飛び先・1 本を返す飛び先・設定の飛び先から演劇再開・既読スキップモード・`＊チェイントーク中断`。クリックを待つ間の `OnAnchorEnter` が、待ちも控えも変えないことも見る。
- トークの走り方で、`＞チェイントーク` の続きが待っているときの割り込み。

### 検査と実行時の一致

`validate_parity_test.rs` に、`choice_and_timeout_targets_match_runtime` と同じ表でリンクの行を足す。報告の有無と、`CHOICE_ROUTE.route` の結果を比べる。1 行に飛び先の無いリンクが 2 つあるときの件数と列は、`references.rs` のテストで見る。

### 既存の出力

- 今のテストの期待は、`ACT_METHODS` の件数と `FindingKind` の一覧のほかは変えない。`builder.rs` と `line_breaker.rs` にある乱数の比べ合わせも通す。
- x86 と x64 の両方で同じテストを走らせる。位置は `usize` のバイト位置で、幅による分岐は無い。

### 実装の後の実機の確かめ

設計の前提は、試作で確かめた（[SSP で確かめた動き](#ssp-で確かめた動き)）。実装の後に、本物の辞書で次を見る（10.5）。

1. リンクが文の中に続けて表示され、押すと飛び先が走る。飛び先が無いときは、トークがそのまま続く。
2. 演劇のクリックを待つ間に押したとき、Requirement 5 のとおりに動く。
3. 自動の改行がリンクの途中に入ったとき、続きの行の字も押せる。

## Performance & Scalability

台詞 1 つにつき、まとめで表の欄を 1 つ、組み立てでまとめた台詞の欄を 1 つ、余分に引く。リンクが無ければ字の写しは増えない。Lua と Rust の往復は増えないので、`sakura_build_no_lua_call_test.rs` の期待は変えない。
