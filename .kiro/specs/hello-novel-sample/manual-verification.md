# 実機の確かめ（hello-novel-sample）

SSP 2.9.44（`C:\wintools\ssp\ssp.exe`）で行う。`pasta.dll` は `cargo build --release --target i686-pc-windows-msvc -p pasta_shiori` の 32 ビット、`THIRD_PARTY_LICENSES.txt` はルートで `cargo about generate --output-file <hello-novel の ghost/master>/THIRD_PARTY_LICENSES.txt about.hbs`。どちらも `.gitignore` 済み。`scripts/` は作らない（設計の GhostPackage）。

## 確かめの項目表

| 段 | 項目 | 要件 | 状態 |
| -- | ---- | ---- | ---- |
| 早い段 | 3 つ目の窓のボタンが起動から出るか | 11.1 | 済み（直した） |
| 早い段 | ボタンの押下が `OnMouseClick` の Reference3 `2`・Reference4 `Menu` で届くか | 11.2 | 済み（直した） |
| 早い段 | Escape の `OnKeyPress` の Reference0 の値 | 11.3 | 済み（`escape`） |
| 早い段 | `＆曲：sound/day.ogg`（と `廊下` の `dusk.ogg`）が鳴るか | 15.2 | 済み |
| 早い段 | 閉じる時に挨拶の後に `\_w[1500]\-` で閉じるか | 12.5 | 済み（イベントは外から送った。右クリックの「終了」は最後の通し） |
| 早い段 | ゴーストの切り替えで、挨拶の後に切り替わるか | 12.6 | 違った → 2.7 でエンジンを直す |
| 早い段 | 選択肢の時間切れで画面が消えないか | 9.1, 11.2 | 済み（直した） |
| 最後の通し | タイトルから 2 つの結末まで通し・進める・ボタンとキー・保存と読込・自動保存・つづきから・オート・既読スキップ・曲と効果音・透明度 | 17.1, 17.2 | 未実施 |
| 最後の通し | `novel-talk-flow` の 4 項目 | 17.3 | 未実施 |
| 最後の通し | 右クリックのメニューがいつものまま出る・切り替えの挨拶 | 11.4, 12.6 | 未実施 |
| 配布 | `pasta_check release` の `.nar` を SSP へ落として起動する | 18.1, 18.2 | 未実施 |

## 早い段（2026-12-11）

普段の SSP は動いていなかったので、`ssp.exe --option readonly --ghost "<hello-novel の絶対パス>"` で立て、SSP の MCP（`raise_event`・`get_property`・`get_log`・`dump_surface`）で見た。「模擬」は、イベントを MCP から送った物で、実のクリックやキーの道を通っていない。画面の操作の許可（全画面）は取れなかった。

### 1. ボタンが起動から出るか（11.1）

- 結果: 出なかった。`char2.seriko.defaultsurface,20` だけでは、起動の後も `currentghost.scope(2).surface.num` が `-1`（`dump_surface` も「その scope が無い」）。SSP は 3 つ目の窓を、台本で `\p[2]` を出すまで作らない。
- 直した所: `dic/01-actors.pasta` にメニューのアクターのパラレルの印の単語 `＠ボタン：「\![parallel,1]\s[20]」` を足し、`＊タイトル` と `＊放課後` の頭に `メニュー：＠ボタン` の行を置いた（字の無い行は、パラレルの印の単語の行だけ。次の行と同じ 1 本になる）。
- 直した後: 起動（OnFirstBoot）の 1 本が `\__v[disable]\p[2]\s[20]\p[0]\s[0]ようこそ。…` になり、`scope(2).surface.num` が `20`、`dump_surface` でボタンの絵が出た。演劇再開の出し直しの後も `20` のまま。`pasta_check validate` は誤り 0、注意 4（2.5 で書く `保存画面`・`読込画面`・`読み方画面` への飛び先だけ）。
- 取り決め: 取り決めの章は 3 つ目の窓が起動から出ることを約束していないので、変えない。

### 2. ボタンの押下（11.2）

