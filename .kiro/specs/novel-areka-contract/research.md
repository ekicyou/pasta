# ギャップ分析: novel-areka-contract

- 日付: 2026-11-28
- 対象: `requirements.md`（Requirement 1〜18。承認前）
- 見た物: pasta の main 相当（このワークツリー・`e7a58692`）、areka のリポジトリ（`C:\home\maz\git\areka`・main `e415a8617`。読むだけ）、ukadoc（伺かのドキュメントの検索で引いた）
- 方針: 決めずに、選べる道と食い違いを並べる。書き換えたファイルは、この 1 つだけ。

## 1. 分析の要約

- この spec の成果物は、マニュアルの 1 章・依頼書・対応表の 3 つで、pasta のソースには触れない。章を足す仕組み（目次・リンク・口調・検索の索引・章の数）は、今のままで受けられる。章の数を決め打ちする検査は、もう `SUMMARY.md` から数える形になっている。リファレンスの部は口調の検査が見るフォルダ（`VOICE_DIRS`）に入っている。
- 一番大きいのは、マニュアルの決まりとの食い違いである。リファレンスの部の章は、Claudia とアンソニーの掛け合いを導入と締めに置かないと、検査 `D-voice` で落ちる。台詞を置かない章の一覧（`NO_TALK_CHAPTERS`）は「足すなら規約を改める」決まりである。また、pasta がまだ出さない命令を、公開されるマニュアルに載せることになる。どちらも設計で決める。
- 要件の中に、もう古い所が 3 つある。(1) areka の `doc/PASTA_PROFILE.md` は `doc/pasta-profile.md` に改名済みで、§5 の作例は 2026-10-28 に `\_w[N]` へ直してある（Requirement 17.6 は済んでいる）。(2) `marshal_notify` は `marshaling.rs` の 191 行、5 秒の `GET_TIMEOUT` は 42 行に移った（要件の「改まった文の対応」の 257 行・71 行は古い）。(3) SSP へ出す時間つきの続きの形（Requirement 4.12）は、`\![timerraise,…]` に ID を載せていないため、Requirement 4.2（Reference0＝ID）と合わない。
- areka の側の spec（10 本の brief と暫定設計）は、古い仮の名前（`\![play,xtimeout]`）や、引数なしの `\![parallel]` を効かせない前提をまだ持っている。依頼書は、新しい brief ではなく、その spec への追記として、名前の差し替えを書く必要がある。
- 規模は M（3〜7 日）、危うさは中。コードは無いが、命令の表が 20 行近くあり、areka の側の 10 本の spec と、pasta の側の下流 7 本の暫定設計に名前が散っている。そのため、名前を確定した後の突き合わせに手間がかかる。

## 2. 今あるもの（現状の調べ）

### 2.1 マニュアルの側

| 物 | 所在 | 中身・制約 |
| -- | ---- | ---------- |
| リファレンスの部 | `book/src/reference/`（`startup.md`・`pasta-toml.md`・`runtime-failures.md`・`external-links.md`・`shell.md`） | 取り決めの章の置き場（Requirement 1.1）。`SUMMARY.md` の 67〜73 行が「# リファレンス」の節 |
| 目次 | `book/src/SUMMARY.md`（91 行） | 1 行足す。`manual-novel-guide` も触るが、節が違う |
| 執筆規約 | `book/AUTHORING.md`（852 行） | 冒頭の注記で、reference を含む全部の内容章に「基準ボイスサンプル」と「権威と生成」を課している。第 7 節「置ける場所」（497〜506 行）は、導入と締めを掛け合いで書くこと、台詞を置かない章の一覧に「章を足さない。足すなら規約を改める」と書いている。§6「将来構想を書かない」（316 行）は内部設計の部だけに効く |
| 口調の検査 | `book/tools/verify-content.mjs` 317 行の `VOICE_DIRS`（`reference` を含む）。339 行の `D-voice` | 散文部にキャラの口調が無いと落ちる。例外は `book/tools/talk/talk.mjs` 64 行の `NO_TALK_CHAPTERS`（今は `download.md` だけ） |
| 章の数 | `verify-scripts-test.mjs`・`talk/talk-test.mjs`・`gen-skill-refs-test.mjs` は `summaryChapters`（`link-check.mjs`）で数える | brief の「申し送り（2026-11-02）」の条件は満たした。検査のファイルは触らなくてよい |
| スキルへの生成 | `book/tools/gen-skill-refs.mjs` 25〜49 行の `GENERATION_MAP` | `reference/pasta-toml.md`・`runtime-failures.md`（ghost-authoring）と `startup.md`（lua-coding）が載る。取り決めの章を載せるかは未定。載せると、掛け合いを説明本体に置けなくなる（第 7 節の表） |
| 着色 | `book/tools/highlight/highlight-html.mjs` | `language-pasta` だけを着色する。さくらスクリプトの作例は `text` の囲みで書ける |
| CI | `.github/workflows/manual.yml` | gen-skill-refs の照合・talk-html・検索の索引・link-check・tutorial-check・verify-static・verify-search・verify-content・`*-test.mjs` の自己テスト。章を足すだけで全部に掛かる |
| マニュアルの中の areka | `book/src/debug/*`・`internals/debug.md`・`lua/shiori-events.md`・`notes/cc-sdd.md` | 開発の道具（MCP）としての言及だけ。ノベルの取り決めの記述は無い |

