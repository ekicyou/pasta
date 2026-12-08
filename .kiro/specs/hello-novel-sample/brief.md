# Brief: hello-novel-sample

`/kiro-discovery` で起票（2026-10-10・main `88c4bc0e`）。0.5.0「areka でノベルゲームが作れる」の道筋の 8 番目。

## Problem

areka が出すのは部品だけで、ノベルゲームのシステム画面（タイトル・セーブ・ロード・設定）は、シェルとして組み、pasta の場面が動かす（2026-10-10 の決定）。出来合いの画面が無いので、作者は、物語を書く前に、これらの画面を一から組むことになる。TyranoScript がテンプレートを配っているのと同じく、写して使える見本が要る。また、0.5.0 の合格（市販品の体裁のノベルゲームが作れる）を確かめる題材も要る。

## Current State

- 見本のゴーストは hello-pasta（`crates/pasta_sample_ghost`）だけである。デスクトップマスコットで、ノベルの見本は無い。
- 配布物を作る道具（`pasta_check release`）は、ゴーストの `.nar` を作る。ノベルを 1 本の配布物としてどう配るかは、決まっていない（`novel-areka-contract` の議題）。
- hello-pasta の絵は、fal.ai の画像生成で作り直している（`hello-pasta-shell-art`）。

## Desired Outcome

- 短いノベルが 1 本ある。最初から最後まで遊べて、0.5.0 の合格ラインの機能を全部使っている。
  - 背景・登場人物・曲・効果音・場面転換の演出
  - 選択肢と、フラグによる分岐
  - クリック送り、セーブとロード、バックログと巻き戻し、既読スキップ、オート、設定、タイトル画面
- システム画面の場面一式と、そのシェルが、物語と分けて置いてある。作者は、それを写して、絵と文を差し替えるだけで自分のノベルを始められる。
- areka の実機で動くことを確かめてある。
- 見本が壊れていないことを、テストが確かめる。

## Approach

要件定義で決めること。

- **置き場所**: `crates/pasta_sample_ghost` に足すか、新しいクレートにするか。hello-pasta と名前がぶつからないようにする。
- **物語の中身と長さ**: 合格ラインの機能を全部通る、最短の筋。分岐は 2 本以上。
- **システム画面の一式**: タイトル・セーブ・ロード・設定。バックログの一覧は areka が持つので、開く命令だけを書く。
- **Lua を使う範囲**: 物語の辞書には Lua を出さない。システム画面の場面に Lua が要るなら、それは DSL の穴である。穴を埋める別の spec を起こすか、見本の中に閉じ込めるかを決める。
- **絵と音の素材**: 作り方（fal.ai）と、出どころ・ライセンスの記録。音の素材の入手先。
- **実機の確認**: areka の、どの版から確かめられるか。areka の側の進み具合に合わせて、確かめられる機能から順に確かめる。
- **配布**: `pasta_check release` で作れるか。作れないなら、何を足すか。

## Scope

- **In**: 見本のノベルの辞書（物語とシステム画面の場面）。シェル（背景・登場人物・トークの場所・システム画面）と音の素材。起動と分岐を確かめるテスト。素材の出どころの記録。areka の実機での確認。
- **Out**: 入門の文章（`manual-novel-guide`）。エンジンの機能（先行する spec）。areka の側の実装。

## Boundary Candidates

- 物語の辞書。
- システム画面の場面一式（写して使う部分）。
- シェルと音の素材。
- テストと配布。

## Out of Boundary

- hello-pasta（デスクトップマスコットの見本）を変えること。
- CG 鑑賞・回想・音楽室。

## Upstream / Downstream

- **Upstream**: `cue-command-runtime`（2026-10-17 に `scene-stage-attributes` をまとめた）、`novel-talk-flow`、`novel-checkpoint-rollback`、`novel-save-slots`、`shell-element-click`、`call-attribute-filter`（フラグによる分岐）、`novel-areka-contract`（語彙）。areka の側の実装（画面・音・入力）。
- **Downstream**: `manual-novel-guide`（この見本を題材にする）。0.5.0 のリリース。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `hello-pasta-shell-art`（絵の作り方と、素材の扱い）、`pasta-check-dic-validate`（辞書の検査を、この見本にも掛ける）、`.kiro/specs/completed/hello-pasta-tutorial-stages/`（段階ごとに起動できる見本の作り方）。

## areka への依頼

