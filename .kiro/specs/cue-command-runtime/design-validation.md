# 設計の検証: cue-command-runtime

- 対象: `design.md`（2026-12-05 生成）・`requirements.md`（承認済み）・`research.md`
- 照らしたコード: `pasta/act.lua`（`group_by_actor`・`merge_consecutive_talks`・`build`・`yield`）、`pasta/shiori/act.lua`（`build`・`get_property`）、`pasta/shiori/sakura_builder.lua`（`BUILDER.build`・`find_line_ends`・`emit_inner_token`）、`pasta/shiori/event/init.lua`（`EVENT.fire`・`EVENT.drive`）、`shiori/event/virtual_dispatcher.lua`、`grammar.pest`（式・`set`・`args`・`cue_*`）、`code_gen/scope_gen.rs`（`！` の腕）、`pasta_check/src/validate/{config,report}.rs`・`tests/validate_parity_test.rs`

## 設計の検証のまとめ

設計は、今のコードの形（`[scene.alias]` の 1 か所の規則・トークンの組み分け・`BUILDER.build` の分岐・`EVENT.fire` の頭）に素直に乗っており、要件 1〜13 のすべてに部品と口が付いている。文法の追加（`string_bare` を `term_bare` の最後に置く・`fn_call` の `args` を触らない）と生成（`act:cue` の 1 行）は、調べたコードと食い違わない。重大な 3 点は、どれも確定の時と後始末の局所の直しで、作りの骨を変えずに直せる。

## 重大な問題

### 重大 1: 確定の判定に、再開した要求でなく元の要求を見ている

- **問題**: `SHIORI_ACT_IMPL.build` の擬似コードは `self.req.method == "notify"` で確定を止める（BuilderHook の節）。しかしチェイントークの続きとコールバックの再開は、元の act で走る（`EVENT.drive` は `FAILURE.act_of(co)` の act を使う。`event/init.lua` 231〜241）。今の要求は `self._resume_req` に入る（`act.lua` 666〜670 の `yield`、`shiori/act.lua` 336〜339 の `get_property`）。NOTIFY で始まったシーンの続きが GET（`OnSecondChange` の続き）で返る時、出したのに確定しない。
- **影響**: 覚えた値が空のままなので、次の同じ `！曲（…）` がまた `\![sound,stop]`＋`\![sound,loop]` を出し、曲が頭から鳴り直す。要件 5 の目的そのものが崩れる。逆向き（GET で始まり NOTIFY で続く）では、捨てた値を覚える。
- **提案**: 判定を `local req = self._resume_req or self.req` に替える。`cue_builder_test.lua` に「NOTIFY で始まり GET で続くチェイン」と「GET で始まりコールバックで続く」の 2 つを足す。Revalidation Triggers の「確定の時」に「今の要求＝`_resume_req or req`」と書く。
- **要件**: 5.6, 5.7
- **根拠**: design.md「System Flows / 行から出力まで」の箇条・「BuilderHook」の `SHIORI_ACT_IMPL.build`

### 重大 2: ベースウェアの判定を `Sender` で捨てる守りが、外れると areka の出力を黙って止める

- **問題**: `BASEWARE.observe` は、要求の `Sender` が覚えた名前と違えば、名前と版を捨てて「届いていない」に戻す（Baseware の節・仮定 D）。`Sender` と `basewareversion` の Reference1 が同じ字かは確かめていない（OPEN QUESTION 3）。違えば、`basewareversion` で覚えた直後の次の要求で毎回捨てる。
- **影響**: `is_areka()` がいつも偽になり、`play`・`parallel` の頭のト書き（要件 6.4・6.5）と、後続の `novel-areka-output` の出し分けが、areka の上で全部消える。誤りも警告も出ないので、気づきにくい。守りの目的（保存から戻した古い判定を使わない）に対して、壊れた時の害が大きい。
- **提案**: 守りを「保存から戻した値を、この読み込みで `basewareversion` が届く前に使う間」だけに絞る（届いた後は `Sender` で捨てない）。あるいは守りを外し、起動の `basewareversion` で上書きされることに頼る。どちらにするかは、areka の `Sender` を areka のセッションに確かめてから決める。`baseware_test.lua` に「`Sender` が Reference1 と違っても、届いた後の判定は消えない」を足す。
- **要件**: 10.1, 10.5, 10.8, 6.4, 6.5
- **根拠**: design.md「Baseware（`pasta/baseware.lua`）」の「古い保存を使わない守り」・「仮定と、設計ディスカッションで決めること」の 3