### 2.2 pasta のソースの側（この spec は触らない。章の注記と下流の材料）

| 物 | 所在 | 今の振る舞い |
| -- | ---- | ------------ |
| NOTIFY の応答 | `crates/pasta_shiori/src/actor/marshaling.rs` 191 行 `marshal_notify` | Lua へ渡すが、完了を待たずにすぐ 204 を返す。NOTIFY にはさくらスクリプトを返せない（Requirement 13.1 の根拠） |
| GET の上限 | 同ファイル 42 行 `GET_TIMEOUT = 5 秒`。`instance.rs` 186 行 | 超えたら 204（Requirement 13.6 の注記） |
| ベースウェアの判定 | `pasta/shiori/entry.lua` 83 行・`event/init.lua` 27 行の `req.sender` | `basewareversion` を受ける仕組みは無い。下流（`cue-command-runtime`）の仕事 |
| 出しているタグ | `sakura_builder.lua` 583 行 `\![set,choicetimeout,…]`、`act.lua` 266 行 `\![set,property,…]`、選択肢の `\q`、待ちの `\_w` | `\![raise]`・`\x`・`\_q`・`\![timerraise]`・`\![sound]`・`\![move]`・`\![play,…]`・`\![parallel…]` は、どれもまだ出していない |
| 知らない `\![…]` | `cue-command-runtime` の brief | そのまま流れる（ト書きを流す仕組みは、まだ無い） |

### 2.3 pasta の下流の spec（この章の名前を引く側）

| spec | 状態 | 取り決めに送ってきた問い |
| ---- | ---- | ------------------------ |
| `cue-command-runtime` | brief と暫定設計 | 位置の 2 つの数を SSP の `\![move]` のどの引数に当てるか（暫定設計の「決まっていない所」2）。版の受け取り（同 4）。「無い」の出し方、たとえば `\![play,tone]`（同 5）。重ね順を SSP へどう出すか（「仮定」4）。出し直しで全部書くのは areka だけか（「仮定」6） |
| `novel-talk-flow` | brief と暫定設計 | 暫定設計に古い名前 `\![play,xtimeout]` が 10 か所ほど残る。brief の 437〜439 行は新しい仮の名前（`fastforward`・`fastmode`・`next`） |
| `novel-talk-flow/merged-shell-element-click` | 暫定設計 | `\![play,cast]`・`\![play,mark]` を使う |
| `novel-checkpoint-rollback`・`novel-backlog-rollback`・`novel-save-slots`・`hello-novel-sample`・`manual-novel-guide`・`novel-areka-output`・`scene-stage-attributes` | brief（一部は暫定設計も） | 名前・1 本の形・イベントを、この章から引く |
| `scene-anchor-link` | brief | `\q[…,target]` の話で、`play` の名前とはぶつからない（grep で拾ったのは引数の名前 `display,target`） |

### 2.4 areka の側（読んだだけ）

