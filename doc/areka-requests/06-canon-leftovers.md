# 依頼 06: 正典の拾い残し

| 項目 | 値 |
| ---- | -- |
| 取り決めの版 | 1 |
| 見る章の節 | [言葉と名前の決まり](https://ekicyou.github.io/pasta/reference/baseware-contract.html#言葉と名前の決まり)・[命令の表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#命令の表)・[フェーズ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#フェーズ)・[版の表と取り決めを変える手順](https://ekicyou.github.io/pasta/reference/baseware-contract.html#版の表と取り決めを変える手順)・[待ちの間のクリックと入力](https://ekicyou.github.io/pasta/reference/baseware-contract.html#待ちの間のクリックと入力)（`OnKeyPress`・右クリックのメニュー）・[ウィンドウモード](https://ekicyou.github.io/pasta/reference/baseware-contract.html#ウィンドウモード)（全画面から窓へ戻るために自分で使うキー）・[イベントの表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#イベントの表)・[SSP と areka への出し分け](https://ekicyou.github.io/pasta/reference/baseware-contract.html#ssp-と-areka-への出し分け)（正典の `\x`・`\![raise]`・`\_q` の意味） |
| 章のファイル | book/src/reference/baseware-contract.md |
| 0.7.0 に要るか | 要る |
| フェーズ | 1（正典） |
| 依頼の種類 | spec への追記: `sakura-raise-directive`・`key-press-event` |
| 追いの元 | — |

この依頼書は取り決めの章の写しである。食い違えば章が正である。

## 出来てほしいこと

### 言葉と名前の決まり・命令の表・フェーズ・版の表と取り決めを変える手順

全文は章を見る。この束は正典のタグとイベントだけに関わり、命令の表の行はない。

### 待ちの間のクリックと入力

- キーが押されると、ベースウェアは正典の `OnKeyPress` を送る。Alt+Enter も自分で切り替えずに送る。
- 右クリックのメニューは差し替えず、ベースウェアのいつものメニュー（終了・ゴーストの切り替え）のままにする。設定や保存の入口は、シェルの絵の当たり判定とキーボードである。

### ウィンドウモード

- ベースウェアが全画面から窓へ戻るために自分で使うキーを持つなら、そのキーは `OnKeyPress` を送る決まり（Alt+Enter を含む）の例外とする。

### イベントの表

取り決めのイベントは、すべて GET で送る。NOTIFY には SHIORI がさくらスクリプトを返せない。

| イベント | 送る時 | Reference | 決まりの節 |
| -------- | ------ | --------- | ---------- |
| 続きの命令に書いた名前 | 押された時・ミリ秒が過ぎた時 | 命令の r0・r1・… を Reference0 から | [続き・進める・既読スキップ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#続き進める既読スキップ) |
| 目印に書いた名前 | 目印の付いた行が選ばれた時 | 目印の r0・r1・… を Reference0 から | [目印とバックログ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#目印とバックログ) |
| 正典の `\![raise,…]` に書いた名前 | 正典のまま | 正典のまま | [出し直し](https://ekicyou.github.io/pasta/reference/baseware-contract.html#出し直し) |
| `OnMouseClick` ほかマウスのイベント | 待っている間を含め、当たり判定の在る絵が押された時 | 正典のまま（Reference3＝スコープの番号・Reference4＝当たり判定の名前）。ウィンドウモードの中は[マウスのイベントの表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#マウスのイベント) | [待ちの間のクリックと入力](https://ekicyou.github.io/pasta/reference/baseware-contract.html#待ちの間のクリックと入力)・[ウィンドウモード](https://ekicyou.github.io/pasta/reference/baseware-contract.html#ウィンドウモード) |
| `OnKeyPress` | キーが押された時（Alt+Enter を含む） | 正典のまま | [待ちの間のクリックと入力](https://ekicyou.github.io/pasta/reference/baseware-contract.html#待ちの間のクリックと入力) |
| `OnClose` | ウィンドウモードの窓の × か Alt+F4 | 正典のまま | [ウィンドウモード](https://ekicyou.github.io/pasta/reference/baseware-contract.html#ウィンドウモード) |

- 続きと目印のイベントは、許可したイベントの一覧に依らず、正典の `\![raise,…]` と同じ道で、書かれた名前のまま送る。
- ベースウェアに固定のイベント名を覚えさせない。`OnPlayNext`・`OnPlayRollback` は、SHIORI が命令の引数で渡すだけの名前である。
- SHIORI は areka の版を正典の `basewareversion`（Reference0＝版・Reference1＝名前）で知り、[版の表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#版の表と取り決めを変える手順)で引く。ベースウェアに新しい口を求めない。

### SSP と areka への出し分け

- 正典の `\x`・`\![raise]`・`\_q` の意味を変えない。

## 追記先ごとの依頼

| areka の spec | 足してほしいこと | 取りやめること |
| ------------- | ---------------- | -------------- |
| `sakura-raise-directive` | 正典の `\![raise,…]` に書いた名前を正典のまま送ること・取り決めのイベントを GET で送ること・続きと目印のイベントの Reference の並びをイベントの表のとおりにすること・固定のイベント名を覚えさせないこと・正典の `basewareversion` で版を知らせること・正典の `\x`・`\![raise]` の意味を変えないこと。続きと目印のイベントを送る道と `\_q` は [依頼 01「再生の制御」](https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/01-playback-control.md) で頼み、マウスのイベントの Reference は [依頼 05「舞台」](https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/05-stage.md) で頼む | — |
| `key-press-event` | キーが押された時に正典の `OnKeyPress` を送ること・Alt+Enter も自分で切り替えずに送ること・全画面から窓へ戻るために自分で使うキーは送る決まりの例外とすること・右クリックのメニューを差し替えずいつものメニューのままにすること | — |

## 返事のお願い

- brief（か追記した spec）の名前と、入った areka の公開した版を、pasta のセッションへ知らせてほしい