- 模擬: 演劇の行で待つ間に `OnMouseClick`（Reference3 `2`・Reference4 `Menu`・Reference5 `0`）を送ると、メニューの 1 本（保存・読込・読み方・演劇へ戻る・タイトルへ・終わる）が返った。「演劇へ戻る」で待っていた行が出し直された。
- 実の押下（開発者）: 演劇の行で待つ間にボタンを左クリックすると、`OnMouseClick` が Reference3 `2`・Reference4 `Menu`・Reference5 `0` で届き、メニューが開いた。「演劇へ戻る」で待っていた行が出し直された。右クリックは Reference5 `1` で届く（ukadoc のとおり）。
- 違った所: 入口 `＊OnMouseClick　＆＄ｒ４＝Menu` は右クリックでもメニューを開き、SSP のいつもの右クリックのメニューと二重に出た。入口に `＆＄ｒ５＝０` を足し、左クリックだけで開くようにした。タイトルのローカルの `・OnMouseClick　＆＄ｒ４＝Menu` は、どのボタンでもタイトルの間の押下を拾うので変えない。物語を進めるのも左クリックだけ（エンジンが Reference5 `0` を見る）。

### 3. Escape の Reference0（11.3）

- 模擬: `OnKeyPress`（Reference1 `27`）を送ると、メニューが開いた。
- 実のキー（開発者）: `OnKeyPress` が Reference0 `escape`・Reference1 `27`・Reference2 `1` で届き、メニューが開いた。

### 4. 曲（15.2）

- 「はじめから」で `＊放課後` の 1 本が `\![sound,loop,sound/day.ogg]…` で始まり、SSP のログに MediaFoundation の再生の経路（Vorbis の読み手から音の出口まで）が組まれた記録が出た。誤りの記録は無い。
- `＊鍵さがし` の当たりで `\![sound,play,sound/key.ogg]`、`＊廊下` で `\![sound,stop,sound/day.ogg]\![sound,loop,sound/dusk.ogg]` が出て、どちらも同じく再生の経路が組まれた。パスは「」で囲まなくても読めた。
- 耳で聞いての確かめは、最後の通しで行う。

### 5. 閉じる・切り替え（12.5・12.6）

- 閉じる: `OnClose` を送ると `\__v[disable]\p[0]\s[0]またね。\_w[950]\_w[1500]\-\__v\x…` が返り、クリックせずに SSP が終わった（約 2.5 秒）。右クリックのメニューからの「終了」は通していない。
- 切り替え（模擬）: `OnGhostChanging` を送ると `…また会おうね。\_w[950]\__v\![timerraise,1500,1,OnPlayNext,10]\x\![timerraise,0,1,OnPlayNext]\![raise,OnPlayNext,10]` が返った。1.5 秒後の `OnPlayNext` 10 に pasta は何も返さず（手で送っても「スクリプトなし」）、`\x` で待ったまま（Status が `talking` のまま）になった。最後の 1 本の `！クリック待ち（ミリ秒）` は、時間が来ても `\x` を解かない。実の切り替えで、SSP がこの `\x` のクリックを待ってから切り替えるなら、「押されなくても 1.5 秒で次へ」が成り立たない。
- 実の切り替え（開発者）: 右クリックのメニューで切り替えると、「また会おうね。」の後、クリックするまで切り替わらなかった（`OnGhostChanging` の Reference1 `manual`）。
- 送り先: エンジンの物（持ち主は `novel-talk-flow`）。開発者の決定で、この spec の 2.7 で pasta の側で直す。見本の辞書は変えない。

### 6. 選択肢の時間切れで画面が消える（開発者の実機）

- 結果: タイトルの選択肢が SSP の既定の時間で切れて吹き出しが消え、戻す手が無かった。タイトルのローカルの `・OnMouseClick　＆＄ｒ４＝Menu` は字を出さない代入だけ（回りくどい 3）なのでボタンは何もせず、`OnChoiceTimeout` は飛び先が無く 204 になる。`OnBoot` を送ってタイトルを出し直した。
- 直した所: 時間切れの飛び先の無い選択肢の後に、引数なしの `！select`（`\![set,choicetimeout,0]`、時間切れにしない）を置いた。`＊タイトル`・`＊メニュー`・`＊放課後` の選択肢 1。`＊廊下` は `！select（１００００、迷う）` のまま。`＊切り替えの挨拶` は選択肢が無い。回りくどい 3 は変えない。
- 直した後: 起動の 1 本の選択肢の後に `\![set,choicetimeout,0]` が入った。`pasta_check validate` は誤り 0、注意は前と同じ 4 件。
- この先: 2.5 の `保存画面`・`読込画面`・`読み方画面` と、2.6 の `＊会話` の選択肢にも、同じ引数なしの `！select` を置く。

### 残り

- 右クリックのメニューの「終了」で閉じる確かめは、最後の通しで行う。
