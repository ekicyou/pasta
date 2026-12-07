# ギャップ分析: choice-condition-timeout

- 調べた時点: 2026-12-07・ブランチ `claude/kiro-start-choice-condition-timeout-a656e0`（main `ec308047` の後。`scene-exact-match`・`scene-stage-attributes`・`cue-command-runtime` は入っている）
- 入力: `requirements.md`（12 の要件・議題 8 つ）、`brief.md`、ステアリング（`product.md`・`tech.md`・`structure.md`・`grammar.md`・`roadmap.md`）
- brief の行番号は古い。下の行番号は今のソースで測り直した値である。

## 1. まとめ

- **条件の比べ方は、そのまま使える部品が揃っている。** 構文（`attr_cond`・`attr_flag`）、構文木（`AttrBody::Cond`・`Flag`）、生成の項目の形（`{ key, op, value }`）、Lua の表から倉の項目へ写す関数（`runtime/finalize.rs` の `scene_attr_from_item`）、評価（`search/scene_cond.rs` の `evaluate`・`lookup`）が全部ある。足りないのは「シーンの候補でない 1 つの条件の並び」を Lua から評価する口だけで、比べ方を Lua に書き写す必要はない。
- **選択肢を落とす場所は `act:choice` で決まる。** `find_line_ends`（行の閉じ方）と `BUILDER.speaks`（台詞の数え方）は積んだ `choice` トークンを数えるので、トークンを積まない所で落とせば、要件 2.4 は組み立てを触らずに満たせる。
- **`！select` の 2 つ目の引数は、文法・パーサーが今でも読める**（`cue_cmd_args` の 2 つ目が `cue_arg_id` などになる）。生成（`generate_choice_timeout`）が 1 つ目しか見ていないだけ。ミリ秒化は組み立ての 1 行（`* 1000` を外す）と、それを固定しているテスト・文書の追従が本体である。
- **時間切れの飛び先を覚える所が無い。** ただし「組み立てで控え、要求の出口で返した応答に入った物だけ確定する」型が 2 つある（`cue_state.lua` の `stage`・`commit_returned`、`pillar.lua` の `stage`・`commit_returned`。どちらも `shiori/entry.lua` 110〜111 行で確定）。要件 6.6（後から別のさくらスクリプトを返したら忘れる）はこの型に素直に乗る。
- **`OnChoiceTimeout` の既定の受け口は新しく要る。** 今は `EVENT.no_entry` が作者の `＊OnChoiceTimeout` を探すだけ。`REG.OnChoiceTimeout` を足すと no_entry は呼ばれなくなるので、受け口の中で作者のシーンも探す必要がある（要件 6.7）。振り分けは `choice_select.lua` 49〜67 行と同じ手順なので、関数として取り出すと二重に書かずに済む（議題 3）。

規模の見立て: **M〜L**（6〜8 タスク。brief の見立てどおり）。危うさ: **中**（新しい型は無いが、Lua の実行時・Rust の口・検査・エディタ・文書と触る層が広く、テストの期待値の書き換えが多い）。

## 2. 今あるもの（要件ごとの対応表）

印: **有**＝そのまま使える／**足す**＝今ある物に足す（Missing）／**新**＝新しく作る（Missing）／**未**＝調べが要る（Unknown）／**制**＝制約（Constraint）

### 要件 1: 選択肢の行の条件（文法・構文木）

| 物 | 場所 | 状態 |
|---|---|---|
| 選択肢の行の文法 | `crates/pasta_dsl/src/parser/grammar.pest` 255 行 `choice_line = { pad ~ word_marker ~ question_marker ~ id ~ choice_label? ~ or_comment_eol }` | **足す**: `choice_label?` の後ろに `s ~ (条件)*` |
| 条件・フラグの文法 | 同 184〜196 行 `attr = { attr_marker ~ ( attr_cond \| attr_flag \| key_attr ) ~ s }`、`attr_cond`・`attr_flag`・`cmp_op`（全角・半角 12 字）・`attr_var_global`／`attr_var_local` | **有**: `attr_cond \| attr_flag` だけを選ぶ規則を 1 つ足せば、宣言 `＆名前：値` は文法で弾ける |
| 構文木 | `crates/pasta_dsl/src/parser/ast/scene.rs` 195 行 `ChoiceNode { target, label, span }`（`#[derive(PartialEq, Eq)]`） | **足す**: 条件の欄。**制**: `Attr` は `PartialEq` を持たない（`AttrValue` に f64）ので、`Vec<Attr>` を足すと `ChoiceNode` の `Eq` の derive が外れる（今の `ChoiceNode` の比較の使い道は無い・`choice_line_test.rs` は欄ごとに比べている） |
| 読み取り | `parse_scene.rs` 306 行 `parse_choice_line`、`parse_elements.rs` 6 行 `parse_attr`（`attr_cond`・`attr_flag` を `Attr { key, body, span }` にする） | **有**: `parse_attr` をそのまま呼べる |
| 部分解析（色のため） | `crates/pasta_dsl/src/partial.rs` 205 行 `shift_choice`（span を 1 つずらすだけ） | **足す**: 条件の span もずらす（`shift_attr` 146 行が有る） |
| 今の振る舞い | 条件を書いた選択肢の行は、`or_comment_eol` が `＆` を受けないので今は構文エラー | 今通る辞書の意味は変わらない（要件 1.4 は文法の上で保たれる） |

要件 1.3（宣言は位置を示す構文エラー）: 宣言を規則から外すだけなら pest の一般的なエラー（「expected …」）になる。「選択肢の行には宣言を書けない」と言うエラーにしたいなら、宣言も文法で一度受けて、パーサーで専用のエラーにする手がある（**未**。議題 1）。

### 要件 2・3: 実行時の絞り込み