| spec（areka の `.kiro/specs/`） | 中身 | 取り決めとの違い |
| ------------------------------- | ---- | ---------------- |
| `sakura-raise-directive` | brief | 正典の `\![raise]`（`\![raise,OnPlayNext]` の作例） |
| `key-press-event` | brief | 正典の `OnKeyPress` |
| `parallel-visual-script` | brief・暫定設計 | 開く `\![parallel,1]`・閉じる `\![parallel,0]` だけを読み、**引数なしの `\![parallel]` は効かせずに記録する**（暫定設計 241 行の期待 1）。Requirement 8.1 の「1 本の先頭の `\![parallel]`」と合わない |
| `talk-fast-forward` | brief・暫定設計 | `\![play,xtimeout]`（36・121・207・220 行）と `\![play,again]` を使う。Requirement 2.8 の `next`・`fastforward`・`fastmode` に差し替えが要る |
| `shell-multi-compose` | brief・暫定設計 | ウィンドウモードと普通の窓・全画面。命令の名前は取り決めに預けている |
| `sound-canon-tags` | brief・暫定設計 | 正典の `\![sound,loop／play／stop／wait／preload]`。Requirement 17.5 の列挙には載っていない（「ほか」に含まれる） |
| `master-folder-resolve`・`play-package` | brief | `type,play` の書庫と、素材の識別子の決まり |
| `play-open-directive` | brief | ゴーストから劇を開く仮の命令 `\![open,play,識別子]`。「名前と形は要件の段で決める」とあり、取り決めの命令の表には無い |
| `fullscreen-consent` | brief | 全画面の許可（常に許可／確認／許可しない）。「命令の名前と形（pasta の `novel-areka-contract`）」を外に置く |
| `doc/pasta-profile.md`（旧 `doc/PASTA_PROFILE.md`） | 改名済み（areka の `doc-tree-tidy`・PR#424） | §5 の 86 行の注記に「作例は 2026-10-28 に `\_w[N]` へ直した」とある。Requirement 17.6 の訂正は済んでいる |

### 2.5 正典（ukadoc）で確かめた事

- `\__v[disable]`: 本来は音声合成を止めるタグである。SSP だけ、その区間をバックログにも記録しない（「対応: SSP 2.4」）。Requirement 5.10 の「貯めない 1 本」の根拠になる。ただし音声合成も止まる副作用がある。
- `\![timerraise,時間,繰り返すか否か,イベント名,r0,r1,…]`: 第 5 引数から先が Reference である。時間 0 で同じイベント名を打つと取り消せる。Requirement 4.12 の形は ID（r0）を載せていない。
- `\![sound,loop,ファイル名]` はオプションを取らない。オプション（音量など）は `play`・`load`・`option` だけが取る。Requirement 12.3 の「正典の音量の指定」をループの曲に当てるには、`\![sound,option,…]` を重ねる形になりそうである（Research Needed）。
- `\![sound,wait]`（`\_V` と同じ）が在る。声が終わるまで待つオートを、正典のこの待ちで表せる見込みがある。取り決めの音の節には、まだ載っていない。

## 3. 要件と今あるものの対応（ギャップの印: Missing＝無い／Unknown＝分からない／Constraint＝制約）

| Req | 要る物 | 今あるもの | 印 |
| --- | ------ | ---------- | -- |
| 1.1・1.8 | リファレンスの部に 1 章・目次・検査を通る | 置き場と検査は在る | Missing（章そのもの） |
| 1.9 | 執筆規約に沿う | 規約は「導入と締めは掛け合い」。台詞を置かない章の一覧へ足すなら規約を改める | **Constraint**（決定 1） |
| 1.3〜1.5 | 版の番号と areka の版の表 | 無い。areka の版は今 0.1.0（ワークスペースの版） | Missing |
| 2.2 | 決まりの文に「画面」「シーン」「台本」を入れない | 機械の検査は無い。手で見るか、検査を足すか | Unknown（決定 3） |
| 2.4・8.1 | `\![play,…]` と、1 本の先頭の `\![parallel]` | areka の `parallel-visual-script` は引数なしの `\![parallel]` を効かせない | **Constraint（areka）**（決定 6） |
| 2.8 | 命令の表 | areka の `talk-fast-forward` は `xtimeout`、`play-open-directive` は `\![open,play,…]` | Constraint（areka）（決定 5・7） |
| 2.8・16.1 | フェーズの欄の「SSP は 2」 | Requirement 4.14 は「areka でなければ `play` を出さない」。SSP のフェーズ 2 で目印・話者の名前を何のタグで出すかが書かれていない | **Unknown**（決定 9） |
| 3.5・5.10 | 貯めない 1 本＝`\__v[disable]` | 正典は SSP だけの効果で、音声合成も止める | Constraint |
| 4.12 | SSP への出し分けの表 | 時間つきの形が ID を載せない（2.5 節） | **Missing（要件の穴）**（決定 8） |
| 4.12・10.7 | ウィンドウモードの外の位置・大きさ・透明度＝正典 | 引数の当て方（`--X`・`--Y`・基準・原点）は `cue-command-runtime` が問うたまま | Unknown（決定 10） |
| 10.7 | ウィンドウモードの外の重ね順 | 要件は位置・大きさ・透明度だけ。SSP の `\![set,zorder,…]` はスコープの並べ方で、形が違う | **Missing**（決定 10） |
| 12.1〜12.3 | 音は正典・区分の音量は SHIORI | ループの曲にオプションが付かない。`\![sound,wait]` を載せていない | Unknown（決定 11） |
| 13.5 | `basewareversion` で版を知る | areka は NOTIFY で送っている（brief の「areka の見立て 2026-11-28」）。pasta に受ける所は無い（下流の仕事） | Constraint（pasta の下流） |
| 13.6 | 5 秒の注記 | `marshaling.rs` 42 行 | 合う（行番号は要件の対応表が古い） |
| 16.2 | フェーズの中身を骨子 2.9 のとおりに | 骨子 2.9 のフェーズ 2 に「ウインドウモードの切り替え」「曲のフェード」「セーブの画面の縮小」が在るが、命令の表に当たる行が無い | **Unknown**（決定 9） |
| 17.5 | 既にある areka の spec への追記 | 10 本は在る（2.4 節）。`sound-canon-tags` は列挙に無い | 合う（列挙の足し忘れ） |
| 17.6 | `PASTA_PROFILE.md` §5 の訂正の依頼 | 済んでいる。ファイルは `doc/pasta-profile.md` に改名済み | **古い**（決定 12） |
| 17.9 | 依頼書と対応表を、`completed/` へ移した後も直せる所に置く | 暫定設計は `.kiro/specs/novel-areka-contract/areka-requests/`（`completed/` へ一緒に移る）。pasta の `doc/` は在る（`SOUL.md`・`TEST_COVERAGE.md`・`release-notes/`） | Unknown（決定 4） |
| 18.1〜18.5 | 対応表と、足す・変える手順 | 無い | Missing |
| 要件の「改まった文の対応」最終行 | `marshal_notify` 257 行・5 秒 71 行 | 今は 191 行・42 行 | 古い（章では行番号を書かない道もある） |

