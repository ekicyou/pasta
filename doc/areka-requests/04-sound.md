# 依頼 04: 音

| 項目 | 値 |
| ---- | -- |
| 取り決めの版 | 1 |
| 見る章の節 | [言葉と名前の決まり](https://ekicyou.github.io/pasta/reference/baseware-contract.html#言葉と名前の決まり)・[命令の表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#命令の表)・[フェーズ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#フェーズ)・[版の表と取り決めを変える手順](https://ekicyou.github.io/pasta/reference/baseware-contract.html#版の表と取り決めを変える手順)・[音](https://ekicyou.github.io/pasta/reference/baseware-contract.html#音)・[出し直し](https://ekicyou.github.io/pasta/reference/baseware-contract.html#出し直し)（鳴っている途中の単発の音と声を止める）・[続き・進める・既読スキップ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#続き進める既読スキップ)（音は時間で進む） |
| 章のファイル | book/src/reference/baseware-contract.md |
| 0.7.0 に要るか | 要る |
| フェーズ | 1（正典）・出し直しとフェードは 3 の前半 |
| 依頼の種類 | spec への追記: `sound-canon-tags`／新しい brief「ノベルの音の拡張」 |
| 追いの元 | — |

この依頼書は取り決めの章の写しである。食い違えば章が正である。

## 出来てほしいこと

### 言葉と名前の決まり・命令の表・フェーズ・版の表と取り決めを変える手順

全文は章を見る。この束に関わる命令の表の行は次のとおりである。

| 用途 | 形 | フェーズ | 決まりの節 |
| ---- | -- | -------- | ---------- |
| 出し直しの印 | `\![play,again]` | 3 の前半 | [出し直し](https://ekicyou.github.io/pasta/reference/baseware-contract.html#出し直し) |
| 進める命令 | `\![play,fastforward]` | 3 の前半 | [続き・進める・既読スキップ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#続き進める既読スキップ) |
| 既読スキップモードの入切 | `\![play,fastmode,1]`・`\![play,fastmode,0]` | 3 の前半 | [続き・進める・既読スキップ](https://ekicyou.github.io/pasta/reference/baseware-contract.html#続き進める既読スキップ) |
| 曲のフェード | `\![play,sound,fade,名前,ミリ秒,音量]`・`\![play,sound,fade,名前,ミリ秒,音量,stop]` | 3 の前半（SSP は 2） | [音](https://ekicyou.github.io/pasta/reference/baseware-contract.html#音) |

### 音

- 音は正典の `\![sound,loop,名前]`・`\![sound,play,名前]`・`\![sound,stop,名前]` で出す。鳴らす・止めるの独自の命令は作らない。独自の命令は、正典に無いフェードだけである。
- 同じ曲を SHIORI が打ち直さない。止める時は名前を付ける。
- 区分ごとの音量（曲・効果音・声）は、SHIORI が掛け合わせて正典の音量の指定で書く。ベースウェアは区分を持たない。
- ループの曲はオプションを取らないので、音量は `\![sound,loop,名前]` の後に `\![sound,option,名前,--volume=値]` を重ねて決める。
- 出し直しで止まる音は、[出し直し](https://ekicyou.github.io/pasta/reference/baseware-contract.html#出し直し)の節にある。

#### 曲のフェード

フェードの命令は `\![play,sound,fade,名前,ミリ秒,音量]` か、止める印を付けた `\![play,sound,fade,名前,ミリ秒,音量,stop]` である。

- 名前の合う最も新しい音の音量を、今の値から指定の音量へ、命令の時刻から数えて指定の時間で等速に動かす。`stop` が在れば、終わりに正典の `\![sound,stop,名前]` と同じに止める。
- 音量の数は、正典の `--volume` と同じ範囲と意味である。
- フェードは後ろを待たせない。さくらスクリプトはすぐ次へ進み、待たせたい時は、SHIORI が正典の `\_w` を打つ。
- フェードは音に付く。その音が終わる・止まる・同じ名前の鳴らし直しで替わると、走っているフェードも捨てる。同じ音に新しいフェードが届けば、今の値から始め直す。名前の合う音が無ければ、何もせず記録する。フェードの間に音量を読めば、その時の動いている値を返す。
- フェードの効く範囲と、出し直しの頭とウィンドウモードを出る時の扱いは、[残る命令の表](https://ekicyou.github.io/pasta/reference/baseware-contract.html#残る命令の表)の `play,sound,fade` の行にある。
- フェードはパラレルが止まっても続き、ゴーストを降ろすと音と一緒に消える。パラレルの中でも書ける。
- SSP へ出す形は、[SSP と areka への出し分け](https://ekicyou.github.io/pasta/reference/baseware-contract.html#ssp-と-areka-への出し分け)の節にある。

クロスフェードは独自の命令にせず、同じ時刻の命令の組で書く。`loop` の直後の `option` は、最初の音から効く。

```text
\![sound,loop,new.ogg]\![sound,option,new.ogg,--volume=0]\![play,sound,fade,new.ogg,2000,80]\![play,sound,fade,old.ogg,2000,0,stop]
```

### 出し直し

- 鳴っている途中の単発の音と声を止める。曲・環境の音（ループの音）は止めない。

### 続き・進める・既読スキップ

進める命令と既読スキップモードは、字・待ち・絵と窓の値の変化に効く。音（鳴っている音と、音量の変化）は時間で進む。

## 追記先ごとの依頼

| areka の spec | 足してほしいこと | 取りやめること |
| ------------- | ---------------- | -------------- |
| `sound-canon-tags` | 音を正典の `\![sound,loop,名前]`・`\![sound,play,名前]`・`\![sound,stop,名前]` で出し、独自の鳴らす・止める命令を作らないこと・同じ曲を打ち直さず止める時は名前を付けること・区分ごとの音量はベースウェアが持たないこと・ループの曲の音量を `loop` の後の `option` で決めること・`loop` の直後の `option` が最初の音から効くこと・出し直しで鳴っている途中の単発の音と声を止め曲・環境の音は止めないこと・進める命令と既読スキップモードでも鳴っている音は時間で進むこと | — |
| （新しい brief「ノベルの音の拡張」） | 曲のフェード（名前の合う最も新しい音の音量を指定の時間で等速に動かす・`stop` 付きで終わりに止める・音量の数を正典の `--volume` と同じ範囲と意味にすること・フェードの効く範囲と、出し直しの頭・ウィンドウモードを出る時の扱いを、残る命令の表の `play,sound,fade` の行のとおりにすること・後ろを待たせない・音に付き音が終わる止まる替わると捨てる・同じ音に新しいフェードが届けば今の値から始め直す・名前の合う音が無ければ何もせず記録する・動いている値を読める・パラレルが止まっても続きゴーストを降ろすと消える・パラレルの中でも書ける・進める命令と既読スキップモードでは飛ばず時間で進む・クロスフェードを命令の組で書ける）。値を時間で動かす仕組みを入れる順は、dola との順を含めて areka が決める | — |

## 返事のお願い

- brief（か追記した spec）の名前と、入った areka の公開した版を、pasta のセッションへ知らせてほしい
