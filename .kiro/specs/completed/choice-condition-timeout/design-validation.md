# 設計レビュー: choice-condition-timeout

- 対象: `design.md`（2026-12-07 生成）・`requirements.md`・`research.md`
- 進め方: `kiro-validate-design`（非対話）。Analysis → Critical Issues → Strengths → GO/NO-GO
- 照合したソース: `pasta/act.lua`（`ACT_IMPL.build`・`choice`・`choice_timeout`・`group_by_actor`）、`pasta/shiori/act.lua`（`SHIORI_ACT_IMPL.build`）、`pasta/shiori/entry.lua`（出口の `commit_returned`）、`pasta/cue_state.lua`、`pasta/failure.lua`（`FAILURE.raise`）、`pasta/shiori/stop.lua`（`STOP.response`・`build_value`・`STOP.subject`）、`pasta/shiori/event/choice_select.lua`・`init.lua`（`EVENT.no_entry`）・`recommend.lua`、`pasta/scene.lua`（`SCENE.wrap`・`SCENE.search`）、`src/search/scene_cond.rs`・`src/runtime/finalize.rs`、`pasta_dsl` の `grammar.pest`・`parse_scene.rs`・`ast/scene.rs`、`pasta_check` の `references.rs`・`conditions.rs`・`report.rs`・`cues.rs`、`pasta_lsp` の `visit_action.rs`・`visit_scope.rs`、`pasta.tmLanguage.json`

## Design Review Summary

既存の層（文法の `attr` 規則・`scene_cond.rs` の評価の芯・`cue_state` の「控えて出口で確定」の型・`FAILURE.raise` の止まる経路）をそのまま使い、新しい部品は振り分けの関数と記憶の小さなモジュールだけに抑えた、筋のよい設計である。ソースとの照合では、`ACT_IMPL.build` が出力ごとに 1 回（`act:yield` と `SCENE.wrap` の終わり）呼ばれること、出口の `commit_returned` の位置、`choice_select.lua` 49〜67 行の手順、`scene_attr_from_item`・`cond_predicate` の形、`references.rs` の `local_candidates`・`global_candidates`・`not_scene_choice`、`cues.rs` が `select` を除くこと、tmLanguage の捕まえに `patterns` を当てる前例が、どれも設計の記述どおりだった。直すべきは、時間切れの飛び先の記憶の確定の規則まわり 2 点と、失敗表記の主語の 1 点で、どれも局所の規則の直しで済む。

## Critical Issues

### Critical Issue 1: 確定の規則が「NOTIFY でない 200」を「別のさくらスクリプト」とみなしている

- **Concern**: 「System Flows」の確定の表と research の「線引き」の Findings は、「pasta の 200 の応答はいつも中身のあるさくらスクリプト」を前提に、NOTIFY でない 200 で控えが入っていなければ記憶を消す。しかし pasta はスクリプトでない値も 200 で返す。`shiori/event/recommend.lua` は `sakura.recommendsites`・`kero.recommendsites`・`sakura.portalsites` とボタンの名前（`*.recommendbuttoncaption`）の受け手を `REG` に置き、メニューの項目を `RES.ok` の 200 で返す。`EVENT.no_entry` も、`On` で始まらない ID でも同じ名前のシーンがあれば 200 を返す。
- **Impact**: 選択肢を出して待っている間に作者がメニューを開くと、SSP がリソースを GET し、pasta が 200 を返し、記憶が消える。選択肢はバルーンに残ったまま時間切れになり、書いた飛び先でなく `＊OnChoiceTimeout`（無ければ何も返さない）に落ちる。黙って違う分岐に進むので、試しても気づきにくい。この規則は `novel-talk-flow` が使う（Revalidation Triggers に挙がっている）。
- **Suggestion**: 置き換え・消去を、ID が `On` で始まる要求（イベント）の 200 に限る。`STOP.response` の `shown` と同じ判定（`req.id:sub(1, 2) == "On"`）を使う。リソースの GET は記憶を変えない。`choice_timeout_test.lua` に「`sakura.recommendsites` の 200 で記憶が残る」ケースを足す。
- **Traceability**: 6.1, 6.5, 6.6
- **Evidence**: design.md「System Flows > 時間切れの飛び先」の確定の規則の表、「ChoiceTimeoutMemo」、research.md「『中身のある別のさくらスクリプト』の線引き」

### Critical Issue 2: 選択肢の無い出力の `！select` の飛び先も覚えるので、「止める」出力でも時間切れが生き残る