| 物 | 場所 | 状態 |
|---|---|---|
| 生成 | `crates/pasta_lua/src/code_gen/scope_gen.rs` 349 行 `generate_choice` → `act:choice("t", "d")` の 1 行 | **足す**: 条件があるときだけ第 3 引数（要件 12.2: 条件の無い行の生成は今のまま） |
| 条件の項目の生成 | 同 455 行 `append_set_scene_attrs` の項目の組み立て（`{ key = …, op = "…", value = … }`・`{ key = … }`） | **有**: 同じ形の項目を作る部分を共通にできる。`attr_value_literal` も有る |
| 選択肢の蓄積 | `crates/pasta_lua/pasta_scripts/pasta/act.lua`（848 行）333 行 `ACT_IMPL.choice(self, target, display)` | **足す**: 条件を量って外れたら積まない |
| 比べ方 | `crates/pasta_lua/src/search/scene_cond.rs` 87 行 `evaluate`・133 行 `lookup`・153 行 `cond_predicate`（候補のシーンの `attributes` を見る述語） | **足す**: 条件の並びを直接受ける口。ログは今 `"Scene candidate excluded by condition"`（trace）・`"Condition compares a non-number …"`（warn）で、欄に `scene = fn_name` を出す。選択肢用には欄（飛び先）を変える必要がある（要件 2.3「同じログ」と 2.5「選択肢の飛び先を出す」の折り合い。**未**） |
| Lua の表 → 倉の項目 | `crates/pasta_lua/src/runtime/finalize.rs` 181 行 `scene_attr_from_item`（`op` があれば条件、`＄` で始まればフラグ） | **有**（今は非公開の関数） |
| Lua への口 | `crates/pasta_lua/src/search/context.rs` 507 行 `impl UserData for SearchContext`（`search_scene` などのメソッド） | **新**: 例 `SEARCH:conds_met(items, var, save, 表示用の名前)` |
| 変数の表 | `act.var`（act ごとに 1 つ。`init_scene` が返す）、`act.save`（`pasta.save`）。シーンの条件は `SCENE.search` が `act.var`・`act.save` を渡して評価している（`scene.lua` 191 行） | **有**: 要件 2.2 は同じ表を渡すだけ |
| 行の閉じ方・台詞の数え方 | `shiori/sakura_builder.lua`（934 行）508 行 `find_line_ends`（`choice` で行を閉じる）・758 行 `BUILDER.speaks`（`choice` を台詞と数える） | **有**: トークンを積まなければ自然に「書かなかったとき」と同じ（要件 2.4） |
| 全部外れたときの注意（要件 3.2） | — | **新**: `act:choice` で落とした数・出した数を、組み立て（`ACT_IMPL.build` 640〜665 行）か `SHIORI_ACT_IMPL.build`（`shiori/act.lua` 70 行）で見る。どの範囲（1 回の出力か、1 つのシーンか）で数えるかは決める必要がある（**未**） |
| 選ばれた後の振り分け | `shiori/event/choice_select.lua` 49〜67 行 | **有**（変えない。要件 2.7） |

### 要件 4: ミリ秒化

| 物 | 場所 | 状態 |
|---|---|---|
| 生成 | `scope_gen.rs` 366 行 `generate_choice_timeout`（1 つ目の引数が整数・小数なら値、ほかは `nil`） | **有**（値の意味が変わるだけ） |
| 蓄積 | `act.lua` 344 行 `ACT_IMPL.choice_timeout(self, seconds)`、トークン `{ type = "choice_timeout", seconds = … }` | **足す**: 引数名・欄の名前（`seconds` → ミリ秒の名前）と第 2 引数 |
| 組み立て | `sakura_builder.lua` 661〜663 行 `local ms = inner.seconds and math.floor(inner.seconds * 1000) or 0` | **足す**: `* 1000` を外す。**未**: 要件 4.2 の「切り捨て」は `math.floor`（負の小数は小さい方へ。`-1.5` → `-2`）か 0 への切り捨て（`-1`）か。0 と -1 はどちらも正典で「タイムアウトしない」なので、負の小数の扱いを決めておけばよい |
| 正典 | ukadoc `\![set,choicetimeout,時間]`: 単位はミリ秒、0 か -1 でタイムアウトしない、**時間を省略するとデフォルト値に戻す**、そのスクリプトの中だけ有効、選択肢より後ろに書いても有効 | 参考: pasta は引数なしでも `0`（タイムアウトしない）を出すので、正典の「省略」とは違う意味を当てている（今のまま。要件 4.3） |
| ミリ秒を固定しているテスト | `sakura_builder_test.lua`（21 か所）・`act_choice_test.lua`（14）・`choice_timeout_transpile_test.rs`（21）・`record_wiring_scope_test.rs`（9）・`call_execution_correctness_e2e_test.rs`（6）・`shiori_act_test.lua` 931 行（`\![set,choicetimeout,30000]`）ほか 20 ファイル余り | **制**: 要件 12.3 で同じ変更で直す。`seconds` の欄名を固定したテスト（`sakura_builder_test.lua` 3257 行など）も変わる |
| `pasta.toml` の間隔 | `talk_interval_min` など | 触らない（要件 4.6） |

### 要件 5・6: 時間切れの飛び先と `OnChoiceTimeout`

