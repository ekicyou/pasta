# ギャップ分析: scene-stage-attributes

- 測定の base: `5f8600fe`（`cue-command-runtime` が入った `f1c26fd8` の直後）
- 対象: `requirements.md`（Requirement 1〜12。未承認）
- 方針: 決定ではなく、選択肢と事実を並べる。決めるのは要件ディスカッションと設計。

## 1. 分析の要約

- **着いた時は、今のコードで見分けられる。** シーン関数はどれも頭で `act:init_scene` を呼び、途中の行の `＞`・`＠` の単語と関数・`＠＊` の関数は、どれも `ACT_IMPL.restore_scene` を通る（`act:call_restore`・`act:word`・`call_expr`・`act:global_fn`）。最後の行の `＞` は `return act:call(...)`（Lua の末尾呼び出し）で、`restore_scene` を通らない。`restore_scene` に深さを 1 つ足せば、「深さ 0 の `init_scene`」が着いた時になる。イベントの頭も、最後の行の `＞` も、この形になる。
- **足りない物は 3 つ。** (1) `init_scene` にローカルシーンの**登録名**（`選択肢_1`）が届かない。`debug` ライブラリは既定で読み込まない（`StdLib::ALL_SAFE`）ので、呼んだ関数から逆に引く手は無い。(2) 属性の値の「」の有無は、AST（`AttrValue::String` と `AttrValue::AttrString`）には在るが、生成（`attr_value_literal`）で消え、倉には残らない。(3) 「台詞を出さなかったイベントは着いたと数えない」（Requirement 2）のため、柱を `init_scene` で積むだけでは足りず、最初の台詞の 1 本まで持つ所が要る。
- **載せる土台は揃っている。** `cue-command-runtime` が `CUE.push`（検査と失敗の報告）・`CUE.def`（12 個と別名表）・`cue` のトークン・`CUE_RENDER`（同じ値なら出さない・仮の値）・`CUE_STATE`（返した応答だけ確定）を入れた。柱を同じ `cue` のトークンで積めば、出力の形・行末・改行・吹き出しの扱いは同じ名前のト書きと揃う（Requirement 3.6・3.7）。台詞の有無は、`chain-talk-interrupt` の `BUILDER.speaks` とその結果の `act._spoke`（`shiori/act.lua`）が既に数えている。
- **候補の作り**: 判定は `act.lua` に入口だけ（深さと `init_scene` の 1 行）、柱の引き方・持ち方・知らせ・登録・ロードの口は新しい Lua のファイル（仮 `pasta/pillar.lua`）、最初の 1 本まで待つ入口は `shiori/act.lua` の `build`（`sakura_builder.lua` は触らずに済む見込み）。生成は、ローカルの登録名を渡すなら `scope_gen.rs` と見本の期待値ファイルが変わる。
- **調べが要る所**: 知らせを「着いた瞬間」に出すか「台詞の 1 本が決まった時」に出すか（`novel-checkpoint-rollback` の「着いた時の状態で控えを取り直す」と、Requirement 2・9.4 の食い違い）。シーンの頭の `！転換` が柱を包む順（`novel-areka-output`）と、Requirement 3.2 の「柱は、そのシーンのト書きより前」の食い違い。数字で始まる値の並び（`＆環境音：1、2`）が今の文法で読めるか。

## 2. 今の作り（調べた事実）

### 2.1 シーンの入り方と、`init_scene`・`restore_scene`

| 入り方 | 通る所 | `init_scene` の深さ（`restore_scene` の入れ子） | 要件の扱い |
| ------ | ------ | ------------------------------------------------ | ---------- |
| イベント（ふつう・`OnTalk`・時報・マウス・`OnPastaScene`/`OnPastaSceneAt`・`OnSysResume`） | `SCENE.co_exec`・`co_exec_exact`・`co_exec_registered` → `SCENE.wrap` → `EVENT.drive`（`shiori/event/init.lua`） | 0（イベントごとに新しい act） | 着く（1.1） |
| 選択肢（`OnChoiceSelectEx`） | `choice_select.lua` の `SCENE.search` → `SCENE.wrap(result.func)`。ローカルシーンへ直に入り、親の `__start__` を通らない | 0 | 着く（1.1・4.4） |
| 最後の行の `＞` | `return act:call(SCENE.__global_name__, "名前", {}, …)` → `find_handler("scene", …)` → `handler(self, …)`（`act.lua` 700 行） | 呼んだ側と同じ | 深さ 0 なら着く（1.2）、深さ 1 以上なら着かない（1.4） |
| 途中の行の `＞` | `act:call_restore` → `restore_scene(self.call, …)`（`act.lua` 773・794 行） | +1 | 着かない（1.3） |
| `＠単語`（関数）・`＠関数（）`・`＠＄…（）`・`＠＊関数（）` | `act:word`・`call_expr`・`act:global_fn` → どれも `restore_scene` | +1 | 着かない（1.3） |
| チェイントークの続き | `STORE.co_scene` を `EVENT.drive` で再開。新しい `init_scene` は無い | — | 着き直さない（1.6。何もしなくても満たす） |
| 途中の `＞` から戻る | `restore_scene` が `current_scene` などを戻すだけ。`init_scene` は呼ばない | — | 打ち直さない（1.5。何もしなくても満たす） |
| `＞` の先が Lua の関数・`GLOBAL` の関数 | `act:call` が関数をそのまま呼ぶ。`init_scene` は呼ばれない | — | 着かない（1.7。何もしなくても満たす） |
| 作者の Lua の `act:call` / `act:call_restore` | 上の 2 行と同じ | 同じ | 1.8 の仮定どおりになる |
| おすすめメニューのシーン（`recommend.lua` の `run_menu`） | `coroutine.create(fn)` を直に 1 回だけ再開。`act.build` を `ACT.IMPL.build` に差し替え、トークンは捨てる | 0 | 要件に書いていない（議題 1） |
| チェイントーク中断のシーン（`run_interrupt_scene`） | 別の act（`iact`。`build` は `ACT.IMPL.build`）で動かし、トークン列を割り込んだ側の組み立てへ差し込む | 0（`iact` の上） | 要件に書いていない（議題 1） |
| `REG` の鎖のハンドラが見送った act | 鎖の各ハンドラは新しい act を受ける。偽を返した act は捨てられる | 0 | 捨てた act の着き方を数えない作りが要る（議題 3・5） |

