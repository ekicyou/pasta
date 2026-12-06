# Requirements Document

## Project Description (Input)
- **困っている人**: 辞書（`.pasta`）を書くゴースト作者。とくに、名前が前後で続く SHIORI イベント（`OnInstallComplete`／`OnInstallCompleteAll`、`OnMouseClick`／`OnMouseClickEx` など）のシーンを書く作者と、`第1章`／`第10章` のように番号で場面を呼ぶノベルの作者。
- **今の状況**: シーンを探す方法が前方一致しかない。emo2 では `＊OnInstallCompleteAll` が `OnInstallComplete` の候補に混ざり、約半数のインストール完了で何も言わなくなった。窓際のぱすたさんでは `OnMouseEnterAll` が `＊OnMouseEnter` に入り、シーンが見かけの約 2 倍動いた。作者は `REG`（Lua）へ逃がすか、シーン名を足すたびに前方一致の衝突を総当たりで調べている。完全一致で探す部品（`search_scene_exact` など）はあるが、辞書から使う書き方が無い。
- **変えたいこと**: `＞＞シーン名` で、そのシーンをいつも完全一致で呼べるようにする。`pasta.toml` の `[scene] match = "exact"` で、ゴースト全体のシーン探しを完全一致にできるようにする（既定は今の前方一致）。既定の前方一致のままでも、SHIORI イベントの受け口が、イベント ID のすぐ後ろに英大文字が続く別のイベントのシーンを拾わないようにする。詳細は `brief.md`。

## Introduction

この spec は、ゴースト作者が、呼びたいシーンだけを名前どおりに呼べるようにする。版は未定（開発者の判断。遅くとも 0.7.0 の `novel-talk-flow` より前）。

```pasta
＊OnInstallComplete
　＞＞インストール完了        ＃ 「インストール完了」だけ。「インストール完了All」は呼ばない

＊インストール完了
　女の子：入ったわ。

＊インストール完了All
　女の子：全部入ったわ。

＊OnInstallCompleteAll       ＃ 既定のモードでも、もう OnInstallComplete の候補にならない
　女の子：まとめて入ったわ。
```

```toml
[scene]
match = "exact"   # 既定は "prefix"。＞・イベントの受け口・OnTalk と時報・選択肢の飛び先を完全一致にする
```

開発者が 2026-10-21 に承認した前提（`brief.md` の Approach 1〜4）と、その後の申し送り（`recommend-menu-scenes`・`scene-condition-attributes`・`scene-count`・`scene-pick-modes`・`onhour-talk-recount`・2026-12-05 の棚卸の再測定）を、この要件の土台にする。`brief.md` で決まりきらなかった点は、仮定を明示して書き、要件ディスカッションの議題にする（末尾の「仮定と未決の点」）。

### 言葉

- **照合用の名前**: シーン名の照合に使う形。名前の中の文字と数字と `_` 以外を `_` に揃えたもの（`挨拶・朝` → `挨拶_朝`。マニュアル「シーン名の照合」）。前方一致も完全一致も、照合用の名前どうしで比べる。
- **前方一致**: 照合用の名前が、探す名前の照合用の名前で始まるシーンを候補にする（今の `＞` の探し方）。
- **完全一致**: 照合用の名前が、探す名前の照合用の名前と等しいシーンだけを候補にする。
- **5 段の検索**: `＞名前` の探す順。1 段目 実行中のシーンのシーンテーブル、2 段目 実行中のグローバルシーンの配下のローカルシーン、3 段目 act のメソッド、4 段目 `GLOBAL`、5 段目 すべてのグローバルシーン（マニュアル「スコープ解決アルゴリズム」）。1・3・4 段目はもともと完全一致で、比べ方が変わるのは 2・5 段目である。
- **別名表**: `pasta.toml` の `[scene.alias]` と既定の表 7 件（`OnTalk = ["会話"]`・メニューのシーン 3 件・ボタンの名前 3 件）。書いた名前が別名と完全に等しいときだけ、グローバルシーン名を置き換える。
- **シーンの探し方のモード**: `pasta.toml` の `[scene] match` の値。`"prefix"`（既定）と `"exact"` の 2 つ。
- **SHIORI イベントの受け口**: `REG` にハンドラが無い・既定のハンドラが探すときに、イベント ID そのものを名前にしてシーンを探す所。Requirement 4.3 に挙げる。
- **英大文字の続き**: 照合用の名前が「イベント ID ＋ 英大文字（半角 `A`〜`Z`）で始まる続き」の形であること（`OnInstallComplete` に対する `OnInstallCompleteAll`）。

