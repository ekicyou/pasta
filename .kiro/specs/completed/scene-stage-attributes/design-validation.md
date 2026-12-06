# 設計レビュー: scene-stage-attributes

- 対象: `design.md`（2f6211d9 時点）・`requirements.md`（承認済み）・`research.md`・`brief.md`
- 照らしたコード: `act.lua`（`init_scene` 208 行・`restore_scene` 773 行・`build` 637 行・`call` 700 行）、`actor.lua`（161・232 行）、`shiori/act.lua`（`build` 69 行・`get_property`）、`shiori/entry.lua`（`SHIORI.request`）、`shiori/event/init.lua`（`run_interrupt_scene`・`EVENT.drive`）、`shiori/event/recommend.lua`（`run_menu`）、`shiori/event/callback.lua`（`consume_staged`）、`cue.lua`（`CUE.push`）、`cue_state.lua`（`commit_returned`）、`scope_gen.rs`（`init_scene` の出力・`append_set_scene_attrs`）、`transpiler.rs`（`fill_line_maps`）、`pasta_check/src/validate/cues.rs`、`book/src/lua/patterns.md` ほか

## Design Review Summary

着いた時の判定を `restore_scene` の深さ 1 つに集め、柱の出力を `cue-command-runtime` のト書きの口と確定の規則にそのまま載せる設計で、コードと照らした主要な主張（途中の `＞`・`＠` がすべて `restore_scene` を通る・最後の行の `＞` は通らない・`get_property` がトークンの表を戻す・中断のシーンは別の act・`fill_line_maps` は最後の `)` の前に足す）は正しい。実装へ進める骨格はできているが、手書きの Lua の `act:init_scene(SCENE)` を着地に数えてしまう点、アクション行の数え方がトークンの種類に頼る点、内部設計の文書の更新漏れの 3 点を、設計ディスカッションで直す必要がある。

## Critical Issues

### 🔴 Critical Issue 1: 手書きの Lua の `act:init_scene(SCENE)` が着地になる

- **Concern**: 設計は深さ 0 の `init_scene` をすべて着地とし、`local_key` が nil なら `"__start__"` と読む（`PILLAR.arrive` の注記）。一方マニュアルは、Lua で書く関数も `act:init_scene(SCENE)` で始めるのを「必須の定型」としている（`book/src/lua/patterns.md` 25 行、`book/src/lua/dsl-vs-lua.md` 51 行「DSL の ```lua ブロック内で書くシーン関数も…同じ定型」、`book/src/grammar/variables.md` 555 行）。最後の行の `＞関数` で Lua ブロックの `SCENE.関数` を呼ぶと、深さ 0 の `init_scene(SCENE)` になり、包むグローバルシーンの `__start__` に着いたことになる。設計が 1.7 の根拠に挙げる「`＞` の先が関数なら `init_scene` を持たない」は、この定型と合わない。
- **Impact**: 1.7（飛び先が関数なら着かない）に反する。ローカルシーンで打った `＆曲：乙` を、包むグローバルの `＆曲：甲` で上書きし得る（7.1）。余計な「仮」「確定」の知らせが出て、`novel-checkpoint-rollback` が誤った所で控えを取り直す（9.2・9.5）。
- **Suggestion**: 着地の条件を「生成コードからの呼び出し（`local_key` を渡した時）」に絞り、`local_key == nil` は着かないとする（`"__start__"` へ読み替えない）。`scripts/` に Lua で書いたイベントのシーンを着地に数えるかは、設計ディスカッションで決めてマニュアルに書く。Lua の `act:init_scene(SCENE)` で着かないことを確かめるテストを足す。
- **Traceability**: 1.7, 1.8, 7.1, 9.5
- **Evidence**: design.md「ActEntry」、「Service Interface」の `PILLAR.arrive`（`local_key|nil nil は "__start__"`）、「Requirements Traceability」の 1.6・1.7 の行

### 🔴 Critical Issue 2: アクション行の判定がトークンの種類に頼り、2.4 を取りこぼす

- **Concern**: `is_action_line` は `talk`・`sakura_script`・`choice`・アクター付きの `raw_script` を数え、`surface` やアクター無しの `raw_script` は数えない。アクター行でも talk のトークンが積まれない場合がある: 値なし（act を返す）の関数で表情だけ変える `さくら：＠表情（）`（中身は `act:surface(5)`。`variables.md` の「act を返したら何も出力しない」規則）、値の無い変数だけの `さくら：＄空`（アクター無しの失敗の表記だけ）など。
- **Impact**: 2.4（アクター行は字の有無に依らず数える。表情だけの行も数える）に反し、柱が次の 1 本へ持ち越され、その流れが終われば取り消される（2.1 の誤判定）。作者には「表情だけの行では曲が変わらない」と見える。
- **Suggestion**: 生成コードがアクション行と継続行の頭に必ず出す、値に依らない印 `act:line()`（`element_gen.rs` 296 行。ト書きには出さない）を判定に加える。例: `act:line()` で `#act.token + 1` を控え、`settle` の「最後のアクション行の位置」をトークンの種類と行の印の大きい方で取る。手書きの Lua のシーンは `act:line()` を呼ばないので、今のトークンの種類の判定も残す。`act.lua` の入口が 1 か所増えるだけで済む。
- **Traceability**: 2.1, 2.3, 2.4
- **Evidence**: design.md「Pillar」の「アクション行（`is_action_line`）」、「settle」の手順

