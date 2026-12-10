# 見本を置いて動かす

> 【クローディア】まずは見本のノベルを、あなたの SSP で最後まで遊んでいただきますわ。

> 【アンソニー】お嬢様、hello-novel は、`.nar` では配られていないのでございますね。

> 【したり顔】ええ。リポジトリのフォルダを写して、`pasta.dll` を 1 つ入れるだけですわ。手間は hello-pasta とほとんど変わりませんのよ。

---

## 置く

1. [最新のリリース](https://github.com/ekicyou/pasta/releases/latest) の Assets から `Source code (zip)` を落として、展開する。
2. 展開した中の [`crates/pasta_sample_ghost/ghosts/hello-novel`](https://github.com/ekicyou/pasta/tree/main/crates/pasta_sample_ghost/ghosts/hello-novel) フォルダを、SSP を入れたフォルダの中の `ghost` の下へ写す。
3. [ダウンロード](../download.md#shiori-の本体) のページから `pasta.dll.zip` を落として展開し、`pasta.dll` と `THIRD_PARTY_LICENSES.txt` を、写した `hello-novel\ghost\master\` に入れる。
4. SSP を起動し直し、ゴーストを右クリックして、メニューの「ゴースト切り替え」から hello-novel を選ぶ。

```text
ghost/
└── hello-novel/
    ├── install.txt
    ├── ghost/
    │   └── master/
    │       ├── descript.txt
    │       ├── pasta.toml
    │       ├── pasta.dll                  ← 3 で入れる
    │       ├── THIRD_PARTY_LICENSES.txt   ← 3 で入れる
    │       ├── dic/
    │       └── sound/
    └── shell/
        └── master/
```

- 成功の目印: 女の子の吹き出しに「ようこそ。どうする？」と、選択肢「はじめから」「デスクトップで過ごす」「終わる」が出る。
- 保存が 1 つでも在ると、選択肢に「つづきから」が足される。
- フォルダの中身と、それぞれの役目は [付録：フォルダの中身と文字コード](../getting-started/prerequisites.md#ゴーストのフォルダ構成) と同じである。

> 【アンソニー】お嬢様、立っている 2 人のほかに、小さなボタンが出ております。

> 【にっこり】それがメニューの入口ですわ。お話の途中でも、押せば保存や読み方の画面が開きますのよ。

## 遊ぶ

1. 「はじめから」を選ぶ。
2. 立ち絵を押すか、Enter かスペースのキーを押して、台詞を 1 行ずつ進める。
3. 選択肢が出たら選び、結末まで読む。

- 物語の途中でメニューのボタンを押すか Esc のキーを押すと、メニューが開く。
- メニューからは、保存・読込・読み方の画面へ行ける。「演劇へ戻る」を選ぶと、待っていた行から続く。
- 結末は 2 つある。もう一度「はじめから」読んで、選び方を変えると、もう一方へ着く。

## 写して始める

- 自分のノベルを始めるときは、`hello-novel` フォルダを丸ごと写し、[名前を付け替える](../getting-started/prerequisites.md#名前を付け替える) の手順で名前を変える。
- 物語は `ghost/master/dic/10-story.pasta`、画面は `ghost/master/dic/20-system.pasta` にある。書き方は、この部の次の章から読む。

---

> 【驚き】まあ、もう結末まで読みましたの？ 寄り道の方も、ご覧になりまして？

> 【アンソニー】お嬢様、2 つ目の結末は、選び方しだいでございますよ。

> 【したり顔】ふふん、それも次の章からの種明かしですわ。
