# 依頼 01: 再生の制御

| 項目 | 値 |
| ---- | -- |
| 取り決めの版 | 1 |
| 見る章の節 | [言葉と名前の決まり](https://ekicyou.github.io/pasta/reference/baseware-contract.html#言葉と名前の決まり)・[命令の表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#命令の表)・[フェーズ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#フェーズ)・[版の表と取り決めを変える手順](https://ekicyou.github.io/pasta/reference/baseware-contract.html#版の表と取り決めを変える手順)・[さくらスクリプト 1 本の形](https://ekicyou.github.io/pasta/reference/baseware-contract.html#さくらスクリプト-1-本の形)・[続き・進める・既読スキップ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#続き進める既読スキップ)・[出し直し](https://ekicyou.github.io/pasta/reference/baseware-contract.html#出し直し)・[待ちの間のクリックと入力](https://ekicyou.github.io/pasta/reference/baseware-contract.html#待ちの間のクリックと入力)（待っている 1 本の置き換え・箱が押された時・どこを押したら進めるか）・[残る命令の表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#残る命令の表)・[イベントの表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#イベントの表)・[SSP と areka への出し分け](https://ekicyou.github.io/pasta/reference/baseware-contract.html#ssp-と-areka-への出し分け)・[配布の形と利用者の設定](https://ekicyou.github.io/pasta/reference/baseware-contract.html#配布の形と利用者の設定)（文字の速さ） |
| 章のファイル | book/src/reference/baseware-contract.md |
| 0.7.0 に要るか | 要る |
| フェーズ | 3 の前半 |
| 依頼の種類 | spec への追記: `talk-fast-forward`・`sakura-time-directives`・`sakura-raise-directive` |
| 追いの元 | — |

この依頼書は取り決めの章の写しである。食い違えば章が正である。

areka は、この束を再生の制御の束として切り直してよい。

## 出来てほしいこと

### 言葉と名前の決まり・命令の表・フェーズ・版の表と取り決めを変える手順

全文は章を見る。この束に関わる命令の表の行は次のとおりである。

| 用途 | 形 | フェーズ | 決まりの節 |
| ---- | -- | -------- | ---------- |
| 目印 | `\![play,mark,イベント名,r0,r1,…]` | 3 の前半（SSP は 2） | [目印とバックログ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#目印とバックログ) |
| 出し直しの印 | `\![play,again]` | 3 の前半 | [出し直し](https://ekicyou.github.io/pasta/reference/baseware-contract.html#出し直し) |
| 続きの在る 1 本 | `\![play,next,ミリ秒,イベント名,r0,r1,…]` | 3 の前半 | [続き・進める・既読スキップ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#続き進める既読スキップ) |
| 進める命令 | `\![play,fastforward]` | 3 の前半 | [続き・進める・既読スキップ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#続き進める既読スキップ) |
| 既読スキップモードの入切 | `\![play,fastmode,1]`・`\![play,fastmode,0]` | 3 の前半 | [続き・進める・既読スキップ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#続き進める既読スキップ) |

### さくらスクリプト 1 本の形

1 本の中の並び順は次のとおりである。

```text
出し直しの印 → 目印 → ウィンドウモードの命令 → 並び → アクターごとの状態 → 話者の名前 → 字 → 続きの命令
```

置き場の決まり:

- 出し直しの印は、1 本の先頭（最初の字と待ちより前）にだけ置ける。先頭に無い出し直しの印を、ベースウェアは効かせずに記録する。
- 続きの命令は、1 本の末尾に置く。選択肢の在る 1 本には置かない。
- 待ちを挟まずに続く命令は同じ時刻の命令である。ベースウェアはそれを全部当ててから最初の絵を出し、作りかけの絵を見せない。
- `\![play,fastmode,0]` は、その 1 本の最初の字より前に置く。後ろに置くと、前の字は一度に出る。

| 形 | 中身 | 作例 |
| -- | ---- | ---- |
| ふつうの 1 本 | 字と、末尾の続きの命令 | `\0\s[0]こんにちは。\![play,next,0,OnPlayNext,12]` |
| 選択肢の 1 本 | 字と選択肢。続きの命令を持たない | `\0\s[0]どうする？\n\q[進む,OnChoiceGo]` |
| 字の無い 1 本 | 命令だけで、字を持たない | `\![play,cast,set,0,さくら,,master,0]\![play,next,0,OnPlayNext,13]` |
| `\![raise,…]` で終わる 1 本 | 続きの命令を持たず、正典の `\![raise,…]` だけで終わる | `\0\s[0]では、また。\![raise,OnPlayNext,14]` |
| 貯めない 1 本 | 正典の `\__v[disable]` の区間を持つ | `\0\__v[disable]\s[0]……\__v` |

次は areka に返す 1 本の作例で、`OnPlayRollback`・`OnPlayNext`・`12` は SHIORI が選んだ値である。

```text
\![play,mark,OnPlayRollback,12]\![play,cast,set,0,さくら,,master,0]\0\s[0]こんにちは。\![play,next,0,OnPlayNext,12]
```

### 続き・進める・既読スキップ

続きの命令（`\![play,next,ミリ秒,イベント名,r0,r1,…]`）:

- ベースウェアは続きの命令に着くと、そこで再生を止め、押されるのを待つ。
- 待っている間に押されるか、ミリ秒が過ぎると、ベースウェアは命令に書いたイベントを GET で送る。Reference の並びは[イベントの表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#イベントの表)にある。
- ミリ秒が 0 以下か読めなければ、時間では進めず、押されるのを待つ。
- イベントを送ってから返事の 1 本が届くまで、話は続いている。ベースウェアはバルーンを消さず、字を残し、Status の talking を立てたままにする。
- 続きの 1 本が届くと、ベースウェアは前の字を消し、空の箱を出したまま、届いた 1 本を再生する。
- 返事の 1 本が返らなければ、ベースウェアはそこで話を終える。

進める命令（`\![play,fastforward]`）:

- 進める命令を持つ 1 本がパラレルで届くと、ベースウェアは今の行を替えずに、今の行を進める。字の途中なら残りを一度に出し、待っていれば解く。
- 進める命令は中身を見ない。音だけ鳴らさない、のような特別扱いを作らない。

既読スキップモード（`\![play,fastmode,1]`・`\![play,fastmode,0]`）:

- 既読スキップモードが入っている間、ベースウェアは届いた 1 本を次々に進め、選択肢では止まる。
- 既読スキップモードが入っている間、主の 1 本の中のパラレルの区間も、待ちを飛ばして一度に配る。先頭に `\![parallel]` の在る 1 本は速く進めない。

進める命令と既読スキップモードは、字・待ち・絵と窓の値の変化に効く。音（鳴っている音と、音量の変化）は時間で進む。

SHIORI が覚える物:

- 既読スキップモードの入切と、クリック待ちモードがオートの時の時間は SHIORI が覚え、毎回命令で伝える。ベースウェアは受けた入切を当てるだけで、設定としてしまわない。
- 既読スキップモードの効く範囲と既定と、ベースウェアが既読スキップモードを切る時は、[残る命令の表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#残る命令の表)の `play,fastmode` の行にある。遊ぶ人の中断では切らない。

### 出し直し

出し直しの印（`\![play,again]`）を先頭に持つ 1 本を受けると、ベースウェアは次のように動く。

- 鳴っている途中の単発の音と声を止める。曲・環境の音（ループの音）は止めない。
- [残る命令の表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#残る命令の表)の「出し直しで」の列のとおりに値を戻してから、続く命令を当てる。走っているパラレルと転換、ウィンドウモードの状態をどうするかも、その列にある。
- その 1 本は貯めず、字を一度に出し、正典の待ち（`\w`・`\_w`）を飛ばす。

既定:

- 出し直しで戻す表情と着せ替えの既定は、ウィンドウモードの有無に依らず、そのアクターのシェルの既定（`*.seriko.defaultsurface` と、`default,1` の着せ替え）である。借りたシェルのアクターでは、そのシェルの既定である。
- 出し直しの 1 本で、SHIORI はアクターの状態を全部書く。

1 本目は字も続きの命令も持たず、末尾で正典の `\![raise,…]` を打つ。2 本目は選ばれた行をふつうに再生する。

```text
1 本目: \![play,again]\![play,cast,set,0,さくら,,master,0]\0\s[5]\![play,pos,200,300]\![raise,OnPlayNext,12]
2 本目: \![play,mark,OnPlayRollback,12]\0\s[5]ここから読み直す。\![play,next,0,OnPlayNext,13]
```

### 待ちの間のクリックと入力

- 待っている 1 本の間に SHIORI がほかの 1 本を返すと、ベースウェアは待っている 1 本を返した 1 本で置き換え、残っていた `\![raise,…]` と続きの命令を実行しない。
- 舞台の台詞の箱やシェルの中の箱が押されると、ベースウェアは今のまま `OnMouseClick` を SHIORI へ送る。選択肢とアンカーの行は除く。
- どこを押したら進めるかは、シェルの当たり判定と SHIORI の返事で決める。ベースウェアは決めない。

### 残る命令の表

残る命令が今と同じ値でもう一度届いても、ベースウェアは何もしない。「無い」は引数なしで打ち、サーフェスの「無い」は正典の `\s[-1]` である。

| 命令 | 効く範囲 | 既定（「無い」） | 出し直しで | ウィンドウモードを出る時 |
| ---- | -------- | ---------------- | ---------- | ------------------------ |
| 正典の `\s[ID]`・着せ替え | 窓に残る | シェルの既定 | 既定へ | 隠す前の絵へ |
| `play,again` | その 1 本 | — | — | — |
| `play,mark` | その 1 本 | — | — | バックログの目印を全部外す |
| `play,next` | その 1 本 | — | — | — |
| `play,fastforward` | その 1 本 | — | — | — |
| `play,fastmode` | 窓に残る（ゴーストを降ろす時・SHIORI だけを読み直す時も 0 へ） | 0 | 戻さない | 0 へ |
| `play,clearlog`・`play,unmark` | その 1 本 | — | — | — |
| `play,speaker` | その 1 本 | set で渡したアクター名 | 既定へ | — |
| `play,stage` | 窓に残る | 0 | 戻さない | — |
| `play,fullscreen` | 窓に残る | 0 | 戻さない | 0 へ |
| `play,cast` | 窓に残る | 空 | 戻さない | 空へ |
| `play,pos` | 窓に残る | 舞台の原点 0,0 | 既定へ | 既定へ |
| `play,zorder` | 窓に残る | 0 | 既定へ | 既定へ |
| `play,scale` | 窓に残る | 100 | 既定へ | 既定へ |
| `play,alpha` | 窓に残る | 100 | 既定へ | 既定へ |
| `play,crop` | 窓に残る | 切り抜かない | 既定へ | 既定へ |
| `play,textbox` | 窓に残る | 0 | 既定へ | 既定へ |
| `play,trans`（どの種類も） | その区間（転換のまとめ） | — | 終わりの値へ | 終わりの値へ |
| `parallel`（1 本まるごと）・`parallel,1`〜`0` | その 1 本・その区間 | — | 止める | 止める |
| `play,sound,fade` | その音（時間で進む。進める命令で飛ばない） | — | 終わりの値へ（`stop` 付きなら止める） | 続く |
| 正典の `\__v[disable]` | その区間 | — | — | — |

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

| 取り決めの命令（areka へ） | SSP へ |
| -------------------------- | ------ |
| 続きの命令 `\![play,next,0,イベント名,r0,…]` | `\x\![raise,イベント名,r0,…]` |
| 続きの命令 `\![play,next,ミリ秒,イベント名,r0,…]` | `\![timerraise,ミリ秒,1,イベント名,r0,…]\x\![timerraise,0,1,イベント名]\![raise,イベント名,r0,…]`（どちらの道でも同じ Reference が載る） |
| 既読スキップモード `\![play,fastmode,1]`・`0` | `\_q` を付け、`\x` と瞬間の命令と自動の待ち（句読点の後の待ち）を出さない |
| 進める命令 `\![parallel]\![play,fastforward]` | SHIORI がクリックを受けて次の 1 本を返す |
| 曲のフェード `\![play,sound,fade,名前,ミリ秒,音量]`・`…,stop]` | 正典の `\![sound,option,名前,--volume=音量]`（`stop` 付きなら `\![sound,stop,名前]`）を瞬時に出す |
| ウィンドウモードの外の位置・大きさ・透明度・重ね順 | areka へも SSP へも正典の `\![move,…]`・`\![set,scaling,…]`・`\![set,alpha,…]`・`\![reset,zorder]`＋`\![set,zorder,…]` |
| 目印・話者の名前 | 決めていない。決め方は[フェーズ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#フェーズ)にある |
| ほかの `play` の命令と `\![parallel…]` | 出さない |

- 正典の `\x`・`\![raise]`・`\_q` の意味を変えない。
- ベースウェアが areka でなければ、SHIORI は `play` の命令と `\![parallel…]` を出さない。
- ウィンドウモードの外では仮想座標系を使わず、正典のタグの引数は正典の意味のままである。

正典の `\![set,zorder,…]` はスコープの並べ順の指定で、左ほど手前である。既に組に入ったスコープを含むとタグ全体が採られないので、SHIORI は並べ替えのたびに先に `\![reset,zorder]` を打つ。数の重ね順から並べ順への直し方は SHIORI の側に置く。例を示す。

```text
\![reset,zorder]\![set,zorder,2,0,1]
```

### 配布の形と利用者の設定

- 文字の速さは、SHIORI が正典の `\![set,balloonwait,倍率]` で表す。新しい命令は作らない。

## 追記先ごとの依頼

| areka の spec | 足してほしいこと | 取りやめること |
| ------------- | ---------------- | -------------- |
| `talk-fast-forward` | 1 本の形（1 本の中の並び順のとおりに読むこと・出し直しの印 `again` を 1 本の先頭（最初の字と待ちより前）でだけ効かせ、先頭に無ければ効かせずに記録すること・続きの命令を 1 本の末尾で受け、選択肢の在る 1 本には置かない形で読むこと・待ちを挟まずに続く同じ時刻の命令を全部当ててから最初の絵を出し、作りかけの絵を見せないこと・`fastmode,0` が最初の字より後ろに在れば前の字を一度に出すこと・ふつうの 1 本・選択肢の 1 本・字の無い 1 本・`\![raise,…]` で終わる 1 本を受けること）・続きの命令 `next`（着いたら再生を止めて押されるのを待つこと・押されるかミリ秒が過ぎたら書いたイベントを GET で送ること・ミリ秒が 0 以下か読めなければ時間では進めず押されるのを待つこと・送ってから返事の 1 本が届くまでバルーンを消さず字を残し Status の talking を立てたままにすること・続きの 1 本が届いたら前の字を消し空の箱を出したまま再生すること・返事の 1 本が返らなければそこで話を終えること）・進める命令 `fastforward`（パラレルで届いたら今の行を替えずに進め、字の途中なら残りを一度に出し、待っていれば解くこと・中身を見ず特別扱いを作らないこと）・既読スキップモードの入切 `fastmode`（入っている間は届いた 1 本を次々に進め選択肢では止まること・SHIORI が毎回伝える入切を当てるだけで設定としてしまわないこと・既読スキップモードの効く範囲と既定と、出し直しとウィンドウモードを出る時の扱いを、残る命令の表の `fastmode` の行のとおりにすること・遊ぶ人の中断では切らないこと）・進める命令と既読スキップモードを字・待ち・絵と窓の値の変化に効かせること・`again`・`next`・`fastforward` をその 1 本だけに効かせること・出し直しの 1 本の字を一度に出し正典の待ち（`\w`・`\_w`）を飛ばすこと・待っている 1 本の間に SHIORI がほかの 1 本を返したら待っている 1 本を返した 1 本で置き換え、残っていた `\![raise,…]` と続きの命令を実行しないこと・舞台の台詞の箱やシェルの中の箱が押されたら今のまま `OnMouseClick` を送ること（選択肢とアンカーの行は除く）・どこを押したら進めるかをベースウェアで決めないこと | `\![play,xtimeout]`（自動で進む時間は `next` の引数） |
| `sakura-time-directives` | 正典の `\_q` を意味を変えずに受けること、正典の `\![set,balloonwait,…]`（文字の速さ） | — |
| `sakura-raise-directive` | 続きの命令と目印のイベント名を、正典の `\![raise]` と同じ道で、許可の一覧に依らず、書かれた名前のまま送る | — |

写した決まりのうち、目印・`\![play,clearlog]`・`\![play,unmark]`・貯めない 1 本と正典の `\__v[disable]`・出し直しの 1 本を貯めないこと・字の無い 1 本がバックログに行を作らないことは [依頼 03「目印とバックログ」](https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/03-mark-backlog.md) で、既読スキップモードの間のパラレルの区間と `parallel` の行は [依頼 02「パラレル」](https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/02-parallel.md) で、出し直しで止まる音・音が時間で進むこと・`play,sound,fade` の行は [依頼 04「音」](https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/04-sound.md) で、出し直しで値を戻すことと表情と着せ替えの既定・残る命令の表のほかの行と同じ値の再送と「無い」の受け方・マウスのイベントと `OnClose`・ウィンドウモードの外の正典のタグは [依頼 05「舞台」](https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/05-stage.md) で、正典の `\![raise,…]` の名前・イベントの Reference の並び・固定のイベント名を覚えさせないこと・`basewareversion`・`OnKeyPress`・正典の `\x`・`\![raise]` の意味を変えないことは [依頼 06「正典の拾い残し」](https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/06-canon-leftovers.md) で頼む。SSP へ出す形と、SHIORI が保つ決まり（既読スキップモードの入切と、クリック待ちモードがオートの時の時間を覚えること・出し直しの 1 本でアクターの状態を全部書くこと・ベースウェアが areka でなければ `play` の命令と `\![parallel…]` を出さないこと・並べ替えのたびに先に `\![reset,zorder]` を打つこと）は pasta の側で守り、areka には頼まない。

## 返事のお願い

- brief（か追記した spec）の名前と、入った areka の公開した版を、pasta のセッションへ知らせてほしい
