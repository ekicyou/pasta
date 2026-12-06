# ギャップ分析: cue-command-runtime

2026-12-05。`requirements.md`（未承認）と今のコード（ワークツリーの `claude/cue-command-runtime-c701e7`。main `5bc177c5` の上）の差を調べた。手順は `kiro-validate-gap` に従った。決めるのは設計と要件ディスカッションであり、ここでは選択肢と事実だけを書く。`provisional-design.md`・`provisional-design-validation.md` は 2026-11-19 の暫定の物（柱を含む広い範囲）で、材料としてだけ使った。

## 分析の要約

- **文法の 2 つの変更は、今の辞書の読まれ方をほぼ変えない。ただし要件 3.1 の字の集まりのままでは、LSP のテストが 5 本落ちる。** リポジトリの辞書（`.pasta` 68 本）・マニュアルとスキルと `.kiro` の ```` ```pasta ```` の作例 466 個・Rust のテストの中の辞書 612 個を、今の文法と「」なしの文字列を足した文法の両方でパースして比べた。中身の変わった辞書は 1 つも無かった。一方、要件 3.1 は `＞`・`＜` を除いていない。そのため `＞＞` が「`＞` という名前のシーンの呼び出し」として読めてしまい、`crates/pasta_lsp/tests/diagnostics_test.rs` の 5 本（`＞＞` が読めてしまう 3 本・エラーの桁が移る 1 本・検査と診断の一致を見る 1 本）が落ちる。`＞`・`＜`・`＃` も除けば、作例とテストの読まれ方は変わらない。
- **リポジトリの外の辞書で読まれ方が変わる型が 1 つある。** アクション行の `＠名前（…）` で、括弧の中が今は式として読めない物である。今は「単語 `名前`＋地の文 `（…）`」と読み、変えた後は「関数 `名前` を文字列の引数で呼ぶ」と読む（例: `さくら：＠笑顔（にっこり）`）。リポジトリには無いが、利用者の辞書には在りうる。演算子の字で文字列が割れる例もある（`＄x＝bgm/main.ogg` は `"bgm" ÷ "main.ogg"` になる）。
- **`！select` のほかの `！` 行を使っている辞書は、リポジトリに無い。** 在るのは、完了した spec の作例 `cue.pasta`（ローダーは読まない）と、パーサ・LSP・生成のテストだけである。「何も出さない」ことを確かめているテストは 3 か所あり、この spec で書き直す。引数か対象が `＄` で始まるト書きは、`.kiro` の台本の作例（`！位置＠＄０（＄１）` など）にしか無い。
- **主な足りない物**: `！` 行の生成（`scope_gen.rs` 328〜333 行は今は捨てる）、新しいトークンの種類と組み立て（`sakura_builder.lua`）、覚えた値と同じ値の省略、別名表（`pasta_core`・ローダー・`pasta_check`）、ベースウェアの判定（`basewareversion` は今どこでも受けていない）、区分ごとの音量、後続の spec への口。作りの土台（`ACT.IMPL` の公開・`tracking_buffer` の `\` の守り・`FAILURE.report`・`[scene.alias]` の 1 か所の規則・`find_line_ends` が知らない種類を読み飛ばすこと）は揃っている。
- **推奨の方向**: ハイブリッド（オプション C）。文法・生成・検査・別名表の規則は今のファイルを広げる。実行時の本体（トークンを積む所・覚えた値・タグへ直す所・タグの引数を守る関数・ベースウェアの判定）は新しい Lua のファイルに置き、`act.lua`・`sakura_builder.lua` には入口を数行足すだけにする。規模は L（15〜17 タスク）、リスクは中。

---

## 1. brief が「先に確かめる」とした 3 点

### 1.1 式に「」なしの文字列を足すと、今の辞書の読まれ方が変わるか

**やり方**: `crates/pasta_dsl` をスクラッチパッドに 2 つ写した。片方の `grammar.pest` の `term`（70〜76 行）の最後に、`string_bare` を足した。字の集まりは要件 3.1 のとおりで、頭に数字・`＄`・`＠`・`「`・`"` を置けず、空白・区切り・括弧・演算子・`：`・`＝` を含めない。`try_parse_expr` で `Expr::String` にした。次の材料を、両方の `parse_str` に通して、成否と AST（`Debug`）を比べた。

| 材料 | 数 |
| ---- | -- |
| リポジトリの `*.pasta`（見本ゴースト・テストの材料・`.kiro` の作例） | 68 ファイル |
| `*.md` の ```` ```pasta ```` の作例（マニュアル・スキル references・`.kiro`） | 466 個 |
| Rust のソースの中の辞書の文字列（`r#"…"#` 91 個・`"…\n…"` 521 個） | 612 個 |

**結果（要件 3.1 の字の集まりのまま）**:

| 変わった物 | 中身 | 評価 |
| ---------- | ---- | ---- |
| `.kiro` の作例 2 個 | `＞消えて現れる（さくら、いちばん前）` がエラーから読めるようになった | 狙いどおり |
| `.kiro` の作例 1 個 | エラーの位置が後ろへ移った（その後の別の行でエラー） | 問題なし（作例の側の誤り） |
| `diagnostics_test.rs` の `＞＞` の材料 6 個（テスト 5 本） | 5 個がエラーから「`＞` という名前のシーンへの Call」に変わった（`test_requirement_1_2_five_lines`・`test_crlf`・`test_last_line` と、`test_matches_validate_ghost_syntax_finding` の材料 2 個）。`test_last_line_without_newline` はエラーの桁が 3 から 4 へ移った。ファイルの頭の `＞＞`（`test_first_line`）は変わらない | **テストが落ちる。字の集まりの穴** |
| テストの `format!` のひな形（`＄x＝{}`・`＠f（{}）` など） | `{}` が文字列として読めた | 実物の辞書ではない（ひな形の `{…}` を拾っただけ） |
| 構文エラーの文言 | 「expected …」の並びに `string_bare` が加わった（6 個） | 文言をそのまま比べるテストは見つからなかった |