## 4. 実装の道（成果物の分け方）

### 道 A: 既にあるものを広げる（章に全部入れる）

- 取り決めの章 1 つに、命令とイベントの表・1 本の形・出し分け・フェーズ・版の表に加え、対応表と依頼の手順まで載せる。依頼書は章の節を写す。
- 触る物: `book/src/reference/<新しい章>.md`・`SUMMARY.md`。
- 利点: 置き場が 1 つで、`completed/` へ移す時の問題が無い（Requirement 17.9）。後続の spec も直せる。
- 欠点: 公開されるマニュアルに、areka の brief の名前や「依頼済み」の状態が載る。ゴーストの作者には要らない情報である。対応表が動くたびにマニュアルの PR が要る。

### 道 B: 新しく作る（マニュアルの外に取り決めの置き場を作る）

- 取り決めの本体と依頼書と対応表を、リポジトリの `doc/`（たとえば `doc/baseware-contract/`）に置き、マニュアルの章は短い案内にする。
- 利点: マニュアルの口調の決まりにかからない。ベースウェアの作者向けの硬い文で書ける。
- 欠点: 議題 7（リファレンスの部に置く）と Requirement 1.1 に反する。同じ決まりを 2 か所に書く恐れがある（Requirement 1.6 に反する）。

### 道 C: 組み合わせる（暫定設計に近い形）

- 取り決めの本体はマニュアルのリファレンスの部の 1 章に置く（Requirement 1）。
- 依頼書（束ごとと追いの 1 通）と対応表は、マニュアルの外に置く。置き場の候補: (a) spec のフォルダ（`completed/` へ移る。後続は自分のフォルダに追いの依頼を置く）、(b) `doc/areka-requests/`（移らない）、(c) `.kiro/steering/` のカスタムの steering（後続の spec が読み込む）。
- 利点: 章は作者にも areka にも読める決まりだけになり、動く状態は外に出る。
- 欠点: 置き場が 2 つになる。章の「版の表」（Requirement 1.5）と対応表（Requirement 18.1）が、どちらも areka の版を持つ。どちらを正にするかを決める必要がある。

## 5. 規模と危うさ

- **規模: M（3〜7 日）**。コードは無い。ただし、命令の表が約 20 行、イベントの表、出し分けの表、フェーズの表がある。依頼書は 7 束で、areka の 10 本への追記を含む。さらに下流 7 本の暫定設計との名前の突き合わせもある。
- **危うさ: 中**。中身は brief と骨子でほぼ決まっている。危ういのは、areka の側の暫定設計がまだ古い名前を持つこと、マニュアルの口調の決まりとの衝突、SSP のフェーズ 2 の出し方が空いていることである。

