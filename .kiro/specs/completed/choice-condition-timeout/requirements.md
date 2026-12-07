# Requirements Document

## Project Description (Input)
- **困っている人**: pasta でゴーストを書く作者（ノベルゲーム（0.7.0）を書く作者、選択肢を使う「ぱすた開発」・「emo2 開発」のゴースト）。
- **今の状況**: 選択肢の行（`＠？飛び先「表示」`）は飛び先と表示だけで、フラグが立っているときだけ出す選択肢を書けない。選択肢が時間切れになったときに進むシーンを、選択肢の側に書けない（pasta に `OnChoiceTimeout` の既定の受け口が無い）。`！select` の時間だけが秒で、台本に書くほかの時間（ト書き・`＞ゴースト終了（３００）`）とさくらスクリプトはミリ秒である。
- **変えたいこと**: 選択肢の行に、シーンの宣言と同じ形の条件を書け、条件を満たさない選択肢は出ない。`！select` の 2 つ目の引数で時間切れの飛び先を書ける。`！select` の時間をミリ秒に替える（破壊的変更）。見本ゴースト・入門 9 章・マニュアル・リリースノート・`pasta_check validate`・LSP・VSCode の文法定義・スキル references を追従させる。

詳しくは `brief.md` を参照。

## Introduction

ノベルゲーム（Phase 13・0.7.0）の道筋のうち、フェーズ 1（今の SSP で動く。正典の `\![set,choicetimeout,…]` と `OnChoiceTimeout` だけを使う）に入る、選択肢の文法の spec である。`novel-talk-flow` から文法の分を切り出した。

書き方と意味のうち、次の 4 つは開発者の決定（2026-11-19 の discovery「ノベルゲームの深掘り」と暫定設計の議論。brief の Approach）で、本書は変えない。

- 選択肢の行に、シーンの宣言と同じ形の条件を付ける。
- `！select（２００００、時間切れ）` の 2 つ目の引数で、時間切れの飛び先を書く。
- `！select` の時間はミリ秒に替える。破壊的変更であり、小さい数を書いたときに知らせる検査は足さない。
- `pasta.toml` のトークの間隔（`talk_interval_min` など。秒）は、台本でなく設定なので今のままにする。

brief が決めていない所は、要件ディスカッション（2026-12-07）で決めた（末尾の「要件ディスカッションの結論」）。

```pasta
＊放課後
　ぱすた：どうしようかな。
　＠？屋上へ「屋上へ行く」
　＠？手を振る「手を振ってみる」　＆＄＊スロット訪ねた数≧３
　＠？帰る「まっすぐ帰る」
　！select（２００００、時間切れ）

　・屋上へ
　　ぱすた：風が気持ちいい。
　・手を振る
　　ぱすた：あ、気づいてくれた。
　・帰る
　　ぱすた：今日はまっすぐ帰ろう。
　・時間切れ
　　ぱすた：……迷っているうちに、日が暮れた。
```

`＄＊スロット訪ねた数` が 3 未満なら「手を振ってみる」は出ない。20 秒（20000 ミリ秒）選ばれなければ `・時間切れ` へ進む。

## Boundary Context