この見本を作る途中で、取り決めに足りない物が見つかる見込みである。見つけたら、取り決めの文書を直し、areka のセッションへ知らせる。手順は 取り決めの章（`book/src/reference/baseware-contract.md`）の「版の表と取り決めを変える手順」。実機の確認は、areka のセッションと一緒に進める。

## Constraints

- areka の側の実装が無い機能は、実機で確かめられない。この spec の完了は、areka の進み具合に依る。pasta だけで確かめられる所（返すさくらスクリプトの中身・分岐・セーブの読み書き）は、テストで先に固める。
- ゴースト作りのコツ（表情・掛け合い）を推測で書かない。
- `Cargo.lock` とルートの `Cargo.toml` を触るなら、同じウェーブのほかの spec と席を分ける。
- 規模は 15〜18 タスクの見当で、上限に近い。超えるなら、物語とシステム画面で分ける。

## 申し送り（hello-pasta-shell-art より・2026-10-11）

`hello-pasta-shell-art` が完了した。Current State の「作り直している」は済んだ。絵の作り方と素材の扱いの前例として、次を渡す。参照先は `crates/pasta_sample_ghost/art/README.md`（生成の記録）と `.kiro/specs/completed/hello-pasta-shell-art/design.md`。

- **素材として持つ**: 絵は生成物ではなく、コミットした素材として扱う。配布物を作るスクリプトに、絵を生成する段を置かない。
- **使ったモデル**: fal.ai の `openai/gpt-image-2.5/flare/edit` だけ。切り抜きのモデルは使っていない。1 枚およそ 0.057 ドル（設計の段階の実額は 10 枚で 0.57 ドル）。seed は無く、同じ絵は作り直せない。
- **表情の差分の作り方**: 1 人につき設定画像を 1 枚決め、顔の矩形だけを貼り替える。ポーズは、切り線より下の体だけを貼り替える。表情の編集は背景が透明で返らないので、アルファは設定画像のものを使う。
- **透かしと利用条件**: 出力には C2PA のメタデータと、不可視の透かし（SynthID）が入る。メタデータは再エンコードで落ちる。透かしは受け入れる、出力の帰属と利用条件は問題なし、と開発者が決めた（2026-10-11）。

## 申し送り（2026-10-17 の棚卸の分割より）

- 変数の保存の範囲（ロードで戻るフラグと、戻らないクリアした印の書き分け）は、`novel-checkpoint-rollback` から `novel-variable-scope` へ分けた。「Upstream」に `novel-variable-scope` を足して読む。


## 申し送り（2026-10-29 の discovery「シーン属性による候補の絞り込み」より）

- `call-attribute-filter` は閉じて、新しい spec `scene-condition-attributes` に統合した（開発者の決定）。この brief の `call-attribute-filter` は `scene-condition-attributes` と読み替える。
- 中身が変わった。条件は呼ぶ側（`＞シーン＆k＝v`）でなく、場面の側に書く（`＊雑談_今の部屋　＆＄＊経験値≧500`）。
  - 呼ぶ側の Call の文法（`call_scene`・`parse_action.rs`・`element_gen.rs` の Call）は触らない見込みである。
  - 触るのは、属性の文法、`scene.lua`・`act.lua` の検索の道、`search/context.rs`・`scene_table.rs`、イベントからシーンを起こす道（選ぶ前の自動転記）、`pasta_check validate`、LSP と VSCode の文法定義である。
- 参照: `.kiro/specs/completed/scene-condition-attributes/brief.md`。
- この spec への影響: Upstream のフラグによる分岐は、`scene-condition-attributes` の場面の側の条件で書く（`＊告白　＆＄＊好感度＝「高」`＋`＞告白`。どれにも当たらない場面は条件の無いシーン）。

## 申し送り（2026-10-29 の版の組み替えより）

- ノベルゲーム（Phase 13）は 0.5.0 から 0.6.0 へ順延した（開発者の決定。2026-11-14 に 0.7.0 へ送った）。この brief の「0.5.0」は、ノベルゲームの版のことで、今は 0.7.0 と読む。0.5.0 は「属性関係の整備」（`scene-attribute-store`・`scene-condition-attributes`・`scene-pick-modes`）になり、0.4.5（ponytail）の次に入る。

## 申し送り（2026-11-19 の discovery「ノベルゲームの深掘り」より）

