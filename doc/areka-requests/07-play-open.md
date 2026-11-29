# 依頼 07: 劇を開く

| 項目 | 値 |
| ---- | -- |
| 取り決めの版 | 1 |
| 見る章の節 | [言葉と名前の決まり](https://ekicyou.github.io/pasta/reference/baseware-contract.html#言葉と名前の決まり)・[命令の表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#命令の表)・[フェーズ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#フェーズ)・[版の表と取り決めを変える手順](https://ekicyou.github.io/pasta/reference/baseware-contract.html#版の表と取り決めを変える手順)・[配布の形と利用者の設定](https://ekicyou.github.io/pasta/reference/baseware-contract.html#配布の形と利用者の設定)（劇を開く） |
| 章のファイル | book/src/reference/baseware-contract.md |
| 0.7.0 に要るか | 後でよい |
| フェーズ | 3 の後半 |
| 依頼の種類 | spec への追記: `play-open-directive` |
| 追いの元 | — |

この依頼書は取り決めの章の写しである。食い違えば章が正である。

## 出来てほしいこと

### 言葉と名前の決まり・命令の表・フェーズ・版の表と取り決めを変える手順

全文は章を見る。この束に関わる命令の表の行は次のとおりである。

| 用途 | 形 | フェーズ | 決まりの節 |
| ---- | -- | -------- | ---------- |
| 劇を開く（areka だけ） | `\![play,open,識別子]` | 3 の後半 | [配布の形と利用者の設定](https://ekicyou.github.io/pasta/reference/baseware-contract.html#配布の形と利用者の設定) |

### 配布の形と利用者の設定

#### 劇を開く

`\![play,open,識別子]` は areka だけの命令である。どのゴーストがどの劇を開いてよいかは、areka が決める。

## 追記先ごとの依頼

| areka の spec | 足してほしいこと | 取りやめること |
| ------------- | ---------------- | -------------- |
| `play-open-directive` | `\![play,open,識別子]` を areka だけの命令として受けること・どのゴーストがどの劇を開いてよいかを areka が決めること | `\![open,play,識別子]` |

## 返事のお願い

- brief（か追記した spec）の名前と、入った areka の公開した版を、pasta のセッションへ知らせてほしい