| 物 | 場所 | 状態 |
|---|---|---|
| 2 つ目の引数の文法 | `grammar.pest` 245〜250 行 `cue_cmd_args`・`cue_arg`（`cue_arg_at_ref \| cue_arg_var \| number_literal \| string_literal \| cue_arg_id`）。区切りは `comma_sep`（`、`・`，`・`,`）、括弧は全角・半角 | **有**: `！select（２００００、時間切れ）` は今でも `[Integer(20000), Ident("時間切れ")]` に読める。`number_literal` は全角数字も読む（160 行 `digit`） |
| 2 つ目の引数の種類 | `CueArgToken::Ident`・`StringLiteral`・`AtRef`・`Var`・`Integer`・`Float` | **未**: `「時間切れ」`（引用）・`＠時間切れ`・`＄変数`（動的な飛び先）・数を書いたときをどう読むか |
| 生成 | `scope_gen.rs` 366 行。`！select` は `329〜334` 行で `act:cue` と分かれる（`cue-command-runtime` が入れた分岐） | **足す**: `act:choice_timeout(ms, "時間切れ")` |
| 覚える所 | `STORE`（`store.lua`。`STORE.reset` で消える＝reload をまたがない） | **新**: 飛び先と、`！select` を実行したときのグローバルシーン（`act:choice` の `scope` と同じく `self.current_scene.__global_name__`） |
| 「返した応答に入った物だけ確定」の型 | `cue_state.lua` 67 行 `stage`・97 行 `returned`（NOTIFY でない 200 の本文に組み立てた文字列が入ったか）・107 行 `commit_returned`。`pillar.lua` 348 行 `stage`・409 行 `commit_returned`。確定の呼び出しは `shiori/entry.lua` 110〜111 行 | **有**: 同じ型で「控え → 出口で確定」。要件 6.6 の「中身のある別のさくらスクリプトを返したら忘れる」は、出口で「200 の本文があり、控えが入っていない」ときに消す、と書ける |
| `OnChoiceTimeout` の Reference | ukadoc: Reference0 は時間切れになったスクリプト | **未**（別案の材料）: Reference0 と、覚えたときのスクリプトを突き合わせれば「後から別のスクリプトを返したか」を見ずに済む。ただし SSP が Reference0 に入れる文字列が、pasta が返した Value と同じか（`RES.build` は CR・LF を空白にする・`\e` の有無など）は確かめが要る |
| 受け口 | `shiori/event/init.lua` 85〜92 行で既定のハンドラを読み込む。`REG.OnChoiceSelectEx = REG.OnChoiceSelectEx or function(act) … end` の形（`choice_select.lua` 25 行） | **新**: `shiori/event/choice_timeout.lua`（仮）と `init.lua` の 1 行 |
| 振り分け | `choice_select.lua` 49〜67 行: `SCENE.search(id, scope, act)` → `SCENE.search(id, nil, act)`、どちらも無く条件漏れなら `FAILURE.raise(SCENE_UNMET)`、名前が無ければ nil（204） | **有**: 要件 6.2〜6.4 は同じ手順。取り出すかは議題 3 |
| 作者の受け口との順番 | `EVENT.fire`（`init.lua` 279 行）: 鎖（`REG:register`）→ `rawget(REG, id)` → 無ければ `EVENT.no_entry`（213 行。`SCENE.co_exec(act, req.id)`）。`OnChoiceSelectEx` の既定は、まず `SCENE.co_exec(act, "OnChoiceSelectEx")` で作者のシーンを試す（作者のシーンが先） | **制**: `REG.OnChoiceTimeout` を置くと no_entry が呼ばれなくなる。要件 6.7（飛び先が無ければ今と同じ）は、受け口の中で `SCENE.co_exec(act, "OnChoiceTimeout")` を呼ぶ形になる。要件 6.8 は `OnChoiceSelectEx` と逆の順番（議題 7）。作者が `scripts/` で `REG.OnChoiceTimeout` を書けば既定は置き換わり、飛び先は使われない（文書に書く事柄） |
| `＆再生モード` | まだ無い（`novel-talk-flow`） | 要件 6.9 は「今は何もしない」で満たす |
| 完全一致のモード | `SCENE.search(…, how=nil)` は `[scene] match` に従う（`context.rs` 118 行 `scene_match`） | **有**（要件 6.2） |

### 要件 7: Lua の口

| 物 | 場所 | 状態 |
|---|---|---|
| `act:choice_timeout` | `act.lua` 344 行 | **足す**: ミリ秒・第 2 引数 |
| `act:choice` | `act.lua` 333 行 | 条件を渡さない呼び出しは今のまま（要件 7.3）。条件を Lua から渡せる形にするか（第 3 引数を公開の API とするか）は要件に無い（**未**） |
| 文書 | `book/src/lua/script-api.md` 507〜546 行、`lua/patterns.md` 73 行 | **足す** |

### 要件 8: 検査

| 物 | 場所 | 状態 |
|---|---|---|
| 構文エラー | `validate/syntax.rs`（`pasta_dsl` の構文エラーを `Syntax` にする） | **有**: 文法で弾けば実行時と同じ判定になる（要件 8.1） |
| 未代入の注意 | `validate/conditions.rs` 20〜62 行 `unassigned`（ファイル属性・グローバル・ローカルの属性を集める） | **足す**: 選択肢の行の条件も集める（数行） |
| 選択肢の飛び先 | `validate/references.rs` 77〜96 行（`local_candidates` → `global_candidates`、`mode.for_call(false)`、`not_scene_choice` で `On`・`script:` を見ない） | **足す**: `LocalSceneItem::CueCommand(cmd) if cmd.command == "select"` の 2 つ目の引数を同じ探し方で見る。`On`・`script:` の扱いは議題 2 に従う |
| ト書きの検査 | `validate/cues.rs` 29 行で `select` を除いている | **有**: 2 つ目の引数で `cue-bad-args` などは出ない（要件 8.4・5.5 と合う） |
| 報告の種類 | `validate/report.rs` 63〜66 行 `CondVarUnassigned`・`ChoiceTargetMissing`、73〜94 行の重さの表 | **足す**（新しい種類にするなら）。議題 4 |
| 一致テスト | `tests/validate_parity_test.rs`: 読み込み失敗（356 行）・静的な Call の検索（1018 行）・ト書きの字面の引数（1089 行）はあるが、**選択肢の飛び先の一致テストは今も無い** | **新**: 時間切れの飛び先（と、ついでに選択肢の飛び先）を実行時の `SCENE.search` と照らすテスト |
| マニュアル | `book/src/debug/validate.md` 200 行（`cond-var-unassigned`）・213 行（`choice-target-missing`）・99 行（`！select` を除く） | **足す** |

### 要件 9: エディタ

| 物 | 場所 | 状態 |
|---|---|---|
| LSP | `crates/pasta_lsp/src/analysis/visit_action.rs` 31〜36 行（選択肢は行末のコメントだけ）・216〜231 行 `visit_choice_comment`。属性の色は `visit_scope.rs` 88 行 `visit_attr`（同じ `AnalysisEngine` の impl なので呼べる） | **足す**: 条件ごとに `visit_attr`。**制**: `visit_attr` も行末のコメントを積むので、`visit_choice_comment` と二重にならないようにする |
| VSCode | `editors/vscode/syntaxes/pasta.tmLanguage.json` 142〜159 行 `#choice`（`(「[^」]*」)?[\s　]*([＃#].*)?`、行末 `$` なし）。属性の色は 67 行 `#cond-attr`・79 行 `#decl-rest` | **足す**: 見出しの後ろに `[＆&]…` の捕まえを足し、`#cond-attr` を当てる |
| VSCode のテスト | `editors/vscode/src/test/tmGrammar.test.ts` | **足す** |
| 同じ文法定義を使う所 | `book/tools/highlight/`（マニュアルの色付け）・`editors/recipe/src/editor.ts` | 文法定義を直せば追従する。マニュアルの色の自己テスト（`highlight-html-test.mjs`・`tokenizer-test.mjs`）が期待値を持っていれば直す |
| `！select` の 2 つ目の引数 | 今の `#cue-command` の引数の色（`#cue-arg-ident` など） | **有**（要件 9.3） |

### 要件 10〜11: 見本・入門・マニュアル・スキル・申し送り

