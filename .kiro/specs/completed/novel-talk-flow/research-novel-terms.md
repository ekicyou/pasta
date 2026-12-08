# ノベルゲームのシステム用語の調査

調査日: 2026-12-08
目的: pasta のノベル再生の名付けのために、国産ノベルゲーム（ADV）のシステム機能の呼び名を集める。プレイヤーが画面で見る表記と、エンジンの文書の用語を分けて見る。

## 1. 方法と出典

印の意味:
- 【確認】今回取得した一次資料、または過去ノートの【確認済】項目に書かれていた。
- 【記憶】取得資料で裏が取れず、学習時点の知識で書いた。名付けの根拠にする前に確かめる。
- 【未確認】調べたが分からなかった。

頻度（ほぼ定番／よくある／まれ）について: 市販作の画面を広く数える一次資料は見つからなかった。頻度は、確かめた 4 系統（下の A〜D）で同じ表記が出るかと、【記憶】からの見立てである。数えた値ではない。

プレイヤー向けの表記の出典:
- A. Ren'Py 既定画面の日本語訳（多くの同人・商業作がこのまま使う）: https://raw.githubusercontent.com/renpy/renpy/master/launcher/game/tl/japanese/screens.rpy 、英語原文 https://raw.githubusercontent.com/renpy/renpy/master/gui/game/screens.rpy
- B. ティラノスクリプトの雛形（config.ks と button 画像名）: https://github.com/ShikemokuMK/tyranoscript （data/scenario/config.ks、data/image/button/、data/image/config/）
- C. 吉里吉里 KAG3 の既定メニュー: https://raw.githubusercontent.com/krkrz/kag3/master/data/system/Menus.tjs 、MainWindow.tjs
- D. 市販作の公式マニュアル（Dramatic Create 2 作）: https://dramaticcreate.com/akaaka/playing_manual.html 、https://dramaticcreate.com/benibana/playing_manual.html

エンジンの文書:
- KAG3 タグリファレンス: https://krkrz.github.io/krkr2doc/kag3doc/contents/Tags.html 、未読/既読処理: https://krkrz.github.io/krkr2doc/kag3doc/contents/ReadUnread.html
- ティラノスクリプト タグリファレンス: https://tyrano.jp/tag/
- NScripter（ONScripter 英語 API）: https://kaisernet.org/onscripter/api/NScrAPI.html
- Ren'Py: https://www.renpy.org/doc/html/preferences.html 、screen_actions.html 、keymap.html 、text.html 、history.html 、style_properties.html
- 過去ノート: `.kiro/specs/completed/novel-areka-contract/research-jp-engines.md`（Artemis・Suika2・宴はここから）、research-western-engines.md、research-display-patterns.md

市販作のマニュアルは検索ではほとんど拾えなかった（検索結果は端末やアトリエ系の RPG ばかり）。市販作の表記は D の 2 作と【記憶】に頼っている。

## 2. 概念ごとの表

### 2.1 クリック待ちと、時間で進むオート