**結果（`＞`・`＜`・`＃` も除いた場合）**: 変わったのは、狙いどおりの作例 2 個と、エラーの位置が移った作例 1 個と、ひな形だけになった。見本ゴースト・テストの材料・マニュアルの作例の読まれ方は、1 つも変わらなかった。

**読まれ方が変わる型（理屈で分けた物）**: 今の文法で式が読めずに失敗したとき、ほかの読み方へ逃げる所は、アクション行だけである。

| 場所 | 今 | 変えた後 | リポジトリに在るか |
| ---- | -- | -------- | ------------------ |
| アクション行の `＠名前（…）`・`＠＄名前（…）`（括弧の中が今の式として読めない） | 単語の参照 `名前` ＋ 地の文 `（…）` | 関数 `名前` を文字列の引数で呼ぶ | 無い（`＠名前（）` と式の引数だけ） |
| 代入の右辺・Call の引数・名前付きの引数 | 構文エラー | 文字列として読める | — |
| `＞` の後の名前 | `id` を先に試すので変わらない | 変わらない | — |
| 属性の値・ト書きの引数・単語の値 | 別の規則（`attr_string`・`cue_arg_id`・`word_nofenced`） | 変わらない | — |

**落とし穴（スクラッチで確かめた）**:

- `＄x＝bgm/main.ogg` → `"bgm" ÷ "main.ogg"`、`＄y＝foo-bar` → `"foo" − "bar"`。今は構文エラーなので、作者は気づける。変えた後は、実行時の「数でない」の失敗になる。
- `＃` を除かないと、`＄z＝あ＃コメント` は `あ＃コメント` という 1 つの文字列になる。今の式の後ろには、空白なしでコメントを書ける（`or_comment_eol`）。
- `＞`・`＜` を除かないと、`＞＞` のような書き損じが Call として読めてしまう。

### 1.2 `select` のほかの `！` 行に頼っている辞書はあるか

| 在る所 | 中身 | ローダーが読むか |
| ------ | ---- | ---------------- |
| `.kiro/specs/completed/pasta-cue-dsl-extension/dola-cue-pasta-dsl-extension/cue.pasta` | `!emote`・`!mark`・`!seek`・`!choice`・`!route_add` ほか 30 行 | 読まない（完了した spec の作例） |
| 見本ゴースト `hello-pasta`（13 ファイル） | `！select` だけ（`09-choice.pasta`） | 読む。出力は変わらない |
| `crates/pasta_lua/tests/fixtures/` | 無い | — |
| マニュアル `book/src/grammar/block-structure.md` 343 行と、そのスキル references の写し 338 行 | `!emote@普通(normal)  # 構文は受理されるが何もしない` | 作例。**書き直しが要る**（出力は `\![emote,普通,normal]` になる） |
| パーサのテスト（`cue_cmd_grammar_test.rs`・`cue_cmd_parse_test.rs`・`number_literal_test.rs`）・LSP のテスト（`cue_command_token_test.rs`） | 構文と色だけを見る | 影響なし |
| **生成のテスト（落ちる・書き直す）** | `crates/pasta_lua/tests/transpiler/cue_command_passthrough_test.rs`（「Lua に出ない」の確かめ 4 本）、`choice_timeout_transpile_test.rs` の `test_non_select_cue_commands_still_skipped`、`crates/pasta_lua/src/code_gen/scope_gen_tests.rs` の `non_select_cue_command_emits_nothing`（379〜390 行） | — |

### 1.3 引数か対象が `＄` で始まるト書きはあるか

- 辞書とテストには無い。在るのは `.kiro` の作例だけである（`completed/novel-areka-contract/play-script-guide.md` 137〜141 行、この spec の `brief.md` 277〜281 行、`hello-novel-sample/provisional-design.md` 329〜331 行の `！透明度＠＄０（０）`・`！位置＠＄０（＄１）`）。
- 今の文法では、`＄０` は対象では `cue_ident_part`、引数では `cue_arg_id` として、名前の文字のまま読まれる（`grammar.pest` 224〜231 行）。変数として読み替えても、今の辞書の出力は変わらない（どれも今は何も出さないので）。
- `＄１００円` のような「変数として読めない `＄`」（要件 2.8）は、先読みで今の `cue_arg_id` に落とせる（暫定の設計 8.1 節の形。暫定の設計の検証が、`var_id = id | digit_id` の上で成り立つことを確かめている）。

---

## 2. 今の作り（要件ごとの資産の地図）

印: **Missing**＝作る物が無い、**Unknown**＝調べが要る、**Constraint**＝今の作りが縛る。