- `novel-variable-scope` は閉じた（roadmap の「統合して閉じたもの（2026-11-19）」）。ロードで戻るフラグは、名前を「スロット」で始める（`＄＊スロット好感度`）。戻らない印（クリアした印）は、今までどおりのグローバル変数で書く（`＄＊クリアＡ`）。「Upstream」の `novel-variable-scope` は要らない。
- セーブとロードは、場面から関数で呼ぶ（名前は仮に `＞スロット保存（１）`・`＞スロット読込（１）`。`novel-save-slots` の「決定（2026-11-19）」）。

## 申し送り（2026-11-19 の discovery の最後の洗い直しより）

- ノベルの骨子は、`completed/novel-areka-contract/final-model-2026-11-19.md` にまとめた（要件定義は、これを正として始める）。台本を書く人の目線のまとめは、同じ場所の `play-script-guide.md`。この brief の上の節と食い違う所は、骨子が正しい。
- 見本に入れる書き方: その場面だけのクリックの反応（`・OnMouseClick`。待つ場面に置く）・走り方の柱（`＆再生モード`。物語のファイルの頭に 1 行）・設定やセーブの画面（`＆再生モード：設定` と `＞演劇再開`。骨子 4 章の C）・いつもの反応が演劇の間に出ないこと（何も書かない。再生モードを書いていないイベントのシーンは、演劇と設定の間は選ばれない。骨子 2.3）・シーンの頭の自動セーブ（そのシーンの頭から続く）・「つづきから」の出し分け。
- セーブの見出しは、作者の変数で持たない。物語のシーンに `＆見出し`（仮）を書く（骨子 2.5。2026-11-19 の決定 D4）。「つづきから」の出し分けも、作者の印の変数でなく、スロットを読む関数で書く。
- 「ぱすた開発」（`ghost_dev`）が、骨子の決まりだけで、台本を 2 本書いた（舞台を使う 1 本と、今の SSP だけで遊べる 1 本。`ghost_dev` のネタ帳に在る。このリポジトリには写さない）。見本の規模と構成の参考になる。
- フェーズ 1（今の SSP）で遊べる見本を先に作れる。舞台を使う見本は、areka の準備を待つ。

## 申し送り（2026-11-19 の暫定設計の照らし合わせより。持ち主の整理）

8 本の暫定設計を別々の係が書いたら、同じ仕事を 2〜3 本が別々の形で持っていた。骨子 5 章の持ち分どおりに、持ち主を 1 つにする。くわしくは `completed/novel-areka-contract/provisional-design-issues-2026-11-19.md` の 4 章と、`provisional-cross-check-interfaces.md`。この spec の暫定の設計と検証は、このフォルダの `provisional-design.md`・`provisional-design-validation.md`（正式な設計ではない。要件定義と設計の材料にする）。

- 暫定設計の見本の台本は、ほかの設計の仮定と 5 か所で合わなかった（時間の単位・見出しの変数・入切の口・裸の引数・段の割り方）。時間の単位と見出しは、決まった（骨子 2.4・2.5）。見本の形（段に分けるか・舞台の見本を別にするか）は、開発者に諮っている。

## 決定（2026-11-19 の暫定設計の議論。骨子 8 章より、この spec の分）

骨子（`completed/novel-areka-contract/final-model-2026-11-19.md`）の 8 章が正である。上の節と食い違う所は、この節が勝つ。

- 見本は、今の SSP で遊べる物語 1 本（背景なし）。段に分けない。舞台の見本は、areka の実装の後に、別の spec にする（議題 13・議題 3）。
- 設定の入口に、右クリックを使わない（議題 4）。ボタンとキーボードで書く。
- 呼び出しの引数は、「」なしの文字列で書ける（議題 6）。

## 右クリックのメニュー（2026-11-20 の決定）

- **右クリックのメニューは、差し替えない。セーブや設定のメニューは、シェルの絵（アクター）と当たり判定で出す**（開発者の決定。2026-11-20。開発者: 「右クリックメニューではなく、シェルで出すのはダメなのか？」「シェルで出す」）。設定の画面への入口は、常に出ているボタンとキーボードの 2 つである（SSP でも areka でも同じ）。右クリックは、ベースウェアのいつものメニュー（終了・ゴーストの切り替え）のままで、正典の動きを変えない。取り決めに足す物は、無い。前の決定「右クリックメニューを差し替えられるよう pasta と areka で検討する」（8 章の議題 4）は、「検討した結果、差し替えない」で閉じた。areka が挙げた 3 つの道（止める・「おすすめ」に足す・項目を答える）は、どれも採らない。見本のメニューは、ボタンのアクターと、設定のモードのシーンで書く。

