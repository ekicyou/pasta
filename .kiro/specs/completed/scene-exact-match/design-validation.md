# 設計レビュー: scene-exact-match

- 実施日: 2026-12-06（ワークツリー `claude/kiro-start-scene-exact-match-13874d`、design.md は 3d2e1dbf の版）
- 入力: `spec.json`（language: ja・phase: design-generated）、`requirements.md`（承認済み）、`design.md`、`research.md`、steering（`product.md`・`tech.md`・`structure.md`・`grammar.md`）
- 方法: 設計の主張をコードと突き合わせた（非対話で実施。開発者への質問はせず、論点は設計ディスカッションへ渡す）

## レビューの要約

設計は、比べ方の決定を `SearchContext` の 1 か所に集め、Lua 側は呼び方の種類を末尾の引数で運ぶだけにする方式 C を一貫して採っている。要件 1〜9 の全項目に部品・インターフェースの対応があり、コードで確かめた主な主張（受け口の経路・順送りの鍵の規則・設定の配線・テストの差し替えとの両立）はすべて実装の事実と合っていた。残る懸念は、文書の更新範囲の漏れ、公開する Lua 引数の約束の範囲、`pasta_check` との規則の二重化の 3 つで、どれも実装の前か実装の中で直せる。

## 検証した主張

| 主張 | 結果 | 根拠 |
|---|---|---|
| イベントの受け口はすべて `SCENE.co_exec` を通る | 正しい | `SCENE.co_exec` の呼び出しは `init.lua` L216（`no_entry`）・`boot.lua` L18・`sys_resume.lua` L19・`mouse.lua` L128（9 段目）・`choice_select.lua` L28（`OnChoiceSelectEx`）・`recommend.lua` L281・`virtual_dispatcher.lua` L132（`create_scene_thread`。OnTalk L219・時報 L180）の 7 か所だけ。`scene_play.lua` は `co_exec_exact`／`co_exec_registered`、`external_control.lua` は `find_handler("scene", name)`、選択 ID は `SCENE.search` で、どれも設計の対応表のとおり。Rust 側（`pasta_shiori`）からシーンを直接引く経路は無い |
| 順送りの鍵を共有しても外したシーンは選ばれない | 正しい | `select_from_cache` は `cache.entry(cache_key).or_insert_with(...)` で、同じ鍵なら候補の一致を確かめずに並びを使い回す。`prefix_index` は `from_scene_registry` で作った後に変わらず、`finalize_scene` は表ごと作り直し、`replace_selector` は鍵の表を消す。したがって「外すものが無ければ `Prefix` の鍵」は候補の集合（並びの順も同じ範囲の走査）が等しいときだけ共有になり、外したときは別の鍵になる。5.5 と 9.3 は両立する |
| 英大文字の判定を照合用の名前で行える | 正しい | `sanitize_name` は英数字（Unicode）と `_` 以外を `_` にするだけで、全角の英大文字は残る。ローカルのキーは `:{親の登録名}:{名前}`、グローバルは通し番号を外した名前なので、`k[prefix.len()..]` の 1 文字目で判定できる |
| `RuntimeConfig` のモードが 2 つの登録へ届く | 正しい | 別名表は `RuntimeConfig.scene_aliases` → `runtime/mod.rs` L137 の `search::register` と、`factory.rs` L58・L82 → `finalize.rs` L339 `register_finalize_scene` → L311 `search::register` の 2 か所へ渡っている。モードを同じ道に載せれば両方へ届く。呼び出し側はテスト（`e2e_helpers.rs`・`finalize_scene_test.rs`・`scene_pick_search_test.rs`・`scene_identity_format_test.rs`・`lua_unittest_runner.rs`）だけで、機械的な直しで済む |
| 末尾の引数を足しても Lua の差し替えが動く | 正しい | `SCENE.search` の差し替え（`act_find_act_handler_test.lua`・`act_find_scene_test.lua`・`choice_select_test.lua`）、`search_scene` の差し替え（`chain_talk_interrupt_test.lua`・`act_dynamic_ref_test.lua`）、`find_handler` の差し替え（`act_call_restore_test.lua` の `...` 転送・`pillar_test.lua`）は余った引数を無視する。引数の数を確かめる `external_control_event_test.lua` は `OnPastaCallFunction` の道で、設計はここに引数を足さない。`find_scene` だけを持つ act の差し替えは `scene_registry_test.lua` L184 の 1 か所で、設計が直しの対象に挙げている |
| `count_scene_exact` を `prefix_index` の等しいキーへ寄せても数は同じ | 正しい | グローバルのキーは `split_registered_name(グローバルの登録名).0` なので、今の絞り込みと同じ集合になる |
| `[scene]` に `match` を足しても別名表の読み方は変わらない | 正しい | pasta.dll・`pasta_check` の `SceneSection` はどちらも `alias` だけを読み、ほかのキーを拒まない。`ConfigSceneAlias` は既に `skip_reasons` の「設定」に入っており、`ConfigSceneMatch` を同じ扱いにする設計は先例どおり |