- **In scope**: 選択肢の行の条件とフラグ（書き方・読み込み・実行時の絞り込み）。条件を満たす選択肢が 1 つも無いときの扱い。`！select` の時間のミリ秒化。`！select` の 2 つ目の引数の時間切れの飛び先と、`OnChoiceTimeout` の既定の受け口（飛び先のシーンを選んで走らせるところまで）。Lua の口（`act:choice_timeout` の単位と飛び先）。`pasta_check validate` の検査と、実行時との一致テスト。LSP の色付けと VSCode の文法定義。見本ゴースト hello-pasta の `09-choice.pasta`・`STAGES.md`・入門 9 章・マニュアルの `！select` と選択肢の行の記述・スキル references の再生成。リリースノートへの、破壊的変更の申し送り。
- **Out of scope**: 走り方（`＆再生モード`）・演劇の間の再生位置・進める・出し直し（`novel-talk-flow`）。飛び先に着いたときの柱（`scene-stage-attributes`）。ト書きを流すこと（`cue-command-runtime`。`！select` はあちらが触らない）。シーンの宣言の条件そのものの意味（`scene-condition-attributes` が決めた）。選択肢の出し方（改行・並べ方。`choice-line-layout` が決めた形のまま）。選ばれたときの振り分けの決まり（探す順・条件漏れの扱いは今のまま）。`pasta.toml` のトークの間隔の単位。小さい数の `！select` を知らせる検査。
- **Adjacent expectations**:
  - 条件の比べ方は `scene-condition-attributes` が決めた規則（同 spec の Requirement 1）をそのまま使う。選択肢の行の条件でも、同じ値なら同じ結果・同じ注意のログになる。
  - `scene-condition-attributes` の Requirement 2.10「選択肢の行そのものの表示には条件を効かせない」は、選択肢の行に条件を書いていないときの挙動として残る。条件を書いた選択肢の行だけが、この spec で絞られる。
  - `scene-exact-match` の `[scene] match = "exact"` は、選択肢の飛び先と同じく、時間切れの飛び先にも効く。
  - `novel-talk-flow` は、この spec の時間切れを、演劇の間の分岐として扱う（演劇の間の再生位置はあちらが持つ）。`＆再生モード` で候補を絞る決まりは、選択肢と時間切れの飛び先には当てない。
  - `scene-anchor-link`・`hello-novel-sample`・`manual-novel-guide` は、この spec の書き方と、選択肢の飛び先を探す規則を使う。
  - ゴーストを作っているセッション（「ぱすた開発」・「emo2 開発」）は、リリースノートを見て `！select` のミリ秒化に追従する。

## Requirements

### Requirement 1: 選択肢の行に書ける条件

**Objective:** As a ゴースト作者, I want 選択肢の行の後ろに、シーンの宣言と同じ形の条件とフラグを書けること, so that フラグが立っているときだけ出す選択肢を、Lua も if も使わずに書ける。

#### Acceptance Criteria

1. The pasta の読み込み shall 選択肢の行の表示（`「…」`。省いたときは飛び先）の後ろに、シーンの宣言と同じ形の条件 `＆＄変数 演算子 値` とフラグ `＆＄変数` を、1 つ以上受け付ける（`＠？手を振る「手を振ってみる」　＆＄＊スロット訪ねた数≧３`）。
2. The pasta の読み込み shall 条件の変数・演算子・値の書き方（全角と半角・`＄＊` と `＄`・6 種の演算子・数と文字列の値）を、シーンの宣言の条件と同じにする。
3. If 選択肢の行に宣言の属性（`＆名前：値`。`＆優先：1`・`＆重み：2` などを含む）を書いた, then the pasta の読み込み shall その辞書を構文エラーとし、「選択肢の行には条件とフラグだけを書ける」と分かる専用の文と位置を示す。
4. The pasta の読み込み shall 条件を書いていない選択肢の行を、今と同じに読む。
5. The pasta の読み込み shall 選択肢の行の条件を、その選択肢の行だけのものとし、シーンやファイルの属性として受け継がせない。

### Requirement 2: 条件による選択肢の絞り込み

**Objective:** As a ゴースト作者, I want 条件を満たさない選択肢がバルーンに出ないこと, so that 出したくない選択肢が出ず、出し方も条件を書かなかったときと変わらない。

#### Acceptance Criteria

1. When シーンの実行が条件付きの選択肢の行に着いた, the pasta ランタイム shall その時点の変数の値で条件とフラグを評価し、全部を満たすときだけ、その選択肢を出す（かつ）。
2. The pasta ランタイム shall 選択肢の行の条件の変数を、`＄＊名前` はグローバル（保存）変数、`＄名前` は選択肢の行を実行しているシーンのローカル変数として読む。同じシーンの前の行で入れた値は、評価に効く。
3. The pasta ランタイム shall 条件とフラグの評価の規則（数と文字列の比べ方・値の無い変数・真偽値・数として読めない値を大小で比べたときの注意のログ）を、`scene-condition-attributes` のシーンの条件と同じにし、同じ値に対して同じ結果を出す。ログの文はシーンの条件と同じにし、どの選択肢かを示す欄はシーンの名前でなく選択肢の飛び先にする（比べ方を 1 か所にまとめる形は設計で決める）。
4. When 条件を満たさない選択肢がある, the pasta ランタイム shall そのシーンのさくらスクリプトを、その選択肢の行を書かなかったときと同じにする（選択肢の並び・改行・行の閉じ方・台詞の数え方（チェイントークの中断の判定）を含む）。
5. The pasta ランタイム shall 条件を満たさなかった選択肢を、trace のログに残す（選択肢の飛び先と、満たさなかった条件）。
6. The pasta ランタイム shall 選択肢の飛び先の種類（シーンの名前・`On` で始まるイベント・`script:`）にかかわらず、同じ規則で絞る。
7. The pasta ランタイム shall 選ばれた後の振り分け（飛び先のシーンを探す順・飛び先の候補の条件・条件漏れの扱い）を、今と同じにする。