- `init_scene(self, scene, scene_name, local_scene_name, line_map)`（`act.lua` 208 行）が受けるのは、グローバルの**登録名**（`scene.__global_name__`。例 `会話_1`）と、**書いた名前** 2 つ（エラーの表記用）と行の対応である。**ローカルの登録名は受けない。**
- `init_scene` は、深さに依らず `STORE.last_global_scene` を書き換える（途中の `＞` の先・台詞の無いイベントでも）。選択肢の探索範囲の控えに使う既存の振る舞いで、この spec の範囲の外である（「今のシーン」は `novel-talk-flow` の持ち分）。
- `restore_scene` はエラーで抜けた時に戻さない（止まった場所を STOP が読むため）。深さを足すなら、エラーの時に減らさなくても、その act とコルーチンは捨てられる。

### 2.2 生成の形（`scope_gen.rs`）

- シーン関数は `function SCENE.<登録名>(act, ...)` で、頭に `local save, var = act:init_scene(SCENE, "書いたグローバル名", "書いたローカル名"|nil)` を出す（`scope_gen.rs` 251 行）。登録名（`SceneRegistry::registered_name(name, counter)`）は生成の時に分かっている。
- 行の対応（4 つ目の引数）は、整形の後に `transpiler.rs` の `fill_line_maps` が、`init_scene` の行の**最後の `)` の前**へ足す。引数を足すなら、この差し込みの位置と並びの順を合わせて直す必要がある。
- `init_scene(` を含む所は 88 か所（`act.lua`・生成・見本の期待値ファイル 2 つ・Rust の生成と結合のテスト・Lua のテスト 8 本ほど）。引数の並びを変えると、その多くに波及する。末尾に足す形なら波及は小さい。
- 属性は、`create_scene` の行の後ろへ `; PASTA.set_scene_attrs(SCENE, "関数名", { … })` を続けて出す（行を足さない。行の対応がずれるため）。グローバルの `__start__` の並びはファイル属性を含み（受け継ぎと畳みの後）、名前付きローカルは自分の属性だけ（`merge_attrs(&[], &local_scene.attrs)`）。

### 2.3 属性の倉（`scene.lua`・`store.lua`）

- `SCENE.set_attrs(scene_table, local_name, items)` が `STORE.scene_attrs[global][local] = items` を書く。`SCENE.attrs(global, local)` は `{ key, op, value }` だけを写して返す（倉は書き換わらない）。項目に別の欄を足しても、`SCENE.attrs` が返す形は変わらない。
- 値の字句は `attr_value_literal`（`scope_gen.rs` 525 行）で、`AttrValue::String(s) | AttrValue::AttrString(s)` を同じ文字列にする。**「」で囲んだ値（`String`）と囲まない値（`AttrString`）の区別は、ここで消える。** `pasta_check` の `scene_attr_value` も同じく畳む。
- 文法: `attr_value = number_literal | string_literal | attr_string`。`attr_string` は空白・`：`・`＆`・コメントの印を含まない字の並びで、`、` `，` `,` は含められる。`＆曲：「」` は空の `String`。
- `STORE.reset()`（読み直し）は `scene_attrs` も `cue_state` も空にする。Requirement 4.7（読み直した後は新しい属性で打つ）は、実行時に倉を引けば満たす。

### 2.4 ト書きの仕組み（`cue-command-runtime` が入れた物）

- `CUE.push(act, name, target, argv, refs)`（`cue.lua` 244 行）: 定義を引き、対象と引数を検査し（合わなければ `FAILURE.report` で失敗の表記を積んで積まない）、`{ type = "cue", def, target, args }` を `act.token` に積む。`時間で次へ` はトークンを積まず `act.cue_marks.next_ms` に書く。
- `CUE.def(name)`: 12 個（`CUE.KNOWN`）→ 別名表（`pasta.toml` の `[cue.alias]`。配列か `{ tag, remain }`）→ 知らない名前（瞬間の命令・頭は名前そのもの）の順。柱の絞り込み（Requirement 5.1）は「`CUE.KNOWN[name]` か別名表に在るか、登録された柱か」で書ける。
- 別名表は読み込みで検査済み（`pasta_core/src/registry/cue_alias.rs` の `is_reserved`）: `select`・`＄` で始まる名前・12 個・選び方の予約の 6 つは別名にできない。よって 12 個と別名表から引く限り、Requirement 5.2 の名前は最初から入らない。**Lua の側には選び方の予約の 6 つの一覧が無い**（Requirement 8.4 の登録の検査に要る）。
- 対象の要る 4 個（位置・重ね順・大きさ・透明度）を対象なしで積むと、`check_known` が「対象にアクターが要る」で失敗を報告する（Requirement 5.4 の仮定と同じ動き）。引数の誤り（5.5）も同じ道で報告される。
- `CUE_RENDER.render`（`shiori/cue_render.lua`）: 残る命令は、この 1 本の仮の値（`ctx.pending`）か確定した値（`CUE_STATE.get`）と同じなら `""`（Requirement 7.2）。瞬間の命令は `act.cue_instant == false` なら出さない。
- `CUE_STATE`: 仮の値は `stage(script, pending)` で控え、要求の出口（`entry.lua` の `CUE_STATE.commit_returned`）で、NOTIFY でない 200 の本文に入った物だけ確定する。値の鍵は `頭（,区切り）@対象`（音量は `音量@区分`）。
- ト書きのトークンは、まとまり分けで話し手の無いまとまりに入り（`group_by_actor` の else）、組み立てでは改行・外見の記録・装い・列・選択肢の前後を通さず（`sakura_builder.lua` 867 行）、台詞の間では置き場を挟んで 1 つの台詞につながり（`join_cue_talks`）、行末の判定は読み飛ばす（`find_line_ends`）。**柱を同じ `cue` のトークンで積めば、Requirement 3.7 は追加の作りなしで揃う。**
- `CUE.on_push`・`CUE.on_built`・`CUE.define_format` の受け手の口がある（後続の spec 向け）。

### 2.5 台詞の有無（Requirement 2 の材料）