## Boundary Context

- **In scope**
  - `＞＞名前`（半角の `>>` も）の書き方と、その完全一致の探し方。静的な名前・動的な Call・引数つきのすべて。
  - `pasta.toml` の `[scene] match` の読み込みと誤りの扱い。
  - モードを `"exact"` にしたときに完全一致になる探し方の範囲（`＞`・SHIORI イベントの受け口・OnTalk と時報・選択肢の飛び先、および `＞` に合わせるもの）。
  - 既定のモードで、SHIORI イベントの受け口が英大文字の続きの候補を外す規則と、それを破壊的変更として知らせること。
  - 辞書の検査（`pasta_check validate`）、VS Code 拡張・pasta-recipe・マニュアルの着色、自動テスト、マニュアル 3 章と生成のスキルの references。
- **Out of scope**
  - 単語 `＠` の完全一致（作者が実害は無いと答えた）。
  - 選択肢 `＠？` 専用の完全一致の書き方（選択肢の飛び先もモードには従う）。
  - 条件で候補を絞る書き方そのもの（`scene-condition-attributes` が持つ。この spec はその絞り込みを完全一致の候補にも効かせるだけ）。
  - 同じ名前のシーンの選び方（シャッフル＆順次消費・`＆重み`・`＆順番`。`scene-pick-modes` が持つ）。
  - 完全一致の検索の部品の作り直し。
  - `novel-talk-flow` のノベル向けの設定そのもの（あちらは `match = "exact"` を入れるだけになる）。
- **Adjacent expectations**
  - 別名表の規則（完全一致 1 段・グローバルシーン名だけ・登録と検索の両側）と、書いたキーだけ既定を置き換える読み方（`recommend-menu-scenes`）は変えない。
  - 場面の側の条件と `＆優先` の絞り込み、条件漏れ（`SCENE_UNMET`）と見つからない（`SCENE_NOT_FOUND`）の区別は、`scene-condition-attributes` の決まりに従う。
  - 名前で選ぶ道の選び方（重み・順番・選び方の注意のログ）は、`scene-pick-modes` の決まりに従い、完全一致の道でも迂回しない。
  - 失敗表記の形と、表記を出すかの設定（`[logging] balloon_warning`）は、実行時の失敗の出力の決まりに従う。
  - もともと完全一致で探している所（撫で・つつきの近道の 1〜8 段目、`OnPastaScene`、チェイントーク中断、おすすめメニューの項目のシーン）は、この spec で変えない。

## Requirements

### Requirement 1: `＞＞` の書き方
**Objective:** ゴースト作者として、名前の後ろに何かが続く別のシーンを候補に入れずにシーンを呼びたい。`＞インストール完了` が `＊インストール完了All` を拾わないようにするためである。

#### Acceptance Criteria
1. When アクション行の Call の位置に `＞＞名前` と書いたとき, the pasta shall それを、名前を完全一致で探す Call として読み込む（今は構文エラーになる書き方）。
2. The pasta shall `＞＞` の 2 つの印のそれぞれに、全角の `＞` と半角の `>` のどちらも受ける（`＞＞`・`>>`・`＞>`・`>＞` は同じ意味。ほかの印と同じ扱い）。
3. The pasta shall `＞＞` を、`＞` が書ける形のすべてで受ける: 静的な名前（`＞＞季節9月`）、動的な Call（`＞＞「季節」＆＄月`・`＞＞＄次の場面`）、引数つき（`＞＞紹介（「ぱすた」、3）`）。
4. The pasta shall `＞＞` の Call を、`＞` が書ける位置（シーンの途中と末尾）のどちらにも書けるようにし、呼び出しの前後の動き・引数の渡り方・動的な Call の値の扱いを `＞` と同じにする（変わるのは比べ方だけ）。
5. If `＞＞` の後ろに名前も式も無いとき, the pasta shall `＞` の後ろに名前が無いときと同じく、構文エラーとして読み込みで報告する。
6. If `＞＞＞名前` のように印が 3 つ以上続いたとき, the pasta shall 構文エラーとして報告する（名前は `＞` で始められないため）。