- **Concern**: `CHOICE_TIMEOUT.stage` は、出力の最後の `choice_timeout` トークンを、その出力に選択肢があるかどうかを見ずに控える。選択肢が全部外れたときの失敗（要件 3.1）は `ACT_IMPL.build` の頭で `FAILURE.raise` する。このとき `self.token` は消さないので、`STOP.response` → `build_value` が同じ act に表記を足してもう一度組み立てる（照合で確かめた）。その応答には、選択肢より後ろの行の `！select（２００００、時間切れ）` が残り、`\![set,choicetimeout,20000]` を出す。`SHIORI_ACT_IMPL.build` を通るので、飛び先も控えて確定する。
- **Impact**: 要件 3.1 は「止める」なのに、停止の表記の後で `OnChoiceTimeout` が届けば飛び先のシーンへ進む。届くかどうかは設計が「確かめていない」と書いている SSP の動きに任される。設計の最後の未決（選択肢の無い出力の飛び先）も、SSP の動きに頼ったまま残る。
- **Suggestion**: 控える条件を「同じ出力に `choice` トークンが 1 つ以上ある」に絞る。例えば `BUILDER.last_choice_timeout` が選択肢の無い出力では nil を返す。こうすれば、止まる出力では飛び先を覚えず、選択肢の無い `！select` も SSP の動きに頼らずに決まる（覚えない）。要件 6.1 の「時間切れになった選択肢を出したシーン」とも合う。マニュアルの「時間切れの飛び先は選択肢と一緒に使う」もそのまま使える。テストには、全部外れた出力の後の `OnChoiceTimeout` が飛び先を走らせないケースを足す。
- **Traceability**: 3.1, 5.4, 6.1, 6.5, 12.5
- **Evidence**: design.md「ActChoice・ActBuildGuard・ActTimeout」の `build` の頭、「ShioriActStage」、「TimeoutRender」の `BUILDER.last_choice_timeout`、「Open Questions / Assumptions」の最後の項

### Critical Issue 3: 全部外れたときの失敗表記の主語に登録名（`_1` 付き）が出る（仮定 A1）

- **Concern**: A1 の主語は `＊{scope}の選択肢` で、scope は `self.current_scene.__global_name__`（登録名）である。例の `＊放課後_1の選択肢` のとおり、作者が書いていない通し番号が出る。今の表記は、止まった場所を `STOP.subject` が書いた名前（`act.scene_name`。無ければ登録名から `_%d+$` を落とした名前）で出していて、それと食い違う。
- **Impact**: 作者が辞書で探せない名前が表記に出る。表記の約束（書いた名前で示す）が崩れる。説明の欄（`STOP.subject(act)`）にも止まった場所が出るので、同じシーンが 2 つの書き方で並ぶ。
- **Suggestion**: 外した時点の書いた名前（`self.scene_name`・`self.local_scene_name`）を印に控え、主語を `＊放課後の選択肢`（ローカルなら `＊放課後・屋上の選択肢`）にする。書いた名前が無いときだけ、`STOP.subject` と同じく登録名から番号を落とす。設計ディスカッションで A1 を確かめるときの推奨案にする。
- **Traceability**: 3.1
- **Evidence**: design.md「ActChoice・ActBuildGuard・ActTimeout」（`_choice_unmet = { scope = scope }`・主語）、「Open Questions / Assumptions」A1

## 小さな指摘（議題にしなくてよい）

- 特性化テストの置き場: 設計は `choice_route_test.lua` が「取り出し前の特性化を兼ねる」と書き、research の Risks は今ある `choice_select_test.lua` に足すと書いている。取り出しの前にはモジュールが無いので、特性化は `choice_select_test.lua` に置き、取り出しの後で `choice_route_test.lua` に route の単体テストを足す、とタスクで揃える。
- ミリ秒の組み立て: LuaJIT の `..` は、0 へ向けた切り捨ての結果の -0 を `-0` と書き、とても大きな数を `1e+15` と書く。`string.format("%d", n)` か、-0 を 0 にする明示の処理をテストと一緒に入れる（設計の「-0 は 0」の実装の手段）。
- `BUILDER.last_choice_timeout`: `choice_timeout` は `group_by_actor` でいつもアクターのグループに入る。`BUILDER.speaks` と同じ走査で足りることを確かめた（指摘ではない）。

## Design Strengths

1. **今ある型をそのまま使っている**: 比べ方は `scene_cond.rs` の 1 か所に寄せ、`cond_predicate` は今のテストを特性化テストにして振る舞いを変えない。記憶は `cue_state`・`pillar` と同じ「組み立てで控え、`SHIORI.request` の出口で確定」の型にした。全部外れたときは既存の `FAILURE.raise(SCENE_UNMET)` → `STOP.response` の経路を使う（トークンを消す前に投げるので、表記が問いかけの後ろに出る）。これで SSP の確かめていない Reference0 に頼らずに済み、新しい仕組みを最小にしている。
2. **振り分けを 1 つの関数に出す**: `CHOICE_ROUTE.route` を `OnChoiceSelectEx`・`OnChoiceTimeout`・一致テスト（f3）で共有するので、要件 6.2「選ばれたときと同じ規則」が構造で保たれる。下流（`scene-anchor-link`・`novel-talk-flow`）の再検証の契機も Boundary Commitments に明記されている。取り出しは 1 抽出 = 1 検証 = 1 コミットで進めると書いてあり、リファクタリングを安全に戻せる形にするという方針にも合う。

## Final Assessment

- **Decision**: GO
- **Rationale**: 層の向き・境界・要件の対応は揃っていて、ソースとの照合でも設計の前提は正しかった。3 つの指摘は、記憶の確定の条件と表記の主語という局所の規則の直しで、構成を変えずに設計ディスカッションで閉じられる。
- **Next Steps**:
  1. 設計ディスカッション（`kiro-design-discussion`）で、上の 3 点と仮定 A1〜A7 を議題にする。推奨案は、1 は「`On` で始まる要求だけ」、2 は「選択肢のある出力だけ控える」、3 は「書いた名前の主語」。
  2. 決まった分を `design.md` に反映してから `/kiro-spec-tasks choice-condition-timeout` に進む。