## 6. 設計で決めること（議案の候補。**決定ではない**）

印 **【areka】** は、areka の振る舞いや areka の側の spec に関わる。決める前に、areka のセッションに見立てを聞くのがよい物である。

1. **章の口調**: (a) 規約どおり、導入と締めだけを Claudia とアンソニーの掛け合いにし、説明本体は硬い文で書く。(b) `NO_TALK_CHAPTERS` に足し、規約の第 7 節「置ける場所」を改める。(a) なら規約も検査も変えずに済む。(b) はベースウェアの作者に読みやすいが、規約の変更を伴う。
2. **まだ無い振る舞いをマニュアルに書く扱い**: pasta も areka もまだ出さず、受けない命令を、公開の章に載せる。フェーズの欄だけで足りるか、章の頭に「取り決めであって、今動く物の説明ではない」の 1 文を置くか。`GENERATION_MAP` に載せるか（載せれば作者向けのスキルに入るが、まだ書けない命令がスキルに混ざる）。
3. **言葉の禁止（Requirement 2.2）の確かめ方**: 手で見るだけか。この章だけを見る検査を `verify-content.mjs` に足すか（足すと検査のファイルを触る）。
4. **依頼書と対応表の置き場（Requirement 17.9）**: 4 章の道 C の (a)〜(c)。あわせて、版の表（章）と対応表（外）のどちらが areka の版の正かを決める。
5. **【areka】 命令の名前の確定（Requirement 2.8 の 【仮定】 の 11 行）**: `clearlog`・`unmark`・`stage`・`fullscreen`・`cast`・`pos`・`zorder`・`scale`・`alpha`・`textbox`・`shake`・`flash`。areka の `talk-fast-forward` の `xtimeout` を、`next`・`fastforward`・`fastmode` に替える追記の依頼も要る。
6. **【areka】 並走の 2 つの綴り**: 1 本まるごと＝引数なしの `\![parallel]`、区間＝`\![parallel,1]`〜`\![parallel,0]`（要件）。areka の `parallel-visual-script` の暫定設計は、引数なしを効かせない前提である。要件の綴りで依頼するか、areka の読み（先頭の文字列だけを見る）に合わせて別の綴り（たとえば `\![parallel,all]`）にするか。
7. **【areka】 ゴーストから劇を開く命令**: areka の `play-open-directive` の仮 `\![open,play,識別子]` を、取り決めの命令の表に入れるか。入れるなら、Requirement 2.4 の `\![play,動詞,…]` の形にそろえるか（`open` は正典の `\![open,…]` の名前空間に足す形になる）。それとも areka の独自の命令として、取り決めの外に置くか。
8. **SSP の時間つきの続きの形（Requirement 4.12）**: `\![timerraise,ミリ秒,1,イベント名,ID]\x\![timerraise,0,1,イベント名]\![raise,イベント名,ID]` のように ID を r0 に載せる形に直すか。SSP の実機で確かめた形（`research-ssp-capabilities.md` の D 節）と突き合わせる。
9. **SSP のフェーズ 2 の行**: 骨子 2.9 のフェーズ 2（バックログの行へ戻る・話者の名前・曲のフェード・ウインドウモードの切り替え・セーブの画面の縮小）を、取り決めにどう載せるか。Requirement 4.14 で、SSP へは `play` の命令を出さない。そのため、目印や話者の名前を SSP へ何で出すかが空いている。たとえば次のように書く道がある: (a) 「SSP が対応したら、取り決めの版を上げて決める」と書くだけにする。(b) SSP へ出す正典のタグの候補を、今の時点で並べる。
10. **ウィンドウモードの外の位置と重ね順**: `\![move]` などへの当て方（`cue-command-runtime` の問い 2）。重ね順をウィンドウモードの外では出さないか、SSP の `\![set,zorder,…]` へ並べ方として出すか。
11. **音の細部**: ループの曲に音量を付ける形（`\![sound,option,…]` を重ねるか）。声の終わりを待つ `\![sound,wait]` を、オートの決まりとして章に載せるか。
12. **Requirement 17.6 の扱い**: areka の側で済んでいる。改名後のパス（`doc/pasta-profile.md`）を確かめた事実を対応表に 1 行残し、依頼から外すか。要件の文を直すのは、要件の議論での判断である。
13. **【areka】 全画面を断った時（Requirement 9.11 の 【仮定】）とボーダーレス（9.12）**: areka の `fullscreen-consent` の brief は、断った時に SHIORI へ何が返るかを書いていない。「何も返さない」で依頼してよいか、areka に確かめる。
14. **【areka】 束の大きさ**: 7 束のうち「舞台」は、ウィンドウモード・並び・位置・転換・揺れ・字を受ける印・話者の名前を抱える。areka の 1 spec＝20 タスクの決まりに収まるかは、areka の `shell-multi-compose` との分け方による。
15. **行番号を章に書くか**: pasta の側の注記（5 秒・NOTIFY の 204）に行番号を書くと、すぐ古くなる（今回も 257 行・71 行が古くなっていた）。関数名と定数名（`marshal_notify`・`GET_TIMEOUT`）だけにする道がある。