| 要件 | 今ある物（file:line） | ギャップ |
| ---- | --------------------- | -------- |
| 1 ト書きを流す | 構文と AST は在る（`grammar.pest` 220〜231、`ast/cue.rs`、`parse_scene.rs` 370〜450）。`！` 行は `local_scene_item` にだけ在る（280 行。グローバルシーンの頭の部分も `local_start_scene_scope` なので書ける） | **Missing**: 生成（`scope_gen.rs` 328〜333 は `select` のほかを捨てる。コメント「dola 側で処理」は消す）。新しいトークンの種類（`act.lua`）と組み立ての枝（`sakura_builder.lua` の `inner_token_to_string` 561・`BUILDER.build` 686）。**Constraint**: 対象は `＠アクター:名前` を `:` で割る（`parse_scene.rs` 377〜395 の `ScopedName{actor,name}`）。要件 1.5 の「書いた文字のまま」とどうつなぐかが決まっていない（7 章の論点 8） |
| 2 引数と対象の値 | タグの引数を守る関数 `escape_tag_arg`（`shiori/act.lua` 239。ファイルの中だけ）。数は生成で `CueArgToken::Integer/Float` になる（`parse_scene.rs` 404〜420）。実行時の失敗の出口 `FAILURE.report`（`pasta/failure.lua`）、値の無い変数の扱い（`ACT_IMPL.talk` 247〜262 は積まずに `UNDEFINED_VAR` を報告） | **Missing**: 共有のタグの引数の関数（移す）、変数の対象と引数の文法（`CueArgToken` と `ScopedName` に変数を足す）、`＠名前` の引数の実行時の意味。**Unknown**: 実行時の数の表記（LuaJIT の数は倍精度。`tostring(1e20)` は `1e+20`。要件 2.3 の「十進の表記」とずれる所） |
| 3 「」なしの文字列 | `term`（`grammar.pest` 70〜76）、`try_parse_expr`（`parse_action.rs` 395〜）。LSP の `Expr::String` は字を探して色を付ける（`visit_expr.rs` 221〜231）ので、AST を `Expr::String` にすれば色は付く | **Missing**: 規則 1 つと AST への写し。**Constraint**: 1.1 節の字の集まり（`＞`・`＜`・`＃`）と、アクション行の `＠名前（…）` の読み替え |
| 4 別名表 | `[scene.alias]` の 1 か所の規則 `SceneAliasTable::with_written`（`pasta_core/src/registry/scene_alias.rs` 52）、ローダーの読み込みと行番号付きの誤り（`loader/config/mod.rs` 105〜168）、`pasta_check` の同じ読み込み（`validate/config.rs` 146〜220）。`[cue]` という表は今どこにも無い（衝突なし） | **Missing**: 別名表の型・既定・重ね方・誤りの種類（`pasta_core`）、Lua への渡し方（`custom_fields` 経由か、別の注入か）、読み込みの誤りの文言。**Unknown**: 解決を生成の時にするか実行の時にするか（生成の時ならキャッシュの指紋 `SceneAliasTable::fingerprint` と同じ仕組みが要る） |
| 5 残る命令と瞬間の命令 | ゴーストの状態の置き場 `STORE`（`store.lua`。`STORE.reset` 89〜106）。組み立ての後に割り込みがトークン列を差し替える（`shiori/act.lua` 74〜85）。トークンが空なら nil → 204（`act.lua` 627〜651、`event/init.lua` 277〜323、`res.lua` 74〜93） | **Missing**: 覚えた値の置き場と比べ方、確定の時（返す時だけ）。**Constraint**: `BUILDER.build` はいつも `\e` を付ける（808 行）。組み立ての中で全部を省くと、`\e` だけの 200 になり、要件 5.9（204）に反する。積む時に省くなら、act ごとの「積んだ値」の寿命と割り込みの差し替えを扱う（暫定の設計の検証の主要 3・4）。**Constraint**: NOTIFY は `act.req.method == "notify"` で分かるが、組み立て（`BUILDER.build`）は `req` を受け取らない |
| 6 意味を知る 11 個 | 正典の待ち `\_w[ms]` は既存の `wait` トークンで出せる（`act.lua` 295、`sakura_builder.lua` 569） | **Missing**: 11 個の表・引数の検査・`play`／`parallel` を areka でなければ出さない絞り込み |
| 7 音 | 無い | **Missing**: `\![sound,loop/stop/play]` の組み立て、環境音の差分、区分ごとの音量と変える口。**Unknown**: SSP の実機の音のタグ（取り決めの章「SSP の実機で確かめていない物: 音のタグ」）。区分の名前が取り決めの章と食い違う（章は「曲・効果音・声」、要件は「曲・環境音・効果音」） |
| 8 アクターに付く値 | スコープの割り当ては組み立ての中で動く（`spot`・`clear_spot` のトークンを `BUILDER.build` 722〜737 が `actor_spots` に写す）。話者の切り替えは `emit_actor_switch`（72）が `\p`・表情の復旧・装いを出す | **Missing**: アクター→スコープの引き当て（**組み立ての中で、トークンの順に**引く必要がある。積む時はまだ `set_spot` が写されていない）、`\p[対象]…\p[元]` の往復、重ね順の並べ替え（`\![reset,zorder]`＋`\![set,zorder,…]`）、写し・置き直し・全部書きの口。**Unknown**: `\p` の往復の後、装い（`STYLE`）を出し直す要るか（要件 8.7）。正典の `\![move]` は移動が終わるまで止まる（`\![moveasync]` は止まらない）。`--time` を付ける後続の spec との兼ね合い |
| 9 台詞の出力との共存 | `BUILDER.speaks` は talk と choice だけを数える（667）。`find_line_ends` は知らない種類を読み飛ばす（428）。`tracking_buffer`（274）の `put` が前の単独の `\` を守る。外見の記録は `emit_inner_token`（612）が `APPEARANCE.observe` に通す | **Constraint（重要）**: `merge_consecutive_talks`（`act.lua` 102）は、同じ話し手の連続する talk を 1 つにまとめる。間に talk でないトークンが入ると、まとめが切れる。ト書きを挟むと、台詞が 2 つのトークンに分かれる。要件 9.2（改行・自動の待ち・行末の待ち・縦書きの列が同じ）を、分かれたままで満たせるかは確かめていない（**Research Needed**）。今もアクション行の中の `\![…]`（`sakura_script`）で同じ分かれ方が起きているので、比べる材料はある。**Missing**: 新しい枝は外見の記録に通さないこと（`emit_inner_token` を通さない枝） |
| 10 ベースウェアの判定 | `pasta/areka/init.lua`（9 行。空の「AREKA 拡張モジュール」）。要求の送り手 `req.sender`（`entry.lua` 83）。`basewareversion` は今どこでも受けていない（`EVENT.fire` は REG とシーンを探すだけ） | **Missing**: `basewareversion`（NOTIFY）を見る所（`EVENT.fire` の頭）・名前と版の置き場・セマンティックバージョンの比べ方・公開関数。**Unknown**: SSP が SHIORI の読み直しの後に `basewareversion` を送り直すか（送らないと、読み直しで判定が消え、areka でも `play` を出さなくなる）。`OnBoot` との順番 |
| 11 後続の spec への口 | `ACT.IMPL` は公開されている（`act.lua` 828）。登録の口の前例は `REG`・`EVENT` | **Missing**: Lua から積む口・区切りの知らせ・名前の一覧・覚えた値の読み出し・出力の形の差し替え・`時間で次へ` の印・瞬間の命令を出さない組み立て |
| 12 辞書の検査 | 設定の誤りは `skip_reasons` に入る（`report.rs`）。飛び先の検査は `！` 行を見ない（`references.rs`・`transpile_rules.rs` 78 行は `CueCommand` を素通し）ので、要件 12.4 は今のままで満たされる。一致テスト `validate_parity_test.rs` | **Missing**: 別名表の検査・報告の種類（`FindingKind`）・一致テスト。**Constraint**: act に新しいメソッドを足すと、組み込みの飛び先の一覧 `ACT_METHODS`（`validate/builtins.rs` 28。今 28 個）と、その数の確かめ（`validate_scenes_test.rs` 375）と、実行時との一致テスト（`validate_parity_test.rs` 912〜936）を直す。メソッドの名前は `＞名前` の飛び先にもなる（例: `cue` なら `＞cue` が組み込みに当たる） |
| 13 マニュアルとエディタ | 文法の章「キューコマンド行」（`block-structure.md` 306〜349）、`reference/pasta-toml.md`、`internals/talk-output.md`、Lua の章（`book/src/lua/`）、スキル references の生成（`book/tools/gen-skill-refs.mjs`）。LSP の色（`visit_action.rs` 26〜140）、VSCode の文法定義（`pasta.tmLanguage.json` 349〜400）とそのテスト（`editors/vscode/src/test/tmGrammar.test.ts`） | **Missing**: 書き直しと追記。**Constraint**: マニュアルの色付け（`book/tools/highlight/highlight-html.mjs` 26 行）は VSCode の文法定義をそのまま使う。文法定義を直すと、マニュアルの色付けとその自己テスト（`scope-map-test.mjs`・`highlight-html-test.mjs`）にも効く |

---

## 3. 統合で気をつける所

1. **トークンの位置とまとめ**: ト書きは「直前の字の後・直後の字の前」に出す（要件 1.6）。このため、まとめた talk の中に埋められず、talk が分かれる（2 章の要件 9）。まとめを跨がせる（ト書きをまとめの外へ出す）と、位置が崩れる。分かれたままで出力が同じになるかを、特性化テストで先に確かめるのが安全である。
2. **スコープの引き当ては組み立ての中**: 同じ 1 本の中で `％` 行（`clear_spot`・`set_spot`）がスコープを割り当て直すので、アクターに付く値のタグは、`BUILDER.build` がトークンの順に進む中で作る。
3. **同じ値の省略と 204**: 「積む時に省く」と「組み立ての中で省く」で、扱う物が違う。前者は act ごとの積んだ値の寿命（チェイントークで同じ act が何度も組み立てる・割り込みが列を差し替える）を、後者は「全部省いたら nil を返す」口（`SHIORI_ACT_IMPL.build` 64〜97 か `ACT_IMPL.build`）を足す。
4. **確定の時**: 割り込みで差し替えた列は `BUILDER.build` に届かない（`shiori/act.lua` 74〜85）。組み立ての中で確定すれば、捨てた列の値は自然に覚えない（要件 5.6）。NOTIFY（要件 5.7）は `req.method` を組み立てへ渡す口が要る。
5. **`\p` の往復**: 対象のスコープへ `\p` で移ってタグを打ち、元へ戻す。`emit_actor_switch` を通らないので、外見の記録・装い・列の状態はこの往復を知らない。元のスコープが無い時（1 本の頭）の扱いも決める。
6. **`BUILDER.build` の複雑度**: 今 28 で `-- luacheck: ignore 561` を付けている。枝を 1 つにまとめて、本体は別のファイルへ出すのが今の流儀に合う。
7. **新しい Lua のファイル**: `pasta_scripts/` は `build.rs` が丸ごと zip にするので、ファイルを足すだけで載る。Lua のテストは `crates/pasta_lua/tests/lua_specs/` に置く。
8. **ベースウェアの判定の寿命**: `STORE.reset` やランタイムの作り直しで消えるなら、送り直されない時に困る（2 章の要件 10）。`req.sender` は毎回の要求に在るので、名前だけなら補える。
9. **文法の変更の範囲**: 文法の変更はこの spec が全部持つ（brief）。`choice-condition-timeout`・`scene-exact-match` と `grammar.pest`・`scope_gen.rs`・LSP・VSCode を共有するので、同じウェーブに置かない（brief の 2026-12-05 の再測定のまま）。

---

## 4. 実装の選択肢

### オプション A: 今のファイルを広げる

- `act.lua` に `ACT_IMPL.cue`（積む・同じ値の省略・覚えた値）、`sakura_builder.lua` にタグへ直す所と 11 個の形、`shiori/act.lua` の `escape_tag_arg` をそのまま使う、`event/init.lua` にベースウェアの判定。
- ✅ ファイルが増えない。今の読み手がすぐ追える。
- ❌ `act.lua`（830 行）と `sakura_builder.lua`（811 行）がさらに膨らみ、`BUILDER.build` の複雑度が上がる。後続の 3 本（`scene-stage-attributes`・`novel-talk-flow`・`novel-areka-output`）も同じファイルを触るので、競合が増える。`escape_tag_arg` は `shiori/act.lua` の外から使えない。

### オプション B: 新しい部品として作る

- 文法とパーサ（変数の対象と引数・`string_bare`）、生成（`scope_gen.rs` の `！` の腕を `act:<積むメソッド>(…)` の 1 行に）、`pasta_core` の別名表の型、ローダーと `pasta_check` の読み込み。ここまでは今のファイルを広げるしかない。
- 実行時はすべて新しいファイル: 宿主に依らない層（積む・定義を引く・後続の口）、覚えた値、SHIORI の層（タグへ直す・音・アクターに付く値・全部書き）、タグの引数の関数、ベースウェアの判定。
- ✅ 後続の spec が登録する口を 1 か所にまとめられる。単体テストを分けて書ける。
- ❌ `act.lua`・`sakura_builder.lua` に入口を足さずには動かない（純粋な B は無い）。

### オプション C: ハイブリッド（推奨の候補）

- Rust の側（文法・AST・生成・別名表・検査・LSP）は今のファイルを広げる。生成する Lua は 1 行の形にし、`！select` の腕は触らない。
- Lua の側は B の新しいファイルに本体を置き、`act.lua` には積むメソッドの 1 行（`ACT.IMPL` に新しいファイルから足す形なら 0 行）、`sakura_builder.lua` には「新しい種類の枝 1 つ・組み立ての頭と終わりの呼び出し」だけを足す。`escape_tag_arg` は新しいファイルへ移し、`shiori/act.lua` はそれを使う。
- ベースウェアの判定は、公開の置き場（`pasta/areka/init.lua` を使うか、新しい `pasta/baseware.lua` か）を決め、`EVENT.fire` の頭で `basewareversion` を見る 1 行を足す。
- ✅ 後続の spec との持ち分の境（「先に入る spec が口を置き、後の spec が登録する」）にそのまま合う。暫定の設計の骨組みとも合う。
- ❌ ファイルの数が増え、入口の約束（トークンの形・登録の口）を設計で先に固める手間が要る。

---

## 5. 規模とリスク

- **規模: L（1〜2 週間。タスク 15〜17）**。文法（2 か所）・生成・別名表（Rust 3 か所）・実行時（積む・覚える・直す・音・アクターに付く値・判定）・後続の口・検査・LSP・VSCode・マニュアルと、触る層が多い。どれも今の流儀の延長である。
- **リスク: 中**。新しい技術は無い。気になるのは、ト書きで talk が分かれた時の出力の同一性（要件 9.2）、同じ値の省略と 204 と確定の時の組み合わせ、`\p` の往復と装い、SSP の実機（音のタグ・`\![move]` の止まり方・`basewareversion` の送り直し）である。

---

## 6. 設計へ渡すこと

### 推奨の方向

- オプション C。Lua の本体は新しいファイルに置き、`act.lua`・`sakura_builder.lua` は入口だけにする。
- 同じ値の省略と確定は、組み立ての中（届いた列だけ）で行い、「全部省いたら nil を返す」口を足す案を第一の候補にする。積む時に省く案と比べて、割り込みの差し替えと act の寿命を考えずに済む。
- 「」なしの文字列の字の集まりから、`＞`・`＜`・`＃` も除く（7 章の論点 1）。

### Research Needed（設計で調べる）

1. ト書きを挟んで talk のまとめが切れた時、`talk_to_script`（BudouX の改行・自動の待ち・行末の待ち・縦書きの列）の出力が同じか。特性化テストで確かめる。
2. SSP の実機: `\![sound,loop]`＋`\![sound,option,…,--volume=]`、`\![sound,stop,名前]`、`\![set,alpha]`・`\![set,scaling]`・`\![move]` を `\p` の往復で打った時の吹き出しと装い、`\![reset,zorder]`＋`\![set,zorder,…]`。
3. SSP が SHIORI の読み直し・ゴーストの切り替えの後に `basewareversion` を送り直すか。`OnBoot` との順番。areka が `basewareversion` で送る名前（`areka` か）と版の形。
4. 実行時の数を「十進の表記」で出す関数（LuaJIT の `tostring` は 1e15 を超えると指数の表記になる）。生成の時に文字列にする数と、変数から来る数の両方。
5. 別名表を生成の時に引くか実行の時に引くか。生成の時なら、キャッシュの指紋に別名表を入れる（`[scene.alias]` と同じ）。
6. VSCode の文法定義で「」なしの文字列を式の中だけ文字列の色にする方法（今の定義は式を細かく分けていない所がある）と、マニュアルの色付けの自己テストへの影響。

---

## 7. 要件ディスカッションへ出す論点

1. **「」なしの文字列の字の集まり**: 要件 3.1 に `＞`・`＜`・`＃`（と半角の `>`・`<`・`#`）を足すか。足さないと `＞＞` が Call として読め、LSP のテスト 5 本が落ちる。`＃` を足さないと、空白なしのコメントが文字列に入る。
2. **アクション行の `＠名前（…）`**: 括弧の中が今の式として読めない物（`＠笑顔（にっこり）`）は、今は「単語＋地の文」、変えた後は「関数の呼び出し」になる。リポジトリには無いが、利用者の辞書の出力が黙って変わる。(a) 受け入れてマニュアルの変更点に書く、(b) アクション行の関数の引数では「」なしの文字列を読まない、(c) 検査（`pasta_check`）で注意を出す、のどれにするか。要件 3.2 は「関数の呼び出しの引数」を含めているので、(b) なら要件を直す。
3. **演算子の字で割れる文字列**: `bgm/main.ogg`・`foo-bar` は演算子の式になり、実行時の失敗になる。マニュアルの「」で囲む時（要件 13.2）に例として書くだけでよいか。
4. **同じ値の省略をどこでするか**: 組み立ての中（推奨の候補）か、積む時か。組み立ての中なら「全部省いたら 204」の口を足す（要件 5.9）。
5. **区分ごとの音量の区分**: 取り決めの章は「曲・効果音・声」、要件 7.6 は「曲・環境音・効果音」。声を入れるか、環境音を曲と分けるか。取り決めの章を直すなら、取り決めを変える手順（版を上げるかを含む）に乗る。
6. **別名表の形と既定**: 要件 4.1 の `名前 = { tag = [...], remain = true }` と、`[scene.alias]` の配列の形の違いを受け入れるか。既定の行を 0 行にするなら（要件 4.3 の仮定）、「書いた名前だけ既定を置き換える」の規則は要らなくなる。要件を簡単にするか、将来の既定のために残すか。
7. **別名表の解決の時**: 生成の時（キャッシュの指紋が要る）か、実行の時（Lua が表を読む）か。要件 4.7 の「同じ 1 つの規則」はどちらでも守れる。
8. **対象の `＠アクター:名前` の形**: 今の文法は `:` で割って `actor` と `name` を持つ。ト書きの対象はアクターなので、`：` を含む対象を (a) 書いたまま 1 つの文字列で出す、(b) 構文エラーにする、(c) 今の 2 つの欄のまま `アクター:名前` で出す、のどれにするか。マニュアルの「スコープは `＠名前` または `＠アクター名:名前`」の書き直しにも効く。
9. **act に足すメソッドの名前**: 組み込みの飛び先の一覧（`ACT_METHODS`）に入り、`＞名前` で呼べる名前になる。`cue` のような短い英字にするか、ぶつかりにくい名前にするか。宿主に依らない act（`ACT_IMPL`）と SHIORI の act のどちらに置くか。
10. **ベースウェアの判定の材料**: 取り決めの章どおり `basewareversion` だけで決めるか、届く前と読み直しの後のために `req.sender` で名前を補うか。公開の置き場を `pasta/areka/init.lua`（今は空）にするか、新しいモジュールにするか。版の文字列がセマンティックバージョンの形でない時（SSP の `2.9.18` は形に合う）の扱い。
11. **`\![move]` の止まり方**: 正典の `\![move]` は移動が終わるまで台詞を止める。`！位置` を `\![move]` にするか `\![moveasync]` にするか（取り決めの章は `\![move,…]` と書いている）。この spec の出力は時間を付けないので、今は差が出ないが、後続の spec が `--time` を足す時に効く。
12. **アクターの `\p` の往復**: 1 本の頭（まだ話し手が無い）で対象付きのト書きが来た時、元へ戻すスコープが無い。戻さないか、スコープ 0 へ戻すか。装いを出し直すか（要件 8.7）。
13. **既存のマニュアルの作例とテストの書き直し**: `block-structure.md` の `!emote@普通(normal)  # 構文は受理されるが何もしない` と、「何も出さない」を確かめる生成のテスト 3 か所（1.2 節）を、この spec で書き直すこと（要件 13.8 の変更点の記述と合わせる）。