- `SHIORI_ACT_IMPL.build`（`shiori/act.lua` 69 行）は、`ACT.IMPL.build` でまとめた後に `BUILDER.speaks(token)` を数え、`self._spoke` に「この再開の間に台詞があったか」を積む。`EVENT.drive` が再開の前に `_spoke = nil` に戻す。
- `BUILDER.speaks`（`sakura_builder.lua` 758 行）は、**選択肢**と、**字の出る talk**（`emits_text`）を数える。表情だけの talk（字が `\s[5]` だけ）・空の talk・`sakura_script`・失敗の表記・`surface`・`wait` などは数えない。Requirement 2.4（選択肢は数える）とは合う。「アクション行」を字の有無で数えるかは、骨子 8 章の議題 14 の 3（「アクション行の 1 本を返したシーンが、選ばれたシーンである（字の有無に依らない）」）と字面が食い違う（議題 3）。
- ト書きだけの 1 本は、`cue_ctx.cue_only and cue_ctx.cue_seen and not cue_ctx.emitted` のとき `nil`（204）になる。柱を台詞の 1 本にだけ入れれば、Requirement 2.6（柱だけで 204 を 200 に変えない）は自然に満たす。
- `resume_until_valid` は、`nil` の区切り（何も出さない `yield`）を飛ばして次へ進む。「1 回のイベントの応答」は、最初に `nil` でない出力を返した 1 本か、コルーチンの終わりである。
- NOTIFY は `act.req.method` で分かる。`CUE_STATE.commit_returned` も NOTIFY を確定しない。

### 2.6 今の辞書と材料

- リポジトリの `.pasta` で属性を書いているのは `crates/pasta_lua/tests/fixtures/sample.pasta:14`（と、その写しの `.kiro/specs/completed/pasta-vscode-extension/sample.pasta`）の `＆天気：晴れ` だけである。12 個の名前（`＆曲：` など）を属性に書いた物は、`.pasta`・Rust と Lua のテスト・マニュアルのどれにも無い（`.kiro/specs` の文書の中だけ）。値に区切りの字を書いた属性も無い。`[cue` の表を書いた `pasta.toml` も無い。
- よって Requirement 11.1・11.3 は、今のテストと見本の期待値ファイルがそのまま通れば満たす見込みである。ただし生成の形を変える（議題 2）と、見本の期待値ファイルは `init_scene` の行が変わる。作者の手元の辞書は分からない（brief の議題 6）。

### 2.7 マニュアルとスキル references

- `book/src/grammar/block-structure.md` 545 行「そのほかの属性は、今のところシーンの選択・出力を変えない。」と 624 行の値の型の表「`＆背景：教室、夕方` → 文字列 `教室、夕方`（1 つの値で、読点では分けない）」が、Requirement 12.1・12.2 で直す所である。
- 内部設計は `book/src/internals/talk-output.md`（「ト書きの出力」344 行の節が隣）。
- スキル references は `book/tools/gen-skill-refs` で `.claude/skills/pasta-ghost-authoring/references/block-structure.md` などへ再生成する。

## 3. 要件と今の物の対応

印: **在る**＝そのまま使える／**足す**＝作りが要る／**未知**＝調べが要る／**制約**＝今の作りが縛る

| 要件 | 使える物 | ギャップ |
| ---- | -------- | -------- |
| 1.1〜1.2 着く | `init_scene`・`EVENT.drive`・`act:call`（末尾呼び出し） | **足す**: `restore_scene` の深さと、深さ 0 の `init_scene` で着いたと記録する入口 |
| 1.3〜1.5 途中の `＞`・`＠` | `restore_scene` に集まっている | **足す**: 深さ（1.4 は深さが残るので自然に満たす）。1.5 は**在る** |
| 1.6・1.7 再開・関数 | 再開は `init_scene` を呼ばない・関数は `init_scene` を持たない | **在る** |
| 1.8 Lua | `act:call`・`act:call_restore` | **在る**（仮定どおり）。`SCENE.get(...)(act)` を直に呼ぶ Lua は深さ 0 なら着く |
| 2.1 台詞の無いイベント | `_spoke`・`BUILDER.speaks` | **足す**: 最初の 1 本まで持つ所と、数えなかった時に捨てる所（議題 3・4） |
| 2.2 中継のシーン | — | **足す**: 着いた順の控え |
| 2.3・2.4 数え方 | `BUILDER.speaks`（選択肢を数え、ト書きは数えない） | **制約**: 字の無い talk・`sakura_script` を数えない（議題 3） |
| 2.5 NOTIFY | `act.req.method` | **足す**: 判定 1 つ |
| 2.6 204 を変えない | `cue_only` の判定 | **在る**（台詞の 1 本にだけ入れる限り） |
| 3.1・3.2 位置 | `cue` のトークンの扱い | **足す**: 入れる位置の控え（議題 3・6）。**未知**: 転換との順（議題 6） |
| 3.3 1 度だけ | — | **足す**: 打った控えを消す |
| 3.4・3.5 中継・重ね | — | **足す**: 重ね方（議題 7） |
| 3.6・3.7 同じ規則 | `cue` のトークン・`CUE_RENDER`・`CUE_STATE` | **在る** |
| 4.1〜4.3 階層 | `STORE.scene_attrs[global]["__start__"]`（ファイル属性込み）と `[global][local]` | **足す**: 重ねる関数（同じ名前は値をローカル・位置を先） |
| 4.4・4.5 直に入るローカル・同名 | 倉は登録名で引ける | **足す**: ローカルの登録名（議題 2） |
| 4.6 名前なしの `＊` | 別の登録名（`会話_2`）で自分の並びを持つ | **在る** |
| 4.7 読み直し | 実行時に倉を引く・`STORE.reset` | **在る** |
| 4.8・6.6 倉と `SCENE.attrs` を変えない | `SCENE.attrs` は 3 欄だけ写す | **制約**: 「」の印をどこに置くか（議題 8） |
| 5.1〜5.3 打つ名前 | `CUE.KNOWN`・別名表・`is_reserved` | **足す**: 絞り込み（登録された柱を含む）。5.2・5.3 は 12 個と別名表から引く限り自然に満たす |
| 5.4・5.5 誤り | `CUE.push` の検査と `FAILURE.report` | **在る**（検査の道）。**足す**: 報告の時を台詞の 1 本まで待つ（議題 10） |
| 5.6 瞬間の命令 | `CUE_RENDER`（`cue_instant`） | **在る** |
| 6.1〜6.5 値の読み方 | 区切りの字は文法の `comma` と同じ 3 つ | **足す**: 並びへの分け方・「なし」・空。**未知**: 「」の印（議題 8）・数字で始まる並びの構文（7 章） |
| 7.1〜7.4 上書き | `CUE_RENDER` の同じ値・仮の値 | **在る** |
| 8.1〜8.5 登録の口 | `CUE.define_format` の置き換えと警告の流儀 | **足す**: 登録・受け手の呼び方（議題 9）。Lua に選び方の予約の 6 つが無い |
| 9.1〜9.6 知らせの口 | `CUE.on_push` などの受け手の流儀 | **足す**: 口。**未知**: 出す時（議題 5） |
| 10.1〜10.7 ロードの口 | `CUE_STATE.values()`・`CUE.names()`・`CUE.def`・`CUE_STATE.key_of` | **足す**: 口・止める物の一覧（議題 11） |
| 11.1〜11.4 互換とテスト | 今の材料に 12 個の名前の属性は無い | **足す**: 柱のテスト（新しいファイル。`sakura_builder_test.lua` に足さない）と `tests/lua_specs/init.lua` の 1 行 |
| 12.1〜12.5 マニュアル | `block-structure.md`・`talk-output.md`・`gen-skill-refs` | **足す**: 記述 |

