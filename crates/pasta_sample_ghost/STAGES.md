# hello-pasta 段階表

入門ガイドは「こんな表現をしたい」を 1 段ずつ叶えながら、hello-pasta の辞書を育てていく。この文書は、どの表現をどの順で教えるかを定める**段階表の正本**である。入門ガイドの章立てと作例はこの表に従い、`cargo test -p pasta_sample_ghost`（`tests/tutorial_stages_test.rs`）はこの文書の 2 つの表を読んで全段階を検証する。

段階辞書は hello-pasta の配布辞書 `ghosts/hello-pasta/ghost/master/dic/*.pasta` そのものである。別置きの段階ディレクトリや複製は持たない。

## 段階表

| 段階 | 願い | 新しく覚える表現 | 使う文法要素 | 初めて扱うイベント | 追加するファイル |
|------|------|------------------|--------------|--------------------|------------------|
| 1 | しゃべらせたい | 起動したら一言しゃべる | `＊OnBoot`（[グローバルシーン](../../book/src/grammar/block-structure.md#グローバルシーン)）、[アクション行](../../book/src/grammar/action-line.md#基本構文) `アクター：台詞`、pasta.toml の [`[actor]`](../../book/src/reference/pasta-toml.md#actor名前アクター設定) | `OnBoot` | `01-boot.pasta` |
| 2 | 二人で掛け合いさせたい | 暇なときに 2 人でおしゃべりする。すぐ確かめたいときは `[ghost]` で間隔を短くする（配布版は 45〜75 秒） | `＊会話`（暇なときに pasta が呼ぶシーンの名前。[シーン名の別名](../../book/src/grammar/call-jump.md#シーン名の別名)）、2 人のアクション行、`：` の前の空白で位置をそろえる（[コロンの前後の空白は無視される](../../book/src/grammar/action-line.md#基本構文)）、pasta.toml の [`talk_interval_min`・`talk_interval_max`](../../book/src/reference/pasta-toml.md#ghostゴースト動作) | — | `02-talk.pasta` |
| 3 | 表情を変えたい | 台詞ごとに表情を付ける | [アクター辞書](../../book/src/grammar/actor-dictionary.md#グローバルアクター辞書定義) `％女の子`・`＠表情：\s[n]`、台詞の中の `＠表情`（台詞の途中で続けて変える例を含む） | — | `03-face.pasta` |
| 4 | 毎回ちがうことを言わせたい | 同じ名前のシーンから 1 つ選ばれる | 同名 `＊会話` の繰り返し、単独 `＊`（同名の別シーン。ファイル先頭は不可。[グローバルシーン](../../book/src/grammar/block-structure.md#グローバルシーン)）。別名は完全一致なので `＊会話朝` は別シーン | — | `04-variety.pasta` |
| 5 | 単語でちょこっと変えたい | 単語のランダム選択 | [グローバル単語](../../book/src/grammar/words.md#グローバル単語定義) `＠単語：a、b、c`、台詞の中の `＠単語` | — | `05-words.pasta` |
| 6 | 時刻を知らせたい | 正時に時報 | `＊時報12`・`＊時報その他`（[OnHour](../../book/src/lua/shiori-events.md#onhour) の 4 段の候補）、[日時変数](../../book/src/grammar/variables.md#日時変数) `＄時１２` | — | `06-hour.pasta` |
| 7 | 挨拶したい | ベースウェアのイベントに応える・付加情報を読む・付加情報で場面を分ける・ベースウェアに聞く | シーン名＝イベント名（[シーン関数フォールバック](../../book/src/lua/shiori-events.md#シーン関数フォールバック)）、[`＄ｒ０`](../../book/src/grammar/variables.md#リクエスト変数reference)（イベントのシーンでは Reference が最初から入っている）、[プロパティ変数](../../book/src/grammar/variables.md#プロパティ変数) `＄％baseware.name`、[条件](../../book/src/grammar/block-structure.md#条件で候補を絞る) `＊OnUpdateComplete　＆＄ｒ０＝「changed」`（付加情報が合うシーンだけが選ばれる）、OnGhostChanged・OnGhostChanging に応答すると OnBoot・OnClose は来ない、マニュアルの一覧に無いイベントも同名シーンで応答できる（[UKADOC の OnGhostChanging](https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnGhostChanging)） | `OnGhostChanged`・`OnGhostChanging`・`OnFirstBoot`・`OnClose`・`OnUpdateBegin`・`OnUpdateComplete`・`OnUpdateFailure` | `07-greeting.pasta` |
| 8 | 触ったら反応してほしい | 触られた部位とキャラで台詞を変える | [ショートカットのシーン](../../book/src/lua/shiori-events.md#つつき撫でのショートカット)の名前 `＊つっつき反応`（つつく）・`＊さわり反応`（撫でる）＋アクター名＋部位の名前（`＊つっつき反応女の子Head`・`＊つっつき反応男の子その他`・`＊つっつき反応Face`・`＊つっつき反応その他`）、同じ名前のシーンからの抽選 | `OnMouseDoubleClick`・`OnMouseMove` | `08-touch.pasta` |
| 9 | 選ばせたい | 選択肢を出して選ばれた先へ進む | [選択肢行](../../book/src/grammar/block-structure.md#選択肢行) `＠？ジャンプ先「表示」`、[キューコマンド](../../book/src/grammar/block-structure.md#キューコマンド行) `!select(ミリ秒)`、選ばれた ID のシーンへの[自動ルーティング](../../book/src/lua/shiori-events.md#onchoiceselectex) | `OnChoiceSelectEx` | `09-choice.pasta` |
| 10 | 覚えていてほしい | 終了しても残る値 | [グローバル変数](../../book/src/grammar/variables.md#グローバル変数) `＄＊回数`、算術の代入 `＄＊回数＝＄＊回数＋１`（未代入の変数は算術で 0 とみなされる。[値が無いときの扱い](../../book/src/grammar/variables.md#値が無いときの扱い)） | — | `10-save.pasta` |
| 11 | 話を続けたい・分岐させたい | 話の続き・ランダムジャンプ | `＞シーン名`（[Call](../../book/src/grammar/call-jump.md)）、同名・[前方一致](../../book/src/grammar/call-jump.md#前方一致によるターゲット解決)の候補からのランダム選択、[ローカルシーン](../../book/src/grammar/block-structure.md#ローカルシーン) `・`、[`＞チェイントーク`](../../book/src/grammar/call-jump.md#チェイントーク)、ローカル優先の[スコープ解決](../../book/src/grammar/call-jump.md#スコープ解決アルゴリズム) | — | `11-jump.pasta` |
| 12 | もっと凝ったことをしたい | Lua の関数を呼ぶ | シーン内の ```` ```lua ```` ブロック（[Lua ブロックの配置](../../book/src/grammar/block-structure.md#lua-ブロックの配置)）、`function SCENE.名前(act)`、`＞＠名前（）`（[動的ターゲット](../../book/src/grammar/call-jump.md#call-ターゲットの形式)） | — | `12-lua.pasta` |
| 13 | 季節の行事でしゃべらせたい | 行事の表を置いて、今日の行事で話を変える | 行事の表 `ghost/master/calendar.csv`（`日付,行事の名前`）、[日時変数](../../book/src/grammar/variables.md#日時変数) `＄行事`（当たらない日は `なし`）、`＞「行事_」＆＄行事`（[動的ターゲットの連結](../../book/src/grammar/call-jump.md#動的ターゲットの連結)）と `＊行事_なし` | — | `13-calendar.pasta` |
| 14 | 配布したい | `.nar` にする | SSP の NAR 作成機能（6 段目で有効にした開発者用機能の「フォルダをドロップした際に更新ファイルやNARを作成」を ON にしてフォルダをドロップ） | — | — |

- 辞書を持つ段階は 1〜13 段目。14 段目は手順だけの段階で、辞書の差分を持たない（`.nar` にする中身は 13 段目と同じ）。
- 13 段目の辞書（＝`dic/` の全ファイル）が hello-pasta の配布辞書である。
- 13 段目だけは、辞書の `13-calendar.pasta` のほかに行事の表 `ghost/master/calendar.csv` も足す。
- 「使う文法要素」はマニュアル（`book/src/`）に記載のある書き方だけを指す。7 段目の OnGhostChanged・OnGhostChanging の応答と OnBoot・OnClose の関係はベースウェアの規則で、根拠は UKADOC にある。

## 検証イベント表

| 段階 | イベント | Reference |
|------|----------|-----------|
| 7 | `OnGhostChanged` | `0=むらさき, 2=えも？？` |
| 7 | `OnGhostChanging` | `0=むらさき, 1=manual, 2=えも？？` |
| 7 | `OnFirstBoot` | `0=0` |
| 7 | `OnClose` | `0=user` |
| 7 | `OnUpdateBegin` | — |
| 7 | `OnUpdateComplete` | `0=changed` |
| 7 | `OnUpdateComplete` | `0=none` |
| 7 | `OnUpdateFailure` | `0=timeout` |
| 8 | `OnMouseDoubleClick` | `3=0, 4=Head` |
| 8 | `OnMouseMove` | `3=0, 4=Head` |
| 9 | `OnChoiceSelectEx` | `0=おすすめを聞く, 1=本日のおすすめ, 2=つっつき反応その他` |

- 検証は全段階で `OnBoot` を送ったうえで、この表の該当行のイベントを Reference 付きで 1 回ずつ送り、エラーにならずに応答が返ることを確かめる（応答の内容は照合しない）。`OnBoot` はこの表に載せない。
- 載せるのはベースウェアから来る実イベントだけである。仮想イベント（ランダムトーク・時報）は載せない。
- Reference は半角の `番号=値` を `, ` で区切って並べる。無ければ `—` と書く。
- 8 段目の `Head` は、シェルの当たり判定（`shell/master/surfaces.txt`）に置いた部位名で、ショートカットのシーンの名前の末尾に付ける部位の名前でもある。部位名は `Head`・`Face`・`Body` の 3 つで、女の子も男の子も同じものを使う。足元には当たり判定を置かないので、そこを触ったときの Reference4 は空になり、部位の名前が付いた段は飛ばされる。

## ファイル名の規則

- `NN-name.pasta` の形にする。`NN` は 2 桁ゼロ埋めの段階番号（`01`〜`13`）、区切りは半角ハイフン、`name` は ASCII 小文字の英単語（必要ならハイフンでつなぐ）。
- pasta は `dic/*.pasta` をファイル名の辞書順に読み込むので、読み込み順と段階の順が一致する。
- ASCII に限るのは、読者の環境・`.nar`・URL でのファイル名の扱いを単純にするためである。
- 1 段 1 ファイル。ファイル名の `NN` は、段階表でそのファイルを追加する行の `段階` と一致する。

## 段階 N の辞書の組み立て方

- 段階 N の辞書は、段階 1〜N で追加されるファイルの集まりである（`dic/` のうち `NN` が N 以下のファイル）。
- 読者は前の段階のファイルに手を入れず、新しいファイルを `dic/` に足すだけで次の段階になる。1 段目の `＊OnBoot` は以後の段階で変えない。
- 1 段目の `01-boot.pasta` は、入門用のスターター（`pasta-starter.nar`。ゴースト名 `my-ghost`）にはじめから入っている。読者は 1 段目でそれを読み、台詞を自分の言葉に書き換える。ファイルを足すのは 2 段目からである。
- 段階ごとに変わるのは `dic/` の `.pasta` ファイルの集まりだけである。`pasta.toml`・`descript.txt`・`install.txt`・シェル・`scripts/` は全段階で共通。
- 例外は 13 段目で足す `ghost/master/calendar.csv`。検査は `ghost/master` を丸ごと写して組み立てるので 1〜12 段目にも表があるが、`＄行事` を使う辞書は 13 段目だけなので、1〜12 段目の応答は変わらない。
- 段階表の「追加するファイル」の集まり（`—` を除く）は、`dic/*.pasta` の集まりと一致する。

## 表の書き方の規則

- 2 つの表は、見出し `## 段階表`・`## 検証イベント表` の直後の最初の表である。テストは見出しの行で表を探し、列見出しの名前で列を引く。列見出しの名前を変えるときは、テストと入門ガイドも合わせて直す。
- `段階` は整数で書く。
- セルには `|` を書かない（エスケープした形も含む）。列がずれて表が読めなくなる。

## brief のたたき台からの変更理由

- 要件ディスカッション（議題 5）で、1 段目の `＊OnBoot` を以後の段階で育てない方針にした。どの段階も新しいファイルを足すだけで成立させるためである。
- そのため、2〜4 段目の掛け合い・表情・毎回ちがう台詞の受け皿として、たたき台では 5 段目にあった「暇なときに話しかけてほしい」（ランダムトーク）を 2 段目に繰り上げ、2 段目「二人で掛け合いさせたい」に吸収した。2 段目では `＊会話` を「暇なときに pasta が呼ぶシーンの名前」とだけ説明し、イベント名とシーン名の対応は 7 段目で扱う。
- たたき台の 4 段目に同居していた「単語」を、5 段目「単語でちょこっと変えたい」として独立させた。段階の数は 13 のまま変わらない（その後 date-var-calendar で 13 段目「季節の行事でしゃべらせたい」を足し、配布は 14 段目になった）。
- 設定ファイルを編集する段は独立させない。`pasta.toml` は 1 段目から全段で共通の 1 ファイルで、設定の段は辞書ファイルを持たず、1 段 1 ファイルの組み立て方と検査を崩すためである。トークの間隔はランダムトークを初めて書く 2 段目で意味を持つので、2 段目の「新しく覚える表現」で `[ghost]` の 2 行を短くする書き方を示す。あわせて配布版の間隔を 45〜75 秒（平均 1 分）に縮め、2 段目の `＊会話` を数分待たずに確かめられるようにした。

## 14 段目：配布したい

`.nar` は SSP の NAR 作成機能で作る。配る前に、ゴーストの名前を `my-ghost` から自分の決めた名前に付け替え、`pasta.toml` の `[debug]` の `enabled` を `false` にする。

1. 本体設定「一般」で開発者用機能を有効にする（6 段目で済ませている）。
2. 本体設定「開発/その他」の「フォルダをドロップした際に更新ファイルやNARを作成」を ON にする。
3. ゴーストのフォルダを SSP にドロップする。

手順の正本は UKADOC の SSP ヘルプである。

- [開発者向けヘルプ](https://ssp.shillest.net/ukadoc/ssphelp/dev.html)
- [設定：開発/その他](https://ssp.shillest.net/ukadoc/ssphelp/config-dev.html)

## 確かめるための道具

共通の確かめ方は、エディタ（pasta-recipe か、拡張を入れた VS Code）の「▶ シーンを実行」である。保存と読み込み直しは ▶ が行うので、SSP を起動し直さない。スターターと hello-pasta の `pasta.toml` は `[debug] enabled = true` なので、▶ はそのまま働く。

▶ はシーンを直に鳴らすので、イベントが来る時機（時刻・切り替え・行事の日付）は再現しない。そういう段は、SSP の開発用パレット（[UKADOC SSP ヘルプ](https://ssp.shillest.net/ukadoc/ssphelp/dev-palette.html)）を使う。ここには「どの段でどの道具を使うか」だけを書き、操作の説明は入門ガイドに任せる。

- 6 段目: 本体設定「一般」で開発者用機能を有効にする（初出。7 段目のスクリプト入力、13 段目の日付の仮想的変更と 14 段目の NAR 作成もこの設定を使う）。開発用パレット（`Ctrl+Shift+D`）の「現在時刻の仮想的変更」で、今の時刻の 59 分 30 秒を入れて Apply し、30 秒ほど待って時報を確かめる。確かめ終わったら Reset する。12 時の目印は 11 時 59 分 30 秒を入れれば見られる（入れ直しても余分な時報は出ない）。
  - 調べの結果（2026-10-17・SSP 2.9.18・`pasta.dll` 0.4.0）: SSP は仮想時刻をリクエストのヘッダーには載せない。伝わるのは、プロパティ `system.year`〜`system.second` の値と、毎分・正時のイベント（`OnMinuteChange`・`OnHourTimeSignal`）が届く時機である。pasta は、合図の時機が OS の時計から外れたときにプロパティを読み、OS の時計とのずれを覚えて、時報の判定と日時変数に使う（[OnPastaClock](../../book/src/lua/shiori-events.md#onpastaclock仮想時刻の読み取り)）。
  - 調べの結果（2026-10-18・SSP 2.9.18 `20261017-5`）: このビルドの「現在時刻の仮想的変更」は、SSP のプロセスの中の OS の時計そのものを仮想時刻にする。`act.req.date` も仮想時刻になるので、pasta はそれに直接従う（プロパティの読み取りは、書き換えない SSP のために残してある）。Apply・Reset は時刻の飛びとして数え、次の正時を決め直すので、入れ直しても余分な時報は出ない。おしゃべりの間隔は飛びを差し引いて数えるので、仮想時刻を進めても早まらない（[時刻の飛び](../../book/src/lua/shiori-events.md#時刻の飛び)）。
- 7 段目: 開発用パレット（`Ctrl+Shift+D`。開発者用機能は 6 段目で有効にしてある）の「スクリプト入力」に `\![raise,イベント名,Reference0,…]` を入れてイベントを起こす（`OnFirstBoot`・`OnGhostChanged` など。切り替えの相手のゴーストが手元に無くても試せる）。`OnClose` は「`\-` タグで終了しない」を ON にして繰り返し試す。
- 読者は 1 段目で初回起動を済ませているので、7 段目で足した `OnFirstBoot` は自然には呼ばれない。`profile/` を消して初期状態に戻す方法は案内しない（10 段目で保存した値も消えるため）。
- 13 段目: 開発用パレットの「現在時刻の仮想的変更」で、日付を行事の日（例 2 月 14 日）に合わせて Apply し、おしゃべりを待って行事の掛け合いを確かめる。日付の欄は年／月／日の形（`2026/02/14`）で、全部選んでから打つ。確かめ終わったら Reset する（2026-11-15・SSP 2.9.18 で確認）。
