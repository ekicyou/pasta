# Brief: scene-exact-match

> **ステータス**: 未着手（2026-10-21 の `/kiro-discovery`「PastaDSL機能ヒアリング」で `event-scene-exact-match` として起票し、同日に開発者の決定で完全一致の仕組み一式に広げて改名した。ghost_dev の「emo2 開発」「ぱすた開発」セッションからの聞き取り）。版は未定（開発者の判断）。要件定義は Opus。

## Problem

シーンを探す方法が前方一致しかない。そのため、作者が呼びたくないシーンまで候補に入る。

- emo2（ghost_dev）で、`＊OnInstallComplete` と `＊OnInstallCompleteAll` を両方書いたところ、`OnInstallComplete` の候補に `＊OnInstallCompleteAll` が混ざった。`OnInstallCompleteAll` のシーンは Reference を見て 204 を返すので、約半数のインストール完了で何も言わなくなった。
  - 作者は `OnInstallCompleteAll` を `REG`（完全一致）へ逃がした。
  - 両ゴーストの作者は、シーン名を足すたびに、全部の名前の前方一致の衝突を総当たりで調べている。
- 窓際のぱすたさん（ghost_dev）では、`OnMouseEnterAll`／`OnMouseLeaveAll` が前方一致で `＊OnMouseEnter`／`＊OnMouseLeave` に入った。そのためシーンが見かけの約 2 倍動いていた（`chain-talk-interrupt` の brief の Problem）。
- 同じ形の組は SHIORI イベントに多い。`OnMouseClick`／`OnMouseClickEx`、`OnMouseDoubleClick`／`OnMouseDoubleClickEx`、`OnChoiceSelect`／`OnChoiceSelectEx` などである。
- ノベルでも同じことが起きる。`＞第1章` は `第10章` にも当たる（`novel-talk-flow` の brief の Current State）。

## Current State

2026-10-21（main `71e18f42`）に確かめた。

- **完全一致の部品はもうある**:
  - シーン表は、シーン名から関数の実体の ID の並びを引く。関数の実体には `_1` などが付く。名前と実体は別に管理されている。
  - `SceneTable::resolve_scene_id_exact`（`crates/pasta_core/src/registry/scene_table.rs` L251）は、名前が同じ候補だけを集める。その後は前方一致と同じ `select_from_cache` に渡し、シャッフル＆順次消費で 1 つ選ぶ。
  - 候補の控えのキーは、前方一致と別に持つ（`SceneCacheKey` の `exact`）。
  - `SearchContext::search_scene_exact`（`crates/pasta_lua/src/search/context.rs` L105）は、ローカルシーンとグローバルシーンを引ける。`SCENE.co_exec_exact`（`scene.lua` L227-238）もある。
  - これを使っているのは、デバッグのキックと、撫で・つつきのショートカットの 1〜8 段目だけである。
- **DSL の Call**: `call_scene = { call_marker ~ (id | call_target_expr) ~ s ~ args? }`、`call_marker = _{ gt }`（`crates/pasta_dsl/src/parser/grammar.pest` L52・L170）。名前は `＞` で始められないので、今は `＞＞` が構文エラーになる。
- **イベントの受け口**: `REG` にハンドラが無いイベントは、`SCENE.co_exec(act, act.req.id, nil, nil)`（`pasta_scripts/pasta/shiori/event/init.lua` L179）で前方一致で探す。マニュアル `book/src/lua/shiori-events.md` L635 は「`＊OnBoot朝` のように、イベント名で始まる名前のシーンも候補になる」と書く。作者はこれで `＊OnTalk_ギャル` のような変化を書いている。
- `novel-talk-flow` の brief には「完全一致の場面選びの切り替え」が残っている。切り替えの仕組みはまだ無い。

## Desired Outcome

- `＞＞シーン名` と書くと、そのシーンを完全一致で呼ぶ。同じ名前のシーンが複数あれば、今までどおりシャッフル＆順次消費で 1 つ選ぶ。
- `pasta.toml` の切り替えで、ゴースト全体のシーン探しを完全一致にできる。既定は今の前方一致のままにする。
- 既定の前方一致のままのゴーストでも、SHIORI イベントの受け口が別のイベントのシーンを拾わない。

```
＊OnInstallComplete
　＞＞インストール完了      ＃ 「インストール完了」だけ。「インストール完了All」は呼ばない
```