---

## 8. 要件ディスカッションで設計へ回した判断（カテゴリ B）

7 章の論点のうち、how に当たる物は設計フェーズ（`/kiro-design`）で決める。要件の側は、観測できる結果（要件 5.6〜5.9・8.7・9.2・10.8）だけを持つ。

1. 同じ値の省略と確定をどこでするか（7 章の 4）。組み立ての中で省き、全部省いたら 204 を返す口を足す案を第一の候補にする。NOTIFY を組み立てへ伝える口も合わせて決める。
2. 別名表を生成の時に引くか、実行の時に引くか（7 章の 7）。
3. act に足すメソッドの名前と置き場（7 章の 9）。`ACT_METHODS`・その数の確かめ・一致テストの直し。
4. ベースウェアの判定の材料と置き場（7 章の 10）。読み直しの後も判定を保つ手（要件 10.8。`req.sender` で名前を補うか、判定を読み直しで消えない所に置くか）と、版の形が合わない時の扱い。
5. `！位置` を正典の `\![move]` と `\![moveasync]` のどちらにするか（7 章の 11）。取り決めの章は `\![move,…]` と書いている。
6. 対象付きのト書きの `\p` の往復・1 本の頭で戻る先が無い時・装いの出し直し（7 章の 12、要件 8.7）。
7. ト書きで talk のまとめが切れた時に台詞の出力が同じか（3 章の 1、要件 9.2）と、ト書きのトークンが継ぎ目の印を取らないこと。特性化テストを先に置く。
8. 実行時の数の十進の表記（6 章の Research Needed 4、要件 2.3）。