### Requirement 2: `＞＞` の探し方
**Objective:** ゴースト作者として、`＞＞名前` が、名前の一致するシーンだけから、今までどおりの選び方で 1 つを選んでほしい。比べ方だけが変わり、ほかの決まりは今の `＞` と同じだと分かるようにするためである。

#### Acceptance Criteria
1. When `＞＞名前` の Call を実行したとき, the pasta shall 5 段の検索と同じ順に探し、2 段目と 5 段目でも、照合用の名前が探す名前の照合用の名前と等しいシーンだけを候補にする（`＞＞インストール完了` は `＊インストール完了All` を候補にしない。`＞＞挨拶・朝` は `＊挨拶_朝` を候補にする）。
2. The pasta shall `＞＞` の 1・3・4 段目を、今の `＞` と同じ完全一致で探す（`＞＞チェイントーク` は `GLOBAL` の関数を呼ぶ）。
3. When 5 段目で探す名前が別名表の別名と完全に等しいとき, the pasta shall 置き換え先の名前で完全一致を探す（`＞＞会話` は `OnTalk` と等しいシーンと `＊会話` を候補にし、`＊OnTalk朝` を候補にしない）。
4. When 完全一致の候補が複数あるとき, the pasta shall 今の `＞` と同じく、シャッフル＆順次消費で 1 つを選び、`＆重み`・`＆順番` を効かせ、選び方が戻ったときの注意のログも出す。
5. The pasta shall 完全一致の候補の順送りを、同じ名前の前方一致の順送りと別に持つ（`＞＞雑談` を呼んでも、`＞雑談` の次に選ばれるシーンは変わらない）。
6. The pasta shall 完全一致の候補にも、場面の側の条件と `＆優先` の絞り込みを効かせる。
7. If 名前の一致するシーンはあるが、条件を満たす候補が 1 つも無いとき, the pasta shall `＞` の条件漏れと同じく、止まるエラー「条件に合うシーンが無い」として扱う（2 段目で漏れたときは、今の `＞` と同じく 3〜5 段目へ進んでから決める。表記の飛び先は `＞＞名前` の形で示す）。
8. If どの段にも名前の一致するものが無いとき, the pasta shall `＞` の見つからないときと同じく、トークを止めずに失敗表記とログの警告を出す（表記の飛び先は `＞＞名前` の形で示す。モードが完全一致のときの `＞名前` の表記は `＞名前` のまま）。
9. The pasta shall `＞＞` を、シーンの探し方のモードに関係なく、いつも完全一致で探す。

### Requirement 3: シーンの探し方のモードの設定
**Objective:** ゴースト作者として、`pasta.toml` の 1 行で、ゴースト全体のシーン探しを完全一致にしたい。ノベルのように番号で場面を呼ぶゴーストで、`＞` を全部 `＞＞` に書き換えずに済ませるためである。

#### Acceptance Criteria
1. When `pasta.toml` の `[scene]` に `match = "exact"` と書いたとき, the pasta shall そのゴーストのシーンの探し方のモードを完全一致にする。
2. When `[scene]` に `match = "prefix"` と書いたとき、または `match` を書かないとき（`[scene]` が無いとき・見出しだけのときを含む）, the pasta shall モードを今の前方一致にする。
3. If `match` の値が `"prefix"`・`"exact"` 以外の文字列（大文字を混ぜた `"Exact"` を含む）、または文字列でない値だったとき, the pasta shall ゴーストの読み込みのエラーとして、書かれた値と受けられる値と `pasta.toml` の行番号を示して報告する（別名表の誤りと同じ扱い）。
4. The pasta shall `match` の有無と値によって、`[scene.alias]` の読み方を変えない。
5. The pasta shall モードを、読み込みのときに決め、ゴーストを読み直すまで変えない。

### Requirement 4: 完全一致のモードの範囲
**Objective:** ゴースト作者として、`match = "exact"` にしたら、辞書から書いた名前で探す所が全部完全一致になってほしい。ある所だけ前方一致が残って、衝突の総当たりが要るままにならないようにするためである。