## Approach

2026-10-21 に開発者が承認した。

1. **構文**: `＞＞シーン名`。ほかの印と同じく、半角の `>>` も受ける。動的な Call にも引数にも効く。
   ```
   ＞＞季節9月
   ＞＞「季節」＆＄月
   ＞＞＄次の場面
   ＞＞紹介（「ぱすた」、3）
   ```
2. **探し方**: 探す順番は今の 5 段のままにする（ローカルシーン → act のメソッド → `GLOBAL` → グローバルシーン）。比べ方だけを完全一致にする。完全一致の名前が複数あれば、今までどおりランダムに選ぶ。既存の `search_scene_exact` を使う。
3. **モード**: `pasta.toml` の `[scene]` に `match = "exact"` を置く（既定は `"prefix"`）。`"exact"` にすると、次のものが全部完全一致になる。
   - `＞`
   - SHIORI イベントの受け口
   - OnTalk と時報
   - 選択肢の飛び先

   `＞＞` は、モードに関係なくいつも完全一致である。`novel-talk-flow` の「完全一致の切り替え」は、この設定に寄せる。
4. **既定のモードでのイベントの受け口**: イベント ID のすぐ後ろに英大文字が続く候補を外す。
   - 外れる: `＊OnInstallCompleteAll`・`＊OnMouseClickEx`
   - 残る: `＊OnBoot朝`・`＊OnTalk_ギャル`・`＊OnHour12`

   すでに `＊OnTalkMorning` のように英大文字を続けて書いた辞書は、挙動が変わる。破壊的変更として扱い、マニュアルと変更履歴に書く。
5. 要件で決めること:
   - `pasta_check validate` の知らせ。英大文字の続きで外れるシーンを知らせるか、`＞＞` の行き先が無いときに知らせるか。
   - 完全一致のモードで、撫で・つつきの 9 段目（`OnMouseMove` などの前方一致）をどう扱うか。
   - `[scene.alias]` の置き換えとの順番（`recommend-menu-scenes` がキーごとの置き換えに改める）。

## Scope

- **In**:
  - 文法（`＞＞`）、AST、コード生成（完全一致の印を付けた `act:call`）
  - `act.lua` の Call の道（完全一致のときは `search_scene_exact` へ回す）
  - `pasta.toml` の `[scene] match` の読み込み
  - イベントの受け口・OnTalk・時報・選択肢の飛び先へのモードの反映
  - 既定のモードでの英大文字の続きの規則
  - `pasta_check validate`、LSP と VSCode の着色（TextMate 文法）
  - テスト、マニュアル（`grammar/call-jump.md`・`lua/shiori-events.md`・`reference/pasta-toml.md`）、スキルの `references/` の再生成
- **Out**:
  - 単語 `＠` の完全一致。作者が実害は無いと答えた。
  - 選択肢 `＠？` 専用の完全一致の構文。選択肢もモードには従う。
  - 条件で候補を絞る書き方（`call-attribute-filter`）

## Boundary Candidates

- 文法・パーサ・コード生成（`pasta_dsl`・`pasta_lua` の `code_gen`）
- ランタイムの Call とイベントの受け口（`act.lua`・`scene.lua`・`shiori/event/init.lua`・`virtual_dispatcher.lua`・`choice_select.lua`）
- 設定（`loader/config/`）
- 辞書の検査・エディタの道具・マニュアル・生成スキル

## Out of Boundary

- 同名シーンの選び方（重み・巡回。`scene-pick-modes`）
- 完全一致の検索の部品そのもの。もうあるので作り直さない。

## Upstream / Downstream

- **Upstream**: なし
- **Downstream**:
  - `novel-talk-flow`。完全一致の切り替えを、この spec の設定で入れる。
  - ゴースト作者が `REG` へ逃がしていたイベント（emo2 の `OnInstallCompleteAll`）を DSL に戻せる。

## Existing Spec Touchpoints

- **Extends**: `novel-talk-flow` の「完全一致の場面選びの切り替え」を、この spec へ移す。
- **Adjacent**:
  - `call-attribute-filter`。同じ `call_scene` の文法とコード生成を触るので、同じウェーブに置かない。
  - `chain-talk-interrupt`。`event/init.lua` を触る。
  - `scene-play-event`・`external-control-events`。イベントの既定のハンドラを足す。`OnPastaScene` と `OnPastaSceneAt` も英大文字の続きの組なので、規則の例として確かめる。
  - `recommend-menu-scenes`。`[scene.alias]` を改める。