### 要件ディスカッションでの扱い（2026-11-28）

- 8・12・15 は、要件の自明な修正で片づけた（時間つきの形に ID を載せた・17.6 を依頼から外した・行番号を書かない）。
- 5・6・7・13・14 は、areka の見立て（`areka-view-requirements-2026-11-28.md`）を受けて、要件の議案にした。
- 設計に残す: 1（章の口調）・2（まだ無い振る舞いの扱いと `GENERATION_MAP`）・3（言葉の禁止の確かめ方）・10（ウィンドウモードの外の位置と重ね順の当て方）・11（`\![sound,wait]` を載せるか）。
- 16（足した物）. **曲のフェードの表し方**: areka の音の単位の外である（見立て 11 章）。並走の 1 本で `\![sound,option,…]` を少しずつ打つ形はあるが、出し直しで途中の音量のまま止まる。命令を作るか、並走で表すかを設計で決める。

## 7. 設計へ持ち越す調べ物（Research Needed）

- SSP 2.9.x で、時間つきの続きの形（`\![timerraise]` に r0 を載せる形）を `research-ssp-capabilities.md` の D 節と突き合わせる。必要なら SSP の実機で 1 回確かめる。
- ループの曲の音量を、`\![sound,option,ファイル名,--volume=…]` で変えられるか（ukadoc の `bang-sound-option` と `bang-sound-play` のオプションの一覧）。
- SSP の `\![set,zorder,…]`・`\![move,…]`・`\![set,alpha,…]`・`\![set,scaling,…]` の引数と、基準の大きさ 1920×1080 との関係（ウィンドウモードの外では基準を使わない、と書くかどうか）。
- areka の `parallel-visual-script`・`talk-fast-forward`・`play-open-directive`・`fullscreen-consent` の最新の暫定設計が、取り決めの名前の確定まで待つ扱いになっているか（areka のセッションに聞く）。
- SSP と areka が、着せ替えの状態を次の起動へ持ち越すか（brief の「areka の見立て 2026-11-28」で、確かめていないとされた物。Requirement 6.5 の既定に響く）。

## 8. 次の段への推奨

- 設計の前に、6 章の 【areka】 の 5 つ（5・6・7・13・14）を、areka のセッションへまとめて聞くとよい（メモリの「areka に関わる決定は先に相談」）。
- 設計の入口は `/kiro-design novel-areka-contract`。この spec の成果物は文書だけである。そのため、設計の「確かめ方」は、マニュアルの CI の検査を通ることと、依頼書の束が要件の節を漏れなく写していることの 2 つになる見込みである。

---

# 設計フェーズの調べと判断（2026-11-28）

## Summary

- **Feature**: `novel-areka-contract`
- **Discovery Scope**: Extension（既にあるマニュアルの仕組みに章を 1 つ足し、`doc/` に依頼書を置く。コードは無い）。軽い discovery を行った。
- **Key Findings**:
  - 章の口調を規約どおり（導入と締めは掛け合い）にすれば、検査の道具も執筆規約も触らずに済む。`NO_TALK_CHAPTERS` と `GENERATION_MAP` は、どちらも自己テストが中身を固定している（`talk-test.mjs` の J-10、`gen-skill-refs-test.mjs` の A-5・A-6）。
  - 正典の `\![sound,option,ファイル名,…]` は `--volume=0〜100` を取る（ukadoc `bang-sound-option.note`）。ループの曲の音量は `\![sound,loop]` の後に `option` を重ねる形で足りる。`\![sound,wait]` は `\_V` と同じ正典の待ちである。
  - SSP のウインドウモード（`baseware.windowmode`・`OnWindowModeChange`）は利用者の切り替えだけで、切り替えるタグは無い。取り決めの「ウィンドウモード」とは別の物で、章で書き分ける必要がある。
  - 正典の `\![set,zorder,…]` はスコープの並べ順の指定で（ukadoc `bang-set-zorder-ID-ID`）、数の重ね順とは形が違う。`\![move]` は `--X`・`--Y`・`--base`・`--base-offset`・`--move-offset` を取る（ukadoc `bang-moveasync.note`）。引数の選び方は SHIORI の側に置ける。

