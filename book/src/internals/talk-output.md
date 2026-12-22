# トーク出力とアピアランス

> 【考え中】ゴーストの台詞は、どんな工房を通って、ウェイトや改行の効いたさくらスクリプトに仕立て上がるのかしら――組立、後処理、そして表情と着せ替えまで、舞台衣装の裏側をご覧に入れますわ。

> 【アンソニー】採寸から仮縫いまで、お嬢様おひとりで針をお持ちになるのでございますか。

> 【驚き】わたくしひとりで、ですって？ 針を持つのは、Lua と Rust の二人がかりですわよ！

---

この章では、ACT に積まれたトークからさくらスクリプトを組み立てる出力処理と、サーフェス・着せ替えの観測と復旧（アピアランス）を扱う。ウェイトの長さ・自動改行の幅・外見の復旧規則など、利用者から見た振る舞いは [@pasta_sakura_script](../lua/modules/pasta-sakura-script.md)・[pasta.toml リファレンス](../reference/pasta-toml.md)・[アクター辞書](../grammar/actor-dictionary.md#同一スポット共有時の外見の復旧) が正である。

## 目的と責務

トーク出力は、シーンの実行中に ACT が積んだトークンの列を、ベースウェアへ返す 1 本のさくらスクリプト文字列にする。

この章が責務を持つのは次の事項である。

- ACT の `build` が行う前処理: トークンをアクターの切り替わりで束ねるグループ化と、連続する発言の結合（Rust）
- 組立（Rust の `builder/`）: トークンの種類ごとの出力、スポットの解決と `\p[N]` の出力、段落区切りの改行、選択肢の前後の行の区切り、終端の `\e`。Lua の `pasta.shiori.sakura_builder` はこれを呼ぶ殻である
- `@pasta_sakura_script` の後処理（Rust）: さくらスクリプトの単位（タグ・エスケープ・囲み）と文字を分けるトークナイザ、ウェイトの挿入、budoux による改行
- アピアランス（Rust の `appearance/`）: 出力した文字列からサーフェス変更・着せ替え・スコープ切替を観測して記録し、アクターの切り替え時に外見を復旧するタグを出力する仕組み
- 装いの出し入れ（Rust の `actor_style.rs`）: `pasta.toml` の `[actor."名前"]` の `font`（装い）のタグ列を、話者の切り替えと `\c`・`\x` の後に出力し、`\f[default]` で既定の表示へ戻す仕組み

次の事項は他の章が権威を持ち、この章では再記述しない。

- `build` がいつ呼ばれ、その戻り値がどう応答になるか（`act:yield()`・シーン終了時の `build`・再開のループ）は [ランタイム実行モデル](execution-model.md#イベントからシーンへ) で扱う。
- `@pasta_sakura_script` を VM に登録する処理は [SHIORI 層](shiori.md#pasta_sakura_script-の登録) で扱う。
- ACT のメソッドとフィールドの個々の仕様は [Lua ランタイム内部モジュール](internal-modules.md#act-の内部) で扱う。シーン関数がどの ACT のメソッドを呼ぶかは [トランスパイラ](transpiler.md#生成される-lua-コードの形) で扱う。
- `font` の検査とタグ列への置き換えは [ローダ自己展開とモジュール解決](loader.md#設定読込) で扱う。

利用者から見た規則は、次の利用者向け章が正である。

| 事項 | 正とする章 |
| ---- | ---------- |
| 文字の分類・ウェイトの値・budoux の幅の指定方法 | [@pasta_sakura_script](../lua/modules/pasta-sakura-script.md)・[pasta.toml リファレンス](../reference/pasta-toml.md#talkトーク表示制御) |
| 改行量（段落区切り・選択肢の前・選択肢の後） | [spot_newlines](../reference/pasta-toml.md#spot_newlines)・[choice_newlines](../reference/pasta-toml.md#choice_newlines)・[after_choice_newlines](../reference/pasta-toml.md#after_choice_newlines) |
| budoux の数え方 | [budoux](../reference/pasta-toml.md#budoux) |
| スポットの決まり方 | [バルーン連携](../grammar/actor-dictionary.md#バルーン連携) |
| 外見の復旧の規則と記録できない指定 | [同一スポット共有時の外見の復旧](../grammar/actor-dictionary.md#同一スポット共有時の外見の復旧) |
| 装いの書き方と出し入れ | [装い（font）](../reference/pasta-toml.md#装いfont)・[1 つのスポットを複数のアクターで共有する](../grammar/actor-dictionary.md#1-つのスポットを複数のアクターで共有する) |

## 構成要素

### 全体の経路

```text
シーン関数
  act:actor_proxy("アクター"):talk(…) / :sakura_script(…)、act:surface(…) / :wait(…) / :set_spot(…) …
    │  フラットなトークンの列（act.token）
    ▼
pasta.shiori.act  SHIORI_ACT_IMPL.build
    │  ACT_IMPL.build（pasta.act）
    │    _internal.group（Rust・grouping.rs） … アクターの切り替わりで type = "actor" のグループに束ね、グループ内の連続する talk を 1 つに結合する
    │  グループ化トークンの列
    ▼
pasta.shiori.sakura_builder（殻）  BUILDER.build(グループ化トークン, { spot_newlines, choice_newlines, after_choice_newlines, line_newlines }, STORE.actor_spots, STORE.appearance)
    │  pasta.shiori.build_env が値を集め、_internal.build を 1 回呼ぶ
    ▼
Rust（builder/）
    │  アクターの切り替え: \p[spot] → 外見の復旧タグ（appearance/restore.rs） → 装いの出し入れ（actor_style.rs）
    │  グループごとに、内側のトークンの行末を求める（find_line_ends）
    │  talk / sakura_script: 継ぎ目に行の改行を差し込んで行末を写し（join_lines）、台詞の変換（talk.rs）にアクター・テキスト・スポットの行の状態・行末を渡す
    │                          └ トークナイザ → ウェイト挿入（行末の待ちを含む） → budoux 改行（行の状態を読み書きする）
    │  cue: タグの文字列にする（cue_render.rs）
    │  その他のトークン: 種類ごとのタグ
    │  内側の各片を装いの出し直し（\c・\x の後）に通し、見た目の観測に渡す
    ▼
さくらスクリプト文字列（末尾は \e）。警告とエラーは殻がログと例外にする
```

### Lua 側（殻と前処理）

| モジュール（ファイル） | 役割 |
| ---------------------- | ---- |
| `pasta.act`（`crates/pasta_lua/pasta_scripts/pasta/act.lua`） | トークンの蓄積（`talk`・`link`・`sakura_script`・`raw_script`・`surface`・`wait`・`newline`・`clear`・`choice`・`choice_timeout`・`set_spot`・`clear_spot`・`cue`）と、`build` の前処理（グループ化は `_internal.group`） |
| `pasta.actor`（`crates/pasta_lua/pasta_scripts/pasta/actor.lua`） | アクタープロキシ。`act:actor_proxy("アクター")` などで得たプロキシの `:talk(…)`・`:link(…)`・`:sakura_script(…)` を、アクターを添えた ACT の `talk`・`link`・`sakura_script` に委ねる |
| `pasta.shiori.act`（`crates/pasta_lua/pasta_scripts/pasta/shiori/act.lua`） | `pasta.act` を継承し、`build` を「`ACT_IMPL.build` でグループ化トークンを得て `BUILDER.build` に渡す」処理に差し替える。`spot_newlines`・`choice_newlines`・`after_choice_newlines`・`line_newlines` は `[ghost]` から読む。渡す前に `BUILDER.speaks` で台詞の有無を見て act の欄 `_spoke` を立て、チェイントークの割り込みでは中断のシーンのグループ化トークンと差し替える（[ランタイム実行モデル](execution-model.md#台詞の印と中断のシーン)） |
| `pasta.shiori.sakura_builder`（`crates/pasta_lua/pasta_scripts/pasta/shiori/sakura_builder.lua`） | 組立の殻。`BUILDER.build` は `pasta.shiori.build_env` で値を集めて `_internal.build` を 1 回呼び、`BUILDER.speaks`（字のある `talk` か `choice` があるか）と `BUILDER.last_choice_timeout` は `_internal` の関数をそのまま持つ。計算は持たない |
| `pasta.shiori.appearance`（`crates/pasta_lua/pasta_scripts/pasta/shiori/appearance.lua`） | 外見状態の殻。`APPEARANCE.new`・`observe`・`restore`・`write_all`・`tag_at` を `_internal` に渡す。状態を持たず、`STORE` を `require` しない |
| `pasta.shiori.actor_style`（`crates/pasta_lua/pasta_scripts/pasta/shiori/actor_style.lua`） | 装いの殻。`STYLE.new`・`switch`・`through` を `_internal` に渡す。状態を持たず、`STORE` を `require` しない |
| `pasta.shiori.tag`（`crates/pasta_lua/pasta_scripts/pasta/shiori/tag.lua`） | タグの殻。`TAG.arg`・`TAG.num`・`TAG.bang` を `_internal` に渡す |
| `pasta.shiori.cue_render`（`crates/pasta_lua/pasta_scripts/pasta/shiori/cue_render.lua`） | cue の描画の殻。`CUE_RENDER.new`・`render` を `_internal` に渡す |
| `pasta.shiori.build_env`（`crates/pasta_lua/pasta_scripts/pasta/shiori/build_env.lua`） | 組立の前に、cue の状態・保存の値・ベースウェアの判定・失敗表記の設定と未登録アクターの印・cue の書式の関数・`talk_to_script` が入れ替えられているかを 1 つの表に集めて Rust に渡す。組立の後に、Rust が返した警告をログに出し、作者の関数が投げた値を投げ直す |
| `pasta.pillar`（`crates/pasta_lua/pasta_scripts/pasta/pillar.lua`） | 着いたシーンの柱を仮置きし、アクション行の在る 1 本へ差し込み、要求の出口で確定か取り消しにする。柱の登録・着いた時の知らせ・読込の 3 つの口を持つ（[柱](#柱)） |
| `pasta.play`（`crates/pasta_lua/pasta_scripts/pasta/play.lua`） | 走り方を柱から受け取り、演劇と設定の act をアクション行ごとに区切る。仮置きした 1 本を要求の出口で確定し、再生の状態（`STORE.play`）と既読を書く（[区切りと枠](#区切りと枠)） |
| `pasta.play_frame`（`crates/pasta_lua/pasta_scripts/pasta/play_frame.lua`） | 1 本の枠（頭と末尾の字・形の差し替えの口・パラレルの印）を組む。出し直しと戻る時の 1 本も組む |
| `pasta.checkpoint`（`crates/pasta_lua/pasta_scripts/pasta/checkpoint.lua`） | 演劇の 1 本ごとの控えを取り、いちばん新しい控えを答え、控えへ戻る（[控えと戻り方](#控えと戻り方)） |
| `pasta.failure`（`crates/pasta_lua/pasta_scripts/pasta/failure.lua`） | 失敗表記の `raw_script` トークンを積む報告の出口。組立は未登録の印を読む（[失敗の報告（pasta.failure）](internal-modules.md#失敗の報告pastafailure)） |
| `pasta.store`（`crates/pasta_lua/pasta_scripts/pasta/store.lua`） | ビルドをまたいで保持する `STORE.actor_spots`（アクター名 → スポット）と `STORE.appearance`（外見状態）を持つ |

### Rust 側（`crates/pasta_lua/src/sakura_script/`）

| ファイル | 役割 |
| -------- | ---- |
| `crates/pasta_lua/src/sakura_script/mod.rs` | `@pasta_sakura_script` のモジュール表を作る `register`。`talk_to_script` と `break_lines` を登録し、殻が使う内部用の表（`_internal`）に各ファイルの関数を足す |
| `crates/pasta_lua/src/sakura_script/talk.rs` | 台詞 1 つをウェイトと改行つきの文字列にする `convert`（`talk_to_script` と組立が共有する）。アクター表からのウェイト値と改行の規則（`budoux`・`budoux_newlines`・`budoux_jump`）の読み取り、行の状態の表・行末の表の読み書き |
| `crates/pasta_lua/src/sakura_script/builder/mod.rs` | 組立 1 回の状態 `Build` と、殻が集めた値 `BuildEnv`。まとまりごとの処理 `run`、組立の終わりの書き戻し、`_internal` への登録 |
| `crates/pasta_lua/src/sakura_script/builder/entry.rs` | 組立の入口。`_internal` の `build` と、`BUILDER.speaks`・`BUILDER.last_choice_timeout` に当たる関数 |
| `crates/pasta_lua/src/sakura_script/builder/values.rs` | トークン・設定・アクターの表からの値の読み取り（`Kind`・`Inner`・`text_of`・`actor_field`） |
| `crates/pasta_lua/src/sakura_script/builder/spots.rs` | 話者の切り替え `switch`（`\p[N]`・外見の復旧・装いの出力）と、スポットごとの状態 |
| `crates/pasta_lua/src/sakura_script/builder/emit.rs` | トークンの文字の書き出し `emit`、区切り `put_break`、ト書き `render_cue`、装いの出し直し `through` と見た目の観測 `observe` |
| `crates/pasta_lua/src/sakura_script/builder/convert.rs` | 台詞の変換の受け渡し `TalkIn` と、組立が使う本物の変換 `RealTalk`（`talk.rs` の処理を呼ぶ） |
| `crates/pasta_lua/src/sakura_script/builder_text.rs` | 組立の計算のうち Lua の表を触らないもの。字の判定（`emits_text`・`text_parts`）、行の状態（`ColumnState`・`next_column`・`first_column`）、行の改行の差し込み（`join_lines`）と行末の算出（`find_line_ends`）、cue の台詞のつなぎ（`join_cue_talks`）、出力の番人（`Out` の `put`・`put_raw`） |
| `crates/pasta_lua/src/sakura_script/grouping.rs` | 話者のまとめ `group`（アクターの切り替わりでグループに束ね、続いた台詞をつなぐ） |
| `crates/pasta_lua/src/sakura_script/link.rs` | リンクの字。アンカーの組み立て `wrap`、登録名を付ける飛び先かの判定 `takes_scope`（`choice` の出力も使う）、隣の台詞との境目に挟む字 `glue` |
| `crates/pasta_lua/src/sakura_script/tag.rs` | さくらスクリプトの単位の読み取り `tag_at`（`SAKURA_TAG_PATTERN` から作った 1 つの正規表現）、字を表示するかの判定 `shows_of`、列を動かすかの判定 `column_move_of`、タグの引数と数の書き方（`TAG.arg`・`TAG.num`・`TAG.bang` の実体） |
| `crates/pasta_lua/src/sakura_script/appearance/mod.rs` | 見た目の記録（外見状態）の入口 `new_state`・`observe`・`restore`・`write_all` と、`_internal` への登録 |
| `crates/pasta_lua/src/sakura_script/appearance/kind.rs` | 見た目に関わるタグの見分け `classify` と、bind の引数の読み取り `parse_bind` |
| `crates/pasta_lua/src/sakura_script/appearance/mirror.rs` | 見た目の記録の表の写し `LookMirror`。触った欄だけを読み、変えた欄だけを書き戻す |
| `crates/pasta_lua/src/sakura_script/appearance/observe.rs` | 出力した文字列を読んで写しを更新する `observe_text`・`observe_units` |
| `crates/pasta_lua/src/sakura_script/appearance/restore.rs` | アクターが替わったときに外見を戻すタグ列 `restore` と、外見を全部書くタグ列 `write_all` |
| `crates/pasta_lua/src/sakura_script/appearance/dressup.rs` | 着せ替えの計算。アクターの既知の着せ替えの並びと、スポットの着せ替えとの違い |
| `crates/pasta_lua/src/sakura_script/actor_style.rs` | 装いの切り替え `switch` と、`\c`・`\x` の後の出し直し `through_bytes` |
| `crates/pasta_lua/src/sakura_script/cue_render.rs` | cue のトークンをタグの文字列にし、cue の文脈の仮の値を更新する `render`。作者の書式の関数を呼ぶ |
| `crates/pasta_lua/src/sakura_script/tokenizer.rs` | `Tokenizer`（さくらスクリプトの単位（タグ・エスケープ・囲み）の正規表現 `SAKURA_TAG_PATTERN` と文字の集合 `CharSets`）と、文字の種類 `TokenKind`、クラスタを切り出す `next_cluster` |
| `crates/pasta_lua/src/sakura_script/wait_inserter.rs` | ウェイト値 `WaitValues`（行末の値 `LineEndWaits` を含む）と、トークン列に `\_w[ms]` を挿入する `insert_waits`。行末 `LineEnd` を受け取り、効く行末ごとの計画を `plan_line_ends` で決める |
| `crates/pasta_lua/src/sakura_script/line_breaker.rs` | budoux の分かち書きで改行を挿入する `break_lines_impl`。行の状態 `Column`、改行の規則 `BreakRule`、行を動かす単位の見分けは `tag.rs` の `column_move_of` と `ColumnMove` を使う |
| `crates/pasta_lua/src/sakura_script/value.rs` | Lua の値の読み取りのうち、組立の複数のファイルが使うもの（`truthy`・`index`・`number_of`・`is_str`） |

文字の集合とウェイトの既定値は `TalkConfig`（`crates/pasta_lua/src/loader/config/sections.rs`）が持つ。`[talk]` セクションを `TalkConfig` にする仕組みは [ローダ自己展開とモジュール解決](loader.md#設定読込) で扱う。budoux の分かち書きは依存クレート `budouy` の既定の日本語モデルを使う。

## 処理とデータの流れ

### トークンの蓄積

ACT のメソッドは、さくらスクリプトに依存しない表を `act.token` に積むだけで、文字列は作らない。トークンの形は次のとおりである。

| `type` | フィールド | 積むメソッド |
| ------ | ---------- | ------------ |
| `talk` | `actor`・`text`・`seams` | `act:talk(アクター, テキスト)`（アクタープロキシの `talk` 経由を含む）。`text` が `nil` なら積まない（変数参照の展開なら、代わりに値の無い変数の失敗表記を積む） |
| `talk` | `actor`・`text`・`seams`・`link` | `act:link(アクター, 飛び先, 表示)`（アクタープロキシの `link` 経由を含む）。`text` は表示の生の字で、空なら積まない。`link` は `{ target, scope, args }`（飛び先・積んだ時点の `current_scene.__global_name__`・シーンの引数）で、`build` が `var`（ローカル変数の写し）を足す。表示が関数なら、`choice` と同じ局所関数 `parts_text` で字にする |
| `sakura_script` | `actor`・`text`・`seams` | `act:sakura_script(アクター, テキスト)`（アクタープロキシ経由） |
| `raw_script` | `text` | `act:raw_script(テキスト)`。SHIORI 用の ACT では `set_property`・`get_property` も積む。失敗表記（[実行時の失敗の出力](../reference/runtime-failures.md)）は `pasta.failure` の `FAILURE.report` が積む（[失敗の報告（pasta.failure）](internal-modules.md#失敗の報告pastafailure)） |
| `raw_script` | `text`・`actor` | 未登録アクターの目印。`act:actor_proxy` が `FAILURE.report` を通して積む（[生成コード用のメソッド](internal-modules.md#生成コード用のメソッドactor_proxyglobal_fn)）。`text` は目印の表記で、失敗表記を出さない設定では空文字列になる |
| `surface` | `id` | `act:surface(ID)` |
| `wait` | `ms` | `act:wait(ミリ秒)`（0 以上の整数に丸める） |
| `newline` | `n` | `act:newline(回数)`（既定 1） |
| `clear` | — | `act:clear()` |
| `choice` | `target`・`display`・`scope` | `act:choice(ジャンプ先, 表示, 条件)`。`scope` は積んだ時点の `current_scene.__global_name__`（実行中のシーンが無ければ `nil`）。条件を満たさなければ積まない。表示が関数なら、条件を満たした後に呼び、返った部品を `talk` と同じ規則（局所関数 `shown_text`）で字にしてつなぐ |
| `choice_timeout` | `ms`・`target`・`scope` | `act:choice_timeout(ミリ秒, 飛び先)`。`target` は時間切れの飛び先（無ければ `nil`）、`scope` は積んだ時点の `current_scene.__global_name__` |
| `spot` | `actor`・`spot` | `act:set_spot(名前, 番号)`。`act.actors` に無い名前なら積まない |
| `clear_spot` | — | `act:clear_spot()` |
| `cue` | `def`・`target`・`args`・`force`・`quiet` | `act:cue(名前, 対象, 引数, refs)`（`pasta.cue` の `CUE.push`）。`def` は名前から引いた定義（タグの頭の並び・残る命令か）、`args` は文字列にした引数。値が引けない・決まりに合わないなら積まない。`！クリック待ち` は積まず、`act.cue_marks` に印を残す。`force` は `CUE.push_actor_state` が積む、同じ値でも出す印。`quiet` は戻る時の画面で `CUE.push_actor_state` が積む、値を `pending` に置くだけで字を出さない印（[戻る時の画面](#戻る時の画面)） |

`seams` は行の頭の継ぎ目の位置（テキストのバイト位置の配列。無ければ `nil`）で、[同じ話し手の行の改行](#同じ話し手の行の改行) と [行末の待ち](#行末の待ち) に使う。`act:line()` はトークンを積まない。

`talk`・`sakura_script` と `actor` 付きの `raw_script`（未登録アクターの目印）だけが発言したアクターを持つ（話者のトークン）。`surface` などアクターを持たないトークンは、次のグループ化で直前の発言者のグループに入る（出力の先頭か `clear_spot` の後で、発言より前に積んだものはアクター `nil` のグループに入る）。

### グループ化トークン

`ACT_IMPL.build` は、はじめに条件で外した選択肢の飛び先の並び（`act._choice_unmet`）を取り出して消す。並びがあり、`act.token` に `choice` が 1 つも無ければ、条件漏れの失敗表記 `【条件に合うシーンが無い：＠？飛び先・飛び先（＊止まったシーン）】` で止める（[選択肢の条件](../grammar/block-structure.md#選択肢の条件)）。続けて `act.token` を取り出して空にし、0 件のとき、またはすべてが `text` の空の `raw_script` のとき（失敗表記を出さない設定で残った目印だけの場合など） `nil` を返す。1 件以上なら、`_internal.group`（`grouping.rs`）が次の 2 段で列を作り直す。

1. **話者のまとめ**は列を先頭から走査する。
   - `spot` は、そのまま結果に置く。グループは閉じない。同じアクターの発言が `spot` をまたいで 1 つのグループになっても、出力は変わらない。`spot` が記録した立ち位置は、次に発言者が切り替わるときに初めて使われるためである。
   - `clear_spot` は、そのまま結果に置き、現在のグループを閉じる。後の発言と表示制御などは新しいグループに入る。
   - 話者のトークン（`talk`・`sakura_script`・`actor` 付きの `raw_script`）は、グループがまだ無いか、トークンの `actor` が現在のグループのアクターと別の表であれば、新しいグループ `{ type = "actor", actor = …, tokens = {} }` を結果に追加してから、そのグループの `tokens` に入れる。同じアクターなら現在のグループに入れる。
   - `actor` の無い `raw_script` は、グループがあればその `tokens` に、無ければ結果に直接置く。
   - それ以外（`surface`・`wait`・`newline`・`clear`・`choice`・`choice_timeout`・`cue`）は、グループがあればその `tokens` に入れ、無ければアクター `nil` のグループ `{ type = "actor", actor = nil, tokens = {} }` を結果に追加してから、そのグループの `tokens` に入れる。グループが無いのは、出力の先頭か `clear_spot` の後で、まだ発言を積んでいないときである。
2. **発言の結合**は、各グループの `tokens` の中で隣り合う `talk` のテキストを連結して 1 つの `talk` にする。後の `talk` の `seams` は、結合前のテキストの長さだけずらして結合後の `seams` に加える。`sakura_script` など `talk` 以外のトークンが間にあれば結合は切れる。前の `talk` にパラレルの印 `\![parallel,1]` が開いたまま残っていれば、連結の前に、その末尾（単語の終わり）へ閉じる印 `\![parallel,0]` を足す。区間を縮める時（[区切りと枠](#区切りと枠)）に、続く台詞を区間に巻き込まないためである。
   - `link` を持つ `talk` は、`text` を `link::wrap` でアンカーの字 `\_a[target,scope]表示\_a` に替えてから結合する。`target`・`scope` は `choice` と同じくエスケープし、表示は `\` だけを `\\` にする。`scope` が無いか、`target` が `On`・`script:` で始まれば `\_a[target]` にする。`link` の表は、結合後の `talk` の `links` に出てきた順に並ぶ。
   - リンクと隣の台詞の境目には `link::glue` の字を挟む。リンクの次の空でない台詞が `[` で始まれば `\_w[0]` を挟み、閉じの `\_a` と `[…]` がつながってアンカーの開きに読まれるのを防ぐ。リンクの前の台詞が単独の `\` で終われば `\` を足す。最後の台詞がリンクだったかは、グループをまたいで覚える。

結果は、`type = "actor"` のグループと、`spot`・`clear_spot`・グループの外の `raw_script` が並ぶ列になる。アクター `nil` のグループは、発言より前に積んだ表示制御などを積んだ順に持つ。組立はこのグループでスコープ切替タグを出さず、内側の出力はアクター未指定（`nil`）として観測される（[さくらスクリプトの組立](#さくらスクリプトの組立)）。失敗表記（未登録アクターの目印を除く）は `actor` の無い `raw_script` のため、直前に話したアクターのグループの内側か、グループが無ければ最上位に置かれる。どちらもスコープ切替タグを出さず、グループも区切らないため、後に同じアクターが話しても切り替えの出力は増えない。

### トークンの種類と出力

組立は、グループ化トークンの列の最上位とグループの内側で、種類ごとに次の出力をする。

| 位置 | `type` | 出力 |
| ---- | ------ | ---- |
| 最上位 | `spot` | 出力しない。`actor_spots[アクター名] = spot` を記録する |
| 最上位 | `clear_spot` | 出力しない。`actor_spots` の全エントリを消し、組立の状態（直前の発言者・スポット・段落区切りの判定・最後に表示したもの・行の状態）をリセットする |
| 最上位 | `actor` | アクターが直前の発言者と別なら切り替えの出力（次節）。続けて内側のトークンを順に出力する |
| 最上位 | `raw_script` | `text` をそのまま |
| 内側 | `talk`・`sakura_script` | 台詞の変換（`talk_to_script` と同じ処理。引数はグループのアクター・`text`・行の状態・行末）の結果（後処理済みの文字列） |
| 内側 | `surface` | `\s[id]` |
| 内側 | `wait` | `\_w[ms]` |
| 内側 | `newline` | `\n` を `n` 回（行の状態を `n` 行進める） |
| 内側 | `clear` | `\c`（行の状態を最初の行に戻す） |
| 内側 | `raw_script` | `text` をそのまま |
| 内側 | `choice` | `scope` が文字列で、`target` が `On`・`script:` で始まらなければ `\![*]\q[display,target,scope]`、それ以外は `\![*]\q[display,target]`（`display`・`target`・`scope` の `\`・`]`・`,` を `\` でエスケープする）。`scope` は選択時に OnChoiceSelectEx の Reference2 として戻る（[既定ハンドラ](shiori.md#lua-側の-shiori-エントリとイベント配送)） |
| 内側 | `choice_timeout` | `\![set,choicetimeout,ミリ秒]`（`ms` を 0 へ向けて切り捨てた整数。`ms` が数でなければ 0）。`target`・`scope` は出力しない |
| 内側 | `cue` | `cue_render.rs` の `render` が返すタグ（[ト書きの出力](#ト書きの出力)） |
| 内側 | 上記以外 | 空文字列 |

台詞の変換（ウェイトと budoux 改行）を通るのは `talk` と `sakura_script` だけである。`surface`・`wait` などのタグ、`raw_script`、`choice` の出力は後処理を通らず、ウェイトも budoux の改行も入らない。`choice` と字を出すトークンの直前には、組立が行の区切り（`\n[N]` または `\n`）を出すことがある（[さくらスクリプトの組立](#さくらスクリプトの組立)）。

### さくらスクリプトの組立

`BUILDER.build(グループ化トークン, config, actor_spots, appearance)` は、`build_env` が集めた値と一緒に `_internal.build` を 1 回呼ぶ。`_internal.build` は、`config.spot_newlines`（既定 1.5）・`config.choice_newlines`（既定 1.5）・`config.after_choice_newlines`（既定 1.0）・`config.line_newlines`（`nil` なら行の改行を入れない）を使う。SHIORI 用の ACT は `actor_spots` に `STORE.actor_spots` を、`appearance` に `STORE.appearance` を渡し、組立はどちらもその場で書き換える。`nil` を渡された場合は、そのビルドの中だけの空の表を使う。

2 人が別々のスポットで話す例を示す。

```text
actor_spots   さくら = 0、うにゅう = 1        config.spot_newlines = 1.5

グループ化トークン
  さくら     surface（id = 5）、talk "A1"
  うにゅう   sakura_script "\s[10]"、talk "B1"
  さくら     talk "A2"

出力
  \p[0]\s[5]A1\p[1]\s[10]B1\p[0]\n[150]A2\e
```

- グループの頭ごとに、話し手のスポットへの切り替え `\p[N]` が出る。
- 3 つ目のグループは、このビルドで字を出したスポット 0 へ戻るので、`A2` の前に段落区切り `\n[150]` が出る。2 つ目のグループは、スポット 1 の最初の字なので出ない。
- 列の終わりに `\e` が付く。

組立は、1 回のビルドの中だけで生きる次の状態を持つ。

| 状態 | 意味 |
| ---- | ---- |
| `last_actor` | 直前に切り替えの出力をしたアクター（`nil` から始まる） |
| `last_spot` | 現在のスポット（現在のスコープ） |
| `spot_has_text` | スポットごとに、このビルドで字を出すトークン（字のある `talk`、字を表示する `sakura_script`）を出力したか |
| `pending_break` | 現在のスポットで、次の字を出すトークンの前に段落区切りの改行を出すか |
| `spot_tail` | スポットごとに、このビルドでそのスポットのバルーンに最後に表示したもの（`"text"` か `"choice"`。値が無ければ、まだ何も表示していない）。`last_spot` が `nil` の間は、スポット 0 として読み書きする |
| `columns` | スポットごとに、budoux の行の状態の表（`{ line, width, jump }`。[行の状態の表](../lua/modules/pasta-sakura-script.md#行の状態の表)）。無ければ `{ line = 1, width = 0, jump = false }` を作る。`joinable`・`line_pending` も持つ（[同じ話し手の行の改行](#同じ話し手の行の改行)）。添え字は `spot_tail` と同じ（`last_spot` が `nil` の間は 0）。グループの頭で話し手のスポットの表を 1 度取り、グループの内側のトークンに渡す |

グループのアクターが `last_actor` と別の表であれば、アクターの切り替えとして次を行う。

1. スポットを `actor_spots[アクター名]` から引く。無ければ 0 とし、アクターに名前があれば警告をログに出す。`act:actor_proxy` が作るその場限りのアクター（未登録の名前）は `actor_spots` に無いため、ここで 0 になる。このアクターには未登録の印があるため、警告は出さない（未登録アクターの警告が既に出ている）。
2. `\p[スポット]` を出力する。
3. 続けて外見の復旧（`restore`。外見状態・アクター・スポット・グループの内側のトークンを読む）が返す復旧タグを出力する（[アピアランスの観測と復旧](#アピアランスの観測と復旧)）。
4. 続けて装い（`switch`）が返す戻すタグと装いのタグを出力する（[装いの出し入れ](#装いの出し入れ)）。
5. `pending_break` を `spot_has_text[スポット]` で決め直し、`last_spot`・`last_actor` を更新する。

`last_actor` は各ビルドの初めに `nil` なので、アクターを持つ最初のグループでは必ず `\p[N]` が出る。グループのアクターが `nil` のときは切り替えの出力をせず、現在のスコープのまま内側を出力する。

内側のトークンは、種類と状態から次の表で行の区切りを決める。字を出すトークンと `choice` は、区切り・状態の更新・トークンの出力の順に処理する。区切りはトークンの出力の直前（`choice` のマーカー `\![*]` の前、字を出すトークンのテキストの先頭のタグより前）に入り、1 つのトークンの前に出すのは 1 つだけである。字を出すトークンは [字の定義](#字の定義) で決まる。

| 内側のトークン | 条件 | 直前に出す区切り | 状態の更新 |
| -------------- | ---- | ---------------- | ---------- |
| 字を出すトークン | `pending_break` が真 | `\n[spot_newlines × 100 の切り捨て]` | `pending_break` を偽、`spot_has_text[last_spot]` を真、`spot_tail` を `"text"` にする |
| 字を出すトークン | `pending_break` が偽で、`spot_tail` が `"choice"` | `\n[after_choice_newlines × 100 の切り捨て]`（`N` が 100 なら `\n`） | `spot_has_text[last_spot]` を真、`spot_tail` を `"text"` にする |
| 字を出すトークン | 上の 2 行以外 | 出さない | 同上 |
| `choice` | `spot_tail` の値が無い | 出さない | `spot_tail` を `"choice"` にする。`spot_has_text`・`pending_break` は変えない |
| `choice` | `spot_tail` が `"text"` | `\n[choice_newlines × 100 の切り捨て]` | 同上 |
| `choice` | `spot_tail` が `"choice"` | `\n[after_choice_newlines × 100 の切り捨て]`（`N` が 100 なら `\n`） | 同上 |
| `clear` | — | 出さない | `\c` を出力したうえで `pending_break` を偽、`spot_has_text[last_spot]` を偽にし、`spot_tail` の値を消す |
| 上記以外 | — | 出さない | 変えない |

幅つきの改行のタグは、`spot_newlines` と `choice_newlines` のどちらも `newline_tag` が作る。`after_choice_newlines` の区切りは `plain_newline_tag` が作り、`newline_tag` の結果が `\n[100]` なら `\n` を返す。

区切りを出す所は、`put_break` の 1 か所である。`put_break` は、区切りのタグが空文字列でなければ、それを出して話し手のスポットの行の状態を 1 行進める（`next_column`。字数は 0 にする）。

出力バッファへ片を足す関数は 2 つある。バッファは、最後に出した片が単位にならない `\` で終わるかを覚えている。

| 関数 | 足す片 | 単独の `\` の守り |
| ---- | ------ | ----------------- |
| `put` | pasta が出す片。区切り、`newline` の `\n`、`clear` の `\c`、`talk_to_script` が台詞の頭に入れた改行（変換の結果が `\` で始まり、頭の 2 バイトがテキストの頭と違うとき）、話し手の切り替えの `\p[…]`、外見の復旧のタグ、表情・ウェイト・`choice_timeout`・`choice` のタグ、終わりの `\e` | 片が `\` で始まり、前の出力が単独の `\` で終わるとき、`\` を 1 つ足して `\\` にしてから片を足す。片の頭の `\` が前の `\` とつながって `\\` に読まれるのを防ぐ。足した後の末尾はエスケープなので、続けて足さない |
| `put_raw` | 作者が書いた片。変換の結果の頭がテキストの頭と同じ台詞（作者が台詞の頭に書いたタグ。リンクで始まる台詞は `put` で足す）と `raw_script` | 守らない |

- `spot_tail` の添え字は `last_spot`（`nil` の間は 0）である。`last_spot` が `nil` の間は `spot_has_text` を書かない。
- `choice` は `pending_break` を変えない。保留中の段落区切りの改行は、`choice` の後の字を出すトークンの直前に出る。

`talk`・`sakura_script` のテキストに引数の無い `\c` があるトークンは、テキストを切らずにそのまま出力し、状態だけを次のように扱う（`text_parts`）。`\c` の位置は、変換前のテキストを単位ごとに読んで探す（`clear_span`）。エスケープと囲みの中はタグとして読まない。

1. 表の「字を出すトークン」に当たるかは、最初の `\c` より前の部分だけで判定する（`talk` は `has_text`、`sakura_script` は `script_shows_text`）。字があれば表のとおりに区切りと状態の更新をし、無ければ表の「上記以外」として出力する。
2. 出力の後、`pending_break` を偽にする。
3. 最後の `\c` より後ろの部分に、1 と同じ判定で字があれば `spot_has_text[last_spot]` を真、`spot_tail` を `"text"` にし、無ければ `spot_has_text[last_spot]` を偽にして `spot_tail` の値を消す。後ろの字の前に区切りは出さない。

消去として数えるのは、`tag_at` が名前 `c` を引数なしで返す単位だけである。引数のある `\c[char,…]`・`\c[line,…]`・`\c[]`、`\x`、`\C` は数えない。`raw_script` のテキストと `choice` の表示の文字は読まない。DSL の台詞の行に書いた `\c` は、テキストが `\c` だけの `sakura_script` になるため、`clear` と同じ状態の更新だけが起きる。

表の「上記以外」のトークン（空の `talk`・字の無い `talk`・字を表示しない `sakura_script` を含む。いずれも `\c` の無いもの）は出力するだけで、判定の状態を変えない。

- 字の無い `talk` だけを出したスポットは、字を出したスポットにならない。保留中の改行は、その後の字を出すトークンの直前まで持ち越される（次の切り替えか列の終わりまでに字を出すトークンが無ければ捨てられる）。
- 復旧タグは内側のトークンの経路を通らないため、段落区切りの判定に影響しない。
- Call の失敗表記は `raw_script` なので、保留中の段落区切りの改行は失敗表記の前ではなく、その後の字を出すトークンの直前に出る。

#### 同じ話し手の行の改行

[line_newlines](../reference/pasta-toml.md#line_newlines) の改行は、トランスパイラが出す行の頭の印（[行の頭の印](transpiler.md#行の頭の印)）と、組立の行の状態で決める。作者から見た規則は [line_newlines](../reference/pasta-toml.md#line_newlines) が正である。

同じ話し手の台詞 2 行（`一行目。`・`二行目。`）の出力は、設定で次のように変わる。

```text
[ghost] line_newlines = 1.8   \p[0]一行目。\_w[950]\n[180]二行目。\_w[950]\e
書かない（既定 0.0）          \p[0]一行目。\_w[950]二行目。\_w[950]\e
```

仕組みは次の 4 つからなる。

1. **設定**: SHIORI 用の ACT は `CONFIG.get("ghost", "line_newlines", 0.0)` を act の欄 `_line_newlines` に持ち、`BUILDER.build` の `config.line_newlines` に渡す。`[actor."名前"]` の値は読まない。
2. **印**: `ACT_IMPL.line` は、`_line_newlines` によらず欄 `_seam_next` を立てる。継ぎ目は行末の判定にも使うため、トークンにはいつも `seams` が付く。
3. **継ぎ目**: 次に積む `talk`・`sakura_script` が `_seam_next` を取って消し、`seams = { 1 }`（テキストの頭）を持つ（局所関数 `take_seam`）。`raw_script` と、`text` が `nil` で積まない `talk` は取らないため、印は次の台詞まで持ち越す。結合した `talk` は継ぎ目を結合後のバイト位置で持つ。
4. **差し込み**: 組立は `talk`・`sakura_script` を台詞の変換に渡す前に、`join_lines` で継ぎ目の位置に改行を差し込む。`config.line_newlines` が `nil` か `0` なら台詞を読まない。改行のタグは `line_newline_tag` が作り、値を 100 倍して切り捨てた `N` が 0 以下なら空文字列、それ以外は `plain_newline_tag` と同じ（`N` が 100 なら `\n`、それ以外は `\n[N]`）である。

行の状態は、スポットの列の状態（`columns`）が持つ欄 2 つである。

| 欄 | 意味 |
| -- | ---- |
| `joinable` | その吹き出しに最後に出したのが見える字で、その後に区切りも列を動かす単位も無い |
| `line_pending` | 継ぎ目に達し、次の見える字の直前に改行を出す保留 |

`join_lines` はテキストを頭から単位ごとに読み（`read_unit`。読み方は `has_text`・`script_shows_text` と同じ）、次のように状態を動かす。

- 継ぎ目に達したとき（`reach_seam`）: `line_pending` が偽なら、`joinable` を写して `line_pending` にする。`line_pending` が真のまま来たら（前の行に見える字が無かった）、その位置に改行を出し、保留は立てたままにする。テキストの終わりの継ぎ目も同じに扱う。
- 見える字を読んだとき（`step_unit`）: `line_pending` が真なら、その字の直前に改行を出して保留を消す。続けて `joinable` を真にする。
- 列を動かす単位（`\n`・`\n[…]`・引数の無い `\c`・`\_l[…]`）を読んだとき: `line_pending` と `joinable` を消す。列を動かすかの見分けは `tag.rs` の `column_move_of` で、budoux 改行の列の動きと同じ 1 つの関数を使う。
- それ以外の単位（表情・ウェイトなど）は状態を変えない。

台詞の外では、次のものが `joinable`・`line_pending` を消す。

| 消すもの | 消し方 |
| -------- | ------ |
| 組立が出す区切り | `put_break` の中の `next_column` |
| `newline` のトークン | `next_column` |
| `clear` のトークン | `first_column` |
| 話し手の切り替え | 切り替え先のスポットの欄を消す（列は動かさない） |
| `clear_spot` | `columns` ごと捨てる |

- そのため、話し手の切り替えの改行・選択肢の前後の区切りを出した後は、この改行は出ない。1 つの字の前に出る区切りは、`spot_newlines`・`choice_newlines`・`after_choice_newlines`・この改行のうち 1 つだけになる。
- `raw_script`・`surface`・`wait`・`choice_timeout` は台詞を読まず、状態を変えない。状態はビルドをまたがない。
- 差し込んだ改行は台詞の変換の中で列を動かす単位として数える。budoux はその後の字を、次の行の字数 0 から数える。

#### 行末の待ち

[行末の待ち](../reference/pasta-toml.md#行末の待ち) の行末は、組立が継ぎ目から求めて台詞の変換に渡し、ウェイト挿入が値と位置を決める。作者から見た規則は [行末の待ち](../reference/pasta-toml.md#行末の待ち) が正である。

1. **行末を求める**: 組立は、グループごとに内側のトークンを先に 1 回読み（`find_line_ends`）、トークンの添字ごとに、そのテキストの中の行末の並び `{ pos, author_wait }` を作る。`pos` は元のテキストでの、行末の字の最後のバイトの位置である。
2. **写す**: `join_lines` は、差し込んだ改行の片の元の位置と長さを控え、各行末の `pos` に、元の位置が `pos` 以下の片の長さを足す（`shift_ends`）。片は単位の頭にしか入らないので、行末の字の中には入らない。
3. **渡す**: 写した行末を台詞の変換に渡す。行末の無いトークンには空の並びを渡す。行末を省くと、変換は最後の見える字を行末とみなすためである。

`find_line_ends` は、`talk`・`sakura_script` のテキストを `join_lines` と同じ `read_unit` で単位ごとに読み、最後の見える単位を覚えて、次の所で行を閉じる（`close_line`）。閉じるとき、覚えた単位があればその終わりを行末として記録する。見える単位が無い行は行末を持たない。

| 行を閉じる所 | 例 |
| ------------ | -- |
| 継ぎ目に達したとき（テキストの終わりの継ぎ目を含む） | アクション行・継続行の終わり |
| `choice` のトークン | 選択肢の前の行 |
| グループの終わり | 話し手の切り替えの前、トークの最後、行の印の無い台詞の終わり |

- 見える単位は、`talk` では見える単位のすべて、`sakura_script` では字を表示するタグと中身のある囲みだけである（[字の定義](#字の定義)）。空白も見える字である。
- `surface`・`wait`・`newline`・`clear`・`raw_script`・`choice_timeout`・`cue` は読み飛ばし、行を閉じない。
- `author_wait` は、行末の単位の直後の単位が、引数のある `\_w[…]` のとき真である（`author_wait_after`）。その位置に継ぎ目があれば次の行の頭なので偽である。直後がテキストの終わりなら、次のトークンが継ぎ目の無い `sakura_script` で、その頭の単位が `\_w[…]` のときだけ真である。
- `find_line_ends` は、組立の出力の順と状態（`pending_break`・`spot_has_text`・`spot_tail`・`columns`）を変えない。

`insert_waits` は、トークンを出す前に `plan_line_ends` で効く行末ごとの計画（並びの頭の添字・行末のトークンの添字・入れる値）を決め、出力のループでは添字を比べるだけにする。

1. **行末のトークン**: `pos` がトークンの終わりに当たり、そのトークンが待ちを持てる字（一般の文字・リーダー・句点・読点・強調・行頭禁則）のとき、そのトークンを行末のトークンとする。当たらないとき、さくらスクリプトの単位・行末禁則の字・単独の `\` のときは、その行末を捨てる。
2. **並び**: 行末のトークンが一般の文字・リーダーなら、並びはそのトークンだけである。句読点・行頭禁則なら、そこまで続く句読点と行頭禁則の並びである。並びが行頭禁則の字だけで、直前が一般の文字・リーダー（別の行末のトークンでないもの）なら、並びはその直前の字から始まる（`す」`）。そうでなければ、その行末を捨てる。
3. **効くか**: 並びの字の種類のどれかに行末の値（`LineEndWaits` のその種類）があるとき、その行末は効く。効かない行末は計画に入れない。
4. **値**: 字の種類ごとに行末の値、無ければ行の途中の値を取り、並びの中のいちばん長いものにする。`author_wait` が真なら値を持たない。
5. **出し方**: 並びの頭から行末のトークンまでは行の途中の待ちを入れずにため、行末のトークンの後ろで、値があれば `\_w[値 − 50]`（0 以下なら無し）を 1 つ入れる。並びはそこで切れ、次の行の頭の句読点とはつながらない。それより前のリーダーには、行の途中と同じく 1 字ごとに入れる。

#### 字の定義

字を出すかの判定（`emits_text`）は、台詞の変換に渡す前のトークンのテキスト（ウェイトや budoux の改行を加える前の、トークンに書かれたテキスト）に対して行う。`text` が `nil` のトークンは字を出さない。文字列でない値は `tostring` した文字列で判定する。テキストを単位（タグ・エスケープ・囲み）に分ける読み方は `tag.rs` の `tag_at` で、字を表示するかの判定は同じファイルの `shows_of` の 1 か所にある（[アピアランスの観測と復旧](#アピアランスの観測と復旧)）。

`talk` は、テキストを左から読み、次のどれかが 1 つでもあれば字を出す（`has_text`）。

- `\` 以外の文字。空白（半角空白・全角空白・タブ）も特別扱いせず、字として数える。タグの名前の直後に続く文字（`\nHello` の `Hello`、`\w9OK` の `OK`）もこれに当たる。
- エスケープ `\\`・`\%`。
- 単位にならない `\`（`\あ` の `\`、テキスト末尾の `\` など）。後ろの文字とともに字として数える。
- 文字を表示するタグ `\_u`・`\_m`・`\&`（名前で判定する。いずれも文字を 1 つ表示するタグである）。
- 中身が空でない囲み（`\_?…\_?`・`\_!…\_!`）。中身がそのまま表示されるためである。

これ以外の単位は取り除いて数えない。次のものがこれに当たる。

- 文字を表示するタグ以外のタグ（`\s[1000]`・`\![bind,腕,組み,1]`・`\_w[500]`・`\n`・`\n[150]`・`\1` など）
- 引数の文字列をバルーンに表示するタグ（選択肢の `\q[表示,…]` など）
- 中身が空の囲み（`\_?\_?`）と、閉じの無い `\_?`（ただのタグ）

テキストが空でなくても、これらの単位だけからなる `talk` は字の無い `talk` である。単語参照の値は `talk` のトークンになるため、タグだけを返す単語の行（`＠通常` の値が `\s[1000]` だけ、など）は字を出さない。ただし同じアクターの `talk` が続けば `merge_consecutive_talks` で 1 つの `talk` に結合され、結合後のテキスト全体で判定する。

`sakura_script` は、テキストの中の `\` の位置から読んだ単位のうち、文字を表示するタグか中身が空でない囲みが 1 つでもあれば字を出す（`script_shows_text`）。タグ以外の文字・エスケープ・単位にならない `\` は数えない。`\s[5]` だけの `sakura_script` は字を出さない。

`talk`・`sakura_script` 以外の種類のトークン（`surface`・`wait`・`newline`・`choice`・`choice_timeout`・`raw_script`・`cue`）は字を出さない。

内側のトークンは、種類ごとの出力の文字列を装いの出し直し（`through`。[装いの出し入れ](#装いの出し入れ)）に通してから出力し、出力した文字列を見た目の観測（`observe`）に渡す。内側の `raw_script` と最上位の `raw_script` は、アクター未指定（`nil`）として観測させる。

列の終わりでは、出していない段落区切りの改行を捨て、`\e` を付けてバッファを 1 本の文字列にする。

### ト書きの出力

内側の `cue` は、`cue_render.rs` の `render`（文脈・トークン・`actor_spots`・`last_spot` を読む）がタグの文字列にし、`put` で足す。`pasta.shiori.cue_render` は `CUE_RENDER.new`・`render` を `_internal` に渡す殻である。作者から見た規則は [キューコマンド行](../grammar/block-structure.md#キューコマンド行) が正である。

- ト書きの出力は、台詞にも選択肢にも数えない。台詞の変換を通らず、区切り・`spot_has_text`・`pending_break`・`spot_tail`・`columns` を変えない。`BUILDER.speaks` も数えない。
- 装いの出し直しと見た目の観測に渡さない。装いの出し直しと外見の記録に入らない。
- 同じグループの中で `talk`・`cue`…・`talk` と並ぶと、`join_cue_talks` が 2 つの台詞を 1 つにつなぎ、間にト書きの置き場（`\![` と 0x1F と `cue,番号]`）を挟む。台詞を分けると budoux の語と行の状態が変わるためである。置き場は、Rust のウェイト挿入で字にも句読点の並びにも行末にも数えない単位（`TokenKind::CueSlot`）として読まれ、変換の後で `render` の出力に置き換わる。外見の観測には、置き場を除いた文字列を渡す。空の台詞と単独の `\` で終わる台詞にはつながない。

文脈（`CUE_RENDER.new`）は、1 回のビルドの次の欄を持つ。

| 欄 | 意味 |
| -- | ---- |
| `instant` | 偽なら瞬間の命令を出さない。`act.cue_instant` が `false` のとき偽 |
| `pending` | 残る命令の仮の値。鍵（タグの頭と対象。音量は区分）から値への表 |
| `emitted` | 空でないタグを 1 つでも出したか |
| `cue_only` | `cue`・`spot`・`clear_spot` のほかのトークンを見ていないか |
| `cue_seen` | `cue` を 1 つでも見たか |

- 残る命令は、`pending` の値か、無ければ確定した値（`STORE.cue_state`）と比べ、同じ値なら何も出さない。`環境音` は並びの順を見ずに比べる。`force` の付いたトークンは比べずに出す。
- 比べて出す残る命令は、`pending` の値を書き換える。対象のアクターが割り当てに無いト書きは、失敗の表記を出し、`pending` を変えない。`force` の付いたトークンなら表記も出さない。
- 頭が `play`・`parallel` のタグは、`pasta.baseware` の `is_areka()` が偽なら出さない。
- 組立の中で Rust が呼ぶ Lua の関数は、作者が `CUE.define_format` で定義した書式の関数だけである。作者の関数が無い名前では Lua を呼ばない。作者の関数は `pcall` の下で呼ばれ、中で `coroutine.yield` するとエラーになる。作者の関数が投げた値は、組立の呼び出しから同じ値で投げ直される。

`SHIORI_ACT_IMPL.build` は、組み立ての後に次のことをする。

1. `cue_only` と `cue_seen` が真で `emitted` が偽なら、戻り値を `nil` にする（何も返さない 204 の応答になる）。
2. 文字列を `CUE.on_built` の受け手へ順に通す（`CUE.finish_built`）。
3. 返す文字列と `pending` を `CUE_STATE.stage` で仮置きする。1 で `nil` にした 1 本も、`pending` があれば空の文字列で仮置きする。

仮置きした値を確定するのは、`SHIORI.request`（`pasta.shiori.entry`）の出口の `CUE_STATE.commit_returned(req, response)` の 1 か所である。

- NOTIFY の要求では確定しない。
- 仮置きした文字列が応答の本文に入っていれば確定する。応答が 200 のときだけで、CR・LF を空白にしてから探す（`RES.build` が Value の CR・LF を空白にするため）。
- 空の文字列の仮置きは、応答が 200 か 204 のとき確定する。
- 仮置きは確定しなくても捨てる。`CALLBACK.sweep` が捨てた候補の値は、本文に入らないので確定しない。
- チェイントークの割り込みで差し替えた側の列は組み立てないので、そのト書きは比べも確定もされない。
- 確定した値は `STORE.cue_state` に入り、ゴーストを読み込み直すと空になる。音量は `pasta.save` の `pasta_volume_*` にも書く。

### 柱

着いたシーンの柱は `pasta.pillar`（`PILLAR`）が打つ。作者から見た規則は [柱](../grammar/block-structure.md#柱) が正である。柱のトークンは `CUE.push` が積む `cue` で、組み立ては [ト書きの出力](#ト書きの出力) と同じである。

**着いた時の判定**: `ACT_IMPL.init_scene` は、生成コードが登録名（`local_key`）を渡し、`act._call_depth` が `0` か `nil` のときだけ `PILLAR.arrive` を呼ぶ（[init_scene](internal-modules.md#init_scene)）。

- `_call_depth` は、`restore_scene` が `fn` を呼ぶ間だけ 1 増える。途中の行の `＞`・`＠単語`・`＠関数`・`＠＊関数` はどれも `restore_scene` を通るので、その先と、その先の最後の行の `＞` では着かない。最後の行の `＞`（`act:call`）は深さを変えないので着く。
- 再開は `init_scene` を呼ばないので着かない。手書きの `act:init_scene(SCENE)` は登録名を渡さないので着かない。
- `arrive` は、NOTIFY の要求では何もしない。`PILLAR.collect` で、倉（`STORE.scene_attrs`）からグローバルシーン自身の並びにローカルシーンの並びを重ね、打つ名前（意味を知るト書き・別名表・登録された柱）の宣言だけに絞る。値は `quoted` を見て読む。柱が 0 個で知らせの受け手も 0 なら仮置きしない。
- 仮置きした着地は `act._pillar` に着いた順に並び、着いた時の `act.token` とその末尾の位置を持つ。

**最初の 1 本まで待つ**: `ACT_IMPL.build` の頭の `PILLAR.settle` が、仮置きした着地をアクション行の在る 1 本へ差し込む。

- 1 本の最後のアクション行の位置は、`act:line()` が控えた行の頭と、`talk`・`sakura_script`・`choice`・`actor` 付きの `raw_script` のトークンの位置の大きい方である。字の有無は見ない。
- その位置より前に着いた着地と、前の 1 本から持ち越した着地（位置は先頭）を差し込む。アクション行が無い 1 本では差し込まず、着地を持ち越す。
- 間にアクション行を挟まない続きの着地の中では、同じ名前の柱は最後に着いた着地の物だけを残す。
- トークンは、`act.token` を一時の表に差し替えて `CUE.push`（登録された柱は受け手）で作り、着いた位置へ差し込む。受け手を呼ぶ間は `_call_depth` を 1 増やすので、受け手がシーンを呼んでも着かない。
- `SHIORI_ACT_IMPL.build` は `cue_marks` を `ACT_IMPL.build` の後で読むので、柱の `クリック待ち` も同じ 1 本に効く。

**確定と取り消し**: `SHIORI_ACT_IMPL.build` は、頭で `PILLAR.mark()` を取り、返す文字列が決まった後に `PILLAR.stage(self, script, mark)` で、この組み立てで差し込んだ着地にその文字列を結ぶ。空の文字列と `nil` は結ばない。チェイントークの割り込みが差し替えた時の、その act 自身の着地も結ばない。要求の出口の `PILLAR.commit_returned(req, response)`（`CUE_STATE.commit_returned` の次）が、着地を次のとおり決める。

| 着地 | 決まり方 |
| ---- | -------- |
| 文字列に結んだ着地 | `CUE_STATE.returned` が真（返した応答に文字列が入った）なら確定、偽なら取り消し |
| 差し込んだが結ばなかった着地 | 取り消し |
| まだ差し込んでいない着地 | 流れ（`STORE.co_scene` か `pasta.shiori.event.callback` の `pending` のコルーチン）が残っていれば持ち越し、残っていなければ取り消し |

**3 つの口**: 柱の働きを外から足すモジュールは、次の 3 つの口を使う。

| 口 | 働き |
| -- | ---- |
| `PILLAR.register(name, fn)` | 柱を名前で登録する。`＄` で始まる名前・選び方の予約の 6 つ（`PILLAR.SELECT_KEYS`）・意味を知るト書きの名前・別名表の名前は拒み、誤りをログに出して偽を返す。同じ名前の 2 度目は置き換え、警告を出す。`fn(act, args, ctx)` は柱の位置で呼ばれ、積んだ物が柱の位置に入る。`args` は読んだ引数の並び、`ctx` は `load`・`global`・`local_key`・`scene_name`・`local_scene_name` |
| `PILLAR.on_arrive(fn)` | 着いた時の知らせの受け手を足す。`fn(notice)` は登録した順に呼ばれる。`notice` の欄は `phase`（`"仮"`・`"確定"`・`"取り消し"`）・`id`・`global`・`local_key`・`scene_name`・`local_scene_name`・`args`・`act`。仮は `init_scene` の中で出し、確定と取り消しは要求の出口で着いた順に、仮と同じ `id` で出す。確定と取り消しの受け手の誤りはログに出し、応答を変えない |
| `PILLAR.apply(act, global, local_key)` | 読込と巻き戻しで、シーンの階層の柱を今の 1 本の末尾へ打つ。待たず、知らせない。打つのは残る命令と登録された柱だけで、受け手の `ctx` は `load`（真）・`global`・`local_key` だけを持つ。階層に無い残る命令のうち、覚えた値の在る物（対象を持つ物と `音量` を除く）を引数なしで打って止め、階層に無い登録された柱は `args` を `nil` で呼ぶ。シーンが登録に無ければ何も打たずに偽を返す |

- 知らせの受け手が 0 でも、柱と出力は変わらない。
- 受け手は複数の流れの知らせを混ぜて受けるので、`id` で仮と確定・取り消しを対にする。

### 区切りと枠

演劇と設定の 1 本は、`pasta.play`（`PLAY`）が区切り、`pasta.play_frame`（`FRAME`）が枠を付ける。作者から見た規則は [再生モード](../grammar/block-structure.md#再生モード) が正である。トークの走り方では、どちらも出力を変えない。

**走り方**: `PLAY.on_mode_arrive` は柱の着いた時の知らせ（仮）を受け、倉（`STORE.scene_attrs`）のグローバルシーン自身の並びとローカルシーンの並びから、`再生モード`・`play_mode` の最後の宣言を読んで `act._play_mode` に置く。確定した状態は `STORE.play` が持つ。

| 欄 | 意味 |
| -- | ---- |
| `mode` | 確定した走り方（起動の時は `トーク`） |
| `here` | 今のシーン（`global`・`local_key`・`scene_name`・`local_scene_name`） |
| `line` | N 行目 |
| `wait` | 待っている 1 本（`id`・`kind`・素のトークン `raw`・`！クリック待ち` の印 `marks`・その時点の外見と残る命令の写し・`here`・`line`・`mode`）。無ければ `nil` |
| `held` | 演劇中断で取っておいた演劇（前の走り方・続き・待っていた 1 本・今のシーン・イベントで着いたか（`by_event`）） |
| `checkpoint` | 確定した控え（[控えと戻り方](#控えと戻り方)）。無ければ `nil` |
| `seq` | ID の通し番号。1 本ごとに 1 増える |

どれもメモリの中だけに持ち、保存しない。

**区切る act**: `EVENT.drive` と `＊チェイントーク中断` の act が、`PLAY.drive(act)` で印を付ける。印の無い act（`get_property` の一時の列など）は区切らない。

- `ACT_IMPL.line` の頭の `PLAY.line` は、前のアクション行の 1 本を、最後の中身のトークン（台詞・選択肢・表情・待ちなど。後ろのト書き・スポット・アクター無しの `raw_script` は含めない。ただし `＞ゴースト終了` の `\-` は含める）までで切り、組み立てて `coroutine.yield` で止まる。後ろのトークン・柱の着地・クリック待ちの印は、次の 1 本へ移る。
- 継続行では区切らない。パラレルの印のある行では区切らず、次の行を同じ 1 本に入れる。
- シーンの終わりの `PLAY.finish` は、最後のアクション行の 1 本を返して止まった後、残りを待たない 1 本で返す。
- 区切る act の `＞yield` は、走り方が演劇か設定なら何もしない。トークの走り方なら、`PLAY.build_yield` がその 1 本の枠を付けて組み、止まる。

**枠**: `PLAY` は組み立ての直前に `act._play_unit`（走り方・今のシーン・N 行目・種類・形）を置く。`SHIORI_ACT_IMPL.build` は、グループ化の後で `FRAME.open` がそれを読んで枠を決め、組み立ての後の `FRAME.close` が頭と末尾の字を、文字列の最後の `\e` の手前に足す。

| 種類（`kind`） | いつ | SSP の形の末尾 |
| -------------- | ---- | -------------- |
| `click` | 選択肢の無い 1 本 | `\x\![raise,OnPlayNext,ID]`。時間があれば `\![timerraise,ミリ秒,1,OnPlayNext,ID]\x\![timerraise,0,1,OnPlayNext]\![raise,OnPlayNext,ID]`。シーンの最後のアクション行の 1 本（`PLAY.finish` が切る 1 本。枠の `last`）は、時間があれば `\_w[ミリ秒]\![raise,OnPlayNext,ID]`。続きが無く、時間のイベントの返事で `\x` を解けないためである |
| `choice` | 選択肢のある 1 本 | 足さない |
| `none` | 待たない 1 本 | 足さない |

| 形（`form`） | いつ | 組み方 |
| ------------ | ---- | ------ |
| `normal` | ふつう | 上の末尾を足す |
| `read_skip` | 演劇の既読の `click` で、既読スキップモードが入 | 頭に `\_q`、末尾は `\![raise,OnPlayNext,ID]` だけ。組み立ての設定 `no_wait` で自動の待ちを、`cue_instant = false` で瞬間の命令を出さない |
| `again` | 出し直しと演劇再開 | 待ちの素のトークン（パラレルの区間を区間の最後の表情に縮めた物）から組み直す。頭に `\_q`、`\__v[disable]` と `\__v` で囲む。自動の待ちと瞬間の命令を出さない。待ち方は今のモードで決め直す。演劇の 1 本は、既読スキップモードが入なら `read_skip` の末尾と頭にし、`\x` を出さない |
| `return` | 戻る時の 1 本目（`FRAME.return_script`）と、それを待つ間の演劇再開 | 字も `\x` も無く、末尾に `\![raise,OnPlayNext,ID]` だけを足す |

- 設定の 1 本は、頭に `\__v[disable]`、末尾の待ちの前に `\__v` を足す。
- 時間は、`！クリック待ち（ミリ秒）` の印、引数の無い印（時間を付けない）、クリック待ちモードがオートならクリック待ち時間、の順に決まる。
- 進めた続きの最初の 1 本には、形 `advance` の字を足す（SSP の形は空）。

**差し替えの口**: 後から入るモジュールは、次の口に登録する。どれも登録が無ければ SSP の形で出す。

| 口 | 働き |
| -- | ---- |
| `FRAME.define_form(name, fn)` | 形 `tail`（1 本の末尾）・`read_skip`・`advance` を差し替える。`fn(frame)` は `(末尾, 頭)` を返す。受け手が失敗したら警告を出して SSP の形にする |
| `FRAME.on_head(fn)` | 枠の頭に字を足す（`fn(act, frame)` が `frame.head` に足す）。設定の 1 本を除くすべての 1 本に渡る |
| `PLAY.on_seek(fn)` | 区切りの所で頭出しの間かを聞く。真なら 1 本を捨てて先へ走る。設定の 1 本では聞かない |
| `PLAY.on_line_start(fn)` | 新しい 1 本の持ち物（`act._play_pending`）を作った直後の知らせ。`fn(act, pending)` は `pending.checkpoint` に控えを置ける。受け手の中の `yield` は、行の頭で止まる。パラレルの印で前の 1 本に続く行では呼ばない |
| `PLAY.on_stage_start(fn)` | 走り方がトークから演劇へ確定した知らせ |

`PLAY.on_seek`・`PLAY.on_line_start` の受け手は `pcall` で包み、誤りは警告にする。

**確定**: `FRAME.close` の後の `PLAY.stage` が 1 本を仮置きし、要求の出口の `PLAY.commit_returned(req, response)`（`PILLAR.commit_returned` の次）が、`CUE_STATE.returned` で応答に入った 1 本だけを確定する。入らなかった仮置きは捨てる。

- 確定で `STORE.play` の走り方・今のシーン・N 行目を変え、待たない 1 本でなければ待ちを置く。外見と残る命令の写しは、その 1 本を確定した時点の値である。
- 演劇の 1 本が控えを持っていれば、`STORE.play.checkpoint` に置く。
- 演劇の `click` の 1 本は既読にする。演劇の未読の `click` の 1 本は、既読スキップモードを切にする。`choice` の 1 本は切にしない。出し直しと演劇再開で組み直した演劇の `click` の 1 本は既読として数え、既読スキップモードを切にしない。形 `return` の 1 本は、既読にも未読にも数えない。
- 走り方がトークに戻ると、演劇中断で取っておいた演劇を捨て、仮想ディスパッチャの時計を決め直す（`restart_timers`）。設定から演劇へ移った時も、取っておいた演劇を捨てる。
- トークから演劇へ確定すると、`PLAY.on_stage_start` の受け手へ知らせる。
- 演劇再開の 1 本を確定すると、外見と残る命令を待ちの写しへ戻す（`CUE_STATE.restore_actor`・`CUE_STATE.restore_cues`）。
- 続きがエラーで止まると、`PLAY.abort` が仮置きと待ちを捨てる。`STORE.play.checkpoint` には触れない。

**既読**: 既読は `save.pasta_read[書いた名前][N 行目の文字列] = true` で覚える。ローカルシーンの書いた名前は `グローバル・ローカル` である。既読かどうかは、組み立ての前に見る。設定の 1 本は見ない。

### 控えと戻り方

演劇の 1 本ごとの控えは `pasta.checkpoint`（`CHECKPOINT`）が取り、スロットの読込はその控えへ戻る。作者から見た規則は [スロットの保存と読込](../grammar/call-jump.md#スロットの保存と読込) が正である。スロットの関数は [スロットの保存と読込](shiori.md#スロットの保存と読込) で扱う。

| 欄 | 意味 |
| -- | ---- |
| `here` | 再生位置のシーン（`global`・`local_key`・`scene_name`・`local_scene_name`） |
| `line` | N 行目 |
| `arrived` | 着いた時に取った控えなら真。戻る所が N 行目の頭でなく、着いた時になる |
| `slot` | スロット変数の写し（`SLOT_VARS.copy`） |
| `var` | ローカル変数の写し |
| `args` | シーンの引数の写し |
| `actors` | `spots`（`STORE.actor_spots` の写し）・`looks`（`STORE.appearance.actors` の写し）・`cues`（`CUE.snapshot_actor` の写し。位置・重ね順・大きさ・透明度） |

写しは `SLOT_VARS.writable` で取り、保存ファイルに書けない値を外す。

**取る**: 控えを取るのは、区切る act で、走り方が演劇の時だけである。頭出しの印の付いた act では取らない。下書きは act の `_checkpoint` に置く。

- 着いた時の知らせ（仮）の受け手が、`line = 1`・`arrived = true` の下書きを取る。シーンの引数は知らせの `args` を `act._checkpoint_args` に覚えて写す。前の下書きと知らせの `id` を `act._checkpoint_arrival` に覚え、同じ `id` の取り消しで前の下書きへ戻す。
- `PLAY.on_line_start` の受け手が、新しい 1 本ごとに取る。1 行目で、着いた時の下書きがまだ使われていなければ、その下書きの `actors` だけを取り直して使う。ほかは新しく取る。どちらも `pending.checkpoint` と `act._checkpoint` に置く。
- 1 本の持ち物の `checkpoint` は、`unit_of` が 1 本の持ち物から unit へ、`FRAME.open` が枠へ写し、確定で `STORE.play.checkpoint` に入る（[区切りと枠](#区切りと枠)）。出し直しの 1 本は控えを持たないので、確定した控えを書き換えない。

**いちばん新しい控え**: `CHECKPOINT.latest(act)` は、着いた時の下書きがまだ 1 行目に使われていなければ、その `actors` を今の値で取り直してから、走り方（`act._play_mode`、無ければ `STORE.play.mode`）で答える。

| 走り方 | 答え |
| ------ | ---- |
| 演劇 | `act._checkpoint`、無ければ `STORE.play.checkpoint` |
| 設定 | 演劇中断で取っておいた演劇（`act._play_held_op`、無ければ `STORE.play.held`）の走り方が演劇なら `STORE.play.checkpoint` |
| トーク | `nil` |

**捨てる**: `CHECKPOINT.discard(act, reason)` は、`STORE.play.checkpoint`・act の下書き・`act._play_pending.checkpoint` を消し、`CHECKPOINT.on_discard(fn)` の受け手へ `reason`（`"clear"`・`"restore"`）を知らせる。受け手の誤りは警告にする。

**頭出しの印**: 頭出しの間は、目当てのシーンの act に `_play_seek`（`{ cp = 控え }`）が付く。`CHECKPOINT.seeking(act)` はこの印だけを見る。

- `PLAY.on_seek` の受け手が真を返すので、区切りの 1 本は `yield` せずに捨てる。
- `SHIORI_ACT_IMPL.build` は、トークンを捨てて `nil` を返す。`FRAME`・`BUILDER.build`・4 つの仮置きを通らないので、外見の記録・割り当て・残る命令・時間切れの飛び先は動かない。
- `＞スロット保存`・`＞スロット読込`・`＞スロット消去`・`＞演劇再開` は、何もせずに戻る。
- 最初の着いた時の知らせ（仮）で、書いた名前が控えと違えば `"scene"`、着いた後の走り方が演劇でなければ `"mode"` を添えて止まる。2 度目の着いた時の知らせでは `"line"` を添えて止まる。
- 控えが `arrived` なら、最初の着いた時の知らせの受け手の中で止まる。そうでなければ、`on_line_start` で `pending.line` が控えの N 行目になった受け手の中で止まり、`pending.checkpoint` と `act._checkpoint` に控えをそのまま置く。
- 止まる所では、局所の印 `SEEK_STOP` を `yield` する。続きのイベントで再開されたら、再開した要求を `act._resume_req` に置いて先へ進む。

**戻り方**: `CHECKPOINT.restore(act, cp)` は、呼んだシーンのコルーチン（A）の中で、目当てのシーンの新しいコルーチン（B）を頭出しで N 行目まで走らせる。

```text
CHECKPOINT.restore(act, cp)
 1. シーンのコルーチンの外・区切らない act・組み立てを差し替えた act・NOTIFY の要求 → return nil, "notify"
 2. co = SCENE.co_exec_registered(cp.here.global, cp.here.local_key)、無ければ return nil, "scene"
 3. 1 行ずつの走り方なら PLAY.flush(act)               前の 1 本を先に返して止まる
 4. before = スロット変数・スロット変数でないグローバル変数・STORE.last_global_scene の写し
    SLOT_VARS.restore(cp.slot)
 5. B の act を作る                                    var は控えのローカル変数、走り方は PLAY.mode_for_restore(nil)、
                                                       PLAY.drive、_play_seek = { cp = cp }
    co を B の act と控えの引数で再開し、SEEK_STOP が来るまで引数なしで再開し直す
                                                       再開のたびに CALLBACK.discard_staged()
 6. 失敗 → before を戻し、return nil, 理由, 文言       エラーか 10000 回を超えた → "error"
                                                       SEEK_STOP の前に終わった → "line"
 7. 成功 → スロット変数と B.var を控えの値へ置き直し、スロット変数でないグローバル変数を before へ戻す
           B の印と着地を消す・CHECKPOINT.discard(act, "restore")・CALLBACK.pending を空にする・
           CHOICE_TIMEOUT.take()・act._play_held_op と act._on_speech を消す
 8. トークの走り方で、前の字があれば \x を積む
 9. 画面のトークンを積む・PILLAR.apply(act, cp.here.global, cp.here.local_key)
10. first = FRAME.return_script(act, {}, cp.here, cp.line, cp)
11. 並びに居ないアクターの外見の記録を控えの値へ戻す
12. act._stage_resume = { co = co }・coroutine.yield(first)   A には戻らない
```

- 7 で `B.var` の表を取り替えないのは、生成コードがローカル変数の表を手元に持つためである。頭出しの着地（`_pillar`）は捨て、柱は 9 で打ち直す。
- 8 の `\x` を成功の後に積むのは、失敗した時に残さないためである。
- 10 の 1 本目は形 `return` の枠で、字も `\x` も無く、末尾で `OnPlayNext` を起こす。書く物が無くても、続きのイベントを付けた文字列を返す。値なしを返すと、出口が A を再開してしまうためである。確定で `STORE.play.checkpoint` が `cp` になる。
- 出口の後、`PLAY.after_drive` が `_stage_resume` の B を `STORE.co_scene` に置く。続きのイベントで B は止まった受け手から先へ進み、N 行目の 1 本は `cp` を控えに持つ。
- 失敗しても、頭出しで走った作者の Lua の外への働きと、抽選の位置は戻らない。

#### 戻る時の画面

戻る時の画面は、柱のほかの次のトークンである。読込の 1 本目と、控えのある時の `＞演劇再開` が積む。`＞演劇再開` が呼ぶ `CHECKPOINT.push_screen(act, cp)` は、トークンを積んだ後に、並びに居ないアクターの外見の記録を戻す。

- `clear_spot` と、控えの並びの `spot`（スポットの順、同じスポットは名前の順）。
- 並びのアクターごとに、`APPEARANCE.write_all(STORE.appearance, アクター, スポット, 控えの looks)` のタグ列を、そのアクターの `sakura_script` として積む。
- 位置・大きさ・透明度・重ね順は、アクターの残る命令の確定した値を控えの `cues` に一時差し替えて（`CUE.restore_actor`） `CUE.push_actor_state(act, アクター, spots)` で積み、今の値へ戻す。アクターは控えの並び、続けて今と控えの値だけに在るアクターと割り当てに在るアクター（名前の順）である。
- `spots` を渡すと、`CUE.push_actor_state` はアクターごとに重ね順の `quiet` のトークンを積み、重ね順を出す 1 人を控えの並びから選ぶ。
- 控えに値の無い大きさ・透明度は 100、重ね順は既定で書く。位置は SSP の正典に既定へ戻すタグが無いので、控えに値が無ければ書かない。

`APPEARANCE.write_all(state, actor, spot, look)` は、表情（`look.surface`、無ければ既定）と、カテゴリごとの着せ替えの並びを全部書く。今のスポットで付いていて戻り先で付いていない部品は値 0 で書く。戻り先のカテゴリが全脱衣か不明なら、今だけ付いている部品の 0 を書かない。状態は変えない。

並びに居るアクターの外見の記録は、積んだタグを組み立てが観測して控えの値になる。並びに居ないアクターはタグを出さないので、`STORE.appearance` の `actors` を控えの `looks` の値へ直に書き換え、控えに無ければ記録を消す。`last_spots` も消す。残すと、同じスポットで話し始めた時に続けて話していると見なされ、復旧のタグが出ない。

書き換える時点は、戻り方で違う。

- スロット読込は、1 本目の組み立ての後に書き換える。1 本目に入る読込の前の台詞を、読込の前の外見で出すためである。その台詞の組み立ても `actors` と `last_spots` を書くので、後で書き換える。
- `＞演劇再開` は、組み立ての前に書き換える。出し直す 1 本が同じ組み立てに入るので、先に戻さないと、復旧のタグが控えの値にならず、その 1 本の指定も消える。

### さくらスクリプトの後処理

`talk_to_script(actor, talk, column, line_ends)` は、`talk` が `nil` か空文字列なら空文字列を返す（`column` は書き換えない）。それ以外は次の順に処理する。

1. **ウェイト値の決定**: `actor` が表なら、その直下の `script_wait_normal`・`script_wait_period`・`script_wait_comma`・`script_wait_strong`・`script_wait_leader` を整数として読み、読めないキーは登録時の既定値（`[talk]` の値、無ければ `TalkConfig` の既定値）を使う。行末のキー（`script_wait_*_eol`）も同じ読み方で読み、読めないキーは `[talk]` の値、それも無ければ値なし（`None`）とする。表でなければ既定値だけを使う。
2. **トークナイザ**: 文字列を先頭から走査する。`\` の位置で `SAKURA_TAG_PATTERN` に一致すれば、その一致を 1 つの単位として `TokenKind::SakuraScript` のトークンにし、そうでなければ 1 文字を `CharSets::classify` で分類する（下の [単位と文字の分け方](#単位と文字の分け方)）。
3. **行末の読み取り**: `line_ends` が表なら項目を `LineEnd` にする（範囲の外の `pos` は捨てる）。`nil` なら、`Token::shows_text` が真の最後のトークンを行末とし、その直後が `\_w[…]` のタグなら作者の待ちとする（`default_line_ends`）。
4. **ウェイト挿入**（`insert_waits`）: 効く行末には [行末の待ち](#行末の待ち) の計画を当てる。それ以外は次のとおりである。単位（タグ・エスケープ・囲み）と行末禁則の文字はそのまま出力する。一般の文字とリーダーはトークン（クラスタ）1 つごとに `\_w[値 - 50]` を 1 つ後ろに付ける（`append_with_wait`）。クラスタの途中には付けない。句点・読点・強調・行頭禁則は連続する並びとしてためておき、並びが途切れたところで、並びの中の最大値から 50 を引いたウェイトを 1 つだけ付ける（行頭禁則の文字は自分の値を持たず、並びを延ばすだけである）。計算したウェイトが 0 以下なら付けない。
5. **改行の規則の読み取り**（`read_actor_break`）: `actor` が表で、`budoux` が表なら整数の配列として読む。それが空でないときだけ、`budoux_newlines`（数値。`nil` なら無し）と `budoux_jump`（表なら整数の配列、表でなければ空）を読む。`budoux_newlines` から改行の文字列を作る（`newline_for_ratio`。100 倍して切り捨てた `N` が 100 か、値が無ければ `\n`、それ以外は `\n[N]`）。
6. **budoux 改行**: `budoux` が空でない配列か、`column` が表なら、ウェイト挿入後の文字列に `break_lines_impl` を適用する。`column` が表ならその `line`・`width`・`jump` を始めの状態として読み（無いフィールドは 1・0・偽）、無ければ新しい状態（`Column::default()`）から数える。適用が終わった後にだけ、終わりの状態を `column` に書き戻す。どちらでもなければ、ウェイト挿入後の文字列をそのまま返す。

ウェイト挿入の例を示す。`insert_waits` の入力はトークンの列で、出力は 1 本の文字列である。

```text
ウェイト値  normal = 100、period = 1000、comma = 500、strong = 500、leader = 200

あ。              → あ\_w[50]。\_w[950]
……              → …\_w[150]…\_w[150]          リーダーは 1 つごと
」」」！？。、    → 」」」！？。、\_w[950]        並びの最大値（句点の 1000）から 1 つだけ
「あ              → 「あ\_w[50]                   行末禁則の「 には付けない

ウェイト値  normal = 50（既定）

あ                → あ                            50 − 50 = 0 なので付けない

ウェイト値  normal = 90、strong = 750、行末の strong = 1200

雨？雨？（2 つ目の ？ が行末）  → 雨\_w[40]？\_w[700]雨\_w[40]？\_w[1150]
```

#### 単位と文字の分け方

トークナイザが文字として読む「1 文字」は拡張書記素クラスタ（見た目の 1 文字）である。`🙆‍♀️` のような組み合わせの絵文字、結合文字の付いた文字、`ｶﾞ` のような半角カナと半角の濁点の並びを含む。

- 切り出しは `tokenizer.rs` の `next_cluster` が行う。クラスタの 2 つ目以降のコードポイントに `\` があればその手前で切り、単位の `\` をクラスタに含めない。
- `classify(&str)` は、クラスタの全体で優先順に全種類の集合を引き、どれにも当たらなければ先頭のコードポイントで同じ順に引く。2 つ目以降のコードポイントでは引かない。
- 集合（`CharSets` の各フィールド、`HashSet<String>`）は、`chars_*` の文字列をクラスタに分けた項目と、各コードポイントの項目の和である。
- 分類の優先順は句点・読点・強調・リーダー・行頭禁則・行末禁則で、どれにも当たらなければ一般の文字である。

`SAKURA_TAG_PATTERN` は次の 3 つの選択肢を持ち、左の選択肢を優先する。

1. 囲み: `\_?` から次の `\_?` まで（最短一致）と、`\_!` から次の `\_!` まで。`(?s)` を付けてあるため、途中に改行文字があっても読みは変わらない。
2. エスケープ: `\\` と `\%`。
3. タグ: `\` に続けて、`s`・`p`・`b` と数字 1 桁（0〜9）、`w` と数字 1 桁（1〜9）、または `_` 0〜2 個と名前の 1 文字（`[0-9A-Za-z!+*?&-]`）。最後の形だけが、直後の `[` から始まる引数を取れる。引数は `,` で区切った並びで、引数の中では `\` と続く 1 文字を組として読み、引数の先頭の `"` から次の `"` まで（中の `""` は 1 文字）を引用として読む。エスケープも引用もされていない `]` で閉じ、閉じなければ名前までがタグになる。

一致の境目は次のとおりである。

| 入力 | 読み方 |
| ---- | ------ |
| `\nHello`・`\n!?` | 名前の後ろの文字は一致に入らず、通常の文字として分類する。`\n` と `Hello`、`\n` と強調の `!?` になる |
| `C:\\new` | エスケープはタグより先の選択肢なので、`\\` と `new` の文字になる。`\n` のタグにはならない |
| `\あ`・末尾の `\` | どの選択肢にも一致しない `\` は、1 文字として分類する |

- ウェイト挿入（`wait_inserter.rs` の `append_with_wait`）は、テキストがちょうど `\` のトークンの直後にウェイトを入れない（入れると `\\` のエスケープになるため）。
- 囲みは、1 回の `talk_to_script` に渡したテキストの中でだけ読まれる。
- 単位はすべて `TokenKind::SakuraScript` であるため、ウェイトは付かず、budoux 改行の幅にも数えない。

#### budoux 改行の手順

`break_lines_impl(文字列, 改行の規則, 行の状態, タグの正規表現, パーサ)` は、改行の規則 `BreakRule`（`widths`・`jump_widths`・`newline`）に従って改行を入れ、行の状態 `Column`（`line`・`width`・`jump`）をその場で書き換える。

1. タグの正規表現（`talk_to_script`・`break_lines` からはトークナイザの `SAKURA_TAG_PATTERN`。一致した単位は、タグ・エスケープ・囲みのどれでもタグとして扱う）で文字列を「先頭のタグ列」と「本文の文字と、その直後に続くタグ列の組」の並びに分ける。
   - 本文の文字は、トークナイザと同じ `next_cluster` で切り出したクラスタである。
   - 幅は局所関数 `cluster_width` で数える。1 コードポイントのクラスタはその文字の東アジアの幅（`UnicodeWidthChar::width_cjk`）、`\r\n` は 0、それ以外は文字列の東アジアの幅（`UnicodeWidthStr::width_cjk`。`🙆‍♀️` は 2）である。
   - 分けるときに、単位ごとに行の動き（`ColumnMove`）を見分けて記録する。`\n` ちょうどと `\n[` で始まる単位は `Next`（次の行）、`\c` ちょうどの単位は `First`（最初の行）、`\_l[` で始まる単位は `Jump`（飛ぶ）で、ほかの単位は行を動かさない。囲みとエスケープは単位の先頭が違うため、中に `\n` などがあっても動かない。
2. 先頭のタグ列の動きを順に当てる。`Next` は `line` に 1 を足し、`First` は `line` を 1・`jump` を偽にし、`Jump` は `jump_widths` が空でなければ `line` を 1・`jump` を真にする（空なら `line`・`jump` を変えない）。どの動きも `width` を 0 にする。
3. `widths` が空か本文の文字が無ければ、本文の文字の幅を `width` に足しながら各文字の後ろの動きを当てるだけで、入力をそのまま返す（`budoux` の無いアクターでも行の状態は進む）。
4. 本文の文字だけをつないだ文字列を budoux で語に分け、語ごとに改行位置を決める。
   - budoux の区切りのうち、文字の先頭に当たるものだけを語の境界にする。文字の途中の区切りは捨てて前後を 1 語にする（クラスタの途中では改行しない）。
   - 語を、後ろに行の動きがある文字の所で「かけら」に割る。
   - 語の頭のかけらは、`width` が 0 でなく、かけらの幅（局所関数 `cluster_width` の和。全角は 2）を足すと今の行の上限を超えるときに、その前を改行位置にして `Next` を当てる。
   - かけらの幅を `width` に足し、かけらの最後の文字の後ろの動きを順に当てる。タグの後ろのかけらは行の頭なので、幅を足すだけである。
   - 1 語だけで上限を超える場合は改行しない。
5. 今の行の上限は、`jump` が真で `jump_widths` が空でなければ `jump_widths`、それ以外は `widths` の `line` 番目の値で、配列の最後の値がそれ以降の行に使われる。
6. 改行位置の直前の文字が、後ろに単位の無い単独の `\` なら、改行位置をその `\` の前へ移し（`\` は新しい行に数え直す）、`\` が行の頭にあるなら改行しない（`\` の直後に改行を入れると `\\` に読まれるため）。
7. 先頭のタグ列を出力し、各文字の前に必要なら `newline` を、各文字の後ろにその文字に続いていたタグ列を出力して組み立て直す。タグは幅に数えず、途中に改行が入ることもなく、元の相対位置に残る。

行の状態を持ち越して 2 回呼ぶ例を示す。幅の並びは `{4, 20}`（1 行目は 4、2 行目以降は 20）で、改行の文字列は `\n` である。

```text
呼び出し  入力              出力                 終わりの行の状態
1 回目    今日は            今日は               line = 1、width = 6
2 回目    いい天気ですね    \nいい天気ですね     line = 2、width = 14
```

- 1 回目は `width` が 0 から始まる。`今日は` は 1 語で、1 語だけで上限の 4 を超えても改行しない。
- 2 回目は `width` が 6 から始まる。最初の語を足すと 1 行目の上限 4 を超えるので、その前で改行する。2 行目の上限は 20 なので、残りは 1 行に収まる。

`break_lines(text, widths)` は同じ `break_lines_impl` を、ウェイト挿入なし・新しい行の状態・`newline` が `\n`・`jump_widths` が空で呼ぶ関数で（`break_fresh`）、組立の経路からは使われない（利用者が `scripts/` から呼ぶための関数である）。

### アピアランスの観測と復旧

外見状態は `actors`・`spots`・`owners`・`last_spots` を持つ表である。SHIORI 用の ACT では `crates/pasta_lua/pasta_scripts/pasta/store.lua` が同じ形の表を `STORE.appearance` として作り（初期化時と reset 時）、ビルドをまたいで保持する（永続化の対象ではない）。`BUILDER.build` に `nil` が渡されたときは、そのビルドの中だけの空の状態を使う。

| フィールド | 中身 |
| ---------- | ---- |
| `actors[アクター名]` | アクターが自分の発話で出力した外見の記録。`surface`（ID の文字列）、`binds`（カテゴリ → パーツ → `0`・`1`。カテゴリが不明なら `false`）、`order`（カテゴリ → パーツを記録した順の配列） |
| `spots[スポット]` | スポットに表示中と推定される外見。`surface` と、`binds`（カテゴリ → パーツ → `0`・`1`・不明の `false`。パーツ名 `""` はカテゴリ全体の値） |
| `owners[スポット]` | そのスポットで直前に切り替えの出力をしたアクター名 |
| `last_spots[アクター名]` | そのアクターが直前に切り替えの出力をしたスポット |
| `detached` | スコープ切替タグを観測してから次の `restore` までの間だけ真 |

`APPEARANCE.observe(state, actor, spot, text)` は、後処理済みの出力文字列を読むだけで書き換えない。`text` を左から走査して単位を読み、タグを拾う。

単位の読み取りは `tag.rs` の `tag_at` が行い、`APPEARANCE.tag_at` として Lua の殻にも出している。字の判定・`\c` の読み取り・見た目の観測・装いの出し直しは、どれもこの 1 つの読み取りを使う。`tag_at(s, i)` は位置 `i` の `\` から始まる単位を読み、名前（`\` を除く。数字付きの形は `s3` のように数字を含み、囲みは `_?`・`_!`）、引数（角括弧の中身。無ければ `nil`）、単位の直後の位置、囲みの中身（囲みのときだけ）を返す。エスケープと単位にならない `\` は名前を `nil` で返し、直後の位置はそれぞれ 2 文字後と 1 文字後になる。読み方は `SAKURA_TAG_PATTERN`（[さくらスクリプトの後処理](#さくらスクリプトの後処理)）から作った正規表現 1 つで決まり、左から 1 回読むだけで後戻りしない。

観測は名前を持たない単位を読み飛ばすため、エスケープはタグとして読まれず、エスケープの後ろの文字もタグの一部にならない（`\\s[5]`・`\%s[5]` はサーフェス変更ではない）。囲みは名前 `_?`・`_!` の 1 つの単位として読み飛ばし、中のタグを観測しない。拾ったタグは、読み取った名前との正確な一致で次の 3 種類に分類し、それ以外は無視する。

- サーフェス変更: `\s[ID]` と `\sN`（N は 1 桁の数字）。空の ID は無視する。
- スコープ切替: `\0`・`\1`・`\h`・`\u`、`\p[N]`、`\pN`。
- 着せ替え: `\![bind,…]` と `\![bind-noevent,…]`。引数は `,` の単純な分割で「カテゴリ・パーツ・値」として読み、`"` か `\` を含む引数とカテゴリ名が空の引数は解釈できないものとする。

拾ったタグの記録は、観測の状態で分かれる。

| 状態 | 記録 |
| ---- | ---- |
| `actor` が `nil`（アクター未指定の生さくらスクリプト）か、`detached` が真 | 分類に当たるタグが 1 つでもあれば `spots` を空にする（全スポットを不明にする）。アクターの記録は変えない |
| それ以外 | サーフェス変更は、アクターとスポットの両方の `surface` に出現順で上書きする。着せ替えは、アクターとスポットの `binds` に記録する。スコープ切替に当たった時点で `spots` を空にして `detached` を真にし、残りを読まない |

- DSL ではタグごとに別のトークンになるため、`detached` は同じビルドの後続の観測も止める。
- 着せ替えの値のうちトグル・カテゴリ単位の指定・`0`・`1` 以外の値をどう記録するか（不明とするか）は、[記録できない指定](../grammar/actor-dictionary.md#記録できない指定) の規則を `appearance/observe.rs` の関数（`bind_value`・`record_bind`・`reset_category`）と `appearance/mirror.rs` の `spot_after_wear` が実装している。

`restore(state, actor, spot, tokens)`（`APPEARANCE.restore` と同じ）は、アクターの切り替えのたびに `\p[spot]` の直後へ出力するタグ列を返す。

1. `detached` を解除する（`\p[spot]` の出力でスコープ切替の影響は終わる）。
2. `owners[spot]` が自分で、かつ `last_spots[自分]` が `spot` なら、同じアクターの継続として空文字列を返す。いずれにせよ `owners[spot]` を自分にする。アクターに名前が無いときも空文字列を返す。
3. `last_spots[自分]` を `spot` にし、グループの内側のトークンから先頭のタグ列（最初の `\` 以外の文字・エスケープ・単位にならない `\`・中身が空でない囲み・スコープ切替タグ・`raw_script` まで）にあるサーフェス変更と着せ替えを集める（`leading_tags`）。`talk` のテキストも走査するのは、`＠単語` の参照が `\s[ID]` に展開されて `talk` に結合されるためである。
4. サーフェスの復旧（`restore_surface`）: アクターの記録の `surface`、無ければ pasta.toml の `surface`（数値か空でない文字列のときだけ）を既知のサーフェスとする。既知のサーフェスがあり、スポットの `surface` と異なり、先頭のタグ列にサーフェス変更が無いときだけ `\s[ID]` を返し、スポットの `surface` を更新する。
5. 着せ替えの復旧（`restore_dressup`）: pasta.toml の `dressup` のカテゴリとアクターの記録のカテゴリの和集合をバイト順に並べ、カテゴリごとに既知の着せ替えを求める。
   - 全脱衣を記録していれば、全脱衣 → 記録したパーツ（記録した順）である。
   - そうでなければ、既定のパーツ（パーツ名順・記録で上書きされたものを除く）→ 記録したパーツ（記録した順）である。
   - アクター側でカテゴリが不明なら空になり、そのカテゴリは復旧しない。
   - スポットの実効値と 1 つでも食い違う（または全脱衣したアクターでスポット側に他のパーツが残る）カテゴリだけを、`\![bind-noevent,カテゴリ,パーツ,値]` の並びで丸ごと返し、スポットの `binds` を観測と同じ規則で更新する。
   - 先頭のタグ列でパーツと値を明示した bind があれば、そのパーツは出力しない。

サーフェスの復旧タグが先、着せ替えの復旧タグが後に並ぶ。`restore` が更新するのはスポット側と `owners`・`last_spots` だけで、アクターの記録は変えない。

2 人が同じスポット 0 を使う例を示す（`spot_newlines = 1.5`）。

```text
グループ化トークン
  さくら     talk "\s[0]A1"
  うにゅう   talk "\s[10]B1"
  さくら     talk "A2"

出力
  \p[0]\s[0]A1\p[0]\n[150]\s[10]B1\p[0]\s[0]\n[150]A2\e
```

3 つ目のグループの頭で、スポット 0 に出ているのはうにゅうの `\s[10]` である。さくらの記録は `\s[0]` で、`A2` の先頭にサーフェス変更が無いので、`\p[0]` の直後に `\s[0]` を復旧する。

### 装いの出し入れ

アクターの装いは、そのアクターの表の `font` が空でない文字列のときだけ有効である。`font` は pasta.dll の読み込みで、`pasta.toml` に書いた表から検査済みのタグ列（`font = { color = "90,110,140", bold = true }` なら `\f[color,90,110,140]\f[bold,1]`）に置き換えてある（[ローダ自己展開とモジュール解決](loader.md#設定読込)）。`font` の無いアクター、空の表を書いたアクター（タグ列が空文字列になる）、`act:actor_proxy` が作るその場限りのアクターは、装いの無いアクターである。`actor_style.rs` は 12 個の属性も値の変換も知らず、出来上がったタグ列をいつ出すかだけを決める。

組立は呼び出しのたびに装いの状態（`STYLE.new` と同じ形の表）を作り、ビルドの終わりで捨てる。`STORE` には置かない。SSP 2.9.18 は次のスクリプトで装いを既定の表示に戻すため、装いはビルドをまたがない。

| フィールド | 中身 |
| ---------- | ---- |
| `used[スポット]` | このビルドで切り替えにそのスポットを使い、`\c` で消していないか |
| `styled[スポット]` | このビルドでそのスポットに装いのタグを出し、`\c` で消していないか |
| `any` | このビルドで装いのあるアクターが切り替えに現れたか |

スポットの状態は `used` と `styled` の組で 3 つに分かれる。Fresh（このビルドで未使用、または `\c` の後）、UsedPlain（使ったが装いを付けていない）、Styled（装いを付けた）である。`STYLE.switch(state, actor, spot)` は、切り替え先のスポットの状態とアクターの装いの有無で、次の表のタグを返す。

| 切り替え先のスポットの状態 | 装いのあるアクターへ | 装いの無いアクターへ |
| -------------------------- | -------------------- | -------------------- |
| Fresh | 装いのタグだけ | 空文字列 |
| UsedPlain | `\f[default]` ＋ 装いのタグ | 空文字列 |
| Styled | `\f[default]` ＋ 装いのタグ | `\f[default]` |

返した後、`used[spot]` を真にし、装いのあるアクターなら `styled[spot]` と `any` も真にする。UsedPlain で装いのあるアクターへ替わるときに `\f[default]` を出すのは、前の話者が台詞に書いた `\f[…]` を切り替え先の装いに持ち越さないためである。切り替えは `last_actor` と別のアクターのときだけ起きるので、同じアクターが話し続ける間は何も出さない。状態をスポットごとに持つのは、SSP 2.9.18 がスコープごとに装いを保ち、別のスコープへ移っても装いが移らないためである。そのため別のスポットへ移るときに戻すタグは出さない。

`STYLE.through(state, actor, spot, s)` は、内側のトークンの種類ごとの出力の文字列（`talk`・`sakura_script` なら後処理済みの文字列）を受け取り、次のように返す。最上位の `raw_script` は通さない。

- `any` が偽か、グループのアクターが `nil` なら `s` をそのまま返す。
- `s` を単位ごとに左から読み、引数の無い `\c` と `\x` を探す。エスケープと囲みの中はタグとして読まない。引数のある `\c[…]`・`\x[noclear]` などは数えない。
- 装いのあるアクターなら、見つけた `\c`・`\x` の直後に装いのタグを差し込む。状態は Styled のままにする。`\x` を見つけたときは、その後の字がスコープ 0 に出ることがあるため、`used[0]`・`styled[0]` も真にする。
- 装いの無いアクターなら、文字列は変えず、`\c` を見つけたときにそのスポットの `used`・`styled` を偽にする（Fresh に戻す）。`\x` では状態を変えない。
- 返す文字列は、`s` の文字を消さず並べ替えず、タグを差し込んだだけのものである。

SSP 2.9.18 は、引数の無い `\c` の後の字を既定の表示で出す（装いが外れる）。装いの無いアクターの `\c` で Fresh に戻すのはこのためである。`\x` も全スコープの吹き出しを消してスコープを `\0` に戻し、その後の字を既定の表示で出す。そのため、装いのあるアクターでは `\x` の直後に必ず出し直し、スポット 0 も装い付きとみなす。`clear` トークンも種類ごとの出力が `\c` なので、同じ規則で扱われる。`clear_spot` トークンでは装いの状態を戻さない（吹き出しは消えないため）。

装いのタグと、字の判定・改行・立ち絵の復旧との順序は次のとおりである。

- 切り替えの出力は `\p[スポット]` → 立ち絵の復旧タグ → 戻すタグと装いのタグの順に並ぶ。段落区切りの改行（`\n[N]`）は、その後の字を出すトークンの直前に出るので、必ず装いのタグより後になる。
- 字の判定（`emits_text`・`text_parts`）と `\c` の読み取りは、`STYLE.through` に通す前の変換前のテキストに対して済んでいる。差し込んだ装いのタグは字に数えず、段落区切りと選択肢の前後の行の区切りの判定を変えない。
- 復旧タグは `APPEARANCE.restore` が先に返し、装いのタグはその後に `STYLE.switch` が返す。復旧の判定（先頭のタグ列）はグループの内側のトークンを読むので、装いのタグの影響を受けない。
- 片を `put` と `put_raw` のどちらで足すかは、`STYLE.through` に通す前の文字列で決める。話者の切り替えの装いのタグは `put` を通るので、前の出力の単独の `\` に食われない。
- `STYLE.through` で差し込んだタグは、`APPEARANCE.observe` にもそのまま渡る。`\f` は観測の分類に当たらないため、外見の記録は変わらない。

## 境界の受け渡し

| 境界 | 経路 | 渡すもの | 所有 |
| ---- | ---- | -------- | ---- |
| シーン関数 → ACT | ACT のメソッド | トークンの表 | `act.token` が所有し、`build` で取り出して空にする |
| `pasta.act` → `pasta.shiori.act` | `ACT_IMPL.build` の戻り値 | グループ化トークンの列（0 件なら `nil`） | 呼び出し側が受け取り、`BUILDER.build` に渡す |
| `pasta.shiori.act` → `sakura_builder` | `BUILDER.build` の引数 | グループ化トークン、`{ spot_newlines, choice_newlines, after_choice_newlines, line_newlines }`、`STORE.actor_spots`、`STORE.appearance` | `actor_spots` と `appearance` は `STORE` が所有し、ビルダーがその場で書き換える |
| `sakura_builder` → Rust | `_internal.build` | グループ化トークン、設定、`STORE.actor_spots`、`STORE.appearance`、`build_env` が集めた値の表 → 文字列、警告の並び、作者の関数が投げた値 | `actor_spots` と `appearance` は `STORE` が所有し、Rust がその場で書き換える。集めた値の表は殻が所有し、Rust は読むだけ。警告とエラーは Rust が返し、殻がログと投げ直しにする |
| Lua → Rust | `@pasta_sakura_script` の `talk_to_script` | アクターの表（またはそれ以外の値）、テキスト、行の状態の表、行末の表（`{ pos, author_wait }` の並び） → 後処理済みの文字列 | Rust はアクターの表を呼び出しのたびに読むだけで、保持も変更もしない。行の状態の表は呼び出し側が所有し、Rust は変換が成功した後にだけ `line`・`width`・`jump` を書き換える。行末の表は呼び出し側が作り、Rust は読むだけ |
| 組立 → 作者の関数 | `CUE.define_format` で定義した書式の関数（`pcall` の下で呼ぶ） | cue のトークンと文脈 → 文字列 | 作者の関数がある cue だけ。組立の中で Rust が呼ぶ Lua の関数はこれだけで、中で `coroutine.yield` するとエラーになる |
| Rust の内部 | `register` が作るクロージャ | `SakuraScriptState`（トークナイザ・既定のウェイト値・budoux のパーサ） | `Arc` でクロージャが所有する。VM を作るたびに `register` が `TalkConfig` から作り直す |
| 組立 → `appearance/` | `observe`・`restore` | 外見状態の表、アクター、スポット、出力した文字列またはグループの内側のトークン | 状態の表は `STORE` の所有で、`appearance/` がその場で書き換える。文字列とトークンは読むだけ |
| ローダ → 組立 | アクターの表の `font`（`@pasta_config` の `actor."名前".font`） | 検査済みのタグ列（文字列） | 読み込みで作られ、組立と `actor_style.rs` は読むだけ |
| 組立 → `actor_style.rs` | `switch`・`through_bytes` | 装いの状態の表、アクター、スポット、変換後の文字列 → 戻すタグと装いのタグ、または出し直しを差し込んだ文字列 | 状態の表は組立が呼び出しごとに作って所有し、`actor_style.rs` はその場で書き換える。文字列は読むだけで、新しい文字列を返す |
| 組立・`actor_style.rs`・`appearance/` → `tag.rs` | `tag_at` | 文字列（変換前のテキストまたは変換後の出力）と位置 → 単位の名前・引数・直後の位置・囲みの中身 | 状態を持たない読み取りで、文字列は読むだけ |
| `pasta.shiori.act` → 呼び出し側 | `build` の戻り値 | さくらスクリプト文字列 | `act:yield()` などが `coroutine.yield` で渡す（[ランタイム実行モデル](execution-model.md#イベントからシーンへ)） |

## 不変条件と制約

- 後処理（ウェイト挿入と budoux 改行）は、`talk`・`sakura_script` のトークンごとに組立の途中で適用される。組み立て終わった文字列に後から適用する処理は無い。
- 後処理は入力の文字とタグを並べ替えず、`\_w[…]` と改行（`\n` または `\n[N]`）を挿入するだけである。タグの文字列はそのまま残る。
- 行末のキーが 1 つも効かないアクターでは、`plan_line_ends` が空の計画を返し、`insert_waits` は行末を見ずに行末の無いときと同じ経路を通る。行末のキーを書かないゴーストの出力は、行末を渡しても変わらない。
- 行末の待ちは、行の途中の待ちの位置と値、`line_newlines`・budoux・話し手の切り替え・選択肢の前後の改行を変えない。`find_line_ends` は読むだけで、組立の状態を変えない。
- 見える字の判定は `tag.rs` の `shows_of` の 1 か所にある。組立の `read_unit` も、`talk_to_script` の 4 つ目の引数を省いたときの既定に使う `Token::shows_text`（`tokenizer.rs`）も、これを使う。
- 後処理の設定は 2 か所から来る。文字の集合とウェイトの既定値は `register` の時点の `TalkConfig` で固定され、トークナイザの正規表現も登録時に 1 度だけコンパイルされる。アクター別のウェイト値と改行の規則（`budoux`・`budoux_newlines`・`budoux_jump`）は `talk_to_script` の呼び出しのたびにアクターの表から読む。
- budoux の行の状態（`columns`）を動かすのは、次のものだけである。表情・ウェイト・`choice_timeout`・`raw_script`・`choice`・`cue` は動かさない（`raw_script` のテキストの中の `\c` と、選択肢の表示の文字は数えない）。そのため、`sakura_script` や表情で区切られた `talk` も、同じスポットでは前の `talk` の終わりの行と字数を引き継ぐ。
  - `talk_to_script` に渡したテキストの中の、行を動かす単位（`\n`・`\n[…]`・引数の無い `\c`・`\_l[…]`）。作者が書いたタグも、単語や関数が返して `talk` に結合されたタグも、`sakura_script` のテキストの中のタグも同じに読む。
  - 組立が出す区切り（`put_break`。1 行）、`newline`（`n` 行）、`clear`（最初の行に戻す）、`clear_spot`（全スポットの状態を捨てる）。
- `budoux` の無いアクターの `talk`・`sakura_script` も、行の状態を進める（改行は入れない）。同じスポットで相手役が `\n`・`\c` を書いたときに、行の番号がずれないためである。
- 列を動かす単位の判定は `tag.rs` の `column_move_of` の 1 か所にある。組立の `next_column`・`first_column` も、行の改行の差し込みも、budoux 改行（`line_breaker.rs`）も、これで分けた動き（`ColumnMove::Next`・`ColumnMove::First`・`ColumnMove::Jump`）を使う。
- SSP が自分で折り返した分（1 語で上限を超えた行、`budoux` の無いアクターの台詞）は行の状態に入らないため、実際の行とずれうる。
- 単位（タグ・エスケープ・囲み）はどれも budoux 改行の幅に数えない。エスケープと中身のある囲みはバルーンに字を表示するが、ほかのタグと同じく幅 0 として扱われる。そのため囲みが長いと、その行は幅の上限を超えることがある。
- `budoux` の配列に整数にできない要素があると `talk_to_script` は Lua のエラーになる。`budoux` が空でない配列のときは、数値にできない `budoux_newlines` と、整数にできない要素のある `budoux_jump` も同じくエラーになる。ウェイトのキーは読めなければ既定値になる。
- アクター未指定のグループ（出力の先頭と `clear_spot` の後で、発言より前に積んだ表示制御など）の出力は、スコープ切替タグを伴わないため、その時点のスコープに効く。その出力にサーフェス変更などの分類に当たるタグがあれば全スポットが不明になり（[アピアランスの観測と復旧](#アピアランスの観測と復旧)）、次の発言者の切り替えで復旧タグが出ることがある。
- ビルドをまたいで残るのは、`STORE` が持つ `actor_spots` と外見状態だけである。組立の状態（`last_actor`・`spot_has_text`・`pending_break`・`spot_tail`・`columns`）と装いの状態は、ビルドごとに作り直す。そのため、段落区切り・選択肢の前後の区切り・budoux の行の状態・装いは 1 回の出力の中だけで判定され、外見の復旧はトークをまたいで判定される。
- `clear_spot` は `actor_spots` を表ごと差し替えず、エントリを 1 つずつ消す。`STORE.actor_spots` と同じ表を指し続けるためである。外見状態は `clear_spot` では消さない。
- アピアランスは pasta 自身が出力した文字列だけを観測する。ベースウェア側だけで起きた外見の変化は状態に入らない。
- さくらスクリプトの単位の読み方の定義は 3 か所にある。Rust の `Tokenizer::SAKURA_TAG_PATTERN`（`crates/pasta_lua/src/sakura_script/tokenizer.rs`）が正で、DSL の文法の `sakura_script`・`sakura_escape` の規則（`crates/pasta_dsl/src/parser/grammar.pest`）、VS Code 拡張の文法定義の `inline-sakura-script`（`editors/vscode/syntaxes/pasta.tmLanguage.json`）がその写しである。Rust 側の `tag_at`（`tag.rs`）は `SAKURA_TAG_PATTERN` から作った正規表現を使うので、定義は増えない。拡張の `inline-escape` は、DSL の `sakura_escape`（`\\`・`\%`）と `at_escape`・`dollar_escape`（`＠＠`・`＄＄`）の写しである。正の正規表現は、後戻りの有無で一致が変わらない形にしてあるため、左から 1 回読むだけの写し（pest）と結果が一致する。
- Rust のトークナイザ・`_internal` の `tag_at`・DSL の 3 つの読み取りは、適合テスト `crates/pasta_lua/tests/sakura_script/conformance_test.rs` の 1 つの事例の表（入力と期待する単位の並び）で、同じ位置で単位を切り出すことを確かめる。DSL だけが異なるのは、単位にならない `\` をパースエラーにすることである。また DSL は引数・引用・囲みを 1 行の中だけで読む。VS Code 拡張の文法定義は色分けだけに使われ、適合テストの対象ではない（`editors/vscode/src/test/tmGrammar.test.ts` で確かめる）。読み方を変えるときは 3 か所を同じ変更でそろえる。
- 囲みはトークンをまたがない。後処理・字の判定・外見の観測は、どれもトークン（観測は出力した文字列）ごとに読む。開きと閉じを別々のトークンで積むと、それぞれが閉じの無い `\_?`（`\_!`）として、ただのタグに読まれる。トークンをまたいで持ち越すのは budoux の行の状態だけである。
- 字の判定と `\c` の読み取りは変換前のテキストに対して行い、外見の観測は後処理済みの出力文字列に対して行う。後処理が挿入する `\_w[…]`・改行は字の判定に入らない。
- 装いのあるアクターが切り替えに現れないビルドでは、装いの切り替え（`switch`）は空文字列を、出し直し（`through`）は入力をそのまま返す。出力は装いの仕組みが無いときと 1 文字も変わらない。
- 装いの出し入れが追うのは、組立が出す `\p[N]` と、グループの内側の引数の無い `\c`・`\x` だけである。台詞の中に書いたスコープの切り替え（`\p[1]`・`\1` など）と、最上位の `raw_script` の中の `\f`・`\c` は追わない。最上位の `raw_script` の直後には必ず話者の切り替えが起きるため、装いのあるアクターの表示は切り替えで決まる。

## ソースの所在

- `crates/pasta_lua/src/sakura_script/`（組立・まとめ・タグの読み取り・外見・装い・cue の描画・台詞の変換の本体）
- `crates/pasta_lua/pasta_scripts/pasta/shiori/`（殻の `sakura_builder.lua`・`appearance.lua`・`actor_style.lua`・`tag.lua`・`cue_render.lua`、値を集める `build_env.lua`、`act.lua`）

本文で参照したその他のファイルは次のとおりである。トークンの蓄積は `crates/pasta_lua/pasta_scripts/pasta/act.lua`、アクタープロキシは `crates/pasta_lua/pasta_scripts/pasta/actor.lua`、`STORE.actor_spots`・`STORE.appearance` は `crates/pasta_lua/pasta_scripts/pasta/store.lua`、`TalkConfig` は `crates/pasta_lua/src/loader/config/sections.rs` にある。計算の単体テストは各 `.rs` の中か、隣の `*_tests.rs` にあり、Lua から通して確かめるテストは `crates/pasta_lua/tests/lua_specs/sakura_builder_test.lua`（組立）と `crates/pasta_lua/tests/lua_specs/appearance_test.lua`（外見の観測と復旧）、`crates/pasta_lua/tests/lua_specs/actor_style_test.lua`（装いの状態表と `\c`・`\x` の後の出し直し）にある。単位の読み方の写しは `crates/pasta_dsl/src/parser/grammar.pest` と `editors/vscode/syntaxes/pasta.tmLanguage.json` にあり、3 つの読み取りの適合テストは `crates/pasta_lua/tests/sakura_script/conformance_test.rs` にある。控えと戻り方は `crates/pasta_lua/pasta_scripts/pasta/checkpoint.lua` にあり、テストは `crates/pasta_lua/tests/lua_specs/checkpoint_test.lua` と `crates/pasta_lua/tests/novel_checkpoint_e2e_test.rs` にある。

## 経緯

- [alpha03-shiori-act-sakura](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/alpha03-shiori-act-sakura) — `pasta.shiori.act` によるさくらスクリプトの組立
- [actor-talk-grouping](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/actor-talk-grouping) — アクターの切り替わりでのグループ化と連続する発言の結合
- [actor-spot-refactoring](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/actor-spot-refactoring)・[persist-spot-position](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/persist-spot-position) — `spot`・`clear_spot` トークンとスポットの保持
- [sakura-script-newline](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/sakura-script-newline) — 段落区切りの改行の遅延判定
- [refine-talk-conversion](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/refine-talk-conversion)・[act-sakura-script-method](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/act-sakura-script-method) — `talk`・`sakura_script` を `talk_to_script` で変換する経路
- [sakura-script-wait](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/sakura-script-wait) — トークナイザとウェイト挿入
- [sakura-script-dash-tag-fix](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/sakura-script-dash-tag-fix) — タグ名の文字集合
- [budoux-line-breaker](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/budoux-line-breaker) — budoux 改行
- [actor-surface-restore](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/actor-surface-restore) — 外見の観測と復旧
- [sakura-builder-string-buffer](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/sakura-builder-string-buffer) — 組立の文字列バッファ
- [paragraph-break-tag-only-talk](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/paragraph-break-tag-only-talk) — 字を出すトークンによる段落区切りの判定と、単位（タグ・エスケープ・囲み）の読み方を SSP にそろえる変更、3 つの読み取りの適合テスト
- [choice-line-layout](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/choice-line-layout) — 選択肢を 1 行に 1 つずつ出す改行の配置と `choice_newlines`、台詞に書いた `\c` を吹き出しの消去に数える変更
- [vertical-balloon-lines](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/vertical-balloon-lines) — 列を動かすタグでの budoux の数え直しと、1 回の出力の中の吹き出しごとの列の持ち越し（`put_break`）、`budoux_newlines`・`budoux_jump`・`after_choice_newlines`、単独の `\` の守り
- [actor-display-style](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/actor-display-style) — アクターごとの装い（`font`）の出し入れと、1 つのスポットを複数のアクターで共有する出力
- [scene-stage-attributes](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/scene-stage-attributes) — 柱（シーンに着いたときに出すト書き）の差し込みと、応答の出口での確定・取り消し

---

> 【照れ】台詞ひとつにも、これだけの仕立てが施されておりますのよ。……少しは、見直しまして？

> 【アンソニー】はい、針子のお二人のことは、すっかり見直しました。

> 【落胆】……わたくしは、数に入っておりませんの？