### 🔴 Critical Issue 3: `init_scene` の引数を説明する内部設計の文書が更新の対象から漏れている

- **Concern**: `init_scene` の引数の並びが変わり、ローカルの登録名は柱の引き方（出力）に使われるようになる。ところが Modified Files と「Manual」に挙がる文書は `block-structure.md`・`talk-output.md` だけである。`book/src/internals/transpiler.md`（207・215 行の生成例、310 行「`SCENE` に続けて 3 つの定数を渡す。…出力・名前の検索には使わない」）、`book/src/internals/internal-modules.md`（123・132・138 行のシグネチャと例、90 行「`init_scene` の第 4 引数」）、`book/src/internals/loader.md` 91 行「`init_scene` の 4 つ目の引数」が実装と食い違う。属性の項目の `quoted` の欄も、`transpiler.md` の属性の節（303 行付近）に書く所が無い。
- **Impact**: 内部設計の章が誤った記述のまま残り、book から再生成するスキル references（`.claude/skills/pasta-lua-coding/references/internal-modules.md` など）にも誤りが広がる。12.3 と 12.5（同じ変更で再生成）の対象が漏れる。
- **Suggestion**: Modified Files と「Manual」に上の 3 ファイルを足し、`init_scene` の引数（書いた名前 2 つ・ローカルの登録名・`args`・行の対応）の意味と役割（登録名は柱の引き方にも使う）、属性の項目の `quoted` の欄を書く。再生成の確認に internals 由来の references を含める。
- **Traceability**: 12.3, 12.5
- **Evidence**: design.md「File Structure Plan > Modified Files」「文書 > Manual」

## Design Strengths

1. **着いた時の判定が最小で正確**: 途中の行の `＞`（`call_restore`）・`＠単語`（`act:word`）・`＠関数`（`call_expr`）・`＠＊関数`（`global_fn`）・アクターの単語（`actor.lua` 161・232 行）は、どれも `restore_scene` を通り、最後の行の `＞` は `return act:call(...)` の末尾呼び出しで通らないことを、コードで確かめた。深さ 1 つと `init_scene` の 1 行で 1.1〜1.6・1.8 を満たし、`act.lua` には入口だけを足す。brief の制約（足す分は新しいファイルへ）にも合う。
2. **既存の確定の仕組みへの載せ方が筋がよい**: 柱を `CUE.push` に一時の表を差し替えて積むので、検査・失敗の表記・`on_push`・`時間で次へ` の印・`CUE_RENDER` の同じ値の扱いが、同じ名前のト書きと揃う（3.6・3.7・5.4・5.5・7.2）。`mark`/`stage`/`commit_returned` の 3 段は、中断のシーンが別の act（`iact`。`build` は素の組み立て）で、外の組み立ての `mark` より後に差し込まれる事実と、`get_property` が元のトークンの表を戻す事実の両方と矛盾しない。

## 補足（クリティカルでない所見）

- 柱の値の読み方を Lua と Rust の 2 か所に書く（設計も Risks に挙げている）。Rust 側は `pasta_core` に置いて生成と `pasta_check` で共有し、Lua 側とは同じ例の表をテストに写す運用を、タスクで明示するとよい。
- `pillar.lua` は `pasta.shiori.event.callback` を遅延で読むので、「Allowed Dependencies」に書いた依存の向き（`pillar` は `shiori` より左）と字面が食い違う。「流れが残っているか」の判定を `entry.lua` から渡す形にすれば、向きを保てる。
- 変換の控え（キャッシュ）は版で無効になるので、同じ版のまま開発すると、古い生成コード（行の対応が 4 つ目）が残り得る。開発中は控えを消して確かめる、と実装の注意に書いておくとよい。

## Final Assessment

- **Decision**: **GO**（条件付き）
- **Rationale**: 既存の構造との整合・境界・依存は妥当で、照らした主要な主張は正しい。3 つの指摘は、どれも設計の骨格を変えずに直せる（着地の条件の 1 行・行の印の追加・文書の対象の追加）。
- **Next Steps**:
  1. 設計ディスカッションで 3 つの指摘と、design.md の未決事項 1〜12 を決め、design.md に反映する。
  2. 反映した後、`/kiro-spec-tasks scene-stage-attributes` でタスクを作る。
