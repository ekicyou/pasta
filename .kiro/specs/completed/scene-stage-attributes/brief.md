# Brief: scene-stage-attributes

2026-11-20 の棚卸（`/kiro-next`・main `58aba27c`）で、`cue-command-runtime` から柱の分を切り出して起票した。この名前の spec は、2026-10-17 の `/kiro-discovery` で一度 `cue-command-runtime` へまとめた物で、今回、切り出し直した（経緯は `cue-command-runtime/brief.md` の冒頭と「2026-11-20 棚卸の分割」）。ノベルゲーム（Phase 13。版は 0.7.0）の道筋の 1 本で、フェーズ 1（今の SSP で動く）に入る。

## Problem

脚本の柱は「どこで・いつ」を掲げ、その場面の間ずっと成り立つことを決める。Pasta DSL では、場面の見出し（`＊`・`・`）と、それに付く `＆名前：値` が柱に当たる。ノベルゲームの台本では、曲・環境の音・走り方（`＆再生モード`）がこれに当たる。

今の pasta は、柱の属性を倉にしまうだけで、場面に入っても、さくらスクリプトには何も出さない。作者は、場面の頭にト書き（`！` 行）を毎回並べるしかなく、ファイル単位の受け継ぎも効かない。ロードやバックログの巻き戻しで、戻った行の場面の曲を打ち直す手段も無い。

## Current State

- 属性 `＆名前：値` は、属性の倉に入る（`scene-attribute-store` が入れた。`crates/pasta_lua/pasta_scripts/pasta/scene.lua` の `SCENE.set_attrs` 112 行・`SCENE.attrs` 126 行。中身は `STORE.scene_attrs`）。シーンごとの、書いた順の並びである。項目は 3 種で、宣言 `{key, value}`・条件 `{key="＄…", op, value}`・フラグ `{key="＄…"}`。
- 並びは「ファイル属性が先頭、続けてシーンの属性」で、同じ名前の宣言は先に書いた位置に 1 つ、値は後出しが正である。ファイル属性は常に 1 行で、後の行は前の行を丸ごと置き換える。
- ローカルシーンは、ファイル属性と親の属性を受け継がない（倉の決まり）。名前なしの `＊` は名前だけを受け継ぎ、属性は受け継がない。
- 実行時に属性を読むのは、シーンを選ぶ所（条件・優先・重み・順番）だけである。さくらスクリプトには出ない。
- 選び方の予約の名前は、`crates/pasta_core/src/registry/scene_types.rs` に在る（`優先`・`priority`、`重み`・`weight`、`順番`・`index`）。`＄` で始まる名前は条件とフラグである。
- 値は 1 つの文字列である。`＆環境音：空調、遠い街` は「空調、遠い街」の 1 つになる（`crates/pasta_dsl/src/parser/grammar.pest` の属性の値）。
- シーンの関数の頭では、`act:init_scene(SCENE, 書いたグローバル名, 書いたローカル名, 行の対応)` が呼ばれる（`crates/pasta_lua/pasta_scripts/pasta/act.lua` 221 行。生成は `crates/pasta_lua/src/code_gen/scope_gen.rs` 273〜277 行）。ここには、ローカルシーンの登録名（`選択肢_1` のような、同名を数えた内部の名前）が無い。シーンに「着いた」のか、途中の行の `＞` で「呼ばれた」のかも、見分けていない。
- 途中の行の `＞` で呼んだ先から戻る所は、`act.lua` の `restore_scene`（800 行）である。
- 選択肢や `＞ローカル` で入るローカルシーンは、親の `__start__` を通らない（`crates/pasta_lua/pasta_scripts/pasta/shiori/event/choice_select.lua` 70 行）。
- `act` から読めるのは、実行中のグローバルシーンの属性だけである（`SCENE.attrs(act.current_scene.__global_name__, nil)`）。ローカルシーンの属性は、検索の結果の登録名で読む（`scene-attribute-store` の設計ディスカッションの申し送り）。

## Desired Outcome

- シーンに着いた時、そのシーンの柱が、直後のアクション行の 1 本に、書いた順で入る。

```pasta
＊教室　＆曲：昼のテーマ
    さくら：そろそろ帰ろうか。
    ＞夕方

    ・夕方　＆曲：夕方のテーマ
        さくら：もう、こんな時間。
```