| 観点 | 内容 |
|---|---|
| (a) プレイヤー向け | 待ちそのものに名前は出ない。画面には「クリック待ち記号」（▼ や点滅アイコン）が出るだけ【記憶】。オートは「AUTO」「オート」がほぼ定番（A・B・D）【確認】。時間の設定は「オート速度」（B）、「オート待ち時間」（A）【確認】。「自動的に読み進むウェイト：短い〜長い」（C）【確認】。 |
| (b) エンジン | KAG3: `[l]`「行末クリック待ち」、`[p]`「改ページクリック待ち」、`[glyph]` が待ち記号【確認】。ティラノ: `[l]`「クリック待ち」、`[p]`「クリック待ち＋改ページ」【確認】。NScripter: 本文中の `@`（クリック待ち）と `\`（改ページ待ち）【確認】。Suika2: 1 メッセージは必ずクリック待ちで終わる。2 段階の区別が無い【確認・ノート】。Ren'Py: `{w}`（wait）、`{p}`（paragraph）、文の終わり【確認】。オートは KAG3「自動的に読み進む」(`autoMode`)、ティラノ `[autostart]`/`[autoconfig speed=]`（ミリ秒）、NScripter `automode`/`automode_time`、Ren'Py auto-forward（`afm_time`）【確認】。 |
| (c) 英語 | click wait / wait for click, page break wait; auto mode, auto-forward (Ren'Py), auto-advance, auto-play |
| (d) 曖昧さ | 「オート速度」は大きいほど速い。「オート待ち時間」は大きいほど遅い。同じつまみで向きが逆になる。KAG3 には `[autowc]`「自動ウェイト」という別物（句読点の後の間）があり、「自動」が二重に使われる。「改ページ」は NVL の全画面と ADV 窓で見た目が違うが、エンジンは同じ語で呼ぶ。 |

### 2.2 既読と未読

| 観点 | 内容 |
|---|---|
| (a) プレイヤー向け | 「既読」「未読」はほぼ定番。設定に「既読テキストの文字色」（B の雛形）【確認】。既読の文字色を変える作品はよくある【記憶】。Ren'Py の訳は「未読テキスト」【確認】。 |
| (b) エンジン | KAG3: 「一つのラベルから次のラベルや [s] タグまで」が 1 単位【確認】。ティラノ: `[config_record_label color= skip=]`「既読管理の設定」、単位はラベル【確認】。NScripter: `kidokuskip`/`kidokumode`（kidoku＝既読）【確認】。Suika2: コマンド単位【確認・ノート】。Ren'Py: seen / unseen（`renpy.is_seen()`、`seen_label`）【確認・ノート】。 |
| (c) 英語 | read / unread, seen / unseen (Ren'Py) |
| (d) 曖昧さ | 既読の単位がエンジンで違う（ラベル区間・コマンド・行）。KAG3 では途中でやめた区間は未読のまま。プレイヤーは「行」で既読を感じるが、多くのエンジンは区間で数える。 |

### 2.3 スキップの種類と止まる所

| 観点 | 内容 |
|---|---|
| (a) プレイヤー向け | 「SKIP」「スキップ」はほぼ定番（A・B・D）【確認】。既読だけか未読もかの設定は、「スキップモードの既読/全文(未読)切り替え」（D・紅花）、「未読スキップ ON/OFF」（B）、「未読テキスト」の入切（A）【確認】。「既読スキップ」「全スキップ」「強制スキップ」の表記はよくある【記憶】。Artemis は既読スキップと強制スキップを組み込み【確認・ノート】。キー押しっぱなしは「押している間早送り」（D・Ctrl）【確認】。 |
| (b) エンジン | KAG3 メニュー「次の選択肢/未読まで進む」（既読記録が無効なら「次の選択肢まで進む」）【確認】。KAG3 内部の skipMode は 1＝クリック待ち記号まで、2＝改ページ待ち記号まで、3＝次の停止まで、4＝早送り（キーを押している間だけ）【確認・ソース】。ティラノ `[skipstart]`「スキップモードを開始」「テキストが一瞬で表示」、`[skipstop]`/`[cancelskip]`、`config_record_label skip=false` で未読に来ると止まる【確認】。NScripter `skip` は「skip to next choice」、`kidokumode 1` で未読で止まる【確認】。Ren'Py: Ctrl 押下中＝skip、Tab＝toggle_skip、`>`＝fast_skip（次の選択肢まで）、設定 skip「seen / all」、after choices「skip / stop」【確認】。 |
| (c) 英語 | skip (read only) / skip unread (skip all), fast-forward (hold Ctrl), skip to next choice, "skip after choices" |
| (d) 曖昧さ | 「スキップ」が 3 つを指す: ① 既読を高速で流すモード、② 次の選択肢・章まで飛ぶ（D「次の章、選択肢までジャンプ」、NScripter）、③ 表示中の文を一気に出す（2.4 の KAG3「クリックスキップ」）。「未読スキップ」は「未読も飛ばす」の意味（B の ON＝未読も飛ぶ）だが、「未読だけ飛ばす」とも読める。「早送り」は Ctrl 押しっぱなし（C・D）にも、巻き戻しの逆（ロールフォワード）にも使われる（Switch 作の ZL/ZR「巻き戻し・早送り」、二次情報）。止まる所: 選択肢（ほぼ全部）、未読（既読のみの設定のとき）、クリック（KAG3 `canCancelSkipByClick`、D は B ボタン・右クリックで解除）。Ren'Py は選択肢の後も続けるかを設定にしている。 |

### 2.4 表示途中のクリックで残りを一気に出す

| 観点 | 内容 |
|---|---|
| (a) プレイヤー向け | 専用の表記はほぼ出ない。クリックの基本動作として説明なしで働く【記憶】。設定に出るなら「文字速度」の側（KAG3 メニュー「ページ末まで一気に」）【確認】。 |
| (b) エンジン | KAG3 `[clickskip]`「クリックスキップの設定」。説明は「メッセージ表示途中で画面をクリックすることにより」「クリック待ちまで一気に文章を表示する機能」【確認】。NScripter `clickskippage`（クリックで次の改ページ待ちまで一気に）【確認】。ティラノ `[message_config ch_speed_in_click=]`「文字表示の途中でクリックされたあとの文字表示速度」【確認】。Ren'Py スタイル `slow_abortable`「the rest of the slow text will be displayed instantly」【確認】。 |
| (c) 英語 | (slow text) abort, complete the line, instant display on click。定まった語は無い |
| (d) 曖昧さ | KAG3 はこれも「スキップ」と呼ぶ（内部 skipMode 1/2）。「瞬間表示」は 2.5 の `[nowait]` の語でもある。名付けで「スキップ」「瞬間表示」を使うと他の機能とぶつかる。 |

### 2.5 クリックを待たずに次へ進む文

| 観点 | 内容 |
|---|---|
| (a) プレイヤー向け | 表記なし（作者側の機能）。 |
| (b) エンジン | KAG3・ティラノでは「`[l]` を書かない」だけで次が続く【確認】。NScripter は本文の `_` 接頭辞で直後の待ちを無視【確認】。Ren'Py `{nw}`「automatically dismiss itself once the end of line has been displayed」【確認】。Suika2 には無い（必ずクリック待ち）【確認・ノート】。 |
| (c) 英語 | no-wait (Ren'Py `{nw}`), auto-dismiss |
| (d) 曖昧さ | 「nowait」が衝突する。KAG3 `[nowait]` は「文字表示ノーウェイト」、ティラノ `[nowait]` は「テキスト瞬間表示モード」で、どちらも文字の表示間隔を 0 にする意味【確認】。Ren'Py `{nw}` はクリック待ちをしない意味。KAG3 メニューの文字速度にも「ノーウェイト」という値がある。「ノーウェイト」「非同期」を名前に使うと読み手で意味が割れる。 |

### 2.6 保存と再開に使う台本の位置

| 観点 | 内容 |
|---|---|
| (a) プレイヤー向け | 位置そのものは見せない。セーブ画面には章名・日時・台詞の一部・サムネイルが出る【記憶】。Suika2 `@chapter` は章名をセーブ項目に出す【確認・ノート】。「セーブポイント」は RPG の語で、ノベルは「どこでもセーブ」が普通【記憶】。 |
| (b) エンジン | KAG3: 「セーブ可能ラベル」（`*label|題名`）。最後に通過したラベルから再実行【確認】。NScripter: 表示する文の先頭ごと（`savepoint`、`saveon`/`saveoff`）【確認】。ティラノ: タグ番号＋状態のスナップショット（`[savesnap]`）【確認】。Suika2: ファイル名＋コマンド番号【確認】。Ren'Py: 文（statement）の先頭。対話する文の頭で状態を控える【確認・ノート】。 |
| (c) 英語 | save point, checkpoint, statement, label |
| (d) 曖昧さ | 「チェックポイント」はティラノでは巻き戻し点（`[checkpoint]`/`[rollback]`）の名で、セーブの位置ではない【確認】。行番号で位置を持つエンジン（ティラノのタグ番号、Suika2 のコマンド番号）は台本を直すとずれる。名前（ラベル）で持つ KAG3 はずれにくい。行の数え方（1 始まりか、空行を数えるか）は文書に書かれていない【未確認】。 |

### 2.7 セーブ・ロード・クイック・オートセーブ

| 観点 | 内容 |
|---|---|
| (a) プレイヤー向け | 「セーブ」「ロード」はほぼ定番（A・B・D）【確認】。「Q.SAVE」「Q.LOAD」（D・B の画像名 qsave/qload）、「Q.セーブ」「Q.ロード」（A）【確認】。「クイックセーブ」「オートセーブ」（A のページ名）【確認】。「保存」「読込」はノベルではまれ【記憶】。KAG3 は「栞をはさむ」「栞をたどる」【確認】（古い作品の語）。 |
| (b) エンジン | KAG3 `[save]`「栞の保存」、`[load]`「栞の読み込み」、`[tempsave]`【確認】。ティラノ `[showsave]`/`[showload]`/`[autosave]`/`[autoload]`、button の role `quicksave`/`quickload`【確認】。NScripter `savegame`/`loadgame`【確認】。Ren'Py `QuickSave()`/`QuickLoad()`/`FileSave()`【確認】。 |
| (c) 英語 | save / load, quick save / quick load, auto save, save slot |
| (d) 曖昧さ | 「オート」単独はオートモードの意味。オートセーブと略しては呼ばない。D はバックログの「Q.LOAD」を「選択中のシーンから再開」の意味で使っており、クイックロードとは別物【確認】。 |

### 2.8 物語の途中で設定画面を開いて戻る

| 観点 | 内容 |
|---|---|
| (a) プレイヤー向け | 「CONFIG」「コンフィグ」がよくある（D・B）【確認】。Ren'Py の訳は「設定」（クイックメニュー）と「環境設定」（画面名）【確認】。KAG3 は窓のメニューバー「システム」【確認】。戻るボタンは「戻る」（A の Return）、「Back」（B の雛形）【確認】。「ゲームに戻る」はまれ【記憶】。 |
| (b) エンジン | ティラノ `[sleepgame]`「ゲームの状態を保存した上で、他のシナリオにジャンプ」、`[awakegame]` で復帰【確認】。Ren'Py `ShowMenu()` でゲームメニューに入り `Return()` で戻る【確認】。NScripter `rmenu`/`systemcall`（右クリックメニュー）【確認】。KAG3 は標準に設定画面が無く作者が組む【記憶・ノート】。 |
| (c) 英語 | preferences (Ren'Py), config, options, settings; game menu, system menu; return |
| (d) 曖昧さ | 「戻る」が 3 つにまたがる: 設定画面を閉じる（A の Return＝戻る）、前の文へ巻き戻す（KAG3「前に戻る」）、タイトルへ戻る。Ren'Py は英語で Back（巻き戻し）と Return（閉じる）を分け、日本語訳は「ロールバック」と「戻る」で分けている【確認】。 |

### 2.9 バックログと、ログから前の行へ戻る

| 観点 | 内容 |
|---|---|
| (a) プレイヤー向け | 「バックログ」（D・ティラノ）、ボタンは「LOG」（D・B の画像名 log）がほぼ定番【確認】。Ren'Py の訳は「ヒストリー」【確認】。「履歴」もある【記憶】。ログの行から戻るのは D「選択中のシーンから再開」【確認】。巻き戻しは Ren'Py「ロールバック」（クイックメニューの Back）、Switch 作の「巻き戻し」（二次情報）。「ログジャンプ」はよくある呼び名【記憶】。 |
| (b) エンジン | KAG3 `[history]`「メッセージ履歴の設定」、`[showhistory]`「メッセージ履歴の表示」、`[goback]`「前に戻る」、`[record]`「通過記録」【確認】。ティラノ `[showlog]`「バックログの表示」、`[nolog]`、`[pushlog]`、巻き戻しは名前付きの `[checkpoint]`/`[rollback]`【確認】。NScripter `lookback`（英語版は Log Mode）、`maxkaisoupage`【確認】。Ren'Py history（`_history_list`）、rollback、`RollbackToIdentifier()` でログの行へ戻る【確認】。 |
| (c) 英語 | backlog, history (Ren'Py), log, log mode; rollback, rewind, jump from backlog |
| (d) 曖昧さ | 「回想」がぶつかる。NScripter の `maxkaisoupage` の kaisou は回想で、バックログを指す（ローマ字からの推定）。一方、市販作の「回想モード」はクリア後にシーンを見返す機能（ティラノ雛形の recollection/replay、Ren'Py「リプレイ終了」）【確認】。「ロールバック」は Ren'Py では 1 文ずつ戻る操作、ティラノでは名前付きの点へ戻るタグ。 |

### 2.10 消した文を出し直す

| 観点 | 内容 |
|---|---|
| (a) プレイヤー向け | 消す側に名前がある: 「テキストボックスOFF」（D）、「メッセージを消す」（KAG3）、ティラノ role `window`「メッセージウィンドウの非表示」【確認】。「ウィンドウ消去」もよくある【記憶】。出し直す側には名前が無い。クリックや右クリックで戻る。 |
| (b) エンジン | KAG3 `[hidemessage]`「メッセージを消す」。ティラノ `[hidemessage]`「テキストは消去されません」。クリックで戻る【確認】。Ren'Py `HideInterface()`「until the player clicks」、キーは h と中ボタン【確認】。ロード後の再表示は方式による: NScripter は文の頭から表示し直す、KAG3 は栞に文字を入れないのでラベル直後に `[cm]` する決まり【確認・ノート】。 |
| (c) 英語 | hide window / hide interface, show again; redisplay, restore |
| (d) 曖昧さ | 「隠す」（文字は残る）と「消去」（`[cm]`/`[er]` で文字を消す）は別物。プレイヤー向けの「ウィンドウ消去」は前者なのに「消去」と言う。出し直しにはエンジンでも定まった語が無い。 |

### 2.11 その他のよく出る語（短く）

| プレイヤー向け | 出典・メモ |
|---|---|
| 文字速度／テキスト速度／文字表示速度 | B「テキスト速度」、A「文字表示速度」、KAG3「表示速度」【確認】 |
| 一度読んだところは（既読の文字速度を別に設定） | KAG3 メニュー【確認】 |
| ボイス再生／ボイスリピート | D「表示されているボイスをもう一度再生」、バックログのスピーカー印【確認】。「ボイスリピート」の語は【記憶】 |
| ボイス終了を待つ（オート時） | Ren'Py `wait_voice`、ティラノ `[voconfig waittime=]`【確認】 |
| 回想モード／シーン回想／リプレイ | B の recollection、A「リプレイ終了」【確認】 |
| CGモード／CG鑑賞／ギャラリー | B のタイトル画像 button_cg【確認】 |
| 音量（BGM・効果音・ボイス・全てミュート） | A【確認】 |
| フルスクリーン／ウィンドウ | A・KAG3【確認】 |
| タイトルへ戻る | ティラノ role `title`【確認】 |
| 選択肢後もスキップ | A「選択肢後」【確認】 |
| オート中・スキップ中の印 | ティラノ `[glyph_auto]`/`[glyph_skip]`、A「スキップ中」【確認】 |

## 3. 名付けに効く所見

- プレイヤーにほぼ共通の語: 「オート」「スキップ」「セーブ」「ロード」「既読」「未読」「バックログ」（ボタンは LOG）。この 7 語は説明なしで通じる。
- 「スキップ」は 3 つの機能にまたがる: 既読の高速送り、次の選択肢・章へ飛ぶ、表示途中の文を一気に出す（KAG3 の「クリックスキップ」）。表示途中の一気表示に「スキップ」を使うと、プレイヤーには高速送りに聞こえる。
- 「nowait／ノーウェイト」はエンジン間で衝突する。KAG3・ティラノでは文字の表示間隔 0（瞬間表示）、Ren'Py `{nw}` ではクリック待ちをしない。「クリックを待たずに続く文」をこの語で呼ぶと、KAG 系の作者は瞬間表示と読む。
- クリック待ちの 2 段（行末 `[l]` と改ページ `[p]`）は国産エンジンの共通語。Suika2 だけは 1 段。プレイヤー向けには待ちに名前が無く、記号だけが見える。
- 「未読スキップ」は向きが曖昧（「未読も飛ばす」か「未読を飛ばす」か）。設定項目なら「未読も飛ばす」「既読のみ／全部」のように対象を言い切る形が誤読されにくい。
- 「早送り」は Ctrl 押しっぱなしの意味（KAG3 内部、D の操作表）と、巻き戻しの逆（ロールフォワード）の意味がある。
- 「戻る」は設定画面を閉じる・前の文へ巻き戻す（KAG3「前に戻る」）・タイトルへ戻るの 3 つにまたがる。Ren'Py は英語の Back と Return を、日本語で「ロールバック」と「戻る」に分けている。
- 「回想」は NScripter ではバックログ（`maxkaisoupage`、推定）、市販作では回想モード（シーンの見返し）。バックログの意味で使うのは避ける。
- 「チェックポイント」はティラノでは巻き戻し点の名。セーブ位置の名に使うとぶつかる。セーブの位置はエンジンごとにラベル・文頭・タグ番号・コマンド番号と割れており、共通のプレイヤー向けの語は無い。
- オートの時間設定は「オート速度」（速いほど大）と「オート待ち時間」（長いほど大）で向きが逆。名前を決めるときは値の向きも一緒に決める。

## 4. 確かめられなかったこと

- 市販作の画面表記の出現頻度（数えた資料が無い）。「既読スキップ」「全スキップ」「強制スキップ」「ウィンドウ消去」「ボイスリピート」「ログジャンプ」「ゲームに戻る」の語は【記憶】。
- NScripter の日本語の既定右クリックメニューの表記（英語 API しか取れなかった）。`kaisou`＝回想はローマ字からの推定。
- Artemis・宴・Suika2 のプレイヤー向けの設定項目名（Artemis は過去ノートの「既読スキップ」「強制スキップ」のみ）。
- 行の数え方（1 始まりか、空行を数えるか）を明記したエンジン文書。
- Switch 作の「巻き戻し・早送り」（ZL/ZR）は検索結果の要約からで、原ページは読んでいない。
