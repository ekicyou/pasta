# 依頼 08: 再生の制御（追い 2）

| 項目 | 値 |
| ---- | -- |
| 取り決めの版 | 2 |
| 見る章の節 | [言葉と名前の決まり](https://ekicyou.github.io/pasta/reference/baseware-contract.html#言葉と名前の決まり)・[命令の表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#命令の表)・[フェーズ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#フェーズ)・[版の表と取り決めを変える手順](https://ekicyou.github.io/pasta/reference/baseware-contract.html#版の表と取り決めを変える手順)・[待ちの間のクリックと入力](https://ekicyou.github.io/pasta/reference/baseware-contract.html#待ちの間のクリックと入力)・[イベントの表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#イベントの表) |
| 章のファイル | book/src/reference/baseware-contract.md |
| 0.7.0 に要るか | 後でよい |
| フェーズ | 1（正典） |
| 依頼の種類 | spec への追記: `talk-fast-forward` |
| 追いの元 | [01-playback-control.md](01-playback-control.md) |

この依頼書は取り決めの章の写しである。食い違えば章が正である。

## 出来てほしいこと

### 言葉と名前の決まり・命令の表・フェーズ・版の表と取り決めを変える手順

全文は章を見る。この束は正典のタグとイベントだけに関わり、命令の表の行はない。

### 待ちの間のクリックと入力

- `\x` で待っている間に `\_a` の字が押されると、ベースウェアは待ちを進めずに、正典の `OnAnchorSelectEx` を送る。Reference の並びは[イベントの表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#イベントの表)にある。ID が `On` で始まる `\_a` では、正典のとおり、その ID の名前のイベントを送る（Reference0 から後＝`\_a` の 2 番目からの引数）。
- `OnAnchorSelectEx` にも、続けて送る正典の `OnAnchorSelect` にも SHIORI が 1 本を返さなければ（204）、ベースウェアは `\x` の待ちを残す。その後、正典どおり `\x` の待ちが解ける所（選択肢や `\_a` の字ではない所）が押されると、待っている 1 本の続きへ進む。

### イベントの表

| イベント | 送る時 | Reference | 決まりの節 |
| -------- | ------ | --------- | ---------- |
| `OnAnchorSelectEx` | `\x` で待っている間を含め、ID が `On` で始まらない `\_a` の字が押された時 | 正典のまま（Reference0＝表示・Reference1＝ID・Reference2 から後＝`\_a` の 2 番目からの引数） | [待ちの間のクリックと入力](https://ekicyou.github.io/pasta/reference/baseware-contract.html#待ちの間のクリックと入力) |

## 追記先ごとの依頼

| areka の spec | 足してほしいこと | 取りやめること |
| ------------- | ---------------- | -------------- |
| `talk-fast-forward` | `\x` で待っている間に `\_a` の字が押されたら、待ちを進めずに正典の `OnAnchorSelectEx`（ID が `On` で始まれば、その名前のイベント）を送ること・204 の後も `\x` の待ちを残し、選択肢や `\_a` の字ではない所が押されたら続きへ進むこと | — |

## 返事のお願い

- brief（か追記した spec）の名前と、入った areka の公開した版を、pasta のセッションへ知らせてほしい