---

## 9. 設計フェーズの記録（2026-12-05。`/kiro-design`）

### Summary

- **Feature**: `cue-command-runtime`
- **Discovery Scope**: Extension（今の生成・組み立て・設定・検査を広げる。新しい外部の依存は無い）。手順は light discovery（`design-discovery-light.md`）。外部の仕様は ukadoc（`basewareversion`・`\![move]`）だけを引いた。
- **Key Findings**:
  - NOTIFY の返事は Rust が捨てる（`pasta_shiori/src/actor/thread.rs` 136〜140 行）。`basewareversion` も NOTIFY で、組み立てた値を覚えてはいけない（要件 5.7）。`req.method` は `SHIORI_ACT_IMPL.build` から読める。
  - `STORE` はランタイムごとに作り直され、読み直しと再起動をまたぐのは `pasta.save` だけである（ランタイムを捨てる時に自動で保存。`runtime/lifecycle.rs` 12〜55 行）。`＄＊pasta_` で始まる名前は予約で、前例は `pasta_talk_interval_min`（`virtual_dispatcher.lua` 85 行・マニュアル `variables.md` 441 行）。音量（要件 7.8）とベースウェアの判定（要件 10.8）の置き場にする。
  - アクション行の `＠関数（…）` と `＞` の呼び出しは、同じ `args` 規則から `term` に届く（`grammar.pest` 100〜116・183 行）。`term` に「」なしの文字列を足すと要件 3.6 に反するので、`＞` の引数・名前付きの引数・代入の右辺だけが使う式の組（`expr_bare`）を別に作る。
  - `pasta_core` は `pasta_dsl` に依らない。名前の決まり（要件 4.6）は `pasta_dsl::parser::is_id`（`parser/mod.rs` 190 行。`cue_cmd_name = @{ id }` と同じ）を呼び出し側が渡す。
  - `BUILDER.build` は知らない種類を空文字列にし、`find_line_ends` は読み飛ばす。組の中の cue の枝を 1 つ足せば、列・行末・`spot_tail`・`speaks` を動かさずに済む。