## Constraints

- 既定のモードで `＞` を使う辞書の挙動は変えない。変わるのは、イベントの受け口の英大文字の続きの候補だけである。
- 規模は 7〜9 タスクの見込み。内訳は、文法とコード生成 2、ランタイムの Call 1、モードの設定と受け口への反映 2、英大文字の規則 1、検査とエディタ 1、テストとマニュアル 1〜2。

## 申し送り（recommend-menu-scenes より、2026-10-24）

- `[scene.alias]` の読み方が変わった。既定の表は 7 件（`OnTalk = ["会話"]` に、メニューのシーン 3 件 `sakura.recommendsites`・`kero.recommendsites`・`sakura.portalsites` とボタンの名前 3 件）。書いたキーだけ既定を置き換え、空の配列でそのキーの既定を消し、見出しだけなら既定のまま、既定の別名とぶつかれば読み込みエラー（`SceneAliasTable::with_written`、`SceneAliasError::ConflictsWithDefault`・`TargetIsDefaultAlias`）。置き換えの規則（完全一致・1 段・グローバルシーン名だけ・登録と検索の両方）は変わっていない。
- 論点: 完全一致のモードと別名の置き換えの順番を決めるときは、この 7 件の既定を前提にする。メニューのシーンは `SEARCH:search_scene_exact(id)` で ID そのもの（置き換え後の名前）を完全一致で引いている（`pasta/shiori/event/recommend.lua`）。
- 参照: `.kiro/specs/completed/recommend-menu-scenes/design.md` の「AliasTable」「MenuReceiver・InPlaceRun」。


## 申し送り（2026-10-29 の discovery「シーン属性による候補の絞り込み」より）

- `call-attribute-filter` は閉じて、新しい spec `scene-condition-attributes` に統合した（開発者の決定）。この brief の `call-attribute-filter` は `scene-condition-attributes` と読み替える。
- 中身が変わった。条件は呼ぶ側（`＞シーン＆k＝v`）でなく、場面の側に書く（`＊雑談_今の部屋　＆＄＊経験値≧500`）。
  - 呼ぶ側の Call の文法（`call_scene`・`parse_action.rs`・`element_gen.rs` の Call）は触らない見込みである。
  - 触るのは、属性の文法、`scene.lua`・`act.lua` の検索の道、`search/context.rs`・`scene_table.rs`、イベントからシーンを起こす道（選ぶ前の自動転記）、`pasta_check validate`、LSP と VSCode の文法定義である。
- 参照: `.kiro/specs/completed/scene-condition-attributes/brief.md`。
- この spec への影響: `act:call` の 3 つ目の引数 `attrs` を絞り込みのために空けておく約束は、呼ぶ側の条件を作らないので要らなくなった。`＞＞` の完全一致の候補にも、場面の側の条件が効く。

## 申し送り（2026-10-29 の版の組み替えより）

- 0.5.0 は「属性関係の整備」になったが、この spec は属性ではないので入れていない。版は判断待ちのまま。0.7.0（ノベルゲーム。0.5.0 から 0.6.0 へ、2026-11-14 に 0.7.0 へ順延）の `novel-talk-flow` が前提にするので、遅くとも 0.7.0 に入れる。`scene-condition-attributes` とは検索の道を共有するので、同じウェーブに置かない。
- ゴースト側の見立て（2026-10-29、ghost_dev「ぱすた開発」）: 入っていれば助かるが、必須ではない。入れるなら 0.5.0 の属性の 3 本の後（4 番目）、0.6.0（ノベルの版。2026-11-14 に 0.7.0 へ送った）でも構わない。emo2（`scripts/pasta/shiori/event/boot.lua`・`install.pasta` 79 行の注記）と窓際のぱすたさん（`dic/event.pasta` 226〜238 行）は、`OnInstallCompleteAll` を DSL のシーンにできず Lua の REG で受けているが、今は動いていて困っていない。

## 申し送り（2026-11-01 の discovery「シーン数を数える API」より）