#### Acceptance Criteria
1. While モードが完全一致のとき, when `＞名前` の Call を実行したとき, the pasta shall `＞＞名前` と同じく完全一致で探す（Requirement 2 の 1〜8 をそのまま当てる。動的な Call・引数つき・シーンの途中と末尾のすべて）。
2. While モードが完全一致のとき, the pasta shall 外から `＞名前` と同じ探し方で呼ぶ `OnPastaCallFunction` も、完全一致で探す。
3. While モードが完全一致のとき, the pasta shall SHIORI イベントの受け口のすべてで、イベント ID と完全一致するシーンだけを候補にする。受け口は次のとおり: `REG` にハンドラが無いイベントの探し方（シーン関数フォールバック）、`OnBoot`・`OnSysResume` の既定のハンドラ、撫で・つつきの 9 段目（`OnMouseDoubleClick`・`OnMouseMove` など）、`OnChoiceSelectEx` の既定のハンドラが最初に探す `＊OnChoiceSelectEx`、おすすめメニューのイベントの探し方、Lua から呼ぶ `SCENE.co_exec`（受け口と同じ探し方の約束）（`＊OnBoot朝` は `OnBoot` の候補にならない。`OnMouseDoubleClick` の 9 段目は `＊OnMouseDoubleClick頭` を候補にしない）。
4. While モードが完全一致のとき, the pasta shall ランダムトーク（OnTalk）のシーンを `OnTalk` と完全一致するシーン（別名表で置き換わる `＊会話` を含む）だけから選び、時報のシーンを今と同じ順に探す 4 つの名前（`時報HH`・`OnHourHH`・`時報その他`・`OnHourOther`。`HH` は 2 桁の時）のそれぞれと完全一致するシーンだけから選ぶ（`＊OnTalk朝`・`＊時報12朝`・`＊OnHour12朝` は候補にならない）。
5. While モードが完全一致のとき, when 選択肢が選ばれたとき, the pasta shall 選択 ID と完全一致するシーンを、今と同じ順（選択肢を出したグローバルシーンの配下のローカルシーン、次にグローバルシーン）で探す。
6. While モードが完全一致のとき, the pasta shall `＠シーン数（名前）`（`scene_count`）を、`＞名前` に合わせて完全一致の候補の数にする（「`＞名前` が選ぶ候補の数」の約束を保つ）。`＠シーン数完全一致（名前）` は、モードに関係なく完全一致の数のままにする。
7. The pasta shall モードによって、単語 `＠` の探し方を変えない。
8. The pasta shall モードによって、もともと完全一致で探している所（撫で・つつきの近道の 1〜8 段目、`OnPastaScene`、チェイントーク中断、おすすめメニューの項目のシーン）の挙動を変えない。
9. While モードが完全一致のとき, the pasta shall イベントの受け口・選択肢・OnTalk と時報でも、場面の側の条件と `＆優先`・`＆重み`・`＆順番` を今と同じく効かせ、条件漏れと見つからないときの扱いを今の各受け口と同じにする。
10. While モードが完全一致のとき, the pasta shall Lua から呼ぶ前方一致の検索（`SEARCH:search_scene`・`SCENE.search`、Lua から直接呼ぶ `act:call`・`act:find_scene`）も完全一致で探す。`SEARCH:search_scene_exact` などもともと完全一致の検索は、モードに関係なく完全一致のままにする。

### Requirement 5: 既定のモードでのイベントの受け口の英大文字の規則
**Objective:** ゴースト作者として、前方一致のままでも、`OnInstallComplete` が `＊OnInstallCompleteAll` を、`OnMouseClick` が `＊OnMouseClickEx` を拾わないでほしい。名前の続く別のイベントのシーンを書いても、元のイベントの反応が壊れないようにするためである。