### Research Log

#### `basewareversion` と `\![move]`（ukadoc）

- **Sources**: ukadoc `list/shiori-event/notify/basewareversion`（Reference0＝版・Reference1＝本体の識別。NOTIFY）、`list/sakura-script/surface/bang-move`・`bang-moveasync.note`（`--X`・`--Y`・`--time`・`--base`・`--base-offset`・`--move-offset`。時間を省けば瞬時。座標を省けば保持）。
- **Implications**: 送られる時（読み込みの後か・読み直しで送り直すか）は ukadoc に書かれていない。要件 10.8 を送り直しに頼らずに満たすため、保存に置く。`！位置` は時間を付けないので `move` と `moveasync` に差は出ない。取り決めの章の書き方どおり `move` にし、基準を明示する（設計の仮定 E）。

#### 返す所と確定の時

- `SHIORI_ACT_IMPL.build`（`shiori/act.lua` 64〜96 行）は、組み分け → 台詞の判定 → 割り込みの差し替え → `BUILDER.build` の順である。差し替えた列は `BUILDER.build` に届かないので、組み立ての中で比べて、`BUILDER.build` の後に確定すれば、捨てた列の値は自然に覚えない（要件 5.6）。
- 「積む時に比べる」案は、同じ act を何度も組み立てるチェイントークと割り込みの差し替えで、act ごとの仮の値の寿命を扱う必要がある。退けた。
- 204（要件 5.9）は、`BUILDER.build` がいつも `\e` を付けるため、組み立ての中で全部省くと `\e` だけの 200 になる。組み立ての状態に「cue だけか」「何か出したか」を持たせ、`SHIORI_ACT_IMPL.build` が nil を返す。
- `CALLBACK.sweep` の 2 つ目の候補は、組み立てた後で捨てられる（`callback.lua` 205〜219 行）。この道の値は覚えてしまう。まれなので受け入れ、設計の議題 12 に置いた。