### Requirement 3: 条件を満たす選択肢が 1 つも無いとき

**Objective:** As a ゴースト作者, I want 選択肢が全部条件で外れたときに、試しているうちに気づけること, so that 問いかけだけが出て物語が黙って止まる書き漏らしを見つけられる。

#### Acceptance Criteria

1. When 1 回の出力に条件付きの選択肢の行があり、その出力の選択肢が全部条件を満たさない, the pasta ランタイム shall 選択肢が選ばれたときや Call の条件漏れと同じ、条件漏れの失敗表記を出して止める（失敗表記の主語に、選択肢を出したシーンが分かる）。
2. The pasta ランタイム shall 条件を書いていない選択肢の行が 1 つでも出るとき、および選択肢の行が 1 つも無い出力では、失敗表記を出さない。

### Requirement 4: `！select` の時間のミリ秒化

**Objective:** As a ゴースト作者, I want `！select` の時間を、台本に書くほかの時間・さくらスクリプトと同じミリ秒で書けること, so that 単位を書き分けずに済む。

#### Acceptance Criteria

1. When `！select（時間）` を実行する, the pasta ランタイム shall 1 つ目の引数をミリ秒として、そのまま `\![set,choicetimeout,ミリ秒]` を出す（`！select（２００００）` は `\![set,choicetimeout,20000]`、今の `！select（１０）` は `\![set,choicetimeout,10]`）。
2. When 1 つ目の引数に小数を書いた, the pasta ランタイム shall 小数点以下を切り捨てた整数のミリ秒を出す（負の小数の丸め方は設計で決める）。
3. When `！select` の引数を書かない（`！select`・`！select（）`）か、1 つ目の引数が数でない, the pasta ランタイム shall 今と同じく `\![set,choicetimeout,0]`（タイムアウトしない）を出す。
4. The pasta ランタイム shall 0 と -1 を、ほかの数と同じくそのまま出す（正典では、どちらもタイムアウトしない）。
5. The pasta ランタイム shall 小さい数（`！select（１０）` など）を書いたときに、注意も検査も足さない。
6. The pasta ランタイム shall `pasta.toml` のトークの間隔（`talk_interval_min`・`talk_interval_max`・`hour_margin`。秒）の単位を変えない。
7. The pasta ランタイム shall ミリ秒化のほかに、`！select` の出力の位置と、行の閉じ方・台詞の数え方への効き方を変えない（`choice-line-layout`・`line-end-wait` が決めた形のまま）。

### Requirement 5: `！select` の時間切れの飛び先

**Objective:** As a ゴースト作者, I want `！select（時間、飛び先）` の 2 つ目の引数で時間切れのときに進むシーンを書けること, so that 時間切れの分岐を、選択肢の飛び先と同じく台本の側で書ける。

#### Acceptance Criteria

1. The pasta の読み込み shall `！select（２００００、時間切れ）` の 2 つ目の引数を、時間切れの飛び先のシーンの名前として受け付ける。区切りは全角と半角の読点・カンマ、括弧は全角と半角を同等に扱う（今のキューコマンド行と同じ）。名前はそのまま書いても `「」` で囲んでも同じに扱う（`！select（２００００、「時間切れ」）`）。
2. When `！select` に 2 つ目の引数を書かない, the pasta ランタイム shall 時間切れの飛び先を持たない（出力は Requirement 4 のとおりで、今と同じ）。
3. The pasta ランタイム shall 時間切れの飛び先を書いても、そのシーンのさくらスクリプトの見た目を、書かなかったときと同じにする（飛び先はバルーンに出ない）。
4. When 1 つのシーンの実行で `！select` を 2 回以上実行した, the pasta ランタイム shall 1 回の出力のうち、最後に実行した `！select` の時間と飛び先を使う。
5. The pasta の読み込み shall 3 つ目以降の引数と、数でない 1 つ目の引数を、今と同じく使わない（ミリ秒化のほかに今のゴーストの出力を変えない）。
6. If `！select` の 2 つ目の引数に名前でない物（数・`＄変数`・`＠名前`）を書いた, then the pasta の読み込み shall その辞書を誤りとし、位置を示す。
7. The pasta ランタイム shall `On` で始まる時間切れの飛び先も、シーンの名前として探す（`script:` で始まる名前も同じく、シーンの名前として探す）。