## 4. 作りの選択肢

### 4.1 全体の置き方

#### 案 A: 今の部品を広げる（`act.lua`・`cue.lua`・`shiori/act.lua` に直に書く）

- `init_scene` に柱の引き方と控えを、`cue.lua` に登録と知らせを、`shiori/act.lua` の `build` に差し込みを書く。
- ✅ ファイルが増えない。`CUE.push` の内側の関数（`resolve_args`・`fits_rule`）をそのまま使える。
- ❌ brief の制約「足す分は新しい Lua のファイルに置き、`act.lua`・`sakura_builder.lua` には入口だけ」に反する。`act.lua` は `scene-exact-match`・`choice-condition-timeout`・`novel-talk-flow`・`scene-anchor-link` と重なる。`cue.lua` は 391 行で、柱の 4 つの口が入ると責務が 2 つになる。

#### 案 B: 新しいファイルに分ける（仮 `pasta/pillar.lua`）

- 新しいファイル: 柱の名前の絞り込み・階層の重ね・値の読み方・控え（着いた順）・差し込み・登録の口・知らせの口・ロードの口。
- 入口だけ足す所: `act.lua`（`restore_scene` の深さ・`init_scene` から `PILLAR.arrive(self, …)` の 1 行）、`shiori/act.lua` の `build`（差し込みと知らせの 1〜2 行）。`cue.lua` には、検査して積む関数を外から呼べる形が要るなら 1 つ足す（今の `CUE.push` は `act.token` の末尾へ積むので、位置を指定できない）。
- ✅ brief の制約どおり。重なる spec との衝突が入口の数行で済む。テストを新しいファイル（仮 `pillar_test.lua`）に分けられる。
- ❌ `CUE.push` の検査を、位置を指定して積む形で使うために、`cue.lua` に小さな口（例: トークンを返す・積む先の表を受ける）を足す必要がある見込み。

#### 案 C: 混ぜる

- 判定と差し込みは案 B、`CUE` の側にはトークンを作る関数（検査込み・積まない）を 1 つ足す。生成は議題 2 しだい。
- ✅ 案 B の利点を保ち、検査の二重化を避ける。
- ❌ `cue.lua`（`cue-command-runtime` の持ち物で、入った直後）に手を入れる。

### 4.2 部品ごとの選択肢（議題の材料）

各議題の選択肢は 6 章にまとめた。依存の強い組は次の 3 つである。

- 議題 3（持ち方）・議題 4（応答の範囲）・議題 5（知らせの時）・議題 10（失敗の報告の時）は、どれも「着いたことを、いつ確定するか」の一つの問いの面である。
- 議題 2（ローカルの登録名）と議題 8（「」の印）は、どちらも生成（`scope_gen.rs`）を触るかどうかで、見本の期待値ファイルの変更を 1 回にまとめられる。
- 議題 6（転換との順）と議題 7（重ね）は、差し込む位置の決め方で一緒に決まる。

## 5. 規模とリスク

- **規模: M〜L（1〜2 週間）**。判定・持ち方・知らせは新しい形（コルーチンをまたぐ控え・捨てる act）を含む。階層の重ね・値の読み方・登録の口・ロードの口は、今の部品の組み合わせで書ける。brief の見当（7〜9 タスク）と合う。生成を変える場合は、Rust のテストと見本の期待値ファイルの直しが 1 タスク増える。
- **リスク: 中**。`act.lua` の `init_scene`・`restore_scene` は、どのシーンも通る熱い所である（単語の展開も `restore_scene` を通る）。コルーチンの区切り（`yield`・`get_property` のトークンの退避・割り込み・メニュー・鎖のハンドラ）をまたぐ控えの持ち方を誤ると、柱が二重に出る・消える・別のイベントへ漏れる。出力が 1 バイトも変わらない（Requirement 11.1）ことは、柱の名前の属性が今の材料に無いので、今のテストで守れる見込みである。

## 6. 設計判断の項目（要件ディスカッションへ）

1. **着いた時の判定の範囲**（Requirement 1）
   - 判定は「`restore_scene` の深さが 0 の `init_scene`」で足りる（推奨候補。`cue-command-runtime` の暫定設計 7.2 と同じ形）。
   - 要件に書いていない入り方をどう数えるか: おすすめメニューのシーン（`run_menu`。出力を捨てる）・チェイントーク中断のシーン（`run_interrupt_scene`。別の act のトークンを差し込む）・鎖のハンドラが見送って捨てた act。前の 2 つは `build` を `ACT.IMPL.build` に差し替えるので、差し込みを `SHIORI_ACT_IMPL.build` に置けば自然に「数えない」になる。中断のシーンの柱を打つかは、決める必要がある。