## 件 2: ノベルゲームの作り方の章（マニュアル）（2026-12-08 棚卸で `manual-novel-guide` からまとめた・種別 文書）

元は `manual-novel-guide` の brief である。下は、その本文を見出しを 1 段下げて写した物（この節の中の「この spec」は件 2 のこと）。暫定設計の 2 つの文書は `merged-manual-novel-guide/` に移した。件 2 の「要件定義へ送ること」と未定の点は、この spec の要件定義の議題に入る。

`/kiro-discovery` で起票（2026-10-10・main `88c4bc0e`）。0.5.0「areka でノベルゲームが作れる」の道筋の 9 番目（最後）。

### Problem

ノベルゲームを作れる機能が揃っても、作り方がマニュアルに無ければ、作者は作れない。機能ごとの説明は、先行する各 spec が文法とリファレンスの章に書く。しかし、それをつなげて「1 本のノベルをどう書き始め、どう仕上げるか」を導く文章は、どの spec の持ち場でもない。

### Current State

- マニュアル（`book/`）は、利用者向けの情報の唯一の権威である。入門ガイド（`book/src/getting-started/`）は、デスクトップマスコットの hello-pasta を題材に、段階ごとに進む 16 章である。
- ノベルゲームについての章は無い。
- マニュアルに章を足すと、目次（`SUMMARY.md`）と、章の数を決め打ちする検査（`verify-scripts-test.mjs`・`talk/talk-test.mjs`・`gen-skill-refs-test.mjs`）が動く。

### Desired Outcome

- マニュアルに、ノベルゲームの作り方の部がある。見本のノベル（`hello-novel-sample`）を題材に、脚本の 3 層に沿って進む。
  - 柱: 場面と、その性質（背景・曲・誰がいるか）
  - ト書き: その瞬間に起きること（効果音・揺れ・登場と退場）
  - 台詞: 話者と表情
  - 分岐: 選択肢と、フラグによる場面の選び分け
  - システム画面: 見本を写して、絵と文を差し替える
  - 配布
- 画面を組む人（シェルを作る人）向けに、pasta の場面と噛み合う所が書いてある。
- areka との取り決め（語彙の一覧）へ、リンクで送り出す。
- 生成スキル（`pasta-ghost-authoring` ほか）が、ノベルの書き方を知っている。

### Approach

要件定義で決めること。

- **置き場所と形**: 入門ガイドの続きにするか、別の部にするか。Claudia が語る形（入門ガイドの例外の決まり）を、こちらにも当てるか。
- **章の割り方**: 見本のノベルを、段階ごとに起動できる形にするか（hello-pasta の段階表と同じ流儀）。
- **スクリーンショット**: areka の実機の絵を載せるか。載せるなら、撮り方。
- **シェルの説明との分担**: `manual-shell-guide`（デスクトップマスコットのシェルの説明）と、ノベルの画面の組み方を、どう分けるか。
- **回避の書き方を載せない**: 書けない形の「代わりの書き方」は、個別に載せない。部品の能力を示す。

### Scope

- **In**: ノベルゲームの作り方の章。目次と、章の数を決め打ちする検査の更新。本文と見本の辞書の照合。スキル references の再生成。
- **Out**: 機能ごとの文法とリファレンスの章（先行する各 spec が、挙動と同じ変更で書く）。見本のノベルそのもの（`hello-novel-sample`）。areka の使い方の説明（areka の文書）。

### Boundary Candidates

- 章の本文。
- 本文と見本の辞書の照合（`book/tools/tutorial-check.mjs` の流儀）。
- 生成スキルへの反映。

### Out of Boundary

- マニュアルの見た目と台詞の部品（`manual-claudia-theme` で完了）。
- 入門ガイドの既存の章を変えること。

### Upstream / Downstream

- **Upstream**: `hello-novel-sample`（題材）。先行する各 spec が書いた文法とリファレンスの章。
- **Downstream**: 0.5.0 のリリース。

### Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `manual-shell-guide`（シェルの説明）、`getting-started-screenshots`（絵の載せ方と、本文の検査）、`manual-link-anchor-check`（見出しへのリンクの検査）。

### areka への依頼

無い見込みである。areka の実機の絵を載せるなら、撮るときに areka のセッションと一緒に進める。

### Constraints