### Requirement 6: 時間切れのときの動き（`OnChoiceTimeout`）

**Objective:** As a ゴースト作者, I want 選択肢が時間切れになったら、`！select` に書いた飛び先のシーンへ進むこと, so that 時間切れを、選択肢を選んだときと同じ形の分岐として書ける。

#### Acceptance Criteria

1. When `OnChoiceTimeout` が届き、時間切れになった選択肢を出したシーンの `！select` に飛び先が書いてある, the pasta ランタイム shall その名前のシーンを探して走らせ、そのさくらスクリプトを返す。
2. The pasta ランタイム shall 時間切れの飛び先を、選択肢が選ばれたときの飛び先と同じ規則で探す: 選択肢を出したグローバルシーンのローカルシーン → グローバルシーンの順、`[scene] match` のモード（前方一致か完全一致）、候補の条件による絞り込み。
3. If 時間切れの飛び先の名前に合うシーンはあるが、条件を満たす候補が 1 つも無い, then the pasta ランタイム shall 選択肢が選ばれたときと同じ条件漏れの失敗表記を出して止める。
4. If 時間切れの飛び先の名前に合うシーンが 1 つも無い, then the pasta ランタイム shall 選択肢が選ばれたときと同じく何も返さない（中身の無い応答）。
5. The pasta ランタイム shall `OnChoiceTimeout` の Reference に選択肢を出したシーンが入らない（正典）前提で、時間切れのときに飛び先と、選択肢を出したグローバルシーンが分かるようにする（覚え方は設計で決める）。
6. When 時間切れの飛び先を持つ選択肢を出した後で、pasta が別の（中身のある）さくらスクリプトを返した, the pasta ランタイム shall その後に届いた `OnChoiceTimeout` で、前の飛び先を走らせない（覚えるのは、pasta が最後に返した中身のあるさくらスクリプトの飛び先だけ）。
7. When `OnChoiceTimeout` が届き、時間切れになった選択肢を出したシーンの `！select` に飛び先が書いていない, the pasta ランタイム shall 今と同じに動く（作者が `＊OnChoiceTimeout` のシーンや Lua の受け口を書いていればそれを使い、無ければ何も返さない）。
8. When 時間切れの飛び先が書いてあり、作者が `＊OnChoiceTimeout` のシーンも書いている, the pasta ランタイム shall 時間切れの飛び先を優先して走らせる（`＊OnChoiceTimeout` は、飛び先を書いていない時間切れの受け皿になる。`OnChoiceSelectEx` の既定の受け口は作者のシーンが先なので、順番が逆になることをマニュアルに書く）。
9. The pasta ランタイム shall 時間切れの飛び先を探すときに、`＆再生モード` で候補を絞る決まりを当てない（`novel-talk-flow` の「いつもの反応との書き分け」）。
10. The pasta ランタイム shall 時間切れの飛び先の記憶を、ゴーストの再読み込み（reload）・終了をまたいで持ち越さない。

### Requirement 7: Lua の口

**Objective:** As a Lua でシーンを書く作者, I want Lua の `act:choice_timeout` も DSL と同じミリ秒と飛び先で書けること, so that DSL と Lua で単位と意味が食い違わない。

#### Acceptance Criteria

1. The pasta ランタイム shall Lua の `act:choice_timeout(時間)` の時間を、ミリ秒として扱う（破壊的変更）。
2. When Lua から `act:choice_timeout(時間, 飛び先)` を呼ぶ, the pasta ランタイム shall DSL の `！select（時間、飛び先）` と同じ出力と、時間切れのときの動き（Requirement 5・6）にする。
3. The pasta ランタイム shall 条件を渡さない `act:choice(飛び先, 表示)` の呼び出しの意味と出力を、今と同じにする。

### Requirement 8: 辞書の検査

**Objective:** As a ゴースト作者, I want 選択肢の行の条件と時間切れの飛び先の書き間違いを、SSP を起動せずに見つけられること, so that 黙って出ない選択肢や、黙って進まない時間切れに気づける。

#### Acceptance Criteria