- 途中の行の `＞` で呼んだ先では、柱を打たない。呼んだ先から戻っても、呼び出し元の柱を打ち直さない。
- 台詞を出さなかったイベントのシーンは、着いたと数えない。
- ほかの spec（`novel-talk-flow` の走り方、`novel-checkpoint-rollback` の控えの取り直し）が、シーンに着いた時を知る口がある。
- ロードと巻き戻しのとき、その行のシーンの階層の柱を、着いた時と同じに打つ口がある。
- 柱として打つ名前を書いていない今の辞書は、出力が 1 バイトも変わらない。

## Approach

決定（2026-11-19 の discovery「ノベルゲームの深掘り」と、同じ日の暫定設計の議論）。`cue-command-runtime` の brief の「決定（2026-11-19 の discovery『ノベルゲームの深掘り』。最終形）」の「柱と状況」と、「決定（2026-11-19 の暫定設計の議論。骨子 8 章より、この spec の分）」から、柱の分を写した。どれも開発者の決定なので、要件定義で変えない。骨子は `completed/novel-areka-contract/final-model-2026-11-19.md` の 2.4 と 8 章。名前は、どれも仮である。

開発者: 「シーン属性が変わるのは、『シーン（柱）』に到達した時だけです。」「柱（シーン）に到達したら、そのシーンの属性で状況が変わる。状況を変えたければローカルでもグローバルでも良いからシーンに飛ばせばいい」「曲を変えたければローカルで良いからシーンを分ければいいんですよ」

- **柱（`＆名前：値`）は、シーンに着いた時に自動で打たれるト書きである。** 柱が打たれるのは、イベント（選択肢・時間切れを含む）か、最後の行の `＞` で、シーンに着いた時だけである。途中の行の `＞` で呼んだ先は、呼んだ側のシーンの続きとして走り、柱は打たれない（骨子 4 章の F）。呼んだ先にファイル属性の `＆曲：なし` や `＆再生モード：トーク` が付いていても、曲も走り方も変わらない。**実行時に倉から読む**（生成コードに埋めない）。
- **台詞を出さなかったイベントのシーンは、着いたと数えない**（柱を打たない・今のシーンを動かさない。暫定設計の議論 D2）。アクション行を 1 つも返さなかったシーンには、柱の入る先が無いので、出ない。最後の行の `＞` で着いたシーンには、当てない（台詞の無い中継のシーンを通っても、柱は次の 1 本に入る）。作りの向き: 柱のトークンと、覚えた値の確定を、そのシーンが最初の 1 本を返すと決まった時まで待つ。持ち方は、`novel-talk-flow` と合わせて決める。
- **柱は上書きである。** 書いていない物には触らない（前の音が続く）。同じ値なら、何も起きない。
- **打つ柱は、そのシーンの階層を引いて決める**（開発者: 「保存しておかなくても、階層検索を行えば属性の復旧は可能です。」）。グローバルシーンの属性（ファイル属性を含む）に、ローカルシーンの属性を重ねる。倉ではローカルシーンは親の属性を受け継がないので、重ねて引くのは、柱を打つ仕組みの側で行う。シーンを選ぶための属性（条件・優先・重み・順番）には触らない。
- **状況が変わるのは、シーンに到達した時だけである。** 呼んだシーンから戻っても変わらない。シーンが終わっても、元へ戻さない。その場で 1 つだけ変えたいときは、ト書きを書く。
- **柱に、値を並べて書ける**: `＆環境音：空調、遠い街` は、`！環境音（空調、遠い街）` と同じ意味になる。区切りの字を含む値は「」で囲む。文法と、属性の倉の中身（`SCENE.attrs`）は変えない。
- **止めたいときは、柱に「なし」と書く**（`＆曲：なし`）。引数なしのト書き（`！曲（）`）と同じ意味になる。
- **柱として打つのは、pasta が意味を知る 10 個・別名表の名前・登録された柱だけである**（`＆見出し` のような、ただの属性は流さない。骨子 8 章の議題 14 の 6）。選び方の予約の名前（`優先`・`重み`・`順番` と英字）と、`＄` で始まる条件は、柱として流さない。
- **ロードとバックログの巻き戻しのとき**（骨子 4 章の B）: その行のシーンの階層の柱を打つ。保存しない。シーンに着いた時と、することは同じである。シーンをまたいで引き継いだだけの音・ト書きで途中に変えた音・ト書きで開いた舞台は、戻らない。
- **ロードと巻き戻しで戻った先では、階層に書いていない残る物は、止まる。シーンに着いた時は、今のまま引き継ぐ**（骨子 8 章の議題 11）。
- **シーンに着いた時の知らせは、柱を打つ仕組みが 1 つだけ持つ**（2026-11-19 の暫定設計の照らし合わせ）。形は 1 つにし（着いたシーンの名前・登録名・引数を渡す）、`novel-talk-flow`（走り方）と `novel-checkpoint-rollback`（控えの取り直し）は、登録して受ける。先に入る spec は、後に入る spec の関数を呼ばない。
- `＆再生モード` は、`novel-talk-flow` が「登録された柱」として載せる（`novel-talk-flow` の brief の「再生モード」。「作りは、柱を打つ仕組みの上に載る」）。この spec は、柱を名前で登録する口を持つ。