| 物 | 場所 | 状態 |
|---|---|---|
| 見本の辞書 | `crates/pasta_sample_ghost/ghosts/hello-pasta/ghost/master/dic/09-choice.pasta` 4 行目（注記）・11 行目（`!select(10)`）。CRLF | **足す**。**制**: 根の `.gitattributes` で `eol=crlf`（`updates.txt` のハッシュ） |
| 段の表 | `crates/pasta_sample_ghost/STAGES.md` 19 行（`!select(秒)`） | **足す** |
| 入門 9 章 | `book/src/getting-started/09-choice.md` 24・31 行（写し）・47 行（表「10 秒にする」）・51 行（`(10)` の空白の説明）・95 行（目次「`!select(秒)`」） | **足す**。**制**: `book/tools/tutorial-check.mjs` が辞書と章の写しの逐語一致を検査するので、辞書と章は同じ変更で直す |
| マニュアル（brief が挙げた所） | `grammar/block-structure.md` 283・285・292・303・318・427（「`！select` だけは秒で書く」）・491〜505 行（`### select` の表と例）、`lua/script-api.md` 198・507〜546 行、`lua/patterns.md` 73 行、`internals/talk-output.md` 73・112（トークンの欄 `seconds`）・152（「`seconds` の 1000 倍」）ほか | **足す** |
| マニュアル（brief に無かった所） | `grammar/index.md` 36・54 行（`！select（10）`。秒とは書いていないが例）、`internals/transpiler.md` 250 行（「`act:choice_timeout(秒数)`」）、`reference/pasta-toml.md` 257 行（`!select` の制限時間の言及。単位なし）、`internals/execution-model.md` 193 行（既定の OnChoiceSelectEx の表。時間切れの受け口を足す所）、`internals/shiori.md` 115・420 行（既定ハンドラの一覧） | **足す**（要件 10.4 の「ほかに秒と書いた所」と、既定の受け口の一覧） |
| `lua/shiori-events.md` | 124 行（既定ハンドラの表に `OnChoiceSelectEx` だけ） | **足す**（要件 10.6） |
| 文法ステアリング | `.kiro/steering/grammar.md` 27・32 行（「`!select` だけが選択肢の制限時間を設定し、他は何もしない」は `cue-command-runtime` の後で既に古い）・70〜71 行（`choice_timeout` の欄 `seconds`） | **足す**（要件 10.7） |
| スキル references | `book/tools/gen-skill-refs.mjs` が `.claude/skills/pasta-ghost-authoring/references/`・`pasta-lua-coding/references/` を作る（`block-structure.md`・`grammar-index.md`・`script-api.md`・`shiori-events.md` などが該当） | **制**: `.claude/skills` の書き換えは分類器が自己改変として拒むことがある（メモリの記録）。再生成のコミットは開発者の許可が要る場面がある |
| 申し送り | `.kiro/steering/roadmap.md` 423〜425 行「次のリリースへの申し送り」（`/release` が段 3 の手順 0 で読む） | **有**（要件 11） |

### 要件 12: 互換と検証

- 条件の無い行・2 つ目の引数の無い `！select` の生成は、今の `act:choice("t", "d")`・`act:choice_timeout(n)` のまま書ける（要件 12.1・12.2）。
- 端から端のテストの置き場は、`pasta_lua/tests/`（`scene_pick_modes_e2e_test.rs` などの e2e）と `pasta_shiori/tests/`（`call_execution_correctness_e2e_test.rs` が `choicetimeout` を固定している）が候補。`OnChoiceTimeout` を投げて飛び先が走るテストは今は無い。
- x86 と x64（要件 12.6）: `scene_cond.rs` の `Operand::from_lua` は `mlua::Integer` の幅の違い（x86 で i32）を既に吸収している。ミリ秒の値は Lua の数のまま運ぶので幅の問題は出にくい。

## 3. 実現の案

### 案 A: 今ある物に足す（取り出しはしない）

- 文法に `choice_cond = { attr_marker ~ ( attr_cond | attr_flag ) ~ s }` を足し、`choice_line` の後ろに `s ~ choice_cond*`。`ChoiceNode` に `conds: Vec<Attr>`。
- `generate_choice` が条件のある行だけ `act:choice("t", "d", { … })` を出す。`ACT_IMPL.choice` が `@pasta_search` の新しいメソッドで量り、外れたら積まない。
- `generate_choice_timeout` が 2 つ目の引数を渡す。`ACT_IMPL.choice_timeout(ms, target)` がトークンに飛び先とグローバルシーンを載せる。
- `SHIORI_ACT_IMPL.build` で飛び先を控え（`cue_state` の型）、`entry.lua` の出口で確定。新しい `REG.OnChoiceTimeout` が控えを読み、`choice_select.lua` と同じ手順を**書き写して**探す。
- 良い所: 触るファイルが少ない。`choice_select.lua` を触らないので、`scene-anchor-link`・`novel-talk-flow` との衝突が小さい。
- 悪い所: 振り分けの手順が 2 か所になる（条件漏れの失敗表記の主語だけが違う同じコード）。後で `novel-talk-flow`・`scene-anchor-link` が 3 か所目を書く恐れ。

### 案 B: 振り分けを取り出し、受け口を新しいファイルにする

- 案 A に加えて、`choice_select.lua` の 49〜67 行を `SCENE`（`scene.lua`）か新しいモジュールの関数（例: `route_choice(act, id, scope, subject)` → コルーチン｜nil）に取り出し、`OnChoiceSelectEx` と `OnChoiceTimeout` の両方から呼ぶ。
- 飛び先の覚え方は新しいモジュール（例: `pasta/shiori/choice_timeout.lua`）にまとめ、`stage`・`commit_returned`・`take` を持たせる（`cue_state.lua`・`pillar.lua` と同じ顔）。
- 良い所: 要件 6.2「同じ規則で探す」がコードの上で 1 か所になる。下流の spec（`novel-talk-flow`・`scene-anchor-link`）が同じ関数を使える（brief の Downstream）。覚え方の単体テストが書きやすい。
- 悪い所: `choice_select.lua` を触るので、同じウェーブの spec と重なる（今のウェーブでは重ならない見込み）。取り出しのリファクタリングに特性化テストを先に置く手間（`choice_select_test.lua` は既にある）。

### 案 C: 条件の評価を生成の側へ寄せる（比較のため）