1. If 選択肢の行に宣言の属性を書いたか、条件の書き方を間違えたか、`！select` の 2 つ目の引数に名前でない物を書いた, then the pasta_check validate shall 実行時の読み込みと同じく誤り（構文エラー）として報告し、終了の状態を誤りにする。
2. When 選択肢の行の条件かフラグに書いた `＄＊` の変数に、辞書のどこでも代入していない, the pasta_check validate shall シーンの条件と同じ注意 `cond-var-unassigned` を出し、条件の位置と変数の名前を示す（終了の状態は変えない）。
3. When `！select` の時間切れの飛び先の名前に合うシーンが、Requirement 6.2 の探し方で 1 つも見つからない, the pasta_check validate shall 新しい注意 `choice-timeout-target-missing` を、選択肢の飛び先が見つからないとき（`choice-target-missing`）と同じ重さで報告し、`！select` の位置と名前を示す。
4. The pasta_check validate shall `！select` の時間の大小について、注意も誤りも出さない。
5. The pasta のテスト shall 選択肢の行の条件の誤り・時間切れの飛び先の報告・今ある選択肢の飛び先の報告（`choice-target-missing`。一致テストが今は無い）について、`pasta_check validate` と実行時の読み込み・探し方の判定が一致することを確かめる（一致テスト）。
6. The マニュアル（`debug/validate.md`）shall 足した報告の名前・重さ・意味・直し方を載せる。

### Requirement 9: エディタ

**Objective:** As a VSCode でゴーストを書く作者, I want 選択肢の行の条件と `！select` の新しい書き方が正しく色付けされること, so that 書いている形が正しいかを、見た目で確かめられる。

#### Acceptance Criteria

1. The pasta LSP shall 選択肢の行の条件とフラグを、シーンの宣言の条件と同じ色付けにする。
2. The VSCode 拡張の文法定義 shall 選択肢の行の条件とフラグを、シーンの宣言の条件と同じ種類として色付けする。
3. The pasta LSP と VSCode 拡張 shall 条件を書いていない選択肢の行と、`！select` の行の色付けを、壊さない（時間切れの飛び先の色付けは今のキューコマンドの引数のまま）。

### Requirement 10: 見本・入門・マニュアル・スキル

**Objective:** As a ゴースト作者, I want 見本・入門・マニュアルが新しい単位と書き方で書かれていること, so that 文法の唯一の権威から正しい書き方を学べ、AI 支援でも同じ書き方が出る。

#### Acceptance Criteria

1. The 見本ゴースト hello-pasta shall `dic/09-choice.pasta` を `！select` のミリ秒に直す（`!select(10)` を `!select(10000)` に、4 行目の注記を「`!select(ミリ秒)`」の意味に）。辞書の改行は今のまま（CRLF）に保つ。
2. The 見本ゴースト hello-pasta shall `STAGES.md` の 9 段目の `!select(秒)` を、ミリ秒の書き方に直す。
3. The 入門 9 章（`getting-started/09-choice.md`）shall 辞書の写し・表（「10 秒にする」）・`(10)` の説明・目次を、ミリ秒の書き方に直す。辞書と章の写しは、逐語一致の検査（`book/tools/tutorial-check.mjs`）が通るよう、同じ変更で直す。
4. The マニュアル shall `！select` の記述（`grammar/block-structure.md` のキューコマンド行と「`！select` だけは秒」の記述・`grammar/index.md` の例・`lua/script-api.md`・`lua/patterns.md`・`internals/talk-output.md`（トークンの欄）・`internals/transpiler.md`（`act:choice_timeout(秒数)`）・`reference/pasta-toml.md`、ほかに秒と書いた所）を、ミリ秒と時間切れの飛び先に直す。
5. The マニュアル shall `grammar/block-structure.md` の選択肢行に、条件とフラグの書き方・書けない物（宣言）・条件を満たす選択肢が無いときの動きを、例つきで書く。
6. The マニュアル shall `lua/shiori-events.md` に、`OnChoiceTimeout` の既定の受け口の動き（Requirement 6）を書き、既定の受け口の一覧（`lua/shiori-events.md`・`internals/execution-model.md`・`internals/shiori.md`）に足す。
7. The 文法ステアリング（`.kiro/steering/grammar.md`）shall `！select` と選択肢行の早見表の記述（`choice_timeout` の欄・「`!select` だけが…他は何もしない」の古い記述を含む）を、マニュアルと食い違わないように直す。
8. When マニュアルを変えた, the 生成スキル shall `references/` を再生成し、マニュアルと一致する。
9. The 見本ゴースト hello-pasta と入門 9 章 shall 単位の直しのほかに、選択肢の条件と時間切れの飛び先の作例を足さない（作例は `hello-novel-sample`・`manual-novel-guide` が持つ）。

