# areka への依頼の対応表

決まりは取り決めの章に在り、この表は束ごとの状態だけを持つ。

| 束 | 依頼書 | 取り決めの版 | areka の brief・spec の名前 | 状態 |
| --- | --- | --- | --- | --- |
| 01 再生の制御 | [01-playback-control.md](01-playback-control.md) | 1 | `talk-fast-forward`・`sakura-time-directives`・`sakura-raise-directive` | 受けた |
| 02 パラレル | [02-parallel.md](02-parallel.md) | 1 | `parallel-visual-script` | 受けた |
| 03 目印とバックログ | [03-mark-backlog.md](03-mark-backlog.md) | 1 | `backlog-canon-store`・`backlog-marks-rollback`・`backlog-viewer` | 受けた |
| 04 音 | [04-sound.md](04-sound.md) | 1 | `sound-canon-tags`・`sound-fade-directive` | 受けた |
| 05 舞台 | [05-stage.md](05-stage.md) | 1 | `shell-multi-compose`・`fullscreen-consent`・`ghost-material-metadata`・`play-package` | 受けた |
| 06 正典の拾い残し | [06-canon-leftovers.md](06-canon-leftovers.md) | 1 | `sakura-raise-directive`・`key-press-event` | 受けた |
| 07 劇を開く | [07-play-open.md](07-play-open.md) | 1 | `play-open-directive` | 受けた |
| 01 再生の制御 | [08-playback-control-2.md](08-playback-control-2.md) | 2 | `talk-fast-forward` | 依頼済み |

- 状態は 3 つある。依頼済み、受けた（areka から brief の名前が届いた時）、入った（areka から入った版が届いた時）の順に進む。
- areka から知らせが届いたら、開発者が同じコミットで状態の列と章の版の表を直す。
- 追いの依頼書は `NN-<束の短い名前>-<追いの番号>.md` と名付ける。NN はフォルダの次の番号である。追いの行は同じ束の名前の下に足し、前の依頼書は書き換えない。
- この置き場は spec のフォルダの外に在るので、spec をアーカイブしても動かない。

## 済んだ事実

areka の `doc/pasta-profile.md`（旧 `doc/PASTA_PROFILE.md`）§5 の作例は、2026-10-28 に `\_w[N]` へ直してある。