- 選択肢の行の条件を、生成のときに Lua の `if` へ書き下す（`if (save["x"] or 0) >= 3 then act:choice(…) end`）。
- 良い所: Rust の口を足さない。実行時の呼び出しが無い。
- 悪い所: 比べ方（数として読める文字列・nil を 0 とみなす・真偽値・大小比較の warn）を Lua に書き写すことになり、要件 2.3「同じ結果・同じログ」を 2 か所で守り続けることになる。brief の暫定設計（Lua に書き写さない）とも合わない。**推奨しない。**

### 条件を量る口の形（案 A・B に共通する小さな選択肢）

| 形 | 中身 | 長所 | 短所 |
|---|---|---|---|
| 口 1: 項目の表を渡す | `SEARCH:conds_met({ {key, op, value}, … }, var, save, label)`。Rust で `scene_attr_from_item` → `evaluate`・`lookup` | 生成は `set_scene_attrs` と同じ項目の形。Lua から作者も使える | 呼ぶたびに表を写す（選択肢の行は少ないので問題になりにくい） |
| 口 2: 登録して番号で引く | 読み込みのときに条件の並びを倉に積み、`act:choice` は番号を渡す | 実行時の写しが無い | 倉・番号の管理が新しく要る。部分解析・行の対応との整合が増える |

口 1 で足りる見込み。`scene_attr_from_item` を `finalize.rs` から `search` 側でも使える所へ出す（`pub(crate)`）のが最小。

## 4. 議題ごとの根拠

1. **選択肢の行に書ける物と、比べ方の口**（Req 1.3・2.3）
   - 宣言を外す規則は 1 行（`attr_cond | attr_flag` だけを選ぶ）。今の `attr` 規則を使うと `key_attr` も通るので、そのままは使えない。
   - 構文エラーの文面: 規則から外すと pest の一般のエラーになる。専用の文面（「選択肢の行には条件とフラグだけを書ける」）にするなら、宣言も文法で受けてパーサーで `ParseError` を作る。どちらでも `pasta_check` の `Syntax` と実行時の読み込み失敗は一致する（同じ `pasta_dsl` を通る）。
   - 比べ方は `scene_cond.rs` の `evaluate`・`lookup` をそのまま使える。ログの文と欄（`scene = fn_name`）は選択肢用に変える必要があり、「同じログ」をどこまで同じにするか（warn の文は同じ・欄が違う、など）を決める。
2. **時間切れの飛び先を探す範囲と覚え方**（Req 5.4・6.2〜6.6・6.10）
   - 探し方は `choice_select.lua` 49〜67 行と同じに書ける。スコープは `act:choice` と同じ `self.current_scene.__global_name__`（Call で呼んだ先の `！select` はそのシーンのグローバル）。
   - 覚え方の候補: (a) 組み立てで控え、出口で「返した 200 の本文に入っていれば確定、別の中身のある 200 なら消す」（`cue_state.lua`・`pillar.lua` と同じ型）、(b) Reference0（時間切れになったスクリプト）と控えたスクリプトを突き合わせる（SSP の Reference0 の中身を確かめる要あり）、(c) 両方（突き合わせで確かめ、合わなければ使わない）。
   - 「中身のある別のさくらスクリプト」の判定は、NOTIFY・204・空の Value をどう数えるかで変わる。`CUE_STATE.returned` はすでに「NOTIFY でない 200 の本文に入ったか」を判定している。
   - 1 つの出力に `！select` が 2 回: 組み立てで最後の `choice_timeout` トークンの飛び先を使えば要件 5.4 になる。チェイントークで出力が分かれるときは、出力ごとに控えが替わる。
   - reload: `STORE.reset` と Lua の VM の作り直しで消える（`store.lua` 96〜111 行）。保存（`pasta.save`）に入れなければ要件 6.10 は自然に満たす。
   - `On`・`script:` で始まる飛び先: 選択肢では SSP が `\q` の ID として直接扱う（`sakura_builder.lua` 32 行・検査の `not_scene_choice`）。時間切れでは SSP は飛び先を知らないので、pasta が「シーンの名前として探す」か「イベントとして起こし直す／スクリプトとして返す」かを決める必要がある。シーンの名前として探すなら、検査の `not_scene_choice` は時間切れの飛び先には当てない。
   - 2 つ目の引数の書き方: `「時間切れ」`（引用）・`＠時間切れ`・`＄変数`（実行時に決まる飛び先）・数。生成は `CueArgToken` の種類で分けられる。`＄変数` を許すなら検査は動的な Call と同じく数えるだけになる。
3. **振り分けを関数として取り出すか**: 取り出す対象は `choice_select.lua` 49〜67 行の 20 行足らず。違いは失敗表記の主語（`OnChoiceSelectEx ＞名前` と `OnChoiceTimeout ＞名前` など）とスコープの決め方（Reference2 か、覚えたグローバルシーンか）だけ。`choice_select_test.lua` が既にあるので、特性化テストを先に置く手順（メモリ「リファクタリングは安全かつ可逆に」）が取りやすい。
4. **`pasta_check validate` に足す物**
   - 宣言・書き方の誤り: 文法で弾けば `Syntax`（誤り）で自動的に実行時と一致。
   - `cond-var-unassigned`: `conditions.rs` の `unassigned` が集める属性に選択肢の行の条件を足すだけ。
   - 時間切れの飛び先: `references.rs` の選択肢と同じ探し方を `！select` の 2 つ目の引数に当てる。名前を分けるなら `FindingKind` を 1 つ足し、`report.rs` の重さの表・`msg`・`validate.md` の表に足す。分けないなら `choice-target-missing` の文（`msg::choice_target_missing`）が「選択肢行のジャンプ先」と言っているのを広げる必要がある。
   - 一致テスト: 選択肢の飛び先の一致テストは今も無いので、時間切れの飛び先と一緒に足すと、`references.rs` の探し方と実行時の `SCENE.search` の一致が両方守れる。
5. **条件を満たす選択肢が 1 つも無いとき**（Req 3）
   - 今の組み立ては、選択肢が無くても `\![set,choicetimeout,…]` をそのまま出す。正典では「そのスクリプトの中だけ有効」。選択肢の無いスクリプトで SSP が `OnChoiceTimeout` を起こすかは確かめが要る（起こさないなら、時間切れの飛び先も走らない）。
   - 「すぐに時間切れの飛び先へ進む」案は、`act:choice` の段では全部外れたことが分からない（後ろの行に選択肢があるかもしれない）ので、組み立ての段で判定することになる。
   - warn を出す範囲（1 回の出力・1 つのシーン）を決める必要がある。チェイントークで分かれる出力では、出力ごとに数えるのが組み立ての作りに合う。