- マニュアルが権威である。挙動の説明は、機能を入れた spec の章と食い違わないようにする。
- 章を足すほかの spec と、目次と章の数の検査が重なる。後から入る側が、数を合わせる。
- 辞書を変える spec は、同じ変更で、この章の作例を直す。

### 申し送り（2026-10-29 の版の組み替えより）

- ノベルゲーム（Phase 13）は 0.5.0 から 0.6.0 へ順延した（開発者の決定。2026-11-14 に 0.7.0 へ送った）。この brief の「0.5.0」は、ノベルゲームの版のことで、今は 0.7.0 と読む。0.5.0 は「属性関係の整備」（`scene-attribute-store`・`scene-condition-attributes`・`scene-pick-modes`）になり、0.4.5（ponytail）の次に入る。

### 申し送り（2026-11-02 `ponytail-manual-ci` の要件の議論より）

- `ponytail-manual-ci` が、章の数を決め打ちする 3 つの検査（`verify-scripts-test.mjs`・`talk/talk-test.mjs`・`gen-skill-refs-test.mjs`）をやめ、`SUMMARY.md` から数えて比べる形にする（同 spec の requirements.md の決定 A・Requirement 9）。
- それが main に入った後なら、章を足すときに 3 つの検査の数を直さなくてよい。目次 `SUMMARY.md` に章を載せ、章のフォルダが口調の検査の見るフォルダ（`verify-content.mjs` の `VOICE_DIRS`）に入っていればよい。入る前なら、今までどおり数を合わせる。

### 申し送り（2026-11-19 manual-reader-first から）

マニュアルの文法の部は、Pasta DSL を「台本」として説明する（開発者の決定）。語の当て方は次のとおりで、この spec の説明も合わせる。

- 台本: 辞書（`.pasta`）に書くもの全体。出力（ゴーストが返したさくらスクリプト）は「台本」と呼ばず「スクリプト」と呼ぶ。
- 柱: 場面の見出し（`＊`・`・`）と、それに付く `＆属性`・`％` 行。
- 台詞: アクション行。
- ト書き: シーンの中の、台詞以外のほとんど全部。`！` 行だけでなく、`＞`（呼び出し）・選択肢 `＠？`・変数の代入も、台本の流れを制御するト書きの一種である。
- 登場人物: アクター辞書。

### 申し送り（2026-11-19 の discovery の最後の洗い直しより）

- ノベルの骨子は、`completed/novel-areka-contract/final-model-2026-11-19.md` にまとめた（要件定義は、これを正として始める）。台本を書く人の目線のまとめは、同じ場所の `play-script-guide.md`。この brief の上の節と食い違う所は、骨子が正しい。
- 章の骨組みは、`play-script-guide.md` の 1〜6 章（演劇の始めと終わり・区切り・ト書きと柱・舞台と箱・遊ぶ人の操作・フェーズ）が土台になる。
- 作者がつまずきやすい所（台本の検証で出た）: 一本道の場面の途中には、反応を置けない（飛ぶ先はシーンの頭だけ）。どのシーンも拾わないクリックは「進める」になる。ローカルシーンは、親のグローバルシーンの柱を受け継がない。

### 申し送り（2026-11-19 の暫定設計の照らし合わせより。持ち主の整理）

8 本の暫定設計を別々の係が書いたら、同じ仕事を 2〜3 本が別々の形で持っていた。骨子 5 章の持ち分どおりに、持ち主を 1 つにする。くわしくは `completed/novel-areka-contract/provisional-design-issues-2026-11-19.md` の 4 章と、`provisional-cross-check-interfaces.md`。この spec の暫定の設計と検証は、このフォルダの `provisional-design.md`・`provisional-design-validation.md`（正式な設計ではない。要件定義と設計の材料にする）。

- 見本の形（段に分けるか）が決まってから、章と見本の突き合わせ方を決める。取り決めの章の置き場も、開発者に諮っている。

### 決定（2026-11-19 の暫定設計の議論。骨子 8 章より、この spec の分）

骨子（`completed/novel-areka-contract/final-model-2026-11-19.md`）の 8 章が正である。上の節と食い違う所は、この節が勝つ。

- 取り決めの章は、リファレンスの部に置く（議題 7）。ノベルの章から、リンクしてよい。
- マニュアルは、見本の形（物語 1 本。段に分けない）に合わせる（議題 13）。
- 手引きに書く: 記録の要らない反応は、設定のモードのローカルシーンで書き、`＞演劇再開` で戻る（議題 12）。