## Research Log

### マニュアルの仕組み
- **Context**: 設計に残した決定 1〜3（口調・まだ動かない命令・禁止の言葉の確かめ方）。
- **Sources Consulted**: `book/AUTHORING.md`（冒頭・第 2 節・第 4 節・第 7 節）、`book/tools/verify-content.mjs`（`VOICE_DIRS`・`D-voice`・`T-*`）、`book/tools/talk/talk.mjs`（`NO_TALK_CHAPTERS`）、`book/tools/talk/talk-test.mjs`（J-10）、`book/tools/gen-skill-refs.mjs`（`GENERATION_MAP`）、`book/tools/gen-skill-refs-test.mjs`（A-5・A-6）、`book/tools/link-check.mjs`（見るファイル）、`.github/workflows/manual.yml`、`book/src/reference/shell.md`（章の型の手本）。
- **Findings**: リファレンスの章は導入と締めの掛け合いを持つ（`D-voice`・`T-intro`・`T-outro`）。`link-check.mjs` は `doc/` のうち `doc/SOUL.md` だけを見る。リファレンスの章は正典へ UKADOC の URL でリンクしている。
- **Implications**: 章は規約どおりの型で書き、検査の道具を変えない。依頼書は検査に掛からないので、確かめ方は読み合わせ（設計の T4）にする。

### 正典（ukadoc）
- **Context**: 決定 10・11・16（ウィンドウモードの外の位置と重ね順・`\![sound,wait]`・曲のフェード）。
- **Sources Consulted**: ukadoc の `bang-move`・`bang-moveasync.note`・`bang-set-zorder-ID-ID`・`bang-sound-loop`・`bang-sound-option`・`bang-sound-option.note`・`bang-sound-wait`・`baseware.windowmode`・`OnWindowModeChange`、SSP ヘルプ「ウインドウモード」、このフォルダの `research-ssp-capabilities.md`（A 表 8〜12・D 節）。
- **Findings**: 上の Key Findings のとおり。フェードの専用オプションは無い（`research-ssp-capabilities.md` A 表 11）。
- **Implications**: 出し分けの表には正典のタグの名前だけを書き、引数の選び方は `cue-command-runtime` に置く。フェードの命令は作らない。

### areka の spec の在りか
- **Context**: 依頼書の追記先（17.5）。
- **Sources Consulted**: areka のリポジトリの `.kiro/specs/`（main `e415a8617`。読むだけ）。
- **Findings**: `talk-fast-forward`・`sakura-time-directives`・`sakura-raise-directive`・`parallel-visual-script`・`sound-canon-tags`・`shell-multi-compose`・`fullscreen-consent`・`ghost-material-metadata`・`master-folder-resolve`・`play-package`・`play-open-directive`・`key-press-event` は、どれも在る。
- **Implications**: 7 束のうち、新しい brief は「目印とバックログ」だけである。

### 使った skill と手引き
- `kiro-spec-design`（この段の手順・design-principles・design-discovery-light・design-synthesis・design-review-gate）。マニュアルの執筆は `book/AUTHORING.md` を手引きにした。ほかの skill は使っていない。

## Architecture Pattern Evaluation

| Option | Description | Strengths | Risks / Limitations | Notes |
|--------|-------------|-----------|---------------------|-------|
| 章を正にした 3 つの成果物 | 章（決まり）・依頼書（写し）・対応表（状態） | 決まりと動く状態が分かれる。章は公開マニュアルの検査に乗る | 依頼書の写しが古くなる | 要件（1.1・17.9・18.1）が置き場を決めている |
| 章に全部を入れる | 対応表も章に置く | 置き場が 1 つ | 動く状態が公開マニュアルに載る。18.1 に反する | 採らない |

## Design Decisions