6. **リリースノートの文面の置き場**: `roadmap.md` 423〜425 行の「次のリリースへの申し送り」は 1 項目の形と「`v{版}` の後」の頭書きの決まりがある。この spec の完了（`/kiro-complete`）で足すのが仮定どおり書ける。
7. **作者の `＊OnChoiceTimeout` との順番**: `OnChoiceSelectEx` は作者のシーンが先（`choice_select.lua` 27〜31 行）。時間切れで飛び先を先にするなら、2 つの既定の受け口で順番が逆になる。どちらにしても、受け口の中で `SCENE.co_exec(act, "OnChoiceTimeout")` を呼ぶ（no_entry の代わり）ことになる。作者が鎖（`REG:register`）で `OnChoiceTimeout` を受けていれば、既定の受け口より先に走る（`init.lua` 291〜300 行）。
8. **見本・入門に作例を足すか**: `tutorial-check.mjs` が辞書と章の逐語一致を守るので、作例を足すなら辞書と章の両方に同じ物を足すことになる（hello-pasta の辞書は CRLF・`updates.txt` のハッシュが変わる）。単位の直しだけでも、辞書は変わるのでハッシュは変わる。

## 5. 規模と危うさ

- **規模: M〜L**（目安 6〜8 タスク）。文法と構文木と生成 1〜2、実行時の条件と Rust の口 1、時間切れの控えと受け口（と取り出し）1〜2、ミリ秒化とテストの期待値の書き換え 1、検査とエディタ 1、文書・見本・入門 1、端から端のテスト 1。テストの期待値の書き換え（20 ファイル余り）が量として効く。
- **危うさ: 中**。新しい技術は無く、型はどれも今ある（条件の評価・控えて出口で確定・既定の受け口）。危うさは (1) 時間切れの飛び先の覚え方と SSP の実際の動き（Reference0・選択肢の無いスクリプトの時間切れ）の食い違い、(2) `choice_select.lua` の取り出しで今の振り分けを壊すこと、(3) 層が広く、文書と `.claude/skills` の再生成まで同じ変更に入ること。

## 6. 設計フェーズへの持ち越し

### 推奨の方向（決定ではない）

- 案 B（条件の口は口 1、振り分けは取り出す、覚え方は `cue_state.lua` と同じ控えて出口で確定）。
- 文法は `choice_cond`（条件とフラグだけ）を足す。宣言の専用のエラー文にするかは議題 1 で決める。
- `ACT_IMPL.choice` に第 3 引数（条件の項目）を足す。条件の無い生成は変えない。

### 設計で決める事（要件ディスカッションで設計へ回した物）

1. 条件を量る口の形（口 1 の項目の表を渡す形を推奨。`scene_attr_from_item` を `search` 側からも使える所へ出す）。`act:choice` の第 3 引数（条件の項目）は生成の内部の形で、作者向けの Lua API として文書に載せない。
2. 選択肢の振り分け（`choice_select.lua` 49〜67 行）を関数として取り出し、`OnChoiceSelectEx` と `OnChoiceTimeout` の両方から呼ぶ（案 B の方向。取り出しは特性化テストを先に置く）。置き場と、失敗表記の主語の作り方。
3. 時間切れの飛び先の覚え方: (a) 組み立てで控えて出口で確定（`cue_state.lua`・`pillar.lua` の型）、(b) Reference0 と突き合わせる、(c) 両方。「中身のある別のさくらスクリプト」の線引き（NOTIFY・204・空の Value）。
4. 選択肢が全部条件で外れたことを判定する段（組み立て）と、数える範囲（1 回の出力。チェイントークで分かれた出力ごと）。
5. 負の小数のミリ秒の丸め（`math.floor` か 0 への切り捨てか）と、トークンの欄の名前（`seconds` → ミリ秒の名前）。
6. LSP で `visit_attr` を使い回すときの行末のコメントの二重、`ChoiceNode` の `Eq` の derive、`partial.rs` の `shift_choice` で条件の span をずらすこと。
7. `.claude/skills/*/references/` の再生成のコミットが分類器に拒まれたときは、入った分と残りを示して開発者の許可を求める。

### 調べが要る事（Research Needed）

1. SSP の `OnChoiceTimeout` の Reference0 の中身（pasta が返した Value とどこまで同じか）。覚え方 (b)・(c) を選ぶなら必須。
2. 選択肢の無いスクリプトに `\![set,choicetimeout,N]` があるとき、SSP が `OnChoiceTimeout` を起こすか（議題 5 の案の比較に効く）。
3. 時間切れの最中に SSP が別のスクリプト（OnSecondChange の自発トーク・NOTIFY など）を受けたときの選択肢の扱い（要件 6.6 の「中身のある別のさくらスクリプト」の線引き）。
4. 負の小数のミリ秒の丸め（`math.floor` か 0 への切り捨てか）。
5. マニュアルの色付けの自己テスト（`book/tools/highlight/*-test.mjs`）と `tmGrammar.test.ts` が選択肢の行の期待値を持っているか。
6. `.claude/skills/*/references/` の再生成のコミットに開発者の許可が要るか（分類器の拒否の前例あり）。

---

# 設計フェーズの調べと決定（2026-12-07）

## Summary

- **Feature**: `choice-condition-timeout`
- **Discovery Scope**: Extension（今ある文法・生成・実行時・検査・エディタに足す。新しい依存は無い）。手順は light discovery。調べは本体で行い、サブエージェントは使わなかった（触る所がギャップ分析で行番号まで測ってあり、残りは数ファイルの読み直しで足りたため）。
- **Key Findings**:
  - 宣言を専用の文の構文エラーにするのは、文法で `attr`（宣言を含む）を一度受け、`parse_choice_line` で `AttrBody::Decl` を `syntax_error`（`parser/mod.rs` の既存の関数）にすれば足りる。`pasta_check` の `Syntax` と実行時の読み込みは同じ `pasta_dsl` を通るので、一致は構造で保たれる。
  - 時間切れの飛び先の覚え方は、`cue_state.lua`・`pillar.lua` と同じ「組み立てで控え、`SHIORI.request` の出口で返した応答に入った物だけ確定」の型で書ける。`RES.ok` は空の Value を 204 にするので、「中身のある別のさくらスクリプト」は「NOTIFY でない要求の 200 の応答」と同じ意味になる。SSP の Reference0 の中身に頼らずに要件 6.6 を満たせる。
  - 選択肢が全部外れた判定は、`ACT_IMPL.build`（1 回の出力ごとに呼ばれる。`SCENE.wrap` とチェイントークの `yield` の両方）の頭で、外した印と `choice` トークンの有無を見れば足りる。`FAILURE.raise` はコルーチンの中で投げられ、今の条件漏れと同じ止まり方になる。