2. **ローカルの登録名の手に入れ方**（Requirement 4.4・4.5・9.2）
   - (a) 生成で `init_scene` に登録名を渡す: `scope_gen.rs`・`fill_line_maps`（行の対応を最後の `)` の前へ足す作りなので、引数の並びの順を合わせる）・見本の期待値ファイル 2 つ・Rust のテストが変わる。末尾に足せば Lua のテストの波及は小さい。確実。
   - (b) 検索した所で act に控えて `init_scene` で受け取る: `find_handler`・`choice_select.lua`・`co_exec_exact`・`co_exec_registered`・`get_exact` など入口が多く、L1（`current_scene[key]` の完全一致）は登録名を返さない。生成は変わらないが、漏れやすい。
   - (c) 呼んだ関数から逆に引く: `debug` ライブラリが既定で無い（`StdLib::ALL_SAFE`）ので、できない。
3. **柱を最初の 1 本まで待つ持ち方**（Requirement 2・3.1〜3.4）
   - (a) `init_scene` で `pillar = true` の `cue` のトークンを積み、組み立ての時に台詞が無ければ抜く: 位置は自然に正しい。ただし積む時の検査の失敗の表記（`FAILURE.report` の `raw_script`）が、台詞の無いイベントの応答に漏れ、204 を 200 に変える（Requirement 2.1・2.6 に反する）。表記も印を付けて抜く作りが要る。
   - (b) 着いた事実（登録名・その時の `#act.token`）だけを控え、`SHIORI_ACT_IMPL.build` で台詞が在ると分かってから、控えた位置へ柱のトークンを差し込む: 検査も差し込みの時に行えるので、漏れない。位置の控えは、同じ 1 本の中でしか効かない（`yield` と `get_property` が `act.token` を入れ替える）。前の 1 本から持ち越した物は頭に入れる。台詞の有無は、まとめる前の平らなトークンで数える関数が要る（`BUILDER.speaks` はまとめた後の形を読む）。
   - (c) 出力しない目印のトークン（例 `{ type = "arrive", … }`）を `init_scene` で積み、組み立ての時に柱へ置き換えるか消す: 位置は `get_property` の退避をまたいでも保たれる。ただし `ACT.IMPL.build`（中断・メニューが使う素の組み立て）と `note_cue_only`・まとまり分けが知らない種類なので、どの組み立てでも先に消す所が要る（消し忘れると 204 の判定が崩れる）。
   - 「アクション行」の数え方: `BUILDER.speaks` は字の出る台詞と選択肢を数え、表情だけの行・`sakura_script` だけの行は数えない。骨子 8 章の議題 14 の 3 は「字の有無に依らない」。Requirement 2 をどちらに合わせるか（`novel-talk-flow` の「選ばれたシーン」とも揃える）。
4. **「1 回のイベントの応答」の範囲**（Requirement 2.1）
   - 応答は、最初に `nil` でない出力を返した 1 本（`resume_until_valid`）。その 1 本に台詞が無く、続き（チェイントーク）で台詞が出る時、イベントのシーンは数えない（要件の字面どおり）か。
   - 続きの区切りの中で最後の行の `＞` で着き、その 1 本に台詞が無い時: 次の 1 本へ持ち越すか、捨てるか（Requirement 2 はイベントの応答だけを書き、続きの 1 本を書いていない）。
5. **着いた時の知らせを出す時**（Requirement 9.4）
   - 要件の仮定は「台詞の 1 本が決まった時に、着いた順で出す」。一方 `novel-checkpoint-rollback` の brief は「1 本の途中でシーンに着いたら、着いた時の状態で取り直す（再生位置は、着いたシーンの頭）」で、知らせの時点の変数を控えに取る作りである。台詞の 1 本が決まった時には、着いたシーンの頭からその 1 本までの代入が済んでいる。
   - 選択肢: (a) 決まった時に出す（要件の仮定。受け手が着いた時の状態を欲しければ別の作りが要る）、(b) 着いた瞬間に「仮」として出し、決まった時に「確定」か「取り消し」を出す 2 段、(c) 着いた瞬間に出すが、数えなかった時は「取り消し」だけ出す。捨てる act（鎖のハンドラ）・メニュー・中断で、仮の知らせが漏れない作りが要る。
6. **柱を入れる位置と、シーンの頭の `！転換`**（Requirement 3.1・3.2）
   - 要件の仮定は「柱は、そのシーンの最初のアクション行より前に書いたト書きより前」（`init_scene` の位置。生成では `clear_spot`・`set_spot` より前）。
   - `novel-areka-output` の brief は「シーンの頭の `！転換` は、着いた時の柱の変化も包む」で、転換は「その後の変更」を包む（転換のト書きから次の字までをまとめる）。柱が転換より前に出ると、包めない。
   - 選択肢: (a) 着いた位置（要件どおり。転換が包む順は `novel-areka-output` が組み立ての中で並べ替える）、(b) 最初のアクション行の直前（シーンの頭のト書きの後）、(c) シーンの頭の `！転換` の直後だけ特別に。`novel-areka-output` の要件定義の議題 5 と同じ論点なので、どちらの spec で決めるかも決める。
7. **次の 1 本より前に 2 つ以上のシーンに着いた時の重ね**（Requirement 3.5）
   - 同じ 1 本に別々の位置で 2 組の柱を出すと、`CUE_RENDER` は仮の値で比べるので、曲は「止める→鳴らす→止める→鳴らす」と途中の値も出る。要件の仮定（後の値で 1 つにする）を守るには、重ねて 1 組にする必要がある。
   - 重ねた 1 組を出す位置: 最初に着いた位置・最後に着いた位置・最初のアクション行の直前。間に挟まる前のシーンのト書き（同じ名前の `！曲`）との前後も決まる。
8. **「」の印の置き場**（Requirement 6.3・4.8・6.6）
   - 生成で消える区別を残す所: (a) 倉の項目に欄を足す（例 `args = { … }` か `quoted = true`。`SCENE.attrs` は 3 欄だけ写すので返す形は変わらない。`cue-command-runtime` の暫定設計 8.1 の案。ただし「倉の中身を変えない」の字面に触れる）、(b) 倉と別の表（例 `STORE.scene_pillars`）を `set_scene_attrs` と同じ行に出す、(c) 倉を変えず、柱を打つ時に区切りの字で分ける（「」の区別をあきらめる。`＆曲：「なし」` が書けなくなる）。
   - (a)・(b) は生成を変えるので、議題 2 と一緒に見本の期待値ファイルを 1 回で直せる。