### 重大 3: `SHIORI_ACT_IMPL.build` の後始末の順と、`時間で次へ` の印の受け渡しが決まっていない

- **問題**: 擬似コードは `self.cue_marks = nil` を `BUILDER.build` の後に置くが、今の `build` はトークンが空なら先に `return nil` する（`shiori/act.lua` 71〜73）。`！時間で次へ（３０００）` だけの区切りは、トークンを積まないので印が消えずに次の 1 本へ漏れる。また 5.9 の `return nil` も、印を消す前と確定の前のどちらに置くかで振る舞いが変わる。さらに、印を `build` の終わりで消すので、`novel-talk-flow` は `build` の中でしか読めないが、そのための口（読む時と所）が設計に無い。`run_interrupt_scene` の `iact` に書いた印も読まれずに捨てられる。
- **影響**: 「次へ」の時間が別の 1 本に付く。後続の spec が `shiori/act.lua` の `build` を直に書き換えることになり、境界（「後続の spec の関数を呼ばない・口へ登録する」）が崩れる。
- **提案**: `build` の手順を 1 か所で決める（印を取り出して消す → トークンが空なら nil → 組み立て → 確定 → 5.9 の nil）。印は `build` の頭で `local marks = self.cue_marks; self.cue_marks = nil` と取り出し、`CueRenderCtx`（または `CUE.on_build` のような口）で後続の spec へ渡す、と Service Interface に書く。`cue_builder_test.lua` に「`時間で次へ` だけの区切りの印が次の 1 本へ漏れない」を足す。
- **要件**: 11.6, 5.9, 11.2
- **根拠**: design.md「Cue」の `CUE.push` の手順 4 と直後の箇条・「BuilderHook」の `SHIORI_ACT_IMPL.build`・「Data Models」の `act.cue_marks` の行

## 設計の強み

1. **境界と依存の向きがはっきりしている**: 宿主に依らない層（`pasta.cue`・`pasta.cue_state`）と SHIORI の層（`cue_render`）を分け、後続の 4 本は登録の口（`on_push`・`define_format` ほか）だけで足す。別名表と 12 個の決まりは `pasta_core` の 1 か所に置き、ローダーと `pasta_check` が同じ規則・同じ文言を使う。`[scene.alias]` の前例と一致テストの仕組み（`validate_parity_test.rs` の `stops_loading`）をそのまま広げている。
2. **確定を「`BUILDER.build` に届いて返したか」の 1 点で決めている**: 割り込みで差し替えた列・捨てた列・NOTIFY を、組み立ての中の仮の値と返す所の確定だけで扱え、積む時に省く案の寿命の問題を避けている。`merge_consecutive_talks` が cue で切れる危険（9.2）も、特性化テストを先に置き、合わなければこの spec で直す道まで書いてある。

## 最終の判定

- **判定**: GO
- **理由**: 作りの骨は今のコードと要件に合っており、重大の 3 点はどれも `shiori/act.lua` の `build` と `baseware.lua` の局所の直し（数行）とテストの追加で片付く。作り直しを要する食い違いは無い。
- **次の段**: 設計ディスカッションで重大 1〜3 を、仮定 A〜G・議題 1〜12 と合わせて決め、design.md に反映する。重大 2 は areka のセッションに `Sender` を確かめてから決める。その後 `/kiro-spec-tasks cue-command-runtime` へ進む。

### 付記（重大に入れなかった小さな点）

- Render の手順 2 で仮の値を先に改めるが、`CUE_NO_SPOT` の箇条は「仮の値を変えない」としている。手順の順（スコープの引き当てを比べより先にする）を揃える。
- `FindingKind` を 3 つ足すと、`pasta_check/tests/validate_report_test.rs` の全種類の表（230・276 行付近）も変わる。Modified Files に足す。