## Scope

- **In**: シーンに着いた時の判定（イベント・最後の行の `＞`。途中の行の `＞` は着かない）と、着いた時の知らせの口。シーンの階層（ファイル属性 → グローバル → ローカル）を引いて柱を決めること。柱を最初の 1 本まで待つこと（台詞を出さなかったイベントのシーンでは打たない）。「なし」と値の並びの読み方。柱として流さない名前（`＄` の条件と、選び方の予約の 6 つ）と、打つ名前の絞り込み。柱を名前で登録する口。ロードと巻き戻しで、ある行の階層の柱を打つ口（階層に書いていない残る物を止める）。テスト、マニュアル（属性の節・内部設計）、スキル references の再生成。
- **Out**: ト書きを流すこと・別名表・残る命令と瞬間の命令・pasta が覚える今の値・10 個の SSP の形・引数の変数と式の「」なし・ベースウェアの判定（`cue-command-runtime`）。並び・舞台・転換・スポットの座標（`novel-areka-output`）。走り方そのもの（`novel-talk-flow`）。控えと、戻る仕組み（`novel-checkpoint-rollback`）。属性の保持と型（`scene-attribute-store`。入った）。

## Boundary Candidates

- 着いた時の判定（`act.lua` の `init_scene`・`restore_scene` と、呼ばれた深さ）。
- 柱の引き方と知らせの口（新しい Lua のファイル）。
- 柱の確定を最初の 1 本まで待つ所（`sakura_builder.lua` への入口）。
- 生成の形（ローカルの登録名を `init_scene` に渡すなら `scope_gen.rs`）。
- マニュアル。

## Out of Boundary

- 文法とパーサー（柱の書き方は今の文法のまま）。
- 属性の倉の中身（`SCENE.attrs` の形を変えない）。
- シーンを選ぶ属性の働き（条件・優先・重み・順番）。

## Upstream / Downstream

- **Upstream**: `cue-command-runtime`（ト書きを積んで流す口・別名表・残る命令と、同じ値なら打たない仕組み・10 個の名前）。`scene-attribute-store`（入った）。`novel-areka-contract`（柱として打つ名前の既定。仕組みそのものは、取り決めを待たずに作れる）。
- **Downstream**: `novel-talk-flow`（`＆再生モード` を登録し、着いた時の知らせを受ける）、`novel-checkpoint-rollback`（着いた時に控えを取り直す・ロードで柱を打つ口を呼ぶ）、`novel-save-slots`（セーブの見出しを、再生位置のシーンの階層から引く。同じ引き方を使える見込み）、`novel-areka-output`（シーンの頭の `！転換` が、着いた時の柱の変化も包む）、`hello-novel-sample`、`manual-novel-guide`。

## Existing Spec Touchpoints

- **Extends**: `.kiro/specs/completed/scene-attribute-store/`（属性の倉の読み手が 1 人増える）。`cue-command-runtime`（切り出し元。ト書きの口を使う）。
- **Adjacent**: `.kiro/specs/completed/scene-condition-attributes/`・`.kiro/specs/completed/scene-pick-modes/`（同じ倉を、シーンを選ぶときに読む）、`.kiro/specs/completed/chain-talk-interrupt/`（台詞を出さないシーンは続きに触れない。同じ向き）、`scene-anchor-link`・`scene-exact-match`（`act.lua`）。

## Constraints

- `act.lua` と `sakura_builder.lua` は、1 つのウェーブに 1 つの spec だけが持つ。
- `cue-command-runtime` の後に置く。どちらも `act.lua`・`sakura_builder.lua`・`loader/config/`（柱として打つ名前の表＝別名表）を触る。
- 足す分は新しい Lua のファイルに置き、`act.lua`・`sakura_builder.lua` には入口だけを足す。テストは `sakura_builder_test.lua`（3,638 行）に足さない。
- 柱として打つ名前を書いていない辞書は、出力を変えない。シーンを選ぶ属性の働きを変えない。
- 生成コードの形を変えるなら、見本の期待値ファイル（`crates/pasta_lua/tests/fixtures/sample.generated.lua`・`sample.expected.lua`）も変わる。
- マニュアルが文法の唯一の権威である。挙動を変えたら、同じ変更でマニュアルを直し、スキル references を再生成する。