9. **登録された柱の受け手の形**（Requirement 8）
   - 受け手を呼ぶ時: 差し込みの時（議題 3 の (b)・(c)）なら、受け手が積むトークンを差し込む位置へ入れる口（積む先の表を渡す・トークンを返させる）が要る。`act:cue` で積むと末尾へ入る。
   - 受け手に渡す物: 読んだ値（Requirement 6 の読み方の並び）・act・着いたシーンの登録名・ロードの時の「書いていない」（Requirement 10.3）。
   - 登録の検査（8.4）: 12 個と別名表は Lua で引けるが、選び方の予約の 6 つは Lua に無い。Lua に写すか、Rust から渡すか。
10. **柱の誤りを報告する時と、静的な検査**（Requirement 5.4・5.5）
    - 実行時の失敗の表記は、台詞の 1 本に入れる時に出す（議題 3 の (b) なら自然）。台詞の無いイベントでは出さない、でよいか。
    - `pasta_check`（と LSP）で、12 個の名前の属性の値を `check_literal` で静的に検査するか（`＆位置：…` は必ず誤り）。要件には無い。足すなら `pasta_check/src/validate/` を触る。
11. **ロードと巻き戻しの口の形**（Requirement 10）
    - 形の候補: `PILLAR.apply(act, global_name, local_name)` → 打てたか（10.7）。今の 1 本へ、待たずに積むか（ロードの 1 本は台詞を含むので、待つ作りに載せても出る）。知らせは出さない（9.5）。
    - 止める物（10.2）は、`CUE_STATE.values()` の鍵から引く: 対象の無い残る命令（12 個のうち `曲`・`環境音`・`舞台`、別名表の `remain = true`）で、`音量` を除き、引数が空でない物。鍵は頭で作られているので、名前へ戻す表（12 個と別名表の `key_of(def, nil)`）が要る。`舞台` は今は何も出さない（登録した形だけが出す）。
    - Requirement 10.6（ト書きで開いた舞台を戻さない）と 10.2（階層に無い舞台を止める）は、「戻さない＝止まったまま」と読めば食い違わない。文の読みを確かめる。
12. **生成を変える場合のまとめ方**
    - 議題 2 の (a) と議題 8 の (a)・(b) を採るなら、`scope_gen.rs`・`transpiler.rs`（行の対応の差し込み）・`sample.generated.lua`・`sample.expected.lua`・Rust のテスト（`scope_gen_tests.rs`・`transpiler/*`・`lifecycle_test.rs` など）を 1 つのタスクで直す。`pasta_check`・LSP は生成の形を読まないので触らない見込み。

## 7. 調べが要る所（設計へ持ち越す）

- **数字で始まる値の並び**: `attr_value` は `number_literal` を先に試す。`＆環境音：1、2` や `＆音量：曲、50` のうち、数字で始まる物が今の文法で 1 つの `attr_string` として読めるか、構文の誤りになるかを、パーサーのテストで確かめる（PEG は成功した選択肢へ戻らない）。読めないなら、Requirement 6.2 の例の範囲と、マニュアルの「数字で始まる値は「」で囲む」の要否が決まる。
- **`get_property`・割り込み・`yield` をまたぐ控え**: 議題 3 の (b) の位置の控えが、`get_property` の `self.token` の退避と復元、`_on_speech` の差し替え（割り込んだ側のトークンを捨てて中断のトークンにする）で、どう動くかを、`chain_talk_interrupt_test.lua`・`get_property_test.lua` の場面で確かめる。
- **区切りの字と空白**: `attr_string` は空白を含められないので、`＆環境音：空調、 遠い街` は書けない。値の前後の空白を気にしなくてよいことを、文法のテストで確かめる。
- **同時に並ぶ spec**: `act.lua` は `scene-exact-match`（`search_dictionary`・`find_act_handler`・`ACT_IMPL.call`）・`choice-condition-timeout`・`novel-talk-flow`・`scene-anchor-link` と重なる。この spec が触るのは `init_scene`・`restore_scene` と、議題 2 の (b) を採れば `find_act_handler`・`choice_select.lua` も。ウェーブの組み方に効く。

## 8. 設計フェーズへの勧め

- 置き方は案 B か案 C（新しい Lua のファイル＋入口だけ）が、brief の制約と並ぶ spec との重なりに合う。
- 先に決めたいのは議題 3・4・5（着いたことを確定する時）で、ほかの議題（6・7・9・10）の形がこれで決まる。
- 議題 2・8 は「生成を変えるか」で 1 つにまとめて決めると、見本の期待値ファイルの直しが 1 回で済む。
- 議題 5・6 は後続の spec（`novel-checkpoint-rollback`・`novel-areka-output`）の受け取り方に関わるので、決める前にその brief の論点と突き合わせる。

## 9. 要件ディスカッションの結論（2026-12-06。全議題を推奨案で確定）

6 章の項目のうち、要件で決まった物（設計はこれを前提にする）:

- 項目 1: 「アクション行が実際に返った時だけ着く」で一貫させる。メニュー・捨てた act は着かず、割り込みのシーンは着く（Requirement 2.7）。判定の作り（深さ 0 の `init_scene`）は設計で決める。
- 項目 3 の数え方: アクター行（表情だけの行を含む）と選択肢の行を、字の有無に依らず数える（Requirement 2.4）。`BUILDER.speaks` のままでは足りない。持ち方 (a)〜(c) は設計で決める。
- 項目 4: 柱は同じ流れ（チェイントークの続きを含む）の次のアクション行まで持ち越し、流れが台詞なしで終わった時だけ捨てる（Requirement 2.1・2.2）。
- 項目 5: 知らせは 2 段（着いた瞬間に仮、数えると決まった時に確定、数えないと決まった時に取り消し。Requirement 9.4）。
- 項目 6: 柱は着いた位置に置き、転換が包む並べ替えは `novel-areka-output` が決める（Requirement 3.2）。
- 項目 7: 同じ名前は後に着いたシーンの位置と値だけ、違う名前はそれぞれの着いた位置（Requirement 3.5）。
- 項目 10: `pasta_check validate` で柱の値を静的に検査する（Requirement 13）。`pasta_check/src/validate/` を触る。
- 項目 11: ロードの口は瞬間の命令を打たない（Requirement 10.8）。