## 重大な懸念

### 懸念 1: 文書の更新範囲に、内部設計パートと `find_handler` の説明が入っていない

**Concern**: File Structure Plan と ManualDocs が挙げる文書は利用者向けの章だけで、今の動きを書いた内部設計パートが漏れている。実装後に次の記述が事実と食い違う。

- `book/src/internals/internal-modules.md` L350・L383（`SCENE.co_exec` は `act:find_scene` で探す）、L363（`SCENE.search` の手順と `search_scene` の引数）、L207（`find_handler`・`find_act_handler` の引数）
- `book/src/internals/execution-model.md` L190（`SCENE.co_exec` は `act:find_scene(名前)`）
- `book/src/internals/registry-search.md` L332・L355（`find_scene` と `co_exec` の関係、前方一致だけの検索）と、順送りの鍵（`SceneCacheKey`）の説明
- `book/src/lua/script-api.md` の `find_handler`／`find_act_handler`（4 つ目の引数 `how` が増える。設計は `act:call` と `find_scene` だけを挙げている）

**Impact**: steering（`tech.md`・`structure.md`）は内部設計パートを「権威は実装＋本パート」と定め、完了の DoD には Manual Sync Gate がある。漏れたまま実装すると、`/kiro-complete` で止まるか、`co_exec` が `find_scene` を通る前提の誤った説明が残る。とくに「`SCENE.co_exec` は `act:find_scene` を通らなくなり、`find_scene` は `＞` と同じ探し方（モードどおり）のまま」という分かれ目は、書かないとコントリビュータが読み違える。

**Suggestion**: File Structure Plan の「エディタ・マニュアル・スキル」に上の 4 ファイルを足し、ManualDocs に「`co_exec` は受け口の探し方（`how = "event"`）、`find_scene` は `＞` の探し方」の 1 文と、`SceneCacheKey.how` の鍵の規則（外したときだけ別の鍵）を内部設計へ書くことを加える。

**Traceability**: 8.1〜8.3（説明の正確さ）、4.3・4.10・5.1（`co_exec` と `find_scene` の分かれ目）、2.5・5.5（鍵の規則）

**Evidence**: design.md「File Structure Plan / エディタ・マニュアル・スキル」「ManualDocs（summary）」、「SceneCoExec」の Service Interface

### 懸念 2: 公開する Lua の引数 `how` の約束の範囲が決まっていない

**Concern**: 設計は `how`（`nil`・`"exact"`・`"event"`）を `SEARCH:search_scene` の 5 つ目、`SCENE.search` の 4 つ目、`act:find_handler`／`find_act_handler`／`PROXY_IMPL.find_handler` の 5 つ目の、計 5 つの公開の署名に足す。`"event"` を公開の値としてマニュアルに載せるかは OPEN QUESTION 2 のまま、Revalidation Triggers に「値の集合や意味を変えたとき」が並んでいる。

**Impact**: 一度マニュアルに載せた値は作者の Lua から使われ、後の spec（`novel-talk-flow`・イベントの既定のハンドラを足す spec）で受け口の探し方を変えるときに互換性の重荷になる。逆に載せなければ、作者が REG から受け口と同じ探し方をしたいときは `SCENE.co_exec` しか手が無く、それで足りるかを確かめる必要がある。

**Suggestion**: 設計ディスカッションで次のどちらかに決める。(a) `"exact"` と `"event"` を両方とも公開の値として載せ、`"event"` の意味を「受け口と同じ探し方（モードが prefix なら英大文字の続きを外す前方一致、exact なら完全一致）」と定義する。(b) 公開するのは `"exact"` だけにし、`"event"` は受け付けるが内部の値（`SCENE.co_exec` を使うよう案内）と書く。どちらでも実装は同じで、変わるのはマニュアルと Revalidation Triggers の書き方だけ。推奨は (a)（作者が REG の中で受け口と同じ候補を数えたり選んだりする手段を残せ、`SCENE.co_exec` と結果が食い違わない）。

