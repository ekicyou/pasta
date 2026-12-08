# 依頼 03: 目印とバックログ

| 項目 | 値 |
| ---- | -- |
| 取り決めの版 | 1 |
| 見る章の節 | [言葉と名前の決まり](https://ekicyou.github.io/pasta/reference/baseware-contract.html#言葉と名前の決まり)・[命令の表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#命令の表)・[フェーズ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#フェーズ)・[版の表と取り決めを変える手順](https://ekicyou.github.io/pasta/reference/baseware-contract.html#版の表と取り決めを変える手順)・[目印とバックログ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#目印とバックログ)・[さくらスクリプト 1 本の形](https://ekicyou.github.io/pasta/reference/baseware-contract.html#さくらスクリプト-1-本の形)（貯めない 1 本・字の無い 1 本）・[出し直し](https://ekicyou.github.io/pasta/reference/baseware-contract.html#出し直し)（その 1 本は貯めず）・[イベントの表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#イベントの表)・[ウィンドウモード](https://ekicyou.github.io/pasta/reference/baseware-contract.html#ウィンドウモード)（窓を閉じる時のバックログの目印） |
| 章のファイル | book/src/reference/baseware-contract.md |
| 0.7.0 に要るか | 要る |
| フェーズ | 3 の前半 |
| 依頼の種類 | 新しい brief |
| 追いの元 | — |

この依頼書は取り決めの章の写しである。食い違えば章が正である。

## 出来てほしいこと

### 言葉と名前の決まり・命令の表・フェーズ・版の表と取り決めを変える手順

全文は章を見る。この束に関わる命令の表の行は次のとおりである。

| 用途 | 形 | フェーズ | 決まりの節 |
| ---- | -- | -------- | ---------- |
| 目印 | `\![play,mark,イベント名,r0,r1,…]` | 3 の前半（SSP は 2） | [目印とバックログ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#目印とバックログ) |
| 出し直しの印 | `\![play,again]` | 3 の前半 | [出し直し](https://ekicyou.github.io/pasta/reference/baseware-contract.html#出し直し) |
| バックログを空にする | `\![play,clearlog]` | 3 の前半 | [目印とバックログ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#目印とバックログ) |
| 目印を全部外す | `\![play,unmark]` | 3 の前半 | [目印とバックログ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#目印とバックログ) |
| ウィンドウモードへ入る・出る | `\![play,stage,1,幅,高さ]`・`\![play,stage,1]`・`\![play,stage,0]` | 3 の前半 | [ウィンドウモード](https://ekicyou.github.io/pasta/reference/baseware-contract.html#ウィンドウモード) |

### 目印とバックログ

バックログ:

- バックログはベースウェアの機能である。どの SHIORI のゴーストでも、さくらスクリプトを再生すれば行が貯まる。
- 字の無い 1 本は、バックログに行を作らない。字の無い 1 本に付いた目印は、選べる行を持たない。
- 正典の `\__v[disable]` の区間は、バックログに貯めない。
- 選択肢の在る 1 本も、ほかの 1 本と同じに、出した字で 1 項目とする。項目の中は改行で何行にもなってよい。選んだ答えを別の項目にしない。

目印（`\![play,mark,イベント名,r0,r1,…]`）:

- 目印を含む 1 本を再生すると、ベースウェアはその 1 本が作るバックログの行に目印を付ける。
- 遊ぶ人が目印の付いた行を選ぶと、ベースウェアはその行を含めて後ろの行を捨て、目印に書いたイベントを GET で送る。Reference の並びは[イベントの表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#イベントの表)にある。
- 遊ぶ人が目印の無い行を選んでも、ベースウェアは何もしない。
- 目印と続きの命令に書く Reference の値は英数字だけとする。中身は SHIORI だけが読む。

空にする命令と外す命令:

- `\![play,clearlog]` を受けると、ベースウェアはバックログの行を全部消す。
- `\![play,unmark]` を受けると、ベースウェアはバックログの行を残したまま、全部の目印を外す。
- 「目印の在る行は必ず戻れる」は SHIORI が保つ決まりである。読込で控えを捨てた時など、戻れなくなった時は、SHIORI が `\![play,clearlog]` か `\![play,unmark]` を打つ。

### さくらスクリプト 1 本の形

| 形 | 中身 | 作例 |
| -- | ---- | ---- |
| 字の無い 1 本 | 命令だけで、字を持たない | `\![play,cast,set,0,さくら,,master,0]\![play,next,0,OnPlayNext,13]` |
| 貯めない 1 本 | 正典の `\__v[disable]` の区間を持つ | `\0\__v[disable]\s[0]……\__v` |

### 出し直し

- その 1 本は貯めず、字を一度に出し、正典の待ち（`\w`・`\_w`）を飛ばす。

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

### ウィンドウモード

- `\![play,stage,0]` を受けると、ベースウェアは窓を閉じ、隠す前の位置と絵でシェルとバルーンを戻す。残る命令の値・走っている転換とパラレル・バックログの目印は、[残る命令の表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#残る命令の表)の「ウィンドウモードを出る時」の列のとおりにする。

## 追記先ごとの依頼

| areka の spec | 足してほしいこと | 取りやめること |
| ------------- | ---------------- | -------------- |
| （新しい brief） | 目印とバックログ（バックログに貯める行・目印・目印の行を選んだ時のイベント・`\![play,clearlog]`・`\![play,unmark]`・貯めない区間・出し直しの 1 本を貯めない・ウィンドウモードを出る時に目印を全部外す） | — |

## 返事のお願い

- brief（か追記した spec）の名前と、入った areka の公開した版を、pasta のセッションへ知らせてほしい