## Research Log

### 正典（ukadoc）の `OnChoiceTimeout` と `\![set,choicetimeout]`

- **Sources**: ukadoc `list/shiori-event/choice/OnChoiceTimeout`・`list/sakura-script/choice/bang-set-choicetimeout`（ukadoc MCP で引いた）
- **Findings**:
  - `OnChoiceTimeout` の Reference0 は「タイムアウトしたスクリプト」とだけ書かれている。どこまで pasta が返した Value と同じかは書かれていない。
  - `\![set,choicetimeout,時間]` は単位がミリ秒・そのスクリプトの中だけ有効・選択肢より後ろに書いても有効・0 か -1 でタイムアウトしない・省略でデフォルト値。
  - 選択肢の無いスクリプトに `choicetimeout` を書いたときに `OnChoiceTimeout` が起きるかは、正典に書かれていない（「選択肢がタイムアウトした場合」とだけある）。
- **Implications**: Reference0 と選択肢の無いスクリプトの扱いは確かめられないので、設計はどちらにも頼らない。覚え方は pasta が返した物だけから決め、選択肢が全部外れたときは失敗表記で止める（要件 3。選択肢の無い出力を返さない）。SSP を起動しての確かめはしない。

### 「中身のある別のさくらスクリプト」の線引き（調べが要る事 3）

- **Sources**: `pasta/shiori/res.lua` `RES.ok`（Value が nil・空なら 204）、`pasta/cue_state.lua` `returned`・`commit_returned`、`pasta/shiori/entry.lua` 出口
- **Findings**: pasta の 200 の応答はいつも空でない Value を持つ。NOTIFY の応答はベースウェアが表示しない。
- **Implications**: 確定の規則を「NOTIFY でない要求の 200 なら、その応答に入った控えの飛び先に置き換える（入った控えが無い・飛び先が無いなら消す）。204・NOTIFY・200 以外は触らない」と決められる。

### 負の小数のミリ秒の丸め（調べが要る事 4）

- **Findings**: 正典で意味が決まっているのは正の数・0・-1 だけ。`math.floor` は -1.5 を -2（意味の決まっていない値）にする。0 へ向けた切り捨ては -0.5 を 0、-1.5 を -1 にし、どちらも正典の「タイムアウトしない」に入る。
- **Implications**: 0 へ向けた切り捨てを採る（-0 は 0 と書く）。決定ではなく仮定として設計ディスカッションに回す。

### 色付けの自己テスト（調べが要る事 5）

- **Findings**: `book/tools/highlight/highlight-html.mjs`・`tokenizer-test.mjs` は `editors/vscode/syntaxes/pasta.tmLanguage.json` をそのまま読む。選択肢の行の期待値を持つのは `editors/vscode/src/test/tmGrammar.test.ts` と `crates/pasta_lsp/tests/semantic_token_test.rs`（`test_trailing_comment_choice_only`）。
- **Implications**: 文法定義を直せばマニュアルの色付けも追従する。期待値は上の 2 ファイルに足す。

### 既定の受け口の一覧を持つテストと文書

- **Findings**: `crates/pasta_lua/tests/shiori/mouse_event_test.rs` の `DEFAULT_HANDLER_EVENTS`、`book/src/internals/shiori.md`（115・420 行）・`execution-model.md`（193 行）・`internal-modules.md`（STORE の欄と `STORE.reset`）・`registry-search.md`（350 行。選択肢の振り分けの説明）が既定の受け口と STORE を列挙している。Lua の単体テストは `crates/pasta_lua/tests/lua_specs/init.lua` の一覧に 1 行ずつ足す。
- **Implications**: 要件 10.6 の一覧に、`internal-modules.md`・`registry-search.md` を加える。

### 参照したスキル

- `pasta-ghost-authoring`・`pasta-lua-coding` は、マニュアルから再生成される references の置き場としてだけ見た（設計の判断には使っていない。文法の権威はマニュアル）。

## Architecture Pattern Evaluation

| 案 | 中身 | 長所 | 短所 | 採否 |
|---|---|---|---|---|
| A 足すだけ | 振り分けを `OnChoiceTimeout` に書き写す | 触るファイルが少ない | 振り分けが 2 か所。下流 2 本が 3 か所目を書く | 不採用 |
| B 取り出す | 振り分けを `pasta.choice_route` に取り出し、両方の受け口から呼ぶ。覚え方は `pasta.choice_timeout`（`cue_state` と同じ顔） | 要件 6.2 の「同じ規則」がコードで 1 か所。下流が同じ関数を使える | `choice_select.lua` を触る（特性化テストで守る） | **採用** |
| C 生成で `if` に書き下す | 比べ方を Lua に写す | Rust の口が要らない | 要件 2.3 を 2 か所で守ることになる | 不採用 |

## Design Decisions

### Decision: 選択肢の行の条件の文法とエラー

- **Context**: 要件 1.1〜1.3。宣言は「選択肢の行には条件とフラグだけを書ける」と分かる専用の文の構文エラー。
- **Alternatives**: (1) 文法を `attr_cond | attr_flag` だけにする（pest の一般のエラーになる）。(2) 文法は `attr`（宣言を含む）を受け、パーサーで宣言を専用の文のエラーにする。
- **Selected**: (2)。`choice_line` の見出しの後ろに `(s ~ attr+)?` を足し、`parse_choice_line` が `AttrBody::Decl` を見たら、その属性の位置で `syntax_error` を返す。
- **Rationale**: 1 規則の追加と数行で、要件 1.3 の文と位置が出る。検査と実行時は同じパーサーを通るので一致テストを足さなくても一致する（要件 8.1）。

### Decision: 比べ方の口（Rust の 1 か所）