**Traceability**: 4.10、5.1（Lua から呼ぶ `SCENE.co_exec` を含む）

**Evidence**: design.md「SceneSearchContext」の Lua の署名、「ActLookup」の Service Interface、「Open Questions / Risks」2、「Revalidation Triggers」1 つ目

### 懸念 3: 「種類 × モード → 比べ方」の対応が pasta.dll と `pasta_check` で二重に書かれる

**Concern**: 設計は対応を「`SearchContext` の 1 か所」に集めるとしているが、`pasta_check` の `CheckReferences` は `how = Exact if call.exact || mode == Exact else Prefix`、選択肢は「モードだけで決める」と同じ規則を別に書く。値の型（`SceneMatch`・`SceneMatchMode`）と誤りの文言は `pasta_core` で共有するのに、両者を結ぶ規則だけが 2 つの写しになる。あわせて、`SceneMatchError` の `found` に日本語の型の名前を出すには、`toml` の `type_str()` を日本語にする対応表が要るが、これは既に `pasta_lua`（`line_end_wait.rs` の `type_label`）と `pasta_check`（`config.rs` の `type_label`）に 1 つずつあり、`pasta_core` に置けば 3 つ目の写しになる。

**Impact**: 6.3・7.3（`pasta_check` と VS Code の検査が pasta.dll と同じ判断をする）は、今は 2 つの写しが一致していることに頼る。後の spec がモードや種類を足したとき（Revalidation Triggers の 1 つ目）に片方だけ直すと、検査とランタイムが黙ってずれる。

**Suggestion**: `pasta_core` の `SceneMatchMode` に対応の関数を置き（例: `fn for_call(self, exact: bool) -> SceneMatch`・`fn for_event(self) -> SceneMatch`）、`SearchContext::scene_match` と `pasta_check` の両方がそれを呼ぶ。`SearchContext` の役目は Lua の文字列 `how` を解釈してこの関数へ渡すことに絞る。型の名前の対応表は、`SceneMatchError` の `found` を `WrittenValue` の英語の型名のまま受け、日本語にする所を既存の `type_label` に合わせるか、`pasta_core` に 1 つ置いて両クレートの写しを寄せるかを、実装のタスクで決める。

**Traceability**: 6.3、6.5、7.3、2.9、5.6

**Evidence**: design.md「CheckReferences」の Call と選択肢の規則、「SceneSearchContext」の Invariants、「MatchModeConfig」の `found` の説明

## 設計の強み

1. **順送りの鍵の規則が、既存の部品の性質を正しく踏まえている**: `select_from_cache` が同じ鍵の候補を確かめないことを前提に、「外すものが無ければ `Prefix` の鍵、外したときだけ別の鍵」とすることで、既定のモードの順送り（9.3）を 1 つも変えずに、外したシーンが交互の呼び出しでも選ばれないこと（5.5）を保証している。生成コードをモードに依らせないので、トランスパイルのキャッシュの指紋も変わらない。
2. **変更点が少なく、既存の経路に沿っている**: 受け口の 7 か所と OnTalk・時報は呼ぶ側を変えずに `SCENE.co_exec` の 1 行で切り替わり、設定の配線は別名表と同じ 2 か所の登録へ載せ、Lua 側は末尾の引数を足すだけで既存の差し替えを壊さない。いずれもコードで確かめた。

## 最終判断

**判断: GO**

**理由**: 要件 1〜9 の全項目に設計上の対応があり、設計の中核の主張（受け口の経路、鍵の共有の安全性、設定の配線、Lua の差し替えとの両立、シーン数の同値性）はコードの事実と一致した。3 つの懸念は文書の範囲・公開 API の約束・規則の置き場所で、どれも構造を変えずに設計ディスカッションか実装のタスクで解消できる。

**次の手順**:
1. 設計ディスカッション（`/kiro-design-discussion scene-exact-match`）で懸念 1〜3 を議題にし、design.md の File Structure Plan・ManualDocs・`SceneMatchMode` のインターフェースに反映する。懸念 2 は OPEN QUESTION 2 と一緒に決める。
2. 反映後、`/kiro-spec-tasks scene-exact-match` でタスクを作る。