### Decision: 章の口調（決定 1）
- **Context**: 1.9（執筆規約に沿う）と、ベースウェアの作者が読む硬い章であること。
- **Alternatives Considered**: 1. 規約どおり、導入と締めだけ掛け合い 2. `NO_TALK_CHAPTERS` に足す（規約の第 7 節と `talk-test.mjs` の J-10 を改める）
- **Selected Approach**: 1。
- **Rationale**: 検査の道具も規約も変えずに済む。本体は普通の文体なので、読み手が困らない。
- **Trade-offs**: 掛け合いはベースウェアの作者には要らない。短く（導入 2〜3・締め 2 の吹き出し）にする。
- **Follow-up**: 掛け合いにも禁止の言葉を入れない。

### Decision: まだ動かない命令の見せ方と `GENERATION_MAP`（決定 2）
- **Context**: 章の命令の大半は、pasta も areka もまだ出さず、受けない。執筆規約の「今の動きだけを書く」。
- **Alternatives Considered**: 1. 本体の頭の 2 文＋フェーズの欄＋版の表 2. 節ごとに断り書き 3. スキルへ生成する
- **Selected Approach**: 1。`GENERATION_MAP` に載せない。
- **Rationale**: 章は「取り決め」であると頭で言えば、各命令の動く所はフェーズと版の表で引ける。断り書きを足さない（マニュアルは短く）。スキルに載せると、作者がまだ書けない命令がスキルに混ざり、件数を固定した自己テストも改めることになる。
- **Trade-offs**: スキルから取り決めを引けない（作者は日本語のト書きで書くので、困らない）。

### Decision: 禁止の言葉の確かめ方（決定 3）
- **Context**: 2.2。
- **Alternatives Considered**: 1. 読むだけ 2. 1 行の `rg` で当たりを見る 3. `verify-content.mjs` に検査を足す
- **Selected Approach**: 2。例外（作例の説明・pasta の側の注記）を決まった所に集め、当たりの場所で判定する。
- **Rationale**: コードを書かない spec で、章は 1 つ、版の更新も少ない。検査の道具を変える値打ちが薄い。
- **Trade-offs**: 版を上げる時にも、手で同じ 1 行を回す。

### Decision: ウィンドウモードの外の位置と重ね順（決定 10）
- **Selected Approach**: 出し分けの表に正典のタグの名前（`\![move,…]`・`\![set,scaling,…]`・`\![set,alpha,…]`・`\![set,zorder,…]`）だけを書く。引数の選び方と、数の重ね順から並べ順への直し方は SHIORI の側（`cue-command-runtime`）。重ね順の行は要件に無いので【仮定】として議論に出す。

### Decision: `\![sound,wait]`（決定 11）
- **Selected Approach**: 章に載せない。正典のまま使え、取り決めに足す決まりが無い。

### Decision: 曲のフェード（決定 16）
- **Alternatives Considered**: 1. 命令を作る（命令の表を変える＝要件の変更） 2. 命令を作らず、フェーズ 2 の行に置く。areka では並走の 1 本で `option` の音量を刻める
- **Selected Approach**: 2。
- **Rationale**: 正典を先に（2.3）。命令の表は要件で決まっている。
- **Trade-offs**: 出し直しで並走が止まり、音量が途中で残る。書き直しは pasta の側の決まりに送る。

## Synthesis

- **Generalization**: 最初の依頼書と追いの依頼書を同じ形（頭の表＋出来てほしいこと＋追記先ごとの依頼＋返事のお願い）にした。追いは「追いの元」の欄が埋まるだけである。
- **Build vs. Adopt**: 新しい検査を作らず、今あるマニュアルの CI に乗る。正典に在る物は正典のタグ（音量の `option`・待ちの `\![sound,wait]`・並べ順の `\![set,zorder]`）を引く。
- **Simplification**: 依頼書の一覧（索引）を別に作らず、対応表がその役を兼ねる。章の節の文は表に寄せ、同じ決まりを 2 か所に書かない（命令ごとのフェーズは命令の表、効く範囲と既定は残る命令の表、Reference はイベントの表）。

## Risks & Mitigations

- 依頼書の写しが章とずれる — 依頼書の頭に「食い違えば章が正」を書き、変える時は追いの 1 通にする。
- 章が長くなる — 表に寄せる。節の文は箇条書き。
- 公開前に渡す依頼書のリンクが開けない — 頭の表に章のパスと見出しの名前も並べる。
- 「ウィンドウモード」と「SSP のウインドウモード」の読み違い — 言葉の表で書き分ける。

## References

- ukadoc さくらスクリプト一覧 — https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html（`\![move]`・`\![set,zorder]`・`\![sound,…]`）
- SSP ヘルプ「ウインドウモード」 — https://ukatech.shillest.net/ukadoc-ssp/functions/windowmode/