#### 単語の参照と値の無い変数

- アクション行の `＄x` は `talk(var.x, "var.x")` で、値が無ければ `ACT_IMPL.talk` が `UNDEFINED_VAR` を報告する（`act.lua` 247〜261 行）。ト書きも同じく変数の道を渡す（`refs`）。
- `ACT_IMPL.word(name)` は引けなければ自分で `WORD_NOT_FOUND` を報告して nil を返す（`act.lua` 431〜454 行）。ト書きの `＠名前` はこれを使い、`refs` に `false` を置いて二重に報告しない。
- 引数の表の穴（`{ nil, "a" }`）を避けるため、引数の表に `n` を持たせる。

### Architecture Pattern Evaluation

| Option | Description | Strengths | Risks / Limitations | Notes |
|--------|-------------|-----------|---------------------|-------|
| A 今のファイルを広げる | `act.lua`・`sakura_builder.lua` に本体 | ファイルが増えない | 2 つのファイルが膨らみ、後続 3 本と競合する | 退けた |
| B 新しい部品 | 実行時をすべて新しいファイルに | 口を 1 か所にまとめられる | 入口を足さずには動かない | C に含む |
| C ハイブリッド | Rust は広げ、Lua の本体は新しいファイル、入口だけ足す | 後続の spec の登録の向きに合う | 入口の約束を先に固める | **採った** |

### Design Decisions

#### Decision: 同じ値の比べは組み立ての中、確定は返す時