- **Context**: 要件 2.3（同じ値で同じ結果・同じ warn の文・欄は選択肢の飛び先）。
- **Selected**: `search/scene_cond.rs` の評価の芯を「条件の並び・変数表・ログの主語」を受ける関数に寄せ、シーンの述語（`cond_predicate`）と選択肢の口（`choice_conds_met`）の両方から呼ぶ。Lua の口は `@pasta_search` の新しいメソッド `choice_conds_met(conds, target, var, save) -> boolean`。項目の表から `SceneAttr` へ写す `scene_attr_from_item` は `runtime/finalize.rs` から `scene_cond.rs` へ移して共有する。
- **Rationale**: 比べ方の写しを作らない。ログの欄は `tracing` のマクロで静的に決まるので、主語の種類ごとに 2 つの呼び出しを持つ小さな分岐にする。
- **Trade-offs**: trace の文は選択肢用に `Choice excluded by condition` とする（要件 2.5 は文を縛らない）。warn の文はシーンと同じ（要件 2.3）。仮定として議題に回す。

### Decision: 選択肢が全部外れたときの判定の段

- **Context**: 要件 3.1・3.2。「1 回の出力」はチェイントークで分かれた出力ごと。
- **Selected**: `ACT_IMPL.choice` は外した選択肢を積まず、act に「外した印」（最初に外した選択肢のスコープ）を立てる。`ACT_IMPL.build` の頭で印を取り出して消し、印があり出力のトークンに `choice` が 1 つも無ければ `FAILURE.raise(SCENE_UNMET)` を投げる。
- **Rationale**: `build` は 1 回の出力ごとに必ず通る（`SCENE.wrap` の最後・`ACT_IMPL.yield`）。トークンを積まないので行の閉じ方と台詞の数え方は自然に「書かなかったとき」と同じ（要件 2.4）。
- **Follow-up**: 失敗表記の主語の文面は仮定（`＊{登録名}の選択肢`）として議題に回す。

### Decision: 時間切れの飛び先の覚え方

- **Context**: 要件 5.4・6.5・6.6・6.10。Reference0 の中身は確かめられない。
- **Alternatives**: (a) 控えて出口で確定、(b) Reference0 と突き合わせ、(c) 両方。
- **Selected**: (a)。`SHIORI_ACT_IMPL.build` が組み立てた文字列と、その出力の最後の `choice_timeout` トークン（飛び先・スコープ）を `CHOICE_TIMEOUT.stage` で控える。`SHIORI.request` の出口の `CHOICE_TIMEOUT.commit_returned` が、NOTIFY でない 200 の応答なら、応答に入った控えの飛び先に置き換える（入った控えが無い・飛び先が無ければ消す）。確定した値は `STORE.choice_timeout`（`STORE.reset` で消える）。受け口は `CHOICE_TIMEOUT.take` で取り出して消す。
- **Rationale**: 今ある型（`cue_state`・`pillar`）と同じで、SSP の未確認の動きに頼らない。
- **Trade-offs**: pasta 以外が出した選択肢（SSTP など）の時間切れでも、覚えた飛び先が走りうる。和らげるため、`OnChoiceSelect`・`OnChoiceSelectEx` が届いたら（選択肢の待ちが終わったので）記憶を消す（仮定として議題に回す）。

### Decision: 振り分けの取り出し

- **Context**: 要件 6.2〜6.4・2.7。研究の「設計で決める事」2。
- **Selected**: `choice_select.lua` の 49〜67 行を `pasta/choice_route.lua` の `CHOICE_ROUTE.route(act, id, scope, event)` に取り出す。スコープの確かめ（既知のグローバルシーンでなければ `STORE.last_global_scene`）も中へ入れる。失敗表記の主語は `{event} ＞{id}`。`choice_select.lua` は明示シーンの優先と Reference の読み取りだけを残す。
- **Rationale**: `OnChoiceSelectEx` の今の振る舞い（特性化テスト `choice_select_test.lua`・`scene_condition_e2e_test.rs` の条件漏れの文）を変えずに、時間切れと下流の spec が同じ関数を使える。置き場は SHIORI に依存しないので `pasta/` 直下。

### Decision: `！select` の 2 つ目の引数の誤り

- **Context**: 要件 5.6・8.1（実行時の読み込みと同じ誤り）。`pasta_check` は `pasta_lua` に依存しないので、生成（`pasta_lua`）で弾くと検査と一致しない。
- **Selected**: `parse_cue_cmd_line` が、名前 `select` の行の 2 つ目の引数が `Ident`・空でない `StringLiteral` でなければ、その引数の位置で `syntax_error` を返す。
- **Rationale**: 検査と実行時が同じパーサーを通る（要件 8.1 が構造で守られる）。`cues.rs` が `select` を除いているのとも食い違わない。

### Decision: ミリ秒の丸めとトークンの欄

- **Selected**: トークン `choice_timeout` の欄は `ms`・`target`・`scope`（`wait` の `ms` と揃える）。組み立ては、数なら 0 へ向けて切り捨て（-0 は 0）、数でなければ 0。生成は今のまま（整数・小数をそのまま、ほかは `nil`）。

## Synthesis

- **Generalization**: 「選ばれた・時間切れになった名前を、出したグローバルシーンから探して走らせる」を 1 つの関数（`CHOICE_ROUTE.route`）にした。下流の `scene-anchor-link`（アンカーの選択）も同じ形で使える。インターフェースは一般化し、実装は今の要件の 2 か所だけ。
- **Build vs Adopt**: 新しい依存は無い。比べ方（`scene_cond.rs`）・控えて確定の型（`cue_state.lua`）・構文エラーの関数（`syntax_error`）・条件の項目の形（`set_scene_attrs`）を使い回す。
- **Simplification**: 条件の登録・番号引き（口 2）は採らない（選択肢の行は少なく、表の写しで足りる）。Reference0 の突き合わせは採らない。`act:choice` の第 3 引数は文書に載せない内部の形。`＆再生モード` は無いので何も足さない（要件 6.9）。

## Risks & Mitigations

- `choice_select.lua` の取り出しで今の振り分けを壊す — 取り出しの前に特性化テスト（`choice_select_test.lua` に、Reference2 の有無・条件漏れの文・204 を固定するケースを足す）を置き、1 抽出 = 1 検証 = 1 コミットで進める。
- ミリ秒化でテストの期待値が 20 ファイル余り変わる — 同じタスクで `choicetimeout`・`seconds` を grep して全部直す（要件 12.3）。
- pasta 以外の選択肢の時間切れで覚えた飛び先が走る — 選択のイベントで記憶を消す。残る隙間は文書に書く（Reference0 の突き合わせは、SSP の動きが確かめられた後の別の話）。
- `.claude/skills/*/references/` の再生成が分類器に拒まれる — 入った分と残りを示して開発者の許可を求める（研究の「設計で決める事」7）。