- 新しい spec `scene-count` が、`＠シーン数（名前）`（`＞名前` が選ぶ候補の数）と `＠シーン数完全一致（名前）`（`search_scene_exact` が選ぶ候補の数。`＞＞名前` と同じになる約束）を GLOBAL 関数で入れる。どちらもグローバルシーンだけを数え、別名表を当ててから正規化する。
- この spec で決めること: `[scene] match = "exact"` のモードで、`シーン数` も `＞` に合わせて完全一致の数にするか（推奨: する。「`＞` と同じ数」の約束を保つ）。`シーン数完全一致` はモードに関係なく完全一致のまま。
- ファイルの重なり: `scene-count` は `search/context.rs` を触る。同じウェーブに置かない。
- 参照: `.kiro/specs/completed/scene-count/brief.md`。

## 申し送り（2026-11-03・`scene-condition-attributes` の設計ディスカッションより）

- `＞＞` の完全一致にも条件の絞り込みが効く（`scene-condition-attributes` の Requirement 2.7）。`@pasta_search` の `search_scene_exact(name, gsn, var, save)` に act の `var`・`save` を渡せば、条件と `＆優先` で絞られる。表を渡さなければ条件も優先も見ない（名指しの再生の道）。
- 戻り値は `global, local`／`nil`（名前が無い）／`nil, "unmet"`（条件に全部漏れた）。Call の条件漏れは止まるエラー（失敗表記の 13 種目 `SCENE_UNMET`＝「条件に合うシーンが無い」）、名前が無いときは今の `SCENE_NOT_FOUND`（止まらない）。`＞＞` もこの 2 つを分けて扱う。
- `act.lua` の `find_act_handler` は `nil, "unmet"` を返し、2 段目（ローカル）で漏れたら 5 段目（グローバル）へ進む。`SceneTable::resolve_scene_id_exact` は `filters` の代わりに述語を受ける。
- 参照: `.kiro/specs/completed/scene-condition-attributes/design.md`（SearchContext・ActLookup の節）。

## 申し送り（2026-11-04・`scene-pick-modes` の実装より）

- 名前で選ぶ道は全部 `SceneTable::select_from_cache`（`crates/pasta_core/src/registry/scene_table.rs`）を通り、そこで `＆重み`（並びに N 回乗せる）と `＆順番`（全部の候補に番号があれば番号の順・乱数を使わない）が効く。`＞＞` の完全一致もこの関数を通し、迂回しない（迂回すると重み・順番が効かなくなる）。
- 順番の続きは並びの記録と同じ鍵（`SceneCacheKey`）ごとにメモリに持つ。完全一致と前方一致は別の鍵なので、別々に巡る。
- 選んだ後に `take_pick_warning()` を読み、順番の有る・無いの混ざりや番号の重なりで戻ったときは `pasta_lua::search` の warn を出す（`search/context.rs` の `warn_pick_fallback`）。新しい入口を足すなら、ここも呼ぶ。
- 参照: `.kiro/specs/completed/scene-pick-modes/design.md`（SceneTable・Finalize・SearchContext の節）。

## 申し送り（onhour-talk-recount より、2026-11-15）

- **前方一致で探すイベントの入口が 1 つ増えた**: 新しい `event/sys_resume.lua` 19 行の `SCENE.co_exec(act, act.req.id, nil, nil)`（`REG.OnSysResume` の既定。`＊OnSysResume` や `GLOBAL.OnSysResume` を探す）。完全一致・モードを入口に従わせるなら、ここも数える。`virtual_dispatcher.lua` は 335 行になった（時報の候補と OnTalk を探す `create_scene_thread` は今も前方一致）。

## 2026-12-05 棚卸の再測定（main 08ee9098）