- **Alternatives**: (1) 積む時に比べる（provisional-design の案）、(2) 組み立ての中で比べる。
- **Selected**: (2)。仮の値は組み立てごとの状態に持ち、`SHIORI_ACT_IMPL.build` が GET の時だけ確定する。
- **Rationale**: 割り込みの差し替え・チェイントーク・NOTIFY を、どれも「`BUILDER.build` に届いたか」「返すか」の 2 点で扱える。
- **Trade-offs**: 204 の判定を組み立ての状態から読む口が要る。

#### Decision: 別名表は実行時に引く

- **Alternatives**: 生成の時に頭を埋める（キャッシュの指紋が要る）／実行時に `@pasta_config` から引く。
- **Selected**: 実行時。Rust（`pasta_core::CueAliasTable`）は形を確かめて読み込みを止めるだけにする。
- **Rationale**: 既定の行が無いので重ね方の規則が要らない。生成のキャッシュに触らない。`pasta_check` と同じ規則は `pasta_core` の 1 か所で守れる。

#### Decision: 意味を知る 12 個の決まりを Rust と Lua の両方に持つ

- **Context**: `pasta_check` の字面の検査（要件 12.6）と、実行時の検査（要件 6.3）。
- **Selected**: `pasta_core::KNOWN_CUES` と `pasta.cue` の `CUE.KNOWN`。一致テストで同じ材料を両方に通す。
- **Trade-offs**: 2 か所に書く。Lua へ Rust の表を渡す口を作るより小さい。

#### Decision: 「」なしの文字列は式の組を分けて足す

- **Context**: 要件 3.2 と 3.6（アクション行の `＠関数（…）` では読まない）。
- **Selected**: `expr_bare`・`call_args`・`key_arg_bare`・`positional_arg_bare` を足し、`call_scene` の引数と `set` の右辺をそちらへ。`fn_call` の `args` は今のまま。AST は `Expr::String` を使い回す。
- **Trade-offs**: 規則が 7 つ増える。入れ子の `＠関数（…）` の中でも読まない（議題 1）。

#### Decision: ベースウェアの判定と音量は `pasta.save` の予約名に置く

- **Context**: 要件 7.8（再起動の後も同じ音量）・10.8（読み直しの後も同じ判定）。
- **Selected**: `＄＊pasta_volume_music`・`_effect`・`_voice`、`＄＊pasta_baseware_name`・`_version`。古い判定は `Sender` との照合で捨てる。
- **Rationale**: 読み直しと再起動をまたぐ置き場は `pasta.save` しか無く、予約名の前例がある。

### Synthesis

- **Generalization**: 「ト書きを積む」「Lua から積む」「全部書きの 1 本」は、どれも `CUE.push` の 1 つの道に乗せた（全部書きは `force` の印だけ）。後続の spec の出力の形は、12 個の既定の形の差し替え（`define_format`）として 1 つの口にした。
- **Build vs Adopt**: 新しいライブラリは要らない。タグの引数の守りは `escape_tag_arg` を移し、失敗は `FAILURE`、保存は `pasta.save`、名前の決まりは `pasta_dsl::parser::is_id`、別名表の誤りの形は `[scene.alias]` に倣う。
- **Simplification**: provisional-design の柱・着いた時の判定・並び・転換のまとめ・呼び出しの深さは、範囲の外なので入れない。既定の別名表と、その重ね方の規則も要らない。積む時の比べ（act ごとの仮の値）をやめ、組み立ての中だけにした。版を取る `get_property` の口は作らない（`basewareversion` だけで足りる）。

### Risks & Mitigations

- ト書きで `talk` のまとめが切れた時の台詞の出力の同一性（要件 9.2）— 特性化テストを最初のタスクに置く。違えば `merge_consecutive_talks` を直す。
- SSP の実機の振る舞い（`\![sound,option]`・`\![move]` の基準・`\p` の往復の後の装い・`\![reset,zorder]`）— 実機の確認をタスクに含める。装いが崩れれば、戻る時に装いを出し直す。
- `basewareversion` を送らないベースウェアで古い保存が残る — `Sender` との照合で捨てる。
- `BUILDER.build` の複雑度が 29 になる — 今の `-- luacheck: ignore 561` の範囲。分割は別の仕事。
- 規模: 16〜17 タスク（上限 20 の内）。

### 使ったスキルとガイド

- `kiro-spec-design` の rules（`design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`）。
- `pasta-lua-coding`（公開モジュールの並びと `require("pasta.xxx")` の流儀）を参照し、`pasta.baseware` を同じ形にした。
- ukadoc（`basewareversion`・`\![move]`）。

---

## 10. 設計ディスカッションの決定（2026-12-05。全議題を推奨案で確定）

- **確定の場所**: `SHIORI.request` の出口の 1 か所にした。組み立ての後で捨てる道（`CALLBACK.sweep` の 2 つ目以降の候補）でも値を覚えないため。今の要求を出口で見るので、NOTIFY で始まって GET で続くチェイントークも正しく扱える。
- **ベースウェアの判定**: `Sender` とは照らさない。照らすと、areka の `Sender` が Reference1 と違う綴りだった時に、要求のたびに判定が捨てられ、areka 向けの出力が黙って止まる。`basewareversion` は起動のたびに届くので、保存した値を上書きすれば古い値は残らない。
- **ト書きの引数の `＠名前`**: 対象がアクターなら、そのアクターの辞書から引く。ト書きの「話し手」に当たるのは対象であり、アクション行と同じ順になる。
- 細目の仮定 9 件（入れ子の `＠関数（…）`・`cue` の名前・`\![move]` の形・装いの出し直し・204・音量の置き場・VSCode の色・`！音量（）`・失敗のラベル）は、design.md の末尾の表のとおり確定した。
