# 依頼 02: パラレル

| 項目 | 値 |
| ---- | -- |
| 取り決めの版 | 1 |
| 見る章の節 | [言葉と名前の決まり](https://ekicyou.github.io/pasta/reference/baseware-contract.html#言葉と名前の決まり)・[命令の表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#命令の表)・[フェーズ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#フェーズ)・[版の表と取り決めを変える手順](https://ekicyou.github.io/pasta/reference/baseware-contract.html#版の表と取り決めを変える手順)・[パラレル](https://ekicyou.github.io/pasta/reference/baseware-contract.html#パラレル)・[続き・進める・既読スキップ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#続き進める既読スキップ)（既読スキップモードの間のパラレルの区間） |
| 章のファイル | book/src/reference/baseware-contract.md |
| pasta のどの版に要るか | 未定（areka の着地待ち。0.7.0 はこの束なしで 2026-12-19 に出た） |
| フェーズ | 3 の前半 |
| 依頼の種類 | spec への追記: `parallel-visual-script` |
| 追いの元 | — |

この依頼書は取り決めの章の写しである。食い違えば章が正である。

## 出来てほしいこと

### 言葉と名前の決まり・命令の表・フェーズ・版の表と取り決めを変える手順

全文は章を見る。この束に関わる命令の表の行は次のとおりである。

| 用途 | 形 | フェーズ | 決まりの節 |
| ---- | -- | -------- | ---------- |
| 進める命令 | `\![play,fastforward]` | 3 の前半 | [続き・進める・既読スキップ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#続き進める既読スキップ) |
| 既読スキップモードの入切 | `\![play,fastmode,1]`・`\![play,fastmode,0]` | 3 の前半 | [続き・進める・既読スキップ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#続き進める既読スキップ) |
| パラレル（1 本まるごと） | 1 本の先頭の `\![parallel]` | 3 の前半 | [パラレル](https://ekicyou.github.io/pasta/reference/baseware-contract.html#パラレル) |
| パラレル（区間） | `\![parallel,1]`〜`\![parallel,0]` | 3 の前半 | [パラレル](https://ekicyou.github.io/pasta/reference/baseware-contract.html#パラレル) |

### パラレル

綴り:

- 先頭に `\![parallel]` を持つ 1 本を受けると、ベースウェアは今の話を替えずに、その 1 本を別の流れとして横で走らせる。この印は 1 本の最初の文字から書き、前に `\0` も空白も置かない。
- 1 本の中で `\![parallel,1]` に着くと、ベースウェアは `\![parallel,0]` までを別の流れとして始める。主の流れは区間の時刻を進めずに先へ進む。
- 閉じる印が無ければ、1 本の終わりまでを区間とする。
- 区間が入れ子になった時、ベースウェアは入れ子を効かせずに記録する。
- 閉じる印に着くと、ベースウェアはスコープを開く印の前の値へ戻す。

パラレルの流れに書ける物と、読み捨てられる物は次の表のとおりである。

| パラレルの流れに | 物 |
| ------------ | -- |
| 書ける | 見た目（サーフェス・着せ替え・アニメーション。正典の `\i[ID]` を含む）・位置・重ね順・大きさ・透明度・切り抜き・音・待ち・進める命令・既読スキップモードの入切 |
| 読み捨てて記録する | 字・選択肢・正典の `\x`・`\_q`・`\__v`・`\![set,choicetimeout,…]`・`\![set,balloontimeout,…]`・`nouserbreakmode`・続きの命令・目印・出し直しの印・話者の名前・ウィンドウモードの命令・並び・字を受ける印・転換（どの種類も。パラレルで書けるようにするかは後続の spec で再検討） |

当て方と終わり方:

- ベースウェアはパラレルの命令と主の流れの命令を、届いた順にそのまま当てる。勝ち負けは作らない。
- パラレルは自分の末尾まで走って終わる。クリックで進めても、パラレルには効かない。
- 出し直しの頭とウィンドウモードを出る時のパラレルの扱いは、[残る命令の表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#残る命令の表)の `parallel` の行にある。
- 続きの命令の返事として、先頭に `\![parallel]` の在る 1 本が届いたら、話はそこで終わる。
- 選ばれるのを待つ間も、パラレルは走り続ける。

絵を押した時の返事に、パラレルの 1 本そのものを返す例を示す。

```text
\![parallel]\![play,fastforward]
```

### 続き・進める・既読スキップ

- 既読スキップモードが入っている間、主の 1 本の中のパラレルの区間も、待ちを飛ばして一度に配る。先頭に `\![parallel]` の在る 1 本は速く進めない。

## 追記先ごとの依頼

| areka の spec | 足してほしいこと | 取りやめること |
| ------------- | ---------------- | -------------- |
| `parallel-visual-script` | パラレルの印（1 本まるごと・区間）、パラレルの流れに書ける物と読み捨てる物、当て方と終わり方、既読スキップモードが入っている間のパラレルの区間の配り方、出し直しの頭とウィンドウモードを出る時にパラレルを止めること | 引数なしの `\![parallel]` を効かせない前提 |

## 返事のお願い

- brief（か追記した spec）の名前と、入った areka の公開した版を、pasta のセッションへ知らせてほしい