#### Acceptance Criteria
1. While モードが前方一致のとき, when SHIORI イベントの受け口（4.3 の受け口（Lua から呼ぶ `SCENE.co_exec` を含む）と、OnTalk・時報の 4 つの名前）が名前でシーンを探すとき, the pasta shall 英大文字の続きのシーンを候補から外す（`OnInstallComplete` で `＊OnInstallCompleteAll` が、`OnMouseClick` で `＊OnMouseClickEx` が、`OnMouseEnter` で `＊OnMouseEnterAll` が、`OnTalk` で `＊OnTalkMorning` が、時報の `OnHour12` で `＊OnHour12Am` が、`OnChoiceSelect` で `＊OnChoiceSelectEx` が、時報の `時報12` で `＊時報12Morning` が外れる）。
2. While モードが前方一致のとき, the pasta shall イベント ID のすぐ後ろが英大文字でない候補は、今までどおり候補に残す（`OnBoot` の `＊OnBoot朝`、`OnTalk` の `＊OnTalk_ギャル`・`＊OnTalk・Morning`、`OnHour12` の `＊OnHour12_朝`、イベント ID と等しい `＊OnInstallComplete` が残る）。
3. The pasta shall 英大文字の続きかどうかを、照合用の名前で、探す名前（イベント ID・時報の `時報HH` などの日本語の名前も同じ）のすぐ後ろの 1 文字が半角の `A`〜`Z` かで決める（全角の英大文字は外さない。`＊OnTalkＭｏｒｎｉｎｇ` は残る）。
4. When 英大文字の規則で外した後に候補が 1 つも残らないとき, the pasta shall その受け口で名前の一致するシーンが無いときと同じ扱いにし、条件漏れ（止まるエラー）にしない（`＊OnInstallCompleteAll` しか無い辞書では、`OnInstallComplete` は今の「シーンが無い」と同じく何も返さない）。
5. The pasta shall 英大文字の規則で外したシーンを、イベントの受け口の順送りのどの回でも選ばない（同じ名前の `＞` の前方一致の呼び出しと交互に起きても、外したシーンがイベントで選ばれることはない）。
6. The pasta shall 英大文字の規則を、辞書から書いた `＞名前`（`＞OnInstallComplete` を含む）・選択 ID での選択肢の飛び先・`OnPastaCallFunction` に当てない（既定のモードの `＞` の挙動は変えない）。
7. The pasta shall 英大文字の続きのシーンそのものを、自分のイベント ID で呼ばれたときには今までどおり見つける（`OnInstallCompleteAll` のイベントは `＊OnInstallCompleteAll` を実行する）。
8. The pasta shall `REG` に登録したハンドラの呼ばれ方を、英大文字の規則で変えない。

### Requirement 6: 辞書の検査
**Objective:** ゴースト作者として、`pasta_check validate` が `＞＞` とモードを pasta.dll と同じに理解してほしい。正しく書いた辞書に注意が出ず、書き間違いには気づけるようにするためである。

#### Acceptance Criteria
1. When 辞書に静的な名前の `＞＞名前` があり、5 段の検索のどこにも完全一致の飛び先が無いとき, the pasta_check validate shall `＞名前` の飛び先が無いときと同じ注意（`call-target-missing`）を、`＞＞名前` の形で出す（`＊名前All` があっても、`＊名前` が無ければ注意を出す）。
2. When 静的な名前の `＞＞名前` の完全一致の飛び先が組み込みの名前や、ローカル・グローバルのシーンにあるとき, the pasta_check validate shall 注意を出さない。
3. While `pasta.toml` のモードが完全一致のとき, the pasta_check validate shall 静的な名前の `＞名前` と選択肢の飛び先も、完全一致で飛び先を探して検査する。
4. The pasta_check validate shall 動的な `＞＞` の Call を、動的な `＞` の Call と同じく、飛び先を検査しなかった Call として数える。
5. If `pasta.toml` の `[scene] match` の値が誤っているとき, the pasta_check validate shall pasta.dll の読み込みのエラーと同じ内容を、誤り（エラー）として報告する。
6. The pasta_check validate shall `＞＞` を構文エラーとして報告しない。
7. The pasta_check validate shall 英大文字の規則でイベントの候補から外れるシーンに、注意を出さない（別のイベントとして書いた `＊OnMouseClickEx` と、変化として書いた `＊OnTalkMorning` を名前から見分けられないため。変化の書き方の直し方はマニュアルとリリースノートで知らせる）。

### Requirement 7: エディタの着色と診断
**Objective:** ゴースト作者として、`＞＞` が、エディタでもマニュアルでも `＞` の Call と同じ色で見えてほしい。書き間違いでないことが見た目で分かるようにするためである。

#### Acceptance Criteria
1. The pasta shall `＞＞名前`（半角の `>>` を含む）を、VS Code 拡張・pasta-recipe・マニュアルのコードの着色で、`＞名前` の Call と同じ種類の色で示す（3 つの着色が食い違わない）。
2. When VS Code 拡張で `＞＞` を含む辞書を開いたとき, the VS Code 拡張 shall 構文の診断を出さず、`＞` と同じ意味の色分けを付ける。
3. When VS Code 拡張がゴースト全体を検査したとき, the VS Code 拡張 shall Requirement 6 と同じ注意と誤りを示す。