## 測定（2026-11-20）

- **触るファイル**: `crates/pasta_lua/pasta_scripts/pasta/act.lua`（857 行。`init_scene` 221 行で着いた時を知る・`restore_scene` 800 行で呼ばれた深さ）、新しい Lua のファイル（柱の引き方・知らせの口・柱の登録・ロードで打つ口）、`crates/pasta_lua/pasta_scripts/pasta/shiori/sakura_builder.lua`（690 行。柱の確定を最初の 1 本まで待つ入口）、`crates/pasta_lua/pasta_scripts/pasta/store.lua`（124 行）、`crates/pasta_lua/src/code_gen/scope_gen.rs`（498 行。ローカルの登録名を渡すなら）と見本の期待値ファイル、`crates/pasta_core/src/registry/scene_types.rs`（流さない名前。読むだけの見込み）、要れば `crates/pasta_lua/src/loader/config/`（柱として打つ名前を、別名表から読む所）、新しい Lua のテストのファイルと `crates/pasta_lua/tests/lua_specs/init.lua` の 1 行、マニュアル（`book/src/grammar/block-structure.md` の属性の節・`book/src/internals/talk-output.md`）、スキル references。
- **規模**: 7〜9（着いた時の判定と知らせ 2、階層を引く 1、最初の 1 本まで待つ 1〜2、なしと値の並び 1、流さない名前と登録の口 1、ロードで打つ口 1、マニュアルとテスト 1）。
- **先に要るもの**: `cue-command-runtime`（働きの上で要る。ト書きの口と残る命令の仕組みに載る）。ファイルの重なり（未完了）: `cue-command-runtime`（`act.lua`・`sakura_builder.lua`・`scope_gen.rs`・`loader/config/`）、`novel-talk-flow`（`act.lua`・`sakura_builder.lua`）、`scene-exact-match`・`scene-anchor-link`（`act.lua`）。
- **フェーズ**: 1（今の SSP で動く。柱が出す形は、`cue-command-runtime` の SSP の形に従う）。
- **種別**: 機能（柱の属性は、実行時にさくらスクリプトへ流れない）。
- **要件定義のモデル**: Opus（決まりは 2026-11-19 にどれも決まった。残るのは口の形と持ち方で、推奨を付けられる）。
- **要件定義の議題**（6 つ）:
  1. 着いた時の知らせの口の形（渡す物は、着いたシーンの名前・登録名・引数と決まっている）。登録の仕方と、受け手が複数のときの順。
  2. ローカルシーンの登録名の手に入れ方（`init_scene` に引数を足して生成の形を変えるか、検索の結果から引くか）。
  3. 柱を最初の 1 本まで待つ持ち方（`novel-talk-flow` の 1 本の枠と合わせる）。台詞の無い中継のシーンを最後の行の `＞` で通った時に、柱をどう次の 1 本へ運ぶか。
  4. 値の並びの読み方: 倉を変えずに、「」で囲んだ値と囲まない値を見分けられるか（見分けられないなら、どこで印を持つか）。
  5. ロードと巻き戻しで打つ口の形と、「階層に書いていない残る物は止まる」の打ち方（`cue-command-runtime` が覚える今の値を、どう読むか）。
  6. 今の辞書に、値の中に `、` を書いた柱、打つ名前と同じ名前のただの属性が在るか（在れば、出力が変わる）。

## 申し送り（2026-11-28。`novel-areka-contract` の要件ディスカッション）

命令とイベントの名前・引数は `completed/novel-areka-contract/requirements.md` で確定した（続きの命令 `\![play,next,ミリ秒,イベント名,r0,…]`・並びのスコープごとの出し入れ `\![play,cast,set|clear,…]`・スポットは pasta だけが持つ・拡大率は 1 つ・切り抜き `crop`・仮想座標系は `\![play,stage,1,幅,高さ]`・文字の速さは `\![set,balloonwait]`）。この spec に効く所の細目は `novel-areka-output/brief.md` の同じ日付の申し送りにまとめてある。古い仮の名前（`xtimeout` ほか）は、そちらで読み替える。