設計へ持ち越す物: 項目 2（ローカルの登録名）・項目 3 の持ち方・項目 8（「」の印の置き場）・項目 9（受け手の形と予約の 6 つの一覧）・項目 12（生成の直しのまとめ方）・7 章の調べ。

## 10. 設計フェーズの調べと決定（2026-12-06。`/kiro-spec-design -y`）

- **Discovery の種類**: 軽い調べ（既存の仕組みへの拡張）。新しい依存は無いので外部の調べはしない。参照したスキル: `pasta-lua-coding`（ランタイムの規約・`pasta_scripts/` の置き方）。指針として使ったのは「標準ランタイムは `pasta_scripts/pasta/` に置く」「モジュールは循環しない遅延読みを使う」の 2 点。
- 測定の base: `494b7aea`。

### 10.1 調べた事実（設計に効いた物）

- **数で始まる値の並びは構文の誤り**（7 章の調べ）: 一時のテスト（`pasta_dsl` で `parse_str`）で確かめた。`＆環境音：1、2`・`＆転換：500、待つ`・`＆環境音：１２３abc`・ファイル属性の `＆環境音：1、2` は、どれも「expected attr」で失敗する（`attr_value` が `number_literal` を先に取り、PEG は戻らない）。`＆音量：曲、50`・`＆環境音：空調、遠い街` は `AttrString`、`＆曲：「なし」`・`＆曲：「」`・`＆環境音：「空調、遠い街」` は `String`、`＆環境音：空調、「遠い、街」` は中の「」ごと 1 つの `AttrString`、`＆待つ：500` は `Integer` になる。一時のテストは消した。
- **`restore_scene` は今は深さを持たない**。場所の欄を戻すだけ。深さは足す必要がある。
- **素の組み立て（`ACT.IMPL.build`）を使う所**: チェイントーク中断のシーン（`run_interrupt_scene` の `iact.build`）とおすすめメニュー（`run_menu`）。`SHIORI_ACT_IMPL.build` も中で `ACT.IMPL.build` を呼ぶ。差し込みの入口を素の組み立てに置けば、3 つとも通る。
- **割り込みの差し替え**: 割り込んだシーンが台詞を出すと、そのトークン列は中断のシーンのトークン列に差し替わり（`token = head`）、割り込んだシーンの出力は返らない。続きも捨てる。要件 2.7 の「チェイントークに割り込んだシーン」の字面と合わない（未決事項 2）。
- **`cue_marks` を読む順**: `SHIORI_ACT_IMPL.build` は `ACT.IMPL.build` の前に `self.cue_marks` を読んで消す。差し込みが素の組み立ての中で `＆時間で次へ` の印を立てると、その 1 本で読まれず次へ漏れる。読む行を後ろへ移す。
- **`CUE.push` は `act.token` の末尾へ積み、失敗の表記も `act.token` へ積む**（`FAILURE.report`）。`act.token` を一時の表に差し替えて呼べば、検査と表記と `on_push` をそのまま使い、位置を指定して差し込める。`cue.lua` を変えずに済む。
- **`CUE_RENDER` は覚えた値が無い時、引数なしのトークンを同じ値として捨てない**（`prev` が nil）。`曲` の形は何も出さないが、別名表の形は頭のタグを出す。ロードの口で止める物を全部積むと、鳴っていない別名の命令にタグが出る。止めるのは覚えた値が空でない物だけにする。
- **`get_property`** は `act.token` を控えて空の表に替え、組み立ての後に元の表を戻す。表そのもので位置を控えれば、待ちをまたいでも位置は保たれる。待ちの 1 本は `raw_script` だけなので、差し込みは起きない。
- **要求の出口**: `shiori/entry.lua` の `SHIORI.request` の終わりで `CUE_STATE.commit_returned(req, response)` を呼ぶ（`xpcall` の外）。返した応答かの判定（CR・LF を空白にして本文を探す）はここにしか無い。
- **流れが残るか**: 続きは `STORE.co_scene`、コールバックの待ちは `CALLBACK.pending[id].co` が持つ。どちらにも無いコルーチンは、参照が外れて捨てられる。
- **生成の行の対応**: `fill_line_maps` は `init_scene` の行の最後の `)` の前へ行の対応を足す。新しい引数を `line_map` の前に置けば、`fill_line_maps` は変えずに済む。`init_scene(` を含むスナップショットは約 40 ファイル。4 つ目に行の対応を渡す手書きの Lua テストは約 10 行。
- **`pasta_check`**: ト書きの検査（`validate/cues.rs`）は `KNOWN_CUES` と `check_literal` を使い、`FindingKind::CueBadArgs`・`msg::cue_bad_args` で報告する。柱は同じ関数で照らせる。`LiteralArg::Str` は `tonumber` と同じ読みで数を見るので、並びの要素は文字列のまま渡してよい。

### 10.2 設計の決定（6 章の持ち越しの答え）