### 2026-12-08 の再測定で残った穴（件 2）

- 前回から残る: Current State の「16 章」は 18 章。「章の数を決め打ちする検査（`verify-scripts-test.mjs`・`talk/talk-test.mjs`・`gen-skill-refs-test.mjs`）」は上の「章の数の決め打ち」で読み替える。Approach の「段階ごとに起動できる形にするか」「areka の実機の絵を載せるか」は、決定の節で閉じた（段に分けない・フェーズ 1）。

## 2026-12-08 棚卸の再測定（main fcf32147）

- **前提の変化（先の spec が入った）**: `cue-command-runtime`（ト書き・式の「」なしの文字列）・`scene-stage-attributes`（柱。数字で始まる属性の値は囲まない文字列として読む）・`scene-exact-match`（`[scene] match = "exact"`・`＞＞`）・`choice-condition-timeout`（選択肢の行の条件・`！select` の時間切れの飛び先・ミリ秒）が入った。暫定設計の検証の M6（`！select` の単位）と m2（数の引数の「」）は、入った文法で決まった。見本の `pasta.toml` に `[scene] match = "exact"` を書くか（`＞第1章` が `第10章` に当たる前方一致を避ける）を、要件で決める。配布の形（`type,ghost` の `.nar`）と、押した所を当たり判定の名前（`OnMouseClick` の Reference4）で分けることは、前回のまま。
- **触るファイル**: 前回のまま（新しく `ghosts/hello-novel/` 一式（ルートの `.gitattributes` で CRLF）・`art/hello-novel/README.md`・`tests/novel_sample_test.rs`。直すのは `tests/common/mod.rs` 41 行・`crates/pasta_check/tests/validate_cli_test.rs` 309 行・`src/lib.rs` 7 行）。ルートの `Cargo.toml`・`Cargo.lock`・`release.ps1`・`release.yml` は触らない。ソースの `act.lua`・`sakura_builder.lua`・`element_gen.rs` は触らない。件 2 は新しい部の章（暫定設計は `book/src/novel/`）・`SUMMARY.md`・`verify-content.mjs`（317 行の `VOICE_DIRS`）・本文と見本の突き合わせの検査（`tutorial-check.mjs` の流儀）、載せるなら `gen-skill-refs.mjs`・`gen-skill-refs-test.mjs`（生成の表の数 25 の決め打ち）と references の再生成。
- **規模**: 23〜29（件 1 の見本が 15〜17 のまま、件 2 の章が 8〜12）。上限 30 の内だが、上の端は際どい。要件定義で 30 を超える見込みになったら、件 2 を分けて元の `manual-novel-guide` に戻す。
- **先に要るもの**: 働きの上では `novel-talk-flow`・`novel-checkpoint-rollback`・`novel-save-slots`（どれも未完了）。先の 4 本は済んだ。ファイルの重なり（未完了）: `pasta-dll-multiarch`（`tests/common/mod.rs`）。
- **種別**: 機能（見本のノベルで、合格を確かめる題材。開発者のノベルゲームの目標から）。件 2 は文書（ノベルゲームの作り方の章が無い）。
- **要件定義のモデル**: Opus。
- **分割の案**: 要らない。
- **まとめ（Fold）**: この棚卸で、`manual-novel-guide`（8〜12）を上の「件 2」としてまとめた。合わせて 23〜29 で上限 30 の内だが、上の端は際どい。共有する物は見本の辞書（章が逐語で写し、照合の検査が読む。`choice-condition-timeout` も、辞書と入門の章を同じ変更で直した）で、ソースのファイルは重ならない。要件定義はどちらも Opus。ウェーブが 1 つ減る。要件定義で見本が 17 を超えたら、まとめずに分けたまま入れる。
- **見つけた穴・古くなった記述**: 前回から残る: Desired Outcome の「背景・場面転換」「バックログと巻き戻し」「areka の実機で動く」、Approach の「実機の確認は areka のどの版から」、Constraints の「完了は areka の進み具合に依る」は、決定の節で外れた（SSP の実機で確かめる）。Upstream の `shell-element-click`（`novel-talk-flow` に入れて閉じた）と `call-attribute-filter`（`scene-condition-attributes` として入った）は、もう待つものではない。待つ場面で拾わないクリックを進めない書き方は未定（`novel-talk-flow` の要件）。
