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