| 項目 | 決定 | 退けた案 |
|------|------|----------|
| 2: ローカルの登録名 | 生成で `init_scene(SCENE, 書いたグローバル名, 書いたローカル名, 登録名, args, 行の対応)` にする。`args` も同じ行で渡す（知らせの引数） | (b) 検索の所で控える（入口が多く漏れる）、(c) 呼んだ関数から引く（`debug` が無い）、行の対応を 4 つ目に残して `fill_line_maps` を変える（字の位置を探す作りが脆い） |
| 3: 待つ持ち方 | 着いた事実（`buf`＝表そのもの・`at`）だけを控え、素の組み立ての頭（`PILLAR.settle`）で、アクション行の在る 1 本へ差し込む（6 章の (b)）。検査も差し込みの時なので、台詞の無い流れに表記が漏れない | (a) 着いた時に積んで後で抜く（失敗の表記が漏れる）、(c) 目印のトークン（どの組み立ても先に消す所が要る） |
| 3: 数え方 | `talk`・`sakura_script`・`choice`・アクター付きの `raw_script` を、字の有無に依らずアクション行とする（要件 2.4）。`BUILDER.speaks` は使わない（字の無い台詞を数えない） | `BUILDER.speaks` を使う |
| 5: 知らせの時 | 仮は `init_scene` の中、確定・取り消しは要求の出口（`PILLAR.commit_returned`）。確定は `CUE_STATE` と同じ「返した応答に入った時」。捨てた act・終わった流れ・メニューの仮は、出口で取り消す | 組み立ての時に確定（捨てた act の仮が宙に浮く）、`EVENT.drive` で流れの終わりを見る（続きを差し替えて捨てた流れを拾えない） |
| 8: 「」の印 | 倉の項目に `quoted = true` を足す（宣言で値が「」の文字列の時だけ）。`SCENE.attrs` は 3 欄だけ写すので返す形は変わらない | (b) 別の表（生成が 2 か所になり、正が 2 つになる）、(c) 見分けない（`＆曲：「なし」` が書けない） |
| 9: 受け手の形 | `PILLAR.register(name, fn)`、`fn(act, args, ctx)`。差し込みの時に `act.token` を一時の表に替えて呼ぶので、受け手が積んだ物は柱の位置に入る。受け手を呼ぶ間は深さを 1 増やす（受け手がシーンを呼んでも着かない） | 積む先の表を渡す口・トークンを返させる口（受け手の作りが増える） |
| 9: 予約の 6 つ | `PILLAR.SELECT_KEYS` として Lua に写す（`CUE.KNOWN` と同じ流儀）。照合のテストは置かない（文法の予約で動かない） | Rust から渡す口を足す |
| 12: 生成の直し | `scope_gen.rs` の 2 点（`init_scene` の行・`quoted`）と、`act.lua` の引数の並び、スナップショット・見本の期待値ファイル 2 つ・Rust のテスト・手書きの Lua テストを 1 つのタスクにまとめる（片方だけでは登録名と行の対応を取り違える） | 分ける |
| 置き方 | 案 B（新しい `pasta/pillar.lua`＋入口）。入口は `act.lua`（3 か所）・`shiori/act.lua`（2 か所と `cue_marks` の行の移動）・`shiori/entry.lua`（1 行）。`cue_state.lua` は返した応答かの判定を外へ出すだけ。`cue.lua`・`sakura_builder.lua` は触らない | 案 A（`act.lua`・`cue.lua` に直に書く）、案 C（`cue.lua` に積まない口を足す） |
| 要件 13 | `pasta_check` の `cues.rs` に `check_pillars` を足し、書いた位置ごとに `check_literal(known, false, 値の並び)` で照らす。文言はト書きと同じ | 受け継いだ後の並びで照らす（ファイル属性を重ねて報告する） |

### 10.3 合成（Synthesis）

- **一般化**: 着いた時・ロードの時・（後の）セーブの見出しは、どれも「シーンの階層を引いた柱の並び」を使う。`PILLAR.collect(global, local_key)` を 1 つ置き、`arrive` と `apply` が共に使う。外にも開く（`novel-save-slots` が同じ引き方を使える）。
- **作るか使うか**: 出力・検査・同じ値の扱い・確定は、`cue-command-runtime` の口（`CUE.push`・`CUE_RENDER`・`CUE_STATE`）を使う。返した応答かの判定も `CUE_STATE` の物を外へ出して共に使う。静的な検査は `pasta_core::check_literal` を使う。新しく作るのは、着いた時の判定と、待って差し込む所と、3 つの口だけ。
- **簡素化**: `STORE` に欄を足さない（状態は act と `pillar.lua` の中だけ）。`cue.lua`・`sakura_builder.lua`・`fill_line_maps`・文法は変えない。柱が 0 個で受け手も 0 なら着地を控えない。登録・知らせ・ロード・待つ仕組みを 1 つのファイルにまとめる（ファイルを分けると、同じ「柱の並び」を 2 か所で持つ）。

### 10.4 リスクと手当て

- `act.lua` の熱い所（`init_scene`・`restore_scene`）を触る。深さの増減は 2 行で、エラーで抜けた時は戻さない（その act は捨てられる）。Lua で `pcall` に包んだ途中の呼び出しがエラーで抜けると深さが残り、その後の最後の行の `＞` が着かない（今の `restore_scene` が場所の欄を戻さないのと同じ性質）。テストで今の挙動と合わせて確かめる。
- コルーチンの区切りをまたぐ控え（`yield`・`get_property`・割り込み・メニュー・捨てた act）。表そのもので位置を控え、要求の出口で流れが残るかを見回る。チェイントーク・割り込み・コールバックの今のテストの場面で、柱が二重に出ない・消えない・別のイベントへ漏れないことを確かめる。
- 値の読み方を Lua と Rust の 2 か所に書く。同じ例の表で両方をテストする。
- 生成の形の変更でスナップショットが約 40 ファイル変わる。出力（さくらスクリプト）は変わらないことを、見本の期待値と見本ゴーストのテストで確かめる。
- スキル references の再生成（`.claude/skills/` の書き込み）は、実装の時に分類器に拒まれることがある。拒まれたら、入った分と残りを示して許可を求める。

## 11. 設計ディスカッションの結論（2026-12-06。全議題を推奨案で確定）

- 検証（`design-validation.md`、条件付き GO）の 3 つの指摘: 手書きの `act:init_scene(SCENE)` が着地になる件と、内部設計の 3 章の漏れは、自明な直しで design.md に入れた。アクション行の見分け方は議題 1 で `act:line()` の位置を正とすることに決めた。
- 文法の 1 か所の直し（`attr_value`）を範囲に入れた（要件 14）。数字で始まる値は、柱の外のただの属性（`＆見出し：1話` の類）も書けない今の穴で、根が同じなので別の spec へ送らない。brief の「文法とパーサーは触らない」から、この 1 か所だけ外れる（開発者の承認）。`＆見出し：1話` が今書けないことは推論で、パーサーのテストで確かめる。
- ほかの決定は design.md の「決まったこと」にまとめた。