## 2026-12-05 棚卸の再測定（main 08ee9098）

- **前提の変化（取り決め）**: `novel-areka-contract` が入った（2026-11-29）。取り決めの章 `book/src/reference/baseware-contract.md` は英字の命令の形だけを決め、日本語の名前を持たない。柱として打つ名前（10 個・別名表の名前）は、`cue-command-runtime` の別名表から引く。範囲は動いていない。章の「音」の「同じ曲を SHIORI が打ち直さない」と「出し直しで曲・環境の音を止めない」は、今の決定と同じである。
- **前提の変化（ソース）**: `line-end-wait`（2026-11-26）の申し送りは、この brief に来ていない（その brief は `cue-command-runtime` ほか 3 本だけを挙げた）。柱のトークンを `talk`・`sakura_script`・`choice` 以外の種類にすれば、行末を探す `find_line_ends`（`sakura_builder.lua` 428 行）は読み飛ばし、行末は動かない。コメントの整理で行がずれた: `act.lua` 830 行（`init_scene` 208・`ACT_IMPL.call` 700・`restore_scene` 773・`call_restore` 794）、`scope_gen.rs` 467 行（`init_scene` の行 252）、`sakura_builder.lua` 811 行、`scene.lua` 298 行（`SCENE.set_attrs` 112・`SCENE.attrs` 126 は同じ）、`store.lua` 122 行、`choice_select.lua` 70 行（直に入るローカルシーンは `SCENE.search` 53〜56 から `SCENE.wrap` 67）。
- **触るファイル**: 「測定（2026-11-20）」のまま。`act.lua` は避けられない（着いた時は `init_scene`、途中の行の `＞` と `＠` の呼び出しは、どれも `restore_scene` を通るので、その深さで見分ける）。`element_gen.rs`・`grammar.pest` は触らない。`scope_gen.rs` は、ローカルの登録名を `init_scene` で渡す時だけ触る。「最初の 1 本まで待つ」入口は、今ある `BUILDER.speaks`（`sakura_builder.lua` 667 行）と、その結果の `_spoke`（`shiori/act.lua` 64〜69 行。`chain-talk-interrupt` が入れた）に載せれば、`sakura_builder.lua` でなく `shiori/act.lua` の `build` に置ける。ただし `BUILDER.speaks` は選択肢も台詞と数える。
- **規模**: 7〜9 のまま。
- **先に要るもの**: `cue-command-runtime`（働きの上で要る）。ファイルの重なり（未完了）: `cue-command-runtime`（`act.lua`・`sakura_builder.lua`・`shiori/act.lua`・`scope_gen.rs`）、`scene-exact-match`（`act.lua` だけ。関数は別で、こちらは `init_scene`・`restore_scene`、あちらは `search_dictionary`・`find_act_handler`・`ACT_IMPL.call`。`scene.lua` に登録名を置く作りにすれば `scene.lua` も重なる）、`choice-condition-timeout`（`act.lua`。入口を `sakura_builder.lua` に置くならそれも、登録名を `init_scene` で渡すなら `scope_gen.rs` も）、`novel-talk-flow`（`act.lua`・`sakura_builder.lua`）、`scene-anchor-link`（`act.lua`）。
- **種別**: 機能（柱の属性は、実行時にさくらスクリプトへ流れない）。
- **要件定義のモデル**: Opus（決まりは 2026-11-19 に決まった。残る問いは口の形と持ち方で、推奨を付けられる）。
- **分割の案**: 要らない。
- **見つけた穴・古くなった記述**: 「Current State」の `act.lua` の行（221・800）と `scope_gen.rs` の行（273〜277）、「測定（2026-11-20）」の行数（`act.lua` 857・`sakura_builder.lua` 690・`store.lua` 124・`scope_gen.rs` 498）は、上の値に読み替える。「最初の 1 本まで待つ」の議題 3 で、`BUILDER.speaks` が選択肢を数える事を、骨子の「アクション行を 1 つも返さなかったシーン」と合わせるか決める。

## 申し送り（cue-command-runtime より、2026-12-06 の実装時）

- 名前と値を読む口（`pasta.cue`）: `CUE.names()` は `{ known = 12 個, alias = 別名表 }`（それぞれ並べ替え済み）、`CUE.values()` は確定した値の深い写し。
- ト書きは `act:cue(名前, 対象, { n = 数, 引数… }[, refs])` で積む。`舞台`・`転換` は今は何も出さない（登録した形だけが出す）。