### Requirement 11: リリースノートへの申し送り

**Objective:** As a ゴーストを作っているセッション（「ぱすた開発」・「emo2 開発」）, I want `！select` のミリ秒化が、変更の前後の書き方の例つきでリリースノートに載ること, so that リリースノートだけを見て追従できる。

#### Acceptance Criteria

1. When この spec を完了する, the spec の完了の作業 shall `/release` が読む申し送り（`.kiro/steering/roadmap.md` の「次のリリースへの申し送り」）に、`！select` と Lua の `act:choice_timeout` のミリ秒化を、変更の前後の書き方の例（`！select（１０）` → `！select（１００００）`）と PR の番号つきで足す（`/release` が段 3 の手順 0 で読む、今ある申し送りの置き場。リリースノートの見どころのファイルは `/release` が書く）。
2. The 申し送り shall リリースノートの見どころの「動きが変わる点（破壊的変更）」に載せるべき項目であることを、はっきり書く。
3. The 申し送り shall 選択肢の行の条件と時間切れの飛び先を、見どころの候補として書く。

### Requirement 12: 互換と検証

**Objective:** As a pasta の開発者, I want ミリ秒化のほかに今のゴーストの出力が変わらず、新しい書き方が端から端で確かめられていること, so that 既存のゴーストを壊さずに機能を足せる。

#### Acceptance Criteria

1. While 辞書の選択肢の行に条件が無く、`！select` に 2 つ目の引数が無い, the pasta ランタイム shall `！select` の時間の単位のほかに、さくらスクリプトの出力を今と同じにする。
2. The pasta の生成 shall 条件を書いていない選択肢の行の生成を、今と同じにする。
3. When 見本の期待値や、生成の形を固定しているテストの期待値が、この spec の変更で変わる, the pasta のテスト shall 同じ変更でその期待値を直す。
4. The pasta のテスト shall 辞書の読み込みから、選択肢の絞り込み・`！select` のミリ秒の出力・`OnChoiceTimeout` で飛び先のシーンが走るまでを、端から端で確かめる。
5. The pasta のテスト shall Requirement 2.4（条件で外れた選択肢が行の閉じ方と台詞の数え方に効かない）・Requirement 3・Requirement 5.6・6.3・6.4・6.6 を、テストで確かめる。
6. The pasta ランタイム shall x86 と x64 の両方で、同じ受け入れ条件を満たす。

## 要件ディスカッションの結論（2026-12-07）

全議題を推奨案で確定した。

1. **選択肢の行に書ける物**: 条件とフラグだけ。宣言は専用の文の構文エラー（1.3）。比べ方を Rust の 1 か所にまとめる形は設計で決める。
2. **時間切れの飛び先が効く期間**: pasta が最後に返した中身のあるさくらスクリプトの `！select` だけ。1 回の出力に 2 つあれば最後の 1 つ。reload をまたがない（5.4・6.6・6.10）。名前に合うシーンが無ければ何も返さない（6.4）。
3. **`！select` の 2 つ目に書ける物**: 選択肢の飛び先と同じ名前（そのまま・`「」`）だけ。`On`・`script:` で始まる名前もシーンの名前として探す。数・`＄変数`・`＠名前` は誤り。3 つ目以降の引数と数でない 1 つ目は今のまま（5.1・5.5〜5.7・8.1）。
4. **作者の `＊OnChoiceTimeout` との順番**: 書いた飛び先が先。`＊OnChoiceTimeout` は飛び先の無い時間切れの受け皿（6.7・6.8）。
5. **条件を満たす選択肢が 1 つも無いとき**: 条件漏れの失敗表記で止める（要件 3）。
6. **`pasta_check` に足す物**: 新しい注意 `choice-timeout-target-missing`。今は無い選択肢の飛び先の一致テストも、この spec で足す（8.3・8.5）。
7. **見本と入門の作例**: 単位の直しだけ（10.9）。

議題にせず閉じた物: リリースノートの置き場は、今ある `roadmap.md` の「次のリリースへの申し送り」（要件 11）。選択肢の振り分けを関数として取り出すか（取り出す方向）と、時間切れの飛び先の覚え方は、設計で決める（`research.md` の「設計で決める事」）。