- **前提の変化**: 働きは動いていない。入った 3 本（`line-end-wait`・`novel-areka-contract`・`shiori-debug-toggle`）は、シーンの探し方に触れていない。取り決めの章のイベント（続きと目印の名前）は、SHIORI が命令の引数で渡すだけの名前で、探し方に効かない。コメントの整理で行がずれた: `act.lua` 830 行（`search_dictionary` 351・`find_act_handler` 380・`ACT_IMPL.call` 700）、`element_gen.rs` 531 行（`generate_call_scene` 188）、`grammar.pest`（`call_marker` 52・`call_scene` 183）、`scene.lua` 298 行（`co_exec` 231・`co_exec_exact` 277）、`scene_table.rs` 521 行（`resolve_scene_id_exact` 194）、`search/context.rs`（`search_scene_exact` 153・`warn_pick_fallback` 356）、`loader/config/sections.rs` 329 行（`[scene]` の読み取り 308〜313 行。今も `alias` だけ）、前方一致で探す入口（`event/init.lua` 215・`boot.lua` 18・`sys_resume.lua` 19・`recommend.lua` 281・`virtual_dispatcher.lua` の `create_scene_thread` 126・`choice_select.lua` 28 と 53〜56・`mouse.lua` 128・`external_control.lua` の `OnPastaCallFunction` 38）、マニュアル `shiori-events.md` の「イベント名で始まる名前のシーンも候補になる」は 1264 行。
- **触るファイル**: 前回の一覧のまま。`act.lua` は避けられない（`＞＞` は 5 段の探し方の比べ方を変えるので `find_act_handler`・`search_dictionary` に入る）。生成した `act:call` の 3 つ目の引数 `attrs` は、今は使われていない（`act.lua` 697 行の注記。生成は `{}` を渡す）ので、完全一致の印をここで運べば、引数の並びを変えずに済む。`element_gen.rs` は、この 4 本の中でこの spec だけが触る。`scope_gen.rs` は触らない。
- **規模**: 9〜11 のまま。
- **先に要るもの**: 働きの上では無い。ファイルの重なり（未完了）: `cue-command-runtime`（`act.lua`・`grammar.pest`・`loader/config/sections.rs`・LSP・VSCode の文法定義）、`choice-condition-timeout`（`act.lua`・`grammar.pest`・`choice_select.lua`・`validate/references.rs`・`visit_action.rs`・VSCode の文法定義）、`scene-stage-attributes`（`act.lua` だけ。関数は重ならない。あちらは `init_scene`・`restore_scene`）、`novel-talk-flow`・`novel-checkpoint-rollback`・`scene-anchor-link`（前回のとおり）。
- **種別**: 機能（`＞＞` とモードの設定が無い）。ghost_dev の聞き取りから、開発者が承認して広げた。
- **フェーズ**: ノベルの spec ではない（今の SSP で全部動く）。`novel-talk-flow` より先に入れば、演劇の `OnMouseClick` の受け口が `＊OnMouseClickEx` を拾わない（英大文字の規則）。
- **要件定義のモデル**: Opus（残る問いは互いに絡まず、それぞれ推奨を付けられる）。
- **分割の案**: 要らない。
- **見つけた穴・古くなった記述**（前回から残る）: 英大文字の続きの規則は、条件の述語（`CondFn`）に混ぜない（`＊OnInstallCompleteAll` しか無いと `unmet` になり、Call の道で止まるエラーになる。候補を集める段で外し、外した並びには別の `SceneCacheKey` を使う）。「Approach」2 の「今の 5 段」は 4 つしか挙げていない（1 段目の「実行中のシーンの表の完全一致」が抜けている）。「Current State」の「使っているのはデバッグのキックと撫で・つつきの 1〜8 段目だけ」は古い（今は撫で・つつき・`OnPastaScene`（`scene_play.lua` 110）・チェイントーク中断（`init.lua` 182）・おすすめメニュー（`recommend.lua` 283））。`OnPastaScene`・`OnPastaSceneAt` は既定のハンドラが常にあるので、英大文字の規則の例にならない。「Current State」の行番号（`scene_table.rs` L251・`context.rs` L105・`scene.lua` L227-238・`init.lua` L179・`grammar.pest` L170・`shiori-events.md` L635）は、上の値に読み替える。

## 申し送り（scene-stage-attributes より、2026-12-06 の設計ディスカッション）

- `scene-stage-attributes` が触る所が増えた: `grammar.pest` の `attr_value` 1 か所（数字で始まる属性の値を囲まない文字列として読む）と、`act.lua` の `ACT_IMPL.line`（アクション行の頭の位置を控える 1 行）。ほかに `act.lua` の `init_scene`（引数に登録名と `args` を足す。行の対応は最後のまま）・`restore_scene`（深さ）・`ACT_IMPL.build`（頭で柱を差し込む）、`shiori/act.lua`・`shiori/entry.lua` の入口、`scope_gen.rs` の `init_scene` の行と属性の `quoted` の欄。同じウェーブに置かない。