### Requirement 8: マニュアル・スキル・破壊的変更の知らせ
**Objective:** ゴースト作者として、`＞＞` とモードの使い方、既定のモードで変わる点を、マニュアルとリリースノートで知りたい。今の辞書のどこが変わるかを、更新の前に確かめるためである。

#### Acceptance Criteria
1. The pasta shall マニュアルの Call とジャンプの章（`grammar/call-jump.md`）に、`＞＞` の書き方と探し方（5 段の検索で比べ方だけが変わること、別名・条件・選び方の扱い、`＞` との違いの例）を載せる。
2. The pasta shall マニュアルの `pasta.toml` の章（`reference/pasta-toml.md`）に、`[scene] match` の値・既定・完全一致になる範囲・誤りの扱いを載せる。
3. The pasta shall マニュアルの SHIORI イベントの章（`lua/shiori-events.md`）の「イベント名で始まる名前のシーンも候補になる」の記述を、英大文字の規則（外れる例と残る例。SSP が `OnChoiceSelectEx` に応答の無いときに送る `OnChoiceSelect` が `＊OnChoiceSelectEx` を拾わなくなることも含む）と、完全一致のモードでの扱いに書き直す。
4. The pasta shall 生成のスキルの references を、書き直したマニュアルの章から作り直す。
5. The pasta shall 英大文字の規則による既定のモードの挙動の変化を、破壊的変更として扱い、次の版のリリースノートの「動きが変わる変更」に載るように記録する（`＊OnTalkMorning` のように英大文字を続けて書いた変化のシーンは、イベントで選ばれなくなること。直し方は `＊OnTalk_Morning` のように英大文字以外で続けるか、`＞＞` やモードを使うこと）。

### Requirement 9: 今の動きを保つ
**Objective:** ゴースト作者として、`＞＞` もモードも使わない辞書の動きが、英大文字の規則のほかは変わらないでほしい。更新しただけで、ほかのトークの選ばれ方が変わると困るためである。

#### Acceptance Criteria
1. While モードが前方一致のとき, the pasta shall `＞名前` の Call の探し方・候補・順送りを今と同じにする。
2. While モードが前方一致のとき, the pasta shall 選択肢の飛び先の探し方を今と同じ前方一致にする。
3. While モードが前方一致のとき, the pasta shall SHIORI イベントの受け口・OnTalk・時報の候補を、英大文字の続きのシーンを外すことのほかは、今と同じにする。
4. The pasta shall `＞＞` とモードの追加によって、5 段の検索の順と、同じ名前の飛び先の勝ち負けを変えない。
5. The pasta shall `＠シーン数（名前）` を、モードが前方一致のときは今と同じ前方一致の数にする（英大文字の規則は `＞` に当てないので、数にも当てない）。

## 要件ディスカッションの結論

2026-12-06 の要件ディスカッションで、開発者が全議題を推奨案で承認した。

1. **英大文字の規則を当てる範囲**: イベントの探し方（`SCENE.co_exec` の道）で探す名前のすべて。4.3 の受け口、OnTalk、時報の 4 つの名前（`時報12` のような日本語の名前も）、Lua から呼ぶ `SCENE.co_exec` に当てる。外すのは半角の `A`〜`Z` だけ。`＞`・選択 ID・`OnPastaCallFunction` には当てない（5.1・5.3・5.6）。
2. **完全一致のモードにそろえる範囲**: 撫で・つつきの 9 段目、`OnPastaCallFunction`、`＠シーン数`、Lua から呼ぶ前方一致の検索（`SEARCH:search_scene`・`SCENE.search`）も、モードに従う。`＠シーン数完全一致` と `search_scene_exact` は、いつも完全一致のまま（4.2・4.3・4.6・4.10）。
3. **英大文字の規則で外れるシーンの検査**: `pasta_check validate` は知らせない。マニュアルとリリースノートで知らせる（6.7・8.3・8.5）。
4. **自明として閉じた点**: 別名の置き換えを先にしてからモードの比べ方で探す（2.3・4.4）。`match` の誤った値は読み込みのエラーで止め、小文字の `"prefix"`・`"exact"` だけを受ける（3.3）。動きが変わる変更は、完了の PR の件名の `!` でリリースノートの「動きが変わる変更」に載せる。版は開発者が決める（8.5）。
